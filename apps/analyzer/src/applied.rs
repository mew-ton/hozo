//! デコレータの適用の IR（ANALYZER_REQ62）と、付けた要素に当たる宣言のない適用（ANALYZER_REQ86）。

mod shape;
mod site;

use std::collections::HashMap;

use hozo_ir::generated::{
    Application, Arg, ArgField, ArgValue, CaseKind, CaseValue, Classify, ClassifySubject, Decl,
    DurationLiteral, ListValue, Literal, LiteralValue, RecordValue, RefValue, RefsValue, Span,
    StringLiteral, Type, VariantValue,
};

use crate::ambient::hozo::analyzer::{self as tree, DecoratorDecl, Modifiers, Tree};
use crate::built::{fqn, literal, missing, span, target};
use crate::called;
use crate::classifies;
use crate::decorators::{case_kind, MISSING_DECORATOR};
use crate::docs::MISSING_DECL;
use crate::generated::{ParseError, Rule, Token};
use crate::headed::{targets, Entry, Sort};
use crate::lexeme::{duration_nanos, lexeme, Lexeme};
use crate::message::{error, shown};
use crate::names::Names;
use crate::resolve::Place;
use crate::tags::decorator_tags;
use crate::unions::{member_targets, MISSING_MEMBER};

use shape::*;
use site::*;

/// デコレータの宣言（完全な名前ごとに、書いた順）。
pub(crate) struct Decorations(HashMap<String, Vec<Shape>>);

/// ケースを持つ classify の、`name` と、対象の型（`TypeSubject` のときだけ）。
#[derive(Clone, Copy)]
pub(crate) struct Classified<'a> {
    pub(crate) name: &'a str,
    pub(crate) subject: Option<&'a Type>,
}

/// 適用を付けた要素。
pub(crate) struct Site<'a> {
    pub(crate) names: &'a Names,
    pub(crate) file: &'a str,
    pub(crate) namespace: &'a str,
    /// 付け先の種類。
    pub(crate) kind: &'a str,
    /// 値に、名前を書ける、宣言の引数の名前（呼び出しの前の適用には、ない）。
    pub(crate) own: &'a [String],
    /// 付けた要素が、ケースなら、その classify。
    pub(crate) of: Option<Classified<'a>>,
}

/// 引数の名前（書いた順）。
pub(crate) fn owned(params: &[tree::Param]) -> Vec<String> {
    params.iter().map(|param| param.name.text.clone()).collect()
}

/// 種類 `kind` の要素の、修飾に書いた適用の IR。`own` は、値に、名前を書ける、宣言の引数の名前。
pub(crate) fn applied(
    names: &Names,
    (file, namespace): (&str, &str),
    kind: &str,
    own: &[String],
    modifiers: &Modifiers,
) -> Vec<Application> {
    let site = Site {
        names,
        file,
        namespace,
        kind,
        own,
        of: None,
    };
    site.applied(modifiers.doc.as_ref(), &modifiers.decorators)
}

/// classify `of` のケースの、修飾に書いた適用の IR。
pub(crate) fn applied_to_case(
    names: &Names,
    (file, namespace): (&str, &str),
    of: Classified<'_>,
    modifiers: &Modifiers,
) -> Vec<Application> {
    let site = Site {
        names,
        file,
        namespace,
        kind: "case",
        own: &[],
        of: Some(of),
    };
    site.applied(modifiers.doc.as_ref(), &modifiers.decorators)
}

/// 呼び出しの前に書いた適用の IR。
pub(crate) fn applied_to_call(
    names: &Names,
    (file, namespace): (&str, &str),
    written: &[tree::Decorator],
) -> Vec<Application> {
    let site = Site {
        names,
        file,
        namespace,
        kind: "call",
        own: &[],
        of: None,
    };
    site.applied(None, written)
}

/// 適用を書ける所: 付け先の種類と、そこに書いた、説明のコメントと、適用。
pub(crate) type Placed<'a> = (&'static str, Option<&'a Token>, &'a [tree::Decorator]);

/// 宣言一つに書いた適用（書いた順）。
pub(crate) fn sites(tree: &Tree) -> Vec<Placed<'_>> {
    let mut found = Vec::new();
    match tree {
        Tree::Model(decl) => {
            found.push(head("model", &decl.modifiers));
            members(&decl.members, &mut found);
        }
        Tree::Scalar(decl) => found.push(head("scalar", &decl.modifiers)),
        Tree::Union(decl) => {
            found.push(head("union", &decl.modifiers));
            for member in &decl.members {
                if let Some(tree::ArmType::Inline(inline)) = &member.type_ {
                    members(&inline.members, &mut found);
                }
            }
        }
        Tree::State(decl) => found.push(head("state", &decl.modifiers)),
        Tree::Exception(decl) => {
            found.push(head("exception", &decl.modifiers));
            params(&decl.params, &mut found);
        }
        Tree::Effect(decl) => {
            found.push(head("effect", &decl.modifiers));
            params(&decl.params, &mut found);
        }
        Tree::Read(decl) => {
            found.push(head("read", &decl.modifiers));
            params(&decl.params, &mut found);
        }
        Tree::Classify(decl) => {
            found.push(head("classify", &decl.modifiers));
            for case in &decl.cases {
                found.push(head("case", &case.modifiers));
            }
        }
        Tree::Op(decl) => {
            found.push(head("op", &decl.modifiers));
            params(&decl.params, &mut found);
        }
        Tree::Decorator(decl) => {
            let modifiers = match decl {
                DecoratorDecl::Fn(decl) => &decl.modifiers,
                DecoratorDecl::For(decl) => &decl.modifiers,
                DecoratorDecl::Alias(decl) => &decl.modifiers,
            };
            found.push(head("decorator", modifiers));
        }
        Tree::Ambient(decl) => found.push(head("ambient", &decl.modifiers)),
        Tree::Bind(_) => {}
    }
    for call in called::calls(tree) {
        found.push(("call", None, &call.decorators));
    }
    found
}

/// 宣言の並びの番号ごとの、classify。
pub(crate) fn classified<'a>(decls: &'a [(usize, &str, Decl)]) -> HashMap<usize, &'a Classify> {
    let classifies = decls.iter().filter_map(|(order, _, decl)| match decl {
        Decl::Classify(classify) => Some((*order, classify)),
        _ => None,
    });
    classifies.collect()
}

/// ANALYZER_REQ86
pub(crate) fn unfit(names: &Names) -> Vec<ParseError> {
    let classifies = classifies::built(names);
    let classified = classified(&classifies);
    let mut found = Vec::new();
    for (order, (file, placed)) in names.trees().enumerate() {
        let of = classified
            .get(&order)
            .map(|classify| Classified::new(classify));
        for (kind, doc, written) in sites(&placed.tree) {
            let site = Site {
                names,
                file,
                namespace: &placed.namespace,
                kind,
                own: &[],
                of: of.filter(|_| kind == "case"),
            };
            let tags = doc.map(decorator_tags).unwrap_or_default();
            let tagged = tags.iter().map(|(name, _)| name);
            for name in tagged.chain(written.iter().map(|decorator| &decorator.name)) {
                if site.unfit(name) {
                    let message = format!("{} には、{kind} に付けられる宣言がない", shown(name));
                    found.push(error(Rule::DecReq1, file, name.clone(), message));
                }
            }
        }
    }
    found
}
