//! 説明のコメントのタグの診断（ANALYZER_REQ89）。

use std::collections::HashMap;

use hozo_ir::generated::{CoreName, Decl, Decorator, ParamType, Type};

use crate::ambient::hozo::analyzer as tree;
use crate::ambient::hozo::analyzer::Tree;
use crate::applied::{classified, sites, Classified, Site};
use crate::built::MISSING_PREFIX;
use crate::docs::doc_of;
use crate::generated::{ParseError, Rule, Token};
use crate::message::error;
use crate::names::Names;
use crate::tags::{is_decorator_tag, lines, mistake, Line};

/// コメントを付けた要素の、引数の名前と、投げる例外（見ない要素は、なし）。
#[derive(Default)]
struct Element<'a> {
    params: Vec<&'a str>,
    thrown: Option<&'a [String]>,
}

fn element<'a>(decl: Option<&&'a Decl>, outside: Option<&'a Vec<String>>) -> Element<'a> {
    let known = |exception: &String| !exception.starts_with(MISSING_PREFIX);
    let named = |params: &'a [hozo_ir::generated::OpParam]| {
        params.iter().map(|param| param.name.as_str()).collect()
    };
    match decl {
        Some(Decl::Op(op)) => Element {
            params: named(&op.params),
            thrown: outside
                .filter(|_| {
                    op.throws
                        .iter()
                        .flat_map(|clause| &clause.exceptions)
                        .all(known)
                })
                .map(Vec::as_slice),
        },
        Some(Decl::Effect(effect)) => Element {
            params: named(&effect.params),
            thrown: effect
                .throws
                .iter()
                .all(known)
                .then_some(effect.throws.as_slice()),
        },
        Some(Decl::Exception(exception)) => Element {
            params: named(&exception.params),
            thrown: None,
        },
        Some(Decl::Read(read)) => Element {
            params: named(&read.params),
            thrown: None,
        },
        Some(Decl::Decorator(decorator)) => Element {
            params: decorator
                .params
                .iter()
                .map(|param| param.name.as_str())
                .collect(),
            thrown: None,
        },
        _ => Element::default(),
    }
}

/// 宣言一つに書いた、説明のコメント（書いた順。先頭は、宣言のもの）と、デコレータのタグを書ける所なら、付け先の種類。
fn commented(tree: &Tree) -> Vec<(Option<&'static str>, Option<&Token>)> {
    let placed = |tree| {
        sites(tree)
            .into_iter()
            .filter(|(kind, ..)| *kind != "param")
    };
    let Tree::Union(decl) = tree else {
        return placed(tree)
            .map(|(kind, doc, _)| (Some(kind), doc))
            .collect();
    };
    let mut found = vec![(Some("union"), decl.modifiers.doc.as_ref())];
    for member in &decl.members {
        found.push((None, member.modifiers.doc.as_ref()));
        let Some(tree::ArmType::Inline(inline)) = &member.type_ else {
            continue;
        };
        for field in &inline.members {
            let modifiers = match field {
                tree::Member::Field(field) => &field.modifiers,
                tree::Member::Override(field) => &field.modifiers,
                tree::Member::Index(_) => continue,
            };
            found.push((Some("field"), modifiers.doc.as_ref()));
        }
    }
    found
}

/// 説明のコメントのタグに書けるデコレータか。
fn writable(declared: &Decorator) -> bool {
    let [only] = declared.params.as_slice() else {
        return false;
    };
    let ParamType::Type(taken) = &only.type_ else {
        return false;
    };
    let text =
        matches!(taken.types.as_slice(), [Type::Core(core)] if core.name == CoreName::String);
    declared.hint && !only.rest && text
}

struct Tags<'a> {
    names: &'a Names,
    decorators: HashMap<&'a str, Vec<&'a Decorator>>,
    found: Vec<ParseError>,
}

impl Tags<'_> {
    fn mistake(&mut self, rule: Rule, file: &str, name: Token, message: String) {
        self.found.push(error(rule, file, name, message));
    }

    /// コメント `comment` のタグ。`site` は、デコレータのタグを書ける所。
    fn comment(
        &mut self,
        (file, namespace): (&str, &str),
        comment: &Token,
        element: &Element<'_>,
        site: Option<&Site<'_>>,
    ) {
        let doc = doc_of(self.names, namespace, comment);
        let (mut throws, mut see) = (doc.throws.iter(), doc.see.iter());
        let (mut params, mut thrown): (Vec<String>, Vec<&str>) = (Vec::new(), Vec::new());
        for line in lines(&comment.text) {
            let Line::Tag(tag) = line else { continue };
            if is_decorator_tag(tag.word) {
                let name = tag.decorator(comment);
                let hit = site.filter(|_| !tag.rest.trim().is_empty());
                let hit = hit.and_then(|site| site.hit(&name));
                let declared =
                    hit.and_then(|(full, at)| self.decorators.get(full.as_str())?.get(at));
                if declared.is_some_and(|declared| !writable(declared)) {
                    let message = format!(
                        "`{}` は、説明のコメントのタグに書けない: `@hint` の付いた、文字列を一つ取るデコレータでない",
                        name.text
                    );
                    self.mistake(Rule::DecReq25, file, name, message);
                }
                continue;
            }
            let Some(name) = tag.name(comment).filter(|_| mistake(&tag, false).is_none()) else {
                continue;
            };
            let text = name.text.clone();
            let (rule, reason) = match tag.word {
                "@param" => {
                    let again = params.contains(&text);
                    params.push(text.clone());
                    if !element.params.contains(&text.as_str()) {
                        (Rule::DocReq1, "引数にない")
                    } else if again {
                        (Rule::DocReq2, "二度書いている")
                    } else {
                        continue;
                    }
                }
                "@throws" => {
                    let Some(written) = throws.next() else {
                        continue;
                    };
                    let exception = written.exception.as_str();
                    let again = thrown.contains(&exception);
                    thrown.push(exception);
                    let unthrown = |known: &[String]| known.iter().all(|known| known != exception);
                    if exception.starts_with(MISSING_PREFIX) {
                        (Rule::DocReq1, "例外を指さない")
                    } else if again {
                        (Rule::DocReq2, "二度書いている")
                    } else if element.thrown.is_some_and(unthrown) {
                        (Rule::DocReq1, "投げる例外にない")
                    } else {
                        continue;
                    }
                }
                _ => match see.next() {
                    Some(seen) if seen.starts_with(MISSING_PREFIX) => {
                        (Rule::DocReq1, "宣言を指さない")
                    }
                    _ => continue,
                },
            };
            let message = format!("`{}` の `{text}` は、{reason}", tag.word);
            self.mistake(rule, file, name, message);
        }
    }
}

/// `decls` は、配線の済んだ宣言。`outside` は、op の宣言の番号ごとの、ほかの名前空間から見た例外。
pub(crate) fn mistagged(
    names: &Names,
    decls: &[(usize, &str, Decl)],
    outside: &HashMap<usize, Vec<String>>,
) -> Vec<ParseError> {
    let mut decorators: HashMap<&str, Vec<&Decorator>> = HashMap::new();
    let mut ordered: HashMap<usize, &Decl> = HashMap::new();
    for (order, _, decl) in decls {
        ordered.insert(*order, decl);
        if let Decl::Decorator(decl) = decl {
            decorators.entry(decl.name.as_str()).or_default().push(decl);
        }
    }
    let mut tags = Tags {
        names,
        decorators,
        found: Vec::new(),
    };
    for (file, heading) in names.headings_in() {
        if let Some(doc) = &heading.doc {
            // タグの名前は、ブロックを書いた所から探す
            tags.comment((file, &heading.outer), doc, &Element::default(), None);
        }
    }
    let classified = classified(decls);
    for (order, (file, placed)) in names.trees().enumerate() {
        let head = element(ordered.get(&order), outside.get(&order));
        let of = classified
            .get(&order)
            .map(|classify| Classified::new(classify));
        let comments = commented(&placed.tree).into_iter().enumerate();
        for (at, (kind, doc)) in comments {
            let Some(doc) = doc else { continue };
            let site = kind.map(|kind| Site {
                names,
                file,
                namespace: placed.namespace.as_str(),
                kind,
                own: &[],
                of: of.filter(|_| kind == "case"),
            });
            let inner = Element::default();
            let element = if at == 0 { &head } else { &inner };
            tags.comment((file, &placed.namespace), doc, element, site.as_ref());
        }
    }
    tags.found
}
