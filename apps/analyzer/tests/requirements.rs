//! IR 生成のツールの、要求ごとのテスト（`spec/analyzer.hozo` の `hozo.analyzer.Requirement`）。
//!
//! 相乗り `rust-design` が出す口 `Requirements` を実装し、`run_requirements` で走らせる。期待する診断は、次から、手で書く:
//!
//! - 何が、生成規則の順序でないかは、`main/spec/grammar.hozo`。
//! - 診断の重さ、コード、位置は、要求の文。位置は、行と列が 1 始まりで、列は、Unicode のコードポイントで数え、終わりは、
//!   その位置を含まない（`main/spec/diagnostics.hozo`「位置」）。
//! - 型の範囲は、`Requirement.ANALYZER_REQ3`: 整数は、64 ビット符号付き。`duration` は、ナノ秒で、同じ範囲。
//!
//! メッセージの文面は、仕様が決めていないので、比べない。
//!
//! 宣言の木の形（`main/spec/grammar.hozo` の生成規則の写し）は、要求のケースでなく、ファイルの終わりの、op `trees` のテスト
//! （`#[test]` の関数）が確かめる。木の形の持ち主は、`ambient` の型 `Tree` を実装する、クレートの型（決定 ANALYZER_ADR16）。

mod common;

use common::{no_range, shown, unranged};
use hozo_analyzer::ambient::hozo::analyzer::{ShapedType, TypeExpr, TypePrefix};
use hozo_analyzer::generated::rust_design::{run_requirements, Requirements};
use hozo_analyzer::generated::{Analysis, Declared, Reference, Token, Tree};
use hozo_common::generated::{Diagnostic, Position, Range, Severity, SourceFile};
use hozo_ir::generated::{
    Ambient, AnyCases, AnyOf, AnyParam, Application, Arg, ArgValue, ArmRef, ArrayType, Bind,
    BindTarget, BooleanLiteral, BuiltinTarget, Callee, Carried, CarriedCall, CarriedCalls,
    CarriedFrom, CaseKind, CaseSet, CaseType, CaseTyping, CatchMode, CatchesClause, Classify,
    ClassifyCase, ClassifySubject, CoreName, CoreType, DecidedBy, Decl, Decorator, DecoratorTarget,
    DirectEffect, DirectRead, Doc, DocParam, DocThrows, Effect, EffectCallee, EffectOn, EffectRef,
    EffectState, EffectTarget, Exception, ExceptionSubject, Field, FloatLiteral, IntLiteral,
    ListedCases, Literal, LiteralType, LiteralValue, Model, ModelExtends, ModelIndex, NamedEffect,
    NamedRead, Namespace, NarrowBy, NeverType, Op, OpCallee, OpParam, OpSubject, Operation,
    OptionalType, Param, ParamType, Pos, Program, Read, ReadCallee, ReadRef, RefType, Relation,
    RelationKind, RowTransition, Scalar, Signature, SignatureRelation, Span, State, StateShape,
    StatesSubject, StringLiteral, SuccessEffect, ThrowsClause, TransitionTarget, Type, TypeParam,
    TypeSubject, Union, UnionArm, UnionMember, UnionVariant,
};
use hozo_ir::generated::{
    ArmBody, Atom, Call, CallArg, Expr, Match, MatchSubject, Statement, ThrowBody,
};
use hozo_runtime::testing::Suite;

/// 渡すファイルのパス。
const PATH: &str = "spec/a.hozo";

/// 同じスコープの、同じ名前の宣言のコード。
const DUP: &str = "RES_REQ6";

/// 核の型と形の名前を持つ、型と分類の宣言のコード。
const CORE: &str = "RES_REQ7";

/// 語彙の宣言どうしの、同じスコープの、同じ名前の宣言のコード。
const VOC: &str = "NS_REQ3";

/// 語彙のファイルの、診断に書くパス。
/// 語彙の名前空間に、仕様が書いたブロックの診断のコード（`Requirement.ANALYZER_REQ18`）。
const CLAIM: &str = "RES_REQ8";
/// 辿れない要素の診断のコード（`Requirement.ANALYZER_REQ82`）。
const REACH: &str = "RES_REQ3";
/// 似た名前の宣言の診断のコード（`Requirement.ANALYZER_REQ19`）。
const ALIKE: &str = "RES_REQ11";
/// 指す宣言が見つからない名前の診断のコード（`Requirement.ANALYZER_REQ21`）。
const MISSING: &str = "RES_REQ1";
/// 名前空間でも、宣言でもある所を通る名前の診断のコード（`Requirement.ANALYZER_REQ22`）。
const AMBIGUOUS: &str = "RES_REQ2";
/// 書いた位置が受け付けない種類の宣言を指す名前の診断のコード（`Requirement.ANALYZER_REQ25`）。
const REJECTED: &str = "RES_REQ4";
/// 宣言の中の、相手と重なる名前の診断のコード（`Requirement.ANALYZER_REQ20`）。
const RIVAL: &str = "RES_REQ12";
const HTTP: &str = "hozo:plugin/http/spec/http.hozo";
const WEB: &str = "hozo:plugin/web/spec/web.hozo";

/// 核の型と形の名前（`main/spec/grammar.hozo`「予約語」の 14 語）。
const CORE_NAMES: [&str; 14] = [
    "string", "boolean", "int", "float", "datetime", "date", "time", "duration", "unknown", "void",
    "never", "list", "nullable", "single",
];

/// 順序の違反と、読めない字句のコード。
const SYN: &str = "SYN_REQ3";
/// 範囲を超えるリテラルのコード。
const LIT: &str = "LIT_REQ1";

/// scalar の `extends` の先の誤りの診断のコード（`Requirement.ANALYZER_REQ29`）。
const BASE: &str = "TYPE_REQ9";
/// 指す宣言が一つに決まらない名前の代わり（`plugins/language/spec/ir-spec.hozo` の `IRSpec.Missing`）。
const MISSING_SCALAR: &str = "$missing:scalar";
const MISSING_TYPE: &str = "$missing:type";
const MISSING_MODEL: &str = "$missing:model";
const MISSING_STATE: &str = "$missing:state";
const MISSING_EXCEPTION: &str = "$missing:exception";
const MISSING_MEMBER: &str = "$missing:member";
const MISSING_DECL: &str = "$missing:decl";

/// model の継承の誤りの診断のコード（`Requirement.ANALYZER_REQ31`）。
const INHERIT: &str = "TYPE_REQ10";
/// インデックスのキーの型の誤りの診断のコード（`Requirement.ANALYZER_REQ32`）。
const KEY: &str = "TYPE_REQ11";
/// 元の model にある名前のフィールドの診断のコード（`Requirement.ANALYZER_REQ33`）。
const ADDED: &str = "TYPE_REQ13";

/// `override` で変えられない型の診断のコード（`Requirement.ANALYZER_REQ37`）。
const CHANGE: &str = "TYPE_REQ14";
/// `override` の形の誤りの診断のコード（`Requirement.ANALYZER_REQ38`）。
const SHAPE: &str = "TYPE_REQ15";
/// 値を、有限に作れない宣言の循環の診断のコード（`Requirement.ANALYZER_REQ39`）。
const FINITE: &str = "TYPE_REQ18";
/// `Requirement.ANALYZER_REQ65`
const NARROWING: &str = "TYPE_REQ12";
/// model への参照でない exception の形の診断のコード（`Requirement.ANALYZER_REQ42`）。
const SHAPED: &str = "TYPE_REQ21";
/// `Requirement.ANALYZER_REQ54`
const RESULT: &str = "TYPE_REQ17";
/// `Requirement.ANALYZER_REQ57`
const TRANSITION: &str = "STATE_REQ4";
const MISSING_CLASSIFY: &str = "$missing:classify";
const MISSING_READ: &str = "$missing:read";
const MISSING_EFFECT: &str = "$missing:effect";
const MISSING_FN: &str = "$missing:fn";
const MISSING_DECORATOR: &str = "$missing:decorator";
/// `Requirement.ANALYZER_REQ44` の診断のコード
const SUBJECT: &str = "CLS_REQ3";
/// `Requirement.ANALYZER_REQ45` の診断のコード
const VALUELESS: &str = "CLS_REQ4";
/// `Requirement.ANALYZER_REQ46` の診断のコード
const STRAY: &str = "CLS_REQ5";
const REST: &str = "CLS_REQ7";
const NONE_CASE: &str = "CLS_REQ8";
const NARROWED: &str = "CLS_REQ6";
const UNDIVIDED: &str = "CLS_REQ11";
/// union のメンバーの誤りの診断のコード（`Requirement.ANALYZER_REQ35`）。
const MEMBER: &str = "UNION_REQ1";
/// 等しいリテラルの型のアームの診断のコード（`Requirement.ANALYZER_REQ36`）。
const LITERAL: &str = "UNION_REQ2";

/// IR の、名前空間 `namespace` の union の宣言（IR の順）。
fn unions<'a>(program: &'a Program, namespace: &str) -> Vec<&'a Union> {
    program
        .namespaces
        .iter()
        .filter(|space| space.name == namespace)
        .flat_map(|space| &space.decls)
        .filter_map(|decl| match decl {
            Decl::Union(union) => Some(union),
            _ => None,
        })
        .collect()
}

/// IR の、`name` の union（同じ名前は、先頭）。
fn union_named<'a>(program: &'a Program, name: &str) -> &'a Union {
    program
        .namespaces
        .iter()
        .flat_map(|space| &space.decls)
        .find_map(|decl| match decl {
            Decl::Union(union) if union.name == name => Some(union),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no union {name}"))
}

/// IR の、`name` の union の、`members` の `target`。
fn member_targets<'a>(program: &'a Program, name: &str) -> Vec<&'a str> {
    union_named(program, name)
        .members
        .iter()
        .map(|member| member.target.as_str())
        .collect()
}

/// IR の、名前空間 `namespace` の宣言の `name`（IR の順）。
fn decl_names<'a>(program: &'a Program, namespace: &str) -> Vec<&'a str> {
    program
        .namespaces
        .iter()
        .filter(|space| space.name == namespace)
        .flat_map(|space| &space.decls)
        .map(|decl| match decl {
            Decl::Scalar(scalar) => scalar.name.as_str(),
            Decl::Model(model) => model.name.as_str(),
            Decl::Union(union) => union.name.as_str(),
            Decl::State(state) => state.name.as_str(),
            Decl::Exception(exception) => exception.name.as_str(),
            Decl::Classify(classify) => classify.name.as_str(),
            Decl::Ambient(ambient) => ambient.name.as_str(),
            Decl::Read(read) => read.name.as_str(),
            Decl::Effect(effect) => effect.name.as_str(),
            Decl::Op(op) => op.name.as_str(),
            Decl::Decorator(decorator) => decorator.name.as_str(),
        })
        .collect()
}

/// IR の、名前空間 `namespace` のデコレータの宣言（IR の順）。
fn decorators<'a>(program: &'a Program, namespace: &str) -> Vec<&'a Decorator> {
    program
        .namespaces
        .iter()
        .filter(|space| space.name == namespace)
        .flat_map(|space| &space.decls)
        .filter_map(|decl| match decl {
            Decl::Decorator(decorator) => Some(decorator),
            _ => None,
        })
        .collect()
}

fn typed(types: Vec<Type>) -> ParamType {
    ParamType::Type(TypeParam { types })
}

fn by_classify(classify: &str) -> CaseKind {
    CaseKind {
        classify: Some(classify.to_string()),
        subject: None,
    }
}

fn by_subject(subject: Type) -> CaseKind {
    CaseKind {
        classify: None,
        subject: Some(subject),
    }
}

/// IR の、名前空間 `namespace` の op の宣言（IR の順）。
fn ops<'a>(program: &'a Program, namespace: &str) -> Vec<&'a Op> {
    program
        .namespaces
        .iter()
        .filter(|space| space.name == namespace)
        .flat_map(|space| &space.decls)
        .filter_map(|decl| match decl {
            Decl::Op(op) => Some(op),
            _ => None,
        })
        .collect()
}

fn named_read(read: &str) -> ReadRef {
    ReadRef::Named(NamedRead {
        read: read.to_string(),
    })
}

fn named_effect(effect: &str) -> EffectRef {
    EffectRef::Named(NamedEffect {
        effect: effect.to_string(),
    })
}

fn direct_effect(state: &str, operation: Operation) -> EffectRef {
    EffectRef::Direct(DirectEffect {
        state: state.to_string(),
        operation,
    })
}

/// IR の、名前空間 `namespace` の効果の宣言（IR の順）。
fn effects<'a>(program: &'a Program, namespace: &str) -> Vec<&'a Effect> {
    program
        .namespaces
        .iter()
        .filter(|space| space.name == namespace)
        .flat_map(|space| &space.decls)
        .filter_map(|decl| match decl {
            Decl::Effect(effect) => Some(effect),
            _ => None,
        })
        .collect()
}

/// 組み込みの効果の、`target` と `writes`。
fn builtin(state: &str, operation: Operation) -> (Option<EffectTarget>, Option<Vec<String>>) {
    let target = EffectTarget::Builtin(BuiltinTarget {
        state: state.to_string(),
        operation,
    });
    (Some(target), Some(vec![state.to_string()]))
}

fn transition(of: &str, from: CaseSet, to: CaseSet) -> EffectTarget {
    EffectTarget::Transition(TransitionTarget {
        of: of.to_string(),
        from,
        to,
    })
}

fn listed(cases: &[&str]) -> CaseSet {
    CaseSet::Cases(ListedCases {
        cases: cases.iter().map(|case| case.to_string()).collect(),
    })
}

/// IR の、名前空間 `namespace` の read の宣言（IR の順）。
fn reads<'a>(program: &'a Program, namespace: &str) -> Vec<&'a Read> {
    program
        .namespaces
        .iter()
        .filter(|space| space.name == namespace)
        .flat_map(|space| &space.decls)
        .filter_map(|decl| match decl {
            Decl::Read(read) => Some(read),
            _ => None,
        })
        .collect()
}

/// IR の、名前空間 `namespace` の `ambient` の値の宣言（IR の順）。
fn ambients<'a>(program: &'a Program, namespace: &str) -> Vec<&'a Ambient> {
    program
        .namespaces
        .iter()
        .filter(|space| space.name == namespace)
        .flat_map(|space| &space.decls)
        .filter_map(|decl| match decl {
            Decl::Ambient(ambient) => Some(ambient),
            _ => None,
        })
        .collect()
}

/// IR の、名前空間 `namespace` の state の宣言（IR の順）。
fn states<'a>(program: &'a Program, namespace: &str) -> Vec<&'a State> {
    program
        .namespaces
        .iter()
        .filter(|space| space.name == namespace)
        .flat_map(|space| &space.decls)
        .filter_map(|decl| match decl {
            Decl::State(state) => Some(state),
            _ => None,
        })
        .collect()
}

/// IR の、名前空間 `namespace` の exception の宣言（IR の順）。
fn exceptions<'a>(program: &'a Program, namespace: &str) -> Vec<&'a Exception> {
    program
        .namespaces
        .iter()
        .filter(|space| space.name == namespace)
        .flat_map(|space| &space.decls)
        .filter_map(|decl| match decl {
            Decl::Exception(exception) => Some(exception),
            _ => None,
        })
        .collect()
}

/// IR の、名前 `name` の classify の宣言。
fn classify_named<'a>(program: &'a Program, name: &str) -> &'a Classify {
    program
        .namespaces
        .iter()
        .flat_map(|space| &space.decls)
        .find_map(|decl| match decl {
            Decl::Classify(classify) if classify.name == name => Some(classify),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no classify {name}"))
}

/// classify のケースごとの、`as` の `state`、`by`、`type`。
fn typings(classify: &Classify) -> Vec<Vec<(Option<&str>, NarrowBy, Type)>> {
    classify
        .cases
        .iter()
        .map(|case| {
            case.as_
                .iter()
                .map(|typing| {
                    (
                        typing.state.as_deref(),
                        typing.by.clone(),
                        typing.type_.clone(),
                    )
                })
                .collect()
        })
        .collect()
}

/// コード `code` の診断の、始まりの行。
fn lines_of(content: &str, code: &str) -> Vec<i64> {
    parse_with(&[(PATH, content)], &[])
        .iter()
        .filter(|d| d.code == code)
        .map(|d| d.range.as_ref().expect("a range").start.line)
        .collect()
}

/// 仕様 `content` の診断の、コードと、範囲の文字の並び（一行の中）を、位置の順に。
fn marked(content: &str) -> Vec<(String, String)> {
    let found = parse_with(&[(PATH, content)], &[]);
    let texts = found.iter().map(|d| {
        let range = d.range.as_ref().expect("a range");
        assert_eq!(range.start.line, range.end.line);
        let line = content
            .lines()
            .nth(range.start.line as usize - 1)
            .expect("a line");
        let text = line.chars().skip(range.start.col as usize - 1);
        let text = text.take((range.end.col - range.start.col) as usize);
        (d.code.clone(), text.collect())
    });
    texts.collect()
}

/// `marked` のうち、コード `code` のもの。
fn coded_marks(content: &str, code: &str) -> Vec<(String, String)> {
    let found = marked(content).into_iter();
    found.filter(|(found, _)| found == code).collect()
}

fn marks(wants: &[(&str, &str)]) -> Vec<(String, String)> {
    let owned = wants
        .iter()
        .map(|(code, text)| (code.to_string(), text.to_string()));
    owned.collect()
}

/// 型の組に使う宣言。
const SETS: &str = "model M { id: string; } model N { id: string; } model Sub extends M { } scalar Email extends string; scalar Work extends Email; ambient scalar Element; ambient scalar Button extends Element; union Page { Ready: M; Missing: N; } union Word { Any: string; Fixed: \"x\"; } union Outer { In: Page; Other: N; } union Sev { E: \"error\"; W: \"warning\"; } union Mixed { Count: int; Items: string[]; } union Holed { A: Nope; B: N; } scalar Lost extends Nope; scalar Ring extends Loop; scalar Loop extends Ring; classify K of M { A; B; } classify L of M { A; X; } classify T of string { P; Q; } union Tagged { Hot: M on K.A | K.B; Plain: N; }";

/// 組 `(S, T)` ごとに、`classify … of S { A: S as T; }` を書き、コード `code` の診断になった組の番号を返す。
fn judged(pairs: &[(&str, &str)], code: &str) -> Vec<usize> {
    let mut content = format!("namespace a {{\n{SETS}\n");
    for (at, (whole, part)) in pairs.iter().enumerate() {
        content.push_str(&format!(
            "classify C{at} of {whole} {{ A: {whole} as {part}; }}\n"
        ));
    }
    content.push_str("}\n");
    lines_of(&content, code)
        .into_iter()
        .map(|line| (line - 3) as usize)
        .collect()
}

/// 分類の宣言 `classifies` を、決まった宣言の後ろに書いた仕様。
fn classified(classifies: &str) -> String {
    format!(
        "namespace a {{\n  model M {{ id: string; }}\n  model N {{ id: string; }}\n  model O {{ id: string; }}\n  union Page {{ Ready: M; Missing: N; Broken: O; }}\n  state carts: list<M>;\n  state token: nullable<string>;\n  state other: nullable<string>;\n  state p: single<Page>;\n  state q: single<Page>;\n  fn find(): M?;\n  fn quiet();\n  fn gone(): never;\n  read fn peek(): string? reads token;\n  exception Failed;\n  exception Broken;\n  exception Lost;\n  union Transport {{ Broken; Lost; }}\n  {classifies}\n}}\nnamespace b {{ fn lookup(): a.M; state far: single<string>; }}\n"
    )
}

/// 説明のないアームの IR。
fn arm(name: &str, type_: Type, span: Span) -> UnionArm {
    UnionArm {
        name: name.to_string(),
        type_,
        description: None,
        span,
    }
}

/// IR の、名前空間 `namespace` の model の宣言（IR の順）。
fn models<'a>(program: &'a Program, namespace: &str) -> Vec<&'a Model> {
    program
        .namespaces
        .iter()
        .filter(|space| space.name == namespace)
        .flat_map(|space| &space.decls)
        .filter_map(|decl| match decl {
            Decl::Model(model) => Some(model),
            _ => None,
        })
        .collect()
}

/// 説明もデコレータもないフィールドの IR。
fn field(name: &str, type_: Type, span: Span) -> Field {
    Field {
        name: name.to_string(),
        description: None,
        type_,
        decorators: vec![],
        span,
    }
}

fn field_names(model: &Model) -> Vec<&str> {
    model
        .fields
        .iter()
        .map(|field| field.name.as_str())
        .collect()
}

fn extends(base: &str, removed: &[&str], overridden: &[&str]) -> ModelExtends {
    let owned = |names: &[&str]| names.iter().map(|name| (*name).to_string()).collect();
    ModelExtends {
        base: base.to_string(),
        removed: owned(removed),
        overridden: owned(overridden),
    }
}

/// 仕様のファイル `files` と、語彙のファイル `vocabulary` から、op `analyze` が返すもの。
fn analyzed(files: &[(&str, &str)], vocabulary: &[(&str, &str)]) -> Analysis {
    match hozo_analyzer::ops().analyze(&source_files(files), &source_files(vocabulary)) {
        Ok(analysis) => analysis,
        Err(err) => panic!("want the analysis, got {err}"),
    }
}

/// IR の、名前空間 `namespace` の、`name` の宣言の `decorators`（同じ名前は、先頭）。
fn applications<'a>(program: &'a Program, namespace: &str, name: &str) -> &'a [Application] {
    let found = program
        .namespaces
        .iter()
        .filter(|space| space.name == namespace)
        .flat_map(|space| &space.decls)
        .map(|decl| match decl {
            Decl::Scalar(decl) => (&decl.name, &decl.decorators),
            Decl::Model(decl) => (&decl.name, &decl.decorators),
            Decl::Union(decl) => (&decl.name, &decl.decorators),
            Decl::State(decl) => (&decl.name, &decl.decorators),
            Decl::Exception(decl) => (&decl.name, &decl.decorators),
            Decl::Classify(decl) => (&decl.name, &decl.decorators),
            Decl::Ambient(decl) => (&decl.name, &decl.decorators),
            Decl::Read(decl) => (&decl.name, &decl.decorators),
            Decl::Effect(decl) => (&decl.name, &decl.decorators),
            Decl::Op(decl) => (&decl.name, &decl.decorators),
            Decl::Decorator(decl) => (&decl.name, &decl.decorators),
        })
        .find(|(known, _)| *known == name);
    match found {
        Some((_, decorators)) => decorators,
        None => panic!("want the declaration {name}"),
    }
}

/// IR の、名前空間 `namespace` の、`name` の宣言の、引数の `decorators`（書いた順）。
fn param_applications<'a>(
    program: &'a Program,
    namespace: &str,
    name: &str,
) -> Vec<&'a [Application]> {
    let params = program
        .namespaces
        .iter()
        .filter(|space| space.name == namespace)
        .flat_map(|space| &space.decls)
        .find_map(|decl| match decl {
            Decl::Exception(decl) if decl.name == name => Some(&decl.params),
            Decl::Read(decl) if decl.name == name => Some(&decl.params),
            Decl::Effect(decl) if decl.name == name => Some(&decl.params),
            Decl::Op(decl) if decl.name == name => Some(&decl.params),
            _ => None,
        });
    match params {
        Some(params) => params
            .iter()
            .map(|param| param.decorators.as_slice())
            .collect(),
        None => panic!("want the declaration {name} with parameters"),
    }
}

/// `needle` の頭の、`width` 文字の位置。
fn head_span(content: &str, needle: &str, width: i64) -> Span {
    let whole = span_of(PATH, content, needle);
    let end = Pos {
        line: whole.start.line,
        col: whole.start.col + width,
    };
    Span { end, ..whole }
}

/// `needle` の頭の `@tag()` の、デコレータ `decorator` の適用。
fn tagged(decorator: &str, content: &str, needle: &str) -> Application {
    Application {
        decorator: decorator.to_string(),
        via: None,
        args: Vec::new(),
        span: head_span(content, needle, 6),
    }
}

/// IR の、名前空間 `a` の、`name` の op の本体の文（同じ名前は、先頭）。
fn body_of(program: &Program, name: &str) -> Vec<Statement> {
    let found = ops(program, "a").into_iter().find(|op| op.name == name);
    let op = found.unwrap_or_else(|| panic!("want the op {name}"));
    let body = op.body.as_ref();
    body.unwrap_or_else(|| panic!("want a body of {name}"))
        .statements
        .clone()
}

/// 値の、短い書き方。
fn said_atom(atom: &Atom) -> String {
    match atom {
        Atom::Name(atom) => format!("name {}", atom.path.join(".")),
        Atom::State(atom) => format!("state {} [{}]", atom.state, atom.path.join(".")),
        Atom::Ambient(atom) => format!("ambient {} [{}]", atom.ambient, atom.path.join(".")),
        Atom::Caught(atom) => format!(
            "caught {} [{}] of [{}]",
            atom.name,
            atom.path.join("."),
            atom.exceptions.join(", ")
        ),
        Atom::Literal(atom) => told(&ArgValue::Literal(LiteralValue {
            literal: atom.literal.clone(),
        })),
        Atom::None(_) => "none".to_string(),
        Atom::Record(atom) => {
            let fields = atom
                .fields
                .iter()
                .map(|field| format!("{}: {}", field.name, said_atom(&field.value)));
            format!("{{{}}}", fields.collect::<Vec<_>>().join(", "))
        }
        Atom::List(atom) => {
            let items = atom.items.iter().map(|item| said_atom(&item.value));
            format!("[{}]", items.collect::<Vec<_>>().join(", "))
        }
        Atom::Coalesce(atom) => {
            format!(
                "({} ?? {})",
                said_atom(&atom.value),
                said_atom(&atom.fallback)
            )
        }
    }
}

fn said_args(args: &[CallArg]) -> String {
    let args = args
        .iter()
        .map(|arg| format!("{}: {}", arg.param, said_atom(&arg.value)));
    args.collect::<Vec<_>>().join(", ")
}

/// 呼び出しの、短い書き方。
fn said_call(call: &Call) -> String {
    assert_eq!(call.bound, Vec::new());
    let callee = match &call.callee {
        Callee::Op(callee) => format!("op {}", callee.op),
        Callee::Read(callee) => format!("read {}", callee.read),
        Callee::Effect(callee) => match &callee.effect {
            EffectRef::Named(effect) => format!("effect {}", effect.effect),
            EffectRef::Direct(effect) => format!("{:?} {}", effect.operation, effect.state),
        },
        Callee::Proceed(_) => "proceed".to_string(),
    };
    format!("{callee}({})", said_args(&call.args))
}

fn said_throw(throw: &ThrowBody) -> String {
    let caught = match &throw.caught {
        Some(caught) => format!(" caught {caught}"),
        None => String::new(),
    };
    format!(
        "throw {:?}{caught}({})",
        throw.exception,
        said_args(&throw.args)
    )
}

/// `match` の、短い書き方。
fn said_match(found: &Match) -> String {
    let subject = match &found.subject {
        MatchSubject::Value(subject) => said_atom(&subject.atom),
        MatchSubject::Classify(_) => "owned".to_string(),
        MatchSubject::Caught(subject) => format!("caught {}", subject.name),
    };
    let arms = found.arms.iter().map(|arm| {
        let body = match &arm.body {
            ArmBody::Call(body) => said_call(&body.call),
            ArmBody::Atom(body) => said_atom(&body.atom),
            ArmBody::None(_) => "none body".to_string(),
            ArmBody::Throw(body) => said_throw(body),
            ArmBody::Block(body) => {
                let value = match &body.value {
                    Some(value) => format!(" value {}", said_expr(value)),
                    None => String::new(),
                };
                let never = if body.never { " never" } else { "" };
                format!(
                    "block{never} {{ {} }}{value}",
                    said(&body.statements).join("; ")
                )
            }
        };
        let else_ = if arm.else_ { "else " } else { "" };
        format!("{else_}{} => {body}", arm.cases.join(", "))
    });
    format!(
        "match {subject} by {} {{ {} }}",
        found.classify,
        arms.collect::<Vec<_>>().join(" | ")
    )
}

fn said_expr(expr: &Expr) -> String {
    match expr {
        Expr::Call(expr) => said_call(&expr.call),
        Expr::Match(expr) => said_match(&expr.match_),
        Expr::Atom(expr) => said_atom(&expr.atom),
    }
}

/// 文の、短い書き方。位置と、`Requirement.ANALYZER_REQ66`、`Requirement.ANALYZER_REQ67` の項目は、入らない。`Call.bound` が、
/// 空であることを、確かめる。
fn said(statements: &[Statement]) -> Vec<String> {
    let each = |statement: &Statement| match statement {
        Statement::Val(found) => {
            let expr = match &found.expr {
                Some(expr) => format!(" = {}", said_expr(expr)),
                None => String::new(),
            };
            let collected = if found.collected { " collected" } else { "" };
            format!("val {}{expr}{collected}", found.name)
        }
        Statement::Assign(found) => {
            format!("{} = {}", found.name, said_expr(&found.expr))
        }
        Statement::Collect(found) => {
            format!("{} collect {}", found.name, said_expr(&found.expr))
        }
        Statement::Return(found) => {
            format!("return {}", said_expr(&found.expr))
        }
        Statement::Call(found) => said_call(&found.call),
        Statement::Match(found) => said_match(&found.match_),
        Statement::Disjoint(found) => {
            let arms = found.arms.iter().map(|arm| {
                let block = if arm.block { "block " } else { "" };
                format!("{block}{{ {} }}", said(&arm.statements).join("; "))
            });
            format!("disjoint {}", arms.collect::<Vec<_>>().join(" | "))
        }
        Statement::For(found) => {
            let disjoint = if found.disjoint { "disjoint " } else { "" };
            format!(
                "{disjoint}for {} of {} {{ {} }}",
                found.var,
                said_atom(&found.of),
                said(&found.body).join("; ")
            )
        }
        Statement::Try(found) => {
            let never = if found.catch.never { " never" } else { "" };
            format!(
                "try {{ {} }} catch {}{never} {{ {} }}",
                said(&found.body).join("; "),
                found.catch.name,
                said(&found.catch.body).join("; ")
            )
        }
        Statement::Throw(found) => said_throw(&found.throw),
    };
    statements.iter().map(each).collect()
}

/// 型の、短い書き方。
fn type_said(type_: &Type) -> String {
    match type_ {
        Type::Core(type_) => format!("{:?}", type_.name).to_lowercase(),
        Type::Ref(type_) => type_.target.clone(),
        Type::Optional(type_) => format!("{}?", type_said(&type_.of)),
        Type::Array(type_) => format!("{}[]", type_said(&type_.of)),
        Type::Case(type_) => format!(
            "({} on {}[{}])",
            type_said(&type_.of),
            type_.classify,
            type_.cases.join(",")
        ),
        Type::Literal(type_) => told(&ArgValue::Literal(LiteralValue {
            literal: type_.literal.clone(),
        })),
        Type::Never(_) => "never".to_string(),
    }
}

/// 値の中の `??` の型を、書いた順に。
fn coalesced(atom: &Atom, found: &mut Vec<String>) {
    match atom {
        Atom::Coalesce(atom) => {
            found.push(format!("?? {}", type_said(&atom.type_)));
            coalesced(&atom.value, found);
            coalesced(&atom.fallback, found);
        }
        Atom::Record(atom) => atom
            .fields
            .iter()
            .for_each(|field| coalesced(&field.value, found)),
        Atom::List(atom) => atom
            .items
            .iter()
            .for_each(|item| coalesced(&item.value, found)),
        _ => {}
    }
}

fn typed_call(call: &Call, found: &mut Vec<String>) {
    call.args
        .iter()
        .for_each(|arg| coalesced(&arg.value, found));
}

fn typed_match(matched: &Match, found: &mut Vec<String>) {
    if let MatchSubject::Value(subject) = &matched.subject {
        coalesced(&subject.atom, found);
    }
    for arm in &matched.arms {
        let narrowed = arm.narrowed.iter().map(|narrowing| match &narrowing.state {
            Some(state) => format!("{state}: {}", type_said(&narrowing.type_)),
            None => type_said(&narrowing.type_),
        });
        let narrowed: Vec<String> = narrowed.collect();
        found.push(
            format!("{} => {}", arm.cases.join(","), narrowed.join(", "))
                .trim_end()
                .to_string(),
        );
        match &arm.body {
            ArmBody::Call(body) => typed_call(&body.call, found),
            ArmBody::Atom(body) => coalesced(&body.atom, found),
            ArmBody::None(_) => {}
            ArmBody::Throw(body) => body
                .args
                .iter()
                .for_each(|arg| coalesced(&arg.value, found)),
            ArmBody::Block(body) => {
                typed_statements(&body.statements, found);
                if let Some(value) = &body.value {
                    typed_expr(value, found);
                }
            }
        }
    }
}

fn typed_expr(expr: &Expr, found: &mut Vec<String>) {
    match expr {
        Expr::Call(expr) => typed_call(&expr.call, found),
        Expr::Match(expr) => typed_match(&expr.match_, found),
        Expr::Atom(expr) => coalesced(&expr.atom, found),
    }
}

fn typed_statements(statements: &[Statement], found: &mut Vec<String>) {
    for statement in statements {
        match statement {
            Statement::Val(statement) => {
                found.push(match &statement.type_ {
                    Some(type_) => format!("val {}: {}", statement.name, type_said(type_)),
                    None => format!("val {}", statement.name),
                });
                if let Some(expr) = &statement.expr {
                    typed_expr(expr, found);
                }
            }
            Statement::Assign(statement) => typed_expr(&statement.expr, found),
            Statement::Collect(statement) => typed_expr(&statement.expr, found),
            Statement::Return(statement) => typed_expr(&statement.expr, found),
            Statement::Call(statement) => typed_call(&statement.call, found),
            Statement::Match(statement) => typed_match(&statement.match_, found),
            Statement::Disjoint(statement) => {
                statement
                    .arms
                    .iter()
                    .for_each(|arm| typed_statements(&arm.statements, found));
            }
            Statement::For(statement) => {
                found.push(format!(
                    "for {}: {}",
                    statement.var,
                    type_said(&statement.var_type)
                ));
                coalesced(&statement.of, found);
                typed_statements(&statement.body, found);
            }
            Statement::Try(statement) => {
                typed_statements(&statement.body, found);
                typed_statements(&statement.catch.body, found);
            }
            Statement::Throw(statement) => {
                statement
                    .throw
                    .args
                    .iter()
                    .for_each(|arg| coalesced(&arg.value, found));
            }
        }
    }
}

/// 型で決まる項目（`Requirement.ANALYZER_REQ66`）の、短い書き方を、書いた順に: `val 名前: 型`（型を持たなければ、`val 名前`）、
/// `for 変数: 型`、`?? 型`、`ケース => アームの narrowed`。
fn typings_in(statements: &[Statement]) -> Vec<String> {
    let mut found = Vec::new();
    typed_statements(statements, &mut found);
    found
}

/// 入るアームの、短い書き方。
fn arm_said(at: &str, arm: &Option<ArmRef>, found: &mut Vec<String>) {
    if let Some(arm) = arm {
        found.push(format!("{at} -> {}.{}", arm.union, arm.arm));
    }
}

fn placed_atom(atom: &Atom, found: &mut Vec<String>) {
    match atom {
        Atom::Record(atom) => {
            for field in &atom.fields {
                arm_said(&format!("field {}", field.name), &field.arm, found);
                placed_atom(&field.value, found);
            }
        }
        Atom::List(atom) => {
            found.push(format!("[] {}", type_said(&atom.type_)));
            for item in &atom.items {
                arm_said("item", &item.arm, found);
                placed_atom(&item.value, found);
            }
        }
        Atom::Coalesce(atom) => {
            arm_said("??", &atom.arm, found);
            placed_atom(&atom.value, found);
            placed_atom(&atom.fallback, found);
        }
        _ => {}
    }
}

fn placed_args(args: &[CallArg], found: &mut Vec<String>) {
    for arg in args {
        arm_said(&format!("arg {}", arg.param), &arg.arm, found);
        placed_atom(&arg.value, found);
    }
}

fn placed_match(matched: &Match, found: &mut Vec<String>) {
    if let MatchSubject::Value(subject) = &matched.subject {
        placed_atom(&subject.atom, found);
    }
    for arm in &matched.arms {
        arm_said(&format!("{} =>", arm.cases.join(",")), &arm.arm, found);
        match &arm.body {
            ArmBody::Call(body) => placed_args(&body.call.args, found),
            ArmBody::Atom(body) => placed_atom(&body.atom, found),
            ArmBody::None(_) => {}
            ArmBody::Throw(body) => placed_args(&body.args, found),
            ArmBody::Block(body) => {
                placed_statements(&body.statements, found);
                if let Some(value) = &body.value {
                    placed_expr(value, found);
                }
            }
        }
    }
}

fn placed_expr(expr: &Expr, found: &mut Vec<String>) {
    match expr {
        Expr::Call(expr) => placed_args(&expr.call.args, found),
        Expr::Match(expr) => placed_match(&expr.match_, found),
        Expr::Atom(expr) => placed_atom(&expr.atom, found),
    }
}

fn placed_statements(statements: &[Statement], found: &mut Vec<String>) {
    for statement in statements {
        match statement {
            Statement::Val(statement) => {
                arm_said(&format!("val {}", statement.name), &statement.arm, found);
                if let Some(expr) = &statement.expr {
                    placed_expr(expr, found);
                }
            }
            Statement::Assign(statement) => {
                arm_said(&format!("{} =", statement.name), &statement.arm, found);
                placed_expr(&statement.expr, found);
            }
            Statement::Collect(statement) => {
                arm_said(
                    &format!("{} collect", statement.name),
                    &statement.arm,
                    found,
                );
                placed_expr(&statement.expr, found);
            }
            Statement::Return(statement) => {
                arm_said("return", &statement.arm, found);
                placed_expr(&statement.expr, found);
            }
            Statement::Call(statement) => placed_args(&statement.call.args, found),
            Statement::Match(statement) => placed_match(&statement.match_, found),
            Statement::Disjoint(statement) => {
                for arm in &statement.arms {
                    placed_statements(&arm.statements, found);
                }
            }
            Statement::For(statement) => {
                placed_atom(&statement.of, found);
                placed_statements(&statement.body, found);
            }
            Statement::Try(statement) => {
                placed_statements(&statement.body, found);
                placed_statements(&statement.catch.body, found);
            }
            Statement::Throw(statement) => placed_args(&statement.throw.args, found),
        }
    }
}

/// 受ける側の型で決まる項目（`Requirement.ANALYZER_REQ67`）の、短い書き方を、書いた順に: 入るアームを持つ位置は、
/// `位置 -> union.アーム`（位置は、`val 名前`、`名前 =`、`名前 collect`、`return`、`arg 引数`、`field 項目`、`item`、`??`、
/// `ケース =>`）。並びのリテラルは、`[] 型`。
fn placings_in(statements: &[Statement]) -> Vec<String> {
    let mut found = Vec::new();
    placed_statements(statements, &mut found);
    found
}

/// 名前空間 `a` の宣言 `decls` の後ろに書いた、`returns` を返す op `run` の本体 `body` の、受ける側の型で決まる項目。
fn placed_run(decls: &str, params: &str, returns: &str, body: &str) -> Vec<String> {
    let content =
        format!("namespace a {{\n{decls}\n  fn run({params}): {returns} {{\n{body}\n  }}\n}}\n");
    placings_in(&body_of(&ir(&content), "a.run"))
}

/// 名前空間 `a` の宣言 `decls` の後ろに書いた op `run` の本体 `body` の、型で決まる項目。
fn typed_run(decls: &str, params: &str, body: &str) -> Vec<String> {
    let content =
        format!("namespace a {{\n{decls}\n  fn run({params}): void {{\n{body}\n  }}\n}}\n");
    typings_in(&body_of(&ir(&content), "a.run"))
}

fn calls_of_expr<'a>(expr: &'a Expr, found: &mut Vec<&'a Call>) {
    match expr {
        Expr::Call(expr) => found.push(&expr.call),
        Expr::Match(expr) => calls_of_match(&expr.match_, found),
        Expr::Atom(_) => {}
    }
}

fn calls_of_match<'a>(matched: &'a Match, found: &mut Vec<&'a Call>) {
    for arm in &matched.arms {
        match &arm.body {
            ArmBody::Call(body) => found.push(&body.call),
            ArmBody::Block(body) => {
                calls_of(&body.statements, found);
                if let Some(value) = &body.value {
                    calls_of_expr(value, found);
                }
            }
            ArmBody::Atom(_) | ArmBody::None(_) | ArmBody::Throw(_) => {}
        }
    }
}

/// 文の中の呼び出しを、書いた順に。
fn calls_of<'a>(statements: &'a [Statement], found: &mut Vec<&'a Call>) {
    for statement in statements {
        match statement {
            Statement::Val(statement) => {
                if let Some(expr) = &statement.expr {
                    calls_of_expr(expr, found);
                }
            }
            Statement::Assign(statement) => calls_of_expr(&statement.expr, found),
            Statement::Collect(statement) => calls_of_expr(&statement.expr, found),
            Statement::Return(statement) => calls_of_expr(&statement.expr, found),
            Statement::Call(statement) => found.push(&statement.call),
            Statement::Match(statement) => calls_of_match(&statement.match_, found),
            Statement::Disjoint(statement) => {
                for arm in &statement.arms {
                    calls_of(&arm.statements, found);
                }
            }
            Statement::For(statement) => calls_of(&statement.body, found),
            Statement::Try(statement) => {
                calls_of(&statement.body, found);
                calls_of(&statement.catch.body, found);
            }
            Statement::Throw(_) => {}
        }
    }
}

/// `bind` が埋める位置（`Requirement.ANALYZER_REQ69`）の、短い書き方を、呼び出しごとに、書いた順に:
/// `位置 <- state` を、`, ` でつないだもの。位置は、`path` を `.` でつないだもの。
fn bounds_in(statements: &[Statement]) -> Vec<String> {
    let mut calls = Vec::new();
    calls_of(statements, &mut calls);
    let said = |call: &&Call| {
        let bound = call
            .bound
            .iter()
            .map(|bound| format!("{} <- {}", bound.path.join("."), bound.state));
        bound.collect::<Vec<_>>().join(", ")
    };
    calls.iter().map(said).collect()
}

/// 名前空間 `space` の op `name` の本体の、`bind` が埋める位置。
fn bound_of(program: &Program, space: &str, name: &str) -> Vec<String> {
    let found = ops(program, space).into_iter().find(|op| op.name == name);
    let body = found.and_then(|op| op.body.as_ref()).expect("a body");
    bounds_in(&body.statements)
}

/// 名前空間 `space` の op `name` の、`signature.reads`（`Requirement.ANALYZER_REQ70`）。同じ名前の宣言は、書いた順に、どれも。
fn reads_of(program: &Program, space: &str, name: &str) -> Vec<Vec<String>> {
    let found = ops(program, space).into_iter().filter(|op| op.name == name);
    found.map(|op| op.signature.reads.clone()).collect()
}

/// 名前空間 `space` の op `name` の、`signature` の `exceptions`、`effects`（効果の宣言の名前か、`state.操作`）、`pure`。
/// 同じ名前の宣言は、書いた順に、どれも。
fn signed_of(program: &Program, space: &str, name: &str) -> Vec<(Vec<String>, Vec<String>, bool)> {
    let effect = |effect: &EffectRef| match effect {
        EffectRef::Named(effect) => effect.effect.clone(),
        EffectRef::Direct(effect) => {
            let operation = match effect.operation {
                Operation::Post => "post",
                Operation::Put => "put",
                Operation::Delete => "delete",
            };
            format!("{}.{operation}", effect.state)
        }
    };
    let found = ops(program, space).into_iter().filter(|op| op.name == name);
    found
        .map(|op| {
            let signature = &op.signature;
            let effects = signature.effects.iter().map(effect).collect();
            (signature.exceptions.clone(), effects, signature.pure)
        })
        .collect()
}

/// 名前空間 `space` の op `name` の、`signature` の `relations`（`例外/効果=状態`）と、`successEffects`（`効果=状態`）。
/// 効果は、効果の宣言の名前か、`state.操作`。同じ名前の宣言は、書いた順に、どれも。
fn states_of(program: &Program, space: &str, name: &str) -> Vec<(String, String)> {
    let effect = |effect: &EffectRef| match effect {
        EffectRef::Named(effect) => effect.effect.clone(),
        EffectRef::Direct(effect) => {
            let operation = match effect.operation {
                Operation::Post => "post",
                Operation::Put => "put",
                Operation::Delete => "delete",
            };
            format!("{}.{operation}", effect.state)
        }
    };
    let state = |state: &EffectState| match state {
        EffectState::Kept => "kept",
        EffectState::Prevented => "prevented",
        EffectState::Unknown => "unknown",
    };
    let found: Vec<&Op> = ops(program, space)
        .into_iter()
        .filter(|op| op.name == name)
        .collect();
    found
        .into_iter()
        .map(|op| {
            let signature = &op.signature;
            let relations: Vec<String> = signature
                .relations
                .iter()
                .map(|relation| {
                    format!(
                        "{}/{}={}",
                        relation.exception,
                        effect(&relation.effect),
                        state(&relation.state)
                    )
                })
                .collect();
            let success: Vec<String> = signature
                .success_effects
                .iter()
                .map(|success| format!("{}={}", effect(&success.effect), state(&success.state)))
                .collect();
            (relations.join(" "), success.join(" "))
        })
        .collect()
}

/// 引数の値の、短い書き方。
fn told(value: &ArgValue) -> String {
    match value {
        ArgValue::Literal(value) => match &value.literal {
            Literal::String(literal) => format!("{:?}", literal.value),
            Literal::Int(literal) => literal.value.to_string(),
            Literal::Float(literal) => format!("{:?}", literal.value),
            Literal::Boolean(literal) => literal.value.to_string(),
            Literal::Duration(literal) => format!("{}ns", literal.value),
        },
        ArgValue::Ref(value) => format!("ref {}", value.target),
        ArgValue::Refs(value) => format!("refs {}", value.targets.join(" | ")),
        ArgValue::Variant(value) => format!("variant {} {}", value.union, value.arm),
        ArgValue::Case(value) => format!("case {} {}", value.classify, value.case),
        ArgValue::List(value) => {
            let items: Vec<String> = value.items.iter().map(told).collect();
            format!("[{}]", items.join(", "))
        }
    }
}

/// 適用の、短い書き方: `decorator`、`via`、`args`（`span` は、入らない）。
fn bound(applications: &[Application]) -> Vec<String> {
    applications
        .iter()
        .map(|application| {
            let args: Vec<String> = application
                .args
                .iter()
                .map(|arg| format!("{}: {}", arg.param, told(&arg.value)))
                .collect();
            let via = match &application.via {
                Some(via) => format!(" via {via}"),
                None => String::new(),
            };
            format!("{}{via}({})", application.decorator, args.join(", "))
        })
        .collect()
}

/// IR の、名前空間 `namespace` の宣言の、`name` と `description`（IR の順）。
fn descriptions<'a>(program: &'a Program, namespace: &str) -> Vec<(&'a str, Option<&'a Doc>)> {
    program
        .namespaces
        .iter()
        .filter(|space| space.name == namespace)
        .flat_map(|space| &space.decls)
        .map(|decl| match decl {
            Decl::Scalar(decl) => (decl.name.as_str(), decl.description.as_ref()),
            Decl::Model(decl) => (decl.name.as_str(), decl.description.as_ref()),
            Decl::Union(decl) => (decl.name.as_str(), decl.description.as_ref()),
            Decl::State(decl) => (decl.name.as_str(), decl.description.as_ref()),
            Decl::Exception(decl) => (decl.name.as_str(), decl.description.as_ref()),
            Decl::Classify(decl) => (decl.name.as_str(), decl.description.as_ref()),
            Decl::Ambient(decl) => (decl.name.as_str(), decl.description.as_ref()),
            Decl::Read(decl) => (decl.name.as_str(), decl.description.as_ref()),
            Decl::Effect(decl) => (decl.name.as_str(), decl.description.as_ref()),
            Decl::Op(decl) => (decl.name.as_str(), decl.description.as_ref()),
            Decl::Decorator(decl) => (decl.name.as_str(), decl.description.as_ref()),
        })
        .collect()
}

/// IR の、名前空間 `namespace` の、`name` の宣言の `description`（同じ名前は、先頭）。
fn described<'a>(program: &'a Program, namespace: &str, name: &str) -> Option<&'a Doc> {
    let found = descriptions(program, namespace);
    match found.iter().find(|(known, _)| *known == name) {
        Some((_, doc)) => *doc,
        None => panic!("want the declaration {name}, got {found:?}"),
    }
}

/// `description` の `summary`（持たなければ、`None`）。
fn summary(doc: Option<&Doc>) -> Option<&str> {
    doc.map(|doc| doc.summary.as_str())
}

/// タグを持たない `Doc`。
fn prose(summary: &str, body: &str) -> Doc {
    Doc {
        summary: summary.to_string(),
        body: body.to_string(),
        params: Vec::new(),
        throws: Vec::new(),
        see: Vec::new(),
    }
}

fn doc_param(name: &str, text: &str) -> DocParam {
    DocParam {
        name: name.to_string(),
        text: text.to_string(),
    }
}

fn doc_throws(exception: &str, text: &str) -> DocThrows {
    DocThrows {
        exception: exception.to_string(),
        text: text.to_string(),
    }
}

/// 仕様のファイル一つ（`PATH`）の、診断のない IR。
fn clean_ir(content: &str) -> Program {
    let got = analyzed(&[(PATH, content)], &[]);
    assert_eq!(codes(&got.diagnostics), Vec::<&str>::new());
    got.program
}

/// 仕様のファイル一つ（`PATH`）の IR。
fn ir(content: &str) -> Program {
    analyzed(&[(PATH, content)], &[]).program
}

/// 効果の `name` と `row`（IR の順）。
fn rows<'a>(program: &'a Program, namespace: &str) -> Vec<(&'a str, Option<RowTransition>)> {
    effects(program, namespace)
        .into_iter()
        .map(|effect| (effect.name.as_str(), effect.row.clone()))
        .collect()
}

/// 行の遷移。`after` は、`classify` と `to`。
fn row(param: &str, after: Option<(&str, &str)>) -> RowTransition {
    RowTransition {
        param: param.to_string(),
        classify: after.map(|(classify, _)| classify.to_string()),
        to: after.map(|(_, to)| to.to_string()),
    }
}

/// IR の名前空間の名前（IR の順）。
fn spaces(program: &Program) -> Vec<&str> {
    program
        .namespaces
        .iter()
        .map(|space| space.name.as_str())
        .collect()
}

/// IR の、名前空間 `namespace` の scalar の宣言（IR の順）。
fn scalars<'a>(program: &'a Program, namespace: &str) -> Vec<&'a Scalar> {
    let found: Vec<&Namespace> = program
        .namespaces
        .iter()
        .filter(|space| space.name == namespace)
        .collect();
    assert_eq!(found.len(), 1, "namespace {namespace:?}: {program:?}");
    found[0]
        .decls
        .iter()
        .filter_map(|decl| match decl {
            Decl::Scalar(scalar) => Some(scalar),
            _ => None,
        })
        .collect()
}

/// 仕様のファイル一つの、グローバルの scalar の宣言の `base`（IR の順）。
fn bases(content: &str) -> Vec<Option<Type>> {
    scalars(&ir(content), "")
        .into_iter()
        .map(|scalar| scalar.base.clone())
        .collect()
}

/// `content` の中の、ちょうど一度だけ現れる `needle` の範囲の、IR の位置。
fn span_of(file: &str, content: &str, needle: &str) -> Span {
    let range = range_of(content, needle);
    Span {
        file: file.to_string(),
        start: Pos {
            line: range.start.line,
            col: range.start.col,
        },
        end: Pos {
            line: range.end.line,
            col: range.end.col,
        },
    }
}

/// `export` も `ambient` もない scalar の宣言の IR。
fn plain_scalar(name: &str, span: Span, base: Option<Type>) -> Scalar {
    Scalar {
        name: name.to_string(),
        description: None,
        decorators: vec![],
        span,
        project: None,
        exported: false,
        ambient: None,
        base,
    }
}

fn core_type(name: CoreName) -> Type {
    Type::Core(CoreType { name })
}

fn ref_type(target: &str) -> Type {
    Type::Ref(RefType {
        target: target.to_string(),
    })
}

fn array_type(of: Type) -> Type {
    Type::Array(Box::new(ArrayType { of }))
}

fn case_type(classify: &str, cases: &[&str], of: Type) -> Type {
    Type::Case(Box::new(CaseType {
        classify: classify.to_string(),
        cases: cases.iter().map(|case| case.to_string()).collect(),
        of,
    }))
}

fn optional_type(of: Type) -> Type {
    Type::Optional(Box::new(OptionalType { of }))
}

fn literal_type(literal: Literal) -> Type {
    Type::Literal(LiteralType { literal })
}

fn string_literal(value: &str) -> Type {
    literal_type(Literal::String(StringLiteral {
        value: value.to_string(),
    }))
}

/// 診断のコード（返した順）。
fn codes(diagnostics: &[Diagnostic]) -> Vec<&str> {
    diagnostics
        .iter()
        .map(|found| found.code.as_str())
        .collect()
}

/// 期待する診断一つ。重さは error。
#[derive(Clone, Copy)]
struct Want {
    code: &'static str,
    file: &'static str,
    at: At,
}

/// 期待する診断の位置。`needle` は、ファイルの中身に、ちょうど一度だけ現れる文字の並び。
#[derive(Clone, Copy)]
enum At {
    /// 範囲が、`needle` と同じ
    Token(&'static str),
    /// 範囲の始まりが、`needle` の始まり。終わりは、比べない
    Start(&'static str),
    /// 範囲の始まりが、この行。列は、比べない
    Line(i64),
    /// 範囲が、この行と列から始まる、この文字数（一行の中）
    Span(i64, i64, i64),
    /// 範囲が、ファイルの終わりの、長さのない位置
    EndOfFile,
    /// 位置は、比べない
    Anywhere,
}

/// 字句 `needle` を指す診断。
fn at(code: &'static str, needle: &'static str) -> Want {
    Want {
        code,
        file: PATH,
        at: At::Token(needle),
    }
}

/// `needle` から始まる診断。
fn starts(code: &'static str, needle: &'static str) -> Want {
    Want {
        code,
        file: PATH,
        at: At::Start(needle),
    }
}

/// `RES_REQ4` が分ける種類ごとの宣言（15 行）を持つ名前空間 `a` の頭に、`rest`（16 行目から。名前空間を閉じる `}` まで）を続けた仕様。
fn kinds(rest: &str) -> String {
    const HEAD: &str = concat!(
        "namespace a {\n",
        "  model M { id: string; }\n",
        "  scalar S extends string;\n",
        "  ambient scalar AS;\n",
        "  union V { Ready: M; }\n",
        "  exception E;\n",
        "  union XU { E; }\n",
        "  union EU { }\n",
        "  state sl: list<M>;\n",
        "  effect fn eff(m: M): effects sl.post;\n",
        "  union FU { eff; }\n",
        "  fn op1(m: M): M;\n",
        "  read fn rd(): M[] reads sl;\n",
        "  classify CV of M { A; B; }\n",
        "  decorator fn deco();\n",
    );
    format!("{HEAD}{rest}")
}

/// 行 `line` から始まる診断。
fn on_line(code: &'static str, line: i64) -> Want {
    Want {
        code,
        file: PATH,
        at: At::Line(line),
    }
}

/// 行 `line`、列 `col` から、`len` 文字を指す診断。`len` が 0 なら、長さのない位置。
fn spans(code: &'static str, line: i64, col: i64, len: i64) -> Want {
    Want {
        code,
        file: PATH,
        at: At::Span(line, col, len),
    }
}

/// 診断 `want` のファイルを、`file` にする。
fn in_file(want: Want, file: &'static str) -> Want {
    Want { file, ..want }
}

/// ファイルの終わりを指す診断。
fn at_end(code: &'static str) -> Want {
    Want {
        code,
        file: PATH,
        at: At::EndOfFile,
    }
}

/// 位置を比べない診断。
fn anywhere(code: &'static str) -> Want {
    Want {
        code,
        file: PATH,
        at: At::Anywhere,
    }
}

fn parse_files(files: &[(&str, &str)]) -> Vec<Diagnostic> {
    let files: Vec<SourceFile> = files
        .iter()
        .map(|(path, content)| SourceFile {
            path: (*path).to_string(),
            content: (*content).to_string(),
        })
        .collect();
    match hozo_analyzer::ops().parse(&files, &vec![]) {
        Ok(diagnostics) => diagnostics,
        Err(err) => panic!("want no error, got {err}"),
    }
}

/// パスと中身の組の並びを、ファイルの並びにする。
fn source_files(files: &[(&str, &str)]) -> Vec<SourceFile> {
    files
        .iter()
        .map(|(path, content)| SourceFile {
            path: (*path).to_string(),
            content: (*content).to_string(),
        })
        .collect()
}

/// 参照一つ: 書いた名前（ファイル、文字、行、列）と、指す宣言（ファイル、名前空間、名前、名前の行、列）。
fn reference(name: (&str, &str, i64, i64), target: (&str, &str, &str, i64, i64)) -> Reference {
    Reference {
        file: name.0.to_string(),
        name: token_at(name.1, name.2, name.3),
        target: Declared {
            file: target.0.to_string(),
            namespace: target.1.to_string(),
            name: token_at(target.2, target.3, target.4),
        },
    }
}

/// 文字 `text` の字句。位置は、行 `line` の、列 `col` から。
fn token_at(text: &str, line: i64, col: i64) -> Token {
    Token {
        text: text.to_string(),
        range: Range {
            start: Position { line, col },
            end: Position {
                line,
                col: col + i64::try_from(text.chars().count()).unwrap(),
            },
        },
    }
}

/// 仕様のファイル `files` と、語彙のファイル `vocabulary` から、op `references` が返すものが、`want`（返した順のまま）で
/// あることを確かめる。
fn assert_references(files: &[(&str, &str)], vocabulary: &[(&str, &str)], want: &[Reference]) {
    let got = match hozo_analyzer::ops().references(&source_files(files), &source_files(vocabulary))
    {
        Ok(references) => references,
        Err(err) => panic!("want the references, got {err}"),
    };
    assert_eq!(got, want, "files: {files:?}, vocabulary: {vocabulary:?}");
}

/// 仕様のファイル `files` と、語彙のファイル `vocabulary` を、一度に解析した診断。op `parse` が返した順のまま。
fn parse_with(files: &[(&str, &str)], vocabulary: &[(&str, &str)]) -> Vec<Diagnostic> {
    match hozo_analyzer::ops().parse(&source_files(files), &source_files(vocabulary)) {
        Ok(diagnostics) => diagnostics,
        Err(err) => panic!("want no error, got {err}"),
    }
}

/// 仕様のファイル `files` と、語彙のファイル `vocabulary` を、一度に解析した診断が、`wants`（ファイル、位置、コードの順。
/// 語彙のファイル `hozo:…` は、`spec/…` より前）であることを確かめる。`wants` の位置は、行と列で書く。
fn assert_with(files: &[(&str, &str)], vocabulary: &[(&str, &str)], wants: &[Want]) {
    assert_matches("", parse_with(files, vocabulary), wants);
}

/// `content` の中の、ちょうど一度だけ現れる `needle` の範囲。
fn range_of(content: &str, needle: &str) -> Range {
    let mut found = content.match_indices(needle);
    let (offset, _) = found
        .next()
        .unwrap_or_else(|| panic!("{needle:?} is not in {content:?}"));
    assert!(
        found.next().is_none(),
        "{needle:?} is in {content:?} more than once"
    );
    let start = position_at(content, offset);
    let end = position_at(content, offset + needle.len());
    Range { start, end }
}

/// バイトのオフセット `offset` の位置: 1 始まりの行と、コードポイントで数えた 1 始まりの列。
fn position_at(content: &str, offset: usize) -> Position {
    let before = &content[..offset];
    let line_start = before.rfind('\n').map_or(0, |newline| newline + 1);
    Position {
        line: i64::try_from(before.matches('\n').count()).unwrap() + 1,
        col: i64::try_from(before[line_start..].chars().count()).unwrap() + 1,
    }
}

/// 診断を、ファイル、位置、コードの順に並べる。位置のない診断は、そのファイルの先頭。
fn sorted(mut diagnostics: Vec<Diagnostic>) -> Vec<Diagnostic> {
    diagnostics.sort_by_key(|d| {
        (
            d.file.clone(),
            d.range
                .as_ref()
                .map(|range| (range.start.line, range.start.col)),
            d.code.clone(),
        )
    });
    diagnostics
}

/// 返った診断 `got` が、`wants`（位置の順）と、一つずつ合うことを確かめる。
fn assert_matches(content: &str, got: Vec<Diagnostic>, wants: &[Want]) {
    let got = sorted(got);
    assert_eq!(
        got.len(),
        wants.len(),
        "content: {content:?}\ndiagnostics: {got:#?}"
    );
    for (d, want) in got.iter().zip(wants) {
        let context = format!("content: {content:?}\ndiagnostic: {d:#?}");
        assert_eq!(d.severity, Severity::Error, "{context}");
        assert_eq!(d.code, want.code, "{context}");
        assert_eq!(d.file.as_deref(), Some(want.file), "{context}");
        let range = d
            .range
            .as_ref()
            .unwrap_or_else(|| panic!("the diagnostic has no range\n{context}"));
        match want.at {
            At::Token(needle) => assert_eq!(*range, range_of(content, needle), "{context}"),
            At::Start(needle) => {
                assert_eq!(range.start, range_of(content, needle).start, "{context}");
            }
            At::Line(line) => assert_eq!(range.start.line, line, "{context}"),
            At::Span(line, col, len) => {
                let want = Range {
                    start: Position { line, col },
                    end: Position {
                        line,
                        col: col + len,
                    },
                };
                assert_eq!(*range, want, "{context}");
            }
            At::EndOfFile => {
                let end = position_at(content, content.len());
                assert_eq!((&range.start, &range.end), (&end, &end), "{context}");
            }
            At::Anywhere => {}
        }
    }
}

/// ファイル一つ `content` を解析した診断が、`wants`（位置の順）であることを確かめる。
fn assert_diagnostics(content: &str, wants: &[Want]) {
    assert_matches(content, parse_files(&[(PATH, content)]), wants);
}

/// ファイルの並び `files`（パスと中身）を、一度に解析した診断が、`wants`（ファイル、位置、コードの順）であることを確かめる。
/// `wants` の位置は、行と列で書く（`spans`、`on_line`、`anywhere`）。
fn assert_files(files: &[(&str, &str)], wants: &[Want]) {
    assert_matches("", parse_files(files), wants);
}

/// 状態の宣言一つの、一行の `source`（`state s: 型;`）から、op `trees` が返す、状態の型。`range` は、[`no_range`] に替える
/// （`range` は、`Requirement.ANALYZER_REQ8` のケースで比べる）。
fn type_of(source: &str) -> TypeExpr {
    let file = SourceFile {
        path: PATH.to_string(),
        content: source.to_string(),
    };
    let trees = match hozo_analyzer::ops().trees(&file) {
        Ok(trees) => trees,
        Err(err) => panic!("{source}: want the trees, got {err}"),
    };
    match trees.as_slice() {
        [Tree::State(decl)] => unranged(&decl.type_),
        _ => panic!("{source}: want one state, got {trees:?}"),
    }
}

/// 一行の `source` の中の、`nth` 番目（0 始まり）の `text` の字句。
fn token(source: &str, text: &str, nth: usize) -> Token {
    let (offset, _) = source
        .match_indices(text)
        .nth(nth)
        .unwrap_or_else(|| panic!("{text:?} is not in {source:?} {} times", nth + 1));
    Token {
        text: text.to_string(),
        range: Range {
            start: position_at(source, offset),
            end: position_at(source, offset + text.len()),
        },
    }
}

/// 型の式: 頭 `prefix`、後ろの印 `suffixes`、絞り込みのケース `cases`。
fn type_expr(prefix: TypePrefix, suffixes: Vec<Token>, cases: Vec<Token>) -> TypeExpr {
    TypeExpr {
        prefix,
        suffixes,
        cases,
        range: no_range(),
    }
}

/// 後ろの印も、絞り込みもない、型の式。
fn plain(prefix: TypePrefix) -> TypeExpr {
    type_expr(prefix, vec![], vec![])
}

/// 型の式の頭: 形の語 `shape` と、中の型 `inner`。
fn shaped(shape: Token, inner: TypeExpr) -> TypePrefix {
    TypePrefix::Shaped(Box::new(ShapedType { shape, inner }))
}

/// op `trees` が、`source` から返す木が、`want`（木ごとの一行。書き方は `common`）で、木の字句が、どれも、`source` の、その
/// 位置にあることを確かめる。
fn assert_trees(source: &str, want: &[&str]) {
    let file = SourceFile {
        path: PATH.to_string(),
        content: source.to_string(),
    };
    let trees = match hozo_analyzer::ops().trees(&file) {
        Ok(trees) => trees,
        Err(err) => panic!("{source}: want the trees, got {err}"),
    };
    let lines: Vec<_> = trees.iter().map(|tree| shown(|s| s.tree(tree))).collect();
    let texts: Vec<&str> = lines.iter().map(|line| line.text.as_str()).collect();
    assert_eq!(texts, want, "source: {source:?}");
    for line in &lines {
        line.assert_in(source);
    }
}

/// `cases`（ケースの名前、ソース、期待する木）を、ケースにして走らせる。
fn tree_cases(t: &mut Suite, cases: &[(&str, &str, &[&str])]) {
    for (name, source, want) in cases {
        t.case(name, || assert_trees(source, want));
    }
}

/// op `trees` が、`source` から返す木の `range` が、木を書いた順に、`want`（`種類: ソースの、その範囲の文字`。種類は `common`）で
/// あることを確かめる。
fn assert_ranges(source: &str, want: &[&str]) {
    for range in want {
        let text = range.split_once(": ").map_or("", |(_, text)| text);
        assert!(source.contains(text), "{range:?} is not in {source:?}");
    }
    let file = SourceFile {
        path: PATH.to_string(),
        content: source.to_string(),
    };
    let trees = match hozo_analyzer::ops().trees(&file) {
        Ok(trees) => trees,
        Err(err) => panic!("{source}: want the trees, got {err}"),
    };
    let got: Vec<String> = trees
        .iter()
        .flat_map(|tree| shown(|s| s.tree(tree)).ranges(source))
        .collect();
    assert_eq!(got, want, "source: {source:?}");
}

/// op `trees` が、`source` から返す宣言の木の `range` が、木を書いた順に、`want`（`種類: ソースの、その範囲の文字`。種類は
/// `common`）であることを確かめる。
fn assert_spans(source: &str, want: &[&str]) {
    for span in want {
        let text = span.split_once(": ").map_or("", |(_, text)| text);
        assert!(source.contains(text), "{span:?} is not in {source:?}");
    }
    let file = SourceFile {
        path: PATH.to_string(),
        content: source.to_string(),
    };
    let trees = match hozo_analyzer::ops().trees(&file) {
        Ok(trees) => trees,
        Err(err) => panic!("{source}: want the trees, got {err}"),
    };
    let got: Vec<String> = trees
        .iter()
        .flat_map(|tree| shown(|s| s.tree(tree)).spans(source))
        .collect();
    assert_eq!(got, want, "source: {source:?}");
}

/// `cases`（ケースの名前、ソース、期待する宣言の木の `range`）を、ケース「範囲: 名前」にして走らせる。
fn span_cases(t: &mut Suite, cases: &[(&str, &str, &[&str])]) {
    for (name, source, want) in cases {
        t.case(&format!("範囲: {name}"), || assert_spans(source, want));
    }
}

/// 本体が `inner` の op `f` の、一行のソース。
fn op_source(inner: &str) -> String {
    format!("fn f() {{ {inner} }}\n")
}

/// `cases`（ケースの名前、op `f` の本体の中身、期待する本体の木）を、ケースにして走らせる。
fn body_cases(t: &mut Suite, cases: &[(&str, &str, &str)]) {
    for (name, inner, want) in cases {
        t.case(name, || {
            assert_trees(&op_source(inner), &[&format!("Op: f() {want}")]);
        });
    }
}

/// 一行の `source` の中の、`nth` 番目（0 から）の `needle` を指す、コード `code` の診断。
fn at_nth(code: &'static str, source: &str, needle: &str, nth: usize) -> Want {
    let (offset, _) = source
        .match_indices(needle)
        .nth(nth)
        .unwrap_or_else(|| panic!("{source:?} has no {needle:?} #{nth}"));
    let col = source[..offset].chars().count() + 1;
    spans(
        code,
        1,
        i64::try_from(col).unwrap(),
        i64::try_from(needle.chars().count()).unwrap(),
    )
}

/// 診断のケース一つ: ケースの名前、op `f` の本体の中身、SYN_REQ3 の診断が指す字句、RES_REQ1 の診断が指す名前。字句と
/// 名前は、それが、ソースの中で何番目か（0 から）を添える。
type FaultCase<'a> = (
    &'a str,
    &'a str,
    &'a [(&'a str, usize)],
    &'a [(&'a str, usize)],
);

/// `cases` を、ケースにして走らせる。期待する診断は、二つの並びを合わせて、位置、コードの順。
fn fault_cases(t: &mut Suite, cases: &[FaultCase]) {
    for (name, inner, faults, missing) in cases {
        t.case(name, || {
            let source = op_source(inner);
            let mut wants: Vec<Want> = faults
                .iter()
                .map(|(needle, nth)| at_nth(SYN, &source, needle, *nth))
                .chain(
                    missing
                        .iter()
                        .map(|(needle, nth)| at_nth(MISSING, &source, needle, *nth)),
                )
                .collect();
            wants.sort_by_key(|want| match want.at {
                At::Span(_, col, _) => (col, want.code),
                _ => unreachable!("at_nth は、At::Span を返す"),
            });
            assert_diagnostics(&source, &wants);
        });
    }
}

/// どの種類の宣言も、`main/spec/grammar.hozo` の生成規則のとおりに書いたファイル。
const WELL_FORMED: &str = r#"/** 注文の名前空間 */
namespace shop.orders {
  /** 注文 */
  @db.table("orders")
  export model Order extends Base {
    /** 番号 */
    id: string;
    @db.key override created;
    override hash: never;
    note: string?;
    tags: list<string>[];
    state: "open";
  }
  model Attrs { [name: string]: string[]; }
  export scalar Email extends string;
  union Result {
    /** 用意できた */
    Ready: { count: int; };
    Failed: Broken;
    shop.Offline;
  }
  state orders: list<Order>;
  ambient label: string;
  export ambient scalar Element;
  ambient scalar Anchor extends Element;
  export exception Broken(reason: string);
  exception Gone;
  read fn all(): Order[] reads orders;
  effect fn add(order: Order): effects orders.post;
  classify Size of Order { Small; Large; }
  @repeatable export decorator mark(name: string) for model, state;
  fn find(id: string): Order?;
  fn ping();
  export fn place(order: Order): Order throws Broken, Gone reads all effects add {
    val size = find(order.id);
    match (order by Size) {
      Small => add(order);
      else => throw Gone;
    };
    return order;
  }
  namespace inner {
    fn leaf();
  }
  bind orders to store.*;
}
fn global();
"#;

struct Analyzer;

impl Requirements for Analyzer {
    fn analyzer_req1(&self, t: &mut Suite) {
        t.case(
            "生成規則のとおりの並びに、字句と構文の診断はない: 診断は、宣言のない名前 db.table、Base、db.key、shop.Offline と、型の式に書いた例外 Broken、アームと名前だけのメンバーの混ざった union Result だけ",
            || {
                assert_diagnostics(
                    WELL_FORMED,
                    &[
                        at(MISSING, "db.table"),
                        spans(MISSING, 5, 30, 4),
                        at(MISSING, "db.key"),
                        spans(MEMBER, 16, 9, 6),
                        spans(REJECTED, 19, 13, 6),
                        at(MISSING, "shop.Offline"),
                    ],
                );
            },
        );
        t.case("空のファイルに、診断はない", || {
            assert_diagnostics("", &[]);
        });
        t.case("戻り値の型に、void を書ける", || {
            assert_diagnostics(
                "state s: list<int>;\neffect fn e(): void effects s.post;\n",
                &[],
            );
        });
        t.case("戻り値の型に、never を書ける", || {
            assert_diagnostics("fn f(): never;\n", &[]);
        });

        // 期待する位置は、順序を外した字句の範囲。字句が足りない所は、すぐ後ろの字句。本体の要素の並びの違反は、並びを外した
        // 要素の、最初の字句。
        let cases: &[(&str, &str, &'static str)] = &[
            (
                "model: フィールドの名前の後ろは、「:」",
                "model A { first second: int; }",
                "second",
            ),
            ("model: extends の後ろは、名前", "model A extends { }", "{"),
            (
                "model: extends を持つ model に、インデックスは書けない",
                "model A extends B { [key: string]: int; }",
                "[",
            ),
            (
                "union: その場で書く model に、インデックスは書けない",
                "union U { X: { [key: string]: int; }; }",
                "[",
            ),
            (
                "デコレータの適用の名前の、最後でない要素に、予約語は書けない",
                "@a.op.x\nfn f();\n",
                "a.op.x",
            ),
            (
                "model: フィールドの型に、never は書けない",
                "model A { f: never; }",
                "never",
            ),
            (
                "model: フィールドの型に、void は書けない",
                "model A { f: void; }",
                "void",
            ),
            (
                "model: 宣言の名前に、予約語は書けない",
                "model else { }",
                "else",
            ),
            (
                "model: インデックスのキーの名前の後ろは、「:」",
                "model A { [key string]: int; }",
                "string",
            ),
            ("scalar: 名前の後ろは、extends", "scalar S int;", "int"),
            (
                "scalar: ambient を書かなければ、extends は省けない",
                "scalar S;",
                ";",
            ),
            (
                "ambient の scalar: 名前の後ろは、extends か、文の終わり",
                "ambient scalar S: string;",
                ":",
            ),
            (
                "ambient の scalar: extends の後ろは、型",
                "ambient scalar S extends;",
                ";",
            ),
            (
                "ambient の scalar: scalar の後ろは、名前",
                "ambient scalar;",
                ";",
            ),
            (
                "ambient の scalar: export は、ambient の前にだけ書ける",
                "ambient export scalar S;",
                "export",
            ),
            (
                "ambient: 値の宣言に、export は書けない",
                "export ambient a: string;",
                "export",
            ),
            (
                "union: 名前の後ろは、「{」",
                "union U extends X { }",
                "extends",
            ),
            (
                "state: 名前の後ろは、「:」",
                "state s list<string>;",
                "list",
            ),
            (
                "state: export は書けない",
                "export state s: string;",
                "export",
            ),
            ("型: list の「<」の後ろは、型", "state s: list<>;", ">"),
            (
                "op: 引数の名前の後ろは、「:」",
                "namespace a {\n  fn f(x string);\n}\n",
                "string",
            ),
            ("op: 節の前は、「:」", "fn f() throws E;", "throws"),
            (
                "read: read の後ろは、fn",
                "read lookup(): M reads rows;",
                "lookup",
            ),
            (
                "effect: 名前の後ろは、引数の並び",
                "effect fn old: effects rows.post;",
                ":",
            ),
            ("bind: 名前の後ろは、to", "bind s other.*;", "other"),
            (
                "effect: 「:」の後ろは、戻り値の型か、throws か、effects",
                "effect fn add(): rows.post;",
                ";",
            ),
            (
                "effect: throws の後ろは、例外の名前",
                "effect fn add(): throws effects rows.post;",
                "effects",
            ),
            (
                "classify: 名前の後ろは、of",
                "classify Stage carts { }",
                "carts",
            ),
            (
                "decorator: 付ける先に、namespace は書けない",
                "decorator bad for namespace;",
                "namespace",
            ),
            (
                "配線: val の後ろは、名前",
                "fn f() {\n  val = g();\n}\n",
                "=",
            ),
            (
                "修飾: 説明のコメントは、デコレータの適用より前",
                "@m.k\n/** d */\nstate s: string;\n",
                "/** d */",
            ),
            (
                "宣言の頭の語でない語から始まる宣言",
                "condition Fresh of M;",
                "condition",
            ),
            (
                "字句が足りない所は、すぐ後ろの字句: 型のないフィールド",
                "model A { x: ; }",
                ";",
            ),
            (
                "字句が足りない所は、すぐ後ろの字句: 文の終わりのない、名前空間の最後の宣言",
                "namespace a {\n  state s: int\n}\n",
                "}",
            ),
            (
                "字句が足りない所は、すぐ後ろの字句: 空の、例外の引数の並び",
                "exception X();",
                ")",
            ),
            (
                "字句が足りない所は、すぐ後ろの字句: 「:」の後ろに、戻り値も節もない関数の型",
                "fn f():;",
                ";",
            ),
            (
                "並び: インデックスの後ろに、フィールドは書けない",
                "model A {\n  [key: string]: string;\n  x: int;\n}\n",
                "x",
            ),
            (
                "並び: op の本体に、throw の文は書けない",
                "fn g();\nfn f() {\n  g();\n  throw E;\n}\n",
                "throw",
            ),
            (
                "並び: catch のブロックの throw の文は、最後にだけ書ける",
                "fn g();\nfn h();\nfn f() {\n  try {\n    g();\n  } catch (e) {\n    throw e;\n    h();\n  }\n}\n",
                "throw",
            ),
            (
                "名前空間の頭: namespace の後ろは、名前",
                "namespace { }",
                "{",
            ),
            (
                "名前空間の頭: 名前の要素に、予約語は書けない",
                "namespace a.namespace { }",
                "a.namespace",
            ),
            (
                "核の印 @extern: op のほかの宣言の上には、書けない",
                "@extern(\"a\") model M { }",
                "extern",
            ),
            (
                "核の印 @extern: implicit fn の上には、書けない",
                "@extern(\"a\") implicit fn f();",
                "extern",
            ),
            (
                "核の印 @extern: 引数は、一行の文字列",
                "@extern(1) fn f();",
                "1",
            ),
            (
                "核の印 @extern: export の後ろには、書けない",
                "export @extern(\"a\") fn f();",
                "@",
            ),
            (
                "implicit fn: reads の節は、書けない",
                "implicit fn f(): reads s;",
                "reads",
            ),
            (
                "implicit fn: calls の節は、書けない",
                "implicit fn f(): calls g;",
                "calls",
            ),
            (
                "implicit fn: 本体は、書けない",
                "implicit fn f() {\n  g();\n}\n",
                "{",
            ),
            (
                "implicit read fn: reads の節は、書けない",
                "implicit read fn r(): int reads s;",
                "reads",
            ),
            (
                "implicit effect fn: effects の節は、書けない",
                "implicit effect fn e(): effects s.post;",
                "effects",
            ),
            (
                "implicit: 関数とデコレータのほかの宣言には、付けられない",
                "implicit model M { }",
                "implicit",
            ),
            (
                "op: implicit calls の節は、書けない",
                "fn f(): int implicit calls g;",
                "implicit",
            ),
            (
                "decorator fn: calls の節は、書けない",
                "decorator fn d(): calls g;",
                "calls",
            ),
            (
                "decorator: implicit は、for の形には付けられない",
                "implicit decorator x for op, model;",
                "implicit",
            ),
        ];
        for (name, content, token) in cases {
            t.case(name, || assert_diagnostics(content, &[at(SYN, token)]));
        }

        t.case(
            "核の印 @extern: 同じ op に、二度は書けない",
            || {
                assert_diagnostics(
                    "@extern(\"a\")\n@extern(\"b\") fn f();\n",
                    &[spans(SYN, 2, 2, 6)],
                );
            },
        );
        t.case("model: override の型に、void は書けない", || {
            assert_diagnostics(
                "model B extends A { override f: void; }",
                &[spans(MISSING, 1, 17, 1), at(SYN, "void")],
            );
        });
        t.case(
            "model: override の名前の後ろは、「:」か、文の終わり",
            || {
                assert_diagnostics(
                    "model B extends A { override first second; }",
                    &[spans(MISSING, 1, 17, 1), at(SYN, "second")],
                );
            },
        );
        t.case("並び: else のアームの後ろに、アームは書けない", || {
            assert_diagnostics("fn f(m: M) {\n  match (m by K) {\n    A => g();\n    else => none;\n    B => h();\n  };\n}\n", &[spans(MISSING, 1, 9, 1), spans(MISSING, 2, 15, 1), spans(MISSING, 3, 10, 1), at(SYN, "B")]);
        });
        t.case(
            "並び: else のアームだけの match は書けない",
            || {
                assert_diagnostics(
                    "fn f(m: M) {\n  match (m by K) {\n    else => g();\n  };\n}\n",
                    &[
                        spans(MISSING, 1, 9, 1),
                        spans(MISSING, 2, 15, 1),
                        at(SYN, "else"),
                    ],
                );
            },
        );
        t.case("classify: ケースの型の後ろは、as", || {
            assert_diagnostics(
                "classify K of M {\n  Found: find Other;\n}\n",
                &[spans(MISSING, 1, 15, 1), at(SYN, "Other")],
            );
        });
        t.case(
            "classify: ケースの名前に、予約語は書けない",
            || {
                assert_diagnostics(
                    "classify K of M {\n  A;\n  default;\n}\n",
                    &[spans(MISSING, 1, 15, 1), at(SYN, "default")],
                );
            },
        );
        t.case("列は、コードポイントで数える", || {
            let got = parse_files(&[(PATH, "/** 説明 */ model else { }")]);
            assert_eq!(got.len(), 1, "diagnostics: {got:#?}");
            assert_eq!(
                got[0].range,
                Some(Range {
                    start: Position { line: 1, col: 17 },
                    end: Position { line: 1, col: 21 },
                })
            );
        });
        t.case("並び: disjoint のアームは、二つ以上", || {
            assert_diagnostics(
                "fn f() {\n  disjoint {\n    g();\n  }\n}\n",
                &[spans(SYN, 4, 3, 1)],
            );
        });
        t.case(
            "字句が足りない所の後ろに、字句がなければ、ファイルの終わり",
            || {
                assert_diagnostics("state s: int", &[at_end(SYN)]);
            },
        );
        t.case(
            "ファイルの終わりは、最後の字句の後ろの、改行とコメントの後ろ",
            || {
                assert_diagnostics("state s: int\n\n// comment\n", &[spans(SYN, 4, 1, 0)]);
            },
        );
        t.case(
            "対の「}」のない名前空間の診断は、ファイルの終わり",
            || {
                assert_diagnostics("namespace a {\n  model M { }\n\n", &[spans(SYN, 4, 1, 0)]);
            },
        );
        t.case(
            "戻り値の型の「??」の後ろの「{」は、本体の始まり",
            || {
                assert_diagnostics(
                    "fn f(): M?? {\n  g();\n}\n",
                    &[spans(MISSING, 1, 9, 1), spans(MISSING, 2, 3, 1)],
                );
            },
        );
        t.case("op の戻り値の型に、void を書ける", || {
            assert_diagnostics("fn f(): void;\n", &[]);
        });
        t.case(
            "デコレータの適用の名前の、最後の要素は、予約語でよい",
            || {
                assert_diagnostics("@fn\nfn f();\n", &[spans(MISSING, 1, 2, 2)]);
                assert_diagnostics("@effects\nfn f();\n", &[spans(MISSING, 1, 2, 7)]);
            },
        );
        t.case(
            "デコレータの適用の引数に、true と false を書ける",
            || {
                assert_diagnostics("@m.k(true, false)\nfn f();\n", &[spans(MISSING, 1, 2, 3)]);
            },
        );
        t.case(
            "修飾したデコレータの適用の名前の、最後の要素は、予約語でよい: 名前全体が、一つの名前",
            || {
                assert_diagnostics("@x.http.default\nfn f();\n", &[spans(MISSING, 1, 2, 14)]);
                assert_diagnostics("@http.default\nfn f();\n", &[spans(MISSING, 1, 2, 12)]);
            },
        );
        t.case(
            "for の形のデコレータの宣言の、付ける先に、op と、ほかの先",
            || {
                assert_diagnostics("decorator m for op, model;\n", &[]);
            },
        );
        t.case(
            "前に export のある名前空間は、頭の違反",
            || {
                assert_diagnostics(
                    "export namespace c {\n  model M { first second: int; }\n}\n",
                    &[on_line(SYN, 1)],
                );
            },
        );
        for content in [
            "decorator m for op;\n",
            "decorator m(x: int) for op;\n",
            "decorator m;\n",
        ] {
            t.case(content.trim_end(), || {
                assert_diagnostics(content, &[on_line(SYN, 1)]);
            });
        }
        t.case(
            "catch のブロックの、最後の throw の文に、診断はない",
            || {
                assert_diagnostics(
                "fn f() {\n  try {\n    g();\n  } catch (e) {\n    h();\n    throw e;\n  }\n}\n",
                &[spans(MISSING, 3, 5, 1), spans(MISSING, 5, 5, 1)],
            );
            },
        );

        // 説明のコメントの中の、タグの違反（`main/spec/grammar.hozo`「ドキュメンテーションコメント」）。位置は、そのタグ。
        let tags: &[(&str, &str, &'static str)] = &[
            (
                "タグ: 文章のないデコレータのタグ",
                "/**\n * 説明\n * @note.mark\n */\nmodel M { id: string; }\n",
                "@note.mark",
            ),
            (
                "タグ: 名前が修飾された @param",
                "/**\n * @param a.b 説明\n */\nfn f(x: int);\n",
                "@param",
            ),
            (
                "タグ: 名前空間の説明のコメントに、デコレータのタグは書けない",
                "/**\n * 説明\n * @note.context 文章\n */\nnamespace a {\n}\n",
                "@note.context",
            ),
        ];
        for (name, content, tag) in tags {
            t.case(name, || assert_diagnostics(content, &[starts(SYN, tag)]));
        }
        t.case(
            "タグ: union のアームの説明のコメントに、デコレータのタグは書けない",
            || {
                assert_diagnostics(
                    "union U {\n  /**\n   * アーム\n   * @note.context 文章\n   */\n  X: M;\n}\n",
                    &[starts(SYN, "@note.context"), spans(MISSING, 6, 6, 1)],
                );
            },
        );
        t.case(
            "タグ: union のアームの説明のコメントに、文章のないデコレータのタグは書けない",
            || {
                assert_diagnostics(
                    "union U {\n  /**\n   * アーム\n   * @note.mark\n   */\n  X: M;\n}\n",
                    &[starts(SYN, "@note.mark"), spans(MISSING, 6, 6, 1)],
                );
            },
        );
        t.case(
            "タグ: 宣言の説明のコメントの、文章のあるデコレータのタグに、字句と構文の診断はない",
            || {
                assert_diagnostics(
                    "/**\n * 説明\n * @note.context 文章\n */\nmodel M { id: string; }\n",
                    &[spans(MISSING, 3, 5, 12)],
                );
            },
        );
        t.case(
            "診断のファイルは、誤りのあるファイル",
            || {
                let got = parse_files(&[
                    ("spec/a.hozo", "scalar S int;"),
                    ("spec/ok.hozo", "scalar T extends int;"),
                    ("spec/b.hozo", "state s list<string>;"),
                ]);
                let got = sorted(got);
                let files: Vec<Option<&str>> = got.iter().map(|d| d.file.as_deref()).collect();
                assert_eq!(files, vec![Some("spec/a.hozo"), Some("spec/b.hozo")]);
            },
        );
        let more: &[(&str, &str, &'static str)] = &[
            (
                "型: on の後ろのケースの名前の要素に、予約語は書けない",
                "state s: Order on Stage.model;",
                "Stage.model",
            ),
            (
                "デコレータの適用の引数に、true と false のほかの予約語は書けない",
                "@m.k(model)\nfn f();\n",
                "model",
            ),
            (
                "型: 頭が予約語の名前は、「.」で続けない",
                "state s: model.x;",
                "model",
            ),
            (
                "型: 要素に予約語のある名前は、型の名前にならない",
                "state s: res.op;",
                "res.op",
            ),
            ("型: on の後ろは、ケースの名前", "state s: Order on;", ";"),
            (
                "型: 絞り込みの「|」の後ろは、ケースの名前",
                "state s: Order on Stage.Accepted |;",
                ";",
            ),
            (
                "デコレータの適用: @ の後ろは、名前",
                "@(1)\nmodel M { id: string; }\n",
                "(",
            ),
            (
                "op: throws の後ろは、例外の名前: 本体の「{」",
                "fn f(): User throws {\n  g();\n}\n",
                "{",
            ),
            (
                "effect: 状態.操作 の後ろに、字句は続かない",
                "effect fn add(): effects users.post extra;",
                "extra",
            ),
            (
                "effect: 戻り値の型の後ろは、throws か effects",
                "effect fn add(): User users.post;",
                "users.post",
            ),
            (
                "effect: effects の後ろは、状態.操作 か、遷移",
                "effect fn add(): effects;",
                ";",
            ),
            (
                "effect: 遷移の、as の後ろのケースの後ろは、->",
                "effect fn move(): effects Checkout as Shopping;",
                ";",
            ),
            (
                "effect: 遷移の、-> の後ろは、ケースの名前か、any",
                "effect fn move(): effects Checkout as Shopping -> ;",
                ";",
            ),
            ("classify: of の後ろは、型", "classify K of { }", "{"),
            ("classify: 対象の後ろは、「{」", "classify K of carts;", ";"),
            (
                "classify: of の後ろの any の後ろは、exception",
                "classify K of any { }",
                "{",
            ),
            (
                "classify: 対象の「,」の後ろは、型",
                "classify K of carts, { }",
                "{",
            ),
            (
                "並び: フィールドの後ろに、インデックスは書けない",
                "model A {\n  x: int;\n  [key: string]: string;\n}\n",
                "[",
            ),
            (
                "並び: フィールドの後ろの、修飾を持つインデックスの診断は、修飾の最初の字句",
                "model A {\n  x: int;\n  /** d */ [key: string]: string;\n}\n",
                "/** d */",
            ),
            (
                "並び: extends を持つ model の、修飾を持つインデックスの診断は、修飾の最初の字句",
                "model A extends B {\n  /** d */ [key: string]: string;\n}\n",
                "/** d */",
            ),
        ];
        for (name, content, token) in more {
            t.case(name, || assert_diagnostics(content, &[at(SYN, token)]));
        }
        t.case(
            "並び: 二つ目のインデックスは、書けない",
            || {
                assert_diagnostics(
                    "model A {\n  [a: string]: int;\n  [b: string]: int;\n}\n",
                    &[spans(SYN, 3, 3, 1)],
                );
            },
        );
        // ケースの名前の後ろの型付け。分類の対象の M は、宣言がないので、RES_REQ1 も出る。
        let typings: &[(&str, &str, Want)] = &[
            (
                "classify: ケースの型付けの前は、「:」",
                "classify K of M {\n  A find as M;\n}\n",
                at(SYN, "find"),
            ),
            (
                "classify: 「:」の後ろは、型",
                "classify K of M {\n  A: ;\n}\n",
                at(SYN, ";"),
            ),
            (
                "classify: as の後ろは、型",
                "classify K of M {\n  A: find as;\n}\n",
                at(SYN, ";"),
            ),
            (
                "classify: 型付けの any の後ろは、exception",
                "classify K of M {\n  A: any as M;\n}\n",
                spans(SYN, 2, 10, 2),
            ),
            (
                "classify: 型付けの「,」の後ろは、型",
                "classify K of M {\n  A: find as M,;\n}\n",
                at(SYN, ";"),
            ),
        ];
        for (name, content, want) in typings {
            t.case(name, || {
                assert_diagnostics(content, &[spans(MISSING, 1, 15, 1), *want]);
            });
        }
        t.case(
            "decorator: for の形の、付ける先の後ろに、implicit calls のほかの節は書けない",
            || {
                assert_diagnostics("decorator m for model: throws E;\n", &[at(SYN, "throws")]);
            },
        );
        t.case(
            "decorator: for の形の、付ける先の後ろに、本体は書けない",
            || {
                assert_diagnostics("decorator m for model {\n  g();\n}\n", &[at(SYN, "{")]);
            },
        );
        t.case(
            "引数の並びの頭が「(」でなければ、その字句",
            || {
                assert_diagnostics("fn f a();\n", &[spans(SYN, 1, 6, 1)]);
                assert_trees("fn f a();\n", &[]);
            },
        );
        t.case("対の「)」のない引数の並び", || {
            assert_diagnostics("fn f(a: int;\n", &[spans(SYN, 1, 12, 1)]);
            assert_trees("fn f(a: int;\n", &[]);
        });
        t.case(
            "デコレータの適用で終わるファイルの診断は、ファイルの終わり",
            || {
                assert_diagnostics("@m(1)", &[at_end(SYN)]);
            },
        );
        t.case(
            "ファイルの終わりは、最後の字句の後ろの、改行で終わらないコメントの後ろ",
            || {
                assert_diagnostics("state s: int /* 捨てる */", &[at_end(SYN)]);
            },
        );
        // `main/spec/grammar.hozo`「予約語」の表の語は、名前の位置に書けない。
        for word in [
            "namespace",
            "model",
            "scalar",
            "union",
            "state",
            "fn",
            "op",
            "exception",
            "effect",
            "read",
            "classify",
            "decorator",
            "bind",
            "ambient",
            "export",
            "override",
            "extends",
            "of",
            "on",
            "to",
            "by",
            "for",
            "as",
            "effects",
            "reads",
            "throws",
            "prevents",
            "keeps",
            "catches",
            "recovers",
            "halts",
            "ignores",
            "any",
            "case",
            "val",
            "return",
            "match",
            "disjoint",
            "collect",
            "default",
            "else",
            "none",
            "throw",
            "try",
            "catch",
            "true",
            "false",
        ] {
            t.case(
                &format!("宣言の名前に、予約語は書けない: {word}"),
                || {
                    let len = i64::try_from(word.chars().count()).unwrap();
                    assert_diagnostics(&format!("state {word}: int;\n"), &[spans(SYN, 1, 7, len)]);
                },
            );
        }
        // 核の型と形の名前、文脈キーワード、予約語から外した語は、予約語でない。
        for word in [
            "string", "list", "never", "post", "outer", "field", "is", "const", "_x1",
        ] {
            t.case(
                &format!("予約語でない語は、宣言の名前に書ける: {word}"),
                || {
                    assert_diagnostics(&format!("state {word}: int;\n"), &[]);
                },
            );
        }
        // 名前でない字句（記号とリテラル）は、名前の位置に書けない。
        for text in [
            ")", ",", "@", "=", "<", ">", "?", "|", "=>", "->", "...", "1", "1.5", "\"x\"", "5m",
        ] {
            t.case(
                &format!("宣言の名前に、名前でない字句は書けない: {text}"),
                || {
                    let len = i64::try_from(text.chars().count()).unwrap();
                    assert_diagnostics(&format!("fn {text}();\n"), &[spans(SYN, 1, 4, len)]);
                },
            );
        }
        // 説明のコメントの中の、タグ（`main/spec/grammar.hozo`「ドキュメンテーションコメント」）。
        let more_tags: &[(&str, &str, &'static str)] = &[
            (
                "タグ: 名前のない @param",
                "/**\n * 説明\n * @param\n */\nfn f(x: int);\n",
                "@param",
            ),
            (
                "タグ: 説明のある @see",
                "/**\n * @see a.b 説明\n */\nfn f();\n",
                "@see",
            ),
            (
                "タグ: 名前空間の説明のコメントの、文章のないデコレータのタグ",
                "/**\n * 文章のないタグ\n * @note.mark\n */\nnamespace a {\n}\n",
                "@note.mark",
            ),
        ];
        for (name, content, tag) in more_tags {
            t.case(name, || assert_diagnostics(content, &[starts(SYN, tag)]));
        }
        t.case(
            "タグ: 説明のコメント一つが出す診断は、一つまで",
            || {
                assert_diagnostics(
                    "/**\n * @note.mark\n * @param\n */\nfn f();\n",
                    &[anywhere(SYN)],
                );
            },
        );
        t.case(
            "タグ: 形の正しいタグに、字句と構文の診断はない: @param、@throws、@see、文章のあるデコレータのタグ",
            || {
                assert_diagnostics(
                    "namespace a {\n  exception Gone;\n  fn b();\n}\n/**\n * 説明\n * @param id 番号\n * @throws a.Gone なくなった\n * @see a.b\n * @note.context 文章\n */\nfn f(id: string): throws a.Gone;\n",
                    &[spans(MISSING, 10, 5, 12)],
                );
            },
        );
        t.case(
            "タグ: 名前空間の説明のコメントにも、言語のタグは書ける",
            || {
                assert_diagnostics(
                    "/**\n * 説明\n * @see a.b\n */\nnamespace a {\n  fn b();\n}\n",
                    &[],
                );
            },
        );
        // 字句の読み（`main/spec/grammar.hozo`「リテラル」「識別子」）と、本体の要素と宣言の、終わりの字句。
        t.case(
            "小数のリテラルは、「.」の後ろに数字が要る: 「1.」は、整数と「.」",
            || {
                assert_diagnostics("model M { n: 1.; }\n", &[at(SYN, ".")]);
            },
        );
        t.case(
            "model: フィールドの名前に、export を書ける",
            || {
                assert_diagnostics("model M { export: int; }\n", &[]);
            },
        );
        t.case(
            "union: 名前だけのメンバーの、二つ目から後ろの要素に、予約語は書けない",
            || {
                assert_diagnostics("union U { a.else; }\n", &[at(SYN, "a.else")]);
            },
        );
        t.case("op: 引数の型に、丸括弧は書けない", || {
            assert_diagnostics("fn f(a: (int));\n", &[spans(SYN, 1, 9, 1)]);
        });
        t.case(
            "model: フィールドの終わりの「;」が足りなければ、本体を閉じる「}」",
            || {
                assert_diagnostics("model M { x: int }\n", &[at(SYN, "}")]);
            },
        );
        t.case(
            "model: 本体を閉じないまま、ファイルが終わる",
            || {
                assert_diagnostics("model M {\n", &[at_end(SYN)]);
            },
        );
        t.case(
            "model: 本体の、最後のフィールドの後ろで、ファイルが終わる",
            || {
                assert_diagnostics("model M { x: int;\n", &[at_end(SYN)]);
            },
        );
        t.case("ファイルの頭の、対のない「}」", || {
            assert_diagnostics("}\nfn g();\n", &[spans(SYN, 1, 1, 1)]);
        });
        t.case("名前空間の後ろの、対のない「}」", || {
            assert_diagnostics("namespace a {\n}\n}\nfn g();\n", &[spans(SYN, 3, 1, 1)]);
        });
        t.case("宣言の後ろの、対のない「}」", || {
            assert_diagnostics("fn f();\n}\nfn g();\n", &[spans(SYN, 2, 1, 1)]);
        });
        // 本体のない宣言の終端は `;`（`main/spec/grammar.hozo`「関数の宣言」「exception / effect / read」）。
        let unclosed_ends: &[(&str, &str, i64)] = &[
            ("op: 本体のない宣言の後ろの「}」", "fn f() }\n", 8),
            (
                "exception: 本体のない宣言の後ろの「}」",
                "exception E }\n",
                13,
            ),
        ];
        for (name, content, col) in unclosed_ends {
            t.case(name, || {
                assert_diagnostics(content, &[spans(SYN, 1, *col, 1)]);
            });
        }
        t.case(
            "デコレータの適用: 閉じない引数の並びの後ろの「;」",
            || {
                assert_diagnostics("@a.b(1;\nfn f();\n", &[spans(SYN, 1, 7, 1)]);
            },
        );
        t.case(
            "デコレータの適用: 閉じない引数の並びの後ろの、宣言の頭",
            || {
                assert_diagnostics("@a.b(1\nfn f(x: int);\n", &[spans(SYN, 2, 1, 2)]);
            },
        );
        t.case("タグ: 名前のない @throws", || {
            assert_diagnostics("/**\n * @throws\n */\nfn f();\n", &[starts(SYN, "@throws")]);
        });
    }

    fn analyzer_req2(&self, t: &mut Suite) {
        // `$` と、ASCII でない英字は、どの字句にもならない（`main/spec/grammar.hozo`「識別子」「記号」）。
        t.case("宣言の名前の位置の、読めない文字", || {
            assert_diagnostics("model $ { }", &[at(SYN, "$")]);
        });
        t.case("フィールドの中の、読めない文字", || {
            assert_diagnostics("model A { x $ int; }", &[at(SYN, "$")]);
        });
        t.case("型の位置の、ASCII でない英字", || {
            assert_diagnostics("state s: 型;", &[at(SYN, "型")]);
        });
        t.case(
            "全角の空白（U+3000）は、読めない字句",
            || {
                assert_diagnostics("model A\u{3000}{ }", &[at(SYN, "\u{3000}")]);
            },
        );
        t.case(
            "フォームフィード（U+000C）は、読めない字句",
            || {
                assert_diagnostics("model A\u{000C}{ }", &[at(SYN, "\u{000C}")]);
            },
        );
        t.case("スペース、タブ、LF、CR は、空白", || {
            assert_diagnostics("model A\t{\r\n  x: int;\r\n}\r\n", &[]);
        });
        t.case("effect の名前の位置の、読めない文字", || {
            assert_diagnostics("effect fn $(): effects users.post;", &[at(SYN, "$")]);
        });
        t.case(
            "デコレータの宣言の名前の位置の、読めない文字: 表に入らない",
            || {
                assert_diagnostics(
                    "decorator $ for model;\ndecorator $ for model;\n",
                    &[spans(SYN, 1, 11, 1), spans(SYN, 2, 11, 1)],
                );
            },
        );
        t.case(
            "classify の名前の位置の、読めない文字",
            || {
                assert_diagnostics("classify $ of carts { }", &[at(SYN, "$")]);
            },
        );
        t.case(
            "classify のケースの名前の位置の、読めない文字",
            || {
                assert_diagnostics(
                    "classify K of M {\n  $;\n}\n",
                    &[spans(MISSING, 1, 15, 1), at(SYN, "$")],
                );
            },
        );
        t.case("配線の文の中の、読めない文字", || {
            assert_diagnostics("fn f() {\n  g($);\n}\n", &[at(SYN, "$")]);
        });
        let more: &[(&str, &str)] = &[
            ("型の、形の語の中の、読めない文字", "state s: list<$>;"),
            (
                "デコレータの適用の引数の、読めない文字",
                "@a.b($)\nmodel M { id: string; }\n",
            ),
            ("op の節の、読めない文字", "fn f(): User throws $;"),
            ("効果の宛先の、読めない文字", "effect fn add(): effects $;"),
            ("classify の対象の、読めない文字", "classify K of $ { }"),
            (
                "名前付きのデコレータの宣言の、読めない文字",
                "decorator alias = plain($);",
            ),
        ];
        for (name, content) in more {
            t.case(name, || assert_diagnostics(content, &[at(SYN, "$")]));
        }
        t.case(
            "classify のケースの型付けの、読めない文字",
            || {
                assert_diagnostics(
                    "classify K of M {\n  A: $ as M;\n}\n",
                    &[spans(MISSING, 1, 15, 1), at(SYN, "$")],
                );
            },
        );
        t.case(
            "配線の、アームの本体の、読めない文字",
            || {
                assert_diagnostics(
                    &op_source("match (x by K) { A => $; C => g(); }"),
                    &[
                        spans(MISSING, 1, 17, 1),
                        spans(MISSING, 1, 22, 1),
                        at(SYN, "$"),
                        spans(MISSING, 1, 40, 1),
                    ],
                );
            },
        );
        t.case(
            "配線の、disjoint のアームの、読めない文字",
            || {
                assert_diagnostics(
                    &op_source("disjoint { f($); g(); }"),
                    &[at(SYN, "$"), spans(MISSING, 1, 27, 1)],
                );
            },
        );

        // 数のリテラル（`main/spec/grammar.hozo`「リテラル」の `Int` と `Duration`）。数字に続く英字が、単位でないとき、
        // `-` の付いた `Duration` は、字句として読めない。どこを指すかは、仕様が決めていないので、比べない。
        let numbers: &[(&str, &str)] = &[
            (
                "数字に、単位でない英字が続く並び",
                "@a.b(5x)\nmodel M { id: string; }\n",
            ),
            (
                "duration のリテラルに、「-」は付けられない",
                "@a.b(-5s)\nmodel M { id: string; }\n",
            ),
        ];
        for (name, content) in numbers {
            t.case(name, || assert_diagnostics(content, &[anywhere(SYN)]));
        }

        // 文字列のリテラルの、エスケープ（`main/spec/grammar.hozo`「リテラル」の `Escape`）。読めない文字列のどこを指すかは、
        // 仕様が決めていないので、比べない。
        t.case(
            "エスケープ: \\\"、\\\\、\\n、\\t、\\r は、文字列の中に書ける",
            || {
                assert_diagnostics("model M { s: \"a\\\"b\\\\c\\nd\\te\\rf\"; }\n", &[]);
            },
        );
        t.case(
            "エスケープ: \\u{16進数} は、文字列の中に書ける",
            || {
                assert_diagnostics("model M { s: \"ab\\u{1F600}c\\u{41}\"; }\n", &[]);
            },
        );
        let escapes: &[(&str, &str)] = &[
            (
                "エスケープ: \\ の後ろに、エスケープの文字でない文字",
                "model M { s: \"a\\xb\"; }\n",
            ),
            (
                "エスケープ: \\u{ } の中に、16進数がない",
                "model M { s: \"a\\u{}b\"; }\n",
            ),
            (
                "エスケープ: \\u の後ろに、「{」がない",
                "model M { s: \"a\\ux1}\"; }\n",
            ),
            (
                "エスケープ: \\u{ } の中に、16進数でない文字",
                "model M { s: \"a\\u{41x}\"; }\n",
            ),
        ];
        for (name, content) in escapes {
            t.case(name, || assert_diagnostics(content, &[anywhere(SYN)]));
        }

        // 複数行の文字列（`main/spec/grammar.hozo`「リテラル」の `TextBlock`）。読めない並びのどこを指すかは、仕様が決めて
        // いないので、比べない。
        let blocks: &[(&str, &str)] = &[
            (
                "TextBlock: 中身の行は、字下げで始まる。空白だけの行は、字下げより短くてよい",
                "model M {\n  s: \"\"\"\n    a\n      b\n  \n    \"\"\";\n}\n",
            ),
            (
                "TextBlock: 開きの後ろの空白と、タブの字下げと、空白だけの行のタブ",
                "model M {\n  s: \"\"\"  \n\t\ta\n\t\n\t\t\"\"\";\n}\n",
            ),
            (
                "TextBlock: 改行の \\r\\n と、空の行",
                "model M {\r\n  s: \"\"\"\r\n    a\r\n\r\n    \"\"\";\r\n}\r\n",
            ),
            (
                "TextBlock: 中身の行のない TextBlock",
                "model M {\n  s: \"\"\"\n    \"\"\";\n}\n",
            ),
            (
                "TextBlock: 中身の行の頭の、エスケープ",
                "model M {\n  s: \"\"\"\n  \\n\n  \"\"\";\n}\n",
            ),
            (
                "TextBlock: 中身の、エスケープと、\\\"\"\"",
                "model M {\n  s: \"\"\"\n    a\\n\\\"\"\"\n    \"\"\";\n}\n",
            ),
        ];
        for (name, content) in blocks {
            t.case(name, || assert_diagnostics(content, &[]));
        }
        let broken_blocks: &[(&str, &str)] = &[
            (
                "TextBlock: 開きの後ろに、空白のほかの文字",
                "model M {\n  s: \"\"\"x\n    a\n    \"\"\";\n}\n",
            ),
            (
                "TextBlock: 字下げで始まらない、空白だけでない行",
                "model M {\n  s: \"\"\"\n    a\n  b\n    \"\"\";\n}\n",
            ),
            (
                "TextBlock: 閉じの前に、空白のほかの文字",
                "model M {\n  s: \"\"\"\n    a\n    x\"\"\";\n}\n",
            ),
            (
                "TextBlock: 閉じの前に、空白のほかの文字（中身の行がない）",
                "model M {\n  s: \"\"\"\n    x\"\"\";\n}\n",
            ),
            (
                "TextBlock: 開きと同じ行の閉じ",
                "model M { s: \"\"\"a\"\"\"; }\n",
            ),
            (
                "TextBlock: エスケープでない \\",
                "model M {\n  s: \"\"\"\n    a\\x\n    \"\"\";\n}\n",
            ),
            (
                "TextBlock: 閉じないまま、ファイルが終わる",
                "state s: \"\"\"\n  a\n",
            ),
        ];
        for (name, content) in broken_blocks {
            t.case(name, || assert_diagnostics(content, &[anywhere(SYN)]));
        }
    }

    fn analyzer_req3(&self, t: &mut Suite) {
        t.case("64 ビット符号付きの範囲の端と、ナノ秒で収まる duration に、リテラルの診断はない", || {
            assert_diagnostics(
                "@m.between(-9223372036854775808, 9223372036854775807)\n@m.wait(9223372036s)\n@m.wait(106751d)\nfn f();\n",
                &[spans(MISSING, 1, 2, 9), spans(MISSING, 2, 2, 6), spans(MISSING, 3, 2, 6)],
            );
        });
        let cases: &[(&str, &str, &'static str)] = &[
            (
                "effect の引数の型の、範囲を超える整数",
                "effect fn add(n: 9223372036854775808): effects users.post;\n",
                "9223372036854775808",
            ),
            (
                "classify の対象の、範囲を超える整数",
                "classify Stage of 9223372036854775808 { }\n",
                "9223372036854775808",
            ),
            (
                "デコレータの引数の、上の端を超える整数",
                "@m.limit(9223372036854775808)\nfn f();\n",
                "9223372036854775808",
            ),
            (
                "デコレータの引数の、下の端を超える整数",
                "@m.limit(-9223372036854775809)\nfn f();\n",
                "-9223372036854775809",
            ),
            (
                "ナノ秒で範囲を超える、秒の duration",
                "@m.wait(9223372037s)\nfn f();\n",
                "9223372037s",
            ),
            (
                "ナノ秒で範囲を超える、日の duration",
                "@m.wait(106752d)\nfn f();\n",
                "106752d",
            ),
            (
                "リテラルの型の、範囲を超える整数",
                "model M {\n  n: 9223372036854775808;\n}\n",
                "9223372036854775808",
            ),
            (
                "配線の呼び出しの引数の、範囲を超える整数",
                "fn f() {\n  g(9223372036854775808);\n}\n",
                "9223372036854775808",
            ),
        ];
        for (name, content, literal) in cases {
            t.case(name, || assert_diagnostics(content, &[at(LIT, literal)]));
        }
        t.case(
            "classify のケースの、範囲を超える整数",
            || {
                assert_diagnostics(
                    "classify K of M {\n  Big: 9223372036854775808 as M;\n}\n",
                    &[spans(MISSING, 1, 15, 1), at(LIT, "9223372036854775808")],
                );
            },
        );
        // 名前空間の頭にある、型の範囲を超えるリテラルは、順序の違反になる（決定 ANALYZER_ADR16 の段の表、`Mistakes.scopes`）。
        t.case("名前空間の頭にあれば、順序の違反", || {
            assert_diagnostics(
                "namespace 9223372036854775808 { }",
                &[at(SYN, "9223372036854775808")],
            );
        });
        let more: &[(&str, &str)] = &[
            (
                "op の戻り値の型の、範囲を超える整数",
                "fn f(): 9223372036854775808 throws Taken;\n",
            ),
            (
                "効果の戻り値の型の、範囲を超える整数",
                "effect fn add(): 9223372036854775808 effects users.post;\n",
            ),
            (
                "名前付きのデコレータの宣言の、範囲を超える整数",
                "decorator alias = plain(9223372036854775808);\n",
            ),
        ];
        for (name, content) in more {
            t.case(name, || {
                assert_diagnostics(content, &[at(LIT, "9223372036854775808")]);
            });
        }
        t.case("配線の、アームの本体の、範囲を超える整数", || {
            assert_diagnostics(
                "fn f() {\n  match (x by K) {\n    A => 9223372036854775808;\n    C => g();\n  };\n}\n",
                &[
                    spans(MISSING, 2, 10, 1),
                    spans(MISSING, 2, 15, 1),
                    at(LIT, "9223372036854775808"),
                    spans(MISSING, 4, 10, 1),
                ],
            );
        });
        t.case(
            "配線の、disjoint のアームの、範囲を超える整数",
            || {
                assert_diagnostics(
                    "fn f() {\n  disjoint {\n    f(9223372036854775808);\n    g();\n  }\n}\n",
                    &[at(LIT, "9223372036854775808"), spans(MISSING, 4, 5, 1)],
                );
            },
        );
        t.case(
            "範囲に収まる整数は、名前の位置にあれば、順序の違反",
            || {
                assert_diagnostics(
                    "fn 9223372036854775807();\n",
                    &[at(SYN, "9223372036854775807")],
                );
            },
        );
    }

    fn analyzer_req4(&self, t: &mut Suite) {
        t.case(
            "誤りのあるフィールドは、ほかのフィールドの解析を止めない",
            || {
                assert_diagnostics(
                    "model A {\n  first second: int;\n  ok: string;\n  third fourth: int;\n}\n",
                    &[at(SYN, "second"), at(SYN, "fourth")],
                );
            },
        );
        t.case(
            "フィールド一つが出す診断は、一つまで",
            || {
                assert_diagnostics(
                    "model A {\n  first second third: ;\n}\n",
                    &[at(SYN, "second")],
                );
            },
        );
        t.case(
            "種類の違う誤りが二つあっても、宣言の頭が出す診断は、一つまで",
            || {
                assert_diagnostics(
                    "@m.limit(9223372036854775808)\nstate s string;\n",
                    &[at(LIT, "9223372036854775808")],
                );
            },
        );
        t.case(
            "宣言の頭に誤りがあれば、本体は解析しない",
            || {
                assert_diagnostics(
                    "model else {\n  first second: int;\n}\n",
                    &[at(SYN, "else")],
                );
            },
        );
        t.case(
            "op の頭に誤りがあれば、配線の本体は解析しない",
            || {
                assert_diagnostics("fn f() throws E {\n  val = g();\n}\n", &[at(SYN, "throws")]);
            },
        );
        t.case(
            "誤りのある宣言は、ほかの宣言の解析を止めない",
            || {
                assert_diagnostics(
                    "scalar S int;\nmodel A { id: string; }\nstate s list<string>;\n",
                    &[at(SYN, "int"), at(SYN, "list")],
                );
            },
        );
        t.case("union のメンバーの頭に誤りがあれば、その場で書く model の本体は解析しない", || {
            assert_diagnostics(
                "union U {\n  else: { first second: int; };\n  Ok: {\n    third fourth: int;\n    fifth sixth: int;\n  };\n}\n",
                &[at(SYN, "else"), at(SYN, "fourth"), at(SYN, "sixth")],
            );
        });
        t.case(
            "誤りのあるケースは、ほかのケースの解析を止めない",
            || {
                assert_diagnostics(
                    "classify K of M {\n  A;\n  default;\n  B;\n  else;\n}\n",
                    &[
                        spans(MISSING, 1, 15, 1),
                        at(SYN, "default"),
                        at(SYN, "else"),
                    ],
                );
            },
        );
        t.case("アームの頭に誤りがあっても、アームのブロックの中の文は解析する", || {
            assert_diagnostics(
                "fn f(m: M) {\n  match (m by K) {\n    A | B => {\n      val = g();\n    };\n    else => none;\n  };\n}\n",
                &[spans(MISSING, 1, 9, 1), spans(MISSING, 2, 15, 1), at(SYN, "|"), spans(SYN, 4, 11, 1)],
            );
        });
        t.case(
            "ブロックの並びに誤りがあっても、そのブロックの要素は解析する",
            || {
                assert_diagnostics(
                    "fn f() {\n  throw E;\n  val = g();\n}\n",
                    &[at(SYN, "throw"), at(SYN, "=")],
                );
            },
        );
        t.case("並びを外した要素の頭の誤りは、並びの誤りと別に出る", || {
            assert_diagnostics(
                "fn f(m: M) {\n  match (m by K) {\n    A => g();\n    else => none;\n    B | C => h();\n  };\n}\n",
                &[spans(MISSING, 1, 9, 1), spans(MISSING, 2, 15, 1), spans(MISSING, 3, 10, 1), at(SYN, "B"), at(SYN, "|")],
            );
        });
        t.case(
            "配線の文一つが出す診断は、一つまで",
            || {
                assert_diagnostics("fn f() {\n  val 1 2 = g();\n}\n", &[at(SYN, "1")]);
            },
        );
        t.case(
            "誤りのある文は、ほかの文の解析を止めない",
            || {
                assert_diagnostics(
                    "fn f() {\n  val = g();\n  h();\n  first second;\n}\n",
                    &[at(SYN, "="), spans(MISSING, 3, 3, 1), at(SYN, "second")],
                );
            },
        );
        t.case(
            "try の文は、try の頭と、catch の頭の、二つの単位",
            || {
                assert_diagnostics(
                    "fn f() {\n  try now {\n    g();\n  } catch (e extra) {\n    h();\n  }\n}\n",
                    &[at(SYN, "now"), at(SYN, "extra")],
                );
            },
        );
        t.case(
            "文の頭に誤りがあっても、その文のブロックの中の文は解析する",
            || {
                assert_diagnostics(
                    "fn f(xs: X) {\n  for (val of xs) {\n    val = g();\n  }\n}\n",
                    &[spans(MISSING, 1, 10, 1), at(SYN, "of"), at(SYN, "=")],
                );
            },
        );
        t.case(
            "ブロック一つの、並びの誤りが出す診断は、一つまで",
            || {
                assert_diagnostics(
                    "fn f() {\n  throw A;\n  g();\n  throw B;\n}\n",
                    &[spans(SYN, 2, 3, 5), spans(MISSING, 3, 3, 1)],
                );
            },
        );
        t.case(
            "ブロックの並びの誤りは、ほかのブロックの並びの解析を止めない",
            || {
                assert_diagnostics(
                    "fn f(xs: X) {\n  throw A;\n  for (val x of xs) {\n    throw B;\n  }\n}\n",
                    &[
                        spans(MISSING, 1, 10, 1),
                        spans(SYN, 2, 3, 5),
                        spans(SYN, 4, 5, 5),
                    ],
                );
            },
        );
        t.case("exception と decorator fn の本体も、文ごとに解析する", || {
            assert_diagnostics(
                "exception Gone: HttpError {\n  val = g();\n  first second;\n}\ndecorator fn audited(next: fn) {\n  third fourth;\n  next();\n}\n",
                &[
                    spans(MISSING, 1, 17, 9),
                    at(SYN, "="),
                    at(SYN, "second"),
                    at(SYN, "fourth"),
                ],
            );
        });
        t.case(
            "model の本体の並びに誤りがあれば、その本体の要素は解析しない",
            || {
                assert_diagnostics(
                    "model A {\n  [key: string]: string;\n  first second: int;\n}\n",
                    &[at(SYN, "first")],
                );
            },
        );
        t.case(
            "タグに違反のある宣言の、頭は解析する",
            || {
                assert_diagnostics(
                    "/**\n * @note.mark\n */\nscalar S int;\n",
                    &[starts(SYN, "@note.mark"), at(SYN, "int")],
                );
            },
        );
        t.case(
            "タグに違反のある宣言の、本体は解析する",
            || {
                assert_diagnostics(
                    "/**\n * @note.mark\n */\nmodel M {\n  first second: int;\n}\n",
                    &[starts(SYN, "@note.mark"), at(SYN, "second")],
                );
            },
        );
        t.case("タグに違反のある名前空間の、中は解析する", || {
            assert_diagnostics(
                "/**\n * @note.context 文章\n */\nnamespace a {\n  model M { first second: int; }\n}\n",
                &[starts(SYN, "@note.context"), at(SYN, "second")],
            );
        });
        t.case("前にデコレータの適用のある名前空間の、中は解析せず、ほかの名前空間は解析する", || {
            assert_diagnostics(
                "@m.k\nnamespace a {\n  model M { first second: int; }\n}\nnamespace b {\n  model K { third fourth: int; }\n}\n",
                &[on_line(SYN, 1), at(SYN, "fourth")],
            );
        });
        t.case("名前空間の頭に誤りがあれば、中は、中の名前空間も含めて解析せず、ほかの名前空間は解析する", || {
            assert_diagnostics(
                "namespace a.namespace {\n  model M { first second: int; }\n  namespace inner {\n    model N { third fourth: int; }\n  }\n}\nnamespace b {\n  model K { fifth sixth: int; }\n}\n",
                &[at(SYN, "a.namespace"), at(SYN, "sixth")],
            );
        });
        t.case(
            "対の「}」のない名前空間が出す診断は、一つ",
            || {
                assert_diagnostics(
                    "namespace a {\n  model M { first second: int; }\n",
                    &[anywhere(SYN)],
                );
            },
        );
        // 宣言の頭の診断は、一つまで（`Requirement.ANALYZER_REQ4`）。
        let both: [(&str, &str, i64); 4] = [
            ("model", "export export model 1 { }\n", 21),
            ("op", "export export fn 1();\n", 18),
            ("read fn", "export export read fn 1(): int reads s;\n", 23),
            ("decorator fn", "export export decorator fn 1();\n", 28),
        ];
        for (kind, source, col) in both {
            t.case(
                &format!(
                    "修飾と名前の、両方に誤りのある宣言の診断は、一つで、名前の位置の字句: {kind}"
                ),
                || assert_diagnostics(source, &[spans(SYN, 1, col, 1)]),
            );
        }
        t.case(
            "修飾と、名前の後ろの、両方に誤りのある宣言の診断は、一つ",
            || {
                assert_diagnostics(
                    "export export model X extends { }\nstate X: int;\n",
                    &[on_line(SYN, 1), spans(DUP, 2, 7, 1)],
                );
            },
        );
        t.case(
            "修飾に誤りのある宣言の診断は、修飾の中の、順序を外した字句",
            || {
                assert_diagnostics(
                    "export export model X { id: string; }\n",
                    &[spans(SYN, 1, 8, 6)],
                );
            },
        );
    }

    fn analyzer_req5(&self, t: &mut Suite) {
        t.case(
            "同じ名前空間の、同じ名前の宣言は、後の宣言の名前",
            || {
                assert_diagnostics(
                    "namespace a {\n  model X { id: string; }\n  model X { id: string; }\n}\n",
                    &[spans(DUP, 3, 9, 1)],
                );
            },
        );
        t.case("宣言の種類が違っても、当たる", || {
            assert_diagnostics(
                "namespace a {\n  model Item { id: string; }\n  fn Item(): void;\n}\n",
                &[spans(DUP, 3, 6, 4)],
            );
        });
        t.case("export の有無が違っても、当たる", || {
            assert_diagnostics(
                "namespace a {\n  export model X { id: string; }\n  model X { id: string; }\n}\n",
                &[spans(DUP, 3, 9, 1)],
            );
        });
        t.case("三つ目の宣言も、当たる", || {
            assert_diagnostics(
                "namespace a {\n  model X { id: string; }\n  fn X(): void;\n  state X: int;\n}\n",
                &[spans(DUP, 3, 6, 1), spans(DUP, 4, 9, 1)],
            );
        });
        t.case("グローバルの、同じ名前の宣言", || {
            assert_diagnostics(
                "model G { id: string; }\nexception G;\n",
                &[spans(DUP, 2, 11, 1)],
            );
        });
        t.case("別のスコープの、同じ名前の宣言に、診断はない", || {
            assert_diagnostics(
                "model X { id: string; }\nnamespace a {\n  model X { id: string; }\n}\nnamespace a.sub {\n  model X { id: string; }\n}\nnamespace b {\n  model X { id: string; }\n}\n",
                &[],
            );
        });
        t.case(
            "名前空間の名前と、グローバルの宣言の名前は、比べない",
            || {
                assert_diagnostics(
                    "namespace a {\n  model X { id: string; }\n}\ndecorator a for state;\n",
                    &[],
                );
            },
        );
        t.case(
            "大文字と小文字の違う名前に、診断はない",
            || {
                assert_diagnostics(
                    "namespace a {\n  model Hover { id: string; }\n  fn hover(): void;\n}\n",
                    &[],
                );
            },
        );
        t.case("一つのファイルに、二度書いた、同じ名前の名前空間は、一つのスコープ", || {
            assert_diagnostics(
                "namespace a {\n  model X { id: string; }\n}\nnamespace a {\n  model X { id: string; }\n}\n",
                &[spans(DUP, 5, 9, 1)],
            );
        });
        t.case("入れ子で書いた名前空間と、「.」でつないで書いた名前空間は、一つのスコープ", || {
            assert_diagnostics(
                "namespace a {\n  namespace sub {\n    model X { id: string; }\n  }\n}\nnamespace a.sub {\n  model X { id: string; }\n}\n",
                &[spans(DUP, 7, 9, 1)],
            );
        });

        let first = (
            "spec/a.hozo",
            "namespace a {\n  model X { id: string; }\n}\n",
        );
        let second = ("spec/b.hozo", "namespace a {\n\n  fn X(): void;\n}\n");
        t.case(
            "ファイルが分かれた、同じ名前の名前空間は、一つのスコープ",
            || {
                assert_files(
                    &[first, second],
                    &[in_file(spans(DUP, 3, 6, 1), "spec/b.hozo")],
                );
            },
        );
        t.case("宣言の順は、渡したファイルの順", || {
            assert_files(
                &[second, first],
                &[in_file(spans(DUP, 2, 9, 1), "spec/a.hozo")],
            );
        });
        t.case(
            "三つのファイルの、同じ名前の宣言は、後の二つ",
            || {
                let third = ("spec/c.hozo", "namespace a {\n  state X: int;\n}\n");
                assert_files(
                    &[first, second, third],
                    &[
                        in_file(spans(DUP, 3, 6, 1), "spec/b.hozo"),
                        in_file(spans(DUP, 2, 9, 1), "spec/c.hozo"),
                    ],
                );
            },
        );
        t.case(
            "ファイルが分かれた、グローバルの、同じ名前の宣言",
            || {
                assert_files(
                    &[
                        ("spec/a.hozo", "model G { id: string; }\n"),
                        ("spec/b.hozo", "exception G;\n"),
                    ],
                    &[in_file(spans(DUP, 1, 11, 1), "spec/b.hozo")],
                );
            },
        );

        // 比べる宣言: 名前の読めた宣言（`Requirement.ANALYZER_REQ5`）。
        t.case(
            "頭に構文の誤りのある宣言も、名前が読めれば、表に入る: 前の宣言",
            || {
                assert_diagnostics(
                    "model X extends { }\nmodel X { id: string; }\n",
                    &[spans(SYN, 1, 17, 1), spans(DUP, 2, 7, 1)],
                );
            },
        );
        t.case(
            "頭に構文の誤りのある宣言も、名前が読めれば、表に入る: 後の宣言",
            || {
                assert_diagnostics(
                    "model X { id: string; }\nmodel X extends { }\n",
                    &[spans(DUP, 2, 7, 1), spans(SYN, 2, 17, 1)],
                );
            },
        );
        t.case(
            "本体に構文の誤りのある宣言も、表に入る",
            || {
                assert_diagnostics(
                    "model X { first second: int; }\nmodel X { id: string; }\n",
                    &[spans(SYN, 1, 17, 6), spans(DUP, 2, 7, 1)],
                );
            },
        );
        t.case("bind は、表に入らない", || {
            assert_diagnostics(
                "namespace a {\n  state orders: int;\n  bind orders to store.*;\n  bind orders to other.*;\n}\n",
                &[],
            );
        });
        t.case(
            "どの種類でもない宣言は、表に入らない",
            || {
                assert_diagnostics("model X { id: string; }\nwidget X;\n", &[at(SYN, "widget")]);
            },
        );
        t.case(
            "名前の読めない宣言は、表に入らない",
            || {
                assert_diagnostics(
                    "model else { }\nmodel else { }\n",
                    &[spans(SYN, 1, 7, 4), spans(SYN, 2, 7, 4)],
                );
            },
        );
        t.case("頭に誤りのある名前空間の中の宣言は、表に入らない", || {
            assert_diagnostics(
                "namespace a.namespace {\n  model X { id: string; }\n  model X { id: string; }\n}\n",
                &[spans(SYN, 1, 11, 11)],
            );
        });
        // 表に入る宣言（`Requirement.ANALYZER_REQ5`、決定 ANALYZER_ADR16）: 一行目の宣言 `X` と、二行目の `state X: int;` が、同じ名前の宣言になるかで、確かめる。
        let clash = spans(DUP, 2, 7, 1);
        let after_name: [(&str, &str, Want); 13] = [
            ("model", "model X extends { }", spans(SYN, 1, 17, 1)),
            ("scalar", "scalar X int;", spans(SYN, 1, 10, 3)),
            (
                "ambient scalar",
                "ambient scalar X int;",
                spans(SYN, 1, 18, 3),
            ),
            ("union", "union X extends Y { }", spans(SYN, 1, 9, 7)),
            ("state", "state X int;", spans(SYN, 1, 9, 3)),
            ("ambient", "ambient X string;", spans(SYN, 1, 11, 6)),
            ("op", "fn X: int;", spans(SYN, 1, 5, 1)),
            ("read fn", "read fn X: int reads s;", spans(SYN, 1, 10, 1)),
            (
                "effect fn",
                "effect fn X: effects rows.post;",
                spans(SYN, 1, 12, 1),
            ),
            ("exception", "exception X Y;", on_line(SYN, 1)),
            ("classify", "classify X M { A; }", spans(SYN, 1, 12, 1)),
            (
                "decorator",
                "decorator X for namespace;",
                spans(SYN, 1, 17, 9),
            ),
            ("decorator fn", "decorator fn X for model;", on_line(SYN, 1)),
        ];
        for (kind, declaration, mistake) in after_name {
            t.case(
                &format!("名前の後ろに誤りのある宣言は、表に入る: {kind}"),
                || {
                    assert_diagnostics(
                        &format!("{declaration}\nstate X: int;\n"),
                        &[mistake, clash],
                    );
                },
            );
        }
        // 三つ目は、宣言に書いた、宣言のない名前の診断（`RES_REQ1`）。
        let valid: [(&str, &str, &[Want]); 13] = [
            ("model", "model X { id: string; }", &[]),
            ("scalar", "scalar X extends string;", &[]),
            ("ambient scalar", "ambient scalar X;", &[]),
            ("union", "union X { A: M; }", &[spans(MISSING, 1, 14, 1)]),
            ("state", "state X: int;", &[]),
            ("ambient", "ambient X: string;", &[]),
            ("op", "fn X();", &[]),
            (
                "read fn",
                "read fn X(): int reads s;",
                &[spans(MISSING, 1, 24, 1)],
            ),
            (
                "effect fn",
                "effect fn X(): effects rows.post;",
                &[spans(MISSING, 1, 24, 9)],
            ),
            ("exception", "exception X;", &[]),
            (
                "classify",
                "classify X of M { A; }",
                &[spans(MISSING, 1, 15, 1)],
            ),
            ("decorator", "decorator X for model;", &[]),
            ("decorator fn", "decorator fn X();", &[]),
        ];
        for (kind, declaration, missing) in valid {
            t.case(
                &format!("誤りのない宣言は、表に入る: {kind}"),
                || {
                    let mut wants = missing.to_vec();
                    wants.push(clash);
                    assert_diagnostics(&format!("{declaration}\nstate X: int;\n"), &wants);
                },
            );
            t.case(
                &format!("修飾に誤りのある宣言は、表に入る: {kind}"),
                || {
                    assert_diagnostics(
                        &format!("export export {declaration}\nstate X: int;\n"),
                        &[on_line(SYN, 1), clash],
                    );
                },
            );
        }
        // 三つ目は、宣言に書いた、宣言のない名前の診断（`RES_REQ1`）。位置は、本体の誤りより前。
        let broken_body: [(&str, &str, &[Want]); 5] = [
            ("union", "union X { B C: M; }", &[]),
            (
                "classify",
                "classify X of M { default; }",
                &[spans(MISSING, 1, 15, 1)],
            ),
            ("op", "fn X() { val = g(); }", &[]),
            (
                "exception",
                "exception X: E { val = g(); }",
                &[spans(MISSING, 1, 14, 1)],
            ),
            (
                "decorator fn",
                "decorator fn X(next: fn) { next(); val = g(); }",
                &[],
            ),
        ];
        for (kind, declaration, missing) in broken_body {
            t.case(
                &format!("本体に誤りのある宣言は、表に入る: {kind}"),
                || {
                    let mut wants = missing.to_vec();
                    wants.extend([on_line(SYN, 1), clash]);
                    assert_diagnostics(&format!("{declaration}\nstate X: int;\n"), &wants);
                },
            );
        }
        t.case(
            "デコレータの宣言どうしは、付け先が一つも重ならなければ、当たらない",
            || {
                assert_diagnostics(
                    "decorator where(column: string) for read fn;\ndecorator where(column: string) for param;\n",
                    &[],
                );
            },
        );
        t.case(
            "デコレータの宣言どうしは、付け先が一つでも重なれば、当たる",
            || {
                assert_diagnostics(
                    "decorator d for model, read fn;\ndecorator d for read fn;\n",
                    &[spans(DUP, 2, 11, 1)],
                );
            },
        );
        t.case(
            "decorator fn の付け先は op。for op を含む宣言と、当たる",
            || {
                assert_diagnostics(
                    "decorator d for model, op;\ndecorator fn d();\n",
                    &[spans(DUP, 2, 14, 1)],
                );
            },
        );
        t.case(
            "デコレータの宣言と、ほかの種類の宣言は、付け先によらず、当たる",
            || {
                assert_diagnostics(
                    "decorator d for param;\nmodel d { }\n",
                    &[spans(DUP, 2, 7, 1)],
                );
            },
        );
        t.case(
            "デコレータの宣言の名前は、予約語でも、表に入る",
            || {
                assert_diagnostics(
                    "decorator effects for op, model;\ndecorator fn effects();\n",
                    &[spans(DUP, 2, 14, 7)],
                );
            },
        );
        t.case(
            "予約語の名前の、名前の後ろに誤りのあるデコレータの宣言も、表に入る",
            || {
                assert_diagnostics(
                    "decorator default for namespace;\ndecorator fn default();\n",
                    &[spans(SYN, 1, 23, 9), spans(DUP, 2, 14, 7)],
                );
            },
        );
        // 名前までに誤りのある宣言: 同じ宣言を、二行に書いても、同じ名前の宣言にならない。位置は、名前の位置の字句。
        let before_name: [(&str, &str, i64); 13] = [
            ("model", "model 1 { }", 7),
            ("scalar", "scalar 1 extends string;", 8),
            ("ambient scalar", "ambient scalar 1;", 16),
            ("union", "union 1 { }", 7),
            ("state", "state 1: int;", 7),
            ("ambient", "ambient 1: string;", 9),
            ("op", "fn 1();", 4),
            ("read fn", "read fn 1(): int reads s;", 9),
            ("effect fn", "effect fn 1(): effects rows.post;", 11),
            ("exception", "exception 1;", 11),
            ("classify", "classify 1 of M { A; }", 10),
            ("decorator", "decorator 1 for model;", 11),
            ("decorator fn", "decorator fn 1();", 14),
        ];
        for (kind, declaration, col) in before_name {
            t.case(
                &format!("名前までに誤りのある宣言は、表に入らない: {kind}"),
                || {
                    assert_diagnostics(
                        &format!("{declaration}\n{declaration}\n"),
                        &[spans(SYN, 1, col, 1), spans(SYN, 2, col, 1)],
                    );
                },
            );
        }
        t.case(
            "fn のない read は、名前までの誤りで、表に入らない",
            || {
                assert_diagnostics(
                    "read X(): int reads s;\nstate X: int;\n",
                    &[spans(SYN, 1, 6, 1)],
                );
            },
        );
        t.case(
            "fn のない effect は、名前までの誤りで、表に入らない",
            || {
                assert_diagnostics(
                    "effect X(): effects rows.post;\nstate X: int;\n",
                    &[spans(SYN, 1, 8, 1)],
                );
            },
        );
        t.case(
            "decorator fn の後ろに、名前がなければ、名前までの誤り",
            || {
                assert_diagnostics("decorator fn();\n", &[spans(SYN, 1, 13, 1)]);
            },
        );
        t.case(
            "fn は、デコレータの宣言の名前にならない: 名前までの誤りで、位置は、二つ目の fn。表に入らない",
            || {
                assert_diagnostics(
                    "decorator fn fn();\ndecorator fn fn();\n",
                    &[spans(SYN, 1, 14, 2), spans(SYN, 2, 14, 2)],
                );
            },
        );
        t.case(
            "decorator の直後の fn は、頭の語: decorator fn for model; の名前は for で、表に入る",
            || {
                assert_diagnostics(
                    "decorator fn for model;\ndecorator for for model;\n",
                    &[on_line(SYN, 1), spans(DUP, 2, 11, 3)],
                );
            },
        );
        t.case(
            "decorator fn の後ろの名前付きの形は、decorator fn の形として読む: 診断は「=」で、表に入る",
            || {
                assert_diagnostics(
                    "decorator fn m = @x;\nstate m: int;\n",
                    &[spans(SYN, 1, 16, 1), spans(DUP, 2, 7, 1)],
                );
            },
        );
        t.case(
            "名前の後ろに誤りのある bind も、表に入らない",
            || {
                assert_diagnostics("bind X other.*;\nstate X: int;\n", &[spans(SYN, 1, 8, 5)]);
            },
        );
        t.case(
            "どの種類でもない宣言は、前に書いても、表に入らない。診断の位置は、先端の、最初の字句",
            || {
                assert_diagnostics("export widget X;\nstate X: int;\n", &[spans(SYN, 1, 8, 6)]);
            },
        );
        // 行のスコープ（`Declaration.namespace`）。
        t.case(
            "頭に誤りのある宣言の行のスコープ: 入れ子の名前空間",
            || {
                assert_diagnostics(
                    "namespace a {\n  namespace b {\n    model X extends { }\n  }\n}\nnamespace a.b {\n  fn X();\n}\n",
                    &[spans(SYN, 3, 21, 1), spans(DUP, 7, 6, 1)],
                );
            },
        );
        t.case(
            "頭に誤りのある宣言の行のスコープ: 外の名前空間の、同じ名前の宣言とは、当たらない",
            || {
                assert_diagnostics(
                    "namespace a {\n  model X { id: string; }\n  namespace b {\n    model X extends { }\n  }\n}\n",
                    &[spans(SYN, 4, 21, 1)],
                );
            },
        );
        t.case(
            "頭に誤りのある宣言の行のスコープ: ファイルの直下の宣言は、グローバル",
            || {
                assert_diagnostics(
                    "model X extends { }\nnamespace a {\n  model X { id: string; }\n}\nfn X();\n",
                    &[spans(SYN, 1, 17, 1), spans(DUP, 5, 4, 1)],
                );
            },
        );
        t.case(
            "頭に誤りのある宣言の行のスコープ: ファイルが分かれた、同じ名前の名前空間",
            || {
                assert_files(
                    &[
                        ("spec/a.hozo", "namespace a {\n  model X extends { }\n}\n"),
                        ("spec/b.hozo", "namespace a {\n  fn X();\n}\n"),
                    ],
                    &[
                        in_file(spans(SYN, 2, 19, 1), "spec/a.hozo"),
                        in_file(spans(DUP, 2, 6, 1), "spec/b.hozo"),
                    ],
                );
            },
        );
        // 仕様の宣言と、語彙の宣言（決定 ANALYZER_ADR10）。同じスコープに書くには、仕様が、語彙の名前空間のブロックを書く
        // ので、そのブロックの名前に、RES_REQ8 も出る（`Requirement.ANALYZER_REQ18`）。
        let http = (HTTP, "namespace http {\n  decorator get for state;\n  model Request { path: string; }\n}\nmodel Global { id: string; }\n");
        t.case(
            "語彙の宣言と、同じスコープの、同じ名前の、仕様の宣言は、仕様の宣言の名前",
            || {
                assert_with(
                    &[(
                        PATH,
                        "namespace http {\n  model Request { id: string; }\n}\n",
                    )],
                    &[http],
                    &[spans(CLAIM, 1, 11, 4), spans(DUP, 2, 9, 7)],
                );
            },
        );
        t.case(
            "語彙の宣言と、宣言の種類が違っても、当たる",
            || {
                assert_with(
                    &[(PATH, "namespace http {\n  fn get();\n}\n")],
                    &[http],
                    &[spans(CLAIM, 1, 11, 4), spans(DUP, 2, 6, 3)],
                );
            },
        );
        t.case(
            "語彙の、グローバルの宣言と、同じ名前の、グローバルの宣言",
            || {
                assert_with(
                    &[(PATH, "state Global: int;\n")],
                    &[http],
                    &[spans(DUP, 1, 7, 6)],
                );
            },
        );
        t.case("語彙の宣言と、別のスコープの、同じ名前の宣言は、RES_REQ6 にならない", || {
            assert_with(
                &[(PATH, "model Request { id: string; }\nnamespace http.sub {\n  model Request { id: string; }\n}\nnamespace a {\n  model Global { id: string; }\n  fn get();\n}\n")],
                &[http],
                &[spans(CLAIM, 2, 11, 8)],
            );
        });
        t.case(
            "語彙の宣言と、名前の重ならない、同じスコープの宣言は、RES_REQ6 にならない",
            || {
                assert_with(
                    &[(PATH, "namespace http {\n  model Mine { id: string; }\n}\n")],
                    &[http],
                    &[spans(CLAIM, 1, 11, 4)],
                );
            },
        );
        t.case(
            "語彙の宣言と、名前の重なる仕様の宣言が、二つあれば、どちらも",
            || {
                assert_with(
                    &[(
                        PATH,
                        "namespace http {\n  model Request { id: string; }\n  fn Request();\n}\n",
                    )],
                    &[http],
                    &[
                        spans(CLAIM, 1, 11, 4),
                        spans(DUP, 2, 9, 7),
                        spans(DUP, 3, 6, 7),
                    ],
                );
            },
        );
        t.case(
            "語彙の宣言と、名前の重なる仕様の宣言が、二つのファイルにあれば、どちらも",
            || {
                assert_with(
                    &[
                        (
                            "spec/a.hozo",
                            "namespace http {\n  model Request { id: string; }\n}\n",
                        ),
                        ("spec/b.hozo", "namespace http {\n  fn Request();\n}\n"),
                    ],
                    &[http],
                    &[
                        in_file(spans(CLAIM, 1, 11, 4), "spec/a.hozo"),
                        in_file(spans(DUP, 2, 9, 7), "spec/a.hozo"),
                        in_file(spans(CLAIM, 1, 11, 4), "spec/b.hozo"),
                        in_file(spans(DUP, 2, 6, 7), "spec/b.hozo"),
                    ],
                );
            },
        );
        t.case(
            "仕様の宣言どうしの重なりは、語彙のファイルを渡しても、後の宣言だけ",
            || {
                assert_with(
                    &[(
                        PATH,
                        "namespace a {\n  model X { id: string; }\n  model X { id: string; }\n}\n",
                    )],
                    &[http],
                    &[spans(DUP, 3, 9, 1)],
                );
            },
        );
        t.case(
            "頭に誤りのある語彙の宣言も、名前が読めれば、仕様の宣言と当たる",
            || {
                assert_with(
                    &[(PATH, "namespace web {\n  model Page { id: string; }\n}\n")],
                    &[(WEB, "namespace web {\n  model Page extends { }\n}\n")],
                    &[
                        in_file(spans(SYN, 2, 22, 1), WEB),
                        spans(CLAIM, 1, 11, 3),
                        spans(DUP, 2, 9, 4),
                    ],
                );
            },
        );
        t.case(
            "語彙のファイルが二つあれば、どちらの宣言とも、比べる",
            || {
                assert_with(
                    &[(
                        PATH,
                        "namespace http {\n  fn get();\n}\nnamespace web {\n  fn Page();\n}\n",
                    )],
                    &[
                        http,
                        (WEB, "namespace web {\n  model Page { id: string; }\n}\n"),
                    ],
                    &[
                        spans(CLAIM, 1, 11, 4),
                        spans(DUP, 2, 6, 3),
                        spans(CLAIM, 4, 11, 3),
                        spans(DUP, 5, 6, 4),
                    ],
                );
            },
        );
        t.case(
            "返す並びは、宣言の表の順: 渡したファイルの順、その中で、書いた順",
            || {
                let got = parse_with(
                    &[
                        (
                            "spec/z.hozo",
                            "namespace b {\n  model Y { id: string; }\n  model Y { id: string; }\n}\n",
                        ),
                        (
                            PATH,
                            "namespace b {\n  model Y { id: string; }\n}\nnamespace a {\n  model X { id: string; }\n}\n",
                        ),
                        (
                            "spec/b.hozo",
                            "namespace a {\n  model X { id: string; }\n}\n",
                        ),
                    ],
                    &[],
                );
                let got: Vec<(&str, Option<&str>, i64)> = got
                    .iter()
                    .map(|d| {
                        let line = d.range.as_ref().map_or(0, |range| range.start.line);
                        (d.code.as_str(), d.file.as_deref(), line)
                    })
                    .collect();
                assert_eq!(
                    got,
                    vec![
                        (DUP, Some("spec/z.hozo"), 3),
                        (DUP, Some(PATH), 2),
                        (DUP, Some("spec/b.hozo"), 2),
                    ]
                );
            },
        );
        t.case(
            "語彙の宣言と重なる宣言と、仕様の宣言どうしで重なる宣言を、宣言の表の順に返す",
            || {
                let got = parse_with(
                    &[
                        (
                            "spec/z.hozo",
                            "namespace a {\n  model X { id: string; }\n}\n",
                        ),
                        ("spec/y.hozo", "namespace http {\n  fn get();\n}\n"),
                        (
                            "spec/x.hozo",
                            "namespace a {\n  model X { id: string; }\n}\n",
                        ),
                    ],
                    &[(HTTP, "namespace http {\n  decorator get for state;\n}\n")],
                );
                let got: Vec<(&str, Option<&str>)> = got
                    .iter()
                    .filter(|d| d.code == DUP)
                    .map(|d| (d.code.as_str(), d.file.as_deref()))
                    .collect();
                assert_eq!(
                    got,
                    vec![(DUP, Some("spec/y.hozo")), (DUP, Some("spec/x.hozo"))]
                );
            },
        );
        t.case(
            "診断は、重さが error で、ファイルは、後の宣言のファイル",
            || {
                let got = parse_with(&[(PATH, "model X { id: string; }\nfn X();\n")], &[]);
                assert_eq!(got.len(), 1, "{got:?}");
                assert_eq!(got[0].severity, Severity::Error);
                assert_eq!(got[0].code, DUP);
                assert_eq!(got[0].file.as_deref(), Some(PATH));
                assert!(!got[0].message.is_empty());
            },
        );
    }

    fn analyzer_req6(&self, t: &mut Suite) {
        for name in CORE_NAMES {
            t.case(&format!("model {name}"), || {
                let content = format!("namespace a {{\n  model {name} {{ x: int; }}\n}}\n");
                let len = i64::try_from(name.len()).unwrap();
                assert_diagnostics(&content, &[spans(CORE, 2, 9, len)]);
            });
        }
        t.case("型と分類の宣言の、五つの種類", || {
            assert_diagnostics(
                "namespace a {\n  model time { at: string; }\n  scalar date extends string;\n  union list { One: P; Two: Q; }\n  exception void;\n  classify nullable of U {\n    One: U as P;\n  }\n}\n",
                &[
                    spans(CORE, 2, 9, 4),
                    spans(CORE, 3, 10, 4),
                    spans(CORE, 4, 9, 4),
                    spans(MISSING, 4, 21, 1),
                    spans(MISSING, 4, 29, 1),
                    spans(CORE, 5, 13, 4),
                    spans(CORE, 6, 12, 8),
                    spans(MISSING, 6, 24, 1),
                    spans(MISSING, 7, 10, 1),
                    spans(MISSING, 7, 15, 1),
                ],
            );
        });
        t.case("ambient の scalar も、型の宣言", || {
            assert_diagnostics(
                "namespace a {\n  ambient scalar duration;\n  ambient unknown: int;\n}\n",
                &[spans(CORE, 2, 18, 8)],
            );
        });
        t.case("ほかの種類の宣言と、名前空間の名前に、診断はない", || {
            assert_diagnostics(
                "namespace a {\n  state items: int;\n  state single: int;\n  fn string(int: int): string;\n  fn void(): void;\n  read fn list(): int reads items;\n  decorator date for model;\n}\nnamespace a.time {\n}\n",
                &[],
            );
        });
        t.case(
            "核の型と形の名前でない名前に、診断はない",
            || {
                assert_diagnostics(
                    "namespace a {\n  model String { x: int; }\n  model integer { x: int; }\n}\n",
                    &[],
                );
            },
        );
        t.case("グローバルでも、同じ", || {
            assert_diagnostics("model string { text: int; }\n", &[spans(CORE, 1, 7, 6)]);
        });
        t.case(
            "ファイルごとに、そのファイルの診断",
            || {
                assert_files(
                    &[
                        ("spec/a.hozo", "model string { text: int; }\n"),
                        (
                            "spec/b.hozo",
                            "namespace b {\n  scalar int extends float;\n}\n",
                        ),
                    ],
                    &[
                        in_file(spans(CORE, 1, 7, 6), "spec/a.hozo"),
                        in_file(spans(CORE, 2, 10, 3), "spec/b.hozo"),
                    ],
                );
            },
        );
        t.case(
            "頭に構文の誤りのある宣言も、名前が読めれば、当たる",
            || {
                assert_diagnostics(
                    "model time extends { }\n",
                    &[spans(CORE, 1, 7, 4), spans(SYN, 1, 20, 1)],
                );
            },
        );
        t.case(
            "同じ名前の宣言にも当たれば、両方の診断",
            || {
                assert_diagnostics(
                    "model int { x: string; }\nmodel int { y: string; }\n",
                    &[
                        spans(CORE, 1, 7, 3),
                        spans(DUP, 2, 7, 3),
                        spans(CORE, 2, 7, 3),
                    ],
                );
            },
        );
        t.case(
            "修飾に誤りのある宣言も、名前が読めれば、当たる",
            || {
                assert_diagnostics(
                    "export export model int { x: string; }\n",
                    &[spans(SYN, 1, 8, 6), spans(CORE, 1, 21, 3)],
                );
            },
        );
        t.case("本体に誤りのある宣言も、当たる", || {
            assert_diagnostics(
                "union list { B C: M; }\n",
                &[spans(CORE, 1, 7, 4), on_line(SYN, 1)],
            );
        });
        t.case(
            "名前の後ろに誤りのある classify も、当たる",
            || {
                assert_diagnostics(
                    "classify time M { A; }\n",
                    &[spans(CORE, 1, 10, 4), spans(SYN, 1, 15, 1)],
                );
            },
        );
        t.case("語彙の宣言にも、当たる。ファイルは、語彙のファイル", || {
            assert_with(
                &[],
                &[(HTTP, "namespace http {\n  model list { x: string; }\n  decorator string for model;\n}\n")],
                &[in_file(spans(CORE, 2, 9, 4), HTTP)],
            );
        });
        t.case(
            "仕様の宣言と、語彙の宣言の、どちらにも当たれば、両方",
            || {
                assert_with(
                    &[(PATH, "scalar date extends string;\n")],
                    &[(HTTP, "namespace http {\n  exception time;\n}\n")],
                    &[in_file(spans(CORE, 2, 13, 4), HTTP), spans(CORE, 1, 8, 4)],
                );
            },
        );
        t.case(
            "ほかの種類の宣言に、診断はない: effect",
            || {
                assert_diagnostics(
                    "state items: int;\neffect fn time(): effects items.post;\n",
                    &[],
                );
            },
        );
        t.case(
            "診断は、重さが error で、ファイルは、宣言のファイル",
            || {
                let got = parse_with(&[(PATH, "model time { at: string; }\n")], &[]);
                assert_eq!(got.len(), 1, "{got:?}");
                assert_eq!(got[0].severity, Severity::Error);
                assert_eq!(got[0].code, CORE);
                assert_eq!(got[0].file.as_deref(), Some(PATH));
                assert!(!got[0].message.is_empty());
            },
        );
    }

    fn analyzer_req8(&self, t: &mut Suite) {
        tree_cases(
            t,
            &[
                ("ModelDecl は、アーム Model", "model A { x: int; }", &["Model: A { x: int; }"]),
                (
                    "ScalarDecl は、アーム Scalar",
                    "scalar Email extends string;",
                    &["Scalar: Email extends string"],
                ),
                ("UnionDecl は、アーム Union", "union U { A: M; }", &["Union: U { A: M; }"]),
                (
                    "StateDecl は、アーム State",
                    "state users: list<User>;",
                    &["State: users: list<User>"],
                ),
                (
                    "AmbientDecl は、アーム Ambient",
                    "ambient fallback: string;",
                    &["Ambient: fallback: string"],
                ),
                (
                    "ambient で始まる ScalarDecl も、アーム Scalar",
                    "ambient scalar Tree;",
                    &["Scalar: ambient Tree"],
                ),
                ("OpDecl は、アーム Op", "fn f();", &["Op: f()"]),
                (
                    "ReadDecl は、アーム Read",
                    "read fn all(): Order[] reads orders;",
                    &["Read: all() : Order[] reads orders"],
                ),
                (
                    "EffectDecl は、アーム Effect",
                    "effect fn add(): effects users.post;",
                    &["Effect: add() : effects users.post"],
                ),
                ("ExceptionDecl は、アーム Exception", "exception Gone;", &["Exception: Gone()"]),
                (
                    "ClassifyDecl は、アーム Classify",
                    "classify K of M { A; }",
                    &["Classify: K of M { A; }"],
                ),
                (
                    "DecoratorDecl は、アーム Decorator",
                    "decorator mark for model;",
                    &["DecoratorFor: marks=[] mark() for model"],
                ),
                (
                    "BindDecl は、アーム Bind",
                    "bind orders to store.*;",
                    &["Bind: orders to store.*"],
                ),
                ("空のファイルは、木がない", "", &[]),
                ("空の名前空間は、木にならない", "namespace a {\n}\n", &[]),
                (
                    "並びは、名前空間の始まりの順、その中で、書いた順",
                    "namespace a {\n  model First { x: int; }\n  namespace b {\n    model Inner { x: int; }\n  }\n  model Second { x: int; }\n}\nmodel Global { x: int; }\nnamespace c {\n  model Third { x: int; }\n}\n",
                    &[
                        "Model: Global { x: int; }",
                        "Model: First { x: int; }",
                        "Model: Second { x: int; }",
                        "Model: Inner { x: int; }",
                        "Model: Third { x: int; }",
                    ],
                ),
                (
                    "頭に誤りのある宣言は、並びに入らない",
                    "model A extends { x: int; }\nmodel B { y: int; }\n",
                    &["Model: B { y: int; }"],
                ),
                (
                    "頭に誤りのある名前空間の中の宣言は、並びに入らない",
                    "namespace a.namespace {\n  model X { x: int; }\n}\nnamespace b {\n  model Y { y: int; }\n}\n",
                    &["Model: Y { y: int; }"],
                ),
                (
                    "model の本体の、誤りのある要素だけが、欠ける",
                    "model A { first second: int; ok: string; third: ; last: int; }\n",
                    &["Model: A { ok: string; last: int; }"],
                ),
                (
                    "model の本体の、要素の並びの誤りは、頭の誤り",
                    "model A { [key: string]: int; x: int; }\nmodel B { y: int; }\n",
                    &["Model: B { y: int; }"],
                ),
                (
                    "union の、誤りのあるメンバーだけが、欠ける",
                    "union U { A: M; B C: M; D: M; }\n",
                    &["Union: U { A: M; D: M; }"],
                ),
                (
                    "その場で書く model の、誤りのある要素だけが、欠ける",
                    "union U { A: { x: int; y z: int; w: string; }; }\n",
                    &["Union: U { A: { x: int; w: string; }; }"],
                ),
                (
                    "classify の、誤りのあるケースだけが、欠ける",
                    "classify K of M {\n  A;\n  default;\n  B;\n}\n",
                    &["Classify: K of M { A; B; }"],
                ),
                (
                    "op の、配線の本体は、OpDecl.body",
                    "fn f(): User {\n  val x = g();\n  return x;\n}\n",
                    &["Op: f() : User { val x = g(); return x; }"],
                ),
                (
                    "配線の本体の中の、誤りのある文は、木から欠ける",
                    "fn f() {\n  val = g();\n}\n",
                    &["Op: f() { unread[val] }"],
                ),
                (
                    "exception の本体は、ExceptionDecl.body",
                    "exception NotFound(message: string?): HttpError {\n  return { status: Status.NotFound, message: message };\n}\n",
                    &["Exception: NotFound(message: string?): HttpError { return rec{status: Status.NotFound, message: message}; }"],
                ),
                (
                    "decorator fn の本体は、FnDecorator.body",
                    "decorator fn audited(next: fn) {\n  next();\n}\n",
                    &["DecoratorFn: marks=[] audited(next: fn) { next(); }"],
                ),
                (
                    "説明のコメントの中の、タグの誤りは、木に出ない",
                    "/**\n * 説明\n * @note.mark\n */\nmodel M { id: string; }\n",
                    &["Model: /**\n * 説明\n * @note.mark\n */ M { id: string; }"],
                ),
                (
                    "戻り値の型の void は、Keyword",
                    "fn f(): void;\nread fn r(): void reads s;\n",
                    &["Op: f() : kw(void)", "Read: r() : kw(void) reads s"],
                ),
                (
                    "戻り値の型の never は、Keyword",
                    "fn gone(): never throws Gone;\n",
                    &["Op: gone() : kw(never) throws Gone"],
                ),
                (
                    "Override の型の never は、Keyword",
                    "model B extends A { override x: never; }\n",
                    &["Model: B extends A { override x: kw(never); }"],
                ),
                (
                    "ケースの as の後ろの else と none は、Keyword",
                    "classify K of users, guests {\n  A: users as else, guests as none;\n}\n",
                    &["Classify: K of users, guests { A: users as kw(else), guests as kw(none); }"],
                ),
                (
                    "for の形のデコレータの宣言の export は、修飾",
                    "export decorator m for model;\n",
                    &["DecoratorFor: marks=[] export m() for model"],
                ),
                (
                    "CaseKind の of の後ろの any と never は、Keyword",
                    "decorator d for case of any, case of never;\n",
                    &["DecoratorFor: marks=[] d() for case of kw(any), case of kw(never)"],
                ),
                (
                    "型の式は、Typed",
                    "fn f(): Order;\n",
                    &["Op: f() : Order"],
                ),
                (
                    "calls の節は、Clause.Calls",
                    "fn f(): Order calls g, h;\n",
                    &["Op: f() : Order calls g, h"],
                ),
                (
                    "op の核の印 @extern の引数は、OpDecl.location",
                    "@m @extern(\"legacy/a.go:F\") export fn f();\n",
                    &["Op: @m @extern(\"legacy/a.go:F\") export f()"],
                ),
                (
                    "implicit fn、implicit read fn、implicit effect fn の implicit は、宣言の implicit",
                    "implicit fn note(text: string): throws Gone;\nimplicit read fn list(): Order[];\nimplicit effect fn put(row: unknown);\n",
                    &[
                        "Op: implicit note(text: string) : throws Gone",
                        "Read: implicit list() : Order[]",
                        "Effect: implicit put(row: unknown) :",
                    ],
                ),
                (
                    "引数に付けたデコレータは、Param.decorators",
                    "fn f(@where(\"id\") id: string, @raw body: string);\n",
                    &["Op: f(@where(\"id\") id: string, @raw body: string)"],
                ),
                (
                    "for の形の implicit calls の節は、ForDecorator.clauses。read fn は、KindRef.Function",
                    "decorator list for read fn, param: implicit calls internal.list, internal.page;\n",
                    &["DecoratorFor: marks=[] list() for read fn, param: implicit calls internal.list, internal.page"],
                ),
                (
                    "implicit decorator fn の implicit は、FnDecorator.implicit",
                    "implicit decorator fn traced(): implicit calls internal.trace;\n",
                    &["DecoratorFn: marks=[] implicit traced(): implicit calls internal.trace"],
                ),
            ],
        );
        span_cases(
            t,
            &[
                (
                    "修飾のない宣言は、最初の語から、終わりの ; まで",
                    "state users: list<User>;\n",
                    &[
                        "State: state users: list<User>;",
                        "Type: list<User>",
                        "Type: User",
                    ],
                ),
                (
                    "前後の空白、改行、隣の宣言は、入らない",
                    "\n  fn f();   fn g();\n\n",
                    &[
                        "Op: fn f();",
                        "Op: fn g();",
                    ],
                ),
                (
                    "説明のコメント、デコレータの適用、export を持つ宣言は、説明のコメントから、本体を閉じる } まで",
                    "/** d */\n@m(1)\n@k\nexport model A extends B {\n  x: int;\n}\nmodel Z { y: int; }\n",
                    &[
                        "Model: /** d */\n@m(1)\n@k\nexport model A extends B {\n  x: int;\n}",
                        "Decorator: @m(1)",
                        "Decorator: @k",
                        "Field: x: int;",
                        "Type: int",
                        "Model: model Z { y: int; }",
                        "Field: y: int;",
                        "Type: int",
                    ],
                ),
                (
                    "デコレータの適用で始まる宣言は、@ から",
                    "@k\nambient fallback: string;\n",
                    &[
                        "Ambient: @k\nambient fallback: string;",
                        "Decorator: @k",
                        "Type: string",
                    ],
                ),
                (
                    "export で始まる宣言は、export から",
                    "export scalar Email extends string;\n",
                    &[
                        "Scalar: export scalar Email extends string;",
                        "Type: string",
                    ],
                ),
                (
                    "ambient の scalar は、export か ambient から、終わりの ; まで",
                    "export ambient scalar Anchor extends Element;\nambient scalar Element;\n",
                    &[
                        "Scalar: export ambient scalar Anchor extends Element;",
                        "Type: Element",
                        "Scalar: ambient scalar Element;",
                    ],
                ),
                (
                    "核の印で始まる宣言は、核の印の @ から",
                    "@repeatable\ndecorator filter(column: string) for read;\n",
                    &[
                        "DecoratorFor: @repeatable\ndecorator filter(column: string) for read;",
                        "Type: string",
                    ],
                ),
                (
                    "説明のコメントの中の、ASCII でない文字は、一文字で一列",
                    "/** 説明 */ state s: int;\n",
                    &[
                        "State: /** 説明 */ state s: int;",
                        "Type: int",
                    ],
                ),
                (
                    "名前空間の中の宣言に、名前空間の字句は、入らない",
                    "namespace a {\n  model First { x: int; }\n  fn f();\n}\n",
                    &[
                        "Model: model First { x: int; }",
                        "Field: x: int;",
                        "Type: int",
                        "Op: fn f();",
                    ],
                ),
                (
                    "Field と Override は、修飾の最初の字句から、; まで",
                    "model A extends B {\n  /** f */\n  @k id: string?;\n  tags: list<string>[];\n  override hash: never;\n  @k override name: Text;\n}\n",
                    &[
                        "Model: model A extends B {\n  /** f */\n  @k id: string?;\n  tags: list<string>[];\n  override hash: never;\n  @k override name: Text;\n}",
                        "Field: /** f */\n  @k id: string?;",
                        "Decorator: @k",
                        "Type: string?",
                        "Field: tags: list<string>[];",
                        "Type: list<string>[]",
                        "Type: string",
                        "Override: override hash: never;",
                        "Override: @k override name: Text;",
                        "Decorator: @k",
                        "Type: Text",
                    ],
                ),
                (
                    "Index は、[ から、; まで",
                    "model A {\n  [key: string]: int;\n}\n",
                    &[
                        "Model: model A {\n  [key: string]: int;\n}",
                        "Index: [key: string]: int;",
                        "Type: string",
                        "Type: int",
                    ],
                ),
                (
                    "UnionMember は、説明のコメントか、名前から、; まで。その場で書く model の要素も、同じ",
                    "union U {\n  A: M;\n  /** b */ B;\n  C: { x: int; @k y: Text?; };\n}\n",
                    &[
                        "Union: union U {\n  A: M;\n  /** b */ B;\n  C: { x: int; @k y: Text?; };\n}",
                        "UnionMember: A: M;",
                        "Type: M",
                        "UnionMember: /** b */ B;",
                        "UnionMember: C: { x: int; @k y: Text?; };",
                        "Field: x: int;",
                        "Type: int",
                        "Field: @k y: Text?;",
                        "Decorator: @k",
                        "Type: Text?",
                    ],
                ),
                (
                    "ClassifyCase は、修飾の最初の字句から、; まで。ValueTyping は、最初の字句から、as の後ろの最後の字句まで",
                    "classify K of users, guests {\n  /** a */ @k A: users as Active, guests as none;\n  B: users as else;\n  C;\n}\n",
                    &[
                        "Classify: classify K of users, guests {\n  /** a */ @k A: users as Active, guests as none;\n  B: users as else;\n  C;\n}",
                        "Type: users",
                        "Type: guests",
                        "ClassifyCase: /** a */ @k A: users as Active, guests as none;",
                        "Decorator: @k",
                        "ValueTyping: users as Active",
                        "Type: users",
                        "Type: Active",
                        "ValueTyping: guests as none",
                        "Type: guests",
                        "ClassifyCase: B: users as else;",
                        "ValueTyping: users as else",
                        "Type: users",
                        "ClassifyCase: C;",
                    ],
                ),
                (
                    "ExceptionTyping は、any から、as の後ろの最後の字句まで",
                    "classify Failure of any exception {\n  Order: any exception as OutOfOrder | a.Unreadable;\n  Rest: any exception as else;\n}\n",
                    &[
                        "Classify: classify Failure of any exception {\n  Order: any exception as OutOfOrder | a.Unreadable;\n  Rest: any exception as else;\n}",
                        "ClassifyCase: Order: any exception as OutOfOrder | a.Unreadable;",
                        "ExceptionTyping: any exception as OutOfOrder | a.Unreadable",
                        "ClassifyCase: Rest: any exception as else;",
                        "ExceptionTyping: any exception as else",
                    ],
                ),
                (
                    "BindDecl は、範囲に入る字句のすべて",
                    "bind orders to store.*;\n",
                    &[
                        "Bind: bind orders to store.*;",
                    ],
                ),
                (
                    "複数行の op: 説明のコメントから、本体を閉じる } まで。Param は、名前から、型の最後の字句まで",
                    "/** d */\nexport fn find(\n  id: string,\n  stages: list<Stage>,\n  first: Order on Stage.Open,\n  rest: Order[]?\n): Order? throws NotFound {\n  return g(id);\n}\n",
                    &[
                        "Op: /** d */\nexport fn find(\n  id: string,\n  stages: list<Stage>,\n  first: Order on Stage.Open,\n  rest: Order[]?\n): Order? throws NotFound {\n  return g(id);\n}",
                        "Param: id: string",
                        "Type: string",
                        "Param: stages: list<Stage>",
                        "Type: list<Stage>",
                        "Type: Stage",
                        "Param: first: Order on Stage.Open",
                        "Type: Order on Stage.Open",
                        "Param: rest: Order[]?",
                        "Type: Order[]?",
                        "Type: Order?",
                    ],
                ),
                (
                    "本体のない op は、; まで",
                    "fn f(): void;\n",
                    &[
                        "Op: fn f(): void;",
                    ],
                ),
                (
                    "ReadDecl",
                    "read fn all(limit: int): Order[] reads orders;\n",
                    &[
                        "Read: read fn all(limit: int): Order[] reads orders;",
                        "Param: limit: int",
                        "Type: int",
                        "Type: Order[]",
                    ],
                ),
                (
                    "EffectDecl",
                    "effect fn add(order: Order): Receipt throws Full effects orders.post;\n",
                    &[
                        "Effect: effect fn add(order: Order): Receipt throws Full effects orders.post;",
                        "Param: order: Order",
                        "Type: Order",
                        "Type: Receipt",
                    ],
                ),
                (
                    "ExceptionDecl: 本体がなければ ; まで、あれば } まで",
                    "exception Gone;\nexception NotFound(message: string?): HttpError {\n  return { status: Status.NotFound, message: message };\n}\n",
                    &[
                        "Exception: exception Gone;",
                        "Exception: exception NotFound(message: string?): HttpError {\n  return { status: Status.NotFound, message: message };\n}",
                        "Param: message: string?",
                        "Type: string?",
                        "Type: HttpError",
                    ],
                ),
                (
                    "Decorator は、@ から、引数がなければ名前まで、あれば ) まで",
                    "@m\n@a.b(1, name: \"x\")\n@c(\n  [1, 2],\n  A | B\n)\nmodel M { @k() id: string; }\n",
                    &[
                        "Model: @m\n@a.b(1, name: \"x\")\n@c(\n  [1, 2],\n  A | B\n)\nmodel M { @k() id: string; }",
                        "Decorator: @m",
                        "Decorator: @a.b(1, name: \"x\")",
                        "Decorator: @c(\n  [1, 2],\n  A | B\n)",
                        "Field: @k() id: string;",
                        "Decorator: @k()",
                        "Type: string",
                    ],
                ),
                (
                    "decorator fn: 本体があれば } まで、なければ ; まで",
                    "@repeatable\nexport decorator fn audited(next: fn, label: string?, ...more: string | int): outer throws Offline catches Gone halts Stop reads counter effects step {\n  next();\n}\ndecorator fn limited(): throws LimitExceeded prevents effects;\n",
                    &[
                        "DecoratorFn: @repeatable\nexport decorator fn audited(next: fn, label: string?, ...more: string | int): outer throws Offline catches Gone halts Stop reads counter effects step {\n  next();\n}",
                        "Type: string?",
                        "Type: string",
                        "Type: int",
                        "DecoratorFn: decorator fn limited(): throws LimitExceeded prevents effects;",
                    ],
                ),
                (
                    "decorator for",
                    "decorator known() for case of Known, case, field;\n/** d */\nexport decorator tags(first: string, ...more: string | int) for op, effect;\n",
                    &[
                        "DecoratorFor: decorator known() for case of Known, case, field;",
                        "Type: Known",
                        "DecoratorFor: /** d */\nexport decorator tags(first: string, ...more: string | int) for op, effect;",
                        "Type: string",
                        "Type: string",
                        "Type: int",
                    ],
                ),
                (
                    "名前付きのデコレータ。AliasDecorator.target は、名前から、) まで",
                    "decorator alias = plain(1, name: \"x\");\n/** d */\nexport decorator short = a.b();\n",
                    &[
                        "DecoratorAlias: decorator alias = plain(1, name: \"x\");",
                        "Decorator: plain(1, name: \"x\")",
                        "DecoratorAlias: /** d */\nexport decorator short = a.b();",
                        "Decorator: a.b()",
                    ],
                ),
                (
                    "TypeExpr は、頭の最初の字句から、後ろに付く []、?、絞り込みの、最後の字句まで。形の語は、> まで",
                    "model M {\n  a: Order;\n  b: \"open\";\n  c: Order?;\n  d: Order??;\n  e: Order[];\n  f: list<Order>;\n  g: list<Order on Stage.Open>[]?;\n  h: Order on Stage.Accepted | Stage.Shipped;\n  i: nullable<list<Order>?>;\n}\n",
                    &[
                        "Model: model M {\n  a: Order;\n  b: \"open\";\n  c: Order?;\n  d: Order??;\n  e: Order[];\n  f: list<Order>;\n  g: list<Order on Stage.Open>[]?;\n  h: Order on Stage.Accepted | Stage.Shipped;\n  i: nullable<list<Order>?>;\n}",
                        "Field: a: Order;",
                        "Type: Order",
                        "Field: b: \"open\";",
                        "Type: \"open\"",
                        "Field: c: Order?;",
                        "Type: Order?",
                        "Field: d: Order??;",
                        "Type: Order??",
                        "Field: e: Order[];",
                        "Type: Order[]",
                        "Field: f: list<Order>;",
                        "Type: list<Order>",
                        "Type: Order",
                        "Field: g: list<Order on Stage.Open>[]?;",
                        "Type: list<Order on Stage.Open>[]?",
                        "Type: Order on Stage.Open",
                        "Field: h: Order on Stage.Accepted | Stage.Shipped;",
                        "Type: Order on Stage.Accepted | Stage.Shipped",
                        "Field: i: nullable<list<Order>?>;",
                        "Type: nullable<list<Order>?>",
                        "Type: list<Order>?",
                        "Type: Order",
                    ],
                ),
                (
                    "複数行の型の式",
                    "state orders:\n  list<\n    Order on Stage.Open\n  >[];\n",
                    &[
                        "State: state orders:\n  list<\n    Order on Stage.Open\n  >[];",
                        "Type: list<\n    Order on Stage.Open\n  >[]",
                        "Type: Order on Stage.Open",
                    ],
                ),
                (
                    "行の終わりのコメント（//）は、宣言の範囲にも、要素の範囲にも、入らない",
                    "// 前\n/** d */\n@m export model M { a: T; } // c\nmodel N { // 中\n  b: T; // 後ろ\n} // 終わり\n",
                    &[
                        "Model: /** d */\n@m export model M { a: T; }",
                        "Decorator: @m",
                        "Field: a: T;",
                        "Type: T",
                        "Model: model N { // 中\n  b: T; // 後ろ\n}",
                        "Field: b: T;",
                        "Type: T",
                    ],
                ),
                (
                    "木から欠けた要素を持つ宣言の範囲は、欠けた要素の字句を含む",
                    "model A { first second: int; ok: string; third: ; }\nunion U { A: M; B C: M; }\n",
                    &[
                        "Model: model A { first second: int; ok: string; third: ; }",
                        "Field: ok: string;",
                        "Type: string",
                        "Union: union U { A: M; B C: M; }",
                        "UnionMember: A: M;",
                        "Type: M",
                    ],
                ),
                (
                    "any case of M? の M の範囲に、? は入らない",
                    "decorator fn opt(x: any case of M?);\n",
                    &[
                        "DecoratorFn: decorator fn opt(x: any case of M?);",
                        "Type: M",
                    ],
                ),
                (
                    "any case of と case of の後ろの型の式は、絞り込みの、最後のケースまで",
                    "decorator fn d(x: any case of M on K.A);\ndecorator e for case of a.M on K.A | K.B;\n",
                    &[
                        "DecoratorFn: decorator fn d(x: any case of M on K.A);",
                        "Type: M on K.A",
                        "DecoratorFor: decorator e for case of a.M on K.A | K.B;",
                        "Type: a.M on K.A | K.B",
                    ],
                ),
                (
                    "残りの引数の型の式は、形の語の > まで",
                    "decorator d(...more: list<A>) for model;\n",
                    &[
                        "DecoratorFor: decorator d(...more: list<A>) for model;",
                        "Type: list<A>",
                        "Type: A",
                    ],
                ),
                (
                    "any case of M[]? の型の式に、[] は入り、? は入らない",
                    "decorator fn d(x: any case of M[]?);\n",
                    &["DecoratorFn: decorator fn d(x: any case of M[]?);", "Type: M[]"],
                ),
            ],
        );
        tree_cases(
            t,
            &[
                (
                    "捨てるコメント（// と /* */）は、木に入らない。説明のコメントは、宣言の修飾",
                    "// 行のコメント\nnamespace a.b {\n  /* 捨てる */\n  /** 説明 */\n  model M { x: string[]; }\n}\n",
                    &["Model: /** 説明 */ M { x: string[]; }"],
                ),
                (
                    "捨てるコメントは、宣言と宣言の間でも、木に入らない",
                    "state a: int; // b\n/* c */ state d: int; /** e */ state e: int;\n",
                    &["State: a: int", "State: d: int", "State: /** e */ e: int"],
                ),
                (
                    "対の「}」のない名前空間の中の宣言は、並びに入らない",
                    "model Top { x: int; }\nnamespace a {\n  fn f();\n  namespace inner { }\n",
                    &["Model: Top { x: int; }"],
                ),
            ],
        );
        t.case(
            "名前空間の中の宣言ごとに、木一つ: 修飾と本体を持つ宣言、本体のない宣言、名前の位置が予約語の宣言、try の文とレコードリテラルを持つ op",
            || {
                let source = "namespace a {\n  /** d */ @m.k export model M extends B { x: string; }\n  fn f();\n  model else { }\n  fn g() { try { h(); } catch (e) { k({ a: 1 }); }; }\n}\n";
                assert_trees(
                    source,
                    &["Model: /** d */ @m.k export M extends B { x: string; }", "Op: f()", "Op: g() { try { h(); } catch (e) { k(rec{a: lit(1)}); }; }"],
                );
                assert_diagnostics(
                    source,
                    &[
                        spans(MISSING, 2, 13, 3),
                        spans(MISSING, 2, 40, 1),
                        at(SYN, "else"),
                        spans(MISSING, 5, 18, 1),
                        spans(MISSING, 5, 37, 1),
                    ],
                );
            },
        );
        span_cases(
            t,
            &[
                (
                    "ValueTyping は、as の前の型の「?」と、as の後ろの型の「[]」も含む",
                    "classify K of User?, list<A> {\n  A: User? as none, list<A> as B[];\n}\n",
                    &[
                        "Classify: classify K of User?, list<A> {\n  A: User? as none, list<A> as B[];\n}",
                        "Type: User?",
                        "Type: list<A>",
                        "Type: A",
                        "ClassifyCase: A: User? as none, list<A> as B[];",
                        "ValueTyping: User? as none",
                        "Type: User?",
                        "ValueTyping: list<A> as B[]",
                        "Type: list<A>",
                        "Type: A",
                        "Type: B[]",
                    ],
                ),
                (
                    "「[]」と「?」が続く型の式は、最後の「]」まで",
                    "state s: Order[]?[];\n",
                    &["State: state s: Order[]?[];", "Type: Order[]?[]"],
                ),
                (
                    "後ろの印の後ろに、絞り込みのある型の式は、最後のケースまで",
                    "state s: Order[]? on Stage.Open;\n",
                    &[
                        "State: state s: Order[]? on Stage.Open;",
                        "Type: Order[]? on Stage.Open",
                    ],
                ),
                (
                    "形の語の中の絞り込み: 型の式ごとに、範囲一つ",
                    "state s: list<nullable<Order on Stage.Open>?>[];\n",
                    &[
                        "State: state s: list<nullable<Order on Stage.Open>?>[];",
                        "Type: list<nullable<Order on Stage.Open>?>[]",
                        "Type: nullable<Order on Stage.Open>?",
                        "Type: Order on Stage.Open",
                    ],
                ),
                (
                    "引数のない、修飾した名前のデコレータの適用は、名前まで",
                    "@a.b\nmodel M { id: string; }\n",
                    &[
                        "Model: @a.b\nmodel M { id: string; }",
                        "Decorator: @a.b",
                        "Field: id: string;",
                        "Type: string",
                    ],
                ),
                (
                    "AliasDecorator.target: 空の丸括弧と、角括弧を持つ引数も、名前から、) まで",
                    "decorator empty = plain();\ndecorator listed = plain([1, 2]);\n",
                    &[
                        "DecoratorAlias: decorator empty = plain();",
                        "Decorator: plain()",
                        "DecoratorAlias: decorator listed = plain([1, 2]);",
                        "Decorator: plain([1, 2])",
                    ],
                ),
            ],
        );
    }

    fn analyzer_req13(&self, t: &mut Suite) {
        tree_cases(
            t,
            &[
                (
                    "OpDecl.body: 本体",
                    "fn f(): User { val x = g(); return x; }\n",
                    &["Op: f() : User { val x = g(); return x; }"],
                ),
                ("OpDecl.body: 「;」で終われば、ない", "fn f(): User;\n", &["Op: f() : User"]),
                (
                    "ExceptionDecl: shape と body は、二つとも、ある",
                    "exception NotFound(message: string?): HttpError { return { status: Status.NotFound, message }; }\n",
                    &["Exception: NotFound(message: string?): HttpError { return rec{status: Status.NotFound, message}; }"],
                ),
                (
                    "ExceptionDecl: shape と body は、二つとも、ない",
                    "exception Gone;\nexception Taken(name: string);\n",
                    &["Exception: Gone()", "Exception: Taken(name: string)"],
                ),
                (
                    "FnDecorator.body: 本体",
                    "decorator fn audited(next: fn) { note(); next(); }\n",
                    &["DecoratorFn: marks=[] audited(next: fn) { note(); next(); }"],
                ),
                (
                    "FnDecorator.body: 「;」で終われば、ない",
                    "decorator fn limited(): throws LimitExceeded;\n",
                    &["DecoratorFn: marks=[] limited(): throws LimitExceeded"],
                ),
                (
                    "誤りのある本体を持つ宣言も、木になる",
                    "exception Gone: HttpError { val = g(); return { status: 410 }; }\ndecorator fn audited(next: fn) { throw E; next(); }\n",
                    &[
                        "Exception: Gone(): HttpError { return rec{status: lit(410)}; unread[val] }",
                        "DecoratorFn: marks=[] audited(next: fn) { next(); unread[throw] }",
                    ],
                ),
            ],
        );
        body_cases(
            t,
            &[
                ("Block: 文の並び", "val x = g(); return x;", "{ val x = g(); return x; }"),
                ("Block: 文のないブロック", "", "{ }"),
                (
                    "ArmBlock の最後の throw の文は、Block.closing",
                    "match (m by K) { A => { g(); throw Gone(m); }; else => { throw Lost; }; }",
                    "{ match (m by K) { A => { g(); throw Gone(m); }; else => { throw Lost; }; }; }",
                ),
                (
                    "CatchBlock の最後の throw の文は、Block.closing",
                    "try { g(); } catch (e) { note(); throw e; }",
                    "{ try { g(); } catch (e) { note(); throw e; }; }",
                ),
                (
                    "頭に誤りのある文は、木に入らず、その最初の字句が、unread に入る",
                    "g(); val = h(); k();",
                    "{ g(); k(); unread[val] }",
                ),
                (
                    "修飾を持つ文の unread は、修飾の最初の字句",
                    "/** d */ g(); k();",
                    "{ k(); unread[/** d */] }",
                ),
                (
                    "頭に誤りのある文の中のブロックも、木にならない",
                    "for (val of xs) { g(); } k();",
                    "{ k(); unread[for] }",
                ),
                (
                    "頭に誤りのあるアームは、木に入らず、ほかのアームは、入る",
                    "match (m by K) { A => g(); B | C => h(); else => none; }",
                    "{ match (m by K) { A => g(); else => kw(none); unread[B] }; }",
                ),
                (
                    "try の文は、catch の頭に誤りがあれば、木に入らない",
                    "try { g(); } catch (e extra) { h(); } k();",
                    "{ k(); unread[try] }",
                ),
                (
                    "try の文は、try の頭に誤りがあれば、木に入らない",
                    "try now { g(); } catch (e) { h(); } k();",
                    "{ k(); unread[try] }",
                ),
                (
                    "並びを外した要素: Block の中の throw の文",
                    "g(); throw E; k();",
                    "{ g(); k(); unread[throw] }",
                ),
                (
                    "並びを外した要素: Block の、最後の throw の文も",
                    "g(); throw E;",
                    "{ g(); unread[throw] }",
                ),
                (
                    "並びを外した要素: ArmBlock の、最後でない throw の文",
                    "match (m by K) { A => { throw E; g(); }; }",
                    "{ match (m by K) { A => { g(); unread[throw] }; }; }",
                ),
                (
                    "並びを外した要素: 二つの throw の文は、最後のものだけが、closing",
                    "match (m by K) { A => { throw E; throw F; }; }",
                    "{ match (m by K) { A => { throw F; unread[throw] }; }; }",
                ),
                (
                    "並びを外した要素: すぐ後ろが catch でない try",
                    "try { g(); } k();",
                    "{ k(); unread[try] }",
                ),
                (
                    "並びを外した要素: すぐ前が try でない catch",
                    "g(); catch (e) { h(); }",
                    "{ g(); unread[catch] }",
                ),
                (
                    "並びを外した要素: else のアームの後ろのアーム",
                    "match (m by K) { A => g(); else => none; B => h(); }",
                    "{ match (m by K) { A => g(); else => kw(none); unread[B] }; }",
                ),
                (
                    "並びを外した要素: 二つ目の else のアーム",
                    "match (m by K) { A => g(); else => none; else => h(); }",
                    "{ match (m by K) { A => g(); else => kw(none); unread[else] }; }",
                ),
                (
                    "並びを外した要素: 前に、else でないアームのない、else のアーム",
                    "match (m by K) { else => g(); }",
                    "{ match (m by K) { unread[else] }; }",
                ),
                (
                    "要素の数: アームのない match の文",
                    "match (m by K) { } k();",
                    "{ k(); unread[match] }",
                ),
                (
                    "要素の数: アームのない match を値に持つ val",
                    "val x = match (m by K) { }; k();",
                    "{ k(); unread[val] }",
                ),
                (
                    "要素の数: アームのない match を値に持つ、値を入れる文",
                    "x = match (m by K) { }; k();",
                    "{ k(); unread[x] }",
                ),
                (
                    "要素の数: アームのない match を値に持つ、集める文",
                    "xs collect match (m by K) { }; k();",
                    "{ k(); unread[xs] }",
                ),
                (
                    "要素の数: アームのない match を値に持つ return",
                    "k(); return match (m by K) { };",
                    "{ k(); unread[return] }",
                ),
                (
                    "要素の数: アームのない CatchArms を持つ try の文",
                    "try { g(); } catch (e by K) { } k();",
                    "{ k(); unread[try] }",
                ),
                (
                    "要素の数: アームが一つの disjoint",
                    "disjoint { g(); } k();",
                    "{ k(); unread[disjoint] }",
                ),
                (
                    "要素の数: アームのない disjoint",
                    "disjoint { } k();",
                    "{ k(); unread[disjoint] }",
                ),
                (
                    "要素の数: 頭に誤りのある、disjoint のアームも、数える",
                    "disjoint { g(); return x; }",
                    "{ disjoint { g(); unread[return] }; }",
                ),
                (
                    "要素の数: 頭に誤りのある、match のアームも、数える",
                    "match (m by K) { A | B => g(); }",
                    "{ match (m by K) { unread[A] }; }",
                ),
                (
                    "中のブロックに誤りのある文は、木に入る",
                    "for (val x of xs) { val = g(); h(); }",
                    "{ for (x of xs) { h(); unread[val] }; }",
                ),
                (
                    "アームの一つに誤りのある match を値に持つ val は、木に入る",
                    "val w = match (m by K) { A => 1; B | C => 2; };",
                    "{ val w = match (m by K) { A => lit(1); unread[B] }; }",
                ),
                (
                    "unread は、書いた順",
                    "val = g(); k(); throw E; h(); catch (e) { }",
                    "{ k(); h(); unread[val, throw, catch] }",
                ),
                (
                    "入れ子: ブロックの中のブロック",
                    "for (val x of xs) { for (val y of x.ys) { g(y); } }",
                    "{ for (x of xs) { for (y of x.ys) { g(y); }; }; }",
                ),
                (
                    "入れ子: match の中の match",
                    "match (m by K) { A => { match (n by L) { B => g(); else => { h(); }; } }; else => none; }",
                    "{ match (m by K) { A => { match (n by L) { B => g(); else => { h(); }; }; }; else => kw(none); }; }",
                ),
                (
                    "入れ子: 深い所の誤りは、その文だけが、欠ける",
                    "for (val x of xs) { match (x by K) { A => { val = g(); h(); }; } }",
                    "{ for (x of xs) { match (x by K) { A => { h(); unread[val] }; }; }; }",
                ),
            ],
        );
        fault_cases(
            t,
            &[
                (
                    "並びの誤りの診断は、ブロック一つにつき、一つ: 最初の、並びを外した要素の、最初の字句",
                    "throw A; g(); throw B;",
                    &[("throw", 0)], &[("g", 0)],
                ),
                (
                    "要素の数が足りない match の診断は、ブロックを閉じる「}」",
                    "match (m by K) { }",
                    &[("}", 0)], &[],
                ),
                (
                    "要素の数が足りない disjoint の診断は、ブロックを閉じる「}」",
                    "disjoint { g(); }",
                    &[("}", 0)], &[],
                ),
                (
                    "要素の数が足りない CatchArms の診断は、ブロックを閉じる「}」",
                    "try { g(); } catch (e by K) { }",
                    &[("}", 1)], &[],
                ),
                (
                    "頭に誤りのある文の中のブロックの誤りは、診断になる",
                    "for (val of xs) { val = g(); }",
                    &[("of", 0), ("=", 0)], &[],
                ),
                (
                    "頭に誤りのあるアームを数えるので、アームの数の診断は、出ない",
                    "match (m by K) { A | B => g(); }",
                    &[("|", 0)], &[("K", 0), ("m", 1)],
                ),
            ],
        );
        t.case(
            "range: Block は「{」から「}」、Stmt は「;」まで、Call は「)」まで",
            || {
                assert_ranges(
                    "fn f() { g(x); }\n",
                    &["Block: { g(x); }", "Stmt: g(x);", "Call: g(x)"],
                );
            },
        );
        t.case(
            "range: 「;」を省いた文は、最後の「}」まで。入れ子のブロック",
            || {
                assert_ranges(
                    "fn f() { for (val x of xs) { g(x); } }\n",
                    &[
                        "Block: { for (val x of xs) { g(x); } }",
                        "Stmt: for (val x of xs) { g(x); }",
                        "Block: { g(x); }",
                        "Stmt: g(x);",
                        "Call: g(x)",
                    ],
                );
            },
        );
        body_cases(
            t,
            &[
                (
                    "並びの誤りの字句が、読めない字句でも、その要素は、unread に入る",
                    "match (m by K) { A => g(); else => h(); $ => k(); }",
                    "{ match (m by K) { A => g(); else => h(); unread[$] }; }",
                ),
                (
                    "修飾を持つ try の文の unread は、修飾の最初の字句、一つ",
                    "/** d */ try { g(); } catch (e) { h(); } k();",
                    "{ k(); unread[/** d */] }",
                ),
                (
                    "修飾を持つアームの unread は、修飾の最初の字句",
                    "match (m by K) { @m A => g(); B => h(); }",
                    "{ match (m by K) { B => h(); unread[@] }; }",
                ),
            ],
        );
        fault_cases(
            t,
            &[
                (
                    "catch のない try の診断は、try のブロックを閉じる「}」の、すぐ後ろの字句: 次の要素の、最初の字句",
                    "try { g(); } k();",
                    &[("k", 0)], &[("k", 0)],
                ),
                (
                    "catch のない try の診断: 次の要素がなければ、囲むブロックを閉じる「}」",
                    "try { g(); }",
                    &[("}", 1)], &[],
                ),
                (
                    "catch のない try の診断: 入れ子のブロックでは、そのブロックを閉じる「}」",
                    "for (val x of xs) { try { g(x); } }",
                    &[("}", 1)], &[("xs", 0)],
                ),
                (
                    "修飾を持つ文の、頭の誤りの位置は、修飾の最初の字句: デコレータの適用",
                    "@m g(); k();",
                    &[("@", 0)], &[("k", 0)],
                ),
                (
                    "修飾を持つ文の、頭の誤りの位置は、修飾の最初の字句: 説明のコメント",
                    "k(); /** d */ g();",
                    &[("/** d */", 0)], &[("k", 0)],
                ),
                (
                    "修飾を持つ try の文の、頭の誤りの位置は、修飾の最初の字句",
                    "/** d */ try { g(); } catch (e) { h(); }",
                    &[("/** d */", 0)], &[],
                ),
                (
                    "修飾を持つアームの、頭の誤りの位置は、修飾の最初の字句",
                    "match (m by K) { /** d */ A => g(); B => h(); }",
                    &[("/** d */", 0)], &[("K", 0), ("m", 1), ("h", 1)],
                ),
                (
                    "誤りのある要素の中のブロック: 頭が catch で、by があれば、アームの並び",
                    "try { g(); } catch (e by K extra) { A => h(); else => k(); }",
                    &[("extra", 0)], &[],
                ),
                (
                    "誤りのある要素の中のブロック: by のある catch の、アームの並びの誤り",
                    "try { g(); } catch (e by K extra) { A => h(); else => k(); B => g(); }",
                    &[("extra", 0), ("B", 0)], &[],
                ),
                (
                    "誤りのある要素の中のブロック: 頭が catch なら、最後に throw の文を書ける",
                    "try { g(); } catch (e extra) { h(); throw e; }",
                    &[("extra", 0)], &[],
                ),
                (
                    "誤りのある要素の中のブロック: 頭が catch でも、最後でない throw の文は、並びの誤り",
                    "try { g(); } catch (e extra) { throw e; h(); }",
                    &[("extra", 0), ("throw", 0)], &[],
                ),
                (
                    "誤りのある要素の中のブロック: 先端に match があれば、アームの並び",
                    "val = match (m by K) { A => g(); B => h(); }",
                    &[("=", 0)], &[],
                ),
                (
                    "誤りのある要素の中のブロック: 先端に match があれば、アームの数も、数える",
                    "val = match (m by K) { }",
                    &[("=", 0), ("}", 0)], &[],
                ),
                (
                    "誤りのある要素の中のブロック: 引数に書いた match の波括弧も、アームの並び",
                    "g(match (m by K) { A => 1; B => 2; }); k();",
                    &[("match", 0)], &[("k", 0)],
                ),
                (
                    "誤りのある要素の中のブロック: アームの本体に書いた match の波括弧も、アームの並び",
                    "match (m by K) { A => match (n by L) { B => g(); else => h(); }; C => h(); }",
                    &[("match", 1)], &[("K", 0), ("m", 1), ("h", 3)],
                ),
                (
                    "誤りのある要素の中のブロック: 頭が disjoint で、次が「{」なら、disjoint のアームの並び",
                    "@m disjoint { g(); return x; }",
                    &[("@", 0), ("return", 0)], &[],
                ),
                (
                    "誤りのある要素の中のブロック: disjoint のアームの数も、数える",
                    "@m disjoint { g(); }",
                    &[("@", 0), ("}", 0)], &[],
                ),
                (
                    "誤りのある要素の中のブロック: 先端に「=>」があれば、最後に throw の文を書ける",
                    "match (m by K) { A | B => { g(); throw E; }; C => h(); }",
                    &[("|", 0)], &[("K", 0), ("m", 1), ("h", 2)],
                ),
                (
                    "誤りのある要素の中のブロック: 先端に「=>」があっても、最後でない throw の文は、並びの誤り",
                    "match (m by K) { A | B => { throw E; g(); }; C => h(); }",
                    &[("|", 0), ("throw", 0)], &[("K", 0), ("m", 1), ("h", 2)],
                ),
                (
                    "誤りのある要素の中のブロック: ほかは、文の並び（for）",
                    "for (val of xs) { g(); throw E; }",
                    &[("of", 0), ("throw", 0)], &[],
                ),
                (
                    "誤りのある要素の中のブロック: ほかは、文の並び（try）",
                    "try now { g(); throw E; } catch (e) { h(); }",
                    &[("now", 0), ("throw", 0)], &[],
                ),
            ],
        );
        t.case(
            "並びの誤りの字句が、読めない字句なら、並びの誤りの診断は、出ない: アーム",
            || {
                assert_diagnostics(
                    &op_source("match (m by K) { A => g(); else => h(); $ => k(); }"),
                    &[
                        spans(MISSING, 1, 17, 1),
                        spans(MISSING, 1, 22, 1),
                        spans(MISSING, 1, 32, 1),
                        spans(MISSING, 1, 45, 1),
                        at(SYN, "$"),
                    ],
                );
            },
        );
        t.case(
            "並びの誤りの字句が、範囲を超えるリテラルなら、並びの誤りの診断は、出ない: アーム",
            || {
                assert_diagnostics(
                    &op_source(
                        "match (m by K) { A => g(); else => h(); 9223372036854775808 => k(); }",
                    ),
                    &[
                        spans(MISSING, 1, 17, 1),
                        spans(MISSING, 1, 22, 1),
                        spans(MISSING, 1, 32, 1),
                        spans(MISSING, 1, 45, 1),
                        at(LIT, "9223372036854775808"),
                    ],
                );
            },
        );
        t.case("並びの誤りの字句が、読めない字句なら、並びの誤りの診断は、出ない: catch のない try の、次の要素", || {
            assert_diagnostics(&op_source("try { g(); } $ k();"), &[at(SYN, "$")]);
        });
        t.case("並びの誤りの字句が、範囲を超えるリテラルなら、並びの誤りの診断は、出ない: catch のない try の、次の要素", || {
            assert_diagnostics(
                &op_source("try { g(); } 9223372036854775808 k();"),
                &[at(LIT, "9223372036854775808")],
            );
        });
        tree_cases(
            t,
            &[
                (
                    "exception の本体も、文の並び: throw の文は、並びを外した要素",
                    "exception Gone: HttpError { throw E; }\n",
                    &["Exception: Gone(): HttpError { unread[throw] }"],
                ),
                (
                    "decorator fn の本体も、文の並び: 最後の throw の文も、並びを外した要素",
                    "decorator fn audited(next: fn) { next(); throw E; }\n",
                    &["DecoratorFn: marks=[] audited(next: fn) { next(); unread[throw] }"],
                ),
            ],
        );
        t.case(
            "exception と decorator fn の本体の、並びを外した throw の文は、SYN_REQ3",
            || {
                assert_diagnostics(
                    "exception Gone: HttpError {\n  throw E;\n}\ndecorator fn audited(next: fn) {\n  next();\n  throw E;\n}\n",
                    &[
                        spans(MISSING, 1, 17, 9),
                        spans(SYN, 2, 3, 5),
                        spans(SYN, 6, 3, 5),
                    ],
                );
            },
        );
        body_cases(
            t,
            &[
                (
                    "並びを外した要素: throw の文だけの Block",
                    "throw E;",
                    "{ unread[throw] }",
                ),
                (
                    "並びを外した要素: for のブロックの throw の文",
                    "for (val i of xs) { throw E; }",
                    "{ for (i of xs) { unread[throw] }; }",
                ),
                (
                    "並びを外した要素: try のブロックの throw の文",
                    "try { throw E; } catch (e) { g(); }",
                    "{ try { unread[throw] } catch (e) { g(); }; }",
                ),
                (
                    "並びを外した要素: disjoint の、ブロックのアームの throw の文",
                    "disjoint { { throw E; } g(); }",
                    "{ disjoint { { unread[throw] }; g(); }; }",
                ),
                (
                    "並びを外した要素: catch のない try だけのブロック",
                    "try { g(); }",
                    "{ unread[try] }",
                ),
                (
                    "読めない字句のある文は、木に入らない",
                    "val x = g($);",
                    "{ unread[val] }",
                ),
                (
                    "範囲を超えるリテラルのある文は、木に入らない",
                    "val x = g(9223372036854775808);",
                    "{ unread[val] }",
                ),
                (
                    "読めない字句のあるアームは、木に入らない",
                    "match (x by K) { A => $; C => g(); }",
                    "{ match (x by K) { C => g(); unread[A] }; }",
                ),
                (
                    "範囲を超えるリテラルのあるアームは、木に入らない",
                    "match (x by K) { A => 9223372036854775808; C => g(); }",
                    "{ match (x by K) { C => g(); unread[A] }; }",
                ),
                (
                    "読めない字句のある、disjoint のアームは、木に入らない",
                    "disjoint { f($); g(); }",
                    "{ disjoint { g(); unread[f] }; }",
                ),
                (
                    "範囲を超えるリテラルのある、disjoint のアームは、木に入らない",
                    "disjoint { f(9223372036854775808); g(); }",
                    "{ disjoint { g(); unread[f] }; }",
                ),
                (
                    "catch のない try の次の、範囲を超えるリテラルも、unread に入る",
                    "try { g(); } 9223372036854775808 h();",
                    "{ unread[try, 9223372036854775808] }",
                ),
                (
                    "外のブロックと、中のブロックの、頭に誤りのある文は、それぞれのブロックの unread",
                    "val = g(); for (val i of xs) { val = h(); k(i); }",
                    "{ for (i of xs) { k(i); unread[val] }; unread[val] }",
                ),
            ],
        );
        fault_cases(
            t,
            &[
                (
                    "throw の文だけの Block の診断は、その throw",
                    "throw E;",
                    &[("throw", 0)],
                    &[],
                ),
                (
                    "すぐ前が try でない catch の診断は、その catch",
                    "g(); catch (e) { h(); }",
                    &[("catch", 0)],
                    &[("g", 0)],
                ),
                (
                    "try のブロックの throw の文の診断",
                    "try { throw E; } catch (e) { g(); }",
                    &[("throw", 0)],
                    &[("g", 0)],
                ),
                (
                    "disjoint の、ブロックのアームの throw の文の診断",
                    "disjoint { { throw E; } g(); }",
                    &[("throw", 0)],
                    &[("g", 0)],
                ),
                (
                    "ArmBlock の、最後でない throw の文の診断",
                    "match (m by K) { A => { throw E; g(); }; }",
                    &[("throw", 0)],
                    &[("K", 0), ("m", 1), ("g", 0)],
                ),
                (
                    "二つ目の else のアームの診断は、その else",
                    "match (m by K) { A => g(); else => h(); else => k(); }",
                    &[("else", 1)],
                    &[("K", 0), ("m", 1), ("g", 0), ("h", 1)],
                ),
                (
                    "アームのない disjoint の診断は、ブロックを閉じる「}」",
                    "disjoint { }",
                    &[("}", 0)],
                    &[],
                ),
                (
                    "外のブロックと、中のブロックの、頭に誤りのある文の診断は、それぞれ",
                    "val = g(); for (val i of xs) { val = h(); k(i); }",
                    &[("=", 0), ("=", 1)],
                    &[("xs", 0), ("k", 0)],
                ),
            ],
        );
        t.case(
            "並び: 並びを外した throw の後ろの、try のない catch は、同じブロックの、二つ目の並びの誤り",
            || {
                assert_diagnostics(
                    "fn f() {\n  throw E;\n  catch (e) { h(); }\n}\n",
                    &[at(SYN, "throw")],
                );
            },
        );
        t.case(
            "頭に誤りのある、disjoint for の文: 中のブロックは、文の並び",
            || {
                assert_diagnostics(
                    "fn f() {\n  disjoint for (x xs) { val y = x; g(); }\n}\n",
                    &[spans(SYN, 2, 17, 1)],
                );
            },
        );
    }

    fn analyzer_req14(&self, t: &mut Suite) {
        body_cases(
            t,
            &[
                (
                    "ValDecl の一つ目の形: 名前を並べる",
                    "val a, b: T, c;",
                    "{ val a, b: T, c; }",
                ),
                (
                    "ValDecl の一つ目の形: 名前一つ",
                    "val held; val kept: list<Held>[];",
                    "{ val held; val kept: list<Held>[]; }",
                ),
                (
                    "ValDecl の二つ目の形: 値と一緒に宣言する",
                    "val x = g(y); val z: T = y;",
                    "{ val x = g(y); val z: T = y; }",
                ),
                (
                    "ValDecl: 「,」で名前を並べた後ろの「=」は、順序の違反",
                    "val a, b = g(); k();",
                    "{ k(); unread[val] }",
                ),
                ("Assign", "x = g(y); z = y;", "{ x = g(y); z = y; }"),
                (
                    "Collect",
                    "xs collect g(x); ys collect y;",
                    "{ xs collect g(x); ys collect y; }",
                ),
                ("Return: 呼び出し", "return g(x);", "{ return g(x); }"),
                ("Return: Atom", "return x ?? y;", "{ return x ?? y; }"),
                (
                    "Call の文: 修飾した名前は、Call",
                    "a.b.g(x); h();",
                    "{ a.b.g(x); h(); }",
                ),
                (
                    "修飾しない名前の、次の字句で分かれる: 「=」、collect、ほか",
                    "x = y; x collect y; x(y);",
                    "{ x = y; x collect y; x(y); }",
                ),
                (
                    "Match の文",
                    "match (m by K) { A => g(); }",
                    "{ match (m by K) { A => g(); }; }",
                ),
                (
                    "Disjoint: 文の一つのアーム（Arm.Single）",
                    "disjoint { a = f(x); b = g(x); }",
                    "{ disjoint { a = f(x); b = g(x); }; }",
                ),
                (
                    "Disjoint: ブロックのアーム（Arm.Block）",
                    "disjoint { { val t = f(); a = t; } g(); }",
                    "{ disjoint { { val t = f(); a = t; }; g(); }; }",
                ),
                (
                    "Arm.Single の形: Assign、Collect、Call、Match、Disjoint、For",
                    "disjoint { a = f(); xs collect f(); g(); match (m by K) { A => g(); } disjoint { g(); h(); } for (val x of xs) { g(x); } disjoint for (val y of ys) { h(y); } }",
                    "{ disjoint { a = f(); xs collect f(); g(); match (m by K) { A => g(); }; disjoint { g(); h(); }; for (x of xs) { g(x); }; disjoint for (y of ys) { h(y); }; }; }",
                ),
                (
                    "Arm.Single に書けない文: val、return、throw",
                    "disjoint { g(); val x = h(); return x; throw E; }",
                    "{ disjoint { g(); unread[val, return, throw] }; }",
                ),
                (
                    "Arm.Single に書けない文: try、catch",
                    "disjoint { g(); h(); try { k(); } catch (e) { k(); } }",
                    "{ disjoint { g(); h(); unread[try, catch] }; }",
                ),
                (
                    "For",
                    "for (val line of order.lines) { g(line); }",
                    "{ for (line of order.lines) { g(line); }; }",
                ),
                (
                    "For: 前の disjoint は、For.disjoint",
                    "disjoint for (val o of orders) { g(o); }",
                    "{ disjoint for (o of orders) { g(o); }; }",
                ),
                (
                    "Try: by を書かなければ、Handler.Block",
                    "try { send(n); } catch (e) { note(n); }",
                    "{ try { send(n); } catch (e) { note(n); }; }",
                ),
                (
                    "Try: by を書けば、Handler.Arms",
                    "try { send(n); } catch (e by Failure) { Refused => note(n); Other => throw e; }",
                    "{ try { send(n); } catch (e by Failure) { Refused => note(n); Other => throw e; }; }",
                ),
                (
                    "Try: by の後ろは、修飾した名前でもよい",
                    "try { send(n); } catch (e by a.Failure) { Refused => note(n); else => throw e; }",
                    "{ try { send(n); } catch (e by a.Failure) { Refused => note(n); else => throw e; }; }",
                ),
                (
                    "文は、修飾を持てない: デコレータの適用",
                    "@m g(); k();",
                    "{ k(); unread[@] }",
                ),
                (
                    "アームは、修飾を持てない",
                    "match (m by K) { /** d */ A => g(); B => h(); }",
                    "{ match (m by K) { B => h(); unread[/** d */] }; }",
                ),
                (
                    "文の終わりの「;」は、すぐ前の字句が「}」なら、省ける",
                    "match (m by K) { A => g(); } for (val x of xs) { g(x); } return { a }",
                    "{ match (m by K) { A => g(); }; for (x of xs) { g(x); }; return rec{a}; }",
                ),
                (
                    "文の終わりの「;」は、すぐ前の字句が「}」でなければ、省けない",
                    "g() k();",
                    "{ unread[g] }",
                ),
            ],
        );
        fault_cases(
            t,
            &[
                (
                    "「,」で名前を並べた後ろの「=」の診断は、その「=」",
                    "val a, b = g();",
                    &[("=", 0)],
                    &[],
                ),
                (
                    "Arm.Single に書けない文の診断は、その頭の語: val、return、throw",
                    "disjoint { g(); val x = h(); return x; throw E; }",
                    &[("val", 0), ("return", 0), ("throw", 0)],
                    &[("g", 0)],
                ),
                (
                    "Arm.Single に書けない文の診断は、その頭の語: try、catch",
                    "disjoint { g(); h(); try { k(); } catch (e) { k(); } }",
                    &[("try", 0), ("catch", 0)],
                    &[("g", 0), ("h", 0)],
                ),
                (
                    "「;」を省いた文の診断は、次の文の、最初の字句",
                    "g() k();",
                    &[("k", 0)],
                    &[],
                ),
            ],
        );
        t.case(
            "range: Try.catching は、catch から、その波括弧を閉じる「}」まで",
            || {
                assert_ranges(
                    "fn f() { try { g(); } catch (e) { h(); } }\n",
                    &[
                        "Block: { try { g(); } catch (e) { h(); } }",
                        "Stmt: try { g(); } catch (e) { h(); }",
                        "Block: { g(); }",
                        "Stmt: g();",
                        "Call: g()",
                        "Catching: catch (e) { h(); }",
                        "Block: { h(); }",
                        "Stmt: h();",
                        "Call: h()",
                    ],
                );
            },
        );
        t.case(
            "range: Stmt は、文の最初の字句から。disjoint のアームの Stmt も",
            || {
                assert_ranges(
                    "fn f() { val x: T = y; disjoint { a = y; { b = y; } } }\n",
                    &[
                        "Block: { val x: T = y; disjoint { a = y; { b = y; } } }",
                        "Stmt: val x: T = y;",
                        "Stmt: disjoint { a = y; { b = y; } }",
                        "Stmt: a = y;",
                        "Block: { b = y; }",
                        "Stmt: b = y;",
                    ],
                );
            },
        );
        body_cases(
            t,
            &[
                (
                    "なくした書き方 const 名前 = 式 は、その文の頭の誤り",
                    "const x = g(); k();",
                    "{ k(); unread[const] }",
                ),
                (
                    "const は、予約語ではない: 次の字句が「=」なら、Assign",
                    "const = g();",
                    "{ const = g(); }",
                ),
                (
                    "レコードリテラルで終わる文は、「;」を省ける: ブロックの途中",
                    "val x = { a } k();",
                    "{ val x = rec{a}; k(); }",
                ),
                (
                    "レコードリテラルで終わる文は、「;」を省ける: 続けて二つ",
                    "x = { a } y = { b: 1 } return { x, y }",
                    "{ x = rec{a}; y = rec{b: lit(1)}; return rec{x, y}; }",
                ),
                (
                    "レコードリテラルで終わる文は、「;」を省ける: ブロックの最後",
                    "k(); xs collect { a }",
                    "{ k(); xs collect rec{a}; }",
                ),
                (
                    "レコードリテラルで終わる文は、「;」を省ける: 入れ子のブロックの中",
                    "for (val i of xs) { ys collect { i } g(i); }",
                    "{ for (i of xs) { ys collect rec{i}; g(i); }; }",
                ),
                (
                    "レコードリテラルで終わる文は、「;」を省ける: アームのブロックの中",
                    "match (m by K) { A => { x = { a } g(); }; }",
                    "{ match (m by K) { A => { x = rec{a}; g(); }; }; }",
                ),
                (
                    "レコードリテラルで終わる文: 中のレコードリテラルを閉じた「}」では、終わらない",
                    "val x = { a: { b } } k();",
                    "{ val x = rec{a: rec{b}}; k(); }",
                ),
                (
                    "レコードリテラルを閉じた「}」の次が「;」なら、その文の続き",
                    "val x = { a }; k();",
                    "{ val x = rec{a}; k(); }",
                ),
                (
                    "レコードリテラルを閉じた「}」の次が「??」なら、その文の続き",
                    "val x = { a } ?? b; val y = { a } ?? { b } k();",
                    "{ val x = rec{a} ?? b; val y = rec{a} ?? rec{b}; k(); }",
                ),
                (
                    "丸括弧の中の、レコードリテラルを閉じた「}」では、文は、終わらない",
                    "g({ a }, b); k({ a });",
                    "{ g(rec{a}, b); k(rec{a}); }",
                ),
                (
                    "角括弧の中の、レコードリテラルを閉じた「}」では、文は、終わらない",
                    "val x = [{ a }, { b }]; k();",
                    "{ val x = [rec{a}, rec{b}]; k(); }",
                ),
                (
                    "レコードリテラルの中の「;」では、文を、切らない",
                    "val x = { a; b }; k();",
                    "{ k(); unread[val] }",
                ),
                (
                    "丸括弧で終わる文は、レコードリテラルを渡していても、「;」を省けない",
                    "g({ a }) k();",
                    "{ unread[g] }",
                ),
                (
                    "名前で終わる文は、「;」を省けない",
                    "val x = y k();",
                    "{ unread[val] }",
                ),
                (
                    "角括弧で終わる文は、「;」を省けない",
                    "val x = [a] k();",
                    "{ unread[val] }",
                ),
                (
                    "アームの終わりの「;」は、省けない",
                    "match (m by K) { A => g() B => h(); }",
                    "{ match (m by K) { unread[A] }; }",
                ),
                (
                    "Assign の名前は、修飾しない名前: 修飾した名前の後ろの「=」は、順序の違反",
                    "a.b = g(); k();",
                    "{ k(); unread[a.b] }",
                ),
                (
                    "Collect の名前は、修飾しない名前: 修飾した名前の後ろの collect は、順序の違反",
                    "a.b collect g(); k();",
                    "{ k(); unread[a.b] }",
                ),
                (
                    "ValName の名前は、修飾しない名前",
                    "val a.b = g(); k();",
                    "{ k(); unread[val] }",
                ),
                (
                    "catch が受ける例外の名前は、修飾しない名前",
                    "try { g(); } catch (a.b) { h(); } k();",
                    "{ k(); unread[try] }",
                ),
                (
                    "for の丸括弧の中は、val から",
                    "for (x of xs) { g(); } k();",
                    "{ k(); unread[for] }",
                ),
            ],
        );
        fault_cases(
            t,
            &[
                (
                    "なくした書き方 const 名前 = 式 の診断は、const",
                    "const x = g(); k();",
                    &[("const", 0)],
                    &[("k", 0)],
                ),
                (
                    "レコードリテラルの中の「;」の診断は、その「;」一つ",
                    "val x = { a; b }; k();",
                    &[(";", 0)],
                    &[("k", 0)],
                ),
                (
                    "丸括弧で終わる文の後ろの、次の文の頭",
                    "g({ a }) k();",
                    &[("k", 0)],
                    &[],
                ),
                (
                    "名前で終わる文の後ろの、次の文の頭",
                    "val x = y k();",
                    &[("k", 0)],
                    &[],
                ),
                (
                    "角括弧で終わる文の後ろの、次の文の頭",
                    "val x = [a] k();",
                    &[("k", 0)],
                    &[],
                ),
                (
                    "アームの終わりの「;」がない所の診断は、次のアームの頭",
                    "match (m by K) { A => g() B => h(); }",
                    &[("B", 0)],
                    &[("K", 0), ("m", 1)],
                ),
                (
                    "修飾した名前の後ろの「=」",
                    "a.b = g(); k();",
                    &[("=", 0)],
                    &[("k", 0)],
                ),
                (
                    "修飾した名前の後ろの collect",
                    "a.b collect g(); k();",
                    &[("collect", 0)],
                    &[("k", 0)],
                ),
                (
                    "val の後ろの、修飾した名前",
                    "val a.b = g(); k();",
                    &[("a.b", 0)],
                    &[("k", 0)],
                ),
                (
                    "catch の丸括弧の中の、修飾した名前",
                    "try { g(); } catch (a.b) { h(); } k();",
                    &[("a.b", 0)],
                    &[("k", 0)],
                ),
                (
                    "for の丸括弧の中の、val でない字句",
                    "for (x of xs) { g(); } k();",
                    &[("x", 0)],
                    &[("k", 0)],
                ),
            ],
        );
        t.case(
            "range: 「;」を省いた、レコードリテラルで終わる文は、その「}」まで",
            || {
                assert_ranges(
                    "fn f() { val x = { a } k(); }\n",
                    &[
                        "Block: { val x = { a } k(); }",
                        "Stmt: val x = { a }",
                        "Record: { a }",
                        "Stmt: k();",
                        "Call: k()",
                    ],
                );
            },
        );
        t.case("range: Try.catching は、文の終わりの「;」を含まない。アームの並びの catch も、「}」まで", || {
            assert_ranges(
                "fn f() { try { g(); } catch (e by K) { A => h(); }; }\n",
                &[
                    "Block: { try { g(); } catch (e by K) { A => h(); }; }",
                    "Stmt: try { g(); } catch (e by K) { A => h(); };",
                    "Block: { g(); }",
                    "Stmt: g();",
                    "Call: g()",
                    "Catching: catch (e by K) { A => h(); }",
                    "MatchArm: A => h();",
                    "Call: h()",
                ],
            );
        });
        t.case("range: Block.closing の Throw と、disjoint のブロックのアームは、後ろの「;」を含まない", || {
            assert_ranges(
                "fn f() { disjoint { { g(); }; h(); } try { g(); } catch (e) { throw e; } }\n",
                &[
                    "Block: { disjoint { { g(); }; h(); } try { g(); } catch (e) { throw e; } }",
                    "Stmt: disjoint { { g(); }; h(); }",
                    "Block: { g(); }",
                    "Stmt: g();",
                    "Call: g()",
                    "Stmt: h();",
                    "Call: h()",
                    "Stmt: try { g(); } catch (e) { throw e; }",
                    "Block: { g(); }",
                    "Stmt: g();",
                    "Call: g()",
                    "Catching: catch (e) { throw e; }",
                    "Block: { throw e; }",
                    "Throw: throw e",
                ],
            );
        });
        t.case(
            "文の終わりの「;」が足りなければ、ブロックを閉じる「}」",
            || {
                assert_diagnostics("fn f() {\n  g()\n}\n", &[spans(SYN, 3, 1, 1)]);
            },
        );
        t.case(
            "文の終わりの「;」の後ろの「;」は、文でない",
            || {
                assert_diagnostics("fn f() {\n  g();;\n}\n", &[spans(SYN, 2, 7, 1)]);
            },
        );
    }

    fn analyzer_req15(&self, t: &mut Suite) {
        body_cases(
            t,
            &[
                (
                    "Call: 引数を書いていなければ、空。名前は、修飾した名前の字句一つ",
                    "g(); a.b.g(x, y);",
                    "{ g(); a.b.g(x, y); }",
                ),
                (
                    "Atom.terms: 「??」で区切った項の並び",
                    "val x = a ?? b ?? c; val y = a;",
                    "{ val x = a ?? b ?? c; val y = a; }",
                ),
                (
                    "Primary: Path、Literal、None",
                    "g(\"s\", 1, -1, 1.5, true, false, none, a.b, res.op);",
                    "{ g(lit(\"s\"), lit(1), lit(-1), lit(1.5), lit(true), lit(false), kw(none), a.b, res.op); }",
                ),
                (
                    "RecordLit と RecordField: 空、値を持つ形、値を省いた形、最後の「,」",
                    "g({ }, { a: 1, op: x, b }, { a, }, { a: x ?? y });",
                    "{ g(rec{}, rec{a: lit(1), op: x, b}, rec{a}, rec{a: x ?? y}); }",
                ),
                (
                    "ListLit: 空、最後の「,」、入れ子",
                    "g([], [a, b,], [[a], { b }]);",
                    "{ g([], [a, b], [[a], rec{b}]); }",
                ),
                (
                    "Match: 対象と、分類の名前。list と nullable も、その字句",
                    "match (in.token by nullable) { Some => g(); else => h(); } match (carts by list) { Empty => g(); else => h(); } match (user by store.Registration) { New => g(); else => h(); }",
                    "{ match (in.token by nullable) { Some => g(); else => h(); }; match (carts by list) { Empty => g(); else => h(); }; match (user by store.Registration) { New => g(); else => h(); }; }",
                ),
                (
                    "Match: 丸括弧のすぐ後ろが by なら、対象は、ない",
                    "match (by Checkout) { Open => g(); else => h(); }",
                    "{ match (by Checkout) { Open => g(); else => h(); }; }",
                ),
                (
                    "Match: 対象は、Atom",
                    "match (a ?? b by K) { A => g(); }",
                    "{ match (a ?? b by K) { A => g(); }; }",
                ),
                (
                    "MatchArm.cases: ケースの名前の並び",
                    "match (m by K) { A, B, C => g(); D => h(); }",
                    "{ match (m by K) { A, B, C => g(); D => h(); }; }",
                ),
                (
                    "ArmBody: Call、Atom、Throw、Block",
                    "match (m by K) { A => g(x); B => x ?? y; C => throw Gone(x); D => { g(); }; }",
                    "{ match (m by K) { A => g(x); B => x ?? y; C => throw Gone(x); D => { g(); }; }; }",
                ),
                (
                    "ElseArm: else のアームは、arms に入らず、rest",
                    "match (m by K) { A => g(); else => { g(); throw E; }; }",
                    "{ match (m by K) { A => g(); else => { g(); throw E; }; }; }",
                ),
                (
                    "アームの「=>」の次の「{」: レコードリテラル",
                    "match (m by K) { A => { }; B => { a: 1 }; C => { a, b }; D => { a }; E => { op: x }; }",
                    "{ match (m by K) { A => rec{}; B => rec{a: lit(1)}; C => rec{a, b}; D => rec{a}; E => rec{op: x}; }; }",
                ),
                (
                    "アームの「=>」の次の「{」: ArmBlock",
                    "match (m by K) { A => { g(); }; B => { a = g(); }; C => { val a; }; }",
                    "{ match (m by K) { A => { g(); }; B => { a = g(); }; C => { val a; }; }; }",
                ),
                (
                    "Throw: 丸括弧を書いていなければ、引数は、空。名前は、修飾した名前でもよい",
                    "match (m by K) { A => throw e; B => throw Gone(x, y); C => throw a.Gone(x); }",
                    "{ match (m by K) { A => throw e; B => throw Gone(x, y); C => throw a.Gone(x); }; }",
                ),
                (
                    "値の位置の match: ValDecl、Assign、Collect、return",
                    "val a = match (m by K) { A => 1; else => 2; }; b = match (m by K) { A => 1; else => 2; }; cs collect match (m by K) { A => 1; else => 2; }; return match (m by K) { A => 1; else => 2; };",
                    "{ val a = match (m by K) { A => lit(1); else => lit(2); }; b = match (m by K) { A => lit(1); else => lit(2); }; cs collect match (m by K) { A => lit(1); else => lit(2); }; return match (m by K) { A => lit(1); else => lit(2); }; }",
                ),
                (
                    "throw の後ろの、空の丸括弧は、順序の違反",
                    "match (m by K) { A => throw X(); B => g(); }",
                    "{ match (m by K) { B => g(); unread[A] }; }",
                ),
                (
                    "Call の名前の、二つ目から後ろの要素に、予約語は、書けない",
                    "a.op(x); k();",
                    "{ k(); unread[a.op] }",
                ),
                (
                    "Throw の名前の、二つ目から後ろの要素に、予約語は、書けない",
                    "match (m by K) { A => throw a.op; B => g(); }",
                    "{ match (m by K) { B => g(); unread[A] }; }",
                ),
                (
                    "Call の引数に、match は、書けない",
                    "g(match (m by K) { A => 1; }); k();",
                    "{ k(); unread[g] }",
                ),
                (
                    "Call の引数に、呼び出しは、書けない",
                    "g(h(x)); k();",
                    "{ k(); unread[g] }",
                ),
                (
                    "アームの本体に、match は、書けない",
                    "match (m by K) { A => match (n by L) { B => g(); }; C => h(); }",
                    "{ match (m by K) { C => h(); unread[A] }; }",
                ),
                (
                    "値を省いた RecordField の名前に、予約語は、書けない",
                    "g({ op }); k();",
                    "{ k(); unread[g] }",
                ),
                (
                    "間を空けた二つの「?」は、「??」ではない",
                    "val x = a ? ? b; k();",
                    "{ k(); unread[val] }",
                ),
            ],
        );
        fault_cases(
            t,
            &[
                (
                    "throw の後ろの、空の丸括弧の診断は、その「)」",
                    "match (m by K) { A => throw X(); B => g(); }",
                    &[(")", 2)],
                    &[("K", 0), ("m", 1), ("g", 0)],
                ),
                (
                    "Call の名前の、予約語の要素の診断は、その名前の字句",
                    "a.op(x); k();",
                    &[("a.op", 0)],
                    &[("k", 0)],
                ),
                (
                    "Throw の名前の、予約語の要素の診断は、その名前の字句",
                    "match (m by K) { A => throw a.op; B => g(); }",
                    &[("a.op", 0)],
                    &[("K", 0), ("m", 1), ("g", 0)],
                ),
                (
                    "Call の引数の呼び出しの診断は、名前の後ろの「(」",
                    "g(h(x)); k();",
                    &[("(", 2)],
                    &[("k", 0)],
                ),
                (
                    "値を省いた RecordField の、予約語の名前の診断は、その名前",
                    "g({ op }); k();",
                    &[("op", 0)],
                    &[("k", 0)],
                ),
                (
                    "間を空けた二つの「?」の診断は、一つ目の「?」",
                    "val x = a ? ? b; k();",
                    &[("?", 0)],
                    &[("k", 0)],
                ),
            ],
        );
        t.case("range: Match、MatchArm、ElseArm、Throw", || {
            assert_ranges(
                "fn f() { match (m by K) { A => g(); else => throw Gone(m); }; }\n",
                &[
                    "Block: { match (m by K) { A => g(); else => throw Gone(m); }; }",
                    "Stmt: match (m by K) { A => g(); else => throw Gone(m); };",
                    "Match: match (m by K) { A => g(); else => throw Gone(m); }",
                    "MatchArm: A => g();",
                    "Call: g()",
                    "ElseArm: else => throw Gone(m);",
                    "Throw: throw Gone(m)",
                ],
            );
        });
        t.case(
            "range: 丸括弧のない Throw は、名前まで。「;」を省いた match の文は、「}」まで",
            || {
                assert_ranges(
                    "fn f() { match (m by K) { A, B => { throw Lost; }; } }\n",
                    &[
                        "Block: { match (m by K) { A, B => { throw Lost; }; } }",
                        "Stmt: match (m by K) { A, B => { throw Lost; }; }",
                        "Match: match (m by K) { A, B => { throw Lost; }; }",
                        "MatchArm: A, B => { throw Lost; };",
                        "Block: { throw Lost; }",
                        "Throw: throw Lost",
                    ],
                );
            },
        );
        t.case(
            "range: RecordLit と ListLit は、括弧から、括弧まで",
            || {
                assert_ranges(
                    "fn f() { return { a: [x, y], b }; }\n",
                    &[
                        "Block: { return { a: [x, y], b }; }",
                        "Stmt: return { a: [x, y], b };",
                        "Record: { a: [x, y], b }",
                        "List: [x, y]",
                    ],
                );
            },
        );
        t.case(
            "range: 値を返す match の Match は、match から",
            || {
                assert_ranges(
                    "fn f() { val w = match (m by K) { A => 1; }; }\n",
                    &[
                        "Block: { val w = match (m by K) { A => 1; }; }",
                        "Stmt: val w = match (m by K) { A => 1; };",
                        "Match: match (m by K) { A => 1; }",
                        "MatchArm: A => 1;",
                    ],
                );
            },
        );
        body_cases(
            t,
            &[
                (
                    "Match.classifier: single も、その字句で、木に入る",
                    "match (x by single) { A => g(); else => h(); }",
                    "{ match (x by single) { A => g(); else => h(); }; }",
                ),
                (
                    "CatchArms.classifier: list、single、nullable も、その字句で、木に入る",
                    "try { g(); } catch (e by list) { A => h(); } try { g(); } catch (e by single) { A => h(); } try { g(); } catch (e by nullable) { A => h(); }",
                    "{ try { g(); } catch (e by list) { A => h(); }; try { g(); } catch (e by single) { A => h(); }; try { g(); } catch (e by nullable) { A => h(); }; }",
                ),
                (
                    "match の by の後ろの、リテラルは、順序の違反",
                    "match (m by 1) { A => g(); } k();",
                    "{ k(); unread[match] }",
                ),
                (
                    "match の by の後ろの、予約語は、順序の違反",
                    "match (m by else) { A => g(); } k();",
                    "{ k(); unread[match] }",
                ),
                (
                    "catch の by の後ろの、リテラルは、順序の違反",
                    "try { g(); } catch (e by 1) { A => h(); } k();",
                    "{ k(); unread[try] }",
                ),
                (
                    "catch の by の後ろの、予約語は、順序の違反",
                    "try { g(); } catch (e by else) { A => h(); } k();",
                    "{ k(); unread[try] }",
                ),
                (
                    "MatchArm.cases の名前は、修飾しない名前",
                    "match (m by K) { a.b => g(); C => h(); }",
                    "{ match (m by K) { C => h(); unread[a.b] }; }",
                ),
                (
                    "Call の引数の、最後の「,」は、書けない",
                    "g(a,); k();",
                    "{ k(); unread[g] }",
                ),
            ],
        );
        fault_cases(
            t,
            &[
                (
                    "match の by の後ろの、リテラル",
                    "match (m by 1) { A => g(); } k();",
                    &[("1", 0)],
                    &[("k", 0)],
                ),
                (
                    "match の by の後ろの、予約語",
                    "match (m by else) { A => g(); } k();",
                    &[("else", 0)],
                    &[("k", 0)],
                ),
                (
                    "catch の by の後ろの、リテラル",
                    "try { g(); } catch (e by 1) { A => h(); } k();",
                    &[("1", 0)],
                    &[("k", 0)],
                ),
                (
                    "catch の by の後ろの、予約語",
                    "try { g(); } catch (e by else) { A => h(); } k();",
                    &[("else", 0)],
                    &[("k", 0)],
                ),
                (
                    "アームのケースの位置の、修飾した名前",
                    "match (m by K) { a.b => g(); C => h(); }",
                    &[("a.b", 0)],
                    &[("K", 0), ("m", 1), ("h", 1)],
                ),
                (
                    "Call の引数の、最後の「,」の後ろの「)」",
                    "g(a,); k();",
                    &[(")", 1)],
                    &[("k", 0)],
                ),
            ],
        );
        t.case(
            "アームの終わりの「;」が足りなければ、アームの並びを閉じる「}」",
            || {
                assert_diagnostics(
                    "fn f() {\n  match (x by K) { A => g() }\n}\n",
                    &[
                        spans(MISSING, 2, 10, 1),
                        spans(MISSING, 2, 15, 1),
                        spans(SYN, 2, 29, 1),
                    ],
                );
            },
        );
        t.case("リテラルの後ろに、「(」は書けない", || {
            assert_diagnostics("fn f() {\n  val x = 1(2);\n}\n", &[spans(SYN, 2, 12, 1)]);
        });
    }
    fn analyzer_req16(&self, t: &mut Suite) {
        let first = (
            HTTP,
            "namespace http {\n  decorator get for state;\n  model Request { path: string; }\n}\n",
        );
        let second = (WEB, "namespace http {\n\n  fn get();\n}\n");
        t.case(
            "二つの語彙のファイルの、同じスコープの、同じ名前の宣言は、後のファイルの宣言の名前",
            || {
                assert_with(&[], &[first, second], &[in_file(spans(VOC, 3, 6, 3), WEB)]);
            },
        );
        t.case(
            "宣言の順は、渡した語彙のファイルの順",
            || {
                assert_with(
                    &[],
                    &[second, first],
                    &[in_file(spans(VOC, 2, 13, 3), HTTP)],
                );
            },
        );
        t.case("一つの語彙のファイルの中の、同じ名前の宣言は、後の宣言", || {
            assert_with(
                &[],
                &[(HTTP, "namespace http {\n  model Request { path: string; }\n  exception Request;\n}\n")],
                &[in_file(spans(VOC, 3, 13, 7), HTTP)],
            );
        });
        t.case("三つ目の宣言も、当たる", || {
            assert_with(
                &[],
                &[
                    first,
                    second,
                    (
                        "hozo:plugin/x/spec/x.hozo",
                        "namespace http {\n  state get: int;\n}\n",
                    ),
                ],
                &[
                    in_file(spans(VOC, 3, 6, 3), WEB),
                    in_file(spans(VOC, 2, 9, 3), "hozo:plugin/x/spec/x.hozo"),
                ],
            );
        });
        t.case("グローバルの、同じ名前の宣言", || {
            assert_with(
                &[],
                &[
                    (HTTP, "decorator mark for exception;\n"),
                    (WEB, "model mark { x: int; }\n"),
                ],
                &[in_file(spans(VOC, 1, 7, 4), WEB)],
            );
        });
        t.case("別のスコープの、同じ名前の宣言に、診断はない", || {
            assert_with(
                &[],
                &[
                    first,
                    (WEB, "namespace web {\n  fn get();\n}\nnamespace http.sub {\n  fn get();\n}\nfn get();\n"),
                ],
                &[],
            );
        });
        t.case(
            "入れ子で書いた名前空間と、「.」でつないで書いた名前空間は、一つのスコープ",
            || {
                assert_with(
                    &[],
                    &[
                        (HTTP, "namespace browser {\n  namespace page {\n    model Route { path: string; }\n  }\n}\n"),
                        (WEB, "namespace browser.page {\n  fn Route();\n}\n"),
                    ],
                    &[in_file(spans(VOC, 2, 6, 5), WEB)],
                );
            },
        );
        t.case("bind は、表に入らない", || {
            assert_with(
                &[],
                &[(
                    HTTP,
                    "namespace http {\n  state orders: int;\n  bind orders to store.*;\n}\n",
                )],
                &[],
            );
        });
        t.case(
            "頭に誤りのある語彙の宣言も、名前が読めれば、当たる",
            || {
                assert_with(
                    &[],
                    &[(
                        HTTP,
                        "namespace http {\n  model X extends { }\n  model X { id: string; }\n}\n",
                    )],
                    &[
                        in_file(spans(SYN, 2, 19, 1), HTTP),
                        in_file(spans(VOC, 3, 9, 1), HTTP),
                    ],
                );
            },
        );
        t.case(
            "仕様の宣言と重なる語彙の宣言は、NS_REQ3 にならない: 診断は、仕様のブロックの RES_REQ8 と、仕様の宣言の RES_REQ6",
            || {
                assert_with(
                    &[(PATH, "namespace http {\n  fn get();\n}\n")],
                    &[first],
                    &[spans(CLAIM, 1, 11, 4), spans(DUP, 2, 6, 3)],
                );
            },
        );
        t.case(
            "語彙どうしで重なる名前を、仕様も宣言すれば、語彙の後の宣言に NS_REQ3、仕様の宣言に RES_REQ6 が、一つずつ",
            || {
                assert_with(
                    &[(PATH, "namespace http {\n  model get { id: string; }\n}\n")],
                    &[first, second],
                    &[
                        in_file(spans(VOC, 3, 6, 3), WEB),
                        spans(CLAIM, 1, 11, 4),
                        spans(DUP, 2, 9, 3),
                    ],
                );
            },
        );
        t.case(
            "仕様の宣言どうしの重なりは、NS_REQ3 にならない",
            || {
                assert_with(
                    &[(
                        PATH,
                        "namespace a {\n  model X { id: string; }\n  model X { id: string; }\n}\n",
                    )],
                    &[first],
                    &[spans(DUP, 3, 9, 1)],
                );
            },
        );
        t.case(
            "診断は、重さが error で、ファイルは、後の宣言の語彙のファイル",
            || {
                let got = parse_with(&[], &[first, second]);
                assert_eq!(got.len(), 1, "{got:?}");
                assert_eq!(got[0].severity, Severity::Error);
                assert_eq!(got[0].code, VOC);
                assert_eq!(got[0].file.as_deref(), Some(WEB));
                assert!(!got[0].message.is_empty());
            },
        );
    }

    fn analyzer_req17(&self, t: &mut Suite) {
        t.case("誤りのない語彙のファイルに、診断はない", || {
            assert_with(
                &[],
                &[(HTTP, "/** 語彙 */\nnamespace http {\n  @repeatable\n  export decorator get(path: string) for state;\n  export exception BadRequest(message: string?);\n}\n")],
                &[],
            );
        });
        t.case(
            "語彙のファイルの、順序の誤りは、SYN_REQ3。ファイルは、渡したパス",
            || {
                assert_with(
                    &[],
                    &[(HTTP, "namespace http {\n  model Request extends { }\n}\n")],
                    &[in_file(spans(SYN, 2, 25, 1), HTTP)],
                );
            },
        );
        t.case("語彙のファイルの、読めない文字", || {
            assert_with(
                &[],
                &[(HTTP, "namespace http {\n  model $ { }\n}\n")],
                &[in_file(spans(SYN, 2, 9, 1), HTTP)],
            );
        });
        t.case("語彙のファイルの、範囲を超えるリテラル", || {
            assert_with(
                &[],
                &[(HTTP, "namespace http {\n  effect fn add(n: 9223372036854775808): effects users.post;\n}\n")],
                &[in_file(spans(LIT, 2, 20, 19), HTTP)],
            );
        });
        t.case(
            "語彙のファイルの、名前空間の頭の誤り",
            || {
                assert_with(
                    &[],
                    &[(
                        HTTP,
                        "namespace a.namespace {\n  model X { id: string; }\n}\n",
                    )],
                    &[in_file(spans(SYN, 1, 11, 11), HTTP)],
                );
            },
        );
        t.case(
            "語彙のファイルの、本体の中の要素の誤り",
            || {
                assert_with(
                    &[],
                    &[(
                        HTTP,
                        "namespace http {\n  model X { first second: int; }\n}\n",
                    )],
                    &[in_file(spans(SYN, 2, 19, 6), HTTP)],
                );
            },
        );
        t.case(
            "語彙のファイルごとに、そのファイルの診断",
            || {
                assert_with(
                    &[(PATH, "model A extends { }\n")],
                    &[
                        (HTTP, "namespace http {\n  model B extends { }\n}\n"),
                        (WEB, "scalar S int;\n"),
                    ],
                    &[
                        in_file(spans(SYN, 2, 19, 1), HTTP),
                        in_file(spans(SYN, 1, 10, 3), WEB),
                        spans(SYN, 1, 17, 1),
                    ],
                );
            },
        );
        t.case(
            "返す並びは、仕様の構文の誤り、語彙の構文の誤り、名前の誤り（問いごとに、仕様、語彙の順）",
            || {
                let got = parse_with(
                    &[(PATH, "model list extends { }\nmodel list { x: int; }\n")],
                    &[
                        (HTTP, "namespace http {\n  model time extends { }\n}\n"),
                        (WEB, "namespace http {\n  model time { x: int; }\n}\n"),
                    ],
                );
                let got: Vec<(&str, Option<&str>)> = got
                    .iter()
                    .map(|d| (d.code.as_str(), d.file.as_deref()))
                    .collect();
                assert_eq!(
                    got,
                    vec![
                        (SYN, Some(PATH)),
                        (SYN, Some(HTTP)),
                        (DUP, Some(PATH)),
                        (VOC, Some(WEB)),
                        (CORE, Some(PATH)),
                        (CORE, Some(PATH)),
                        (CORE, Some(HTTP)),
                        (CORE, Some(WEB)),
                    ]
                );
            },
        );
    }

    fn analyzer_req18(&self, t: &mut Suite) {
        let http = (
            HTTP,
            "namespace http {\n  model Request { path: string; }\n}\n",
        );
        let auth = (WEB, "namespace acme.auth { }\n");
        t.case(
            "語彙の名前空間と同じ名前の、仕様のブロックは、ブロックの名前に、診断一つ",
            || {
                assert_with(
                    &[(PATH, "namespace http {\n  fn f();\n}\n")],
                    &[http],
                    &[spans(CLAIM, 1, 11, 4)],
                );
            },
        );
        t.case(
            "語彙の名前空間の下の、仕様のブロック: 位置は、書いた名前の字句",
            || {
                assert_with(
                    &[(PATH, "\nnamespace  http.sub.deep {\n  fn f();\n}\n")],
                    &[http],
                    &[spans(CLAIM, 2, 12, 13)],
                );
            },
        );
        t.case(
            "語彙のファイルがなければ、診断はない",
            || {
                assert_with(&[(PATH, "namespace http {\n  fn f();\n}\n")], &[], &[]);
            },
        );
        t.case(
            "語彙の名前空間でも、その下でもないブロックに、診断はない",
            || {
                assert_with(
                    &[(
                        PATH,
                        "namespace app { }\nnamespace httpx { }\nnamespace app.http { }\nnamespace app {\n  namespace http { }\n}\n",
                    )],
                    &[http],
                    &[],
                );
            },
        );
        t.case(
            "語彙の名前空間の、上のブロックと、要素の文字の前が同じだけのブロックに、診断はない",
            || {
                assert_with(
                    &[(
                        PATH,
                        "namespace acme { }\nnamespace acme.authx { }\nnamespace acme.other { }\n",
                    )],
                    &[auth],
                    &[],
                );
            },
        );
        t.case(
            "語彙の名前空間と、要素の並びの、途中や、後ろが同じだけのブロックに、診断はない",
            || {
                assert_with(
                    &[(PATH, "namespace x.acme.auth { }\nnamespace auth { }\nnamespace x {\n  namespace acme.auth { }\n}\n")],
                    &[auth],
                    &[],
                );
            },
        );
        t.case(
            "名前空間のないファイルに、診断はない",
            || {
                assert_with(&[(PATH, "model M { x: int; }\nfn f();\n")], &[http], &[]);
                assert_with(&[(PATH, "")], &[http], &[]);
            },
        );
        t.case("中身が空のブロックも、診断になる", || {
            assert_with(
                &[(PATH, "namespace http { }\n")],
                &[http],
                &[spans(CLAIM, 1, 11, 4)],
            );
        });
        t.case(
            "語彙の、中身が空のブロックの名前も、語彙の名前空間",
            || {
                assert_with(
                    &[(PATH, "namespace acme.auth.x {\n  fn f();\n}\n")],
                    &[auth],
                    &[spans(CLAIM, 1, 11, 11)],
                );
            },
        );
        t.case(
            "語彙の、入れ子のブロックの名前も、語彙の名前空間",
            || {
                assert_with(
                    &[(
                        PATH,
                        "namespace outer.inner { }\nnamespace outer.other { }\nnamespace outer { }\n",
                    )],
                    &[(WEB, "namespace outer {\n  namespace inner { }\n}\n")],
                    &[
                        spans(CLAIM, 1, 11, 11),
                        spans(CLAIM, 2, 11, 11),
                        spans(CLAIM, 3, 11, 5),
                    ],
                );
            },
        );
        t.case(
            "診断は、いちばん外側のブロックだけ: 中のブロックには、重ねない",
            || {
                assert_with(
                    &[(
                        PATH,
                        "namespace http {\n  namespace sub {\n    namespace deep { }\n  }\n  namespace other { }\n}\n",
                    )],
                    &[http],
                    &[spans(CLAIM, 1, 11, 4)],
                );
            },
        );
        t.case(
            "外側のブロックが、語彙の名前空間でなければ、中のブロックに、診断: 位置は、中のブロックに書いた名前",
            || {
                assert_with(
                    &[(
                        PATH,
                        "namespace acme {\n  fn f();\n  namespace auth {\n    namespace x { }\n  }\n}\n",
                    )],
                    &[auth],
                    &[spans(CLAIM, 3, 13, 4)],
                );
            },
        );
        t.case(
            "外側のブロックの中に、「.」でつないだ名前のブロック: 名前は、外側の名前につないだもの。位置は、中のブロックに書いた名前",
            || {
                assert_with(
                    &[(PATH, "namespace acme {\n  namespace auth.x { }\n}\n")],
                    &[auth],
                    &[spans(CLAIM, 2, 13, 6)],
                );
            },
        );
        t.case(
            "同じ名前のブロックが、二つあれば、ブロックごとに、一つ",
            || {
                assert_with(
                    &[(
                        PATH,
                        "namespace http {\n  fn f();\n}\nnamespace http {\n  fn g();\n}\n",
                    )],
                    &[http],
                    &[spans(CLAIM, 1, 11, 4), spans(CLAIM, 4, 11, 4)],
                );
            },
        );
        t.case(
            "二つの仕様のファイルのブロックは、それぞれのファイルに、診断",
            || {
                assert_with(
                    &[
                        ("spec/z.hozo", "namespace http.z { }\n"),
                        (PATH, "\nnamespace http { }\n"),
                    ],
                    &[http],
                    &[
                        spans(CLAIM, 2, 11, 4),
                        in_file(spans(CLAIM, 1, 11, 6), "spec/z.hozo"),
                    ],
                );
            },
        );
        t.case(
            "診断は、ブロックごとに、一つ: 中の宣言の数に、よらない",
            || {
                assert_with(
                    &[(
                        PATH,
                        "namespace http {\n  fn f();\n  fn g();\n  model M { x: int; }\n}\n",
                    )],
                    &[http],
                    &[spans(CLAIM, 1, 11, 4)],
                );
            },
        );
        t.case(
            "中の宣言は、宣言の表に入る: 語彙の宣言と、同じ名前なら RES_REQ6、似た名前なら RES_REQ11 も出る",
            || {
                assert_with(
                    &[(
                        PATH,
                        "namespace http {\n  exception Request;\n  model request { x: int; }\n}\n",
                    )],
                    &[http],
                    &[
                        spans(CLAIM, 1, 11, 4),
                        spans(DUP, 2, 13, 7),
                        spans(ALIKE, 3, 9, 7),
                    ],
                );
            },
        );
        t.case(
            "語彙のファイルのブロックは、診断にならない: 二つの語彙のファイルが、同じ名前空間を書いても",
            || {
                assert_with(
                    &[],
                    &[http, (WEB, "namespace http {\n  fn get();\n}\nnamespace http.sub { }\n")],
                    &[],
                );
            },
        );
        t.case(
            "頭に違反のある、仕様のブロックは、頭の違反だけ",
            || {
                assert_with(
                    &[(PATH, "export namespace http {\n  fn f();\n}\n")],
                    &[http],
                    &[anywhere(SYN)],
                );
            },
        );
        t.case(
            "頭に違反のある、仕様のブロックの中のブロックも、頭の違反だけ",
            || {
                assert_with(
                    &[(PATH, "export namespace c {\n  namespace inner { }\n}\n")],
                    &[(WEB, "namespace c.inner { }\nnamespace inner { }\n")],
                    &[spans(SYN, 1, 1, 6)],
                );
            },
        );
        t.case(
            "対の「}」のない、仕様のブロックは、ファイルの終わりの違反だけ",
            || {
                assert_with(
                    &[(PATH, "namespace http {\n  fn f();\n")],
                    &[http],
                    &[spans(SYN, 3, 1, 0)],
                );
            },
        );
        t.case(
            "対の「}」のない、仕様のブロックの中のブロックも、ファイルの終わりの違反だけ",
            || {
                assert_with(
                    &[(PATH, "namespace acme {\n  fn f();\n  namespace auth { }\n")],
                    &[auth],
                    &[spans(SYN, 4, 1, 0)],
                );
            },
        );
        t.case(
            "頭に違反のある、語彙のブロックの名前は、語彙の名前空間にならない",
            || {
                assert_with(
                    &[(PATH, "namespace web {\n  fn f();\n}\n")],
                    &[(WEB, "export namespace web {\n  fn get();\n}\n")],
                    &[in_file(anywhere(SYN), WEB)],
                );
            },
        );
        t.case(
            "返す並びは、名前の誤りの問いの順: 同じ名前、語彙の同じ名前、核の名前、語彙の名前空間、似た名前",
            || {
                let got = parse_with(
                    &[(
                        PATH,
                        "namespace http {\n  exception Request;\n  model request { x: int; }\n  model list { x: int; }\n}\n",
                    )],
                    &[http, (WEB, "namespace http {\n  fn Request();\n}\n")],
                );
                let got: Vec<(&str, Option<&str>)> = got
                    .iter()
                    .map(|d| (d.code.as_str(), d.file.as_deref()))
                    .collect();
                assert_eq!(
                    got,
                    vec![
                        (DUP, Some(PATH)),
                        (VOC, Some(WEB)),
                        (CORE, Some(PATH)),
                        (CLAIM, Some(PATH)),
                        (ALIKE, Some(PATH)),
                    ]
                );
            },
        );
        t.case(
            "返す並びは、渡した仕様のファイルの順、ファイルの中は、ブロックの始まりの順",
            || {
                let got = parse_with(
                    &[
                        ("spec/z.hozo", "namespace http.z {\n  namespace in { }\n}\n"),
                        (PATH, "namespace app { }\nnamespace acme.auth { }\n"),
                        ("spec/b.hozo", "namespace http.z { }\nnamespace http { }\n"),
                    ],
                    &[
                        (HTTP, "namespace http {\n  fn get();\n}\n"),
                        (WEB, "namespace acme.auth {\n  fn login();\n}\n"),
                    ],
                );
                let got: Vec<(&str, Option<&str>, i64)> = got
                    .iter()
                    .map(|d| {
                        (
                            d.code.as_str(),
                            d.file.as_deref(),
                            d.range.as_ref().map_or(0, |range| range.start.line),
                        )
                    })
                    .collect();
                assert_eq!(
                    got,
                    vec![
                        (CLAIM, Some("spec/z.hozo"), 1),
                        (CLAIM, Some(PATH), 2),
                        (CLAIM, Some("spec/b.hozo"), 1),
                        (CLAIM, Some("spec/b.hozo"), 2),
                    ]
                );
            },
        );
        t.case(
            "診断は、重さが error で、ファイルは、ブロックのファイル",
            || {
                let got = parse_with(
                    &[(PATH, "namespace http { }\n")],
                    &[(HTTP, "namespace http {\n  fn get();\n}\n")],
                );
                assert_eq!(got.len(), 1, "{got:?}");
                assert_eq!(got[0].severity, Severity::Error);
                assert_eq!(got[0].code, CLAIM);
                assert_eq!(got[0].file.as_deref(), Some(PATH));
                assert!(!got[0].message.is_empty());
            },
        );
    }

    fn analyzer_req19(&self, t: &mut Suite) {
        t.case(
            "大文字と小文字だけが違う名前の、後の宣言の名前に、診断一つ",
            || {
                assert_diagnostics(
                    "namespace a {\n  model Order { x: int; }\n  model order { x: int; }\n}\n",
                    &[spans(ALIKE, 3, 9, 5)],
                );
            },
        );
        t.case("_ だけが違う名前", || {
            assert_diagnostics(
                "namespace a {\n  fn get_user();\n  fn getUser();\n}\n",
                &[spans(ALIKE, 3, 6, 7)],
            );
        });
        t.case("似た名前のない仕様に、診断はない", || {
            assert_diagnostics(
                "namespace a {\n  model Order { x: int; }\n  model OrderItem { x: int; }\n  fn place();\n}\n",
                &[],
            );
        });
        t.case(
            "組の違う宣言は、比べない: 型の位置に書く名前と、呼ぶ、付ける、読む名前",
            || {
                assert_diagnostics(
                    "namespace a {\n  model Order { x: int; }\n  fn order();\n  exception Gone;\n  state gone: int;\n}\n",
                    &[],
                );
            },
        );
        t.case(
            "同じ組なら、宣言の種類が違っても、比べる",
            || {
                assert_diagnostics(
                    "namespace a {\n  model Order { x: int; }\n  exception ORDER;\n  state users: list<string>;\n  fn Users();\n  decorator u_sers for state;\n}\n",
                    &[
                        spans(ALIKE, 3, 13, 5),
                        spans(ALIKE, 5, 6, 5),
                        spans(ALIKE, 6, 13, 6),
                    ],
                );
            },
        );
        t.case(
            "別のスコープの、似た名前に、診断はない",
            || {
                assert_diagnostics(
                    "model ORDER { x: int; }\nnamespace a {\n  model Order { x: int; }\n  namespace sub {\n    model order { x: int; }\n  }\n}\nnamespace b {\n  model Order_ { x: int; }\n}\n",
                    &[],
                );
            },
        );
        t.case("グローバルの、似た名前", || {
            assert_diagnostics(
                "decorator gMark for state;\ndecorator g_mark for state;\n",
                &[spans(ALIKE, 2, 11, 6)],
            );
        });
        t.case(
            "二つに分けて書いた、同じ名前空間の宣言は、一つのスコープ",
            || {
                assert_diagnostics(
                    "namespace a.b {\n  model Order { x: int; }\n}\nnamespace a {\n  namespace b {\n    model order { x: int; }\n  }\n}\n",
                    &[spans(ALIKE, 6, 11, 5)],
                );
            },
        );
        t.case(
            "二つのファイルの、似た名前は、後のファイルの宣言",
            || {
                assert_files(
                    &[
                        (
                            "spec/z.hozo",
                            "namespace a {\n  model Order { x: int; }\n}\n",
                        ),
                        (PATH, "namespace a {\n\n  model order { x: int; }\n}\n"),
                    ],
                    &[spans(ALIKE, 3, 9, 5)],
                );
            },
        );
        t.case("三つあれば、二つ目と、三つ目", || {
            assert_diagnostics(
                "namespace a {\n  fn a_b();\n  fn aB();\n  fn AB();\n}\n",
                &[spans(ALIKE, 3, 6, 2), spans(ALIKE, 4, 6, 2)],
            );
        });
        t.case(
            "同じ名前の宣言は、RES_REQ6 だけ: RES_REQ11 を、重ねない",
            || {
                assert_diagnostics(
                    "namespace a {\n  model Order { x: int; }\n  model Order { y: int; }\n}\n",
                    &[spans(DUP, 3, 9, 5)],
                );
            },
        );
        t.case(
            "同じ名前の、前の宣言がある宣言は、似た名前の、前の宣言もあっても、RES_REQ6 だけ",
            || {
                assert_diagnostics(
                    "namespace a {\n  model Order { x: int; }\n  model order { x: int; }\n  model order { y: int; }\n}\n",
                    &[spans(ALIKE, 3, 9, 5), spans(DUP, 4, 9, 5)],
                );
            },
        );
        t.case(
            "RES_REQ6 になった宣言も、比べる相手になる",
            || {
                // fn Order は、model Order と同じ名前で RES_REQ6。fn ORDER は、fn Order と、似た名前。
                assert_diagnostics(
                    "namespace a {\n  model Order { x: int; }\n  fn Order();\n  fn ORDER();\n}\n",
                    &[spans(DUP, 3, 6, 5), spans(ALIKE, 4, 6, 5)],
                );
            },
        );
        let marks = (
            WEB,
            "decorator gMark for state;\nnamespace web {\n  model Page { x: int; }\n}\n",
        );
        t.case(
            "語彙の宣言と、似た名前の、仕様の宣言は、仕様の宣言の名前",
            || {
                assert_with(
                    &[(PATH, "\ndecorator g_mark for state;\n")],
                    &[marks],
                    &[spans(ALIKE, 2, 11, 6)],
                );
            },
        );
        t.case(
            "語彙の宣言と、似た名前の、仕様の宣言は、ファイルの、最初の宣言でも、当たる",
            || {
                assert_with(
                    &[(PATH, "namespace web {\n  exception page;\n}\n")],
                    &[marks],
                    &[spans(CLAIM, 1, 11, 3), spans(ALIKE, 2, 13, 4)],
                );
            },
        );
        t.case(
            "語彙の宣言と、組の違う、似た名前の、仕様の宣言に、診断はない",
            || {
                assert_with(&[(PATH, "model g_mark { x: int; }\n")], &[marks], &[]);
            },
        );
        t.case(
            "語彙の宣言と同じ名前の宣言が、同じ仕様にあっても、似た名前の宣言は、診断になる",
            || {
                assert_with(
                    &[(
                        PATH,
                        "model gMark { x: int; }\ndecorator g_mark for state;\n",
                    )],
                    &[marks],
                    &[spans(DUP, 1, 7, 5), spans(ALIKE, 2, 11, 6)],
                );
            },
        );
        t.case(
            "語彙の宣言どうしの、似た名前は、後の語彙の宣言の名前。仕様の宣言とは、比べない",
            || {
                assert_with(
                    &[(PATH, "decorator G_MARK for state;\n")],
                    &[marks, (HTTP, "\ndecorator gmark for state;\n")],
                    &[
                        in_file(spans(ALIKE, 2, 11, 5), HTTP),
                        spans(ALIKE, 1, 11, 6),
                    ],
                );
            },
        );
        t.case(
            "一つの語彙のファイルの中の、似た名前は、後の宣言",
            || {
                assert_with(
                    &[],
                    &[(
                        HTTP,
                        "namespace http {\n  fn get();\n  decorator GET for state;\n}\n",
                    )],
                    &[in_file(spans(ALIKE, 3, 13, 3), HTTP)],
                );
            },
        );
        t.case(
            "語彙の宣言どうしの、同じ名前は、NS_REQ3 だけ: RES_REQ11 を、重ねない",
            || {
                assert_with(
                    &[],
                    &[(HTTP, "namespace http {\n  fn get();\n  fn get();\n}\n")],
                    &[in_file(spans(VOC, 3, 6, 3), HTTP)],
                );
            },
        );
        t.case(
            "返す並びは、問いごとに、仕様、語彙の順: 同じ名前、語彙の同じ名前、核の名前、似た名前",
            || {
                let got = parse_with(
                    &[(
                        PATH,
                        "model list { x: int; }\nmodel A { x: int; }\nmodel a { x: int; }\nmodel A { y: int; }\n",
                    )],
                    &[(
                        HTTP,
                        "namespace http {\n  model time { x: int; }\n  fn b();\n  fn B();\n  fn b();\n}\n",
                    )],
                );
                let got: Vec<(&str, Option<&str>)> = got
                    .iter()
                    .map(|d| (d.code.as_str(), d.file.as_deref()))
                    .collect();
                assert_eq!(
                    got,
                    vec![
                        (DUP, Some(PATH)),
                        (VOC, Some(HTTP)),
                        (CORE, Some(PATH)),
                        (CORE, Some(HTTP)),
                        (ALIKE, Some(PATH)),
                        (ALIKE, Some(HTTP)),
                    ]
                );
            },
        );
        t.case(
            "畳んで比べる: 大文字を小文字にし、すべての _ を除く",
            || {
                assert_diagnostics(
                    "namespace a {\n  fn __a__B_();\n  fn ab();\n  fn a_1B2();\n  fn a1b2();\n  fn _();\n  fn __();\n}\n",
                    &[
                        spans(ALIKE, 3, 6, 2),
                        spans(ALIKE, 5, 6, 4),
                        spans(ALIKE, 7, 6, 2),
                    ],
                );
            },
        );
        t.case(
            "前後と間の _ だけが違う、三つ目の名前",
            || {
                assert_diagnostics(
                    "namespace a {\n  fn get_user();\n  fn getUser();\n  fn _get__user_();\n}\n",
                    &[spans(ALIKE, 3, 6, 7), spans(ALIKE, 4, 6, 11)],
                );
            },
        );
        t.case(
            "型の位置に書く名前の組: model、scalar、union、exception、classify",
            || {
                assert_diagnostics(
                    "namespace a {\n  model Order { x: int; }\n  scalar Email extends string;\n  union Result { Failed: Order; }\n  exception Gone;\n  classify Size of Order { Small; }\n  exception ORDER;\n  model e_mail { x: int; }\n  model result_ { x: int; }\n  scalar gone extends string;\n  exception SIZE;\n}\n",
                    &[
                        spans(ALIKE, 7, 13, 5),
                        spans(ALIKE, 8, 9, 6),
                        spans(ALIKE, 9, 9, 7),
                        spans(ALIKE, 10, 10, 4),
                        spans(ALIKE, 11, 13, 4),
                    ],
                );
            },
        );
        t.case(
            "呼ぶ、付ける、読む名前の組: state、ambient、fn、read fn、effect fn、decorator",
            || {
                assert_diagnostics(
                    "namespace a {\n  model User { x: int; }\n  state users: list<User>;\n  ambient label: string;\n  fn ping();\n  read fn all(): User[] reads users;\n  effect fn add(user: User): effects users.post;\n  decorator mark for model;\n  decorator Users for state;\n  fn LABEL();\n  state p_ing: int;\n  ambient A_LL: int;\n  decorator a_d_d for state;\n  fn MARK();\n}\n",
                    &[
                        spans(ALIKE, 9, 13, 5),
                        spans(ALIKE, 10, 6, 5),
                        spans(ALIKE, 11, 9, 5),
                        spans(ALIKE, 12, 11, 4),
                        spans(ALIKE, 13, 13, 5),
                        spans(ALIKE, 14, 6, 4),
                    ],
                );
            },
        );
        t.case(
            "語彙に、同じ名前の宣言と、似た名前の宣言があれば、仕様の宣言は、RES_REQ6 だけ",
            || {
                assert_with(
                    &[(PATH, "namespace a {\n  model X { y: int; }\n}\n")],
                    &[(
                        HTTP,
                        "namespace a {\n  model X { x: int; }\n  model x { x: int; }\n}\n",
                    )],
                    &[
                        in_file(spans(ALIKE, 3, 9, 1), HTTP),
                        spans(CLAIM, 1, 11, 1),
                        spans(DUP, 2, 9, 1),
                    ],
                );
            },
        );
        t.case(
            "診断は、重さが error で、ファイルは、宣言のファイル",
            || {
                let got = parse_with(&[(PATH, "fn gMark();\nfn g_mark();\n")], &[]);
                assert_eq!(got.len(), 1, "{got:?}");
                assert_eq!(got[0].severity, Severity::Error);
                assert_eq!(got[0].code, ALIKE);
                assert_eq!(got[0].file.as_deref(), Some(PATH));
                assert!(!got[0].message.is_empty());
            },
        );
    }

    fn analyzer_req20(&self, t: &mut Suite) {
        t.case(
            "同じ名前のフィールドは、後のフィールドの名前に、診断一つ",
            || {
                assert_diagnostics(
                    "model M {\n  id: string;\n  id: int;\n}\n",
                    &[spans(RIVAL, 3, 3, 2)],
                );
            },
        );
        t.case(
            "大文字と小文字だけが違うフィールド",
            || {
                assert_diagnostics(
                    "model M {\n  id: string;\n  Id: int;\n}\n",
                    &[spans(RIVAL, 3, 3, 2)],
                );
            },
        );
        t.case("_ だけが違うフィールド", || {
            assert_diagnostics(
                "model M {\n  userId: string;\n  user_id: int;\n}\n",
                &[spans(RIVAL, 3, 3, 7)],
            );
        });
        t.case(
            "前のフィールドのどれかと重なれば、診断になる: id、id、id、ID の、後の三つ",
            || {
                assert_diagnostics(
                    "model M {\n  id: int;\n  id: int;\n  id: int;\n  ID: int;\n}\n",
                    &[
                        spans(RIVAL, 3, 3, 2),
                        spans(RIVAL, 4, 3, 2),
                        spans(RIVAL, 5, 3, 2),
                    ],
                );
            },
        );
        t.case("重なる名前ごとに、診断一つ", || {
            assert_diagnostics(
                "fn f(a: int, A: int, b: int, B: int);\n",
                &[spans(RIVAL, 1, 14, 1), spans(RIVAL, 1, 30, 1)],
            );
        });
        t.case(
            "畳んだ名前の違うフィールドに、診断はない",
            || {
                assert_diagnostics(
                    "model M {\n  id: int;\n  ids: int;\n  userId: string;\n  user: string;\n}\n",
                    &[],
                );
            },
        );
        t.case(
            "相手は、前のどれでも: すぐ前でない、フィールド、引数、アーム、ケース",
            || {
                assert_diagnostics(
                    "model M {\n  id: string;\n  label: string;\n  Id: int;\n}\nfn f(a: int, b: int, A: int);\nunion U {\n  A: int;\n  B: string;\n  a: int;\n}\nclassify Size of M {\n  Small;\n  Large;\n  small;\n}\n",
                    &[
                        spans(RIVAL, 4, 3, 2),
                        spans(RIVAL, 6, 22, 1),
                        spans(RIVAL, 10, 3, 1),
                        spans(RIVAL, 15, 3, 5),
                    ],
                );
            },
        );
        t.case("op の、同じ名前の引数", || {
            assert_diagnostics("fn f(a: int, a: int);\n", &[spans(RIVAL, 1, 14, 1)]);
        });
        t.case("op の、_ だけが違う引数", || {
            assert_diagnostics(
                "fn f(userId: int, user_id: int): void;\n",
                &[spans(RIVAL, 1, 19, 7)],
            );
        });
        t.case("名前空間の中の op の引数", || {
            assert_diagnostics(
                "namespace a {\n  fn f(a: int, A: int);\n}\n",
                &[spans(RIVAL, 2, 16, 1)],
            );
        });
        t.case("read の引数", || {
            assert_diagnostics(
                "read fn all(a: int, A: int): Order[] reads orders;\n",
                &[
                    spans(RIVAL, 1, 21, 1),
                    spans(MISSING, 1, 30, 5),
                    spans(MISSING, 1, 44, 6),
                ],
            );
        });
        t.case("効果の引数", || {
            assert_diagnostics(
                "effect fn add(order: Order, Order: Order): effects orders.post;\n",
                &[
                    spans(MISSING, 1, 22, 5),
                    spans(RIVAL, 1, 29, 5),
                    spans(MISSING, 1, 36, 5),
                    at(MISSING, "orders.post"),
                ],
            );
        });
        t.case("例外の引数", || {
            assert_diagnostics(
                "exception Broken(reason: string, Reason: int);\n",
                &[spans(RIVAL, 1, 34, 6)],
            );
        });
        t.case(
            "対象に付けるデコレータの、残りの引数も、前の引数と比べる",
            || {
                assert_diagnostics(
                    "decorator tags(first: string, ...first: string) for state;\n",
                    &[spans(RIVAL, 1, 34, 5)],
                );
            },
        );
        t.case("decorator fn の引数どうし", || {
            assert_diagnostics(
                "decorator fn limited(count: int, count: int);\n",
                &[spans(RIVAL, 1, 34, 5)],
            );
        });
        t.case(
            "decorator fn の、包んだ関数の引数と、同じ名前の引数に、RES_REQ12 はない",
            || {
                assert_diagnostics(
                    "decorator fn twice(next: fn, next: int) {\n  next();\n}\n",
                    &[spans("DEC_REQ24", 1, 20, 4)],
                );
            },
        );
        t.case(
            "decorator fn の、包んだ関数の引数と、大文字と小文字だけが違う引数",
            || {
                assert_diagnostics(
                    "decorator fn twice(next: fn, Next: int) {\n  next();\n}\n",
                    &[spans(RIVAL, 1, 30, 4)],
                );
            },
        );
        t.case(
            "decorator fn の、包んだ関数の引数と、_ だけが違う、残りの引数",
            || {
                assert_diagnostics(
                    "decorator fn twice(next: fn, ...ne_xt: int) {\n  next();\n}\n",
                    &[spans(RIVAL, 1, 33, 5)],
                );
            },
        );
        t.case(
            "union の、同じ名前のアームに、RES_REQ12 はない（UNION_REQ1 になる）",
            || {
                assert_diagnostics(
                    "union U {\n  A: 1;\n  A: 2;\n}\n",
                    &[spans(MEMBER, 3, 3, 1)],
                );
            },
        );
        t.case(
            "union の、大文字と小文字だけが違うアーム",
            || {
                assert_diagnostics(
                    "union U {\n  Ready: int;\n  ready: string;\n}\n",
                    &[spans(RIVAL, 3, 3, 5)],
                );
            },
        );
        t.case("union の、_ だけが違うアーム", || {
            assert_diagnostics(
                "union U {\n  NotFound: int;\n  Not_Found: string;\n}\n",
                &[spans(RIVAL, 3, 3, 9)],
            );
        });
        t.case("union のアームは、前に、同じ名前のアームがあっても、名前の違う、似たアームがあれば、診断になる", || {
            assert_diagnostics("union U {\n  A: 1;\n  a: 2;\n  A: 3;\n}\n", &[spans(RIVAL, 3, 3, 1), spans(RIVAL, 4, 3, 1), spans(MEMBER, 4, 3, 1)]);
        });
        t.case(
            "union の、名前だけのメンバーどうしは、比べない",
            || {
                assert_diagnostics(
                    "union U {\n  Ready;\n  Ready;\n  ready;\n}\n",
                    &[
                        spans(MISSING, 2, 3, 5),
                        spans(MISSING, 3, 3, 5),
                        spans(MISSING, 4, 3, 5),
                    ],
                );
            },
        );
        t.case(
            "union の、名前だけのメンバーは、アームの相手にしない",
            || {
                assert_diagnostics(
                    "union U {\n  Ready;\n  ready: int;\n}\n",
                    &[spans(MEMBER, 1, 7, 1), spans(MISSING, 2, 3, 5)],
                );
            },
        );
        t.case(
            "union のアームに、その場で書いた model の、フィールドどうし",
            || {
                assert_diagnostics(
                    "union U {\n  A: { id: int; };\n  B: { id: int; ID: int; };\n}\n",
                    &[spans(RIVAL, 3, 17, 2)],
                );
            },
        );
        t.case(
            "union の、別のアームに、その場で書いた model のフィールドどうしは、比べない",
            || {
                assert_diagnostics(
                    "union U {\n  A: { id: int; };\n  B: { id: int; };\n  C: { Id: int; };\n}\n",
                    &[],
                );
            },
        );
        t.case(
            "union のアームの名前と、そのアームに書いた model のフィールドは、比べない",
            || {
                assert_diagnostics(
                    "union U {\n  Ready: { ready: int; Ready: string; };\n}\n",
                    &[spans(RIVAL, 2, 24, 5)],
                );
            },
        );
        t.case(
            "分類の、同じ名前のケースに、RES_REQ12 はない",
            || {
                assert_diagnostics(
                    "classify Size of Order {\n  Big;\n  Big;\n}\n",
                    &[spans(MISSING, 1, 18, 5)],
                );
            },
        );
        t.case(
            "分類の、大文字と小文字だけが違うケース",
            || {
                assert_diagnostics(
                    "classify Size of Order {\n  Big;\n  big;\n}\n",
                    &[spans(MISSING, 1, 18, 5), spans(RIVAL, 3, 3, 3)],
                );
            },
        );
        t.case("分類の、_ だけが違うケース", || {
            assert_diagnostics(
                "classify Size of Order {\n  TooBig;\n  Small;\n  Too_Big;\n}\n",
                &[spans(MISSING, 1, 18, 5), spans(RIVAL, 4, 3, 7)],
            );
        });
        t.case("別の宣言の名前どうしは、比べない", || {
            assert_diagnostics("model A { id: int; }\nmodel B { ID: int; }\nfn f(id: int);\nfn g(Id: int);\nexception E(i_d: int);\n", &[]);
        });
        t.case(
            "種類の違う名前どうしは、比べない: 宣言の名前と、その中の名前",
            || {
                assert_diagnostics("model order { Order: int; }\nfn place(Place: int);\n", &[]);
            },
        );
        t.case("override の名前は、比べない（元にない名前は、TYPE_REQ10。何も変えない override は、TYPE_REQ15）", || {
            assert_diagnostics("model A { first: int; }\nmodel B extends A {\n  second: int;\n  override Second;\n  override first;\n  override First: never;\n}\n", &[spans(INHERIT, 4, 12, 6), spans(SHAPE, 5, 12, 5), spans(INHERIT, 6, 12, 5)]);
        });
        t.case(
            "配線の本体の `val` の名前: 引数、同じブロックの前の `val`、外のブロックの `val` と重なる。診断は、名前一つに、一つ",
            || {
                assert_eq!(
                    marked("fn g(): int;\nfn f(userId: int, xs: int[]) {\n  val user_id = g();\n  val USERID = g();\n  val total = g();\n  for (val x of xs) {\n    val Total = g();\n  }\n}\n"),
                    marks(&[("RES_REQ12", "user_id"), ("RES_REQ12", "USERID"), ("RES_REQ12", "Total")]),
                );
            },
        );
        t.case(
            "`for` の変数と `catch` の名前も、比べ、相手にもなる。`decorator fn` の、包んだ関数の引数と、例外の本体の引数も、相手",
            || {
                assert_eq!(
                    marked("exception Lost;\nfn g(): int throws Lost;\nfn f(items: int[], err: int) {\n  for (val Items of items) {\n    val ITEMS = g();\n  }\n  try {\n    g();\n  } catch (Err) {\n    val ERR = g();\n  }\n}\ndecorator fn w(next: fn, ...more: int) {\n  val Next = g();\n  val MORE = g();\n  next();\n}\nmodel Shape { n: int; }\nexception Bad(code: int): Shape {\n  val Code = g();\n  return { n: Code };\n}\n"),
                    marks(&[("RES_REQ12", "Items"), ("RES_REQ12", "ITEMS"), ("RES_REQ12", "Err"), ("RES_REQ12", "ERR"), ("RES_REQ12", "Next"), ("RES_REQ12", "MORE"), ("RES_REQ12", "Code")]),
                );
            },
        );
        t.case(
            "見えていない名前とは、重ならない: 並んだブロック、`disjoint` の別のアーム、`try` のブロックと `catch`、後ろの `val`、閉じたブロックの `val` と `catch` の名前",
            || {
                assert_eq!(
                    marked("exception Lost;\nfn g(): int throws Lost;\nfn f(items: int[]) {\n  for (val item of items) {\n    val total = g();\n  }\n  for (val Item of items) {\n    val Total = g();\n  }\n  disjoint {\n    {\n      val left = g();\n    }\n    {\n      val Left = g();\n    }\n  }\n  try {\n    val got = g();\n  } catch (Got) {\n    g();\n  }\n  val GOT = g();\n  val TOTAL = g();\n  val LEFT = g();\n  val ITEM = g();\n}\n"),
                    marks(&[]),
                );
            },
        );
        t.case(
            "`match` のアームのブロックの中も、見る: 文の `match`、`val` と `return` の値、入れる値、集める値。`val` の値の中では、その `val` の名前は、まだ見えていない",
            || {
                assert_eq!(
                    marked("model M { n: int; }\nclassify K of M { A; }\nfn g(): int;\nfn f(m: M, userId: int): int {\n  match (m by K) {\n    A => { val user_id = g(); };\n    else => { val USERID = g(); };\n  };\n  val held = match (m by K) { A => { val UserId = g(); val HELD = g(); return 1; }; else => 2; };\n  val out: int;\n  out = match (m by K) { A => { val Out = g(); return 1; }; else => 2; };\n  val all: int[];\n  all collect match (m by K) { A => { val All = g(); return 1; }; else => 2; };\n  return match (m by K) { A => { val Held = g(); return 1; }; else => 2; };\n}\n"),
                    marks(&[("RES_REQ12", "user_id"), ("RES_REQ12", "USERID"), ("RES_REQ12", "UserId"), ("RES_REQ12", "Out"), ("RES_REQ12", "All"), ("RES_REQ12", "Held")]),
                );
            },
        );
        t.case(
            "見えている名前か、包んだ関数の引数に、同じ名前があれば、当たらない",
            || {
                assert_eq!(
                    marked("fn g(): int;\nfn f(n: int) {\n  val N = g();\n  val n = g();\n}\ndecorator fn w(next: fn, Next: int) {\n  val next = g();\n  next();\n}\n"),
                    marks(&[("RES_REQ12", "N"), ("RES_REQ12", "Next")]),
                );
            },
        );
        t.case(
            "アームの形の `catch` の中と、一文のアームの `disjoint` の中も、見る。`,` で並べた `val` の名前どうしは、比べない",
            || {
                assert_eq!(
                    marked("exception Lost;\nclassify K of any exception { A: any exception as else; }\nfn g(): int throws Lost;\nfn f(items: int[], err: int) {\n  try {\n    g();\n  } catch (Err by K) {\n    A => { val ERR = g(); };\n    else => { val e_r_r = g(); };\n  }\n  disjoint {\n    for (val Items of items) { g(); }\n    g();\n  }\n  val one: int, ONE: int, I_tems: int;\n  val On_e = g();\n}\n"),
                    marks(&[("RES_REQ12", "Err"), ("RES_REQ12", "ERR"), ("RES_REQ12", "e_r_r"), ("RES_REQ12", "Items"), ("RES_REQ12", "I_tems"), ("RES_REQ12", "On_e")]),
                );
            },
        );
        t.case("語彙のファイルの宣言の、配線の本体の名前と、受け継ぐフィールドも、見る", || {
            assert_with(
                &[],
                &[(HTTP, "namespace http {\n  fn g(): int;\n  fn f(userId: int) {\n    val user_id = g();\n  }\n  model B { createdAt: int; }\n  model D extends B { created_at: int; }\n}\n")],
                &[in_file(spans("RES_REQ12", 4, 9, 7), HTTP), in_file(spans("RES_REQ12", 7, 23, 10), HTTP)],
            );
        });
        t.case(
            "誤りのあるフィールドの名前は、比べない",
            || {
                assert_diagnostics(
                    "model M {\n  id: int;\n  ID int;\n  name: string;\n}\n",
                    &[on_line(SYN, 3)],
                );
            },
        );
        t.case(
            "誤りのあるフィールドの後ろのフィールドは、前の、誤りのないフィールドと比べる",
            || {
                assert_diagnostics(
                    "model M {\n  id: int;\n  first second: int;\n  Id: int;\n}\n",
                    &[on_line(SYN, 3), spans(RIVAL, 4, 3, 2)],
                );
            },
        );
        t.case("語彙のファイルの宣言の中の名前も、診断になる", || {
            assert_with(
                &[],
                &[(
                    HTTP,
                    "namespace http {\n  model Page {\n    id: int;\n    Id: int;\n  }\n  decorator fn get(path: string, Path: string);\n}\n",
                )],
                &[
                    in_file(spans(RIVAL, 4, 5, 2), HTTP),
                    in_file(spans(RIVAL, 6, 34, 4), HTTP),
                ],
            );
        });
        t.case(
            "仕様の宣言の中の名前と、語彙の宣言の中の名前は、比べない",
            || {
                assert_with(
                    &[(PATH, "model Page { ID: int; }\n")],
                    &[(HTTP, "model Page { id: int; }\n")],
                    &[spans(DUP, 1, 7, 4)],
                );
            },
        );
        t.case(
            "返す並びは、構文の誤り（仕様、語彙の順）の後ろに、名前の誤り（問いごとに、仕様、語彙の順）: 宣言の中の名前の重なりは、同じ名前の後ろ",
            || {
                let got = parse_with(
                    &[
                        (
                            PATH,
                            "model M { id: int; ID: int; }\nbind s other.*;\nmodel M { x: int; }\n",
                        ),
                        ("spec/b.hozo", "fn f(a: int, a: int);\nbind s other.*;\n"),
                    ],
                    &[(
                        HTTP,
                        "namespace http {\n  fn get(a: int, A: int);\n  bind s other.*;\n  fn get();\n}\n",
                    )],
                );
                let got: Vec<(&str, Option<&str>)> = got
                    .iter()
                    .map(|d| (d.code.as_str(), d.file.as_deref()))
                    .collect();
                assert_eq!(
                    got,
                    vec![
                        (SYN, Some(PATH)),
                        (SYN, Some("spec/b.hozo")),
                        (SYN, Some(HTTP)),
                        (DUP, Some(PATH)),
                        (VOC, Some(HTTP)),
                        (RIVAL, Some(PATH)),
                        (RIVAL, Some("spec/b.hozo")),
                        (RIVAL, Some(HTTP)),
                    ]
                );
            },
        );
        t.case(
            "構文の誤りは、ファイルをまたいで、段の順に並ぶ: 名前空間の頭、宣言の頭、配線の本体",
            || {
                let got = parse_with(
                    &[
                        (PATH, "fn f(): void {\n  val = 1;\n}\nmodel 1 { }\n"),
                        ("spec/b.hozo", "namespace 1 { }\n"),
                    ],
                    &[],
                );
                let got: Vec<(&str, Option<&str>, Option<i64>)> = got
                    .iter()
                    .map(|d| {
                        (
                            d.code.as_str(),
                            d.file.as_deref(),
                            d.range.as_ref().map(|range| range.start.line),
                        )
                    })
                    .collect();
                assert_eq!(
                    got,
                    vec![
                        (SYN, Some("spec/b.hozo"), Some(1)),
                        (SYN, Some(PATH), Some(4)),
                        (SYN, Some(PATH), Some(2)),
                    ]
                );
            },
        );
        t.case(
            "診断は、重さが error で、ファイルは、渡したパス",
            || {
                let got = parse_with(&[(PATH, "fn f(a: int, a: int);\n")], &[]);
                assert_eq!(got.len(), 1, "{got:?}");
                assert_eq!(got[0].severity, Severity::Error);
                assert_eq!(got[0].code, RIVAL);
                assert_eq!(got[0].file.as_deref(), Some(PATH));
                assert!(!got[0].message.is_empty());
            },
        );
        t.case(
            "前の引数の、最初でない引数と重なる引数",
            || {
                assert_diagnostics(
                    "fn f(name: int, userId: int, age: int, user_Id: int);\n",
                    &[at(RIVAL, "user_Id")],
                );
            },
        );
        t.case(
            "畳んだ名前が、前の引数のどれとも違う引数に、RES_REQ12 はない",
            || {
                assert_diagnostics(
                    "fn f(user: int, id: int, userIds: int, userId: int);\n",
                    &[],
                );
            },
        );
        t.case(
            "分類の、畳んだ名前が、前のケースのどれとも違うケースに、RES_REQ12 はない",
            || {
                assert_diagnostics(
                    "classify Size of Order {\n  Large;\n  Smaller;\n  Small;\n}\n",
                    &[spans(MISSING, 1, 18, 5)],
                );
            },
        );
        t.case(
            "decorator fn の、包んだ関数の引数と同じ名前でも、前の引数に、同じ名前があれば、診断になる",
            || {
                assert_diagnostics(
                    "decorator fn twice(next: fn, next: int, next: int) {\n  next();\n}\n",
                    &[spans("DEC_REQ24", 1, 20, 4), spans(RIVAL, 1, 41, 4)],
                );
            },
        );
        t.case(
            "decorator fn の、包んだ関数の引数と同じ名前で、前の引数が、畳んだ名前の違うものだけなら、RES_REQ12 はない",
            || {
                assert_diagnostics(
                    "decorator fn twice(next: fn, count: int, next: int) {\n  next();\n}\n",
                    &[spans("DEC_REQ24", 1, 20, 4)],
                );
            },
        );
    }

    fn analyzer_req21(&self, t: &mut Suite) {
        t.case(
            "配線の本体の `val` の型の式も、名前を解決する: op、例外、`decorator fn` の本体。中の型の式、二つ目の名前の型、`match` と `for` と `try` の中も",
            || {
                assert_diagnostics(
                    "namespace a {\n  model M { id: string; }\n  classify K of M { A; B; }\n  fn g(m: M): void;\n  fn f(m: M, ms: M[]) {\n    val a: Nope1 = m;\n    val b: list<Nope2> = ms;\n    val c: M, d: Nope3;\n    match (m by K) { A => { val e: Nope4 = m; }; else => g(m); };\n    for (val each of ms) { val h: Nope5 = each; }\n    try { val z: Nope9 = m; g(m); } catch (x) { val i: Nope6 = m; }\n    val ok: M = m;\n  }\n  exception Gone: M { val j: Nope7 = 1; return { id: \"x\" }; }\n  decorator fn audited(next: fn) { val k: Nope8 = 1; next(); }\n}\n",
                    &[
                        at(MISSING, "Nope1"),
                        at(MISSING, "Nope2"),
                        at(MISSING, "Nope3"),
                        at(MISSING, "Nope4"),
                        at(MISSING, "Nope5"),
                        at(MISSING, "Nope9"),
                        at(MISSING, "Nope6"),
                        at(MISSING, "Nope7"),
                        at(MISSING, "Nope8"),
                    ],
                );
            },
        );
        t.case(
            "語彙のファイルの、配線の本体の `val` の型の式も、同じ",
            || {
                assert_with(
                    &[],
                    &[(
                        HTTP,
                        "model M { id: string; }\nfn f(m: M) {\n  val a: Nope = m;\n}\n",
                    )],
                    &[in_file(spans(MISSING, 3, 10, 4), HTTP)],
                );
            },
        );
        t.case(
            "引数に付けたデコレータの適用も、名前を解決する",
            || {
                assert_diagnostics(
                    "decorator raw for param;\nfn f(@raw a: string, @nope b: string);\n",
                    &[spans(MISSING, 2, 23, 4)],
                );
            },
        );
        t.case(
            "宣言のない名前を書いたフィールドの型",
            || {
                assert_diagnostics("model M {\n  x: Nope;\n}\n", &[spans(MISSING, 2, 6, 4)]);
            },
        );
        t.case(
            "書いた所の名前空間の宣言を指す名前に、診断はない",
            || {
                assert_diagnostics(
                    "namespace a {\n  model A { id: string; }\n  model B { a: A; }\n}\n",
                    &[],
                );
            },
        );
        t.case(
            "後ろに書いた宣言を指す名前に、診断はない",
            || {
                assert_diagnostics("model B { a: A; }\nmodel A { id: string; }\n", &[]);
            },
        );
        t.case(
            "自分の宣言を指す名前に、診断はない",
            || {
                assert_diagnostics("model Node { next: Node?; }\n", &[]);
            },
        );
        t.case(
            "書いた所の名前空間になければ、ファイルの直下の宣言",
            || {
                assert_diagnostics(
                    "model Top { id: string; }\nnamespace a {\n  model B { t: Top; }\n}\n",
                    &[],
                );
            },
        );
        t.case("外側の名前空間の宣言は、探さない: 入れ子に書いたブロック", || {
            assert_diagnostics("namespace a {\n  model InA { id: string; }\n  namespace b {\n    model B { x: InA; }\n  }\n}\n", &[spans(MISSING, 4, 18, 3)]);
        });
        t.case("外側の名前空間の宣言は、探さない: 修飾した名前で書いたブロック", || {
            assert_diagnostics("namespace a {\n  model InA { id: string; }\n}\nnamespace a.b {\n  model B { x: InA; }\n}\n", &[spans(MISSING, 5, 16, 3)]);
        });
        t.case("内側の名前空間の宣言は、探さない", || {
            assert_diagnostics("namespace a {\n  model B { x: Inner; }\n  namespace b {\n    model Inner { id: string; }\n  }\n}\n", &[spans(MISSING, 2, 16, 5)]);
        });
        t.case("ほかの名前空間の宣言は、修飾しない名前では、指せない", || {
            assert_diagnostics("namespace a {\n  model A { id: string; }\n}\nnamespace b {\n  model B { a: A; }\n}\nmodel C { a: A; }\n", &[spans(MISSING, 5, 16, 1), spans(MISSING, 7, 14, 1)]);
        });
        t.case("修飾した名前は、その名前空間の宣言を指す: export は、見ない", || {
            assert_diagnostics("namespace a {\n  model Hidden { id: string; }\n}\nnamespace b {\n  model B { x: a.Hidden; }\n}\nmodel C { x: a.Hidden; }\n", &[]);
        });
        t.case("修飾した名前の名前空間は、書いた所によらず、いちばん外側から読む", || {
            assert_diagnostics("namespace a.b {\n  model Deep { id: string; }\n}\nnamespace a {\n  model M { x: a.b.Deep; }\n}\nnamespace a.b {\n  model N { x: a.b.Deep; }\n}\n", &[]);
        });
        t.case("同じ名前空間の、別のブロックの宣言", || {
            assert_diagnostics("namespace a {\n  model A { id: string; }\n}\nnamespace a {\n  model B { a: A; }\n}\n", &[]);
        });
        t.case("extends の後ろの、宣言のない名前", || {
            assert_diagnostics(
                "model M extends Nope { id: string; }\n",
                &[spans(MISSING, 1, 17, 4)],
            );
        });
        t.case(
            "extends の後ろの、宣言のある名前に、診断はない",
            || {
                assert_diagnostics(
                    "model Base { id: string; }\nmodel M extends Base { x: int; }\n",
                    &[],
                );
            },
        );
        t.case(
            "union の、名前だけのメンバーの、宣言のない名前",
            || {
                assert_diagnostics(
                    "exception Gone;\nunion U {\n  Gone;\n  Lost;\n}\n",
                    &[spans(MISSING, 4, 3, 4)],
                );
            },
        );
        t.case("核の型の名前に、診断はない", || {
            assert_diagnostics("model M {\n  a: string;\n  b: boolean;\n  c: int;\n  d: float;\n  e: datetime;\n  f: date;\n  g: time;\n  h: duration;\n  i: unknown;\n}\nfn f(): void;\nfn g(): never;\n", &[]);
        });
        t.case("リテラルの型に、診断はない", || {
            assert_diagnostics("model M {\n  a: \"open\";\n  b: 1;\n}\n", &[]);
        });
        t.case("形の語の中の型と、「[]」「?」を付けた型の名前", || {
            assert_diagnostics("model M {\n  a: list<Nope>;\n  b: Gone[]?;\n  c: nullable<Lost>[];\n  d: list<string>;\n}\n", &[spans(MISSING, 2, 11, 4), spans(MISSING, 3, 6, 4), spans(MISSING, 4, 15, 4)]);
        });
        t.case(
            "同じ名前を、二度書けば、診断は、二つ",
            || {
                assert_diagnostics(
                    "model M {\n  a: Nope;\n  b: Nope;\n}\n",
                    &[spans(MISSING, 2, 6, 4), spans(MISSING, 3, 6, 4)],
                );
            },
        );
        t.case("op の引数の型と、戻り値の型", || {
            assert_diagnostics(
                "fn f(a: Nope): Gone;\n",
                &[spans(MISSING, 1, 9, 4), spans(MISSING, 1, 16, 4)],
            );
        });
        t.case("read の引数の型と、戻り値の型", || {
            assert_diagnostics(
                "state s: int;\nread fn r(a: Nope): Gone reads s;\n",
                &[spans(MISSING, 2, 14, 4), spans(MISSING, 2, 21, 4)],
            );
        });
        t.case("効果の引数の型と、戻り値の型", || {
            assert_diagnostics(
                "effect fn e(a: Nope): Gone effects rows.post;\n",
                &[
                    spans(MISSING, 1, 16, 4),
                    spans(MISSING, 1, 23, 4),
                    spans(RESULT, 1, 23, 4),
                    at(MISSING, "rows.post"),
                ],
            );
        });
        t.case("例外の引数の型", || {
            assert_diagnostics("exception E(a: Nope);\n", &[spans(MISSING, 1, 16, 4)]);
        });
        t.case("状態の型", || {
            assert_diagnostics("state s: list<Nope>;\n", &[spans(MISSING, 1, 15, 4)]);
        });
        t.case("ambient の型", || {
            assert_diagnostics("ambient a: Nope;\n", &[spans(MISSING, 1, 12, 4)]);
        });
        t.case("scalar の元の型", || {
            assert_diagnostics("scalar S extends Nope;\n", &[spans(MISSING, 1, 18, 4)]);
        });
        t.case("ambient の scalar の元の型", || {
            assert_diagnostics(
                "ambient scalar S extends Nope;\n",
                &[spans(MISSING, 1, 26, 4)],
            );
        });
        t.case("ambient の scalar を指す名前に、診断はない", || {
            assert_diagnostics(
                "ambient scalar Tree;\nambient scalar Leaf extends Tree;\nfn f(t: Tree): Leaf?;\nambient root: Tree[];\n",
                &[],
            );
        });
        t.case(
            "union のアームの型と、その場で書いた model のフィールドの型",
            || {
                assert_diagnostics(
                    "union U {\n  A: Nope;\n  B: { x: Gone; };\n}\n",
                    &[spans(MISSING, 2, 6, 4), spans(MISSING, 3, 11, 4)],
                );
            },
        );
        t.case("デコレータの引数の型", || {
            assert_diagnostics(
                "decorator mark(a: Nope, ...more: string | Gone) for model;\n",
                &[spans(MISSING, 1, 19, 4), spans(MISSING, 1, 43, 4)],
            );
        });
        t.case("override の型", || {
            assert_diagnostics(
                "model A { f: int; }\nmodel B extends A {\n  override f: Nope;\n}\n",
                &[spans(MISSING, 3, 15, 4)],
            );
        });
        t.case("インデックスの値の型", || {
            assert_diagnostics(
                "model A { [key: string]: Nope; }\n",
                &[spans(MISSING, 1, 26, 4)],
            );
        });
        t.case("型の式に書けない種類の宣言を指す名前は、RES_REQ1 でなく、RES_REQ4", || {
            assert_diagnostics(
                "fn op1();\nexception Gone;\nstate rows: int;\nmodel M {\n  a: op1;\n  b: Gone;\n  c: rows;\n}\n",
                &[spans(REJECTED, 5, 6, 3), spans(REJECTED, 6, 6, 4), spans(REJECTED, 7, 6, 4)],
            );
        });
        t.case(
            "同じ名前の宣言が二つあっても、その名前に、RES_REQ1 はない",
            || {
                assert_diagnostics(
                    "model A { id: string; }\nmodel A { id: string; }\nmodel M { a: A; }\n",
                    &[spans(DUP, 2, 7, 1)],
                );
            },
        );
        t.case(
            "節、宛先、デコレータの適用に書いた、宣言のない名前。配線の本体の中の、宣言のない名前は、ANALYZER_REQ81 の診断",
            || {
                assert_diagnostics(
                    "fn f(): void throws Nope reads gone effects lost {\n  val x = g();\n  h(y);\n}\n@nope.mark\nstate s: int;\nbind s to store.*;\nread fn r(): int reads nowhere;\neffect fn e(): effects nothing.post;\n",
                    &[spans(MISSING, 1, 21, 4), spans(MISSING, 1, 32, 4), spans(MISSING, 1, 45, 4), spans(MISSING, 2, 11, 1), spans(MISSING, 3, 3, 1), spans(MISSING, 3, 5, 1), spans(MISSING, 5, 2, 9), spans(MISSING, 8, 24, 7), spans(MISSING, 9, 24, 12)],
                );
            },
        );
        t.case(
            "配線の本体の for の中の、宣言のない名前も、ANALYZER_REQ81 の診断",
            || {
                assert_diagnostics(
                    "model Order { }\nfn f(a: Order) {\n  val b = g();\n  for (val x of xs) {\n    h(x);\n  }\n  return b;\n}\n",
                    &[spans(MISSING, 3, 11, 1), spans(MISSING, 4, 17, 2), spans(MISSING, 5, 5, 1)],
                );
            },
        );
        t.case(
            "フィールド、引数、アーム、宣言の名前は、解決しない",
            || {
                assert_diagnostics(
                    "model M { other: int; }\nfn f(unknownName: int);\nunion U { Arm: int; }\n",
                    &[],
                );
            },
        );
        t.case(
            "分類の対象とケースの型、any case of と case of の後ろの型",
            || {
                assert_diagnostics(
                    "classify K of Nope {\n  A: Nope as Gone;\n  B;\n}\ndecorator fn d(x: any case of Lost);\ndecorator e for case of Other;\n",
                    &[
                        spans(MISSING, 1, 15, 4),
                        spans(MISSING, 2, 6, 4),
                        spans(MISSING, 2, 14, 4),
                        spans(MISSING, 5, 31, 4),
                        spans(MISSING, 6, 25, 5),
                    ],
                );
            },
        );
        t.case(
            "宣言の先を辿る名前に、RES_REQ1 はない（診断は、辿れない要素の RES_REQ3 だけ）: ファイルの直下の宣言、書いた所の名前空間の宣言、修飾した宣言",
            || {
                assert_diagnostics(
                    "model M { id: string; }\nmodel T { p: M.id; }\nnamespace a {\n  model V { x: int; }\n  model W { p: M.id; q: V.x; r: a.V.x; }\n}\nnamespace b {\n  model U { r: a.V.x; }\n}\n",
                    &[
                        spans(REACH, 2, 16, 2),
                        spans(REACH, 5, 18, 2),
                        spans(REACH, 5, 27, 1),
                        spans(REACH, 5, 37, 1),
                        spans(REACH, 8, 20, 1),
                    ],
                );
            },
        );
        t.case("decorator fn の、残りの引数の型", || {
            assert_diagnostics(
                "decorator fn d(...more: Nope);\n",
                &[spans(MISSING, 1, 25, 4)],
            );
        });
        t.case(
            "decorator fn の、包む相手を受ける引数の後ろの、引数と、残りの引数の型",
            || {
                assert_diagnostics(
                    "decorator fn limited(next: fn, a: Nope, ...more: Gone | string) {\n  next();\n}\n",
                    &[spans(MISSING, 1, 35, 4), spans(MISSING, 1, 50, 4)],
                );
            },
        );
        t.case(
            "名前空間のブロックの名前の、前の要素だけの名前は、名前空間の名前でない",
            || {
                assert_diagnostics(
                    "namespace a.b {\n  model X { id: string; }\n}\nmodel M { v: a; }\n",
                    &[spans(MISSING, 4, 14, 1)],
                );
            },
        );
        t.case("節と宛先に書いた、宣言のある名前に、診断はない: 状態の名前と操作は、状態があれば、診断にならない", || {
            assert_diagnostics("exception Broken;\nstate rows: int;\nread fn all(): int reads rows;\neffect fn add(): throws Broken effects rows.post;\nfn f(): void throws Broken reads all, rows effects add, rows.put;\n", &[]);
        });
        t.case("ほかの名前空間の状態を、宛先に書いた効果と read に、RES_REQ1 はない（効果の診断は、RES_REQ5 だけ）", || {
            assert_diagnostics("namespace a {\n  state rows: int;\n}\nread fn all(): int reads a.rows;\neffect fn add(): effects a.rows.put;\n", &[spans("RES_REQ5", 5, 26, 6)]);
        });
        t.case("効果の throws の、宣言のない名前", || {
            assert_diagnostics(
                "state rows: int;\neffect fn add(): throws Nope effects rows.post;\n",
                &[spans(MISSING, 2, 25, 4)],
            );
        });
        t.case(
            "op の節の要素は、一つずつ、診断になる",
            || {
                assert_diagnostics(
                    "fn f(): void throws Nope, Gone reads lost, other;\n",
                    &[
                        spans(MISSING, 1, 21, 4),
                        spans(MISSING, 1, 27, 4),
                        spans(MISSING, 1, 38, 4),
                        spans(MISSING, 1, 44, 5),
                    ],
                );
            },
        );
        t.case(
            "遷移の、状態か分類の名前。遷移のケースの名前は、解決しない",
            || {
                assert_diagnostics(
                    "effect fn close(): effects orders as Open -> Closed;\n",
                    &[spans(MISSING, 1, 28, 6)],
                );
            },
        );
        t.case("decorator fn の節の、例外の名前、halts の後ろの名前、reads と effects の要素", || {
            assert_diagnostics("exception Broken;\ndecorator fn guarded(): throws Broken, Nope;\ndecorator fn g(): catches Gone halts Lost reads rows effects add;\n", &[spans(MISSING, 2, 40, 4), spans(MISSING, 3, 27, 4), spans(MISSING, 3, 38, 4), spans(MISSING, 3, 49, 4), spans(MISSING, 3, 62, 3)]);
        });
        t.case("分類の、any exception のケースの、例外の名前", || {
            assert_diagnostics("exception Broken;\nclassify F of any exception {\n  Known: any exception as Broken | Nope;\n  Rest: any exception as else;\n}\n", &[spans(MISSING, 3, 36, 4)]);
        });
        t.case(
            "分類の対象とケースの型の、核の型の名前に、診断はない",
            || {
                assert_diagnostics(
                    "classify K of float? {\n  A: float? as float;\n  B: float? as none;\n}\n",
                    &[],
                );
            },
        );
        t.case(
            "デコレータの適用の、宣言のない名前: 宣言の前",
            || {
                assert_diagnostics(
                    "decorator mark for model;\n@mark\n@nope\nmodel M { id: string; }\n",
                    &[spans(MISSING, 3, 2, 4)],
                );
            },
        );
        t.case("デコレータの適用の、宣言のない名前: フィールド、override、分類のケースの前", || {
            assert_diagnostics("decorator key for field;\nmodel A { f: int; }\nmodel M extends A {\n  @key a: int;\n  @nope b: int;\n  @gone override f;\n}\nclassify K of M {\n  @lost Big;\n}\n", &[spans(MISSING, 5, 4, 4), spans(MISSING, 6, 4, 4), spans(MISSING, 9, 4, 4)]);
        });
        t.case("名前付きのデコレータの宣言の、「=」の後ろの、宣言のない名前", || {
            assert_diagnostics("decorator plain(n: int) for model;\ndecorator a = plain(1);\ndecorator b = nope(1);\n", &[spans(MISSING, 3, 15, 4)]);
        });
        t.case(
            "デコレータの適用に書いた、核の型と形の名前は、解決する",
            || {
                assert_diagnostics(
                    "@string\n@list\nmodel M { id: string; }\n",
                    &[spans(MISSING, 1, 2, 6), spans(MISSING, 2, 2, 4)],
                );
            },
        );
        t.case("書いた所の名前空間のデコレータの適用に、診断はない", || {
            assert_diagnostics("namespace a {\n  decorator mark for model;\n  @mark\n  model M { id: string; }\n}\n@a.mark\nmodel N { id: string; }\n", &[]);
        });
        t.case("説明のコメントの、文章のあるデコレータのタグが、宣言のあるデコレータを指せば、診断はない", || {
            assert_diagnostics("namespace note {\n  @hint\n  decorator context(text: string) for model;\n}\n/**\n * 説明\n * @note.context 文章\n */\nmodel M { id: string; }\n", &[]);
        });
        t.case(
            "説明のコメントの、言語のタグの名前が、宣言を指せば、診断はない",
            || {
                assert_diagnostics(
                    "exception Gone;\n/**\n * 説明\n * @param a 引数\n * @throws Gone 説明\n */\nfn f(a: int): throws Gone;\n",
                    &[],
                );
            },
        );
        t.case("bind の、宣言のない状態の名前", || {
            assert_diagnostics(
                "namespace store {\n}\nbind nope to store.*;\n",
                &[spans(MISSING, 3, 6, 4)],
            );
        });
        t.case(
            "bind の、宣言のある状態の名前に、診断はない",
            || {
                assert_diagnostics(
                    "namespace store {\n}\nstate orders: int;\nbind orders to store.*;\n",
                    &[],
                );
            },
        );
        t.case(
            "decorator fn の節に書いた、その宣言の引数の名前は、解決しない: 残りの引数も。同じ名前の宣言があっても",
            || {
                assert_diagnostics(
                    "model error { id: string; }\ndecorator fn four(error: any exception, ...more: any effect): catches error recovers effects more;\ndecorator fn list(table: any state): reads table;\n",
                    &[],
                );
            },
        );
        t.case(
            "decorator fn の節に書いた、引数でない名前は、解決する",
            || {
                assert_diagnostics(
                    "decorator fn four(error: any exception): catches error, Nope recovers;\n",
                    &[spans(MISSING, 1, 57, 4)],
                );
            },
        );
        t.case(
            "decorator fn の、包む相手を受ける引数の名前は、節に書けば、解決する",
            || {
                assert_diagnostics(
                    "decorator fn wrap(next: fn): throws next;\n",
                    &[spans("DEC_REQ24", 1, 19, 4), spans(MISSING, 1, 37, 4)],
                );
                assert_diagnostics(
                    "decorator fn wrap(next: fn, error: any exception): catches error, next recovers;\n",
                    &[spans("DEC_REQ24", 1, 19, 4), spans(MISSING, 1, 67, 4)],
                );
            },
        );
        t.case(
            "decorator fn の節に書いた、引数の名前で始まる名前は、解決しない",
            || {
                assert_diagnostics(
                    "decorator fn keep(table: any state): reads table.rows effects table.put;\n",
                    &[],
                );
                assert_diagnostics(
                    "decorator fn keep(...more: any effect): effects more.post;\n",
                    &[],
                );
            },
        );
        t.case(
            "節に書いた、状態の名前の後ろの、状態にない操作の名前に、RES_REQ1 はない（診断は、辿れない要素の RES_REQ3 だけ）",
            || {
                assert_diagnostics(
                    "state rows: int;\nfn f(): void reads rows.zap effects rows.zap;\n",
                    &[spans(REACH, 2, 25, 3), spans(REACH, 2, 42, 3)],
                );
            },
        );
        t.case(
            "名前空間の中の bind に書いた、ファイルの直下の状態は、診断にならない",
            || {
                assert_diagnostics(
                    "state orders: int;\nnamespace a {\n  bind orders to store.*;\n}\n",
                    &[],
                );
            },
        );
        t.case(
            "節に書いた、核の型の名前は、解決する",
            || {
                assert_diagnostics("fn f(): void throws string;\n", &[spans(MISSING, 1, 21, 6)]);
            },
        );
        t.case(
            "op の節に書いた、引数と同じ名前は、解決する",
            || {
                assert_diagnostics(
                    "fn f(error: string): void throws error;\n",
                    &[spans(MISSING, 1, 34, 5)],
                );
            },
        );
        t.case(
            "頭に誤りのある宣言に書いた名前は、解決しない",
            || {
                assert_diagnostics("union U extends X {\n  A: Nope;\n}\n", &[on_line(SYN, 1)]);
            },
        );
        t.case(
            "誤りのあるフィールドに書いた名前は、解決しない",
            || {
                assert_diagnostics(
                    "model M {\n  first second: Nope;\n  x: int;\n}\n",
                    &[on_line(SYN, 2)],
                );
            },
        );
        t.case(
            "頭に誤りがあって、名前の読めた宣言を指す名前に、RES_REQ1 はない",
            || {
                assert_diagnostics(
                    "union Target extends X { }\nmodel M { t: Target; }\n",
                    &[on_line(SYN, 1)],
                );
            },
        );
        // 修飾した名前の診断の位置は、書いた名前の字句の全体。修飾した名前の、位置を比べる入力は、ここに集める。
        let qualified: &[(&str, &str, &[Want])] = &[
            (
                "修飾した名前: 名前空間に、その宣言がない",
                "namespace a {\n  model A { id: string; }\n}\nmodel M {\n  x: a.Nope;\n}\n",
                &[spans(MISSING, 5, 6, 6)],
            ),
            (
                "修飾した名前: その名前空間がない",
                "model A { id: string; }\nmodel M {\n  x: nope.A;\n  y: a.b.A;\n}\n",
                &[spans(MISSING, 3, 6, 6), spans(MISSING, 4, 6, 5)],
            ),
            (
                "修飾した名前: 書いた所の名前空間からの、相対の名前は、ない",
                "namespace a {\n  namespace b {\n    model Inner { id: string; }\n  }\n  model M { x: b.Inner; }\n}\n",
                &[spans(MISSING, 5, 16, 7)],
            ),
            (
                "修飾した名前: 名前空間の名前の、後ろの要素だけでは、指せない",
                "namespace a.b {\n  model Inner { id: string; }\n  model M { x: b.Inner; }\n}\n",
                &[spans(MISSING, 3, 16, 7)],
            ),
            (
                "修飾した名前: extends の後ろ",
                "model M extends shop.Base { id: string; }\n",
                &[spans(MISSING, 1, 17, 9)],
            ),
            (
                "修飾した名前: union の、名前だけのメンバー",
                "union U {\n  shop.Offline;\n}\n",
                &[spans(MISSING, 2, 3, 12)],
            ),
            (
                "修飾した名前: デコレータの適用",
                "@db.table(\"orders\")\nmodel M {\n  @db.key id: string;\n}\n",
                &[spans(MISSING, 1, 2, 8), spans(MISSING, 3, 4, 6)],
            ),
            (
                "修飾した名前: 名前付きのデコレータの宣言の、「=」の後ろ",
                "decorator short = a.b();\n",
                &[spans(MISSING, 1, 19, 3)],
            ),
            (
                "修飾した名前: 説明のコメントの、文章のあるデコレータのタグ。位置は、コメントの中の、名前の部分",
                "/**\n * 説明\n * @note.context 文章\n */\nmodel M {\n  /** @db.note 文章 */\n  id: string;\n}\n",
                &[spans(MISSING, 3, 5, 12), spans(MISSING, 6, 8, 7)],
            ),
            (
                "修飾した名前: 節の要素",
                "fn f(): void throws shop.Gone reads shop.all effects shop.add;\n",
                &[
                    spans(MISSING, 1, 21, 9),
                    spans(MISSING, 1, 37, 8),
                    spans(MISSING, 1, 54, 8),
                ],
            ),
            (
                "状態の名前と操作: 状態も、名前空間も、ない",
                "effect fn e(): effects nothing.post;\nfn f(): void effects nothing.put;\ndecorator d(x: any effect on nothing.put) for state;\n",
                &[
                    spans(MISSING, 1, 24, 12),
                    spans(MISSING, 2, 22, 11),
                    spans(MISSING, 3, 30, 11),
                ],
            ),
            (
                "修飾した名前: 形の語の中",
                "state s: list<shop.Order>;\n",
                &[spans(MISSING, 1, 15, 10)],
            ),
        ];
        for (name, content, wants) in qualified {
            t.case(name, || assert_diagnostics(content, wants));
        }
        t.case("語彙のファイルの、節とデコレータの適用に書いた、宣言のない名前", || {
            assert_with(
                &[],
                &[(
                    HTTP,
                    "namespace http {\n  decorator fn get(): throws Nope;\n  @gone\n  model Page { id: string; }\n}\n",
                )],
                &[
                    in_file(spans(MISSING, 2, 30, 4), HTTP),
                    in_file(spans(MISSING, 3, 4, 4), HTTP),
                ],
            );
        });
        t.case(
            "仕様に書いたデコレータの適用は、語彙のデコレータも指す",
            || {
                assert_with(
                    &[(PATH, "@http.get\nfn f();\n")],
                    &[(HTTP, "namespace http {\n  decorator fn get();\n}\n")],
                    &[],
                );
            },
        );
        t.case(
            "語彙のファイルに書いた、宣言のない名前",
            || {
                assert_with(
                    &[],
                    &[(HTTP, "namespace http {\n  model Page { x: Nope; }\n}\n")],
                    &[in_file(spans(MISSING, 2, 19, 4), HTTP)],
                );
            },
        );
        t.case(
            "仕様に書いた名前は、語彙の宣言も指す: 修飾した名前",
            || {
                assert_with(
                    &[(PATH, "model M { p: http.Page; }\n")],
                    &[(HTTP, "namespace http {\n  model Page { id: string; }\n}\n")],
                    &[],
                );
            },
        );
        t.case(
            "仕様に書いた名前は、語彙の宣言も指す: 語彙のファイルの直下の宣言",
            || {
                assert_with(
                    &[(PATH, "namespace a {\n  model M { s: Shared; }\n}\n")],
                    &[(WEB, "model Shared { id: string; }\n")],
                    &[],
                );
            },
        );
        t.case(
            "語彙に書いた名前は、仕様の宣言も指す",
            || {
                assert_with(
                    &[(PATH, "model Order { id: string; }\n")],
                    &[(HTTP, "namespace http {\n  model Page { o: Order; }\n}\n")],
                    &[],
                );
            },
        );
        t.case(
            "語彙に書いた名前は、ほかの語彙のファイルの宣言も指す",
            || {
                assert_with(
                    &[],
                    &[
                        (
                            HTTP,
                            "namespace http {\n  model Page { o: web.Frame; }\n}\n",
                        ),
                        (WEB, "namespace web {\n  model Frame { id: string; }\n}\n"),
                    ],
                    &[],
                );
            },
        );
        t.case("ほかの仕様のファイルの宣言を指す名前に、診断はない", || {
            assert_files(
                &[
                    (PATH, "namespace a {\n  model A { id: string; }\n}\nmodel Top { id: string; }\n"),
                    (
                        "spec/b.hozo",
                        "namespace a {\n  model B { a: A; t: Top; }\n}\nmodel C { a: a.A; t: Top; }\n",
                    ),
                ],
                &[],
            );
        });
        t.case(
            "返す並びは、名前空間のブロックの診断の後ろに、仕様に書いた名前、語彙に書いた名前",
            || {
                let got = parse_with(
                    &[(
                        PATH,
                        "namespace http {\n}\nmodel M { x: Nope; }\nmodel M { y: int; }\n",
                    )],
                    &[(HTTP, "namespace http {\n  model Page { z: Gone; }\n}\n")],
                );
                let got: Vec<(&str, Option<&str>)> = got
                    .iter()
                    .map(|d| (d.code.as_str(), d.file.as_deref()))
                    .collect();
                assert_eq!(
                    got,
                    vec![
                        (DUP, Some(PATH)),
                        (CLAIM, Some(PATH)),
                        (MISSING, Some(PATH)),
                        (MISSING, Some(HTTP)),
                    ]
                );
            },
        );
        t.case(
            "診断は、重さが error で、ファイルは、名前を書いたファイル",
            || {
                let got = parse_with(&[(PATH, "model M { x: Nope; }\n")], &[]);
                assert_eq!(got.len(), 1, "{got:?}");
                assert_eq!(got[0].severity, Severity::Error);
                assert_eq!(got[0].code, MISSING);
                assert_eq!(got[0].file.as_deref(), Some(PATH));
                assert!(!got[0].message.is_empty());
            },
        );
        t.case(
            "宣言の前のデコレータの適用の名前: どの種類の宣言の前でも、探す",
            || {
                assert_diagnostics(
                    "@nope model M { id: int; }\n@nope scalar Email extends string;\n@nope union U { A: int; }\n@nope exception Gone;\n@nope classify K of boolean { A: boolean as true; B: boolean as false; }\n@nope state s: int;\n@nope fn f();\n@nope read fn all(): int reads rows;\n@nope effect fn add(): effects rows.post;\n@nope decorator d(x: int) for state;\n@nope decorator fn wrap();\n@nope decorator alias = plain(1);\n",
                    &[
                        spans(MISSING, 1, 2, 4),
                        spans(MISSING, 2, 2, 4),
                        spans(MISSING, 3, 2, 4),
                        spans(MISSING, 4, 2, 4),
                        spans(MISSING, 5, 2, 4),
                        spans(MISSING, 6, 2, 4),
                        spans(MISSING, 7, 2, 4),
                        spans(MISSING, 8, 2, 4),
                        spans(MISSING, 8, 32, 4),
                        spans(MISSING, 9, 2, 4),
                        spans(MISSING, 9, 32, 9),
                        spans(MISSING, 10, 2, 4),
                        spans(MISSING, 11, 2, 4),
                        spans(MISSING, 12, 2, 4),
                        spans(MISSING, 12, 25, 5),
                    ],
                );
            },
        );
        t.case(
            "decorator fn の節に書いた、引数でない名前は、探す: 引数の名前と、残りの引数の名前は、探さない",
            || {
                assert_diagnostics(
                    "decorator fn both(extra: any state?, ...more: any effect): reads logs, extra throws Busy effects more, add;\n",
                    &[at(MISSING, "logs"), at(MISSING, "Busy"), at(MISSING, "add")],
                );
            },
        );
        t.case(
            "decorator fn の節の、綴りが、引数の名前で始まるだけの名前は、探す",
            || {
                assert_diagnostics(
                    "decorator fn keep(table: any state): reads tables, tables.rows effects other.table, table.put;\n",
                    &[
                        spans(MISSING, 1, 44, 6),
                        spans(MISSING, 1, 52, 11),
                        spans(MISSING, 1, 72, 11),
                    ],
                );
            },
        );
        t.case(
            "修飾した名前の、先頭の一部が、語彙の宣言を指せば、宣言の先を辿る名前: RES_REQ1 はない（診断は、辿れない要素の RES_REQ3 だけ）",
            || {
                assert_with(
                    &[(PATH, "model T { p: http.Page.id; }\n")],
                    &[(HTTP, "namespace http {\n  model Page { id: string; }\n}\n")],
                    &[spans(REACH, 1, 24, 2)],
                );
            },
        );
        t.case(
            "`calls` と `implicit calls` の相手、`on` の後ろのケース、行の遷移の `as` の後ろの名前も、解決する: 宣言のない名前は RES_REQ1。デコレータの宣言の引数の名前は、解決しない",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  state s: list<M>;\n  fn leaf(): void;\n  fn f(): calls leaf, Nope;\n  decorator fn d(other: string): implicit calls Gone, other;\n  fn g(m: M on Lost.A): void;\n  effect fn e(m: M): effects s.post as Far.A;\n}\n"),
                    marks(&[("RES_REQ1", "Nope"), ("RES_REQ1", "Gone"), ("RES_REQ1", "Lost.A"), ("RES_REQ1", "Far.A")])
                );
            },
        );
    }

    fn analyzer_req22(&self, t: &mut Suite) {
        t.case("配線の本体の `val` の型の式も、同じ", || {
            assert_diagnostics("namespace a {\n  fn x(): void;\n  namespace x { model Y { id: string; } }\n}\nnamespace b {\n  fn f(n: int) {\n    val y: a.x.Y = n;\n  }\n}\n", &[spans(AMBIGUOUS, 7, 12, 5)]);
        });
        t.case("修飾した名前の、途中までが、名前空間の名前でも、宣言でもある", || {
            assert_diagnostics("namespace a {\n  fn x(): void;\n  namespace x { model Y { id: string; } }\n}\nnamespace b {\n  fn f(): a.x.Y;\n}\n", &[spans(AMBIGUOUS, 6, 11, 5)]);
        });
        t.case("子の名前空間と、宣言の名前が違えば、診断はない", || {
            assert_diagnostics("namespace a {\n  fn y(): void;\n  namespace x { model Y { id: string; } }\n}\nnamespace b {\n  fn f(): a.x.Y;\n}\n", &[]);
        });
        t.case("名前空間のブロックを、修飾した名前で、宣言より前に書いても、同じ", || {
            assert_diagnostics("namespace a.x {\n  model Y { id: string; }\n}\nnamespace a {\n  state x: int;\n}\nmodel M { y: a.x.Y; }\n", &[spans(AMBIGUOUS, 7, 14, 5)]);
        });
        t.case("extends の後ろと、union の、名前だけのメンバー", || {
            assert_diagnostics("namespace a {\n  fn x(): void;\n  namespace x { exception Y; }\n}\nunion U {\n  a.x.Y;\n}\nmodel M extends a.x.Y { id: string; }\n", &[spans(AMBIGUOUS, 6, 3, 5), spans(AMBIGUOUS, 8, 17, 5)]);
        });
        t.case("途中の、二つ目より後ろの要素でも、同じ", || {
            assert_diagnostics("namespace a.b {\n  state c: int;\n  namespace c { model Y { id: string; } }\n}\nmodel M { y: a.b.c.Y; }\n", &[spans(AMBIGUOUS, 5, 14, 7)]);
        });
        t.case("名前の全体が、名前空間の名前でも、宣言でもある", || {
            assert_diagnostics("namespace a {\n  model X { id: string; }\n  namespace X { model Y { id: string; } }\n}\nmodel M { v: a.X; }\n", &[spans(AMBIGUOUS, 5, 14, 3)]);
        });
        t.case("途中までが、名前空間の名前でも、宣言でもあれば、最後の要素の宣言がなくても、RES_REQ2", || {
            assert_diagnostics("namespace a {\n  fn x(): void;\n  namespace x { model Y { id: string; } }\n}\nmodel M { v: a.x.Nope; }\n", &[spans(AMBIGUOUS, 5, 14, 8)]);
        });
        t.case("同じ名前を、二度書けば、診断は、二つ", || {
            assert_diagnostics("namespace a {\n  fn x(): void;\n  namespace x { model Y { id: string; } }\n}\nmodel M {\n  v: a.x.Y;\n  w: a.x.Y;\n}\n", &[spans(AMBIGUOUS, 6, 6, 5), spans(AMBIGUOUS, 7, 6, 5)]);
        });
        t.case("ほかの名前空間の、同じ名前の宣言では、曖昧にならない", || {
            assert_diagnostics("namespace a {\n  namespace x { model Y { id: string; } }\n}\nnamespace b {\n  fn x(): void;\n  fn f(): a.x.Y;\n}\nnamespace a.x {\n  fn x(): void;\n}\n", &[]);
        });
        t.case(
            "名前空間のブロックの名前の、前の要素だけの名前は、名前空間の名前でない: 同じ名前の宣言があっても、診断はない",
            || {
                assert_diagnostics(
                    "namespace a {\n  model b { id: string; }\n}\nnamespace a.b.c {\n  model T { id: string; }\n}\nmodel M { t: a.b.c.T; }\n",
                    &[],
                );
            },
        );
        t.case("節と、デコレータの適用に書いた名前でも、同じ", || {
            assert_diagnostics(
                "namespace a {\n  fn x(): void;\n  namespace x {\n    exception Y;\n    decorator mark for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\n  }\n}\n@a.x.mark\nfn f(): void throws a.x.Y;\n",
                &[spans(AMBIGUOUS, 8, 2, 8), spans(AMBIGUOUS, 9, 21, 5)],
            );
        });
        t.case("語彙の、名前空間と宣言でも、同じ", || {
            assert_with(
                &[(PATH, "model M { o: http.get.Options; }\n")],
                &[(
                    HTTP,
                    "namespace http {\n  fn get();\n  namespace get { model Options { id: string; } }\n  model Page { o: http.get.Options; }\n}\n",
                )],
                &[
                    in_file(spans(AMBIGUOUS, 4, 19, 16), HTTP),
                    spans(AMBIGUOUS, 1, 14, 16),
                ],
            );
        });
        t.case(
            "仕様の宣言と、語彙の名前空間でも、同じ",
            || {
                assert_with(
                    &[(
                        PATH,
                        "namespace a {\n  fn x(): void;\n}\nmodel M { y: a.x.Y; }\n",
                    )],
                    &[(HTTP, "namespace a.x {\n  model Y { id: string; }\n}\n")],
                    &[spans(AMBIGUOUS, 4, 14, 5)],
                );
            },
        );
        t.case("先頭の要素一つだけが、名前空間の名前でも、ファイルの直下の宣言でもあれば、名前空間として読む: 診断はない", || {
            assert_diagnostics("decorator error(code: string) for model;\nnamespace error {\n  classify Severity of boolean { Fatal: boolean as true; Light: boolean as false; }\n}\ndecorator fn guard(level: any case of error.Severity?);\n", &[]);
        });
        t.case("先頭の要素を、名前空間として読んで、その名前空間に宣言がなければ、RES_REQ2 でなく、RES_REQ1", || {
            assert_diagnostics("decorator error(code: string) for model;\nnamespace error {\n  model Info { id: string; }\n}\nmodel M { n: error.Nope; }\n", &[spans(MISSING, 5, 14, 10)]);
        });
        t.case("診断は、重さが error で、ファイルは、名前を書いたファイル", || {
            let got = parse_with(
                &[(
                    PATH,
                    "namespace a {\n  fn x(): void;\n  namespace x { model Y { id: string; } }\n}\nmodel M { y: a.x.Y; }\n",
                )],
                &[],
            );
            assert_eq!(got.len(), 1, "{got:?}");
            assert_eq!(got[0].severity, Severity::Error);
            assert_eq!(got[0].code, AMBIGUOUS);
            assert_eq!(got[0].file.as_deref(), Some(PATH));
            assert!(!got[0].message.is_empty());
        });
    }

    fn analyzer_req23(&self, t: &mut Suite) {
        t.case(
            "名前ごとに、参照一つ: 書いたファイル、書いた名前の字句、指す宣言",
            || {
                assert_references(
                    &[(PATH, "model A { id: string; }\nmodel B { a: A; }\n")],
                    &[],
                    &[reference((PATH, "A", 2, 14), (PATH, "", "A", 1, 7))],
                );
            },
        );
        t.case(
            "配線の本体の中の名前は、`val` の型の式のほかは、参照にならない: for の中も",
            || {
                assert_references(
                    &[(
                        PATH,
                        "model Order { }\nmodel g { }\nfn f(a: Order) {\n  val b = g();\n  for (val x of Order) {\n    g(x);\n  }\n  val c: list<Order> = [a];\n  return b;\n}\n",
                    )],
                    &[],
                    &[
                        reference((PATH, "Order", 3, 9), (PATH, "", "Order", 1, 7)),
                        reference((PATH, "Order", 8, 15), (PATH, "", "Order", 1, 7)),
                    ],
                );
            },
        );
        t.case("書いた名前のないファイルは、空", || {
            assert_references(
                &[(PATH, "model A { id: string; }\nfn f(a: int): void;\n")],
                &[],
                &[],
            );
            assert_references(&[], &[], &[]);
        });
        t.case(
            "指す宣言は、宣言のある名前空間と、宣言の名前の字句: 書いた所の名前空間、ファイルの直下、修飾した名前",
            || {
                assert_references(
                    &[(
                        PATH,
                        "model Top { id: string; }\nnamespace a {\n  model A { t: Top; }\n  model B extends A { x: a.A; }\n}\n",
                    )],
                    &[],
                    &[
                        reference((PATH, "Top", 3, 16), (PATH, "", "Top", 1, 7)),
                        reference((PATH, "A", 4, 19), (PATH, "a", "A", 3, 9)),
                        reference((PATH, "a.A", 4, 26), (PATH, "a", "A", 3, 9)),
                    ],
                );
            },
        );
        t.case(
            "修飾した名前のブロックの宣言の、名前空間は、その名前の全体",
            || {
                assert_references(
                    &[(
                        PATH,
                        "namespace a.b {\n  model X { id: string; }\n  model Y { x: X; }\n}\n",
                    )],
                    &[],
                    &[reference((PATH, "X", 3, 16), (PATH, "a.b", "X", 2, 9))],
                );
            },
        );
        t.case(
            "同じ宣言を指す名前を、二度書けば、参照は、二つ",
            || {
                assert_references(
                    &[(
                        PATH,
                        "model A { id: string; }\nmodel B { a: list<A>; b: A[]?; }\n",
                    )],
                    &[],
                    &[
                        reference((PATH, "A", 2, 19), (PATH, "", "A", 1, 7)),
                        reference((PATH, "A", 2, 26), (PATH, "", "A", 1, 7)),
                    ],
                );
            },
        );
        t.case(
            "ambient の scalar の、extends の後ろの名前と、ambient の scalar を指す名前",
            || {
                assert_references(
                    &[(
                        PATH,
                        "ambient scalar Element;\nambient scalar Anchor extends Element;\nfn linkOf(url: string): Anchor;\n",
                    )],
                    &[],
                    &[
                        reference((PATH, "Element", 2, 31), (PATH, "", "Element", 1, 16)),
                        reference((PATH, "Anchor", 3, 25), (PATH, "", "Anchor", 2, 16)),
                    ],
                );
            },
        );
        t.case(
            "union の、名前だけのメンバーと、アームの型",
            || {
                assert_references(
                    &[(PATH, "exception Gone;\nunion U {\n  Gone;\n  A: Gone;\n}\n")],
                    &[],
                    &[
                        reference((PATH, "Gone", 3, 3), (PATH, "", "Gone", 1, 11)),
                        reference((PATH, "Gone", 4, 6), (PATH, "", "Gone", 1, 11)),
                    ],
                );
            },
        );
        t.case(
            "核の型の名前、見つからない名前、曖昧な名前は、参照にならない",
            || {
                assert_references(
                    &[(
                        PATH,
                        "namespace a {\n  fn x(): void;\n  namespace x { model Y { id: string; } }\n}\nmodel M {\n  a: string;\n  b: Nope;\n  c: a.x.Y;\n  d: M?;\n}\n",
                    )],
                    &[],
                    &[reference((PATH, "M", 9, 6), (PATH, "", "M", 5, 7))],
                );
            },
        );
        t.case(
            "型の位置に書けない種類の宣言を指す名前も、参照になる",
            || {
                assert_references(
                    &[(
                        PATH,
                        "fn op1();\nexception Gone;\nmodel M {\n  a: op1;\n  b: Gone;\n}\n",
                    )],
                    &[],
                    &[
                        reference((PATH, "op1", 4, 6), (PATH, "", "op1", 1, 4)),
                        reference((PATH, "Gone", 5, 6), (PATH, "", "Gone", 2, 11)),
                    ],
                );
            },
        );
        t.case(
            "頭に誤りがあって、名前の読めた宣言を指す名前も、参照になる",
            || {
                assert_references(
                    &[(PATH, "union Target extends X { }\nmodel M { t: Target; }\n")],
                    &[],
                    &[reference(
                        (PATH, "Target", 2, 14),
                        (PATH, "", "Target", 1, 7),
                    )],
                );
            },
        );
        t.case(
            "同じ名前空間に、同じ名前の宣言が二つあれば、先にある宣言を指す: 同じファイル",
            || {
                assert_references(
                    &[(
                        PATH,
                        "model M { a: A; }\nmodel A { id: string; }\nmodel A { x: int; }\nnamespace n {\n  fn B();\n  model B { id: string; }\n  model N { b: B; }\n}\n",
                    )],
                    &[],
                    &[
                        reference((PATH, "A", 1, 14), (PATH, "", "A", 2, 7)),
                        reference((PATH, "B", 7, 16), (PATH, "n", "B", 5, 6)),
                    ],
                );
            },
        );
        t.case(
            "同じ名前空間に、同じ名前の宣言が二つあれば、修飾した名前も、先にある宣言を指す",
            || {
                assert_references(
                    &[(
                        PATH,
                        "namespace n {\n  fn B();\n  model B { id: string; }\n}\nmodel N { b: n.B; }\n",
                    )],
                    &[],
                    &[reference((PATH, "n.B", 5, 14), (PATH, "n", "B", 2, 6))],
                );
            },
        );
        t.case(
            "同じ名前の宣言が、仕様のファイル二つにあれば、先に渡したファイルの宣言を指す",
            || {
                assert_references(
                    &[
                        (PATH, "model A { id: string; }\n"),
                        ("spec/b.hozo", "model A { x: int; }\nmodel M { a: A; }\n"),
                    ],
                    &[],
                    &[reference(
                        ("spec/b.hozo", "A", 2, 14),
                        (PATH, "", "A", 1, 7),
                    )],
                );
            },
        );
        t.case(
            "同じ名前の宣言が、仕様と語彙にあれば、仕様の宣言を指す: 語彙に書いた名前も",
            || {
                assert_references(
                    &[(PATH, "model M { a: A; }\nmodel A { id: string; }\n")],
                    &[(WEB, "model A { x: int; }\nmodel N { a: A; }\n")],
                    &[
                        reference((PATH, "A", 1, 14), (PATH, "", "A", 2, 7)),
                        reference((WEB, "A", 2, 14), (PATH, "", "A", 2, 7)),
                    ],
                );
            },
        );
        t.case(
            "同じ名前の宣言が、語彙のファイル二つにあれば、先に渡したファイルの宣言を指す",
            || {
                assert_references(
                    &[(PATH, "model M { p: http.Page; }\n")],
                    &[
                        (HTTP, "namespace http {\n  model Page { id: string; }\n}\n"),
                        (WEB, "namespace http {\n  model Page { x: int; }\n}\n"),
                    ],
                    &[reference(
                        (PATH, "http.Page", 1, 14),
                        (HTTP, "http", "Page", 2, 9),
                    )],
                );
            },
        );
        t.case(
            "一つのファイルの中の並びは、木の並び: ファイルの直下の宣言に書いた名前が先、名前空間の中の宣言に書いた名前が後ろ",
            || {
                assert_references(
                    &[(
                        PATH,
                        "namespace a {\n  model A { t: Top; }\n}\nmodel Top { a: a.A; }\nnamespace b {\n  model B { a: a.A; }\n}\nmodel Last { b: b.B; }\n",
                    )],
                    &[],
                    &[
                        reference((PATH, "a.A", 4, 16), (PATH, "a", "A", 2, 9)),
                        reference((PATH, "b.B", 8, 17), (PATH, "b", "B", 6, 9)),
                        reference((PATH, "Top", 2, 16), (PATH, "", "Top", 4, 7)),
                        reference((PATH, "a.A", 6, 16), (PATH, "a", "A", 2, 9)),
                    ],
                );
            },
        );
        t.case("最後の要素の前までが、宣言を指す名前は、参照にならない", || {
            assert_references(
                &[(
                    PATH,
                    "model M { id: string; }\nmodel W { p: M.id; q: M; }\nnamespace a {\n  model V { x: int; }\n  model X { q: V.x; r: a.V.x; }\n}\n",
                )],
                &[],
                &[reference((PATH, "M", 2, 23), (PATH, "", "M", 1, 7))],
            );
        });
        t.case(
            "節、宛先、デコレータの適用、bind の状態の名前も、参照になる。状態の名前と操作は、参照にならない",
            || {
                assert_references(
                    &[(
                        PATH,
                        "exception Broken;\nstate rows: int;\ndecorator mark for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\n@mark\nfn f(): void throws Broken reads rows effects rows.put;\nread fn all(): int reads rows;\neffect fn add(): throws Broken effects rows.post;\nnamespace store {\n}\nbind rows to store.*;\n",
                    )],
                    &[],
                    &[
                        reference((PATH, "mark", 4, 2), (PATH, "", "mark", 3, 11)),
                        reference((PATH, "Broken", 5, 21), (PATH, "", "Broken", 1, 11)),
                        reference((PATH, "rows", 5, 34), (PATH, "", "rows", 2, 7)),
                        reference((PATH, "rows", 6, 26), (PATH, "", "rows", 2, 7)),
                        reference((PATH, "Broken", 7, 25), (PATH, "", "Broken", 1, 11)),
                        reference((PATH, "rows", 10, 6), (PATH, "", "rows", 2, 7)),
                    ],
                );
            },
        );
        t.case(
            "op の参照は、引数の型、戻り値の型、節の名前の、書いた順",
            || {
                assert_references(
                    &[(
                        PATH,
                        "model Order { }\nmodel Receipt { }\nexception Broken;\nstate rows: int;\nread fn all(): int reads rows;\neffect fn add(): effects rows.post;\nfn place(order: Order, count: int): Receipt throws Broken reads all effects add;\n",
                    )],
                    &[],
                    &[
                        reference((PATH, "rows", 5, 26), (PATH, "", "rows", 4, 7)),
                        reference((PATH, "Order", 7, 17), (PATH, "", "Order", 1, 7)),
                        reference((PATH, "Receipt", 7, 37), (PATH, "", "Receipt", 2, 7)),
                        reference((PATH, "Broken", 7, 52), (PATH, "", "Broken", 3, 11)),
                        reference((PATH, "all", 7, 65), (PATH, "", "all", 5, 9)),
                        reference((PATH, "add", 7, 77), (PATH, "", "add", 6, 11)),
                    ],
                );
            },
        );
        t.case(
            "分類の対象とケースの型、デコレータの case of の後ろの型も、参照になる",
            || {
                assert_references(
                    &[(
                        PATH,
                        "model M { id: string; }\nmodel N { id: string; }\nclassify K of M {\n  A: M as N;\n}\ndecorator e for case of M;\n",
                    )],
                    &[],
                    &[
                        reference((PATH, "M", 3, 15), (PATH, "", "M", 1, 7)),
                        reference((PATH, "M", 4, 6), (PATH, "", "M", 1, 7)),
                        reference((PATH, "N", 4, 11), (PATH, "", "N", 2, 7)),
                        reference((PATH, "M", 6, 25), (PATH, "", "M", 1, 7)),
                    ],
                );
            },
        );
        t.case(
            "説明のコメントの、デコレータのタグも、参照になる: 書いた名前は、コメントの中の、名前の部分",
            || {
                assert_references(
                    &[(
                        PATH,
                        "namespace note {\n  decorator context(text: string) for model;\n}\n/** @note.context 文章 */\nmodel M { id: string; }\n",
                    )],
                    &[],
                    &[reference(
                        (PATH, "note.context", 4, 6),
                        (PATH, "note", "context", 2, 13),
                    )],
                );
            },
        );
        t.case(
            "位置ごとに受け付ける種類は、確かめない: throws に書いた model も、参照になる",
            || {
                assert_references(
                    &[(PATH, "model M { id: string; }\nfn f(): void throws M;\n")],
                    &[],
                    &[reference((PATH, "M", 2, 21), (PATH, "", "M", 1, 7))],
                );
            },
        );
        t.case(
            "decorator fn の節に書いた、引数の名前は、同じ名前の宣言があっても、参照にならない",
            || {
                assert_references(
                    &[(
                        PATH,
                        "model error { id: string; }\ndecorator fn four(error: any exception): catches error recovers;\n",
                    )],
                    &[],
                    &[],
                );
            },
        );
        t.case(
            "仕様のファイルの名前は、渡したファイルの順",
            || {
                assert_references(
                    &[
                        (PATH, "model A { b: B; }\n"),
                        ("spec/b.hozo", "model B { a: A; }\n"),
                    ],
                    &[],
                    &[
                        reference((PATH, "B", 1, 14), ("spec/b.hozo", "", "B", 1, 7)),
                        reference(("spec/b.hozo", "A", 1, 14), (PATH, "", "A", 1, 7)),
                    ],
                );
            },
        );
        t.case(
            "仕様のファイルの名前、語彙のファイルの名前の順。指す宣言のファイルは、宣言のあるファイル",
            || {
                assert_references(
                    &[(PATH, "model M { p: http.Page; }\n")],
                    &[(
                        HTTP,
                        "namespace http {\n  model Page { o: Other; m: M; }\n  model Other { id: string; }\n}\n",
                    )],
                    &[
                        reference((PATH, "http.Page", 1, 14), (HTTP, "http", "Page", 2, 9)),
                        reference((HTTP, "Other", 2, 19), (HTTP, "http", "Other", 3, 9)),
                        reference((HTTP, "M", 2, 29), (PATH, "", "M", 1, 7)),
                    ],
                );
            },
        );
        t.case("先頭の要素が、名前空間の名前でも、ファイルの直下の宣言でもある名前は、その名前空間の宣言を指す", || {
            assert_references(&[(PATH, "decorator error(code: string) for model;\nnamespace error {\n  classify Severity of boolean { Fatal: boolean as true; Light: boolean as false; }\n}\ndecorator fn guard(level: any case of error.Severity?);\n")], &[], &[reference((PATH, "error.Severity", 5, 39), (PATH, "error", "Severity", 3, 12))]);
        });
        t.case(
            "修飾しない名前は、書いた所の名前空間にも、ファイルの直下にもあれば、書いた所の名前空間の宣言を指す",
            || {
                assert_references(
                    &[(
                        PATH,
                        "model A { id: string; }\nnamespace a {\n  model A { id: string; }\n  model B { x: A; }\n}\n",
                    )],
                    &[],
                    &[reference((PATH, "A", 4, 16), (PATH, "a", "A", 3, 9))],
                );
            },
        );
        t.case(
            "インデックスの参照は、鍵の型、値の型の順",
            || {
                assert_references(
                &[(
                    PATH,
                    "model K { id: string; }\nmodel V { id: string; }\nmodel M { [key: K]: V; }\n",
                )],
                &[],
                &[
                    reference((PATH, "K", 3, 17), (PATH, "", "K", 1, 7)),
                    reference((PATH, "V", 3, 21), (PATH, "", "V", 2, 7)),
                ],
            );
            },
        );
        t.case(
            "デコレータの適用の名前も、参照: 宣言の前と、本体の要素の前。書いた順",
            || {
                let base = (PATH, "", "Base", 1, 7);
                let table = (PATH, "", "table", 2, 11);
                let key = (PATH, "", "key", 3, 11);
                let mark = (PATH, "", "mark", 4, 11);
                assert_references(
                    &[(
                        PATH,
                        "model Base { id: string; }\ndecorator table(name: string) for model;\ndecorator key for model;\ndecorator mark for model;\n@table(\"orders\") model M extends Base { @key code: Base; @mark override id; }\nunion U { A: { @mark x: int; }; }\nclassify K of Base { @mark A; B; }\n@mark @key state s: int;\n",
                    )],
                    &[],
                    &[
                        reference((PATH, "table", 5, 2), table),
                        reference((PATH, "Base", 5, 34), base),
                        reference((PATH, "key", 5, 42), key),
                        reference((PATH, "Base", 5, 52), base),
                        reference((PATH, "mark", 5, 59), mark),
                        reference((PATH, "mark", 6, 17), mark),
                        reference((PATH, "Base", 7, 15), base),
                        reference((PATH, "mark", 7, 23), mark),
                        reference((PATH, "mark", 8, 2), mark),
                        reference((PATH, "key", 8, 8), key),
                    ],
                );
            },
        );
        t.case("`calls` の相手も、参照になる", || {
            assert_references(
                &[(PATH, "fn leaf(): void;\nfn f(): calls leaf;\n")],
                &[],
                &[reference((PATH, "leaf", 2, 15), (PATH, "", "leaf", 1, 4))],
            );
        });
    }

    fn analyzer_req25(&self, t: &mut Suite) {
        t.case(
            "配線の本体の `val` の型は、型の式の位置: state を指せば RES_REQ4。model は、受け付ける",
            || {
                assert_diagnostics(
                    "model M { id: string; }\nstate s: M[];\nfn f(m: M) {\n  val a: s = m;\n  val b: M = m;\n}\n",
                    &[spans(REJECTED, 4, 10, 1)],
                );
            },
        );
        t.case("型の式: model、scalar、アームを持つ union でない宣言を指す名前は、RES_REQ4", || {
            assert_diagnostics(&kinds("  model T { a: E; b: sl; c: XU; d: CV; e: op1; f: deco; g: EU; h: FU; i: rd; j: eff; }\n}\n"), &[spans(REJECTED, 16, 16, 1), spans(REJECTED, 16, 22, 2), spans(REJECTED, 16, 29, 2), spans(REJECTED, 16, 36, 2), spans(REJECTED, 16, 43, 3), spans(REJECTED, 16, 51, 4), spans(REJECTED, 16, 60, 2), spans(REJECTED, 16, 67, 2), spans(REJECTED, 16, 74, 2), spans(REJECTED, 16, 81, 3)]);
        });
        t.case(
            "型の式: model、scalar、ambient の scalar、アームを持つ union は、受け付ける",
            || {
                assert_diagnostics(
                    &kinds("  model T { a: M; b: S; c: V; }\n  fn t(x: AS): AS;\n}\n"),
                    &[],
                );
            },
        );
        t.case(
            "形の中と、`[]`、`?` の付いた型の式でも、位置は、名前",
            || {
                assert_diagnostics(
                    &kinds("  model T { a: list<E>; b: E[]; c: E?; }\n}\n"),
                    &[
                        spans(REJECTED, 16, 21, 1),
                        spans(REJECTED, 16, 28, 1),
                        spans(REJECTED, 16, 36, 1),
                    ],
                );
            },
        );
        t.case("op と read の引数と戻り値、効果の引数、状態の型、union のアーム、index の値、override、例外の引数も、型の式", || {
            assert_diagnostics(&kinds("  fn t(x: E): E;\n  read fn r(x: E): E reads sl;\n  effect fn e2(x: E): effects sl.post;\n  state st: nullable<E>;\n  union W { A: E; B: { x: E; }; }\n  model I { [k: S]: E; }\n  model D extends M { override id: E; }\n  exception X(e: E);\n}\n"), &[spans(REJECTED, 16, 11, 1), spans(REJECTED, 16, 15, 1), spans(REJECTED, 17, 16, 1), spans(REJECTED, 17, 20, 1), spans(REJECTED, 18, 19, 1), spans(REJECTED, 19, 22, 1), spans(REJECTED, 20, 16, 1), spans(REJECTED, 20, 27, 1), spans(REJECTED, 21, 21, 1), spans(REJECTED, 22, 36, 1), spans(REJECTED, 23, 18, 1)]);
        });
        t.case("scalar の extends の先に、名前だけを書いたもの: scalar だけ（ambient の scalar を含む）。ambient の違いは、TYPE_REQ9", || {
            assert_diagnostics(&kinds("  scalar T1 extends M;\n  scalar T2 extends V;\n  scalar T3 extends E;\n  scalar T4 extends S;\n  scalar T5 extends AS;\n  ambient scalar T6 extends M;\n  ambient scalar T7 extends AS;\n}\n"), &[spans(REJECTED, 16, 21, 1), spans(REJECTED, 17, 21, 1), spans(REJECTED, 18, 21, 1), spans(BASE, 20, 21, 2), spans(REJECTED, 21, 29, 1)]);
        });
        t.case("model の extends の先: model だけ", || {
            assert_diagnostics(&kinds("  model T1 extends S { x: string; }\n  model T2 extends V { x: string; }\n  model T3 extends E { x: string; }\n  model T4 extends M { x: string; }\n}\n"), &[spans(REJECTED, 16, 20, 1), spans(REJECTED, 17, 20, 1), spans(REJECTED, 18, 20, 1)]);
        });
        t.case("throws の節、効果の throws、例外の分類のケースの as の先: 例外と、名前だけの union（メンバーのない union を含む）", || {
            assert_diagnostics(&kinds("  fn t1(): void throws M;\n  fn t2(): void throws sl, op1;\n  fn t3(): void throws E, XU, EU;\n  effect fn t4(): throws M effects sl.post;\n  effect fn t5(): throws E effects sl.post;\n  classify CX of any exception { Soft: any exception as M; Hard: any exception as E; Rest: any exception as else; }\n}\n"), &[spans(REJECTED, 16, 24, 1), spans(REJECTED, 17, 24, 2), spans(REJECTED, 17, 28, 3), spans(REJECTED, 19, 26, 1), spans(REJECTED, 21, 57, 1)]);
        });
        t.case("catches の例外は、例外と、名前だけの union。halts の先は、効果", || {
            assert_diagnostics(&kinds("  decorator fn c1(): catches M recovers;\n  decorator fn c2(): catches E halts E;\n  decorator fn c3(): catches E halts eff;\n  decorator fn c4(): throws M;\n}\n"), &[spans(REJECTED, 16, 30, 1), spans(REJECTED, 17, 38, 1), spans(REJECTED, 19, 29, 1)]);
        });
        t.case("effects の節: 効果と、名前だけの union", || {
            assert_diagnostics(&kinds("  fn t1(): void effects M, sl, E { }\n  fn t2(m: M): void effects eff, FU { }\n  decorator fn d1(): effects M, eff, FU;\n}\n"), &[spans(REJECTED, 16, 25, 1), spans(REJECTED, 16, 28, 2), spans(REJECTED, 16, 32, 1), spans(REJECTED, 18, 30, 1)]);
        });
        t.case("reads の節: read と、状態", || {
            assert_diagnostics(&kinds("  fn t1(): void reads M, CV, eff { }\n  fn t2(): void reads rd, sl { }\n  decorator fn d1(): reads M, sl;\n}\n"), &[spans(REJECTED, 16, 23, 1), spans(REJECTED, 16, 26, 2), spans(REJECTED, 16, 30, 3), spans(REJECTED, 18, 28, 1)]);
        });
        t.case("デコレータの適用、説明のコメントのタグ、名前付きデコレータの元: デコレータだけ", || {
            assert_diagnostics(&kinds("  @M fn t1(): void;\n  @deco fn t2(): void;\n  @E model T3 { @sl id: string; }\n  fn t4(@M x: string): void;\n  decorator t5 = M();\n  decorator t6 = deco();\n  /**\n   * 説明\n   * @a.M 文章\n   */\n  fn t7(): void;\n}\n"), &[spans(REJECTED, 16, 4, 1), spans(REJECTED, 18, 4, 1), spans(REJECTED, 18, 18, 2), spans(REJECTED, 19, 10, 1), spans(REJECTED, 20, 18, 1), spans(REJECTED, 24, 7, 3)]);
        });
        t.case("名前だけの union のメンバー: 例外、効果、名前だけの union。アームと混ざった union の、名前だけのメンバーは、見ない", || {
            assert_diagnostics(&kinds("  union T1 { M; sl; op1; V; }\n  union T2 { E; XU; EU; }\n  union T3 { eff; FU; }\n  union T4 { A: M; sl; }\n}\n"), &[spans(REJECTED, 16, 14, 1), spans(REJECTED, 16, 17, 2), spans(REJECTED, 16, 21, 3), spans(REJECTED, 16, 26, 1), spans(MEMBER, 19, 9, 2)]);
        });
        t.case("read の reads の先と、bind の状態: 状態だけ", || {
            assert_diagnostics(&kinds("  read fn t1(): M[] reads M;\n  read fn t2(): M[] reads E;\n  read fn t3(): M[] reads sl;\n  bind M to a.*;\n  bind sl to a.*;\n}\n"), &[spans(REJECTED, 16, 27, 1), spans(REJECTED, 17, 27, 1), spans(REJECTED, 19, 8, 1)]);
        });
        t.case("見ない位置: 効果の戻り値、デコレータの宣言の引数の型と付け先、scalar の extends の先の、形の中（型の式そのものは、TYPE_REQ9）", || {
            assert_diagnostics(&kinds("  effect fn t1(): E effects sl.post;\n  decorator fn t4(x: sl);\n  decorator t5 for case of E;\n  decorator fn t7(x: any case of E);\n  scalar T8 extends M[];\n  scalar T9 extends list<M>;\n  scalar T10 extends M?;\n}\n"), &[spans(RESULT, 16, 19, 1), spans(BASE, 20, 21, 1), spans(BASE, 21, 21, 4), spans(BASE, 22, 22, 1)]);
        });
        t.case("classify の対象に、名前だけを、一つ書いた位置は、model、scalar、アームを持つ union、fn、state、状態の分類を受け付け、ほかは `RES_REQ4`", || {
            assert_diagnostics(
                &kinds("  classify T1 of M { A; }\n  classify T2 of S { A; }\n  classify T3 of V { A; }\n  classify T4 of op1 { A; }\n  classify T5 of sl { A; }\n  classify T6 of E { A; }\n  classify T7 of rd { A; }\n  classify T8 of eff { A; }\n  classify T9 of XU { A; }\n  classify T10 of deco { A; }\n  classify T11 of CV { A; }\n  classify SC of sl { A; }\n  classify T12 of SC { A; }\n}\n"),
                &[
                    spans(REJECTED, 21, 18, 1),
                    spans(REJECTED, 22, 18, 2),
                    spans(REJECTED, 23, 18, 3),
                    spans(REJECTED, 24, 18, 2),
                    spans(REJECTED, 25, 19, 4),
                    spans(REJECTED, 26, 19, 2),
                    spans(SUBJECT, 28, 19, 2),
                ],
            );
        });
        t.case("classify の対象の、名前だけでない型の式と、ケースの `X as T` の `T` は、型の式", || {
            assert_diagnostics(
                &kinds("  classify T1 of sl? { A; }\n  classify T2 of string { A: string as E; B: string as sl[]; D: string as S; }\n}\n"),
                &[spans(REJECTED, 16, 18, 2), spans(REJECTED, 17, 40, 1), spans(REJECTED, 17, 56, 2)],
            );
        });
        t.case(
            "見ない位置: classify の、二つ以上の対象と、ケースの `as` の前の `X`",
            || {
                let got = parse_with(
                    &[(
                        PATH,
                        &kinds(
                            "  classify T1 of sl, E { A; }\n  classify T2 of M { A: E as M; }\n  classify T3 of M { A: E as else; }\n  classify T4 of M { A: E as none; }\n}\n",
                        ),
                    )],
                    &[],
                );
                assert!(got.iter().all(|d| d.code != REJECTED), "{got:?}");
            },
        );
        t.case("index のキー、ambient の型、例外の形も、型の式", || {
            assert_diagnostics(
                &kinds("  model I { [k: E]: string; }\n  ambient label: E;\n  exception X: E { }\n}\n"),
                &[spans(REJECTED, 16, 17, 1), spans(REJECTED, 17, 18, 1), spans(REJECTED, 18, 16, 1)],
            );
        });
        t.case(
            "名前だけの union を受け付ける位置は、メンバーの種類を、見ない",
            || {
                assert_diagnostics(
                    &kinds("  fn t1(): void throws FU;\n  fn t2(): void effects XU { }\n}\n"),
                    &[],
                );
            },
        );
        t.case("read と効果は、implicit の付いたものを含む", || {
            assert_diagnostics(
                &kinds("  implicit read fn ird(): M[];\n  implicit effect fn ieff(m: M);\n  fn t1(): void reads ird effects ieff { }\n  union T2 { ieff; }\n}\n"),
                &[],
            );
        });
        t.case("ambient の値を指す名前は、型の式でも、reads の節でも、RES_REQ4", || {
            assert_diagnostics(
                &kinds("  ambient amb: M;\n  model T { x: amb; }\n  fn t1(): void reads amb { }\n}\n"),
                &[spans(REJECTED, 17, 16, 3), spans(REJECTED, 18, 23, 3)],
            );
        });
        t.case(
            "頭に誤りがあって欠けたメンバーは、union の種類に、数えない",
            || {
                let got = parse_with(
                    &[(
                        PATH,
                        "exception E;\nunion U { A: ; E; }\nmodel T { u: U; }\n",
                    )],
                    &[],
                );
                let rejected: Vec<_> = got.iter().filter(|found| found.code == REJECTED).collect();
                assert_eq!(rejected.len(), 1, "{got:?}");
                assert_eq!(
                    rejected[0].range.as_ref().map(|range| range.start.line),
                    Some(3)
                );
            },
        );
        t.case(
            "効果の宛先 `effects S.op` は、名前の全体が、宣言を指せば、`RES_REQ4`",
            || {
                assert_diagnostics(
                "namespace q {\n  model post { id: string; }\n}\neffect fn e(): effects q.post;\n",
                &[spans(REJECTED, 4, 24, 6)],
            );
            },
        );
        t.case("`any effect on` の後ろの名前は、宣言を指していても、見ない", || {
            assert_diagnostics(
                "namespace q {\n  model post { id: string; }\n}\ndecorator fn d(e: any effect on q.post);\n",
                &[],
            );
        });
        t.case(
            "修飾した名前でも、位置は、名前の全体",
            || {
                assert_diagnostics(
                    "namespace b {\n  exception BE;\n}\nnamespace c {\n  model T { x: b.BE; }\n}\n",
                    &[spans(REJECTED, 5, 16, 4)],
                );
            },
        );
        t.case(
            "語彙のファイルに書いた名前と、語彙の宣言を指す名前も、同じ",
            || {
                assert_with(
                    &[(PATH, "model T { x: v.E; }\n")],
                    &[(
                        HTTP,
                        "namespace v {\n  exception E;\n  model U { y: E; }\n}\n",
                    )],
                    &[
                        in_file(spans(REJECTED, 3, 16, 1), HTTP),
                        spans(REJECTED, 1, 14, 3),
                    ],
                );
            },
        );
        t.case(
            "scalar の `extends` の先に書いた、`on` の付いた型の式の中の名前は、見ない",
            || {
                let got = parse_with(&[(PATH, &kinds("  scalar K extends M on CV.A;\n}\n"))], &[]);
                assert_eq!(codes(&got), [BASE]);
            },
        );
        t.case(
            "頭に誤りのある宣言を指す名前は、診断にしない",
            || {
                let got = parse_with(&[(PATH, "exception B(;\nmodel T { x: B; }\n")], &[]);
                assert!(!got.is_empty(), "want the syntax diagnostic");
                assert!(got.iter().all(|found| found.code != REJECTED), "{got:?}");
            },
        );
        t.case("診断の並びは、見つからない名前、曖昧な名前の後ろ", || {
            let got = parse_with(
                &[(
                    PATH,
                    "namespace a {\n  fn x(): void;\n  namespace x { model Y { id: string; } }\n}\nexception E;\nmodel T { a: E; b: a.x.Y; c: Nope; }\n",
                )],
                &[],
            );
            let codes: Vec<&str> = got.iter().map(|found| found.code.as_str()).collect();
            assert_eq!(codes, [MISSING, AMBIGUOUS, REJECTED], "{got:?}");
        });
        t.case(
            "診断は、重さが error で、ファイルは、名前を書いたファイル",
            || {
                let got = parse_with(&[(PATH, "exception E;\nmodel T { x: E; }\n")], &[]);
                assert_eq!(got.len(), 1, "{got:?}");
                assert_eq!(got[0].severity, Severity::Error);
                assert_eq!(got[0].code, REJECTED);
                assert_eq!(got[0].file.as_deref(), Some(PATH));
                assert!(!got[0].message.is_empty());
            },
        );
        t.case(
            "遷移の宛先 `X` は、state と、状態の分類を受け付ける。op の `calls` の節は、`implicit` の付かない op、read、効果を受け付ける。`implicit calls` の節は、`implicit` の付いたものも、受け付ける。`on` の後ろのケースと、行の遷移の `as` の後ろの名前は、宣言そのものを、受け付けない",
            || {
                assert_eq!(
                    marked("namespace k {\n  classify C of a.M { A; }\n}\nnamespace a {\n  model M { id: string; }\n  exception E;\n  state s: list<M>;\n  classify Kind of M { A; B; }\n  classify Stock of s { None; Some; }\n  classify Failure of any exception { Soft: any exception as E; Rest: any exception as else; }\n  fn leaf(): void;\n  read fn rd(): M[] reads s;\n  effect fn ef(m: M): effects s.post;\n  implicit fn note(t: string);\n  implicit read fn pick(): M[];\n  implicit effect fn put(m: M);\n  effect fn r1(): effects s as Empty -> HasItems;\n  effect fn r2(): effects Stock as None -> Some;\n  effect fn r3(): effects Kind as A -> B;\n  effect fn r4(): effects M as A -> B;\n  effect fn r5(): effects Failure as Soft -> Rest;\n  fn c1(): calls leaf, rd, ef;\n  fn c2(): calls note, pick, put, M;\n  decorator fn d1(): implicit calls leaf, rd, ef, note;\n  decorator d3 for read fn: implicit calls pick;\n  decorator d4 for effect fn: implicit calls put;\n  decorator fn d2(): implicit calls M;\n  fn o1(m: M on k.C): void;\n  effect fn w1(m: M): effects s.post as k.C;\n}\n"),
                    marks(&[("RES_REQ4", "Kind"), ("RES_REQ4", "M"), ("RES_REQ4", "Failure"), ("RES_REQ4", "note"), ("RES_REQ4", "pick"), ("RES_REQ4", "put"), ("RES_REQ4", "M"), ("RES_REQ4", "M"), ("RES_REQ4", "k.C"), ("RES_REQ4", "k.C")])
                );
            },
        );
    }
    fn analyzer_req26(&self, t: &mut Suite) {
        t.case(
            "誤りのない仕様: IR と、空の診断を返す",
            || {
                let content = "scalar S extends string;\n";
                let got = analyzed(&[(PATH, content)], &[]);
                assert_eq!(got.diagnostics, []);
                assert_eq!(
                    scalars(&got.program, ""),
                    [&plain_scalar(
                        "S",
                        span_of(PATH, content, "scalar S extends string;"),
                        Some(core_type(CoreName::String)),
                    )]
                );
            },
        );
        t.case(
            "構文の誤りのある宣言があっても、IR を返す: ほかの宣言は、IR に入る",
            || {
                let got = analyzed(
                    &[(PATH, "scalar A extends ;\nscalar B extends string;\n")],
                    &[],
                );
                assert_eq!(codes(&got.diagnostics), [SYN]);
                let program = got.program;
                let names: Vec<&str> = scalars(&program, "")
                    .iter()
                    .map(|s| s.name.as_str())
                    .collect();
                assert_eq!(names, ["B"]);
            },
        );
        t.case(
            "名前の誤りと、型の誤りがあっても、IR を返す: 誤りのある宣言も、IR に入る",
            || {
                let got = analyzed(
                    &[(PATH, "scalar A extends Nope;\nscalar B extends string[];\n")],
                    &[],
                );
                assert_eq!(codes(&got.diagnostics), [MISSING, BASE]);
                let program = got.program;
                let names: Vec<&str> = scalars(&program, "")
                    .iter()
                    .map(|s| s.name.as_str())
                    .collect();
                assert_eq!(names, ["A", "B"]);
            },
        );
        t.case("診断は、op `parse` が返すものと同じ", || {
            let vocabulary = [(HTTP, "namespace http {\n  scalar V extends Gone;\n}\n")];
            for content in [
                "",
                "scalar S extends string;\n",
                "scalar A extends ;\nmodel M { x: Nope; }\nscalar B extends B;\nexception E;\nmodel T { e: E; }\nmodel T { }\n",
            ] {
                let files = [(PATH, content)];
                assert_eq!(
                    analyzed(&files, &vocabulary).diagnostics,
                    parse_with(&files, &vocabulary),
                    "{content}"
                );
            }
        });
    }

    fn analyzer_req27(&self, t: &mut Suite) {
        t.case(
            "ファイルのない入力: 版と、宣言のないグローバルだけを持つ",
            || {
                let got = analyzed(&[], &[]).program;
                assert_eq!(
                    got,
                    Program {
                        version: "0.40".to_string(),
                        namespaces: vec![Namespace {
                            name: String::new(),
                            description: None,
                            decls: vec![],
                        }],
                        binds: vec![],
                        projects: vec![],
                        vocabulary_owners: vec![],
                    }
                );
            },
        );
        t.case(
            "名前空間の並び: グローバルが先頭。後ろは、名前の、前からの要素の並びが、最初に現れた順",
            || {
                let got = ir("namespace b { }\nnamespace a.c { }\nnamespace a { }\nscalar S extends string;\n");
                assert_eq!(spaces(&got), ["", "b", "a", "a.c"]);
            },
        );
        t.case(
            "ブロックに書いていない名前は、入らない",
            || {
                let got = ir("namespace b { }\nnamespace a.c.d { }\nnamespace a.c { }\n");
                assert_eq!(spaces(&got), ["", "b", "a.c", "a.c.d"]);
            },
        );
        t.case("入れ子のブロック: 外側が先", || {
            let got =
                ir("namespace a {\n  namespace b { }\n  namespace c.d { }\n}\nnamespace z { }\n");
            assert_eq!(spaces(&got), ["", "a", "a.b", "a.c.d", "z"]);
        });
        t.case(
            "同じ名前のブロックは、一つの名前空間になる",
            || {
                let got =
                    ir("namespace a { scalar X extends string; }\nnamespace b { }\nnamespace a { scalar Y extends string; }\n");
                assert_eq!(spaces(&got), ["", "a", "b"]);
                let names: Vec<&str> = scalars(&got, "a").iter().map(|s| s.name.as_str()).collect();
                assert_eq!(names, ["a.X", "a.Y"]);
            },
        );
        t.case(
            "ファイルの順: 仕様のファイルが、渡した順に先。語彙のファイルが、その後ろ",
            || {
                let got = analyzed(
                    &[
                        (
                            PATH,
                            "namespace s1 { scalar A extends string; }\nnamespace both { scalar B extends string; }\n",
                        ),
                        (
                            "spec/b.hozo",
                            "namespace s2 { }\nnamespace both { scalar C extends string; }\nscalar G2 extends string;\n",
                        ),
                    ],
                    &[(
                        HTTP,
                        "namespace http { scalar V extends string; }\nscalar G3 extends string;\n",
                    )],
                );
                assert_eq!(got.diagnostics, []);
                let got = got.program;
                assert_eq!(spaces(&got), ["", "s1", "both", "s2", "http"]);
                let names = |namespace: &str| -> Vec<String> {
                    scalars(&got, namespace)
                        .iter()
                        .map(|s| s.name.clone())
                        .collect()
                };
                assert_eq!(names(""), ["G2", "G3"]);
                assert_eq!(names("both"), ["both.B", "both.C"]);
                assert_eq!(names("s2"), [] as [&str; 0]);
                assert_eq!(names("http"), ["http.V"]);
            },
        );
        t.case(
            "語彙のファイルだけにある名前空間も、入る",
            || {
                let got = analyzed(
                    &[],
                    &[(HTTP, "namespace http { scalar V extends string; }\n")],
                )
                .program;
                assert_eq!(spaces(&got), ["", "http"]);
                assert_eq!(scalars(&got, "http")[0].span.file, HTTP);
            },
        );
        t.case(
            "頭に誤りのある名前空間は、入らない",
            || {
                let got = analyzed(
                    &[(
                        PATH,
                        "namespace a. { scalar Z extends string; }\nnamespace b { scalar S extends string; }\n",
                    )],
                    &[],
                );
                assert_eq!(codes(&got.diagnostics), [SYN]);
                assert_eq!(spaces(&got.program), ["", "b"]);
                assert!(scalars(&got.program, "").is_empty());
            },
        );
        t.case(
            "`decls` は、scalar と model と state と exception と union と op の宣言（`bind` は、入らない）。並びは、書いた順。その場で書いた model は、union のすぐ後ろ",
            || {
                let got = ir("model A { }\nscalar S extends string;\nexception E;\nunion Names { E; }\nstate all: A[];\nunion U { X: { x: int; }; Y: { y: int; }; }\nfn f(): void;\nbind all to f.*;\nmodel B { }\n");
                assert_eq!(decl_names(&got, ""), ["A", "S", "E", "Names", "all", "U", "U.X", "U.Y", "f", "B"]);
            },
        );
        t.case(
            "同じ名前の scalar の宣言は、どちらも入る",
            || {
                let got = analyzed(
                    &[(PATH, "scalar D extends string;\nscalar D extends int;\n")],
                    &[],
                );
                assert_eq!(codes(&got.diagnostics), [DUP]);
                assert_eq!(
                    bases("scalar D extends string;\nscalar D extends int;\n"),
                    [
                        Some(core_type(CoreName::String)),
                        Some(core_type(CoreName::Int))
                    ]
                );
            },
        );
        t.case(
            "`binds`、`projects`、`vocabularyOwners` は、空",
            || {
                let got = ir("namespace a {\n  scalar S extends string;\n}\n");
                assert!(got.binds.is_empty());
                assert!(got.projects.is_empty());
                assert!(got.vocabulary_owners.is_empty());
                assert_eq!(got.version, "0.40");
            },
        );
    }

    fn analyzer_req28(&self, t: &mut Suite) {
        t.case(
            "`name`: 名前空間の名前と、宣言の名前を `.` でつなぐ。ファイルの直下は、宣言の名前",
            || {
                let got =
                    ir("scalar G extends string;\nnamespace a {\n  scalar S extends string;\n  namespace b.c { scalar T extends string; }\n}\n");
                assert_eq!(scalars(&got, "")[0].name, "G");
                assert_eq!(scalars(&got, "a")[0].name, "a.S");
                assert_eq!(scalars(&got, "a.b.c")[0].name, "a.b.c.T");
            },
        );
        t.case(
            "`span`: 頭の語から、終わりの `;` まで。ファイルは、宣言を書いたファイル",
            || {
                let content = "\n  scalar S extends\n    string;\n";
                let got = ir(content);
                assert_eq!(
                    scalars(&got, "")[0].span,
                    Span {
                        file: PATH.to_string(),
                        start: Pos { line: 2, col: 3 },
                        end: Pos { line: 3, col: 12 },
                    }
                );
            },
        );
        t.case(
            "`span`: 最初のデコレータか、`export`、`ambient` から。説明のコメントは、入らない",
            || {
                let content = "decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\n/** 説明 */\n@tag()\nexport scalar S extends string;\n/** 説明 */ export ambient scalar A;\n/** 説明 */\n  ambient scalar C;\n";
                let got = ir(content);
                let found = scalars(&got, "");
                assert_eq!(found[0].span, span_of(PATH, content, "@tag()\nexport scalar S extends string;"));
                assert_eq!(found[1].span, span_of(PATH, content, "export ambient scalar A;"));
                assert_eq!(found[2].span, span_of(PATH, content, "ambient scalar C;"));
            },
        );
        t.case("`exported` と `ambient`", || {
            let got =
                ir("scalar A extends string;\nexport scalar B extends string;\nambient scalar C;\nexport ambient scalar D;\n");
            let found: Vec<(bool, Option<bool>)> = scalars(&got, "")
                .iter()
                .map(|s| (s.exported, s.ambient))
                .collect();
            assert_eq!(
                found,
                [
                    (false, None),
                    (true, None),
                    (false, Some(true)),
                    (true, Some(true))
                ]
            );
        });
        t.case(
            "`extends` を書かなければ、`base` を持たない。`project` は、持たない",
            || {
                let content = "decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\n/** 説明 */\n@tag()\nambient scalar S;\n";
                let got = ir(content);
                assert_eq!(
                    scalars(&got, ""),
                    [&Scalar {
                        ambient: Some(true),
                        decorators: vec![tagged("tag", content, "@tag()\nambient scalar S;")],
                        description: Some(prose("説明", "説明")),
                        ..plain_scalar(
                            "S",
                            span_of(PATH, content, "@tag()\nambient scalar S;"),
                            None
                        )
                    }]
                );
            },
        );
        t.case("核の型の名前は、`CoreType`", || {
            let cores = [
                ("string", CoreName::String),
                ("boolean", CoreName::Boolean),
                ("int", CoreName::Int),
                ("float", CoreName::Float),
                ("datetime", CoreName::Datetime),
                ("date", CoreName::Date),
                ("time", CoreName::Time),
                ("duration", CoreName::Duration),
                ("unknown", CoreName::Unknown),
            ];
            for (text, name) in cores {
                assert_eq!(
                    bases(&format!("scalar S extends {text};\n")),
                    [Some(core_type(name))],
                    "{text}"
                );
            }
        });
        t.case(
            "宣言を指す名前は、`RefType`。`target` は、指す宣言の、`name` と同じ作りの名前",
            || {
                let got = ir("scalar G extends string;\nscalar G2 extends G;\nscalar G3 extends a.S;\nnamespace a {\n  scalar S extends string;\n  scalar T extends S;\n  scalar U extends G;\n  scalar V extends a.b.W;\n  namespace b { scalar W extends string; scalar X extends W; }\n}\n");
                let base = |namespace: &str, at: usize| scalars(&got, namespace)[at].base.clone();
                assert_eq!(base("", 1), Some(ref_type("G")));
                assert_eq!(base("", 2), Some(ref_type("a.S")));
                assert_eq!(base("a", 1), Some(ref_type("a.S")));
                assert_eq!(base("a", 2), Some(ref_type("G")));
                assert_eq!(base("a", 3), Some(ref_type("a.b.W")));
                assert_eq!(base("a.b", 1), Some(ref_type("a.b.W")));
            },
        );
        t.case("語彙の宣言を指す名前も、`RefType`", || {
            let got = analyzed(
                &[(PATH, "scalar S extends http.V;\n")],
                &[(HTTP, "namespace http { scalar V extends string; }\n")],
            );
            assert_eq!(got.diagnostics, []);
            assert_eq!(scalars(&got.program, "")[0].base, Some(ref_type("http.V")));
        });
        t.case(
            "`extends` の先に名前だけを書いた、指す宣言が一つに決まらない名前は、`$missing:scalar`",
            || {
                let content = "namespace n {\n  scalar S extends string;\n  model X { id: string; }\n  namespace X { scalar Y extends string; }\n}\nmodel M { id: string; }\nscalar A extends Nope;\nscalar B extends n.X.Y;\nscalar C extends M;\nscalar D extends n;\nscalar E extends n.S.x;\n";
                let got = analyzed(&[(PATH, content)], &[]);
                assert_eq!(codes(&got.diagnostics), [MISSING, AMBIGUOUS, REJECTED, REACH]);
                let found: Vec<Option<Type>> = scalars(&got.program, "")
                    .iter()
                    .map(|s| s.base.clone())
                    .collect();
                assert_eq!(found, vec![Some(ref_type(MISSING_SCALAR)); 5]);
            },
        );
        t.case(
            "名前だけでない型の式の中の、指す宣言が一つに決まらない名前は、`$missing:type`",
            || {
                assert_eq!(
                    bases("scalar A extends Nope[];\nscalar B extends list<Nope>;\nscalar C extends Nope?;\n"),
                    [
                        Some(array_type(ref_type(MISSING_TYPE))),
                        Some(array_type(ref_type(MISSING_TYPE))),
                        Some(optional_type(ref_type(MISSING_TYPE))),
                    ]
                );
            },
        );
        t.case(
            "名前だけでない型の式の中の名前: 型の式が受け付ける種類の宣言は、`RefType`。受け付けない種類は、診断がなくても、`$missing:type`",
            || {
                let content = "model M { id: string; }\nunion V { Ready: M; }\nexception E;\nfn f(): void;\nscalar A extends M[];\nscalar B extends V[];\nscalar C extends E[];\nscalar D extends f[];\n";
                let got = analyzed(&[(PATH, content)], &[]);
                assert_eq!(codes(&got.diagnostics), [BASE, BASE, BASE, BASE]);
                let found: Vec<Option<Type>> = scalars(&got.program, "")
                    .iter()
                    .map(|s| s.base.clone())
                    .collect();
                assert_eq!(
                    found,
                    [
                        Some(array_type(ref_type("M"))),
                        Some(array_type(ref_type("V"))),
                        Some(array_type(ref_type(MISSING_TYPE))),
                        Some(array_type(ref_type(MISSING_TYPE))),
                    ]
                );
            },
        );
        t.case(
            "頭に誤りのある宣言を指す名前は、`RES_REQ4` の診断がなくても、代わりに写す",
            || {
                let got = analyzed(
                    &[(
                        PATH,
                        "exception B(;\nscalar S extends B;\nscalar T extends B[];\n",
                    )],
                    &[],
                );
                assert_eq!(codes(&got.diagnostics), [SYN, BASE]);
                let found = scalars(&got.program, "");
                assert_eq!(found[0].base, Some(ref_type(MISSING_SCALAR)));
                assert_eq!(found[1].base, Some(array_type(ref_type(MISSING_TYPE))));
            },
        );
        t.case(
            "代わりは、宣言にならず、仕様の宣言の名前と重ならない",
            || {
                let content = "scalar missing extends string;\nmodel MissingScalar { id: string; }\nnamespace missing { scalar Scalar extends string; }\nscalar A extends missing;\nscalar B extends missing.Scalar;\nscalar C extends Nope;\n";
                let got = analyzed(&[(PATH, content)], &[]);
                assert_eq!(codes(&got.diagnostics), [MISSING]);
                let found = scalars(&got.program, "");
                assert_eq!(found[1].base, Some(ref_type("missing")));
                assert_eq!(found[2].base, Some(ref_type("missing.Scalar")));
                assert_eq!(found[3].base, Some(ref_type(MISSING_SCALAR)));
                let declared: Vec<&str> = got
                    .program
                    .namespaces
                    .iter()
                    .flat_map(|space| scalars(&got.program, &space.name))
                    .map(|s| s.name.as_str())
                    .collect();
                assert_eq!(declared, ["missing", "A", "B", "C", "missing.Scalar"]);
            },
        );
        t.case(
            "代わりの名前は、仕様に書けない: 書いた宣言は、構文の誤りで、IR に入らない",
            || {
                let got = analyzed(
                    &[(
                        PATH,
                        "scalar A extends $missing:scalar;\nscalar B extends string;\n",
                    )],
                    &[],
                );
                assert!(
                    got.diagnostics.iter().all(|found| found.code == SYN),
                    "{:?}",
                    got.diagnostics
                );
                assert!(!got.diagnostics.is_empty());
                let names: Vec<&str> = scalars(&got.program, "")
                    .iter()
                    .map(|s| s.name.as_str())
                    .collect();
                assert_eq!(names, ["B"]);
            },
        );
        t.case("リテラルは、`LiteralType`", || {
            assert_eq!(
                bases("scalar A extends \"fixed\";\nscalar B extends 10;\nscalar C extends -3;\nscalar D extends 1.5;\nscalar E extends true;\nscalar F extends false;\nscalar Z extends \"\";\nscalar G extends \"a\\n\\t\\r\\\"\\\\\\u{3042}b\";\nscalar H extends \"\"\"\n    一行目\n  \n      二行目\\n\r\n    \"\"\";\n"),
                [
                    Some(string_literal("fixed")),
                    Some(literal_type(Literal::Int(IntLiteral { value: 10 }))),
                    Some(literal_type(Literal::Int(IntLiteral { value: -3 }))),
                    Some(literal_type(Literal::Float(FloatLiteral { value: 1.5 }))),
                    Some(literal_type(Literal::Boolean(BooleanLiteral { value: true }))),
                    Some(literal_type(Literal::Boolean(BooleanLiteral { value: false }))),
                    Some(string_literal("")),
                    Some(string_literal("a\n\t\r\"\\あb")),
                    Some(string_literal("一行目\n\n  二行目\n")),
                ]
            );
        });
        t.case("`T[]`、`list<T>` は、`ArrayType`。`T?`、`nullable<T>` は、`OptionalType`。`single<T>` は、`T`", || {
            let string = || core_type(CoreName::String);
            assert_eq!(
                bases("scalar S extends string;\nscalar A extends string[];\nscalar B extends list<S>;\nscalar C extends string?;\nscalar D extends nullable<S>;\nscalar E extends single<string>;\nscalar F extends string[]?;\nscalar G extends string?[];\nscalar H extends list<string[]>[];\nscalar I extends single<S>[];\n")[1..],
                [
                    Some(array_type(string())),
                    Some(array_type(ref_type("S"))),
                    Some(optional_type(string())),
                    Some(optional_type(ref_type("S"))),
                    Some(string()),
                    Some(optional_type(array_type(string()))),
                    Some(array_type(optional_type(string()))),
                    Some(array_type(array_type(array_type(string())))),
                    Some(array_type(ref_type("S"))),
                ]
            );
        });
        t.case("`OptionalType` は、重ねない", || {
            let once = || Some(optional_type(core_type(CoreName::String)));
            assert_eq!(
                bases("scalar A extends string??;\nscalar B extends nullable<string?>;\nscalar C extends nullable<string>?;\nscalar D extends nullable<nullable<string>>;\nscalar E extends single<string?>?;\n"),
                [once(), once(), once(), once(), once()]
            );
        });
        let s = || ref_type("S");
        t.case(
            "`on` の付いた型の式は、`CaseType`: `of` は、`on` の前の型の式。`cases` は、最後の要素を、書いた順に。形の中の型の式も",
            || {
                assert_eq!(
                    bases("scalar S extends string;\nclassify X of S { y; z; }\nscalar A extends S on X.y;\nscalar B extends S[] on X.z | X.y;\nscalar C extends list<S on X.y>?;\n")[1..],
                    [
                        Some(case_type("X", &["y"], s())),
                        Some(case_type("X", &["z", "y"], array_type(s()))),
                        Some(optional_type(array_type(case_type("X", &["y"], s())))),
                    ]
                );
            },
        );
        t.case(
            "`classify` は、最初のケースの、最後の要素の前までの名前が指す、値か op を対象にした classify の `name`。名前は、名前そのものと同じに探す",
            || {
                let got = ir("namespace a {\n  scalar S extends string;\n  fn find(): S?;\n  classify X of S { y; z; }\n  classify F of find { Hit; Miss; }\n  classify N of never { p; }\n  scalar A extends S on X.y;\n  scalar B extends S on F.Hit;\n  scalar C extends S on a.X.y;\n  scalar D extends S on N.p;\n}\nnamespace b { scalar E extends a.S on a.X.z | a.F.Hit; }\n");
                let s = || ref_type("a.S");
                let found: Vec<Option<Type>> =
                    scalars(&got, "a")[1..].iter().map(|scalar| scalar.base.clone()).collect();
                assert_eq!(
                    found,
                    [
                        Some(case_type("a.X", &["y"], s())),
                        Some(case_type("a.F", &["Hit"], s())),
                        Some(case_type("a.X", &["y"], s())),
                        Some(case_type("a.N", &["p"], s())),
                    ]
                );
                assert_eq!(scalars(&got, "b")[0].base, Some(case_type("a.X", &["z", "Hit"], s())));
            },
        );
        t.case(
            "`classify` が、代わり: 何も指さない名前、状態の分類、例外の分類、classify でない宣言、頭に誤りのある classify。決めるのは、最初のケースだけ。`cases` は、書いたまま",
            || {
                assert_eq!(
                    bases("scalar S extends string;\nstate rows: list<S>;\nexception Gone;\nclassify X of S { y; z; }\nclassify Rows of rows { Empty; Full; }\nclassify Failure of any exception { Soft: any exception as Gone; }\nclassify Broken of { q; }\nscalar A extends S on Nope.y;\nscalar B extends S on Rows.Full;\nscalar C extends S on Failure.Soft;\nscalar D extends S on S.y;\nscalar E extends S on Broken.q;\nscalar F extends S on Nope.a | X.y;\nscalar G extends S on X.y | Nope.a;\nscalar H extends S on X.nope | X.nope;\n")[1..],
                    [
                        Some(case_type(MISSING_CLASSIFY, &["y"], s())),
                        Some(case_type(MISSING_CLASSIFY, &["Full"], s())),
                        Some(case_type(MISSING_CLASSIFY, &["Soft"], s())),
                        Some(case_type(MISSING_CLASSIFY, &["y"], s())),
                        Some(case_type(MISSING_CLASSIFY, &["q"], s())),
                        Some(case_type(MISSING_CLASSIFY, &["a", "y"], s())),
                        Some(case_type("X", &["y", "a"], s())),
                        Some(case_type("X", &["nope", "nope"], s())),
                    ]
                );
            },
        );
        t.case(
            "同じ名前の宣言が、いくつもあれば、指すのは、先頭に書いたもの",
            || {
                assert_eq!(
                    bases("scalar S extends string;\nmodel X { }\nclassify X of S { y; }\nclassify Y of S { y; }\nmodel Y { }\nscalar A extends S on X.y;\nscalar B extends S on Y.y;\n")[1..],
                    [
                        Some(case_type(MISSING_CLASSIFY, &["y"], s())),
                        Some(case_type("Y", &["y"], s())),
                    ]
                );
            },
        );
        t.case("`TYPE_REQ9` の誤りのある `extends` の先も、同じに写す", || {
            let got = analyzed(
                &[(PATH, "scalar A extends B;\nscalar B extends A;\nambient scalar T extends string;\nscalar L extends string[];\n")],
                &[],
            );
            assert_eq!(codes(&got.diagnostics), [BASE, BASE, BASE]);
            let found: Vec<Option<Type>> = scalars(&got.program, "")
                .iter()
                .map(|s| s.base.clone())
                .collect();
            assert_eq!(
                found,
                [
                    Some(ref_type("B")),
                    Some(ref_type("A")),
                    Some(core_type(CoreName::String)),
                    Some(array_type(core_type(CoreName::String))),
                ]
            );
        });
    }

    fn analyzer_req29(&self, t: &mut Suite) {
        t.case(
            "`ambient` でない scalar: 名前だけでない型の式は、TYPE_REQ9。位置は、型の式の、最初の字句",
            || {
                assert_diagnostics(
                    "scalar S extends string;\nclassify X of S { y; z; }\nscalar A extends \"fixed\";\nscalar B extends string[];\nscalar C extends S?;\nscalar D extends list<S>;\nscalar E extends S on X.y;\nscalar F extends 10;\nscalar G extends nullable<string>;\nscalar H extends single<string>;\n",
                    &[
                        spans(BASE, 3, 18, 7),
                        spans(BASE, 4, 18, 6),
                        spans(BASE, 5, 18, 1),
                        spans(BASE, 6, 18, 4),
                        spans(BASE, 7, 18, 1),
                        spans(BASE, 8, 18, 2),
                        spans(BASE, 9, 18, 8),
                        spans(BASE, 10, 18, 6),
                    ],
                );
            },
        );
        t.case("`ambient` でない scalar: `ambient` の scalar は、TYPE_REQ9", || {
            assert_diagnostics(
                "namespace a {\n  ambient scalar Element;\n  scalar Link extends Element;\n  scalar Far extends a.Element;\n}\n",
                &[spans(BASE, 3, 23, 7), spans(BASE, 4, 22, 9)],
            );
        });
        t.case(
            "`ambient` でない scalar: 核の型と、`ambient` でない scalar は、誤りでない",
            || {
                assert_diagnostics(
                    "scalar A extends string;\nscalar B extends A;\nscalar C extends B;\nscalar D extends string;\nscalar E extends datetime;\nnamespace n { scalar F extends A; scalar G extends n.F; }\n",
                    &[],
                );
            },
        );
        t.case(
            "`ambient` でない scalar の `extends unknown` は、この診断にせず、TYPE_REQ20",
            || {
                assert_diagnostics(
                    "scalar U extends unknown;\n",
                    &[spans("TYPE_REQ20", 1, 18, 7)],
                );
            },
        );
        t.case(
            "`ambient` の scalar: 名前だけでない型の式、核の型、`ambient` でない scalar は、TYPE_REQ9",
            || {
                assert_diagnostics(
                    "scalar Email extends string;\nambient scalar Text extends string;\nambient scalar Address extends Email;\nambient scalar Many extends Text[];\nambient scalar Any extends unknown;\nambient scalar Lit extends \"x\";\n",
                    &[
                        spans(BASE, 2, 29, 6),
                        spans(BASE, 3, 32, 5),
                        spans(BASE, 4, 29, 4),
                        spans(BASE, 5, 28, 7),
                        spans(BASE, 6, 28, 3),
                    ],
                );
            },
        );
        t.case("`ambient` の scalar: `ambient` の scalar と、`extends` のないものは、誤りでない", || {
            assert_diagnostics(
                "ambient scalar Node;\nambient scalar Element extends Node;\nambient scalar Button extends Element;\n",
                &[],
            );
        });
        t.case(
            "継承の循環: 辿っている途中の scalar に戻る `extends` を書いた宣言が、TYPE_REQ9。循環一つにつき、一つ",
            || {
                assert_diagnostics(
                    "scalar A extends B;\nscalar B extends A;\nscalar C extends C;\nscalar D1 extends D2;\nscalar D2 extends D3;\nscalar D3 extends D1;\nambient scalar Head extends Tail;\nambient scalar Tail extends Head;\n",
                    &[
                        spans(BASE, 2, 18, 1),
                        spans(BASE, 3, 18, 1),
                        spans(BASE, 6, 19, 2),
                        spans(BASE, 8, 29, 4),
                    ],
                );
            },
        );
        t.case(
            "継承の循環: 循環に入るだけの scalar が、循環の前にあっても、後ろにあっても、診断は、循環を閉じる宣言一つ",
            || {
                assert_diagnostics(
                    "scalar In extends L1;\nscalar L1 extends L2;\nscalar L2 extends L1;\nscalar After extends In;\n",
                    &[spans(BASE, 3, 19, 2)],
                );
                assert_diagnostics(
                    "scalar L2 extends L1;\nscalar L1 extends L2;\nscalar In extends L1;\n",
                    &[spans(BASE, 2, 19, 2)],
                );
            },
        );
        t.case(
            "継承の循環: 名前空間をまたぐ循環は、名前空間の並び（グローバルが先）の順に辿る",
            || {
                assert_diagnostics(
                    "namespace a { scalar X extends Y; }\nscalar Y extends a.X;\n",
                    &[spans(BASE, 1, 32, 1)],
                );
            },
        );
        t.case(
            "継承の循環: ファイルをまたいでも、名前空間の並び（グローバルが先）の順に辿る。診断の並びは、ファイルの順",
            || {
                let got = parse_with(
                    &[
                        (PATH, "namespace a { scalar X extends Y; scalar L extends string[]; }\n"),
                        ("spec/b.hozo", "\nscalar Y extends a.X;\n\nscalar K extends int?;\n"),
                    ],
                    &[],
                );
                let found: Vec<(Option<&str>, i64, i64)> = got
                    .iter()
                    .map(|d| {
                        assert_eq!(d.code, BASE);
                        let start = &d.range.as_ref().expect("a range").start;
                        (d.file.as_deref(), start.line, start.col)
                    })
                    .collect();
                assert_eq!(
                    found,
                    [
                        (Some(PATH), 1, 32),
                        (Some(PATH), 1, 52),
                        (Some("spec/b.hozo"), 4, 18),
                    ]
                );
            },
        );
        t.case(
            "継承の循環: 名前だけでない `extends` の先は、辿らない",
            || {
                assert_diagnostics(
                    "scalar A extends B;\nscalar B extends C[];\nscalar C extends A;\n",
                    &[spans(BASE, 2, 18, 1)],
                );
            },
        );
        t.case(
            "`ambient` と、そうでない scalar の循環: 診断は、宣言一つにつき、一つ",
            || {
                assert_diagnostics(
                    "scalar A extends B;\nambient scalar B extends A;\n",
                    &[spans(BASE, 1, 18, 1), spans(BASE, 2, 26, 1)],
                );
            },
        );
        t.case(
            "名前だけを書いた `extends` の先が、代わりに写るなら、診断にしない",
            || {
                let content = "model M { id: string; }\nexception B(;\nscalar P extends Nope;\nscalar Q extends P;\nscalar R extends M;\nscalar S extends B;\nambient scalar T extends Nope;\n";
                let got = parse_with(&[(PATH, content)], &[]);
                assert_eq!(codes(&got), [SYN, MISSING, MISSING, REJECTED]);
            },
        );
        t.case(
            "同じ名前の宣言の、後ろのものは、名前の指す先にならない: 自分の名前を書いても、循環でない",
            || {
                let got = parse_with(&[(PATH, "scalar D extends string;\nscalar D extends D;\n")], &[]);
                assert_eq!(codes(&got), [DUP]);
            },
        );
        t.case(
            "語彙のファイルの scalar も、見る。ファイルは、宣言を書いたファイル",
            || {
                let got = parse_with(
                    &[(PATH, "scalar S extends http.V;\n")],
                    &[(
                        HTTP,
                        "namespace http {\n  scalar V extends string[];\n  ambient scalar W;\n}\n",
                    )],
                );
                assert_eq!(got.len(), 1, "{got:?}");
                assert_eq!(got[0].code, BASE);
                assert_eq!(got[0].file.as_deref(), Some(HTTP));
                assert_eq!(
                    got[0].range.as_ref().map(|r| (r.start.line, r.start.col)),
                    Some((2, 20))
                );
            },
        );
        t.case(
            "診断の並びは、名前の誤りの後ろ。その中は、op `trees` と同じ順（ファイルの直下が先）",
            || {
                let got = parse_with(
                    &[(PATH, "namespace a { scalar X extends string[]; }\nscalar Y extends int?;\nmodel M { n: Nope; }\n")],
                    &[],
                );
                assert_eq!(codes(&got), [MISSING, BASE, BASE]);
                assert_eq!(got[1].range.as_ref().map(|r| r.start.line), Some(2));
                assert_eq!(got[2].range.as_ref().map(|r| r.start.line), Some(1));
            },
        );
        t.case(
            "診断は、重さが error で、メッセージを持つ",
            || {
                let got = parse_with(&[(PATH, "scalar L extends string[];\n")], &[]);
                assert_eq!(got.len(), 1, "{got:?}");
                assert_eq!(got[0].severity, Severity::Error);
                assert_eq!(got[0].code, BASE);
                assert_eq!(got[0].file.as_deref(), Some(PATH));
                assert!(!got[0].message.is_empty());
            },
        );
    }

    fn analyzer_req30(&self, t: &mut Suite) {
        t.case(
            "`override` に付けたデコレータの適用は、元のフィールドの `decorators` の後ろに足す。`override` しないフィールドの `decorators` は、元のまま",
            || {
                let content = "namespace a {\n  decorator one(n: int) for field;\n  @hint\n  decorator two(n: string) for field;\n  model M {\n    @one(1) f: string;\n    @one(2) g: string;\n  }\n  model N extends M {\n    /** @a.two 3 */\n    @two(\"4\") override g: string;\n  }\n}\n";
                let got = clean_ir(content);
                let fields: Vec<(&str, Vec<String>)> = models(&got, "a")[1]
                    .fields
                    .iter()
                    .map(|field| (field.name.as_str(), bound(&field.decorators)))
                    .collect();
                assert_eq!(
                    fields,
                    [
                        ("f", vec!["a.one(n: 1)".to_string()]),
                        (
                            "g",
                            vec![
                                "a.one(n: 2)".to_string(),
                                "a.two(n: \"3\")".to_string(),
                                "a.two(n: \"4\")".to_string(),
                            ]
                        ),
                    ]
                );
                assert_eq!(
                    models(&got, "a")[1].fields[1].decorators[2].span,
                    span_of(PATH, content, "@two(\"4\")")
                );
            },
        );
        t.case(
            "フィールドだけの model: `name`、`span`、`exported`、`fields`。`index`、`extends`、`project`、`synthesizedFrom` は、持たない",
            || {
                let content = "decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\nnamespace a {\n  /** 説明 */\n  @tag()\n  export model M {\n    /** 説明 */\n    @tag() id: string;\n    name: Nope?;\n  }\n}\n";
                let got = ir(content);
                assert_eq!(
                    models(&got, "a"),
                    [&Model {
                        name: "a.M".to_string(),
                        description: Some(prose("説明", "説明")),
                        decorators: vec![tagged("tag", content, "@tag()\n  export model M")],
                        span: span_of(PATH, content, "@tag()\n  export model M {\n    /** 説明 */\n    @tag() id: string;\n    name: Nope?;\n  }"),
                        project: None,
                        exported: true,
                        fields: vec![
                            Field { description: Some(prose("説明", "説明")), decorators: vec![tagged("tag", content, "@tag() id: string;")], ..field("id", core_type(CoreName::String), span_of(PATH, content, "@tag() id: string;")) },
                            field("name", optional_type(ref_type(MISSING_TYPE)), span_of(PATH, content, "name: Nope?;")),
                        ],
                        index: None,
                        extends: None,
                        synthesized_from: None,
                    }]
                );
            },
        );
        t.case(
            "`span` は、`model` からも、`export` からも始まる。`exported` は、`export` を書いたか",
            || {
                let content = "/** 説明 */\nmodel M { }\n";
                let got = ir(content);
                assert_eq!(
                    models(&got, "")[0].span,
                    span_of(PATH, content, "model M { }")
                );
                assert!(!models(&got, "")[0].exported);
                let content = "/** 説明 */\nexport model N { }\n";
                let got = ir(content);
                assert_eq!(
                    models(&got, "")[0].span,
                    span_of(PATH, content, "export model N { }")
                );
                assert!(models(&got, "")[0].exported);
            },
        );
        t.case(
            "インデックスを書いた model: `index` を持ち、`fields` は、空。`span` は、`[` から `;` まで",
            || {
                let content = "scalar Key extends string;\nmodel M {\n  [name: Key]: Nope[];\n}\n";
                let got = ir(content);
                let found = models(&got, "")[0];
                assert!(found.fields.is_empty());
                assert_eq!(
                    found.index,
                    Some(ModelIndex {
                        name: "name".to_string(),
                        key: ref_type("Key"),
                        value: array_type(ref_type(MISSING_TYPE)),
                        span: span_of(PATH, content, "[name: Key]: Nope[];"),
                    })
                );
            },
        );
        t.case(
            "継承した model: 元の `fields` を写し、本体のフィールドを、後ろに足す。`extends.base` は、元の model の `name`",
            || {
                let content = "namespace a {\n  model B { id: string; name: int; }\n}\nmodel D extends a.B { extra: boolean; }\nmodel E extends D { more: float; }\n";
                let got = ir(content);
                let found = models(&got, "");
                assert_eq!(
                    found[0].fields,
                    [
                        field("id", core_type(CoreName::String), span_of(PATH, content, "id: string;")),
                        field("name", core_type(CoreName::Int), span_of(PATH, content, "name: int;")),
                        field("extra", core_type(CoreName::Boolean), span_of(PATH, content, "extra: boolean;")),
                    ]
                );
                assert_eq!(found[0].extends, Some(extends("a.B", &[], &[])));
                assert_eq!(field_names(found[1]), ["id", "name", "extra", "more"]);
                assert_eq!(found[1].extends, Some(extends("D", &[], &[])));
            },
        );
        t.case(
            "元の model が、後ろに書いてあっても、別のファイルでも、語彙でも、受け継ぐ",
            || {
                let got = analyzed(
                    &[
                        (
                            PATH,
                            "model D extends B { d: int; }\nmodel B extends other.C { b: int; }\n",
                        ),
                        (
                            "spec/b.hozo",
                            "namespace other { model C extends http.V { c: int; } }\n",
                        ),
                    ],
                    &[(HTTP, "namespace http { model V { v: int; } }\n")],
                );
                assert_eq!(got.diagnostics, []);
                assert_eq!(
                    field_names(models(&got.program, "")[0]),
                    ["v", "c", "b", "d"]
                );
            },
        );
        t.case(
            "`override f: never` は、`f` を除き、`removed` に入れる",
            || {
                let got = ir("model B { id: string; hash: string; salt: string; }\nmodel D extends B { override salt: never; x: int; override id: never; }\n");
                let found = models(&got, "")[1];
                assert_eq!(field_names(found), ["hash", "x"]);
                assert_eq!(found.extends, Some(extends("B", &["salt", "id"], &[])));
            },
        );
        t.case(
            "ほかの `override` は、`span` を替え、型を書いていれば、`type` も、説明のコメントを付けていれば、`description` も替え、`overridden` に入れる。並びの場所は、元のまま",
            || {
                let content = "decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\nscalar Email extends string;\nmodel B { id: string; email: string; name: string; }\nmodel D extends B {\n  /** 説明 */\n  override name: Email;\n  @tag() override id;\n}\n";
                let got = ir(content);
                let found = models(&got, "")[1];
                assert_eq!(
                    found.fields,
                    [
                        Field { decorators: vec![tagged("tag", content, "@tag() override id;")], ..field("id", core_type(CoreName::String), span_of(PATH, content, "@tag() override id;")) },
                        field("email", core_type(CoreName::String), span_of(PATH, content, "email: string;")),
                        Field { description: Some(prose("説明", "説明")), ..field("name", ref_type("Email"), span_of(PATH, content, "override name: Email;")) },
                    ]
                );
                assert_eq!(found.extends, Some(extends("B", &[], &["name", "id"])));
            },
        );
        t.case(
            "元の model がなくしたフィールドは、受け継がない。同じ名前のフィールドを、足せる",
            || {
                let got = analyzed(
                    &[(PATH, "model B { id: string; hash: string; }\nmodel Q extends B { override hash: never; }\nmodel R extends Q { hash: int; }\n")],
                    &[],
                );
                assert_eq!(got.diagnostics, []);
                let found = models(&got.program, "")[2];
                assert_eq!(
                    found.fields.iter().map(|f| (f.name.as_str(), &f.type_)).collect::<Vec<_>>(),
                    [("id", &core_type(CoreName::String)), ("hash", &core_type(CoreName::Int))]
                );
            },
        );
        t.case(
            "並びにない名前の `override` と、同じ名前への二度目からの `override` は、当てない",
            || {
                let got = ir("model B { id: string; hash: string; }\nmodel D extends B {\n  x: int;\n  override nope: never;\n  override x: never;\n  override id: int;\n  override id: never;\n  override hash: never;\n  override hash: int;\n}\n");
                let found = models(&got, "")[1];
                assert_eq!(
                    found.fields.iter().map(|f| (f.name.as_str(), &f.type_)).collect::<Vec<_>>(),
                    [("id", &core_type(CoreName::Int)), ("x", &core_type(CoreName::Int))]
                );
                assert_eq!(found.extends, Some(extends("B", &["hash"], &["id"])));
            },
        );
        t.case(
            "元の model の `fields` にある名前のフィールドは、足さない。同じ本体でなくした名前でも、足さない",
            || {
                let got = ir("model B { id: string; hash: string; }\nmodel D extends B { id: int; override hash: never; hash: int; x: int; }\n");
                let found = models(&got, "")[1];
                assert_eq!(
                    found.fields.iter().map(|f| (f.name.as_str(), &f.type_)).collect::<Vec<_>>(),
                    [("id", &core_type(CoreName::String)), ("x", &core_type(CoreName::Int))]
                );
            },
        );
        t.case(
            "`extends` の先が、model を一つ指さない名前: `base` は `$missing:model`。本体のフィールドだけを並べ、`override` は、関わらない",
            || {
                let content = "scalar S extends string;\nexception B(;\nnamespace n { }\nmodel A extends Nope { a: int; override y: never; }\nmodel C extends S { c: int; }\nmodel D extends B { d: int; }\nmodel E extends n { e: int; }\n";
                let got = analyzed(&[(PATH, content)], &[]);
                assert_eq!(codes(&got.diagnostics), [SYN, MISSING, REJECTED]);
                for (found, name) in models(&got.program, "").into_iter().zip(["a", "c", "d", "e"]) {
                    assert_eq!(found.extends, Some(extends("$missing:model", &[], &[])));
                    assert_eq!(field_names(found), [name]);
                }
            },
        );
        t.case(
            "継承が循環する model と、インデックスを書いた model を元にした model: `base` は、元の `name`。本体のフィールドだけを並べ、`override` は、関わらない。`extends` を書かない model も、同じ",
            || {
                let got = ir("model S extends T { s: int; override t: never; }\nmodel T extends S { t: int; }\nmodel Tail extends S { tail: int; }\nmodel Attrs { [k: string]: int; }\nmodel More extends Attrs { more: int; override k: never; }\nmodel Plain { id: string; override id: never; }\n");
                let found = models(&got, "");
                assert_eq!(field_names(found[0]), ["s"]);
                assert_eq!(found[0].extends, Some(extends("T", &[], &[])));
                assert_eq!(field_names(found[1]), ["t"]);
                assert_eq!(field_names(found[2]), ["s", "tail"]);
                assert_eq!(field_names(found[4]), ["more"]);
                assert_eq!(found[4].extends, Some(extends("Attrs", &[], &[])));
                assert_eq!(field_names(found[5]), ["id"]);
                assert_eq!(found[5].extends, None);
            },
        );
        t.case(
            "同じ名前の model の、後ろのものは、名前の指す先にならない",
            || {
                let got = ir("model B { first: int; }\nmodel B { second: int; }\nmodel D extends B { d: int; }\n");
                assert_eq!(field_names(models(&got, "")[2]), ["first", "d"]);
            },
        );
    }

    fn analyzer_req31(&self, t: &mut Suite) {
        t.case(
            "`extends` を辿ると、自分に戻る model: 循環の中の model それぞれが、TYPE_REQ10。位置は、`extends` の先の名前",
            || {
                assert_diagnostics(
                    "namespace a {\n  model S extends T { }\n  model T extends a.S { }\n  model Self extends Self { }\n  model C1 extends C2 { }\n  model C2 extends C3 { }\n  model C3 extends C1 { }\n}\n",
                    &[
                        spans(INHERIT, 2, 19, 1),
                        spans(INHERIT, 3, 19, 3),
                        spans(INHERIT, 4, 22, 4),
                        spans(INHERIT, 5, 20, 2),
                        spans(INHERIT, 6, 20, 2),
                        spans(INHERIT, 7, 20, 2),
                    ],
                );
            },
        );
        t.case(
            "循環の中の model を元にした、循環の外の model は、誤りでない。循環の中の model の `override` は、診断にしない",
            || {
                assert_diagnostics(
                    "model S extends T { override id: never; }\nmodel T extends S { override id: never; }\nmodel Tail extends S { extra: string; }\nmodel Tail2 extends Tail { override extra: never; }\n",
                    &[spans(INHERIT, 1, 17, 1), spans(INHERIT, 2, 17, 1)],
                );
            },
        );
        t.case(
            "`extends` の先が、インデックスを書いた model: 位置は、`extends` の先の名前。その model の `override` は、診断にしない",
            || {
                assert_diagnostics(
                    "model Attrs { [name: string]: string; }\nmodel More extends Attrs { extra: string; override name: never; }\n",
                    &[spans(INHERIT, 2, 20, 5)],
                );
            },
        );
        t.case(
            "`extends` を書かない model の `override`: 位置は、`override` したフィールドの名前",
            || {
                assert_diagnostics(
                    "decorator mark for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\nmodel Plain {\n  id: string;\n  @mark() override id;\n  override nope: never;\n}\n",
                    &[spans(INHERIT, 4, 20, 2), spans(INHERIT, 5, 12, 4)],
                );
            },
        );
        t.case(
            "union のアームに、その場で書いた model の `override`",
            || {
                assert_diagnostics(
                    "union U {\n  Arm: {\n    x: string;\n    override x: never;\n  };\n  Other: { override y: string; };\n  Plain: string;\n}\n",
                    &[spans(INHERIT, 4, 14, 1), spans(INHERIT, 6, 21, 1)],
                );
            },
        );
        t.case(
            "元の model の `fields` にない名前の `override`: 元がなくしたフィールド、本体で足したフィールドを含む",
            || {
                assert_diagnostics(
                    "model User { id: string; hash: string; }\nmodel P extends User { override nope: never; }\nmodel Q extends User { override hash: never; }\nmodel R extends Q { override hash: never; }\nmodel S extends User {\n  extra: string;\n  override extra: never;\n}\n",
                    &[
                        spans(INHERIT, 2, 33, 4),
                        spans(INHERIT, 4, 30, 4),
                        spans(INHERIT, 7, 12, 5),
                    ],
                );
            },
        );
        t.case(
            "元の model の `fields` にある名前の `override` は、TYPE_REQ10 でない: 受け継いだフィールド、二度目の `override`（TYPE_REQ15）を含む",
            || {
                assert_diagnostics(
                    "model User { id: string; hash: string; }\nmodel Q extends User { override hash: never; extra: int; }\nmodel R extends Q { override id: never; override extra: never; override id: never; }\nmodel Admin extends User { }\n",
                    &[spans(SHAPE, 3, 73, 2)],
                );
            },
        );
        t.case(
            "`extends` の先が、代わりに写る model の `override` は、診断にしない",
            || {
                let got = parse_with(
                    &[(PATH, "scalar S extends string;\nmodel A extends Nope { override y: never; }\nmodel C extends S { override y: never; }\n")],
                    &[],
                );
                assert_eq!(codes(&got), [MISSING, REJECTED]);
            },
        );
        t.case(
            "語彙のファイルの model も、見る。診断の並びは、scalar の元の診断の後ろで、ファイルの順と、宣言の順",
            || {
                let got = parse_with(
                    &[
                        (PATH, "namespace a { model X { override x: never; } }\nmodel Y { override y: never; }\nmodel W { override w: never; }\nunion U { Arm: { override u: never; }; }\nscalar L extends string[];\n"),
                        ("spec/b.hozo", "model Z extends Z { }\n"),
                    ],
                    &[(HTTP, "namespace http { model V { override v: never; } }\n")],
                );
                let found: Vec<(&str, Option<&str>, i64)> = got
                    .iter()
                    .map(|d| (d.code.as_str(), d.file.as_deref(), d.range.as_ref().expect("a range").start.line))
                    .collect();
                assert_eq!(
                    found,
                    [
                        (BASE, Some(PATH), 5),
                        (INHERIT, Some(PATH), 2),
                        (INHERIT, Some(PATH), 3),
                        (INHERIT, Some(PATH), 4),
                        (INHERIT, Some(PATH), 1),
                        (INHERIT, Some("spec/b.hozo"), 1),
                        (INHERIT, Some(HTTP), 1),
                    ]
                );
            },
        );
        t.case(
            "診断は、重さが error で、メッセージを持つ",
            || {
                let got = parse_with(&[(PATH, "model M { override x: never; }\n")], &[]);
                assert_eq!(got.len(), 1, "{got:?}");
                assert_eq!(got[0].severity, Severity::Error);
                assert_eq!(got[0].code, INHERIT);
                assert!(!got[0].message.is_empty());
            },
        );
    }

    fn analyzer_req32(&self, t: &mut Suite) {
        t.case(
            "キーの型が、`string` か、元を辿ると `string` に着く scalar なら、誤りでない",
            || {
                assert_diagnostics(
                    "scalar Key extends string;\nscalar Sub extends Key;\nnamespace n { scalar Far extends Sub; }\nmodel A { [k: string]: int; }\nmodel B { [k: Key]: int?; }\nmodel C { [k: n.Far]: int; }\n",
                    &[],
                );
            },
        );
        t.case(
            "`string` でない核の型、`string` に着かない scalar、scalar でない宣言、名前だけでない型の式は、TYPE_REQ11。位置は、キーの型の式の、最初の字句",
            || {
                assert_diagnostics(
                    "scalar Num extends int;\nscalar Sub extends Num;\nambient scalar Amb;\nmodel M { id: string; }\nmodel A { [k: int]: int; }\nmodel B { [k: Sub]: int; }\nmodel C { [k: Amb]: int; }\nmodel D { [k: M]: int; }\nmodel E { [k: string?]: int; }\nmodel F { [k: list<string>]: int; }\nmodel G { [k: \"a\"]: int; }\n",
                    &[
                        spans(KEY, 5, 15, 3),
                        spans(KEY, 6, 15, 3),
                        spans(KEY, 7, 15, 3),
                        spans(KEY, 8, 15, 1),
                        spans(KEY, 9, 15, 6),
                        spans(KEY, 10, 15, 4),
                        spans(KEY, 11, 15, 3),
                    ],
                );
            },
        );
        t.case(
            "辿った先が、循環か、名前だけでない型の式か、`ambient` の scalar なら、TYPE_REQ11",
            || {
                let got = parse_with(
                    &[(PATH, "scalar X1 extends X2;\nscalar X2 extends X1;\nscalar Y extends string[];\nscalar Y2 extends Y;\nambient scalar Amb extends string;\nmodel A { [k: X1]: int; }\nmodel B { [k: Y2]: int; }\nmodel C { [k: Amb]: int; }\n")],
                    &[],
                );
                assert_eq!(codes(&got), [BASE, BASE, BASE, KEY, KEY, KEY]);
            },
        );
        t.case(
            "キーの型か、辿った先が、代わりに写る名前なら、診断にしない",
            || {
                let got = parse_with(
                    &[(PATH, "scalar Z extends Nope;\nscalar Z2 extends Z;\nmodel A { [k: Gone]: int; }\nmodel B { [k: Z2]: int; }\n")],
                    &[],
                );
                assert_eq!(codes(&got), [MISSING, MISSING]);
            },
        );
        t.case(
            "語彙のファイルの model も、見る。診断の並びは、model の継承の診断の後ろ",
            || {
                let got = parse_with(
                    &[(
                        PATH,
                        "model A { [k: int]: int; }\nmodel B { override x: never; }\n",
                    )],
                    &[(HTTP, "namespace http { model V { [k: int]: int; } }\n")],
                );
                let found: Vec<(&str, Option<&str>)> = got
                    .iter()
                    .map(|d| (d.code.as_str(), d.file.as_deref()))
                    .collect();
                assert_eq!(
                    found,
                    [(INHERIT, Some(PATH)), (KEY, Some(PATH)), (KEY, Some(HTTP))]
                );
                assert_eq!(got[1].severity, Severity::Error);
                assert!(!got[1].message.is_empty());
            },
        );
    }

    fn analyzer_req33(&self, t: &mut Suite) {
        t.case(
            "元の model の `fields` にある名前のフィールド: 位置は、フィールドの名前。元が受け継いだフィールドも、元のフィールド",
            || {
                assert_diagnostics(
                    "model User { id: string; name: string; hash: string; }\nmodel P extends User {\n  hash: string;\n}\nmodel Q extends User {\n  name: int;\n  extra: string;\n}\nmodel R extends Q {\n  id: string;\n  extra: string;\n}\n",
                    &[
                        spans(ADDED, 3, 3, 4),
                        spans(ADDED, 6, 3, 4),
                        spans(ADDED, 10, 3, 2),
                        spans(ADDED, 11, 3, 5),
                    ],
                );
            },
        );
        t.case("同じ本体の `override` でなくした名前でも、誤り", || {
            assert_diagnostics(
                "model User { id: string; hash: string; }\nmodel S extends User {\n  override hash: never;\n  hash: int;\n}\n",
                &[spans(ADDED, 4, 3, 4)],
            );
        });
        t.case(
            "元の model がなくしたフィールドと同じ名前、元にない名前は、誤りでない",
            || {
                assert_diagnostics(
                    "model User { id: string; hash: string; }\nmodel Q extends User { override hash: never; }\nmodel Again extends Q { hash: int; other: int; }\n",
                    &[],
                );
            },
        );
        t.case(
            "受け継ぐフィールドと、畳んだ名前の同じフィールド: RES_REQ12。位置は、フィールドの名前。元が受け継いだフィールドと、元が足したフィールドも、受け継ぐ。フィールド一つに、一つ",
            || {
                assert_eq!(
                    marked("model Base { createdAt: string; id: string; }\nmodel D extends Base {\n  created_at: string;\n  ID: int;\n  other: int;\n}\nmodel Root { rootKey: int; }\nmodel Mid extends Root { }\nmodel Leaf extends Mid {\n  root_key: int;\n}\nmodel E extends D {\n  CREATEDAT: string;\n  Other: int;\n}\n"),
                    marks(&[("RES_REQ12", "created_at"), ("RES_REQ12", "ID"), ("RES_REQ12", "root_key"), ("RES_REQ12", "CREATEDAT"), ("RES_REQ12", "Other")]),
                );
            },
        );
        t.case(
            "同じ本体の `override … : never` でなくした名前とは、重ならない。型を変えた `override` の名前とは、重なる。元の model がなくした名前とも、重ならない",
            || {
                assert_eq!(
                    marked("model Base { createdAt: string; id: string; hash: string; tag: int; }\nmodel D extends Base {\n  override createdAt: never;\n  override tag: never;\n  created_at: string;\n  @x override id: string;\n  Id: int;\n}\nmodel E extends D { CreatedAt: int; HASH: int; TAG: int; }\ndecorator x() for field;\n"),
                    marks(&[("RES_REQ12", "Id"), ("RES_REQ12", "CreatedAt"), ("RES_REQ12", "HASH")]),
                );
            },
        );
        t.case(
            "元の model の `fields` にある名前は、TYPE_REQ13 だけ。同じ本体のフィールドどうしの重なり（ANALYZER_REQ20）とは、別に出る",
            || {
                assert_eq!(
                    marked("model Base { id: string; name: string; }\nmodel D extends Base {\n  id: int;\n  Name: int;\n  NAME: int;\n}\n"),
                    marks(&[("RES_REQ12", "NAME"), ("TYPE_REQ13", "id"), ("RES_REQ12", "Name"), ("RES_REQ12", "NAME")]),
                );
            },
        );
        t.case(
            "元のフィールドを受け継がない model のフィールドは、診断にしない",
            || {
                let got = parse_with(
                    &[(PATH, "model S extends T { id: int; }\nmodel T extends S { id: int; }\nmodel Attrs { [k: string]: int; }\nmodel More extends Attrs { k: int; }\nmodel A extends Nope { id: int; }\n")],
                    &[],
                );
                assert_eq!(codes(&got), [MISSING, INHERIT, INHERIT, INHERIT]);
            },
        );
        t.case(
            "語彙のファイルの model も、見る。診断の並びは、インデックスのキーの診断の後ろ",
            || {
                let got = parse_with(
                    &[(PATH, "model B { id: int; }\nmodel D extends B { id: int; }\nmodel K { [k: int]: int; }\n")],
                    &[(HTTP, "namespace http { model V { v: int; } model W extends V { v: int; } }\n")],
                );
                let found: Vec<(&str, Option<&str>)> =
                    got.iter().map(|d| (d.code.as_str(), d.file.as_deref())).collect();
                assert_eq!(found, [(KEY, Some(PATH)), (ADDED, Some(PATH)), (ADDED, Some(HTTP))]);
                assert_eq!(got[1].severity, Severity::Error);
                assert!(!got[1].message.is_empty());
            },
        );
    }

    fn analyzer_req34(&self, t: &mut Suite) {
        t.case(
            "アームを持つ union: `name`、`span`、`exported`、`variant`、`arms`。`members` は、空で、`project` は、持たない。その場で書いた model は、union のすぐ後ろ",
            || {
                let union = "@tag()\n  export union Page {\n    /** 説明 */\n    Ready: M;\n    Empty: { x: M; override y: never; };\n    Many: Nope[];\n  }";
                let content = format!("decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\nnamespace a {{\n  model M {{ id: string; }}\n  /** 説明 */\n  {union}\n}}\n");
                let got = ir(&content);
                let space = got.namespaces.iter().find(|space| space.name == "a").expect("namespace a");
                assert_eq!(
                    space.decls[1..],
                    [
                        Decl::Union(Union {
                            name: "a.Page".to_string(),
                            description: Some(prose("説明", "説明")),
                            decorators: vec![tagged("tag", &content, union)],
                            span: span_of(PATH, &content, union),
                            project: None,
                            exported: true,
                            variant: UnionVariant::Arms,
                            arms: vec![
                                UnionArm { description: Some(prose("説明", "説明")), ..arm("Ready", ref_type("a.M"), span_of(PATH, &content, "Ready: M;")) },
                                arm("Empty", ref_type("a.Page.Empty"), span_of(PATH, &content, "Empty: { x: M; override y: never; };")),
                                arm("Many", array_type(ref_type(MISSING_TYPE)), span_of(PATH, &content, "Many: Nope[];")),
                            ],
                            members: vec![],
                        }),
                        Decl::Model(Model {
                            name: "a.Page.Empty".to_string(),
                            description: None,
                            decorators: vec![],
                            span: span_of(PATH, &content, "{ x: M; override y: never; }"),
                            project: None,
                            exported: false,
                            fields: vec![field("x", ref_type("a.M"), span_of(PATH, &content, "x: M;"))],
                            index: None,
                            extends: None,
                            synthesized_from: Some("a.Page".to_string()),
                        }),
                    ]
                );
            },
        );
        t.case(
            "`span` は、`union` からも、`export` からも始まる。`exported` は、`export` を書いたか",
            || {
                let content = "/** 説明 */\nunion U { A: string; }\n";
                let got = ir(content);
                assert_eq!(
                    unions(&got, "")[0].span,
                    span_of(PATH, content, "union U { A: string; }")
                );
                assert!(!unions(&got, "")[0].exported);
                let content = "/** 説明 */\nexport union U { A: string; }\n";
                let got = ir(content);
                assert_eq!(
                    unions(&got, "")[0].span,
                    span_of(PATH, content, "export union U { A: string; }")
                );
                assert!(unions(&got, "")[0].exported);
            },
        );
        t.case("語彙のファイルの union は、入る", || {
            let got = analyzed(
                &[(PATH, "union U { A: string; }\n")],
                &[(HTTP, "namespace http { union V { A: string; } }\n")],
            );
            assert_eq!(got.diagnostics, []);
            assert_eq!(decl_names(&got.program, ""), ["U"]);
            assert_eq!(decl_names(&got.program, "http"), ["http.V"]);
        });
        t.case(
            "名前だけのメンバーが混ざった union: `arms` は、型を持つメンバーだけ。`members` は、空",
            || {
                let got = ir("exception E;\nunion Mixed { Ready: string; E; Other: int; }\n");
                let found = unions(&got, "")[0];
                let names: Vec<&str> = found.arms.iter().map(|arm| arm.name.as_str()).collect();
                assert_eq!(names, ["Ready", "Other"]);
                assert!(found.members.is_empty());
            },
        );
        t.case(
            "その場で書いた model は、union のすぐ後ろに、アームの順に入る。同じ名前のアームは、どちらも入る",
            || {
                let got = ir("union U { A: { a: int; }; B: string; C: { c: int; }; A: { again: int; }; }\nmodel Next { }\n");
                assert_eq!(decl_names(&got, ""), ["U", "U.A", "U.C", "U.A", "Next"]);
                let names: Vec<&str> = unions(&got, "")[0].arms.iter().map(|arm| arm.name.as_str()).collect();
                assert_eq!(names, ["A", "B", "C", "A"]);
                let found = models(&got, "");
                assert_eq!(field_names(found[0]), ["a"]);
                assert_eq!(field_names(found[2]), ["again"]);
            },
        );
    }

    fn analyzer_req35(&self, t: &mut Suite) {
        t.case(
            "同じ名前のアームが、前にあるアーム: 位置は、そのアームの名前。後ろのアームそれぞれが、診断",
            || {
                assert_diagnostics(
                    "union Dup {\n  Ready: string;\n  Ready: int;\n  Other: int;\n  Ready: { x: int; };\n}\n",
                    &[spans(MEMBER, 3, 3, 5), spans(MEMBER, 5, 3, 5)],
                );
            },
        );
        t.case(
            "アームと、名前だけのメンバーが、混ざる union: 位置は、union の名前。名前だけのメンバーが、自分を指しても、循環にしない",
            || {
                assert_diagnostics(
                    "exception E;\nunion Mixed {\n  Ready: string;\n  E;\n  Mixed;\n}\n",
                    &[spans(MEMBER, 2, 7, 5)],
                );
            },
        );
        t.case(
            "名前だけの union の、メンバーを辿った先に、例外と効果の、両方がある: 位置は、union の名前",
            || {
                assert_diagnostics(
                    "model M { id: string; }\nexception E;\nstate s: list<M>;\neffect fn e(): effects s.post;\nunion Mix { E; e; }\nunion ExcOnly { E; }\nunion Deep { ExcOnly; e; }\nunion Fine { ExcOnly; E; }\nunion Effs { e; e; }\nunion Empty { }\n",
                    &[spans(MEMBER, 5, 7, 3), spans(MEMBER, 7, 7, 4)],
                );
            },
        );
        t.case(
            "メンバーを辿ると、自分に戻るメンバー: 循環の中の union それぞれが、診断。位置は、そのメンバーの名前。循環の外の union は、誤りでない",
            || {
                assert_diagnostics(
                    "exception E;\nunion A { B; E; }\nunion B { A; }\nunion Self { Self; }\nunion Out { A; }\nnamespace n {\n  union C1 { C2; }\n  union C2 { n.C3; }\n  union C3 { C1; E; }\n}\n",
                    &[
                        spans(MEMBER, 2, 11, 1),
                        spans(MEMBER, 3, 11, 1),
                        spans(MEMBER, 4, 14, 4),
                        spans(MEMBER, 7, 14, 2),
                        spans(MEMBER, 8, 14, 4),
                        spans(MEMBER, 9, 14, 2),
                    ],
                );
            },
        );
        t.case(
            "循環を辿っても、例外と効果は、数える",
            || {
                assert_diagnostics(
                    "model M { id: string; }\nexception E;\nstate s: list<M>;\neffect fn e(): effects s.post;\nunion A { B; E; }\nunion B { A; e; }\nunion Out { A; }\n",
                    &[
                        spans(MEMBER, 5, 7, 1),
                        spans(MEMBER, 5, 11, 1),
                        spans(MEMBER, 6, 7, 1),
                        spans(MEMBER, 6, 11, 1),
                        spans(MEMBER, 7, 7, 3),
                    ],
                );
            },
        );
        t.case(
            "一つの union の中は、アームの名前、union の名前、メンバーの名前の順",
            || {
                let got = parse_with(
                    &[(PATH, "model M { id: string; }\nexception E;\nstate s: list<M>;\neffect fn e(): effects s.post;\nunion U { A: string; E; A: int; }\nunion\n  Loop { Loop; E; e; }\n")],
                    &[],
                );
                let found: Vec<(i64, i64)> = got
                    .iter()
                    .map(|d| {
                        let start = &d.range.as_ref().expect("a range").start;
                        (start.line, start.col)
                    })
                    .collect();
                assert_eq!(codes(&got), [MEMBER, MEMBER, MEMBER, MEMBER]);
                assert_eq!(found, [(5, 25), (5, 7), (7, 3), (7, 10)]);
            },
        );
        t.case(
            "同じ名前の宣言が、いくつもあれば、メンバーが指すのは、先頭に書いたもの",
            || {
                let got = parse_with(
                    &[(PATH, "model M { id: string; }\nexception E;\nstate s: list<M>;\neffect fn e(): effects s.post;\nunion U { E; }\nunion U { e; }\nunion V { U; e; }\nunion W { U; E; }\n")],
                    &[],
                );
                assert_eq!(codes(&got), [DUP, MEMBER]);
                assert_eq!(got[1].range.as_ref().expect("a range").start.line, 7);
            },
        );
        t.case(
            "指す宣言が決まらないメンバーと、例外でも、効果でも、名前だけの union でもない宣言を指すメンバーは、辿らず、例外にも、効果にも、数えない",
            || {
                let got = parse_with(
                    &[(PATH, "model M { id: string; }\nexception E;\nstate s: list<M>;\neffect fn e(): effects s.post;\nunion Arms { A: string; }\nunion Gone { Nope; e; }\nunion Rejected { Arms; M; E; }\nunion Both { Nope; E; e; }\nunion Armed { A: string; Back; }\nunion Back { Armed; }\n")],
                    &[],
                );
                assert_eq!(codes(&got), [MISSING, MISSING, REJECTED, REJECTED, REJECTED, MEMBER, MEMBER]);
                let members: Vec<i64> = got
                    .iter()
                    .filter(|d| d.code == MEMBER)
                    .map(|d| d.range.as_ref().expect("a range").start.line)
                    .collect();
                assert_eq!(members, [8, 9]);
            },
        );
        t.case(
            "語彙のファイルの union も、見る。診断の並びは、足したフィールドの診断の後ろで、ファイルの順と、宣言の順",
            || {
                let got = parse_with(
                    &[
                        (PATH, "namespace a { union X { A: string; A: int; } }\nmodel B { id: int; }\nmodel D extends B { id: int; }\nunion U { A: string; A: int; }\nunion L { X: 1; Y: 1; }\n"),
                        ("spec/b.hozo", "union W { A: string; A: int; }\n"),
                    ],
                    &[(HTTP, "namespace http { union V { A: string; A: int; } union K { X: 1; Y: 1; } }\n")],
                );
                let found: Vec<(&str, Option<&str>, i64)> = got
                    .iter()
                    .map(|d| (d.code.as_str(), d.file.as_deref(), d.range.as_ref().expect("a range").start.line))
                    .collect();
                assert_eq!(
                    found,
                    [
                        (ADDED, Some(PATH), 3),
                        (MEMBER, Some(PATH), 4),
                        (MEMBER, Some(PATH), 1),
                        (MEMBER, Some("spec/b.hozo"), 1),
                        (MEMBER, Some(HTTP), 1),
                        (LITERAL, Some(PATH), 5),
                        (LITERAL, Some(HTTP), 1),
                    ]
                );
            },
        );
        t.case(
            "診断は、重さが error で、メッセージを持つ",
            || {
                let got = parse_with(&[(PATH, "union U { A: string; A: int; }\n")], &[]);
                assert_eq!(got.len(), 1, "{got:?}");
                assert_eq!(got[0].severity, Severity::Error);
                assert_eq!(got[0].code, MEMBER);
                assert!(!got[0].message.is_empty());
            },
        );
    }

    fn analyzer_req36(&self, t: &mut Suite) {
        t.case(
            "前のアームと、種類も値も等しいリテラルの型: 位置は、後ろのアームの、型の式の最初の字句。後ろのアームそれぞれが、診断",
            || {
                assert_diagnostics(
                    "union Severity {\n  Error: \"error\";\n  Fatal: \"error\";\n}\nunion Count { Zero: 0; None: 0; Also: 0; }\nunion Flag { On: true; Yes: true; }\nunion Ratio { Half: 0.5; Same: 0.50; }\nunion Gap { A: 1; B: 2; C: 1; }\n",
                    &[
                        spans(LITERAL, 3, 10, 7),
                        spans(LITERAL, 5, 30, 1),
                        spans(LITERAL, 5, 39, 1),
                        spans(LITERAL, 6, 29, 4),
                        spans(LITERAL, 7, 32, 4),
                        spans(LITERAL, 8, 28, 1),
                    ],
                );
            },
        );
        t.case(
            "値か、種類が違えば、誤りでない: 整数の `1` と、小数の `1.0` は、種類が違う。リテラルでない型は、比べない",
            || {
                assert_diagnostics(
                    "model M { id: string; }\nunion Mixed { One: 1; OneAndZero: 1.0; Text: \"1\"; Yes: true; No: false; }\nunion Page { Ready: M; Stale: M; Raw: string; Text: string; }\n",
                    &[],
                );
            },
        );
        t.case(
            "`?` や `[]`、`on` の付いた型の式は、比べない",
            || {
                assert_diagnostics(
                    "classify C of string { X; Y; }\nunion L { A: \"x\"; B: \"x\"?; C: \"x\"?; D: \"x\"[]; E: \"x\"[]; F: \"x\" on C.X; G: \"x\" on C.X; }\n",
                    &[],
                );
            },
        );
        t.case(
            "比べるのは、読んだ値: 書き方が違っても、値が等しければ、誤り",
            || {
                assert_diagnostics(
                    "union E {\n  A: \"a\";\n  B: \"\\u{61}\";\n}\n",
                    &[spans(LITERAL, 3, 6, 8)],
                );
            },
        );
        t.case(
            "名前だけのメンバーが混ざった union のアームも、比べる。別の union のアームとは、比べない",
            || {
                let got = parse_with(
                    &[(PATH, "exception E;\nunion Mixed { A: 1; E; B: 1; }\nunion Other { C: 1; }\n")],
                    &[],
                );
                assert_eq!(codes(&got), [MEMBER, LITERAL]);
            },
        );
        t.case(
            "診断は、重さが error で、メッセージを持つ",
            || {
                let got = parse_with(&[(PATH, "union L { X: 1; Y: 1; }\n")], &[]);
                assert_eq!(got.len(), 1, "{got:?}");
                assert_eq!(got[0].severity, Severity::Error);
                assert_eq!(got[0].code, LITERAL);
                assert!(!got[0].message.is_empty());
            },
        );
    }
    fn analyzer_req37(&self, t: &mut Suite) {
        t.case(
            "元の型から変えられない型: 位置は、型の式の、最初の字句",
            || {
                assert_diagnostics(
                    "scalar Email extends string;\nscalar Token extends string;\nmodel Other { name: string; }\nmodel Profile { nick: string; }\nmodel Wide extends Profile { }\nunion Status { Active: Profile; Pending: Other; }\nmodel User {\n  id: string;\n  email: Email;\n  profile: Profile;\n  nick: string?;\n  tags: string[];\n  status: Status;\n  wide: Wide;\n}\nmodel D extends User {\n  override id: int;\n  override email: Token;\n  override profile: Profile?;\n  override nick: string;\n  override tags: string;\n  override status: Profile;\n  override wide: Profile;\n}\nmodel D2 extends User {\n  override id: Status;\n  override email: string;\n  override profile: Other;\n  override tags: int[];\n  override nick: Email;\n}\n",
                    &[
                        spans(CHANGE, 17, 16, 3),
                        spans(CHANGE, 18, 19, 5),
                        spans(CHANGE, 19, 21, 7),
                        spans(CHANGE, 20, 18, 6),
                        spans(CHANGE, 21, 18, 6),
                        spans(CHANGE, 22, 20, 7),
                        spans(CHANGE, 23, 18, 7),
                        spans(CHANGE, 26, 16, 6),
                        spans(CHANGE, 27, 19, 6),
                        spans(CHANGE, 28, 21, 5),
                        spans(CHANGE, 29, 18, 3),
                        spans(CHANGE, 30, 18, 5),
                    ],
                );
            },
        );
        t.case(
            "`CaseType` は、`on` の有無か、ケースの集まりが違えば、等しくない。ケースの順だけが違えば、等しい（union のアームの型とも）。代わりの `classify` を持つ型は、診断にしない",
            || {
                assert_diagnostics(
                    "decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\nclassify Stage of Order { Open; Closed; }\nmodel Order { }\nunion Wide { Opened: Order on Stage.Closed | Stage.Open; Other: string; }\nmodel U { a: Order; b: Order on Stage.Open; c: Order on Stage.Open | Stage.Closed; }\nmodel D extends U {\n  override a: Order on Stage.Open;\n  override b: Order;\n  override c: Order on Stage.Open;\n}\nmodel E extends U {\n  override a: Order on Nope.Open;\n  override b: Order on Stage.Closed;\n  override c: Wide;\n}\nmodel F extends U {\n  @tag() override c: Order on Stage.Closed | Stage.Open;\n}\n",
                    &[
                        spans(CHANGE, 7, 15, 5),
                        spans(CHANGE, 8, 15, 5),
                        spans(CHANGE, 9, 15, 5),
                        spans(MISSING, 12, 24, 9),
                        spans(CHANGE, 13, 15, 5),
                    ],
                );
            },
        );
        t.case(
            "変えられる型: 変えない、広げる、差し替える（model と scalar。一つ以上辿る）、中を変える",
            || {
                assert_diagnostics(
                    "decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\nscalar Email extends string;\nscalar WorkEmail extends Email;\nmodel Other { name: string; }\nmodel Profile { nick: string; }\nmodel Wide extends Profile { extra: string; }\nmodel Wider extends Wide { }\nunion Status { Active: Profile; Pending: Other; }\nunion IdOrEmail { Id: string; Mail: Email; }\nunion Maybe { Some: Profile?; None: Other; }\nmodel User { id: string; email: Email; profile: Profile; maybe: Profile?; list1: Profile[]; name: string; nested: Profile[]?; }\nmodel D extends User {\n  override id: IdOrEmail;\n  override profile: Status;\n  override email: WorkEmail;\n  override maybe: Wide?;\n  override list1: Wider[];\n  override name: WorkEmail;\n  override nested: Status[]?;\n}\nmodel E extends User {\n  override maybe: Maybe;\n  override list1: Status[];\n  @tag() override id: string;\n  override profile: Wide;\n}\n",
                    &[],
                );
            },
        );
        t.case(
            "フィールドを受け継がない model（インデックスの model が元、継承が循環）は、差し替えにならない",
            || {
                let got = parse_with(
                    &[(PATH, "model Attrs { [k: string]: int; }\nmodel More extends Attrs { }\nmodel S extends T { }\nmodel T extends S { }\nmodel U { a: Attrs; t: T; }\nmodel D extends U {\n  override a: More;\n  override t: S;\n}\n")],
                    &[],
                );
                assert_eq!(codes(&got), [INHERIT, INHERIT, INHERIT, CHANGE, CHANGE]);
            },
        );
        t.case(
            "見るのは、当てた `override` だけ: 元にない名前、二度目からの `override`、受け継がない model の `override` は、見ない",
            || {
                let got = parse_with(
                    &[(PATH, "decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\nmodel U { a: string; }\nmodel D extends U { override nope: int; @tag() override a; override a: int; }\nmodel P { override a: int; }\nmodel S extends T { s: string; override t: int; }\nmodel T extends S { t: string; override s: int; }\n")],
                    &[],
                );
                assert_eq!(codes(&got), [INHERIT, INHERIT, INHERIT, INHERIT, SHAPE]);
            },
        );
        t.case(
            "元の型か、書いた型か、見たアームの型か、辿った scalar の元が、代わりを含めば、診断にしない",
            || {
                let got = parse_with(
                    &[(PATH, "model U { a: string; b: Nope; c: string; d: string; e: string; }\nscalar Z extends Gone;\nunion W { X: Nope2; Y: int; }\nmodel D extends U {\n  override a: Missing1[];\n  override b: int;\n  override c: Z;\n  override d: W;\n  override e: Missing2?;\n}\n")],
                    &[],
                );
                assert_eq!(codes(&got), [MISSING, MISSING, MISSING, MISSING, MISSING]);
            },
        );
        t.case(
            "同じ名前の宣言が、いくつもあれば、名前の指す宣言は、種類を問わず、先頭に書いたもの",
            || {
                let got = parse_with(
                    &[(PATH, "model X { }\nunion X { A: string; }\nunion Y { A: int; }\nmodel Y extends P { }\nmodel Z { }\nscalar Z extends string;\nmodel P { }\nmodel U { id: string; p: P; n: int; }\nmodel D extends U {\n  override id: X;\n  override p: Y;\n  override n: Y;\n}\nmodel E extends U { override id: Z; }\n")],
                    &[],
                );
                let found: Vec<(&str, i64)> = got
                    .iter()
                    .filter(|d| d.code == CHANGE)
                    .map(|d| (d.code.as_str(), d.range.as_ref().expect("a range").start.line))
                    .collect();
                assert_eq!(found, [(CHANGE, 10), (CHANGE, 11), (CHANGE, 14)]);
            },
        );
        t.case(
            "辿った model の `extends` の先が、代わりに写れば、診断にしない",
            || {
                let got = parse_with(
                    &[(PATH, "model Profile { }\nmodel Mid extends Gone { }\nmodel Wide extends Mid { }\nmodel U { profile: Profile; other: Profile; }\nmodel D extends U {\n  override profile: Wide;\n  override other: Mid;\n}\n")],
                    &[],
                );
                assert_eq!(codes(&got), [MISSING]);
            },
        );
        t.case(
            "広げる: union をアームに持つ union、リテラルをアームに持つ union、名前だけのメンバーの混ざった union のアーム",
            || {
                let got = parse_with(
                    &[(PATH, "exception Bad;\nunion Inner { A: string; B: int; }\nunion Outer { I: Inner; O: boolean; }\nunion Lit { A: \"a\"; B: \"b\"; }\nunion Mixed { A: string; Bad; }\nmodel U { inner: Inner; lit: \"a\"; text: string; }\nmodel D extends U {\n  override inner: Outer;\n  override lit: Lit;\n  override text: Mixed;\n}\n")],
                    &[],
                );
                assert_eq!(codes(&got), [MEMBER]);
            },
        );
        t.case(
            "差し替える（scalar）: `base` が、名前でない型でも、元の型と等しければ、着く。循環する scalar は、着かない",
            || {
                let got = parse_with(
                    &[(PATH, "scalar Tags extends string[];\nscalar Deep extends Tags;\nscalar A extends B;\nscalar B extends A;\nmodel U { tags: string[]; deep: string[]; text: string; other: string; }\nmodel D extends U {\n  override tags: Tags;\n  override deep: Deep;\n  override text: A;\n  override other: Deep;\n}\n")],
                    &[],
                );
                let found: Vec<(&str, i64)> = got
                    .iter()
                    .filter(|d| d.code == CHANGE)
                    .map(|d| (d.code.as_str(), d.range.as_ref().expect("a range").start.line))
                    .collect();
                assert_eq!(found, [(CHANGE, 9), (CHANGE, 10)]);
            },
        );
        t.case(
            "どの変え方にも当たらない型: 元の型のリテラル、形の違う型。位置は、`list` や、リテラルの字句",
            || {
                assert_diagnostics(
                    "model U { text: string; n: int; maybe: string??; items: list<string>; }\nmodel D extends U {\n  override text: \"a\";\n  override n: list<int>;\n  override maybe: nullable<string>;\n  override items: string[];\n}\n",
                    &[
                        spans(CHANGE, 3, 18, 3),
                        spans(CHANGE, 4, 15, 4),
                        spans(SHAPE, 5, 12, 5),
                        spans(SHAPE, 6, 12, 5),
                    ],
                );
            },
        );
        t.case(
            "語彙のファイルの model も、見る。診断の並びは、union の診断の後ろで、ファイルの順と、宣言の順。一つの model の中は、書いた順",
            || {
                let got = parse_with(
                    &[(PATH, "model U { a: string; b: string; }\nunion L { X: 1; Y: 1; }\nmodel D extends U {\n  override a: int;\n  override b: int;\n}\nmodel E extends U { override a; }\n")],
                    &[(HTTP, "namespace http { model V { v: string; } model W extends V { override v: int; } model X extends V { override v; } }\n")],
                );
                let found: Vec<(&str, Option<&str>, i64)> = got
                    .iter()
                    .map(|d| (d.code.as_str(), d.file.as_deref(), d.range.as_ref().expect("a range").start.line))
                    .collect();
                assert_eq!(
                    found,
                    [
                        (LITERAL, Some(PATH), 2),
                        (CHANGE, Some(PATH), 4),
                        (CHANGE, Some(PATH), 5),
                        (CHANGE, Some(HTTP), 1),
                        (SHAPE, Some(PATH), 7),
                        (SHAPE, Some(HTTP), 1),
                    ]
                );
            },
        );
        t.case(
            "診断は、重さが error で、メッセージを持つ",
            || {
                let got = parse_with(
                    &[(
                        PATH,
                        "model U { a: string; }\nmodel D extends U { override a: int; }\n",
                    )],
                    &[],
                );
                assert_eq!(got.len(), 1, "{got:?}");
                assert_eq!(got[0].severity, Severity::Error);
                assert_eq!(got[0].code, CHANGE);
                assert!(!got[0].message.is_empty());
            },
        );
    }

    fn analyzer_req38(&self, t: &mut Suite) {
        t.case(
            "二度書いた、なくすフィールドに足した、何も変えない: 位置は、`override` したフィールドの名前",
            || {
                assert_diagnostics(
                    "decorator mark for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\nscalar Email extends string;\nmodel User {\n  id: string;\n  email: Email;\n  name: string;\n  hash: string;\n  salt: string;\n}\nmodel D extends User {\n  override id;\n  override email: Email;\n  /** 新しい説明 */\n  override name;\n  @mark()\n  override hash: never;\n  /** もう要らない */\n  override salt: never;\n}\nmodel D2 extends User {\n  /** 説明だけ */\n  override name: string;\n  @mark() override id;\n  override id: Email;\n  override hash: never;\n  override hash: never;\n  override email: single<Email>;\n}\n",
                    &[
                        spans(SHAPE, 11, 12, 2),
                        spans(SHAPE, 12, 12, 5),
                        spans(SHAPE, 14, 12, 4),
                        spans(SHAPE, 16, 12, 4),
                        spans(SHAPE, 18, 12, 4),
                        spans(SHAPE, 22, 12, 4),
                        spans(SHAPE, 24, 12, 2),
                        spans(SHAPE, 26, 12, 4),
                        spans(SHAPE, 27, 12, 5),
                    ],
                );
            },
        );
        t.case(
            "誤りでない形: デコレータを足す、型を変える（説明のコメントを付けてもよい）、何も付けずになくす",
            || {
                assert_diagnostics(
                    "decorator mark for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\nscalar Email extends string;\nmodel User { id: string; email: string; name: string; hash: string; }\nmodel D extends User {\n  @mark() override id;\n  /** 連絡先 */\n  override email: Email;\n  /** 表示名 */\n  @mark() override name: string;\n  override hash: never;\n}\n",
                    &[],
                );
            },
        );
        t.case(
            "見るのは、元のフィールドを受け継ぐ model の、元の model の `fields` にある名前への `override` だけ",
            || {
                let got = parse_with(
                    &[(PATH, "model U { a: string; }\nmodel D extends U { override nope; override nope; }\nmodel P { override a; }\nmodel C extends Gone { override a; }\nmodel Attrs { [k: string]: int; }\nmodel More extends Attrs { override k; }\nmodel S extends T { s: string; override t; }\nmodel T extends S { t: string; override s; }\n")],
                    &[],
                );
                assert_eq!(
                    codes(&got),
                    [MISSING, INHERIT, INHERIT, INHERIT, INHERIT, INHERIT, INHERIT]
                );
            },
        );
        t.case(
            "代わりを含む型は、どの型とも、等しいとしない",
            || {
                let got = parse_with(
                    &[(
                        PATH,
                        "model U { a: Nope; }\nmodel D extends U { override a: Nope; }\n",
                    )],
                    &[],
                );
                assert_eq!(codes(&got), [MISSING, MISSING]);
            },
        );
        t.case(
            "`CaseType` が等しいかは、`cases` の並びの順によらない。代わりの `classify` か、代わりの `of` を持つ型は、どの型とも、等しいとしない",
            || {
                let got = parse_with(
                    &[(PATH, "classify Stage of Order { Open; Closed; }\nmodel Order { }\nmodel U { b: Order on Stage.Open; c: Order on Stage.Open | Stage.Closed; d: list<Order on Stage.Open | Stage.Closed>; e: Order on Nope.Open; f: nullable<Order on Stage.Open | Stage.Closed>; g: Nope on Stage.Open; }\nmodel D extends U {\n  override b: Order on Stage.Open;\n  override c: Order on Stage.Closed | Stage.Open;\n  override d: list<Order on Stage.Closed | Stage.Open>;\n  override e: Order on Nope.Open;\n  override f: nullable<Order on Stage.Closed | Stage.Open>;\n  override g: Nope on Stage.Open;\n}\n")],
                    &[],
                );
                let found: Vec<(&str, i64)> = got
                    .iter()
                    .filter(|d| d.code == SHAPE)
                    .map(|d| (d.code.as_str(), d.range.as_ref().expect("a range").start.line))
                    .collect();
                assert_eq!(found, [(SHAPE, 5), (SHAPE, 6), (SHAPE, 7), (SHAPE, 9)]);
            },
        );
        t.case(
            "語彙のファイルの model も、見る。診断の並びは、TYPE_REQ14 の診断の後ろで、ファイルの順と、宣言の順。一つの model の中は、書いた順",
            || {
                let got = parse_with(
                    &[(PATH, "model U { a: string; b: string; }\nmodel D extends U {\n  override b;\n  override a;\n}\nmodel E extends U { override a: int; }\n")],
                    &[(HTTP, "namespace http { model V { v: string; } model X extends V { override v; } }\n")],
                );
                let found: Vec<(&str, Option<&str>, i64)> = got
                    .iter()
                    .map(|d| (d.code.as_str(), d.file.as_deref(), d.range.as_ref().expect("a range").start.line))
                    .collect();
                assert_eq!(
                    found,
                    [
                        (CHANGE, Some(PATH), 6),
                        (SHAPE, Some(PATH), 3),
                        (SHAPE, Some(PATH), 4),
                        (SHAPE, Some(HTTP), 1),
                    ]
                );
            },
        );
        t.case(
            "診断は、重さが error で、メッセージを持つ",
            || {
                let got = parse_with(
                    &[(
                        PATH,
                        "model U { a: string; }\nmodel D extends U { override a; }\n",
                    )],
                    &[],
                );
                assert_eq!(got.len(), 1, "{got:?}");
                assert_eq!(got[0].severity, Severity::Error);
                assert_eq!(got[0].code, SHAPE);
                assert!(!got[0].message.is_empty());
            },
        );
    }

    fn analyzer_req39(&self, t: &mut Suite) {
        t.case(
            "作れない model の循環: 位置は、循環の宣言のうち、先頭に来るものの名前。循環ごとに、一つ（回り道が、いくつあっても）。循環の宣言を持つだけの宣言は、診断にしない。別の循環の宣言を持つ循環も、診断にする",
            || {
                assert_diagnostics(
                    "model A { a: A; }\nmodel B { c: C; n: int; }\nmodel C { b: B; }\nmodel D { a: A; label: string; }\nmodel E { next: E; prev: E?; all: E[]; }\nclassify Kind of G { Odd; Even; }\nmodel F { g: G on Kind.Odd; }\nmodel G { f: single<F>; }\nmodel H { d: D; }\nmodel I { i: I; a: A; }\nmodel J { k: K; l: L; }\nmodel K { j: J; }\nmodel L { j: J; }\n",
                    &[
                        spans(FINITE, 1, 7, 1),
                        spans(FINITE, 2, 7, 1),
                        spans(FINITE, 5, 7, 1),
                        spans(FINITE, 7, 7, 1),
                        spans(FINITE, 10, 7, 1),
                        spans(FINITE, 11, 7, 1),
                    ],
                );
            },
        );
        t.case(
            "union は、どのアームも作れなければ、作れない。その場で書いた model も、辿る",
            || {
                assert_diagnostics(
                    "union Loop {\n  One: Loop;\n  Two: { again: Loop; };\n}\nmodel Pair { either: Either; }\nunion Either {\n  Left: Pair;\n  Right: { pair: Pair; note: string?; };\n}\nunion First { Only: Second; }\nmodel Second { first: First; }\n",
                    &[
                        spans(FINITE, 1, 7, 4),
                        spans(FINITE, 5, 7, 4),
                        spans(FINITE, 10, 7, 5),
                    ],
                );
            },
        );
        t.case(
            "作れる宣言: 省略できる型、並びの型、インデックスの model、フィールドのない model、作れるアームのある union、切れている循環、循環のない入れ子、`of` が作れる `CaseType`",
            || {
                assert_diagnostics(
                    "model Comment { body: string; replyTo: Comment?; }\nmodel Category { name: string; children: Category[]; }\nmodel Folder { name: string; entries: Entries; }\nmodel Entries { [name: string]: Folder; }\nunion Tree {\n  Leaf: {};\n  Fork: { left: Tree; right: Tree; };\n}\nmodel Forest { root: Tree; }\nmodel Parent { child: Child; }\nmodel Child { parent: Parent?; }\nmodel Outer { inner: Inner; }\nmodel Inner { leaf: Leaf; }\nmodel Leaf { n: int; }\nunion Lit { A: \"a\"; B: Lit; }\nmodel Self2 { me: nullable<Self2>; all: list<Self2>; }\nclassify Stage of Step? { Early; Late; }\nmodel Step { before: Step? on Stage.Early; }\n",
                    &[],
                );
            },
        );
        t.case(
            "作れる union は、循環に入らない: 作れない宣言を指すアームがあっても、辿らない",
            || {
                assert_diagnostics(
                    "union U {\n  A: M;\n  B: int;\n}\nmodel M { u: U; m: M2; }\nmodel M2 { m: M; }\n",
                    &[spans(FINITE, 5, 7, 1)],
                );
            },
        );
        t.case(
            "model の `fields` は、受け継いだフィールドを含む。なくしたフィールドと、`override` で替える前の型は、辿らない",
            || {
                let got = parse_with(
                    &[(PATH, "model Base { next: Kept; }\nmodel Kept extends Base { }\nmodel Cut extends Base { override next: never; }\nmodel Opt extends Base { override next: Opts; }\nunion Opts { A: Kept; B: int; }\n")],
                    &[],
                );
                let found: Vec<(&str, i64)> = got
                    .iter()
                    .map(|d| (d.code.as_str(), d.range.as_ref().expect("a range").start.line))
                    .collect();
                assert_eq!(found, [(FINITE, 2)]);
            },
        );
        t.case(
            "scalar を指す型と、代わりは、作れる。同じ名前の宣言は、先頭でないものを、見ない",
            || {
                let got = parse_with(
                    &[(PATH, "scalar S extends string;\nmodel M { s: S; gone: Nope; }\nmodel X { }\nmodel X { x: X; }\nscalar Y extends string;\nmodel Y { y: Y; }\nmodel Z { z: Z; }\nmodel Z { }\n")],
                    &[],
                );
                let found: Vec<(&str, i64)> = got
                    .iter()
                    .filter(|d| d.code == FINITE)
                    .map(|d| (d.code.as_str(), d.range.as_ref().expect("a range").start.line))
                    .collect();
                assert_eq!(found, [(FINITE, 7)]);
            },
        );
        t.case(
            "その場で書いた model を指すのは、それを書いたアームだけ: IR の名前が同じ宣言があっても、取り違えない。名前だけのメンバーは、作れるアームに数えない",
            || {
                let got = parse_with(
                    &[(PATH, "union Loop {\n  One: Loop;\n  Two: { again: Loop; };\n}\nunion Fine {\n  One: int;\n  Two: { n: int; };\n}\nnamespace Loop { scalar Two extends string; }\nnamespace Fine { model Two { me: Fine.Two; } }\nexception Bad;\nunion Mixed {\n  Again: Mixed;\n  Bad;\n}\n")],
                    &[],
                );
                let found: Vec<(&str, i64)> = got
                    .iter()
                    .filter(|d| d.code == FINITE)
                    .map(|d| (d.code.as_str(), d.range.as_ref().expect("a range").start.line))
                    .collect();
                assert_eq!(found, [(FINITE, 1), (FINITE, 12), (FINITE, 10)]);
            },
        );
        t.case(
            "名前空間を、またぐ循環も、見る。語彙のファイルの宣言も、見る。診断の並びは、`override` の診断の後ろで、循環の先頭の宣言の順: ファイルの直下の宣言が、名前空間の中の宣言より、先",
            || {
                let got = parse_with(
                    &[(PATH, "namespace a {\n  model X { y: b.Y; }\n}\nnamespace b {\n  model Y { x: a.X; }\n  model Z { top: Top; }\n}\nmodel Late { late: Late; }\nmodel Top { z: b.Z; }\nmodel U { a: string; }\nmodel D extends U { override a; }\n")],
                    &[(HTTP, "namespace http { model V { v: V; } }\n")],
                );
                let found: Vec<(&str, Option<&str>, i64)> = got
                    .iter()
                    .map(|d| (d.code.as_str(), d.file.as_deref(), d.range.as_ref().expect("a range").start.line))
                    .collect();
                assert_eq!(
                    found,
                    [
                        (SHAPE, Some(PATH), 11),
                        (FINITE, Some(PATH), 8),
                        (FINITE, Some(PATH), 9),
                        (FINITE, Some(PATH), 2),
                        (FINITE, Some(HTTP), 1),
                    ]
                );
            },
        );
        t.case(
            "診断は、重さが error で、メッセージを持つ",
            || {
                let got = parse_with(&[(PATH, "model A { a: A; }\n")], &[]);
                assert_eq!(got.len(), 1, "{got:?}");
                assert_eq!(got[0].severity, Severity::Error);
                assert_eq!(got[0].code, FINITE);
                assert!(!got[0].message.is_empty());
            },
        );
    }

    fn analyzer_req40(&self, t: &mut Suite) {
        t.case(
            "state: `name`、`span`、`type`、`shape`、`element`。`project` は、持たない",
            || {
                let state = "@tag()\n  state orders: M[];";
                let content = format!("decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\nnamespace a {{\n  model M {{ id: string; }}\n  /** 説明 */\n  {state}\n}}\n");
                let got = ir(&content);
                assert_eq!(
                    states(&got, "a"),
                    [&State {
                        name: "a.orders".to_string(),
                        description: Some(prose("説明", "説明")),
                        decorators: vec![tagged("tag", &content, state)],
                        span: span_of(PATH, &content, state),
                        project: None,
                        type_: array_type(ref_type("a.M")),
                        shape: StateShape::List,
                        element: ref_type("a.M"),
                    }]
                );
            },
        );
        t.case(
            "デコレータのない state の `span` は、`state` から、終わりの `;` まで",
            || {
                let content = "model M { }\n/** 説明 */\nstate one: M;\n";
                let got = ir(content);
                assert_eq!(
                    states(&got, "")[0].span,
                    span_of(PATH, content, "state one: M;")
                );
            },
        );
        let m = || ref_type("M");
        let missing = || ref_type(MISSING_TYPE);
        let shapes: [(&str, Type, StateShape, Type); 19] = [
            ("single<M[]>", array_type(m()), StateShape::List, m()),
            ("single<M?>", optional_type(m()), StateShape::Nullable, m()),
            (
                "nullable<M?>",
                optional_type(m()),
                StateShape::Nullable,
                m(),
            ),
            (
                "M[] on K.A",
                case_type("K", &["A"], array_type(m())),
                StateShape::Single,
                case_type("K", &["A"], array_type(m())),
            ),
            ("E[]", array_type(missing()), StateShape::List, missing()),
            ("M[]", array_type(m()), StateShape::List, m()),
            ("list<M>", array_type(m()), StateShape::List, m()),
            (
                "M?[]",
                array_type(optional_type(m())),
                StateShape::List,
                m(),
            ),
            (
                "list<M?>",
                array_type(optional_type(m())),
                StateShape::List,
                m(),
            ),
            (
                "M[][]",
                array_type(array_type(m())),
                StateShape::List,
                array_type(m()),
            ),
            ("M?", optional_type(m()), StateShape::Nullable, m()),
            ("nullable<M>", optional_type(m()), StateShape::Nullable, m()),
            (
                "M[]?",
                optional_type(array_type(m())),
                StateShape::Nullable,
                array_type(m()),
            ),
            ("M", m(), StateShape::Single, m()),
            ("single<M>", m(), StateShape::Single, m()),
            (
                "string",
                core_type(CoreName::String),
                StateShape::Single,
                core_type(CoreName::String),
            ),
            ("Nope", missing(), StateShape::Single, missing()),
            ("Nope[]", array_type(missing()), StateShape::List, missing()),
            (
                "Nope?",
                optional_type(missing()),
                StateShape::Nullable,
                missing(),
            ),
        ];
        for (written, type_, shape, element) in shapes {
            t.case(&format!("形の表: state s: {written};"), || {
                let got = ir(&format!("model M {{ }}\nexception E;\nclassify K of M {{ A; B; }}\nstate s: {written};\n"));
                let found = states(&got, "");
                assert_eq!(found.len(), 1, "{found:?}");
                assert_eq!(
                    (&found[0].type_, &found[0].shape, &found[0].element),
                    (&type_, &shape, &element)
                );
            });
        }
        t.case("語彙のファイルの state も、IR に入る", || {
            let got = analyzed(
                &[(PATH, "model M { }\nstate own: M;\n")],
                &[(HTTP, "namespace http { state hits: string[]; }\n")],
            );
            assert_eq!(got.diagnostics, []);
            assert_eq!(decl_names(&got.program, ""), ["M", "own"]);
            assert_eq!(decl_names(&got.program, "http"), ["http.hits"]);
            assert_eq!(states(&got.program, "http")[0].span.file, HTTP);
        });
    }

    fn analyzer_req41(&self, t: &mut Suite) {
        t.case(
            "exception: `name`、`span`、`exported`、`params`、`shape`。`project` は、持たない",
            || {
                let exception = "@tag()\n  export exception Gone(@tag() id: string, rest: Nope[]): M { return { id: id }; }";
                let content = format!("decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\nnamespace a {{\n  model M {{ id: string; }}\n  /** 説明 */\n  {exception}\n}}\n");
                let got = ir(&content);
                assert_eq!(
                    exceptions(&got, "a"),
                    [&Exception {
                        name: "a.Gone".to_string(),
                        description: Some(prose("説明", "説明")),
                        decorators: vec![tagged("tag", &content, exception)],
                        span: span_of(PATH, &content, exception),
                        project: None,
                        exported: true,
                        params: vec![
                            OpParam {
                                name: "id".to_string(),
                                type_: core_type(CoreName::String),
                                decorators: vec![tagged("tag", &content, "@tag() id: string")],
                                span: span_of(PATH, &content, "@tag() id: string"),
                            },
                            OpParam {
                                name: "rest".to_string(),
                                type_: array_type(ref_type(MISSING_TYPE)),
                                decorators: vec![],
                                span: span_of(PATH, &content, "rest: Nope[]"),
                            },
                        ],
                        shape: Some("a.M".to_string()),
                        body: exceptions(&got, "a")[0].body.clone(),
                    }]
                );
            },
        );
        t.case(
            "引数も形もない exception: `span` は、`exception` から `;` まで。`params` は、空で、`shape` は、持たない。`exported` は、偽",
            || {
                let content = "/** 説明 */\nexception Plain;\n";
                let got = ir(content);
                let found = exceptions(&got, "");
                assert_eq!(found.len(), 1, "{found:?}");
                assert_eq!(found[0].span, span_of(PATH, content, "exception Plain;"));
                assert!(found[0].params.is_empty());
                assert_eq!(found[0].shape, None);
                assert!(!found[0].exported);
            },
        );
        let shapes: [(&str, &str); 11] = [
            ("M", "M"),
            ("n.M", "n.M"),
            ("S", MISSING_MODEL),
            ("U", MISSING_MODEL),
            ("string", MISSING_MODEL),
            ("Nope", MISSING_MODEL),
            ("M?", MISSING_MODEL),
            ("single<M>", MISSING_MODEL),
            ("M[]", MISSING_MODEL),
            ("\"x\"", MISSING_MODEL),
            ("M on K.A", MISSING_MODEL),
        ];
        for (written, shape) in shapes {
            t.case(&format!("`shape`: exception X: {written}"), || {
                let got = ir(&format!("model M {{ }}\nclassify K of M {{ A; B; }}\nscalar S extends string;\nunion U {{ A: M; }}\nnamespace n {{ model M {{ }} }}\nexception X: {written} {{ return {{ }}; }}\n"));
                let found = exceptions(&got, "");
                assert_eq!(found.len(), 1, "{found:?}");
                assert_eq!(found[0].shape.as_deref(), Some(shape));
            });
        }
        t.case(
            "同じ名前の宣言が、いくつもあれば、形の名前の指す宣言は、先頭に書いたもの",
            || {
                let got = ir("union M { A: int; }\nmodel M { }\nexception X: M { return { }; }\nmodel N { }\nunion N { A: int; }\nexception Y: N { return { }; }\n");
                let found = exceptions(&got, "");
                assert_eq!(found[0].shape.as_deref(), Some(MISSING_MODEL));
                assert_eq!(found[1].shape.as_deref(), Some("N"));
            },
        );
        t.case(
            "語彙のファイルの exception も、IR に入る",
            || {
                let got = analyzed(
                    &[(PATH, "exception Own;\n")],
                    &[(HTTP, "namespace http { exception Refused(code: int); }\n")],
                );
                assert_eq!(got.diagnostics, []);
                assert_eq!(decl_names(&got.program, ""), ["Own"]);
                assert_eq!(decl_names(&got.program, "http"), ["http.Refused"]);
                assert_eq!(exceptions(&got.program, "http")[0].span.file, HTTP);
            },
        );
    }

    fn analyzer_req42(&self, t: &mut Suite) {
        t.case(
            "model への参照でない形: 位置は、形の型の式の、最初の字句",
            || {
                assert_diagnostics(
                    "model M { id: string; }\nscalar S extends string;\nunion U { A: M; }\nexception A(id: string): M { return { id: id }; }\nexception B(id: string): S { return id; }\nexception C(id: string): M? { return none; }\nexception D(id: string): M[] { return []; }\nexception E: string { return \"x\"; }\nexception F: single<M> { return { id: \"x\" }; }\nexception G: U { return { id: \"x\" }; }\nexception H;\nexception I(id: string);\n",
                    &[
                        spans(SHAPED, 5, 26, 1),
                        spans(SHAPED, 6, 26, 1),
                        spans(SHAPED, 7, 26, 1),
                        spans(SHAPED, 8, 14, 6),
                        spans(SHAPED, 9, 14, 6),
                        spans(SHAPED, 10, 14, 1),
                    ],
                );
            },
        );
        t.case(
            "名前だけの型の式が、代わりに写るなら、診断にしない。名前だけでない型の式は、中の名前が見つからなくても、診断にする",
            || {
                let got = parse_with(
                    &[(PATH, "exception Other;\nexception X: Nope { return { }; }\nexception Y: Other { return { }; }\nexception Z: Nope2[] { return []; }\nexception W: single<Nope3> { return { }; }\n")],
                    &[],
                );
                let found: Vec<(&str, i64)> = got
                    .iter()
                    .map(|d| (d.code.as_str(), d.range.as_ref().expect("a range").start.line))
                    .collect();
                assert_eq!(
                    found,
                    [
                        (MISSING, 2),
                        (MISSING, 4),
                        (MISSING, 5),
                        (REJECTED, 3),
                        (SHAPED, 4),
                        (SHAPED, 5),
                    ]
                );
            },
        );
        t.case(
            "`on` の付いた形は、名前だけでない。修飾した名前の形は、位置が、修飾した名前の全体",
            || {
                let got = parse_with(
                    &[(PATH, "model M { }\nclassify K of M { A; B; }\nnamespace n { scalar S extends string; }\nexception X: M on K.A { return { }; }\nexception Y: n.S { return \"x\"; }\n")],
                    &[],
                );
                let found: Vec<(i64, i64, i64)> = got
                    .iter()
                    .filter(|d| d.code == SHAPED)
                    .map(|d| {
                        let range = d.range.as_ref().expect("a range");
                        (range.start.line, range.start.col, range.end.col)
                    })
                    .collect();
                assert_eq!(found, [(4, 14, 15), (5, 14, 17)]);
            },
        );
        t.case(
            "一つのファイルの中の、診断の並びは、ファイルの直下の宣言、名前空間の中の宣言の順",
            || {
                let got = parse_with(
                    &[(PATH, "namespace a { exception P: string { return \"x\"; } }\nexception Q: int { return 1; }\n")],
                    &[],
                );
                let found: Vec<i64> = got
                    .iter()
                    .map(|d| d.range.as_ref().expect("a range").start.line)
                    .collect();
                assert_eq!(found, [2, 1]);
            },
        );
        t.case("同じ名前の宣言が、いくつもあれば、形の名前の指す宣言は、先頭に書いたもの", || {
            let got = parse_with(
                &[(PATH, "union M { A: int; }\nmodel M { }\nexception X: M { return { }; }\nmodel N { }\nunion N { A: int; }\nexception Y: N { return { }; }\n")],
                &[],
            );
            let found: Vec<(&str, i64)> = got
                .iter()
                .filter(|d| d.code == SHAPED)
                .map(|d| (d.code.as_str(), d.range.as_ref().expect("a range").start.line))
                .collect();
            assert_eq!(found, [(SHAPED, 3)]);
        });
        t.case(
            "語彙のファイルの exception も、見る。診断の並びは、値を作れない宣言の診断の後ろで、ファイルの順と、宣言の順",
            || {
                let got = parse_with(
                    &[(PATH, "exception A: string { return \"x\"; }\nmodel Loop { me: Loop; }\nexception B: int { return 1; }\n")],
                    &[(HTTP, "namespace http { exception V: string { return \"x\"; } }\n")],
                );
                let found: Vec<(&str, Option<&str>, i64)> = got
                    .iter()
                    .map(|d| (d.code.as_str(), d.file.as_deref(), d.range.as_ref().expect("a range").start.line))
                    .collect();
                assert_eq!(
                    found,
                    [
                        (FINITE, Some(PATH), 2),
                        (SHAPED, Some(PATH), 1),
                        (SHAPED, Some(PATH), 3),
                        (SHAPED, Some(HTTP), 1),
                    ]
                );
            },
        );
        t.case(
            "仕様のファイルが、いくつもあれば、診断の並びは、渡した順",
            || {
                let got = parse_with(
                    &[
                        (
                            PATH,
                            "namespace a { exception P: string { return \"x\"; } }\n",
                        ),
                        ("spec/b.hozo", "exception Q: int { return 1; }\n"),
                    ],
                    &[],
                );
                let found: Vec<Option<&str>> = got.iter().map(|d| d.file.as_deref()).collect();
                assert_eq!(found, [Some(PATH), Some("spec/b.hozo")]);
            },
        );
        t.case(
            "診断は、重さが error で、メッセージを持つ",
            || {
                let got = parse_with(&[(PATH, "exception A: string { return \"x\"; }\n")], &[]);
                assert_eq!(got.len(), 1, "{got:?}");
                assert_eq!(got[0].severity, Severity::Error);
                assert_eq!(got[0].code, SHAPED);
                assert!(!got[0].message.is_empty());
            },
        );
    }

    fn analyzer_req43(&self, t: &mut Suite) {
        let missing = || ref_type(MISSING_TYPE);
        let m = || ref_type("a.M");
        t.case(
            "classify: `name`、`span`、`exported`、`subject`、`cases`、`decidedBy`、`absent`。`project` は、持たない",
            || {
                let classify = "@tag()\n  export classify Life of M? {\n    /** あり */\n    @tag() Has: M? as M;\n    Lacks: M? as none;\n  }";
                let content = format!("decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\nnamespace a {{\n  model M {{ id: string; }}\n  /** 説明 */\n  {classify}\n}}\n");
                let got = ir(&content);
                assert_eq!(
                    classify_named(&got, "a.Life"),
                    &Classify {
                        name: "a.Life".to_string(),
                        description: Some(prose("説明", "説明")),
                        decorators: vec![tagged("tag", &content, classify)],
                        span: span_of(PATH, &content, classify),
                        project: None,
                        exported: true,
                        subject: ClassifySubject::Type(TypeSubject { type_: optional_type(m()) }),
                        cases: vec![
                            ClassifyCase {
                                name: "Has".to_string(),
                                description: Some(prose("あり", "あり")),
                                decorators: vec![tagged("tag", &content, "@tag() Has: M? as M;")],
                                as_: vec![CaseTyping {
                                    state: None,
                                    type_: m(),
                                    by: NarrowBy::Presence,
                                    span: span_of(PATH, &content, "M? as M"),
                                }],
                                exceptions: None,
                                rest: None,
                                span: span_of(PATH, &content, "@tag() Has: M? as M;"),
                            },
                            ClassifyCase {
                                name: "Lacks".to_string(),
                                description: None,
                                decorators: vec![],
                                as_: vec![CaseTyping {
                                    state: None,
                                    type_: optional_type(m()),
                                    by: NarrowBy::None,
                                    span: span_of(PATH, &content, "M? as none"),
                                }],
                                exceptions: None,
                                rest: None,
                                span: span_of(PATH, &content, "Lacks: M? as none;"),
                            },
                        ],
                        decided_by: DecidedBy::Type,
                        absent: Some("Lacks".to_string()),
                    }
                );
            },
        );
        t.case(
            "`export` のない classify: `exported` は、偽。`span` は、`classify` から",
            || {
                let content = "/** 説明 */\nclassify Kind of string { A; B; }\n";
                let got = ir(content);
                let found = classify_named(&got, "Kind");
                assert!(!found.exported);
                assert_eq!(
                    found.span,
                    span_of(PATH, content, "classify Kind of string { A; B; }")
                );
                assert_eq!(found.cases[0].span, span_of(PATH, content, "A;"));
            },
        );
        let states = |names: &[&str]| {
            ClassifySubject::States(StatesSubject {
                states: names.iter().map(|name| name.to_string()).collect(),
            })
        };
        let op = |name: &str, type_: Type| {
            ClassifySubject::Op(OpSubject {
                op: name.to_string(),
                type_,
            })
        };
        let of_type = |type_: Type| ClassifySubject::Type(TypeSubject { type_ });
        let subjects: Vec<(&str, ClassifySubject)> = vec![
            ("never", of_type(Type::Never(NeverType {}))),
            (
                "any exception",
                ClassifySubject::Exception(ExceptionSubject {}),
            ),
            ("find", op("a.find", optional_type(m()))),
            ("b.lookup", op("b.lookup", m())),
            ("quiet", op("a.quiet", missing())),
            ("gone", op("a.gone", missing())),
            ("token", states(&["a.token"])),
            ("carts, token", states(&["a.carts", "a.token"])),
            (
                "carts, M, Nope, token?",
                states(&["a.carts", MISSING_STATE, MISSING_STATE, MISSING_STATE]),
            ),
            ("M, N", states(&[MISSING_STATE, MISSING_STATE])),
            ("M", of_type(m())),
            ("M[]", of_type(array_type(m()))),
            ("string", of_type(core_type(CoreName::String))),
            ("Nope", of_type(missing())),
            ("token?", of_type(optional_type(missing()))),
            ("find?", of_type(optional_type(missing()))),
            ("peek", of_type(missing())),
            ("Failed", of_type(missing())),
        ];
        for (written, subject) in subjects {
            t.case(&format!("`subject`: classify C of {written}"), || {
                let got = ir(&classified(&format!("classify C of {written} {{ A; B; }}")));
                assert_eq!(classify_named(&got, "a.C").subject, subject);
            });
        }
        t.case(
            "同じ名前の宣言が、いくつもあれば、対象の名前の指す宣言は、種類を問わず、先頭に書いたもの",
            || {
                let got = ir("model M { }\nstate s: single<M>;\nfn s(): M;\nfn f(): M;\nstate f: single<M>;\nmodel t { }\nstate t: single<M>;\nclassify A of s { X; }\nclassify B of f { X; }\nclassify C of t { X; }\n");
                assert_eq!(classify_named(&got, "A").subject, states(&["s"]));
                assert_eq!(classify_named(&got, "B").subject, op("f", ref_type("M")));
                assert_eq!(classify_named(&got, "C").subject, of_type(ref_type("t")));
            },
        );
        let page = || ref_type("a.Page");
        let string = || core_type(CoreName::String);
        let flag = |value: bool| literal_type(Literal::Boolean(BooleanLiteral { value }));
        type Typings = Vec<Vec<(Option<&'static str>, NarrowBy, Type)>>;
        let narrowed: Vec<(&str, &str, Typings)> = vec![
            (
                "`presence`: `S` が `OptionalType` で、中の型が `T` と等しい",
                "classify C of M? { A: M? as M; B: M? as N; }",
                vec![vec![(None, NarrowBy::Presence, m())], vec![(None, NarrowBy::Predicate, ref_type("a.N"))]],
            ),
            (
                "`variant`: `S` が、アームを持つ union を指し、`T` が、アームの型と等しい",
                "classify C of Page { A: Page as M; B: Page as string; }",
                vec![vec![(None, NarrowBy::Variant, m())], vec![(None, NarrowBy::Predicate, string())]],
            ),
            (
                "`variant` の、型の等しさは、`CaseType` の `cases` の順によらない",
                "classify K of M { P; Q; }\n  union Tag { Hot: M on K.P | K.Q; Cold: N; }\n  classify C of Tag { A: Tag as M on K.Q | K.P; }",
                vec![vec![(None, NarrowBy::Variant, case_type("a.K", &["Q", "P"], m()))]],
            ),
            (
                "`OptionalType` の中が union でも、`variant` には、ならない",
                "classify C of Page? { A: Page? as M; B: Page? as Page; }",
                vec![vec![(None, NarrowBy::Predicate, m())], vec![(None, NarrowBy::Presence, page())]],
            ),
            (
                "`literal`: `S` が `boolean` で、`T` が `true` か `false`",
                "classify C of boolean { A: boolean as true; B: boolean as false; D: boolean as \"x\"; }",
                vec![
                    vec![(None, NarrowBy::Literal, flag(true))],
                    vec![(None, NarrowBy::Literal, flag(false))],
                    vec![(None, NarrowBy::Predicate, string_literal("x"))],
                ],
            ),
            (
                "`literal`: `S` が `boolean?` でも、なる",
                "classify C of boolean? { A: boolean? as true; }",
                vec![vec![(None, NarrowBy::Literal, flag(true))]],
            ),
            (
                "`literal`: `boolean` でない `S` は、ならない",
                "classify C of string { A: string as true; }",
                vec![vec![(None, NarrowBy::Predicate, flag(true))]],
            ),
            (
                "`predicate`: `OptionalType` でない `S` を、同じ型に絞る",
                "classify C of M { A: M as M; }",
                vec![vec![(None, NarrowBy::Predicate, m())]],
            ),
            (
                "代わりを含む型は、どの型とも、等しいとしない",
                "classify C of Nope? { A: Nope? as Nope; }",
                vec![vec![(None, NarrowBy::Predicate, missing())]],
            ),
            (
                "op の分類の `S` は、op の戻り値の型。`X` は、見ない",
                "classify C of find { A: find as M; B: N as M; }",
                vec![vec![(None, NarrowBy::Presence, m())], vec![(None, NarrowBy::Presence, m())]],
            ),
            (
                "戻り値を書かない op の分類の `S` は、代わり",
                "classify C of quiet { A: quiet as M; B: quiet as else; }",
                vec![vec![(None, NarrowBy::Predicate, m())], vec![(None, NarrowBy::Else, missing())]],
            ),
            (
                "戻り値が `never` の op の分類の `S` は、代わり",
                "classify C of gone { A: gone as else; }",
                vec![vec![(None, NarrowBy::Else, missing())]],
            ),
            (
                "対象のない分類の `S` は、代わり",
                "classify C of never { A: M? as M; B: M as else; }",
                vec![
                    vec![(None, NarrowBy::Predicate, m())],
                    vec![(None, NarrowBy::Else, missing())],
                ],
            ),
            (
                "例外の分類の `S` は、代わり。`any exception as …` は、`as` に入らない",
                "classify C of any exception { A: M? as M, any exception as Failed; B: any exception as else; D: M as else; }",
                vec![
                    vec![(None, NarrowBy::Predicate, m())],
                    vec![],
                    vec![(None, NarrowBy::Else, missing())],
                ],
            ),
            (
                "状態の分類: `state` は、`X` の指す state。`S` は、その state の `type`。`subject` にない state も入り、state を指さない `X` は、代わり",
                "classify C of token { A: token as string; B: other as string, Nope as string, token? as string; D: p as M; }",
                vec![
                    vec![(Some("a.token"), NarrowBy::Presence, string())],
                    vec![
                        (Some("a.other"), NarrowBy::Presence, string()),
                        (Some(MISSING_STATE), NarrowBy::Predicate, string()),
                        (Some(MISSING_STATE), NarrowBy::Predicate, string()),
                    ],
                    vec![(Some("a.p"), NarrowBy::Variant, m())],
                ],
            ),
            (
                "残りの型: 残りのアームが、ちょうど一つなら、そのアームの型",
                "classify C of Page { A: Page as M; B: Page as N; R: Page as else; }",
                vec![
                    vec![(None, NarrowBy::Variant, m())],
                    vec![(None, NarrowBy::Variant, ref_type("a.N"))],
                    vec![(None, NarrowBy::Else, ref_type("a.O"))],
                ],
            ),
            (
                "残りの型: 残りのアームが、二つ以上なら、`S`",
                "classify C of Page { A: Page as M; R: Page as else; }",
                vec![vec![(None, NarrowBy::Variant, m())], vec![(None, NarrowBy::Else, page())]],
            ),
            (
                "残りの型: `as none` も、残りのアームが、ちょうど一つなら、そのアームの型。残りのケースを、先に書いてもよい",
                "classify C of Page { R: Page as none; A: Page as M; B: Page as O; }",
                vec![
                    vec![(None, NarrowBy::None, ref_type("a.N"))],
                    vec![(None, NarrowBy::Variant, m())],
                    vec![(None, NarrowBy::Variant, ref_type("a.O"))],
                ],
            ),
            (
                "残りの型: `variant` でない `as` があっても、残りのアームは、`variant` の `as` で数える",
                "classify C of Page { A: Page as M; B: Page as N; D: Page as string; R: Page as else; }",
                vec![
                    vec![(None, NarrowBy::Variant, m())],
                    vec![(None, NarrowBy::Variant, ref_type("a.N"))],
                    vec![(None, NarrowBy::Predicate, string())],
                    vec![(None, NarrowBy::Else, ref_type("a.O"))],
                ],
            ),
            (
                "残りの型: 状態の分類の、残りのアームは、`state` が同じ `as` だけで数える",
                "classify C of p, q { A: p as M, q as M; B: p as N; R: p as else, q as else; }",
                vec![
                    vec![(Some("a.p"), NarrowBy::Variant, m()), (Some("a.q"), NarrowBy::Variant, m())],
                    vec![(Some("a.p"), NarrowBy::Variant, ref_type("a.N"))],
                    vec![(Some("a.p"), NarrowBy::Else, ref_type("a.O")), (Some("a.q"), NarrowBy::Else, page())],
                ],
            ),
        ];
        t.case(
            "残りの型: `as else` の `type` は、アームを減らさない",
            || {
                let got = ir(&classified(
                    "union Rec { Again: Rec; Other: M; }\n  classify C of Rec { R: Rec as else; }",
                ));
                assert_eq!(
                    typings(classify_named(&got, "a.C")),
                    [[(None, NarrowBy::Else, ref_type("a.Rec"))]]
                );
            },
        );
        for (name, written, want) in narrowed {
            t.case(name, || {
                let got = ir(&classified(written));
                assert_eq!(typings(classify_named(&got, "a.C")), want);
            });
        }
        t.case("`presence` の、型の等しさは、`CaseType` の `cases` の順によらない", || {
            let got = ir(&classified("classify K of M { P; Q; }\n  classify D of nullable<M on K.P | K.Q> { A: nullable<M on K.P | K.Q> as M on K.Q | K.P; }"));
            assert_eq!(
                typings(classify_named(&got, "a.D")),
                [[(None, NarrowBy::Presence, case_type("a.K", &["Q", "P"], m()))]]
            );
        });
        t.case("残りの型: `S` が union でないか、残りのアームがなければ、`S`", || {
            let got = ir(&classified("classify D of M? { A: M? as M; R: M? as else; }\n  classify E of Page { A: Page as M, Page as N, Page as O; R: Page as none; }"));
            assert_eq!(typings(classify_named(&got, "a.D"))[1], [(None, NarrowBy::Else, optional_type(m()))]);
            assert_eq!(typings(classify_named(&got, "a.E"))[1], [(None, NarrowBy::None, page())]);
        });
        t.case(
            "`as` の `span` は、`X` の最初の字句から、`T`、`else`、`none` の終わりまで",
            || {
                let content =
                    classified("classify C of token { A: token as string?[], other as else; }");
                let got = ir(&content);
                let found = &classify_named(&got, "a.C").cases[0].as_;
                assert_eq!(found[0].span, span_of(PATH, &content, "token as string?[]"));
                assert_eq!(found[1].span, span_of(PATH, &content, "other as else"));
            },
        );
        type Thrown = Vec<(Vec<&'static str>, bool)>;
        let thrown: Vec<(&str, &str, Thrown)> = vec![
            (
                "`exceptions`: 例外の `name` を、書いた順に。名前だけの union は、メンバーを辿る。`rest` は、`as else` を書いたか",
                "classify C of any exception { Soft: any exception as Failed; Hard: any exception as Transport | Failed; Rest: any exception as else; }",
                vec![(vec!["a.Failed"], false), (vec!["a.Broken", "a.Lost", "a.Failed"], false), (vec![], true)],
            ),
            (
                "`exceptions`: 例外も、名前だけの union も指さない名前は、代わり",
                "classify C of any exception { A: any exception as Nope | M | Page | Failed | find; B; }",
                vec![
                    (vec![MISSING_EXCEPTION, MISSING_EXCEPTION, MISSING_EXCEPTION, "a.Failed", MISSING_EXCEPTION], false),
                    (vec![], false),
                ],
            ),
            (
                "`exceptions`: union の `members` の順。同じ union は、書いた名前一つにつき、一度だけ辿る。例外でないメンバー（効果と、指す先の決まらないもの）は、代わり",
                "effect fn put(x: M): effects carts.post;\n  union U1 { U2; Failed; Nope; put; }\n  union U2 { U1; Lost; }\n  classify C of any exception { A: any exception as U1 | U1; }",
                vec![(
                    vec![
                        "a.Lost", "a.Failed", MISSING_EXCEPTION, MISSING_EXCEPTION,
                        "a.Lost", "a.Failed", MISSING_EXCEPTION, MISSING_EXCEPTION,
                    ],
                    false,
                )],
            ),
            (
                "`exceptions`: 一つのケースの、いくつもの `any exception as …` は、書いた順に続ける",
                "classify C of any exception { A: any exception as Failed, any exception as else, any exception as Lost; }",
                vec![(vec!["a.Failed", "a.Lost"], true)],
            ),
        ];
        t.case("`exceptions`: メンバーのない、名前だけの union は、何も足さない。同じ名前の宣言が、いくつもあれば、先頭に書いたものを指す", || {
            let got = ir("union Empty { }\nexception E;\nmodel E { }\nmodel F { }\nexception F;\nunion U { E; }\nmodel U { }\nunion U { Empty; }\nclassify C of any exception { A: any exception as Empty | E | F | U; }\n");
            assert_eq!(
                classify_named(&got, "C").cases[0].exceptions.as_deref(),
                Some(&["E".to_string(), MISSING_EXCEPTION.to_string(), "E".to_string()][..])
            );
        });
        for (name, written, want) in thrown {
            t.case(name, || {
                let got = ir(&classified(written));
                let found: Vec<(Vec<&str>, bool)> = classify_named(&got, "a.C")
                    .cases
                    .iter()
                    .map(|case| {
                        let exceptions = case.exceptions.as_ref().expect("exceptions");
                        (
                            exceptions.iter().map(String::as_str).collect(),
                            case.rest.expect("rest"),
                        )
                    })
                    .collect();
                assert_eq!(found, want);
            });
        }
        t.case("例外の分類でないケースは、`exceptions` と `rest` を持たない。`any exception as …` を書いても、持たない", || {
            let got = ir(&classified("classify C of M { A: any exception as Failed; B; }"));
            let found = classify_named(&got, "a.C");
            assert!(found.cases.iter().all(|case| case.exceptions.is_none() && case.rest.is_none()));
            assert!(found.cases[0].as_.is_empty());
        });
        let decided: Vec<(&str, DecidedBy, Option<&str>)> = vec![
            ("classify C of never { A; B; }", DecidedBy::None, None),
            (
                "classify C of never { A: M? as M; B: M? as none; }",
                DecidedBy::None,
                Some("B"),
            ),
            (
                "classify C of any exception { A; B: M as M; }",
                DecidedBy::Type,
                None,
            ),
            (
                "classify C of M? { Has: M? as M; Lacks: M? as none; }",
                DecidedBy::Type,
                Some("Lacks"),
            ),
            (
                "classify C of M? { Has: M? as M; Lacks: M? as else; }",
                DecidedBy::Type,
                None,
            ),
            (
                "classify C of Page { A: Page as M; B: Page as N; D: Page as O; }",
                DecidedBy::Type,
                None,
            ),
            (
                "classify C of Page { A: Page as M, Page as M; B: Page as N; }",
                DecidedBy::Type,
                None,
            ),
            (
                "classify C of find { Found: find as M; NotFound: find as else; }",
                DecidedBy::Type,
                None,
            ),
            (
                "classify C of token { In: token as string; Out: token as else; }",
                DecidedBy::Type,
                None,
            ),
            (
                "classify C of boolean { Yes: boolean as true; No: boolean as false; }",
                DecidedBy::Type,
                None,
            ),
            ("classify C of M { A; B; }", DecidedBy::Predicate, None),
            (
                "classify C of M? { Has: M? as M; Odd; Lacks: M? as none; }",
                DecidedBy::Predicate,
                Some("Lacks"),
            ),
            (
                "classify C of M? { Has: M? as M, M? as N; Lacks: M? as none; }",
                DecidedBy::Predicate,
                Some("Lacks"),
            ),
            (
                "classify C of Page { A: Page as M; B: Page as M; }",
                DecidedBy::Predicate,
                None,
            ),
            (
                "classify C of Page { A: Page as M; B: Page as N; D: Page as M; }",
                DecidedBy::Predicate,
                None,
            ),
            (
                "classify C of p, q { A: p as M; B: p as else; }",
                DecidedBy::Predicate,
                None,
            ),
            (
                "classify C of carts, Nope { A: carts as else; }",
                DecidedBy::Predicate,
                None,
            ),
            (
                "classify C of M? { A: M? as none; B: M? as none; }",
                DecidedBy::Type,
                Some("A"),
            ),
            (
                "classify C of token { A: token as string; B: other as string; }",
                DecidedBy::Predicate,
                None,
            ),
        ];
        t.case("`decidedBy`: 等しいかを比べるのは、`as T` の `type` だけ。`as else` の `type` は、比べない", || {
            let got = ir(&classified("union Rec { Again: Rec; Other: M; More: N; }\n  classify C of Rec { A: Rec as Rec; R: Rec as else; }\n  classify D of Rec { R: Rec as else; A: Rec as Rec; }"));
            assert_eq!(typings(classify_named(&got, "a.C"))[1], [(None, NarrowBy::Else, ref_type("a.Rec"))]);
            assert_eq!(classify_named(&got, "a.C").decided_by, DecidedBy::Type);
            assert_eq!(classify_named(&got, "a.D").decided_by, DecidedBy::Type);
        });
        t.case("同じ名前の宣言が、いくつもあれば、`S` の指す宣言は、先頭に書いたもの: 先頭が model なら、後ろの union のアームは、見ない", || {
            let got = ir("model M { }\nmodel N { }\nmodel Page { }\nunion Page { Ready: M; Missing: N; }\nclassify C of Page { A: Page as M; R: Page as else; }\n");
            assert_eq!(
                typings(classify_named(&got, "C")),
                [
                    [(None, NarrowBy::Predicate, ref_type("M"))],
                    [(None, NarrowBy::Else, ref_type("Page"))]
                ]
            );
        });
        t.case("`export` だけを書いた classify の `span` は、`export` から。`X as none` の `span` は、`none` まで", || {
            let content = "model M { }\nexport classify C of M? { A: M? as none; }\n";
            let got = ir(content);
            let found = classify_named(&got, "C");
            assert_eq!(found.span, span_of(PATH, content, "export classify C of M? { A: M? as none; }"));
            assert_eq!(found.cases[0].as_[0].span, span_of(PATH, content, "M? as none"));
        });
        t.case("同じ名前の state が、いくつもあれば、`S` は、先頭に書いたものの `type`", || {
            let got = ir("model M { }\nstate s: nullable<string>;\nstate s: single<M>;\nclassify C of s { A: s as string; }\n");
            assert_eq!(
                typings(classify_named(&got, "C")),
                [[(Some("s"), NarrowBy::Presence, core_type(CoreName::String))]]
            );
        });
        let labels = [
            "対象のない分類は、`none`",
            "対象のない分類は、`as` を書いても、`none`",
            "例外の分類は、`type`",
            "三つの条件を満たす（`presence` と `none`）",
            "三つの条件を満たす（`presence` と `else`）",
            "三つの条件を満たす（`variant`）",
            "一つのケースの中の、等しい `type` は、かまわない",
            "三つの条件を満たす（op の分類）",
            "三つの条件を満たす（state が一つの、状態の分類）",
            "三つの条件を満たす（`literal`）",
            "どのケースにも、`as` がない",
            "`as` のないケースが、一つある",
            "`predicate` の `as` がある",
            "別のケースに、等しい `type` がある",
            "離れたケースに、等しい `type` がある",
            "対象の state が、二つ",
            "対象が、二つ（一つは、代わり）",
            "`as none` が二つ: `absent` は、最初のケース",
            "`state` が違っても、別のケースに、等しい `type` がある",
        ];
        assert_eq!(decided.len(), labels.len());
        for ((written, decided_by, absent), label) in decided.into_iter().zip(labels) {
            t.case(
                &format!("`decidedBy` と `absent`: {label}: {written}"),
                || {
                    let got = ir(&classified(written));
                    let found = classify_named(&got, "a.C");
                    assert_eq!(found.decided_by, decided_by);
                    assert_eq!(found.absent.as_deref(), absent);
                },
            );
        }
        t.case(
            "同じ名前のケースは、どちらも入る。ケースは、書いた順",
            || {
                let got = ir("classify C of string { B; A; B; }\n");
                let names: Vec<&str> = classify_named(&got, "C")
                    .cases
                    .iter()
                    .map(|case| case.name.as_str())
                    .collect();
                assert_eq!(names, ["B", "A", "B"]);
            },
        );
        t.case(
            "classify は、`decls` に、書いた順に入る。語彙のファイルの classify も、入る",
            || {
                let got = analyzed(
                    &[(
                        PATH,
                        "model M { }\nclassify Kind of M { A; }\nexception E;\n",
                    )],
                    &[(
                        HTTP,
                        "namespace http { classify Status of int { Ok; Bad; } }\n",
                    )],
                );
                assert_eq!(got.diagnostics, []);
                assert_eq!(decl_names(&got.program, ""), ["M", "Kind", "E"]);
                assert_eq!(decl_names(&got.program, "http"), ["http.Status"]);
                assert_eq!(classify_named(&got.program, "http.Status").span.file, HTTP);
            },
        );
    }

    fn analyzer_req44(&self, t: &mut Suite) {
        // 行ごとの、`code` の診断の、始まりの桁と、長さ
        fn found(content: &str, code: &str) -> Vec<(i64, i64, i64)> {
            parse_with(&[(PATH, content)], &[])
                .iter()
                .filter(|d| d.code == code)
                .map(|d| {
                    let range = d.range.as_ref().expect("a range");
                    (
                        range.start.line,
                        range.start.col,
                        range.end.col - range.start.col,
                    )
                })
                .collect()
        }
        type Spots = Vec<(i64, i64, i64)>;
        let cases: Vec<(&str, &str, Spots)> = vec![
            (
                "対象が二つ以上: state を指さない型の式それぞれ。位置は、最初の字句",
                "classify C of carts, M, find, M[], list<M>, token { A; }",
                vec![(19, 24, 1), (19, 27, 4), (19, 33, 1), (19, 38, 4)],
            ),
            (
                "対象が二つ以上: 前に書いた型の式と、同じ state を指すもの",
                "classify C of carts, token, carts, a.carts { A; }",
                vec![(19, 31, 5), (19, 38, 7)],
            ),
            (
                "対象が一つ: 名前だけで、状態の分類を指すもの。値の分類と、op の分類を指すものは、`CLS_REQ3` にしない",
                "classify V of M { A; }\n  classify S of carts { A; }\n  classify C of V { A; }\n  classify D of S { A; }\n  classify E of V? { A; }\n  classify W of carts, token { A; }\n  classify F of W { A; }\n  classify O of find { A; }\n  classify G of O { A; }\n  classify P of M, N { A; }\n  classify H of P { A; }",
                vec![(22, 17, 1), (25, 17, 1), (28, 17, 1), (28, 20, 1), (29, 17, 1)],
            ),
            (
                "別の名前空間の state は、対象が一つでも、二つ以上でも",
                "classify C of b.far { A; }\n  classify D of carts, b.far { A; }",
                vec![(19, 17, 5), (20, 24, 5)],
            ),
            (
                "一つの型の式が、二つの行に当たっても、診断は一つ",
                "classify C of b.far, b.far { A; }",
                vec![(19, 17, 5), (19, 24, 5)],
            ),
            (
                "対象が一つなら、state、型、fn は、診断にしない。`never` と `any exception` も",
                "classify C of carts { A; }\n  classify D of M[] { A; }\n  classify E of find { A; }\n  classify F of never { A; }\n  classify G of any exception { A; }\n  classify H of carts, token { A; }",
                vec![],
            ),
            (
                "指す宣言が一つに決まらない名前だけの型の式は、診断にしない。名前だけでなければ、する",
                "classify C of carts, Nope, Nope[] { A; }",
                vec![(19, 30, 4)],
            ),
            (
                "名前空間を指す名前と、宣言の先を辿る名前は、どの宣言も指さない名前として、表に当てる",
                "classify C of carts, b, M.id { A; }",
                vec![(19, 24, 1), (19, 27, 4)],
            ),
        ];
        for (name, written, want) in cases {
            t.case(name, || {
                assert_eq!(found(&classified(written), SUBJECT), want);
            });
        }
        t.case("頭に誤りのある宣言を指す名前だけの型の式は、診断にしない", || {
            assert_eq!(
                found("state ok: single<string>;\nstate broken single<string>;\nclassify C of ok, broken { A; }\n", SUBJECT),
                []
            );
        });
        t.case("値の分類、op の分類、`of never`、`of any exception` の classify を、名前だけで書いた対象は、`RES_REQ4`", || {
            let spec = "model M { }\nfn find(): M?;\nclassify V of M { A; }\nclassify O of find { A; }\nclassify N of never { A; }\nclassify X of any exception { A; }\nclassify C1 of V { A; }\nclassify C2 of O { A; }\nclassify C3 of N { A; }\nclassify C4 of X { A; }\n";
            assert_eq!(found(spec, REJECTED), [(7, 16, 1), (8, 16, 1), (9, 16, 1), (10, 16, 1)]);
            assert_eq!(found(spec, SUBJECT), []);
        });
        t.case(
            "頭に誤りのある classify を、名前だけで書いた対象は、診断にしない",
            || {
                let spec =
                    "state s: single<string>;\nclassify B s { A; }\nclassify C of B { A; }\n";
                assert_eq!(found(spec, REJECTED), []);
                assert_eq!(found(spec, SUBJECT), []);
            },
        );
        t.case("同じ名前の classify が、いくつもあれば、状態の分類かは、先頭に書いたもので決まる", || {
            let spec = "state s: single<string>;\nmodel M { }\nclassify X of M { A; }\nclassify X of s { A; }\nclassify Y of s { A; }\nclassify Y of M { A; }\nclassify C of X { A; }\nclassify D of Y { A; }\n";
            assert_eq!(found(spec, REJECTED), [(7, 15, 1)]);
            assert_eq!(found(spec, SUBJECT), [(8, 15, 1)]);
        });
        t.case("`RES_REQ2` の診断のある名前だけの型の式は、診断にしない", || {
            let spec = "namespace a {\n  fn x(): void;\n  namespace x { state Y: single<string>; }\n}\nnamespace b {\n  state t: single<string>;\n  classify C of t, a.x.Y { A; }\n}\n";
            assert_eq!(found(spec, AMBIGUOUS), [(7, 20, 5)]);
            assert_eq!(found(spec, SUBJECT), []);
        });
        t.case("ファイルの直下の state は、名前空間の classify と、違う所に書いた state", || {
            assert_eq!(
                found("state top: single<string>;\nnamespace a {\n  classify C of top { A; }\n}\nclassify D of top { A; }\n", SUBJECT),
                [(3, 17, 3)]
            );
        });
        t.case("同じ名前の宣言が、いくつもあれば、名前の指す宣言は、先頭に書いたもの", || {
            assert_eq!(
                found("state s: single<string>;\nmodel s { }\nmodel t { }\nstate t: single<string>;\nstate u: single<string>;\nclassify C of u, s, t { A; }\n", SUBJECT),
                [(6, 21, 1)]
            );
        });
        t.case(
            "語彙のファイルの classify も、見る。診断の並びは、exception の形の診断の後ろで、ファイルの順、宣言の順、書いた順",
            || {
                let got = parse_with(
                    &[(PATH, "model M { }\nmodel N { }\nnamespace a { classify P of M, N { A; } }\nclassify Q of N, M { A; }\nexception X: string { return \"x\"; }\n")],
                    &[(HTTP, "namespace http { model R { } classify V of R, R { A; } }\n")],
                );
                let found: Vec<(&str, Option<&str>, i64, i64)> = got
                    .iter()
                    .map(|d| {
                        let start = &d.range.as_ref().expect("a range").start;
                        (d.code.as_str(), d.file.as_deref(), start.line, start.col)
                    })
                    .collect();
                assert_eq!(
                    found,
                    [
                        (SHAPED, Some(PATH), 5, 14),
                        (SUBJECT, Some(PATH), 4, 15),
                        (SUBJECT, Some(PATH), 4, 18),
                        (SUBJECT, Some(PATH), 3, 29),
                        (SUBJECT, Some(PATH), 3, 32),
                        (SUBJECT, Some(HTTP), 1, 44),
                        (SUBJECT, Some(HTTP), 1, 47),
                    ]
                );
            },
        );
        t.case(
            "診断は、重さが error で、メッセージを持つ",
            || {
                let got = parse_with(
                    &[(
                        PATH,
                        "model M { }\nmodel N { }\nclassify C of M, N { A; }\n",
                    )],
                    &[],
                );
                assert_eq!(got.len(), 2, "{got:?}");
                assert!(got.iter().all(|d| d.severity == Severity::Error
                    && d.code == SUBJECT
                    && !d.message.is_empty()));
            },
        );
    }

    fn analyzer_req45(&self, t: &mut Suite) {
        t.case("戻り値を書かない fn、戻り値が `void`、`never` の fn を対象にした classify: 位置は、対象の名前", || {
            assert_diagnostics(
                "exception E;\nfn run();\nfn run2(): void;\nfn fail(): never throws E;\nfn find(): string;\nnamespace b { fn quiet(); }\nclassify A1 of run { X; }\nclassify A2 of run2 { X; }\nclassify A3 of fail { X; }\nclassify A4 of b.quiet { X; }\nclassify A5 of find { X; }\n",
                &[
                    spans(VALUELESS, 7, 16, 3),
                    spans(VALUELESS, 8, 16, 4),
                    spans(VALUELESS, 9, 16, 4),
                    spans(VALUELESS, 10, 16, 7),
                ],
            );
        });
        t.case("fn を、名前だけで、一つ書いた対象だけを見る", || {
            let got = parse_with(
                &[(PATH, "state s: single<string>;\nfn run();\nread fn peek(): void reads s;\nclassify A of run, s { X; }\nclassify B of run? { X; }\nclassify D of peek { X; }\n")],
                &[],
            );
            assert!(got.iter().all(|d| d.code != "SYN_REQ3"), "{got:?}");
            assert!(got.iter().all(|d| d.code != VALUELESS), "{got:?}");
        });
        t.case(
            "頭に誤りのある fn を指す対象は、診断にしない",
            || {
                let got = parse_with(
                    &[(PATH, "fn broken(: ;\nclassify A of broken { X; }\n")],
                    &[],
                );
                assert!(got.iter().any(|d| d.code == "SYN_REQ3"), "{got:?}");
                assert!(got.iter().all(|d| d.code != VALUELESS), "{got:?}");
            },
        );
        t.case("同じ名前の宣言が、いくつもあれば、名前の指す宣言は、先頭に書いたもの", || {
            let got = parse_with(
                &[(PATH, "fn f(): string;\nfn f();\nfn g();\nfn g(): string;\nclassify A of f { X; }\nclassify B of g { X; }\n")],
                &[],
            );
            let lines: Vec<i64> = got
                .iter()
                .filter(|d| d.code == VALUELESS)
                .map(|d| d.range.as_ref().expect("a range").start.line)
                .collect();
            assert_eq!(lines, [6]);
        });
        t.case("診断の並びは、対象の診断の後ろ。重さは error で、メッセージを持つ", || {
            let got = parse_with(
                &[(PATH, "fn run();\nmodel M { }\nclassify A of run { X; }\nclassify B of M, M { X; }\n")],
                &[],
            );
            assert_eq!(codes(&got), [SUBJECT, SUBJECT, VALUELESS]);
            assert_eq!(got[2].severity, Severity::Error);
            assert!(!got[2].message.is_empty());
        });
    }

    fn analyzer_req46(&self, t: &mut Suite) {
        // `CLS_REQ5` の診断の、行と、始まりの桁と、長さ
        fn found(content: &str) -> Vec<(i64, i64, i64)> {
            parse_with(&[(PATH, content)], &[])
                .iter()
                .filter(|d| d.code == STRAY)
                .map(|d| {
                    let range = d.range.as_ref().expect("a range");
                    (
                        range.start.line,
                        range.start.col,
                        range.end.col - range.start.col,
                    )
                })
                .collect()
        }
        type Spots = Vec<(i64, i64, i64)>;
        let cases: Vec<(&str, &str, Spots)> = vec![
            (
                "値の分類: `X` を写した型が、対象の型と等しくなければ、診断。位置は、`X` の最初の字句",
                "classify C of M? { A: M as M; B: M? as M; D: nullable<M> as M; E: find as M; F: list<M> as M; }",
                vec![(19, 25, 1), (19, 69, 4), (19, 83, 4)],
            ),
            (
                "op の分類: `X` が、名前だけで、その op を指さなければ、診断",
                "classify C of find { A: find as M; B: quiet as M; D: M? as M; E: a.find as M; F: find? as M; }",
                vec![(19, 41, 5), (19, 56, 1), (19, 84, 4)],
            ),
            (
                "状態の分類: `X` が、名前だけで、対象の state のどれかを指さなければ、診断",
                "classify C of token, p { A: token as string, p as M; B: other as string; D: string? as string; E: a.p as M; F: token? as string; }",
                vec![(19, 59, 5), (19, 79, 6), (19, 114, 5)],
            ),
            (
                "`X` を写した型と、対象の型の等しさは、`CaseType` の `cases` の順によらない",
                "classify K of M { P; Q; }\n  classify C of M on K.P | K.Q { A: M on K.Q | K.P as M on K.P; B: M on K.P as M on K.P; }",
                vec![(20, 68, 1)],
            ),
            (
                "`as else` と `as none` の `X` も、見る",
                "classify C of find { A: find as M; B: quiet as else; }\n  classify D of M? { A: M? as M; B: M as none; }",
                vec![(19, 41, 5), (20, 37, 1)],
            ),
            (
                "同じケースの、前の、対象である `X` と、同じ対象なら、診断。別のケースは、数えない",
                "classify C of find { A: find as M, find as M, find as else; B: find as M; }\n  classify D of M? { A: M? as M, nullable<M> as none; }",
                vec![(19, 38, 4), (19, 49, 4), (20, 34, 8)],
            ),
            (
                "状態の分類では、同じ state を指す `X` が、同じ対象",
                "classify C of token, p { A: token as string, p as M, token as else, a.p as M; }",
                vec![(19, 56, 5), (19, 71, 3)],
            ),
            (
                "対象でない `X` は、前の `X` に数えない",
                "classify C of find { A: quiet as M, find as M; }",
                vec![(19, 27, 5)],
            ),
            (
                "指す宣言が一つに決まらない名前の `X` は、診断にせず、前の `X` にも数えない",
                "classify C of find { A: Nope as M, find as M; }\n  classify D of M? { A: Nope? as M, nullable<Nope> as M; }\n  classify E of token { A: Nope as string; }",
                vec![],
            ),
            (
                "対象の型が、代わりを含む値の分類の `X` は、診断にしない",
                "classify C of Nope? { A: M as M; }\n  classify D of Failed { A: M as M; }",
                vec![],
            ),
            (
                "対象の state に、代わりのある状態の分類の `X` は、診断にしない",
                "classify C of carts, M { A: M as M, find as M; }",
                vec![],
            ),
            (
                "名前空間を指す名前と、宣言の先を辿る名前の `X` は、対象でない",
                "classify C of carts { A: M.id as M, b as M; }\n  classify D of M? { A: M.id as M; }",
                vec![(19, 28, 4), (19, 39, 1), (20, 25, 4)],
            ),
            (
                "対象が `never` か `any exception` の classify の `X` は、見ない",
                "classify C of never { A: M as M; }\n  classify D of any exception { A: M as M; }",
                vec![],
            ),
        ];
        for (name, written, want) in cases {
            t.case(name, || {
                assert_eq!(found(&classified(written)), want);
            });
        }
        t.case("頭に誤りのある宣言を指す名前の `X` は、診断にしない", || {
            assert_eq!(
                found("state ok: single<string>;\nstate broken single<string>;\nclassify C of ok { A: broken as string; }\n"),
                []
            );
        });
        t.case("診断の並びは、対象の fn の診断の後ろで、宣言の順、書いた順。重さは error で、メッセージを持つ", || {
            let got = parse_with(
                &[(PATH, "fn run();\nmodel M { }\nnamespace a { classify P of M { A: string as M; } }\nclassify A of run { X: M as M, string as M; }\n")],
                &[],
            );
            let found: Vec<(&str, i64, i64)> = got
                .iter()
                .map(|d| {
                    let start = &d.range.as_ref().expect("a range").start;
                    (d.code.as_str(), start.line, start.col)
                })
                .collect();
            assert_eq!(
                found,
                [(VALUELESS, 4, 15), (STRAY, 4, 24), (STRAY, 4, 32), (STRAY, 3, 36)]
            );
            assert!(got.iter().all(|d| d.severity == Severity::Error && !d.message.is_empty()));
        });
    }

    fn analyzer_req47(&self, t: &mut Suite) {
        type Lines = Vec<i64>;
        let cases: Vec<(&str, &str, Lines)> = vec![
            (
                "書ける classify: ない側、残りのアーム、同じ型の `presence` を二度、`boolean` の片方",
                "classify A of M? { Has: M? as M; Lacks: M? as else; }\n  classify B of find { Has: find as M; Lacks: find as else; }\n  classify D of token { In: token as string; Out: token as else; }\n  classify E of Page { R: Page as M; Rest: Page as else; }\n  classify F of Page { Rest: Page as else; R: Page as M; S: Page as N; }\n  classify G of M? { D1: M? as M; D2: M? as M; Rest: M? as else; }\n  classify H of find { D1: find as M; D2: find as M; Rest: find as else; }\n  classify I of boolean { Yes: boolean as true; Rest: boolean as else; }\n  classify L of boolean { No: boolean as false; Rest: boolean as else; }\n  classify J of boolean? { Yes: boolean? as true; No: boolean? as false; Rest: boolean? as else; }\n  classify K of p { R: p as M; Rest: p as else; }",
                vec![],
            ),
            (
                "対象の型の式が、二つ以上の、状態の分類",
                "classify C of token, other { A: token as string, other as string; B: token as else; }",
                vec![19],
            ),
            (
                "ほかのケースが、一つもない。残りのケースは、ほかのケースに数えない",
                "classify C of M? { Rest: M? as else; }\n  classify D of M? { R1: M? as else; R2: M? as else; }",
                vec![19, 20, 20],
            ),
            (
                "`as none` を書いたケースがある",
                "classify C of M? { Has: M? as M; Gone: M? as none; Rest: M? as else; }",
                vec![19],
            ),
            (
                "ほかのケースに、`as` を一つも持たないものがある",
                "classify C of M? { Has; Rest: M? as else; }\n  classify D of M? { Has: M? as M; Odd; Rest: M? as else; }",
                vec![19, 20],
            ),
            (
                "ほかのケースの `as T` に、`by` が `predicate` のものがある",
                "classify C of M? { A: M? as N; Rest: M? as else; }\n  classify D of M { A: M as M; Rest: M as else; }",
                vec![19, 20],
            ),
            (
                "ほかのケースの二つが、等しい型の `as T` を持つ: `variant` と、状態の分類の `presence`",
                "classify C of Page { A: Page as M; B: Page as M; Rest: Page as else; }\n  classify D of token { A: token as string; B: token as string; Rest: token as else; }",
                vec![19, 20],
            ),
            (
                "union の、どのアームの型も、ほかのケースが書いている",
                "classify C of Page { A: Page as M; B: Page as N; D: Page as O; Rest: Page as else; }\n  classify D of p { A: p as M; B: p as N; D: p as O; Rest: p as else; }",
                vec![19, 20],
            ),
            (
                "`boolean` の対象で、`true` と `false` を、どちらも書いている",
                "classify C of boolean { Y: boolean as true; N: boolean as false; Rest: boolean as else; }",
                vec![19],
            ),
            (
                "見ない classify: 対象が `never` か `any exception`",
                "classify C of never { A: M as else; }\n  classify D of any exception { A: M as else; }",
                vec![],
            ),
            (
                "見ない classify: 対象の型か、`as T` の型が、代わりを含む",
                "classify C of Nope? { Rest: Nope? as else; }\n  classify D of M? { A: M? as Nope; Rest: M? as else; }\n  classify E of quiet { Rest: quiet as else; }\n  classify F of token, M { A: token as else; }",
                vec![],
            ),
            (
                "見ない classify: `as else` の型（残りの型）が、代わりを含む",
                "union U { A: Nope; }\n  classify C of U { Rest: U as else; }\n  classify D of token { Rest: M as else; }",
                vec![],
            ),
            (
                "二つ以上の行に当たっても、診断は一つ",
                "classify C of M? { Gone: M? as none; Rest: M? as else; }",
                vec![19],
            ),
            (
                "見ない classify: 対象を分けられないリテラルの型の `as T` を持つ",
                "classify C of string { A: string as \"abc\"; Rest: string as else; }\n  classify D of boolean { A: boolean as 1; Rest: boolean as else; }",
                vec![],
            ),
        ];
        for (name, written, want) in cases {
            t.case(name, || {
                assert_eq!(lines_of(&classified(written), REST), want);
            });
        }
        t.case("位置は、`else`。重さは error", || {
            let got = parse_with(
                &[(PATH, &classified("classify C of M? { Rest: M? as else; }"))],
                &[],
            );
            let found: Vec<_> = got.iter().filter(|d| d.code == REST).collect();
            assert_eq!(found.len(), 1, "{got:?}");
            let range = found[0].range.as_ref().expect("a range");
            assert_eq!(
                (range.start.line, range.start.col, range.end.col),
                (19, 34, 38)
            );
            assert!(found[0].severity == Severity::Error && !found[0].message.is_empty());
        });
        t.case("語彙のファイルの classify も見る", || {
            let got = parse_with(
                &[],
                &[(
                    PATH,
                    "model M { }\nclassify C of M? { Rest: M? as else; }\n",
                )],
            );
            assert_eq!(got.iter().filter(|d| d.code == REST).count(), 1, "{got:?}");
        });
        t.case("診断の並び: `CLS_REQ5`、`CLS_REQ6`、`CLS_REQ11` の後ろ。一つの classify の中は、`CLS_REQ8` と合わせて、書いた順", || {
            let got = parse_with(
                &[(PATH, "model M { }\nmodel N { }\nclassify A of M { R: M as else; G: M as none; R2: M as else; }\nclassify B of M? { R: M? as else; X: N as N; }\n")],
                &[],
            );
            let found: Vec<(&str, i64)> = got
                .iter()
                .map(|d| (d.code.as_str(), d.range.as_ref().expect("a range").start.line))
                .collect();
            assert_eq!(
                found,
                [(STRAY, 4), (NARROWED, 4), (REST, 3), (NONE_CASE, 3), (REST, 3), (REST, 4)]
            );
        });
    }

    fn analyzer_req48(&self, t: &mut Suite) {
        type Lines = Vec<i64>;
        let cases: Vec<(&str, &str, Lines)> = vec![
            (
                "書ける classify: 値か op の分類で、ほかのケースが、どれも `presence`",
                "classify A of M? { Has: M? as M; Gone: M? as none; }\n  classify B of find { Gone: find as none; Has: find as M; }\n  classify D of M? { D1: M? as M; D2: M? as M; Gone: M? as none; }",
                vec![],
            ),
            (
                "状態の分類",
                "classify C of token { In: token as string; Out: token as none; }",
                vec![19],
            ),
            (
                "対象の型が、`OptionalType` でなく、ほかのケースが、`presence` にならない",
                "classify C of M { Has: M as M; Gone: M as none; }",
                vec![19],
            ),
            (
                "ほかのケースが、一つもない。残りのケースと、`as none` のケースは、ほかのケースに数えない",
                "classify C of M? { Gone: M? as none; }\n  classify D of M? { Rest: M? as else; Gone: M? as none; }\n  classify E of M? { G1: M? as none; G2: M? as none; }",
                vec![19, 20, 21, 21],
            ),
            (
                "ほかのケースに、`as T` を持たないものか、`by` が `presence` でない `as T` がある",
                "classify C of M? { Has; Gone: M? as none; }\n  classify D of M? { A: M? as N; Gone: M? as none; }\n  classify E of boolean? { Y: boolean? as true; N: boolean? as false; Gone: boolean? as none; }",
                vec![19, 20, 21],
            ),
            (
                "残りのケースがあっても、ほかのケースが、どれも `presence` なら、書ける",
                "classify C of M? { Has: M? as M; Gone: M? as none; Rest: M? as else; }",
                vec![],
            ),
            (
                "見ない classify: 対象が `never` か `any exception`、代わりを含む型、対象を分けられないリテラルの型",
                "classify C of never { A: M as none; }\n  classify D of any exception { A: M as none; }\n  classify E of quiet { Gone: quiet as none; }\n  classify F of M? { A: M? as Nope; Gone: M? as none; }\n  classify G of string? { A: string? as \"abc\"; Gone: string? as none; }\n  union V { A: M; B: Nope; }\n  classify H of V { A: V as M; Gone: V as none; }",
                vec![],
            ),
        ];
        for (name, written, want) in cases {
            t.case(name, || {
                assert_eq!(lines_of(&classified(written), NONE_CASE), want);
            });
        }
        t.case("位置は、`none`。重さは error", || {
            let got = parse_with(
                &[(PATH, &classified("classify C of M? { Gone: M? as none; }"))],
                &[],
            );
            let found: Vec<_> = got.iter().filter(|d| d.code == NONE_CASE).collect();
            assert_eq!(found.len(), 1, "{got:?}");
            let range = found[0].range.as_ref().expect("a range");
            assert_eq!(
                (range.start.line, range.start.col, range.end.col),
                (19, 34, 38)
            );
            assert!(found[0].severity == Severity::Error && !found[0].message.is_empty());
        });
        t.case("語彙のファイルの classify も見る", || {
            let got = parse_with(
                &[],
                &[(PATH, "model M { }\nclassify C of M { Gone: M as none; }\n")],
            );
            assert_eq!(
                got.iter().filter(|d| d.code == NONE_CASE).count(),
                1,
                "{got:?}"
            );
        });
    }

    fn analyzer_req49(&self, t: &mut Suite) {
        type Pairs = Vec<(&'static str, &'static str)>;
        let cases: Vec<(&str, Pairs, bool)> = vec![
            ("等しい型", vec![("M", "M"), ("string?", "string?"), ("M[]", "M[]")], true),
            (
                "代わりを含む型は、どちらの側でも、部分集合",
                vec![("Nope", "M"), ("M", "Nope"), ("M?", "Nope[]"), ("Holed", "M"), ("M", "Lost")],
                true,
            ),
            (
                "scalar は、`base` を辿った先の型の部分集合。逆は、言えない",
                vec![("string", "Email"), ("string", "Work"), ("Email", "Work"), ("Element", "Button")],
                true,
            ),
            (
                "scalar の元の型は、その scalar の部分集合でない。別の scalar も",
                vec![("Email", "string"), ("Work", "Email"), ("Button", "Element"), ("Email", "Element")],
                false,
            ),
            (
                "リテラルの型は、その値の核の型の部分集合。整数のリテラルは、`int` と `float`",
                vec![
                    ("string", "\"a\""),
                    ("int", "1"),
                    ("float", "1"),
                    ("float", "1.5"),
                    ("boolean", "true"),
                ],
                true,
            ),
            (
                "整数のリテラルの型は、同じ値の、小数のリテラルの型の部分集合",
                vec![("1.0", "1"), ("-2.0", "-2")],
                true,
            ),
            (
                "リテラルの型どうしの、部分集合でない組: 違う値、小数から整数、別の種類",
                vec![("2.0", "1"), ("1", "1.0"), ("\"1\"", "1"), ("1.5", "1")],
                false,
            ),
            (
                "リテラルの型は、別の核の型と、scalar の部分集合でない",
                vec![("int", "1.5"), ("int", "\"a\""), ("boolean", "1"), ("string", "1"), ("Email", "\"a\"")],
                false,
            ),
            (
                "`unknown` の部分集合: 核の型、リテラルの型、model、アームを持つ union、元を辿って着く scalar、それらの配列",
                vec![
                    ("unknown", "string"),
                    ("unknown", "\"a\""),
                    ("unknown", "M"),
                    ("unknown", "Page"),
                    ("unknown", "M[]"),
                    ("unknown[]", "M[]"),
                    ("unknown", "Email"),
                    ("unknown", "Email[]"),
                    ("unknown", "M[][]"),
                ],
                true,
            ),
            (
                "`unknown` の部分集合でない: 省略できる型、元のない ambient の scalar",
                vec![("unknown", "M?"), ("unknown", "Element"), ("unknown", "Button"), ("unknown", "M?[]"), ("unknown", "Element[]")],
                false,
            ),
            (
                "省略できる型の部分集合: 中の型の部分集合",
                vec![("M?", "M"), ("string?", "Email"), ("Page?", "M")],
                true,
            ),
            (
                "省略できる型どうしは、中の型が部分集合",
                vec![("string?", "Email?"), ("unknown?", "string?"), ("M[]?", "M[]?"), ("string?", "\"a\"?")],
                true,
            ),
            (
                "省略できる型どうしの中では、union の行を使わない。省略できる型は、省略できない型の部分集合でない",
                vec![("M?", "N?"), ("Page?", "M?"), ("M", "M?"), ("Email?", "string?")],
                false,
            ),
            ("配列は、中の型が部分集合", vec![("string[]", "Email[]")], true),
            (
                "`base` が輪になった scalar は、回り続けず、部分集合でない",
                vec![("string", "Ring"), ("M", "Loop")],
                false,
            ),
            (
                "配列の中では、union の行を使わない。配列と、配列でない型は、部分集合にならない",
                vec![("Page[]", "M[]"), ("M[]", "M"), ("M", "M[]"), ("M[]", "N[]")],
                false,
            ),
            (
                "アームを持つ union の部分集合: どれかのアームの型と等しい型。配列のアームも",
                vec![("Page", "M"), ("Word", "\"x\""), ("Sev", "\"error\""), ("Outer", "Page"), ("Mixed", "string[]")],
                true,
            ),
            (
                "アームの型の部分集合でも、アームの型と等しくなければ、union の部分集合でない",
                vec![("Outer", "M"), ("Sev", "\"info\""), ("Page", "Sub"), ("Word", "Email"), ("Word", "\"y\""), ("Mixed", "Email[]")],
                false,
            ),
            (
                "`CaseType` は、`of` が部分集合になる型の部分集合",
                vec![("M", "M on K.A"), ("M?", "M on K.A"), ("unknown", "M on K.A"), ("string", "Email on T.P"), ("M[]", "list<M on K.A>")],
                true,
            ),
            (
                "`CaseType` どうし: `classify` が同じで、`cases` が、どれも、相手にあり、`of` が等しい。アームの型とは、`cases` の順によらず、等しい",
                vec![
                    ("M on K.A | K.B", "M on K.A"),
                    ("M on K.B | K.A", "M on K.A | K.B"),
                    ("string on T.P | T.Q", "string on T.P"),
                    ("Tagged", "M on K.B | K.A"),
                ],
                true,
            ),
            (
                "代わりの `classify` を持つ `CaseType` は、どちらの側でも、部分集合",
                vec![("M on Nope.A", "N"), ("N", "M on Nope.A")],
                true,
            ),
            (
                "`CaseType` の部分集合でない: 絞り込まない型、相手にないケース、別の classify、`of` が等しくない型（部分集合でも）",
                vec![
                    ("M on K.A", "M"),
                    ("M on K.A", "M on K.B"),
                    ("M on K.A", "M on K.A | K.B"),
                    ("M on L.A", "M on K.A"),
                    ("Email on T.P", "string on T.P"),
                    ("string on T.P | T.Q", "Email on T.P"),
                    ("N", "M on K.A"),
                ],
                false,
            ),
            (
                "`CaseType` の `of` には、union の行を使わない。アームの型と、ケースの集まりが違えば、union の部分集合でない",
                vec![("Page", "M on K.A"), ("Tagged", "M on K.A")],
                false,
            ),
            (
                "表にない組: 別の model、継承した model と元の model、`int` と `float`",
                vec![("M", "N"), ("M", "Sub"), ("Sub", "M"), ("float", "int")],
                false,
            ),
        ];
        for (name, pairs, subset) in cases {
            t.case(name, || {
                let want: Vec<usize> = if subset {
                    vec![]
                } else {
                    (0..pairs.len()).collect()
                };
                assert_eq!(judged(&pairs, NARROWED), want);
            });
        }
        t.case("同じ名前の宣言が、いくつもあれば、先頭に書いたもの", || {
            let content = "namespace a {\n  scalar E extends string;\n  scalar E extends int;\n  classify C of string { A: string as E; }\n  classify D of int { A: int as E; }\n}\n";
            assert_eq!(lines_of(content, NARROWED), vec![5]);
        });
        t.case("先頭の宣言が、scalar でも、アームを持つ union でもない名前は、その行に当たらない", || {
            let content = "namespace a {\n  model M { }\n  model E { }\n  scalar E extends string;\n  model U { }\n  union U { A: M; }\n  classify C of string { A: string as E; }\n  classify D of U { A: U as M; }\n}\n";
            assert_eq!(lines_of(content, NARROWED), vec![7, 8]);
        });
    }

    fn analyzer_req50(&self, t: &mut Suite) {
        type Lines = Vec<i64>;
        let cases: Vec<(&str, &str, Lines)> = vec![
            (
                "値の分類: `S` は、対象の型",
                "classify A of M? { Has: M? as M; }\n  classify B of M { Other: M as N; }",
                vec![20],
            ),
            (
                "op の分類: `S` は、戻り値の型",
                "classify A of find { Hit: find as M; }\n  classify B of find { Hit: find as N; }",
                vec![20],
            ),
            (
                "状態の分類: `S` は、`X` の指す state の型",
                "classify A of token { In: token as string; }\n  classify B of token { In: token as int; }\n  classify C of p, token { A: p as M, token as string; B: p as string, token as M; }",
                vec![20, 21, 21],
            ),
            (
                "対象でない `X` でも、値の分類の `S` は、対象の型",
                "classify A of M { X: N as N; }",
                vec![19],
            ),
            (
                "`S` が代わり: 状態の分類の、state を指さない `X`。値を返さない `fn` が対象の、op の分類",
                "classify A of p, token { X: M as N; }\n  classify B of quiet { X: quiet as N; }",
                vec![],
            ),
            (
                "見ない classify: 対象が `never` か `any exception`。`as else` と `as none` は、型を持たない",
                "classify A of never { X: M as N; }\n  classify B of any exception { X: any exception as Failed; }\n  classify C of M? { Has: M? as M; Rest: M? as else; }\n  classify D of M? { Has: M? as M; Gone: M? as none; }",
                vec![],
            ),
        ];
        for (name, written, want) in cases {
            t.case(name, || {
                assert_eq!(lines_of(&classified(written), NARROWED), want);
            });
        }
        t.case(
            "位置は、`T` の型の式の、最初の字句。重さは error",
            || {
                let got = parse_with(
                    &[(
                        PATH,
                        &classified("classify C of M { Other: M as string[]; }"),
                    )],
                    &[],
                );
                let found: Vec<_> = got.iter().filter(|d| d.code == NARROWED).collect();
                assert_eq!(found.len(), 1, "{got:?}");
                let range = found[0].range.as_ref().expect("a range");
                assert_eq!(
                    (range.start.line, range.start.col, range.end.col),
                    (19, 33, 39)
                );
                assert!(found[0].severity == Severity::Error && !found[0].message.is_empty());
            },
        );
        t.case("語彙のファイルの classify も見る", || {
            let got = parse_with(
                &[],
                &[(
                    PATH,
                    "model M { }\nmodel N { }\nclassify C of M { Other: M as N; }\n",
                )],
            );
            assert_eq!(
                got.iter().filter(|d| d.code == NARROWED).count(),
                1,
                "{got:?}"
            );
        });
        t.case("並び: `CLS_REQ5` の後ろ、`CLS_REQ7` の前。一つの classify の中は、`CLS_REQ11` と合わせて、書いた順", || {
            let got = parse_with(
                &[(
                    PATH,
                    &classified("classify R of M { B; Rest: M as else; }\n  classify C of string { A: N as \"abc\", string as 1; B: string as \"x\"; }"),
                )],
                &[],
            );
            let codes: Vec<(&str, i64)> = got
                .iter()
                .map(|d| (d.code.as_str(), d.range.as_ref().expect("a range").start.line))
                .collect();
            assert_eq!(
                codes,
                [(STRAY, 20), (UNDIVIDED, 20), (NARROWED, 20), (UNDIVIDED, 20), (REST, 19)]
            );
        });
    }

    fn analyzer_req51(&self, t: &mut Suite) {
        t.case(
            "開いた型は、リテラルの型で分けられない",
            || {
                let pairs = [
                    ("string", "\"abc\""),
                    ("int", "0"),
                    ("float", "0.5"),
                    ("string?", "\"abc\""),
                    ("unknown", "true"),
                ];
                assert_eq!(judged(&pairs, UNDIVIDED), [0, 1, 2, 3, 4]);
            },
        );
        t.case(
            "`boolean` と、その値のアームを持つ union は、分けられる。リテラルでない型は、見ない",
            || {
                let pairs = [
                    ("boolean", "true"),
                    ("boolean?", "false"),
                    ("Sev", "\"error\""),
                    ("Word", "\"x\""),
                    ("string", "Email"),
                ];
                assert_eq!(judged(&pairs, UNDIVIDED), Vec::<usize>::new());
            },
        );
        t.case(
            "`CLS_REQ6` の診断になるリテラルの型は、診断にしない",
            || {
                let pairs = [
                    ("boolean", "1"),
                    ("Sev", "\"info\""),
                    ("M", "\"a\""),
                    ("Word", "\"y\""),
                ];
                assert_eq!(judged(&pairs, UNDIVIDED), Vec::<usize>::new());
                assert_eq!(judged(&pairs, NARROWED), [0, 1, 2, 3]);
            },
        );
        t.case(
            "`S` が、代わりを含めば、診断にしない",
            || {
                let pairs = [("Nope", "\"a\""), ("Nope?", "1")];
                assert_eq!(judged(&pairs, UNDIVIDED), Vec::<usize>::new());
            },
        );
        t.case("状態の分類の `S` は、`X` の指す state の型。見ない classify は、`CLS_REQ6` と同じ", || {
            let written = "classify A of token { In: token as \"a\"; }\n  classify B of never { X: M as \"a\"; }";
            assert_eq!(lines_of(&classified(written), UNDIVIDED), vec![19]);
        });
        t.case(
            "位置は、`T` の型の式の、最初の字句。重さは error",
            || {
                let got = parse_with(
                    &[(
                        PATH,
                        &classified("classify C of string { Abc: string as \"abc\"; }"),
                    )],
                    &[],
                );
                let found: Vec<_> = got.iter().filter(|d| d.code == UNDIVIDED).collect();
                assert_eq!(found.len(), 1, "{got:?}");
                let range = found[0].range.as_ref().expect("a range");
                assert_eq!(
                    (range.start.line, range.start.col, range.end.col),
                    (19, 41, 46)
                );
                assert!(found[0].severity == Severity::Error && !found[0].message.is_empty());
            },
        );
        t.case("語彙のファイルの classify も見る", || {
            let got = parse_with(
                &[],
                &[(PATH, "classify C of string { A: string as \"a\"; }\n")],
            );
            assert_eq!(
                got.iter().filter(|d| d.code == UNDIVIDED).count(),
                1,
                "{got:?}"
            );
        });
    }
    fn analyzer_req52(&self, t: &mut Suite) {
        t.case(
            "`name`、`span`（説明のコメントは、入らない）、`type`。`decorators` は、空で、`project` は、持たない",
            || {
                let ambient = "ambient limit: M?;";
                let content = format!(
                    "namespace a {{\n  model M {{ id: string; }}\n  /** 説明 */\n  {ambient}\n}}\n"
                );
                let got = ir(&content);
                assert_eq!(
                    ambients(&got, "a"),
                    [&Ambient {
                        name: "a.limit".to_string(),
                        description: Some(prose("説明", "説明")),
                        decorators: vec![],
                        span: span_of(PATH, &content, ambient),
                        project: None,
                        type_: optional_type(ref_type("a.M")),
                    }]
                );
            },
        );
        t.case(
            "デコレータを付けた宣言の `span` は、最初のデコレータから。`decorators` は、空",
            || {
                let ambient = "@tag()\nambient label: string;";
                let content = format!("decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\n/** 説明 */\n{ambient}\n");
                let got = ir(&content);
                let found = ambients(&got, "");
                assert_eq!(found[0].span, span_of(PATH, &content, ambient));
                assert!(found[0].decorators.is_empty());
            },
        );
        t.case("宣言のない名前の型は、代わり", || {
            let got = ir("ambient label: Nope[];\n");
            assert_eq!(
                ambients(&got, "")[0].type_,
                array_type(ref_type(MISSING_TYPE))
            );
        });
        t.case("IR の並びは、ほかの種類の宣言と合わせて、書いた順。`ambient` の scalar は、scalar", || {
            let got = ir("state s: single<string>;\nambient x: string;\nscalar S extends string;\nambient scalar E;\nambient y: E;\n");
            assert_eq!(decl_names(&got, ""), ["s", "x", "S", "E", "y"]);
            assert_eq!(ambients(&got, "").len(), 2);
        });
        t.case(
            "語彙のファイルの宣言も入る。頭に誤りのある宣言は、入らない",
            || {
                let got = analyzed(
                    &[(PATH, "ambient x string;\nambient y: string;\n")],
                    &[(HTTP, "ambient z: string;\n")],
                )
                .program;
                assert_eq!(decl_names(&got, ""), ["y", "z"]);
            },
        );
    }

    fn analyzer_req53(&self, t: &mut Suite) {
        t.case(
            "`name`、`span`（説明のコメントは、入らない）、`params`、`returns`、`state`。`carried.calls` と `decorators` は、空で、`project` は、持たない",
            || {
                let read = "read fn byId(key: string, @tag() row: M): M? reads rows;";
                let content = format!(
                    "namespace a {{\n  decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\n  model M {{ id: string; }}\n  state rows: list<M>;\n  /** 説明 */\n  {read}\n}}\n"
                );
                let got = ir(&content);
                assert_eq!(
                    reads(&got, "a"),
                    [&Read {
                        name: "a.byId".to_string(),
                        description: Some(prose("説明", "説明")),
                        decorators: vec![],
                        span: span_of(PATH, &content, read),
                        project: None,
                        implicit: false,
                        params: vec![
                            OpParam {
                                name: "key".to_string(),
                                type_: core_type(CoreName::String),
                                decorators: vec![],
                                span: span_of(PATH, &content, "key: string"),
                            },
                            OpParam {
                                name: "row".to_string(),
                                type_: ref_type("a.M"),
                                decorators: vec![tagged("a.tag", &content, "@tag() row: M")],
                                span: span_of(PATH, &content, "@tag() row: M"),
                            },
                        ],
                        returns: optional_type(ref_type("a.M")),
                        state: Some("a.rows".to_string()),
                        carried: CarriedCalls { calls: vec![] },
                    }]
                );
            },
        );
        t.case(
            "`implicit` を書いた read は、`implicit` が真で、`state` を持たない。`span` は、`implicit` から",
            || {
                let read = "implicit read fn current(): string;";
                let content = format!("/** 説明 */\n{read}\n");
                let got = ir(&content);
                let found = reads(&got, "");
                assert!(found[0].implicit);
                assert_eq!(found[0].state, None);
                assert_eq!(found[0].span, span_of(PATH, &content, read));
            },
        );
        t.case(
            "デコレータを付けた宣言の `span` は、最初のデコレータから",
            || {
                let read = "@tag()\nread fn all(): string[] reads rows;";
                let content = format!("decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\nstate rows: list<string>;\n{read}\n");
                let got = ir(&content);
                assert_eq!(reads(&got, "")[0].span, span_of(PATH, &content, read));
            },
        );
        t.case(
            "戻り値を書かないか、`void` か `never` を書いた read の `returns` は、代わり。宣言のない名前の型も、代わり",
            || {
                let got = ir("state rows: list<string>;\nread fn a(): reads rows;\nread fn b(): void reads rows;\nread fn c(): never reads rows;\nimplicit read fn d(): void;\nread fn e(): Nope[] reads rows;\n");
                let returns: Vec<&Type> = reads(&got, "").iter().map(|read| &read.returns).collect();
                assert_eq!(
                    returns,
                    [
                        &ref_type(MISSING_TYPE),
                        &ref_type(MISSING_TYPE),
                        &ref_type(MISSING_TYPE),
                        &ref_type(MISSING_TYPE),
                        &array_type(ref_type(MISSING_TYPE)),
                    ]
                );
            },
        );
        t.case(
            "`reads` の先が、state を指さなければ、`state` は、代わり: 宣言のない名前、state でない宣言、宣言の先を辿る名前、頭に誤りのある state",
            || {
                let got = ir("model M { }\nstate rows: list<M>;\nstate broken list<M>;\nread fn a(): M reads nope;\nread fn b(): M reads M;\nread fn c(): M reads rows.put;\nread fn d(): M reads broken;\n");
                let found: Vec<Option<&str>> =
                    reads(&got, "").iter().map(|read| read.state.as_deref()).collect();
                assert_eq!(found, [Some(MISSING_STATE); 4]);
            },
        );
        t.case(
            "修飾した名前は、その名前空間の state。同じ名前の宣言が、いくつもあれば、先頭に書いたもの",
            || {
                let got = ir("namespace b { state rows: list<string>; }\nnamespace a {\n  model twice { }\n  state twice: list<string>;\n  state once: list<string>;\n  state once: nullable<string>;\n  read fn r(): string reads b.rows;\n  read fn s(): string reads twice;\n  read fn t(): string reads once;\n}\n");
                let found: Vec<Option<&str>> =
                    reads(&got, "a").iter().map(|read| read.state.as_deref()).collect();
                assert_eq!(found, [Some("b.rows"), Some(MISSING_STATE), Some("a.once")]);
            },
        );
        t.case("IR の並びは、ほかの種類の宣言と合わせて、書いた順", || {
            let got = ir("state s: list<string>;\nread fn r(): string[] reads s;\nscalar S extends string;\nimplicit read fn q(): S;\n");
            assert_eq!(decl_names(&got, ""), ["s", "r", "S", "q"]);
        });
        t.case(
            "語彙のファイルの宣言も入る。頭に誤りのある宣言は、入らない",
            || {
                let got = analyzed(
                    &[(PATH, "state s: list<string>;\nread fn x() string reads s;\nread fn y(): string reads s;\n")],
                    &[(HTTP, "implicit read fn z(): string;\n")],
                )
                .program;
                assert_eq!(decl_names(&got, ""), ["s", "y", "z"]);
            },
        );
    }

    fn analyzer_req54(&self, t: &mut Suite) {
        t.case(
            "read: 戻り値を書かないものは、位置が、宣言の名前。`void` と `never` は、その語",
            || {
                assert_diagnostics(
                    "state rows: list<string>;\nread fn none1(): reads rows;\nread fn void1(): void reads rows;\nread fn never1(): never reads rows;\nimplicit read fn void2(): void;\nread fn fine(): string[] reads rows;\nimplicit read fn fine2(): string;\n",
                    &[
                        spans(RESULT, 2, 9, 5),
                        spans(RESULT, 3, 18, 4),
                        spans(RESULT, 4, 19, 5),
                        spans(RESULT, 5, 27, 4),
                    ],
                );
            },
        );
        t.case(
            "効果: `never` は、その語。型の式は、最初の字句。書かないものと `void` は、診断にしない",
            || {
                assert_diagnostics(
                    "model M { }\nstate rows: list<M>;\neffect fn typed(m: M): M[] effects rows.post;\neffect fn never1(m: M): never effects rows.post;\nimplicit effect fn typed2(): single<M>;\nnamespace n { model N { } }\neffect fn far(m: M): n.N effects rows.post;\neffect fn fine(m: M): effects rows.post;\neffect fn fine2(m: M): void effects rows.post;\nimplicit effect fn fine3();\nimplicit effect fn fine4(): void;\n",
                    &[
                        spans(RESULT, 3, 24, 1),
                        spans(RESULT, 4, 25, 5),
                        spans(RESULT, 5, 30, 6),
                        spans(RESULT, 7, 22, 3),
                    ],
                );
            },
        );
        t.case("`fn` の戻り値は、見ない", || {
            assert_diagnostics(
                "exception Gone;\nfn a();\nfn b(): void;\nfn c(): never throws Gone;\n",
                &[],
            );
        });
        t.case(
            "並びは、仕様のファイル、語彙のファイルの順で、`ANALYZER_REQ47` の診断の後ろ",
            || {
                let got = parse_with(
                    &[(PATH, "state rows: list<string>;\nread fn r(): void reads rows;\nmodel M { }\nclassify K of M { R: M as else; }\neffect fn e(): string effects rows.post;\n")],
                    &[(HTTP, "implicit read fn z(): void;\n")],
                );
                let found: Vec<(&str, &str, i64)> = got
                    .iter()
                    .map(|d| {
                        let range = d.range.as_ref().expect("a range");
                        (d.code.as_str(), d.file.as_deref().unwrap_or(""), range.start.line)
                    })
                    .collect();
                assert_eq!(
                    found,
                    [
                        (REST, PATH, 4),
                        (RESULT, PATH, 2),
                        (RESULT, PATH, 5),
                        (RESULT, HTTP, 1),
                    ]
                );
            },
        );
    }

    fn analyzer_req55(&self, t: &mut Suite) {
        t.case(
            "`name`、`exported`、`span`（説明のコメントは、入らない）、`variant`、`members`。`arms` と `decorators` は、空で、`project` は、持たない",
            || {
                let union = "export union Errors { a.NotFound; /** 説明 */ a.Gone; }";
                let content = format!(
                    "namespace a {{\n  exception NotFound;\n  exception Gone;\n  /** 説明 */\n  {union}\n}}\n"
                );
                let got = ir(&content);
                assert_eq!(
                    unions(&got, "a"),
                    [&Union {
                        name: "a.Errors".to_string(),
                        description: Some(prose("説明", "説明")),
                        decorators: vec![],
                        span: span_of(PATH, &content, union),
                        project: None,
                        exported: true,
                        variant: UnionVariant::Set,
                        arms: vec![],
                        members: vec![
                            UnionMember {
                                target: "a.NotFound".to_string(),
                                description: None,
                                span: span_of(PATH, &content, "a.NotFound;"),
                            },
                            UnionMember {
                                target: "a.Gone".to_string(),
                                description: Some(prose("説明", "説明")),
                                span: span_of(PATH, &content, "a.Gone;"),
                            },
                        ],
                    }]
                );
            },
        );
        t.case("デコレータを付けた宣言の `span` は、最初のデコレータから。`export` を書かなければ、`exported` は、偽", || {
            let union = "@tag()\nunion Errors { }";
            let content = format!("decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\n{union}\n");
            let got = ir(&content);
            let found = unions(&got, "");
            assert_eq!(found[0].span, span_of(PATH, &content, union));
            assert!(!found[0].exported);
            assert_eq!(found[0].variant, UnionVariant::Set);
            assert!(found[0].members.is_empty());
        });
        t.case("効果を指すメンバーの `target` は、その効果の `name`", || {
            let got = ir("namespace a {\n  state rows: list<string>;\n  effect fn add(x: string): effects rows.post;\n  implicit effect fn log();\n  union Writes { add; log; }\n}\n");
            assert_eq!(member_targets(&got, "a.Writes"), ["a.add", "a.log"]);
        });
        t.case(
            "名前だけの union を指すメンバーは、その union のメンバーを、その位置に並べる。`span` は、この union に書いたメンバー",
            || {
                let content = "namespace b { exception Far; union Remote { Far; } }\nnamespace a {\n  exception E;\n  exception F;\n  exception G;\n  union Inner { F; b.Remote; }\n  union Outer { E; Inner; G; }\n}\n";
                let got = ir(content);
                assert_eq!(member_targets(&got, "a.Outer"), ["a.E", "a.F", "b.Far", "a.G"]);
                let outer = union_named(&got, "a.Outer");
                assert_eq!(outer.members[1].span, span_of(PATH, content, "Inner;"));
                assert_eq!(outer.members[2].span, span_of(PATH, content, "Inner;"));
            },
        );
        t.case(
            "同じ union は、一度だけ辿る: その union 自身と、すでに辿った union を指すメンバーは、何も並べない",
            || {
                let got = ir("exception E;\nexception F;\nunion Self { Self; E; }\nunion A { B; E; }\nunion B { A; F; }\nunion Twice { Leaf; Leaf; E; }\nunion Leaf { F; }\nunion Deep { Mid; Leaf; }\nunion Mid { Leaf; E; }\n");
                assert_eq!(member_targets(&got, "Self"), ["E"]);
                assert_eq!(member_targets(&got, "A"), ["F", "E"]);
                assert_eq!(member_targets(&got, "B"), ["E", "F"]);
                assert_eq!(member_targets(&got, "Twice"), ["F", "E"]);
                assert_eq!(member_targets(&got, "Deep"), ["F", "E"]);
            },
        );
        t.case(
            "例外でも、効果でも、名前だけの union でもない宣言を指す名前と、指す宣言の決まらない名前、名前空間を指す名前、宣言の先を辿る名前、頭に誤りのある宣言を指す名前は、代わり",
            || {
                let got = ir("model M { }\nunion Armed { A: M; B: M; }\nstate s: list<M>;\nexception Broken(;\nexception E;\nnamespace n { exception Z; }\nunion U { Nope; M; Armed; s; Broken; E; n.Nope; n; E.x; }\n");
                assert_eq!(
                    member_targets(&got, "U"),
                    [
                        MISSING_MEMBER,
                        MISSING_MEMBER,
                        MISSING_MEMBER,
                        MISSING_MEMBER,
                        MISSING_MEMBER,
                        "E",
                        MISSING_MEMBER,
                        MISSING_MEMBER,
                        MISSING_MEMBER,
                    ]
                );
            },
        );
        t.case(
            "名前だけの union を辿った先の、指す先の決まらないメンバーも、代わり",
            || {
                let got = ir("exception E;\nunion Inner { Nope; E; }\nunion Outer { Inner; }\n");
                assert_eq!(member_targets(&got, "Outer"), [MISSING_MEMBER, "E"]);
            },
        );
        t.case(
            "同じ名前の宣言が、いくつもあれば、メンバーが指すのは、種類を問わず、先頭に書いたもの",
            || {
                let got = ir("exception E;\nexception F;\nmodel G { }\nexception G;\nunion U { E; }\nunion U { F; }\nunion W { U; G; }\n");
                assert_eq!(member_targets(&got, "W"), ["E", MISSING_MEMBER]);
                let both: Vec<Vec<&str>> = unions(&got, "")
                    .iter()
                    .filter(|union| union.name == "U")
                    .map(|union| union.members.iter().map(|member| member.target.as_str()).collect())
                    .collect();
                assert_eq!(both, [["E"], ["F"]]);
            },
        );
        t.case(
            "同じ `target` が、二度並んでも、どちらも入る",
            || {
                let got = ir("exception E;\nunion Inner { E; }\nunion U { E; Inner; E; }\n");
                assert_eq!(member_targets(&got, "U"), ["E", "E", "E"]);
            },
        );
        t.case(
            "語彙のファイルの宣言も入る。頭に誤りのある宣言は、入らない",
            || {
                let got = analyzed(
                    &[(PATH, "exception E;\nunion X E; }\nunion Y { E; }\n")],
                    &[(HTTP, "union Z { E; }\n")],
                )
                .program;
                assert_eq!(decl_names(&got, ""), ["E", "Y", "Z"]);
                assert_eq!(member_targets(&got, "Z"), ["E"]);
            },
        );
    }

    fn analyzer_req56(&self, t: &mut Suite) {
        t.case(
            "`name`、`span`（説明のコメントは、入らない）、`params`、`throws`、`target`、`writes`。`carried.calls` と `decorators` は、空で、`project`、`row` は、持たない",
            || {
                let effect = "effect fn add(key: string, @tag() row: M): throws Gone effects rows.post;";
                let content = format!(
                    "namespace a {{\n  decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\n  model M {{ id: string; }}\n  exception Gone;\n  state rows: list<M>;\n  /** 説明 */\n  {effect}\n}}\n"
                );
                let got = ir(&content);
                assert_eq!(
                    effects(&got, "a"),
                    [&Effect {
                        name: "a.add".to_string(),
                        description: Some(prose("説明", "説明")),
                        decorators: vec![],
                        span: span_of(PATH, &content, effect),
                        project: None,
                        implicit: false,
                        params: vec![
                            OpParam {
                                name: "key".to_string(),
                                type_: core_type(CoreName::String),
                                decorators: vec![],
                                span: span_of(PATH, &content, "key: string"),
                            },
                            OpParam {
                                name: "row".to_string(),
                                type_: ref_type("a.M"),
                                decorators: vec![tagged("a.tag", &content, "@tag() row: M")],
                                span: span_of(PATH, &content, "@tag() row: M"),
                            },
                        ],
                        throws: vec!["a.Gone".to_string()],
                        target: Some(EffectTarget::Builtin(BuiltinTarget {
                            state: "a.rows".to_string(),
                            operation: Operation::Post,
                        })),
                        writes: Some(vec!["a.rows".to_string()]),
                        row: None,
                        carried: CarriedCalls { calls: vec![] },
                    }]
                );
            },
        );
        t.case(
            "`implicit` を書いた効果は、`implicit` が真で、`target` と `writes` を持たない。`span` は、`implicit` から",
            || {
                let effect = "implicit effect fn log(): throws Gone;";
                let content = format!("exception Gone;\n/** 説明 */\n{effect}\n");
                let got = ir(&content);
                let found = effects(&got, "");
                assert!(found[0].implicit);
                assert_eq!(found[0].target, None);
                assert_eq!(found[0].writes, None);
                assert_eq!(found[0].throws, ["Gone"]);
                assert_eq!(found[0].span, span_of(PATH, &content, effect));
            },
        );
        t.case(
            "デコレータを付けた宣言の `span` は、最初のデコレータから",
            || {
                let effect = "@tag()\neffect fn add(): effects rows.post;";
                let content = format!("decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\nstate rows: list<string>;\n{effect}\n");
                let got = ir(&content);
                assert_eq!(effects(&got, "")[0].span, span_of(PATH, &content, effect));
            },
        );
        t.case(
            "`throws`: 書いた順に、例外の `name`。名前だけの union は、`members` の順に開く。例外でないものは、代わり。書かなければ、空",
            || {
                let got = ir("namespace a {\n  exception E;\n  exception F;\n  state rows: list<string>;\n  effect fn put(): effects rows.put;\n  union Both { F; put; Nope; E; }\n  model M { }\n  effect fn a(): throws E, Both, Nope, M, put effects rows.post;\n  effect fn b(): effects rows.post;\n}\n");
                let found = effects(&got, "a");
                assert_eq!(
                    found[1].throws,
                    [
                        "a.E",
                        "a.F",
                        MISSING_EXCEPTION,
                        MISSING_EXCEPTION,
                        "a.E",
                        MISSING_EXCEPTION,
                        MISSING_EXCEPTION,
                        MISSING_EXCEPTION,
                    ]
                );
                assert!(found[2].throws.is_empty());
            },
        );
        t.case(
            "組み込みの効果: `operation` は、最後の要素。`state` は、修飾した名前も引く。行の遷移の `as` を続けても、同じ",
            || {
                let got = ir("namespace b { state far: nullable<string>; }\nnamespace a {\n  model M { }\n  classify Stage of M { Draft; Sent; }\n  state rows: list<M>;\n  effect fn a(m: M): effects rows.put;\n  effect fn b(m: M): effects a.rows.delete;\n  effect fn c(): effects b.far.post;\n  effect fn d(m: M): effects rows.post as Stage.Draft;\n}\n");
                let found: Vec<(Option<EffectTarget>, Option<Vec<String>>)> = effects(&got, "a")
                    .iter()
                    .map(|effect| (effect.target.clone(), effect.writes.clone()))
                    .collect();
                assert_eq!(
                    found,
                    [
                        builtin("a.rows", Operation::Put),
                        builtin("a.rows", Operation::Delete),
                        builtin("b.far", Operation::Post),
                        builtin("a.rows", Operation::Post),
                    ]
                );
            },
        );
        t.case(
            "組み込みの効果の `S` が、state を指さなければ、`state` と `writes` は、代わり: 宣言のない名前、state でない宣言、頭に誤りのある state",
            || {
                let got = ir("model M { }\nstate broken list<M>;\neffect fn a(): effects nope.post;\neffect fn b(): effects M.put;\neffect fn c(): effects broken.delete;\n");
                let found: Vec<(Option<EffectTarget>, Option<Vec<String>>)> = effects(&got, "")
                    .iter()
                    .map(|effect| (effect.target.clone(), effect.writes.clone()))
                    .collect();
                assert_eq!(
                    found,
                    [
                        builtin(MISSING_STATE, Operation::Post),
                        builtin(MISSING_STATE, Operation::Put),
                        builtin(MISSING_STATE, Operation::Delete),
                    ]
                );
            },
        );
        t.case(
            "遷移: 状態の分類を指せば、`of` は、分類の `name` で、`writes` は、その `states`。state を指せば、`of` も `writes` も、その state",
            || {
                let got = ir("namespace a {\n  state carts: list<string>;\n  state orders: list<string>;\n  classify Checkout of carts, orders, Nope { Shopping; Ordered; }\n  effect fn a(): effects Checkout as Shopping -> Ordered;\n  effect fn b(): effects a.carts as Empty -> HasItems;\n}\nnamespace b {\n  effect fn c(): effects a.Checkout as any -> any;\n  effect fn d(): effects a.orders as any -> any;\n  state title: single<string>;\n  effect fn e(): effects title as any -> any;\n}\n");
                let found = effects(&got, "a");
                assert_eq!(
                    (found[0].target.clone(), found[0].writes.clone()),
                    (
                        Some(transition("a.Checkout", listed(&["Shopping"]), listed(&["Ordered"]))),
                        Some(vec!["a.carts".to_string(), "a.orders".to_string(), MISSING_STATE.to_string()]),
                    )
                );
                assert_eq!(
                    (found[1].target.clone(), found[1].writes.clone()),
                    (
                        Some(transition("a.carts", listed(&["Empty"]), listed(&["HasItems"]))),
                        Some(vec!["a.carts".to_string()]),
                    )
                );
                let far = effects(&got, "b");
                assert_eq!(
                    (far[0].target.clone(), far[0].writes.clone()),
                    (
                        Some(transition("a.Checkout", CaseSet::Any(AnyCases {}), CaseSet::Any(AnyCases {}))),
                        Some(vec!["a.carts".to_string(), "a.orders".to_string(), MISSING_STATE.to_string()]),
                    )
                );
                assert_eq!(
                    (far[1].target.clone(), far[1].writes.clone()),
                    (
                        Some(transition("a.orders", CaseSet::Any(AnyCases {}), CaseSet::Any(AnyCases {}))),
                        Some(vec!["a.orders".to_string()]),
                    )
                );
                assert_eq!(
                    (far[2].target.clone(), far[2].writes.clone()),
                    (
                        Some(transition("b.title", CaseSet::Any(AnyCases {}), CaseSet::Any(AnyCases {}))),
                        Some(vec!["b.title".to_string()]),
                    )
                );
            },
        );
        t.case(
            "遷移の `X` が、状態の分類も、state も指さなければ、`of` と `writes` は、代わり: 宣言のない名前、値の分類、model、頭に誤りのある分類",
            || {
                let got = ir("model M { }\nstate s: list<M>;\nclassify K of M { A; B; }\nclassify Broken of s A; B; }\neffect fn a(): effects Nope as A -> B;\neffect fn b(): effects K as A -> B;\neffect fn c(): effects M as A -> B;\neffect fn d(): effects Broken as A -> B;\n");
                for effect in effects(&got, "") {
                    assert_eq!(
                        (effect.target.clone(), effect.writes.clone()),
                        (
                            Some(transition(MISSING_CLASSIFY, listed(&["A"]), listed(&["B"]))),
                            Some(vec![MISSING_STATE.to_string()]),
                        ),
                        "{}",
                        effect.name
                    );
                }
                assert_eq!(effects(&got, "").len(), 4);
            },
        );
        t.case(
            "遷移の `from` と `to`: `any` は、`AnyCases`。ほかは、書いた名前を、書いた順に。同じ名前を二度書いても、どちらも入る",
            || {
                let got = ir("state carts: list<string>;\nclassify C of carts { A; B; }\neffect fn a(): effects C as any -> B, A, B;\neffect fn b(): effects C as B, Nope -> any;\n");
                let found = effects(&got, "");
                assert_eq!(
                    found[0].target,
                    Some(transition("C", CaseSet::Any(AnyCases {}), listed(&["B", "A", "B"])))
                );
                assert_eq!(
                    found[1].target,
                    Some(transition("C", listed(&["B", "Nope"]), CaseSet::Any(AnyCases {})))
                );
            },
        );
        t.case(
            "同じ名前の宣言が、いくつもあれば、名前の指す宣言は、種類を問わず、先頭に書いたもの",
            || {
                let got = ir("state s: list<string>;\nstate t: nullable<string>;\nmodel once { }\nstate once: list<string>;\nstate twice: list<string>;\nstate twice: nullable<string>;\nclassify C of s { A; }\nclassify C of t { B; }\neffect fn a(): effects once.post;\neffect fn b(): effects once as A -> B;\neffect fn c(): effects C as A -> A;\neffect fn d(): effects twice.post;\nmodel Twin { }\nclassify Twin of s { A; }\neffect fn e(): effects Twin as A -> A;\n");
                let found = effects(&got, "");
                assert_eq!(found[0].writes, Some(vec![MISSING_STATE.to_string()]));
                assert_eq!(found[1].writes, Some(vec![MISSING_STATE.to_string()]));
                assert_eq!(found[2].writes, Some(vec!["s".to_string()]));
                assert_eq!(found[3].writes, Some(vec!["twice".to_string()]));
                assert_eq!(found[4].writes, Some(vec![MISSING_STATE.to_string()]));
            },
        );
        t.case("IR の並びは、ほかの種類の宣言と合わせて、書いた順", || {
            let got = ir("state s: list<string>;\neffect fn e(): effects s.post;\nscalar S extends string;\nimplicit effect fn q();\n");
            assert_eq!(decl_names(&got, ""), ["s", "e", "S", "q"]);
        });
        t.case(
            "語彙のファイルの宣言も入る。頭に誤りのある宣言は、入らない",
            || {
                let got = analyzed(
                    &[(PATH, "state s: list<string>;\neffect fn x() effects s.post;\neffect fn y(): effects s.post;\n")],
                    &[(HTTP, "implicit effect fn z();\n")],
                )
                .program;
                assert_eq!(decl_names(&got, ""), ["s", "y", "z"]);
            },
        );
    }

    fn analyzer_req57(&self, t: &mut Suite) {
        t.case(
            "状態の分類のケースでない名前: 位置は、その名前。`any` は、見ない",
            || {
                assert_diagnostics(
                    "state carts: list<string>;\nstate orders: list<string>;\nclassify Checkout of carts, orders { Shopping; Ordered; }\neffect fn a(): effects Checkout as Browsing, Shopping -> Ordered;\neffect fn b(): effects Checkout as Shopping -> Ordered, Paid;\neffect fn c(): effects Checkout as Empty -> any;\neffect fn fine(): effects Checkout as any -> Shopping, Ordered;\n",
                    &[
                        spans(TRANSITION, 4, 36, 8),
                        spans(TRANSITION, 5, 57, 4),
                        spans(TRANSITION, 6, 36, 5),
                    ],
                );
            },
        );
        t.case(
            "state のケースは、形で決まる: `list` は `Empty` と `HasItems`、`nullable` は `None` と `Some`。状態の分類のケースは、state の遷移に書けない",
            || {
                assert_diagnostics(
                    "state carts: list<string>;\nstate token: nullable<string>;\nclassify Session of token { Anonymous; LoggedIn; }\neffect fn a(): effects carts as None -> Empty;\neffect fn b(): effects token as Empty -> HasItems;\neffect fn c(): effects token as Anonymous -> Some;\neffect fn fine(): effects carts as Empty -> HasItems;\neffect fn fine2(): effects token as None, Some -> None;\n",
                    &[
                        spans(TRANSITION, 4, 33, 4),
                        spans(TRANSITION, 5, 33, 5),
                        spans(TRANSITION, 5, 42, 8),
                        spans(TRANSITION, 6, 33, 9),
                    ],
                );
            },
        );
        t.case(
            "`single` の state: 位置は、`X`。`A` と `B` は、見ない",
            || {
                assert_diagnostics(
                    "namespace a {\n  state title: single<string>;\n  effect fn x(): effects title as any -> any;\n  effect fn y(): effects a.title as Nope, Nope -> Nope;\n}\n",
                    &[spans(TRANSITION, 3, 26, 5), spans(TRANSITION, 4, 26, 7)],
                );
            },
        );
        t.case(
            "前に書いた名前を、もう一度書いた: 後ろに書いた名前ごとに。前と後に同じ名前は、誤りでない。ケースでない名前を二度書けば、どちらも、ケースでない誤り",
            || {
                let got = parse_with(
                    &[(PATH, "state carts: list<string>;\nclassify C of carts { A; B; }\neffect fn a(): effects C as A, A, A -> B;\neffect fn b(): effects carts as any -> Empty, HasItems, Empty;\neffect fn c(): effects C as Nope, Nope -> A;\neffect fn fine(): effects C as A, B -> B, A;\n")],
                    &[],
                );
                let found: Vec<(&str, i64, i64)> = got
                    .iter()
                    .map(|d| {
                        let range = d.range.as_ref().expect("a range");
                        (d.code.as_str(), range.start.line, range.start.col)
                    })
                    .collect();
                assert_eq!(
                    found,
                    [
                        (TRANSITION, 3, 32),
                        (TRANSITION, 3, 35),
                        (TRANSITION, 4, 57),
                        (TRANSITION, 5, 29),
                        (TRANSITION, 5, 35),
                    ]
                );
            },
        );
        t.case(
            "`of` が、代わりの宛先と、型が、代わりの state を指す宛先と、組み込みの効果は、見ない",
            || {
                let got = parse_with(
                    &[(PATH, "model M { }\nstate s: list<M>;\nclassify K of M { A; B; }\neffect fn a(): effects K as Nope -> Nope;\neffect fn b(): effects Gone as Nope -> Nope;\neffect fn c(m: M): effects s.post;\nstate lost: Nope;\neffect fn d(): effects lost as Nope -> any;\n")],
                    &[],
                );
                assert!(got.iter().all(|d| d.code != TRANSITION));
            },
        );
        t.case(
            "同じ名前の分類か state が、いくつもあれば、ケースは、先頭に書いたもの",
            || {
                let got = parse_with(
                    &[(PATH, "state s: list<string>;\nclassify C of s { A; }\nclassify C of s { B; }\neffect fn a(): effects C as A -> B;\nstate s: nullable<string>;\neffect fn b(): effects s as Empty -> None;\n")],
                    &[],
                );
                let found: Vec<i64> = got
                    .iter()
                    .filter(|d| d.code == TRANSITION)
                    .map(|d| d.range.as_ref().expect("a range").start.col)
                    .collect();
                assert_eq!(found, [34, 38]);
            },
        );
        t.case(
            "並びは、仕様のファイル、語彙のファイルの順で、`ANALYZER_REQ54` の診断の後ろ。一つの効果の中は、`A` の名前、`B` の名前の順",
            || {
                let got = parse_with(
                    &[(PATH, "state s: list<string>;\neffect fn a(): effects s as X -> Y;\nread fn r(): void reads s;\neffect fn b(): effects s as Z -> Empty;\n")],
                    &[(HTTP, "state t: single<string>;\neffect fn z(): effects t as any -> any;\n")],
                );
                let found: Vec<(&str, &str, i64, i64)> = got
                    .iter()
                    .map(|d| {
                        let range = d.range.as_ref().expect("a range");
                        (
                            d.code.as_str(),
                            d.file.as_deref().unwrap_or(""),
                            range.start.line,
                            range.start.col,
                        )
                    })
                    .collect();
                assert_eq!(
                    found,
                    [
                        (RESULT, PATH, 3, 14),
                        (TRANSITION, PATH, 2, 29),
                        (TRANSITION, PATH, 2, 34),
                        (TRANSITION, PATH, 4, 29),
                        (TRANSITION, HTTP, 2, 24),
                    ]
                );
            },
        );
    }

    fn analyzer_req58(&self, t: &mut Suite) {
        t.case(
            "`name`、`span`（説明のコメントは、入らない）、`params`、`returns`、節の並び。`carried` と `decorators` は、空で、`project`、`body` は、持たない。`signature` の `relations` と `successEffects` は、空",
            || {
                let op = "fn find(key: string, @tag() row: M): M throws Gone reads rows effects add calls leaf;";
                let content = format!(
                    "namespace a {{\n  decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\n  model M {{ id: string; }}\n  exception Gone;\n  state rows: list<M>;\n  effect fn add(m: M): effects rows.post;\n  fn leaf(): void;\n  /** 説明 */\n  {op}\n}}\n"
                );
                let got = ir(&content);
                assert_eq!(
                    ops(&got, "a")[1],
                    &Op {
                        name: "a.find".to_string(),
                        description: Some(prose("説明", "説明")),
                        decorators: vec![],
                        span: span_of(PATH, &content, op),
                        project: None,
                        exported: false,
                        implicit: false,
                        extern_: None,
                        params: vec![
                            OpParam {
                                name: "key".to_string(),
                                type_: core_type(CoreName::String),
                                decorators: vec![],
                                span: span_of(PATH, &content, "key: string"),
                            },
                            OpParam {
                                name: "row".to_string(),
                                type_: ref_type("a.M"),
                                decorators: vec![tagged("a.tag", &content, "@tag() row: M")],
                                span: span_of(PATH, &content, "@tag() row: M"),
                            },
                        ],
                        returns: Some(ref_type("a.M")),
                        effects: vec![named_effect("a.add")],
                        reads: vec![ReadRef::Direct(DirectRead { state: "a.rows".to_string() })],
                        calls: vec![Callee::Op(OpCallee { op: "a.leaf".to_string() })],
                        carried: Carried { reads: vec![], effects: vec![], calls: vec![] },
                        throws: vec![ThrowsClause { exceptions: vec!["a.Gone".to_string()], relations: vec![] }],
                        body: None,
                        signature: Signature {
                            exceptions: vec!["a.Gone".to_string()],
                            effects: vec![named_effect("a.add")],
                            relations: vec![SignatureRelation {
                                exception: "a.Gone".to_string(),
                                effect: named_effect("a.add"),
                                state: EffectState::Unknown,
                            }],
                            success_effects: vec![SuccessEffect { effect: named_effect("a.add"), state: EffectState::Kept }],
                            reads: vec!["a.rows".to_string()],
                            pure: false,
                        },
                    }
                );
            },
        );
        t.case(
            "`span` は、最初のデコレータ、`@extern`、`export`、`implicit`、`fn` のうち、最初の字句から。`exported`、`implicit`、`extern` は、書いたとおり",
            || {
                let decorated = "@tag()\n@extern(\"lib/x.rs\") export fn a(): void;";
                let located = "@extern(\"lib/y.rs\") fn b(): void;";
                let exported = "export fn c(): void;";
                let implicit = "implicit fn d(): void;";
                let content = format!(
                    "decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\n/** 説明 */\n{decorated}\n/** 説明 */\n{located}\n/** 説明 */\n{exported}\n/** 説明 */\n{implicit}\n"
                );
                let got = ir(&content);
                let found: Vec<(Span, bool, bool, Option<&str>)> = ops(&got, "")
                    .iter()
                    .map(|op| (op.span.clone(), op.exported, op.implicit, op.extern_.as_deref()))
                    .collect();
                assert_eq!(
                    found,
                    [
                        (span_of(PATH, &content, decorated), true, false, Some("lib/x.rs")),
                        (span_of(PATH, &content, located), false, false, Some("lib/y.rs")),
                        (span_of(PATH, &content, exported), true, false, None),
                        (span_of(PATH, &content, implicit), false, true, None),
                    ]
                );
            },
        );
        t.case(
            "本体を書いた op の `span` は、本体の `}` まで",
            || {
                let op = "fn top(): void {\n  leaf();\n}";
                let content = format!("fn leaf(): void;\n{op}\n");
                let got = ir(&content);
                let found = ops(&got, "");
                assert_eq!(found[1].span, span_of(PATH, &content, op));
            },
        );
        t.case(
            "`returns`: 型の式は、その型。`never` は、`NeverType`。`void` と、書かないものは、持たない。指す先のない型は、代わり",
            || {
                let got = ir("namespace a {\n  model M { }\n  fn a(): M?;\n  fn b(): never;\n  fn c(): void;\n  fn d();\n  fn e(): Nope;\n}\n");
                let found: Vec<Option<Type>> = ops(&got, "a").iter().map(|op| op.returns.clone()).collect();
                assert_eq!(
                    found,
                    [
                        Some(optional_type(ref_type("a.M"))),
                        Some(Type::Never(NeverType {})),
                        None,
                        None,
                        Some(ref_type(MISSING_TYPE)),
                    ]
                );
            },
        );
        t.case(
            "`reads`: read は `NamedRead`、state は `DirectRead`、ほかは、代わり。節の順、書いた順で、中身の同じ要素は、最初の一つだけ",
            || {
                let got = ir("namespace b { state far: list<string>; }\nnamespace a {\n  model M { }\n  state rows: list<M>;\n  read fn byId(id: string): M? reads rows;\n  fn x(): void\n    reads byId, rows, Nope, M, b.far\n    reads a.rows, Gone, a.byId;\n  fn bare(): void;\n}\n");
                let found = ops(&got, "a");
                assert_eq!(
                    found[0].reads,
                    [
                        named_read("a.byId"),
                        ReadRef::Direct(DirectRead { state: "a.rows".to_string() }),
                        named_read(MISSING_READ),
                        ReadRef::Direct(DirectRead { state: "b.far".to_string() }),
                    ]
                );
                assert!(found[1].reads.is_empty());
            },
        );
        t.case(
            "`effects`: 効果は `NamedEffect`、名前だけの union は、メンバーの順に開き、効果でないメンバーは、代わり。`状態.操作` は `DirectEffect`。ほかは、代わり。中身の同じ要素も、寄せない",
            || {
                let got = ir("namespace b { state far: nullable<string>; }\nnamespace a {\n  model M { }\n  exception Gone;\n  state rows: list<M>;\n  effect fn add(m: M): effects rows.post;\n  effect fn drop(m: M): effects rows.delete;\n  union Writes { drop; Gone; Nope; add; }\n  fn x(): void\n    effects add, Writes, rows.put, add\n    effects b.far.post, a.rows.delete, rows.put;\n  fn y(): void effects Nope, M, rows, nope.post, M.put, rows.patch;\n  fn bare(): void;\n}\n");
                let found = ops(&got, "a");
                assert_eq!(
                    found[0].effects,
                    [
                        named_effect("a.add"),
                        named_effect("a.drop"),
                        named_effect(MISSING_EFFECT),
                        named_effect(MISSING_EFFECT),
                        named_effect("a.add"),
                        direct_effect("a.rows", Operation::Put),
                        named_effect("a.add"),
                        direct_effect("b.far", Operation::Post),
                        direct_effect("a.rows", Operation::Delete),
                        direct_effect("a.rows", Operation::Put),
                    ]
                );
                assert_eq!(found[1].effects, vec![named_effect(MISSING_EFFECT); 6]);
                assert!(found[2].effects.is_empty());
            },
        );
        t.case(
            "`effects`: 効果の名前の最後の要素が、操作の語でも、効果を指せば、`NamedEffect`",
            || {
                let got = ir("namespace a {\n  state rows: list<string>;\n  effect fn post(m: string): effects rows.post;\n  fn x(): void effects a.post;\n}\n");
                assert_eq!(ops(&got, "a")[0].effects, [named_effect("a.post")]);
            },
        );
        t.case(
            "`calls`: op は `OpCallee`、read は `ReadCallee`、効果は `EffectCallee`、ほかは、代わり。節の順、書いた順で、中身の同じ要素は、最初の一つだけ",
            || {
                let got = ir("namespace b { fn far(): void; }\nnamespace a {\n  model M { }\n  state rows: list<M>;\n  read fn byId(id: string): M? reads rows;\n  effect fn add(m: M): effects rows.post;\n  fn leaf(): void;\n  fn x(): void\n    calls leaf, byId, add, Nope, rows, b.far\n    calls a.leaf, M, a.add;\n  fn bare(): void;\n}\n");
                let found = ops(&got, "a");
                assert_eq!(
                    found[1].calls,
                    [
                        Callee::Op(OpCallee { op: "a.leaf".to_string() }),
                        Callee::Read(ReadCallee { read: "a.byId".to_string() }),
                        Callee::Effect(EffectCallee { effect: named_effect("a.add") }),
                        Callee::Op(OpCallee { op: MISSING_FN.to_string() }),
                        Callee::Op(OpCallee { op: "b.far".to_string() }),
                    ]
                );
                assert!(found[2].calls.is_empty());
            },
        );
        t.case(
            "`throws`: 節ごとに、一つ。`exceptions` は、名前だけの union を開き、例外でないものは、代わり。`relations` は、書いた語",
            || {
                let got = ir("namespace a {\n  exception E;\n  exception F;\n  union Both { F; Nope; E; }\n  model M { }\n  state rows: list<string>;\n  effect fn add(m: string): effects rows.post;\n  fn x(): void\n    throws E, Both prevents effects\n    throws M, Nope keeps effects\n    throws F\n    throws E keeps effects prevents effects\n    effects add;\n  fn bare(): void;\n  implicit fn hook(): void throws F;\n}\n");
                let found = ops(&got, "a");
                let clause = |exceptions: &[&str], relations: &[RelationKind]| ThrowsClause {
                    exceptions: exceptions.iter().map(|name| name.to_string()).collect(),
                    relations: relations.iter().map(|kind| Relation { kind: kind.clone() }).collect(),
                };
                assert_eq!(
                    found[0].throws,
                    [
                        clause(&["a.E", "a.F", MISSING_EXCEPTION, "a.E"], &[RelationKind::Prevents]),
                        clause(&[MISSING_EXCEPTION, MISSING_EXCEPTION], &[RelationKind::Keeps]),
                        clause(&["a.F"], &[]),
                        clause(&["a.E"], &[RelationKind::Keeps, RelationKind::Prevents]),
                    ]
                );
                assert!(found[1].throws.is_empty());
                assert_eq!(found[2].throws, [clause(&["a.F"], &[])]);
                assert!(found[2].reads.is_empty() && found[2].effects.is_empty());
                assert!(found[2].calls.is_empty());
            },
        );
        t.case(
            "同じ名前の宣言が、いくつもあれば、名前の指す宣言は、種類を問わず、先頭に書いたもの。頭に誤りのある宣言は、指さない",
            || {
                let got = ir("state rows: list<string>;\nmodel twin { }\nfn twin(): void;\nfn leaf(): void;\nread fn leaf(): string reads rows;\nfn broken() void;\nfn x(): void calls twin, leaf;\nfn y(): void calls broken;\nmodel late { }\nstate late: list<string>;\neffect fn late(): effects rows.post;\nexception late;\nstate early: list<string>;\nmodel early { }\neffect fn gone() effects rows.post;\nfn z(): void throws late reads late, early effects late, late.post, early.post, gone;\n");
                let found = ops(&got, "");
                assert_eq!(
                    found[2].calls,
                    [
                        Callee::Op(OpCallee { op: MISSING_FN.to_string() }),
                        Callee::Op(OpCallee { op: "leaf".to_string() }),
                    ]
                );
                assert_eq!(found[3].calls, [Callee::Op(OpCallee { op: MISSING_FN.to_string() })]);
                let z = found[4];
                assert_eq!(z.throws[0].exceptions, [MISSING_EXCEPTION]);
                assert_eq!(
                    z.reads,
                    [
                        named_read(MISSING_READ),
                        ReadRef::Direct(DirectRead { state: "early".to_string() }),
                    ]
                );
                assert_eq!(
                    z.effects,
                    [
                        named_effect(MISSING_EFFECT),
                        named_effect(MISSING_EFFECT),
                        direct_effect("early", Operation::Post),
                        named_effect(MISSING_EFFECT),
                    ]
                );
            },
        );
        t.case("IR の並びは、ほかの種類の宣言と合わせて、書いた順", || {
            let got = ir("fn a(): void;\nscalar S extends string;\nimplicit fn b(): void;\nmodel M { }\n");
            assert_eq!(decl_names(&got, ""), ["a", "S", "b", "M"]);
        });
        t.case(
            "語彙のファイルの宣言も入る。頭に誤りのある宣言は、入らない",
            || {
                let got = analyzed(
                    &[(PATH, "fn x() void;\nfn y(): void;\n")],
                    &[(HTTP, "implicit fn z(): void;\n")],
                )
                .program;
                assert_eq!(decl_names(&got, ""), ["y", "z"]);
            },
        );
        t.case(
            "`calls` に書いた、state の操作は、`DirectEffect` の `EffectCallee`。state でない宣言の先は、`$missing:fn`",
            || {
                let got = ir("namespace a {\n  model M { id: string; }\n  state rows: list<M>;\n  fn f(): calls rows.post, rows.delete, M.put;\n}\n");
                let direct = |operation| {
                    Callee::Effect(EffectCallee {
                        effect: direct_effect("a.rows", operation),
                    })
                };
                assert_eq!(
                    ops(&got, "a")[0].calls,
                    [
                        direct(Operation::Post),
                        direct(Operation::Delete),
                        Callee::Op(OpCallee {
                            op: "$missing:fn".to_string()
                        }),
                    ]
                );
            },
        );
    }

    fn analyzer_req59(&self, t: &mut Suite) {
        t.case(
            "`decorator fn`: `name`、`span`（説明のコメントは、入らない）、`fn`、`targets`、`params`、核の印、節の並び。`decorators` は、空で、`project`、`alias` は、持たない",
            || {
                let decorator = "@repeatable\nexport decorator fn audited(next: fn, label: string?, ...more: string | int): outer throws Offline catches Gone halts stop reads counter effects step implicit calls hook {\n  next();\n}";
                let content = format!(
                    "namespace a {{\n  exception Offline;\n  exception Gone;\n  state counter: single<int>;\n  effect fn step(): effects counter.put;\n  effect fn stop(): effects counter.put;\n  implicit fn hook(): void;\n  /** 説明 */\n  {decorator}\n}}\n"
                );
                let got = ir(&content);
                assert_eq!(
                    decorators(&got, "a"),
                    [&Decorator {
                        name: "a.audited".to_string(),
                        description: Some(prose("説明", "説明")),
                        decorators: vec![],
                        span: span_of(PATH, &content, decorator),
                        project: None,
                        exported: true,
                        params: vec![
                            Param {
                                name: "label".to_string(),
                                type_: typed(vec![core_type(CoreName::String)]),
                                optional: true,
                                rest: false,
                            },
                            Param {
                                name: "more".to_string(),
                                type_: typed(vec![core_type(CoreName::String), core_type(CoreName::Int)]),
                                optional: false,
                                rest: true,
                            },
                        ],
                        fn_: true,
                        targets: vec![DecoratorTarget::Op],
                        case_targets: vec![],
                        entry: false,
                        hint: false,
                        repeatable: true,
                        fakeable: false,
                        throws: vec![],
                        outer_throws: vec![ThrowsClause { exceptions: vec!["a.Offline".to_string()], relations: vec![] }],
                        catches: vec![CatchesClause {
                            exceptions: vec!["a.Gone".to_string()],
                            mode: CatchMode::Halts,
                            halts: Some("a.stop".to_string()),
                        }],
                        reads: vec![ReadRef::Direct(DirectRead { state: "a.counter".to_string() })],
                        effects: vec![named_effect("a.step")],
                        implicit_calls: vec![Callee::Op(OpCallee { op: "a.hook".to_string() })],
                        body: decorators(&got, "a")[0].body.clone(),
                        alias: None,
                    }]
                );
            },
        );
        t.case(
            "`span` は、最初のデコレータ、核の印、`export`、`implicit`、`decorator` のうち、最初の字句から、`;` まで。核の印と `exported` は、書いたとおり",
            || {
                let decorated = "@tag()\n@entry\ndecorator fn a();";
                let marked = "@hint\n@fakeable\ndecorator b for model;";
                let exported = "export decorator c for model;";
                let plain = "decorator d = tag();";
                let implicit = "implicit decorator fn e();";
                let content = format!(
                    "decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\n/** 説明 */\n{decorated}\n/** 説明 */\n{marked}\n/** 説明 */\n{exported}\n/** 説明 */\n{plain}\n/** 説明 */\n{implicit}\n"
                );
                let got = ir(&content);
                let found: Vec<(Span, bool, [bool; 4])> = decorators(&got, "")
                    .iter()
                    .skip(1)
                    .map(|each| {
                        (
                            each.span.clone(),
                            each.exported,
                            [each.entry, each.hint, each.repeatable, each.fakeable],
                        )
                    })
                    .collect();
                assert_eq!(
                    found,
                    [
                        (span_of(PATH, &content, decorated), false, [true, false, false, false]),
                        (span_of(PATH, &content, marked), false, [false, true, false, true]),
                        (span_of(PATH, &content, exported), true, [false; 4]),
                        (span_of(PATH, &content, plain), false, [false; 4]),
                        (span_of(PATH, &content, implicit), false, [false; 4]),
                    ]
                );
            },
        );
        t.case(
            "`targets` と `caseTargets`: `for` の後ろを、書いた順に。`read fn` は `read`、`effect fn` は `effect`、`case` は `case` で、絞りを `caseTargets` に",
            || {
                let got = ir("namespace a {\n  model M { }\n  classify K of M { A; B; }\n  state rows: list<M>;\n  classify S of rows { Empty; Full; }\n  decorator one for op, field, state, exception, scalar, model, union, effect, read, param, classify, decorator;\n  decorator two for read fn, case of K, effect fn, case, case of any, case of never, case of M, case of M[], case of Nope, case of a.K, case of K[], case of S;\n}\n");
                let found = decorators(&got, "a");
                assert!(!found[0].fn_);
                assert_eq!(
                    found[0].targets,
                    [
                        DecoratorTarget::Op,
                        DecoratorTarget::Field,
                        DecoratorTarget::State,
                        DecoratorTarget::Exception,
                        DecoratorTarget::Scalar,
                        DecoratorTarget::Model,
                        DecoratorTarget::Union,
                        DecoratorTarget::Effect,
                        DecoratorTarget::Read,
                        DecoratorTarget::Param,
                        DecoratorTarget::Classify,
                        DecoratorTarget::Decorator,
                    ]
                );
                assert!(found[0].case_targets.is_empty());
                let case = DecoratorTarget::Case;
                assert_eq!(
                    found[1].targets,
                    [
                        DecoratorTarget::Read,
                        case.clone(),
                        DecoratorTarget::Effect,
                        case.clone(),
                        case.clone(),
                        case.clone(),
                        case.clone(),
                        case.clone(),
                        case.clone(),
                        case.clone(),
                        case.clone(),
                        case,
                    ]
                );
                assert_eq!(
                    found[1].case_targets,
                    [
                        by_classify("a.K"),
                        CaseKind { classify: None, subject: None },
                        CaseKind { classify: None, subject: None },
                        by_subject(Type::Never(NeverType {})),
                        by_subject(ref_type("a.M")),
                        by_subject(array_type(ref_type("a.M"))),
                        by_subject(ref_type(MISSING_TYPE)),
                        by_classify("a.K"),
                        by_subject(array_type(ref_type(MISSING_TYPE))),
                        by_classify("a.S"),
                    ]
                );
            },
        );
        t.case(
            "引数の `any` の型: `of` は、`any` の後ろの語。`on` は、`状態.操作`。`case` は、ケースの絞り。`optional` は、末尾の `?`",
            || {
                let got = ir("namespace a {\n  model M { }\n  classify K of M { A; B; }\n  state rows: list<M>;\n  exception Gone;\n  classify Failure of any exception { Soft: any exception as Gone; }\n  decorator fn d(a: any exception, b: any effect?, c: any state, d: any op, e: any model, f: any variant, g: any effect on rows.put, h: any effect on nope.post?, n: any effect on M.delete, o: any state on rows.put, i: any case, j: any case of K?, k: any case of never, l: any case of M, p: any case of Failure, ...m: any op);\n}\n");
                let found = decorators(&got, "a");
                let any = |of: AnyOf| ParamType::Any(AnyParam { of, on: None, case: None });
                let on = |state: &str, operation: Operation| {
                    ParamType::Any(AnyParam {
                        of: AnyOf::Effect,
                        on: Some(EffectOn { state: state.to_string(), operation }),
                        case: None,
                    })
                };
                let case = |case: CaseKind| ParamType::Any(AnyParam { of: AnyOf::Case, on: None, case: Some(case) });
                let params: Vec<(&str, ParamType, bool, bool)> = found[0]
                    .params
                    .iter()
                    .map(|param| (param.name.as_str(), param.type_.clone(), param.optional, param.rest))
                    .collect();
                assert_eq!(
                    params,
                    [
                        ("a", any(AnyOf::Exception), false, false),
                        ("b", any(AnyOf::Effect), true, false),
                        ("c", any(AnyOf::State), false, false),
                        ("d", any(AnyOf::Op), false, false),
                        ("e", any(AnyOf::Model), false, false),
                        ("f", any(AnyOf::Variant), false, false),
                        ("g", on("a.rows", Operation::Put), false, false),
                        ("h", on(MISSING_STATE, Operation::Post), true, false),
                        ("n", on(MISSING_STATE, Operation::Delete), false, false),
                        ("o", any(AnyOf::State), false, false),
                        ("i", case(CaseKind { classify: None, subject: None }), false, false),
                        ("j", case(by_classify("a.K")), true, false),
                        ("k", case(by_subject(Type::Never(NeverType {}))), false, false),
                        ("l", case(by_subject(ref_type("a.M"))), false, false),
                        ("p", case(by_classify("a.Failure")), false, false),
                        ("m", any(AnyOf::Op), false, true),
                    ]
                );
            },
        );
        t.case(
            "引数の、ほかの型: `types` は、`|` で並べた型。`OptionalType` になる型は、中の型で、`optional` が真。名前だけの union は、その union。指す先のない名前は、代わり",
            || {
                let got = ir("namespace a {\n  model M { }\n  exception E;\n  union Names { E; }\n  state rows: list<M>;\n  decorator fn d(a: int | float, b: M[]?, c: nullable<M> | string, d: Names, e: Nope, f: rows, g: \"x\" | \"y\");\n  decorator fn e(...rest: nullable<M>);\n}\n");
                let found = decorators(&got, "a");
                let params: Vec<(ParamType, bool)> =
                    found[0].params.iter().map(|param| (param.type_.clone(), param.optional)).collect();
                assert_eq!(
                    params,
                    [
                        (typed(vec![core_type(CoreName::Int), core_type(CoreName::Float)]), false),
                        (typed(vec![array_type(ref_type("a.M"))]), true),
                        (typed(vec![ref_type("a.M"), core_type(CoreName::String)]), true),
                        (typed(vec![ref_type("a.Names")]), false),
                        (typed(vec![ref_type(MISSING_TYPE)]), false),
                        (typed(vec![ref_type(MISSING_TYPE)]), false),
                        (typed(vec![string_literal("x"), string_literal("y")]), false),
                    ]
                );
                let rest = &found[1].params[0];
                assert_eq!((rest.type_.clone(), rest.optional, rest.rest), (typed(vec![ref_type("a.M")]), false, true));
            },
        );
        t.case(
            "節: `throws` と `outer throws` は、節ごとに。`catches` の `mode` と `halts`。`reads` と `implicit calls` は、最初の一つだけ。指す先のない名前は、代わり",
            || {
                let got = ir("namespace a {\n  exception E;\n  exception F;\n  union Both { F; E; }\n  state rows: list<string>;\n  read fn all(): string[] reads rows;\n  effect fn add(): effects rows.post;\n  implicit fn hook(): void;\n  decorator fn d():\n    throws E prevents effects\n    outer throws Both keeps effects\n    throws Nope\n    outer throws F\n    catches E recovers\n    catches F, Nope ignores\n    catches Both halts add\n    catches E halts Nope\n    catches E halts rows\n    reads all, rows, all, Nope\n    reads rows\n    effects add, rows.put, Nope, add\n    implicit calls hook, Nope, hook, all;\n  decorator tagged for model: implicit calls hook, all;\n}\n");
                let found = decorators(&got, "a");
                let d = found[0];
                let clause = |exceptions: &[&str], relations: &[RelationKind]| ThrowsClause {
                    exceptions: exceptions.iter().map(|name| name.to_string()).collect(),
                    relations: relations.iter().map(|kind| Relation { kind: kind.clone() }).collect(),
                };
                let catches = |exceptions: &[&str], mode: CatchMode, halts: Option<&str>| CatchesClause {
                    exceptions: exceptions.iter().map(|name| name.to_string()).collect(),
                    mode,
                    halts: halts.map(str::to_string),
                };
                assert_eq!(d.throws, [clause(&["a.E"], &[RelationKind::Prevents]), clause(&[MISSING_EXCEPTION], &[])]);
                assert_eq!(d.outer_throws, [clause(&["a.F", "a.E"], &[RelationKind::Keeps]), clause(&["a.F"], &[])]);
                assert_eq!(
                    d.catches,
                    [
                        catches(&["a.E"], CatchMode::Recovers, None),
                        catches(&["a.F", MISSING_EXCEPTION], CatchMode::Ignores, None),
                        catches(&["a.F", "a.E"], CatchMode::Halts, Some("a.add")),
                        catches(&["a.E"], CatchMode::Halts, Some(MISSING_EFFECT)),
                        catches(&["a.E"], CatchMode::Halts, Some(MISSING_EFFECT)),
                    ]
                );
                let rows = ReadRef::Direct(DirectRead { state: "a.rows".to_string() });
                assert_eq!(d.reads, [named_read("a.all"), rows, named_read(MISSING_READ)]);
                assert_eq!(
                    d.effects,
                    [
                        named_effect("a.add"),
                        direct_effect("a.rows", Operation::Put),
                        named_effect(MISSING_EFFECT),
                        named_effect("a.add"),
                    ]
                );
                assert_eq!(
                    d.implicit_calls,
                    [
                        Callee::Op(OpCallee { op: "a.hook".to_string() }),
                        Callee::Op(OpCallee { op: MISSING_FN.to_string() }),
                        Callee::Read(ReadCallee { read: "a.all".to_string() }),
                    ]
                );
                assert_eq!(
                    found[1].implicit_calls,
                    [
                        Callee::Op(OpCallee { op: "a.hook".to_string() }),
                        Callee::Read(ReadCallee { read: "a.all".to_string() }),
                    ]
                );
            },
        );
        t.case(
            "節の名前の、最初の要素が、引数の名前なら、`$param:` の綴り（二つ目から先の要素は、残らない）。残りの引数も、同じ。包む相手を受ける引数と、宣言の名前は、引数に数えない。`implicit calls` は、引数の名前でも、表を引く",
            || {
                let got = ir("namespace a {\n  exception next;\n  state table: list<string>;\n  implicit fn hook(): void;\n  implicit fn write(): void;\n  decorator fn d(next: fn, error: any exception, table: any state, write: any effect, ...more: any exception):\n    throws error, next, more\n    outer throws error\n    catches error halts write\n    catches more recovers\n    reads table, table.rows\n    effects write, table.put\n    implicit calls write, hook {\n    next();\n  }\n  decorator fn e(): throws error reads table;\n}\n");
                let found = decorators(&got, "a");
                let d = found[0];
                assert_eq!(d.throws[0].exceptions, ["$param:error", "a.next", "$param:more"]);
                assert_eq!(d.outer_throws[0].exceptions, ["$param:error"]);
                assert_eq!(d.catches[0].exceptions, ["$param:error"]);
                assert_eq!(d.catches[0].halts.as_deref(), Some("$param:write"));
                assert_eq!(d.catches[1].exceptions, ["$param:more"]);
                let table = ReadRef::Direct(DirectRead { state: "$param:table".to_string() });
                assert_eq!(d.reads, [table]);
                assert_eq!(
                    d.implicit_calls,
                    [
                        Callee::Op(OpCallee { op: "a.write".to_string() }),
                        Callee::Op(OpCallee { op: "a.hook".to_string() }),
                    ]
                );
                assert_eq!(d.effects, [named_effect("$param:write"), named_effect("$param:table")]);
                assert_eq!(found[1].throws[0].exceptions, [MISSING_EXCEPTION]);
                assert_eq!(found[1].reads, [ReadRef::Direct(DirectRead { state: "a.table".to_string() })]);
            },
        );
        t.case(
            "名前付きデコレータ: `alias` の `target` は、元のデコレータ。指さなければ、代わり。`args` は、`=` の後ろの適用の、引数の表。ほかの並びは、空で、`fn` は、偽",
            || {
                let got = ir("namespace b { decorator far(name: string) for model; }\nnamespace a {\n  model M { }\n  decorator plain(name: string) for model;\n  decorator one = plain(\"x\");\n  decorator two = b.far(\"y\");\n  decorator three = Nope();\n  decorator four = M();\n}\n");
                let found = decorators(&got, "a");
                let targets: Vec<Option<&str>> = found
                    .iter()
                    .map(|each| each.alias.as_ref().map(|alias| alias.target.as_str()))
                    .collect();
                assert_eq!(
                    targets,
                    [None, Some("a.plain"), Some("b.far"), Some(MISSING_DECORATOR), Some(MISSING_DECORATOR)]
                );
                let one = found[1];
                assert_eq!(
                    one.alias.as_ref().map(|alias| alias.args.clone()),
                    Some(vec![Arg {
                        param: "name".to_string(),
                        value: ArgValue::Literal(LiteralValue {
                            literal: Literal::String(StringLiteral { value: "x".to_string() }),
                        }),
                    }])
                );
                assert!(!one.fn_ && one.params.is_empty() && one.targets.is_empty());
                assert!(one.case_targets.is_empty() && one.throws.is_empty());
            },
        );
        t.case(
            "同じ名前の宣言は、宣言ごとに、一つ。名前の指す宣言は、種類を問わず、先頭に書いたもの。頭に誤りのある宣言は、指さず、入らない",
            || {
                let got = ir("decorator twin for model;\ndecorator twin for state;\nmodel late { }\ndecorator late for model;\ndecorator broken model;\ndecorator a = twin();\ndecorator b = late();\ndecorator c = broken();\n");
                let found = decorators(&got, "");
                let names: Vec<&str> = found.iter().map(|each| each.name.as_str()).collect();
                assert_eq!(names, ["twin", "twin", "late", "a", "b", "c"]);
                assert_eq!(found[0].targets, [DecoratorTarget::Model]);
                assert_eq!(found[1].targets, [DecoratorTarget::State]);
                let targets: Vec<Option<&str>> = found[3..]
                    .iter()
                    .map(|each| each.alias.as_ref().map(|alias| alias.target.as_str()))
                    .collect();
                assert_eq!(targets, [Some("twin"), Some(MISSING_DECORATOR), Some(MISSING_DECORATOR)]);
            },
        );
        t.case(
            "IR の並びは、ほかの種類の宣言と合わせて、書いた順。語彙のファイルの宣言も入る",
            || {
                let got = analyzed(
                    &[(
                        PATH,
                        "decorator a for model;\nmodel M { }\ndecorator fn b();\n",
                    )],
                    &[(HTTP, "decorator c for state;\n")],
                )
                .program;
                assert_eq!(decl_names(&got, ""), ["a", "M", "b", "c"]);
            },
        );
        t.case(
            "`implicit calls` に書いた、state の操作も、`DirectEffect` の `EffectCallee`",
            || {
                let got = ir("namespace a {\n  state rows: list<string>;\n  decorator fn d(): implicit calls rows.post;\n}\n");
                assert_eq!(
                    decorators(&got, "a")[0].implicit_calls,
                    [Callee::Effect(EffectCallee {
                        effect: direct_effect("a.rows", Operation::Post),
                    })]
                );
            },
        );
    }

    fn analyzer_req60(&self, t: &mut Suite) {
        t.case(
            "`namespace`、`state`、`target`、`span`。`deep` は、`.**` を書いたか。`to` の後ろの名前は、書いたまま",
            || {
                let shallow = "bind orders to store.*;";
                let deep = "bind far to a.store.inner.**;";
                let content = format!(
                    "namespace a {{\n  state orders: list<string>;\n  state far: list<string>;\n  {shallow}\n  {deep}\n}}\n"
                );
                let got = ir(&content);
                assert_eq!(
                    got.binds,
                    [
                        Bind {
                            namespace: "a".to_string(),
                            state: "a.orders".to_string(),
                            target: BindTarget { namespace: "store".to_string(), deep: false },
                            span: span_of(PATH, &content, shallow),
                        },
                        Bind {
                            namespace: "a".to_string(),
                            state: "a.far".to_string(),
                            target: BindTarget { namespace: "a.store.inner".to_string(), deep: true },
                            span: span_of(PATH, &content, deep),
                        },
                    ]
                );
            },
        );
        t.case(
            "`state` が、state を指さなければ、代わり: 宣言のない名前、state でない宣言、頭に誤りのある state。ファイルの直下の `namespace` は、空",
            || {
                let got = ir("model M { }\nstate broken list<M>;\nbind nope to store.*;\nbind M to store.*;\nbind broken to store.*;\n");
                let found: Vec<(&str, &str)> =
                    got.binds.iter().map(|bind| (bind.namespace.as_str(), bind.state.as_str())).collect();
                assert_eq!(found, [("", MISSING_STATE); 3]);
            },
        );
        t.case(
            "並びは、仕様のファイル、語彙のファイルの順で、書いた順（名前空間の順では、ない）。頭に誤りのある `bind` は、入らない。`decls` には、入らない",
            || {
                let got = analyzed(
                    &[(PATH, "namespace a { state s: list<string>; }\nnamespace b { state t: list<string>; bind t to one.*; }\nnamespace a { bind s to two.*; bind s two.*; }\n")],
                    &[(HTTP, "namespace a { bind s to three.*; }\n")],
                )
                .program;
                let found: Vec<&str> = got.binds.iter().map(|bind| bind.target.namespace.as_str()).collect();
                assert_eq!(found, ["one", "two", "three"]);
                assert_eq!(decl_names(&got, "a"), ["a.s"]);
            },
        );
    }
    fn analyzer_req62(&self, t: &mut Suite) {
        const KINDS: &str = "decorator k(onScalar: string) for scalar;\n  decorator k(onModel: string) for model;\n  decorator k(onUnion: string) for union;\n  decorator k(onState: string) for state;\n  decorator k(onException: string) for exception;\n  decorator k(onEffect: string) for effect;\n  decorator k(onRead: string) for read;\n  decorator k(onClassify: string) for classify;\n  decorator fn k(next: fn, onOp: string);\n  decorator k(onDecorator: string) for decorator;\n  decorator k(onField: string) for field;\n  decorator k(onCase: string) for case;\n  decorator k(onParam: string) for param;\n";
        t.case(
            "要素の前の適用一つは、`Application` 一つ: `decorator` は、指す宣言の `name`、`via` は、持たず、`span` は、`@` から `)` まで（引数を書かなければ、名前まで）",
            || {
                let content = "namespace a {\n  decorator tag(label: string, n: int) for model;\n  decorator plain for model;\n  @tag(\"x\", n: 3)\n  @plain\n  model M { }\n}\n";
                let got = clean_ir(content);
                assert_eq!(
                    applications(&got, "a", "a.M"),
                    [
                        Application {
                            decorator: "a.tag".to_string(),
                            via: None,
                            args: vec![
                                Arg {
                                    param: "label".to_string(),
                                    value: ArgValue::Literal(LiteralValue {
                                        literal: Literal::String(StringLiteral { value: "x".to_string() }),
                                    }),
                                },
                                Arg {
                                    param: "n".to_string(),
                                    value: ArgValue::Literal(LiteralValue {
                                        literal: Literal::Int(IntLiteral { value: 3 }),
                                    }),
                                },
                            ],
                            span: span_of(PATH, content, "@tag(\"x\", n: 3)"),
                        },
                        Application {
                            decorator: "a.plain".to_string(),
                            via: None,
                            args: vec![],
                            span: span_of(PATH, content, "@plain"),
                        },
                    ]
                );
            },
        );
        t.case(
            "同じ名前のデコレータの宣言は、付けた要素の、付け先の種類を `targets` に持つ、先頭のものに結ぶ: 宣言は、頭の語（op は `op`、デコレータの宣言は `decorator`）。核の印は、適用でない",
            || {
                let content = format!(
                    "namespace a {{\n  {KINDS}  @k(\"v\") scalar S extends string;\n  @k(\"v\") model M {{ f: string; }}\n  @k(\"v\") union U {{ A: M; }}\n  @k(\"v\") state s: single<int>;\n  @k(\"v\") exception E(p: string);\n  @k(\"v\") effect fn e(p: int): effects s.put;\n  @k(\"v\") read fn r(p: int): int reads s;\n  @k(\"v\") classify C of int {{ Low; High; }}\n  @k(\"v\") fn o(p: int): void;\n  @k(\"v\")\n  @hint\n  decorator d for model;\n}}\n"
                );
                let got = ir(&content);
                let found: Vec<(&str, Vec<String>)> = ["S", "M", "U", "s", "E", "e", "r", "C", "o", "d"]
                    .into_iter()
                    .map(|name| (name, bound(applications(&got, "a", &format!("a.{name}")))))
                    .collect();
                let want = |name: &'static str, param: &str| (name, vec![format!("a.k({param}: \"v\")")]);
                assert_eq!(
                    found,
                    [
                        want("S", "onScalar"),
                        want("M", "onModel"),
                        want("U", "onUnion"),
                        want("s", "onState"),
                        want("E", "onException"),
                        want("e", "onEffect"),
                        want("r", "onRead"),
                        want("C", "onClassify"),
                        want("o", "onOp"),
                        want("d", "onDecorator"),
                    ]
                );
            },
        );
        t.case(
            "model のフィールドと `override` の種類は `field`、classify のケースは `case`、op、exception、effect、read の引数は `param`",
            || {
                let content = format!(
                    "namespace a {{\n  {KINDS}  state s: single<int>;\n  model M {{ @k(\"v\") f: string; g: string; }}\n  model N extends M {{ @k(\"w\") override g: string; }}\n  exception E(@k(\"v\") p: string);\n  effect fn e(@k(\"v\") p: int): effects s.put;\n  read fn r(@k(\"v\") p: int): int reads s;\n  classify C of int {{ @k(\"v\") Low; High; }}\n  fn o(q: int, @k(\"v\") p: int): void;\n}}\n"
                );
                let got = ir(&content);
                let spaces = models(&got, "a");
                let fields: Vec<(&str, Vec<String>)> = spaces
                    .iter()
                    .flat_map(|model| &model.fields)
                    .map(|field| (field.name.as_str(), bound(&field.decorators)))
                    .collect();
                let on_field = |text: &str| vec![format!("a.k(onField: {text:?})")];
                assert_eq!(
                    fields,
                    [
                        ("f", on_field("v")),
                        ("g", vec![]),
                        ("f", on_field("v")),
                        ("g", on_field("w")),
                    ]
                );
                let cases: Vec<Vec<String>> = classify_named(&got, "a.C")
                    .cases
                    .iter()
                    .map(|case| bound(&case.decorators))
                    .collect();
                assert_eq!(cases, [vec!["a.k(onCase: \"v\")".to_string()], vec![]]);
                let on_param = vec!["a.k(onParam: \"v\")".to_string()];
                for name in ["a.E", "a.e", "a.r"] {
                    let params: Vec<Vec<String>> = param_applications(&got, "a", name)
                        .into_iter()
                        .map(bound)
                        .collect();
                    assert_eq!(params, std::slice::from_ref(&on_param), "{name}");
                }
                let params: Vec<Vec<String>> = param_applications(&got, "a", "a.o")
                    .into_iter()
                    .map(bound)
                    .collect();
                assert_eq!(params, [vec![], on_param]);
            },
        );
        t.case(
            "指す宣言がない適用は、`decorator` が、代わり `$missing:decorator` で、`args` は、空: 宣言のない名前、デコレータでない宣言の名前、付け先の種類を持たない宣言",
            || {
                let content = "namespace a {\n  decorator onState(n: int) for state;\n  model Other { }\n  @nope(1)\n  @Other(2)\n  @onState(3)\n  model M { }\n}\n";
                let got = ir(content);
                let found = applications(&got, "a", "a.M");
                assert_eq!(bound(found), vec![format!("{MISSING_DECORATOR}()"); 3]);
                let spans: Vec<&Span> = found.iter().map(|application| &application.span).collect();
                assert_eq!(
                    spans,
                    [
                        &span_of(PATH, content, "@nope(1)"),
                        &span_of(PATH, content, "@Other(2)"),
                        &span_of(PATH, content, "@onState(3)"),
                    ]
                );
            },
        );
        t.case(
            "名前付きデコレータを指す適用: `decorator` は、その `alias.target`、`via` は、その `name`、`args` は、その `alias.args`。値の名前は、名前付きデコレータの名前空間から探す。名前付きデコレータを元にした名前付きデコレータの `alias.args` は、名前を書いた引数だけ。同じ名前の宣言が、いくつもある元は、先頭の宣言の引数",
            || {
                let content = "namespace b {\n  model T { }\n  decorator tag(label: string, what: any model) for model;\n  export decorator short = tag(\"x\", T);\n  export decorator lost = nope(\"x\", n: 1);\n  export decorator twice = short(\"y\", extra: 1);\n  decorator many(first: string) for model;\n  decorator many(second: string) for scalar;\n  export decorator first = many(\"z\");\n}\nnamespace a {\n  model T { }\n  @b.short(\"ignored\")\n  @b.lost\n  @b.twice\n  @b.first\n  model M { }\n}\n";
                let got = ir(content);
                let found = applications(&got, "a", "a.M");
                assert_eq!(
                    bound(found),
                    [
                        "b.tag via b.short(label: \"x\", what: ref b.T)".to_string(),
                        format!("{MISSING_DECORATOR} via b.lost()"),
                        "b.short via b.twice(extra: 1)".to_string(),
                        "b.many via b.first(first: \"z\")".to_string(),
                    ]
                );
                assert_eq!(found[0].span, span_of(PATH, content, "@b.short(\"ignored\")"));
                let alias = decorators(&got, "b")
                    .into_iter()
                    .find(|decorator| decorator.name == "b.short")
                    .and_then(|decorator| decorator.alias.clone());
                assert_eq!(alias.map(|alias| (alias.target, alias.args)), Some(("b.tag".to_string(), found[0].args.clone())));
            },
        );
        t.case(
            "名前付きデコレータは、元の、先頭の宣言が当たる要素に、当たる。元が、名前付きデコレータか、ないときは、どの要素にも当たる。当たらない適用は、代わりで、`via` を持たない",
            || {
                let content = "namespace a {\n  decorator tag(label: string) for state;\n  decorator short = tag(\"x\");\n  decorator many(first: string) for scalar;\n  decorator many(second: string) for model;\n  decorator first = many(\"z\");\n  decorator twice = short();\n  decorator lost = nope(\"x\");\n  @short @first @twice @lost\n  model M { }\n  @short\n  state s: single<int>;\n  @first\n  scalar S extends string;\n}\n";
                let got = ir(content);
                assert_eq!(
                    bound(applications(&got, "a", "a.M")),
                    [
                        format!("{MISSING_DECORATOR}()"),
                        format!("{MISSING_DECORATOR}()"),
                        "a.short via a.twice()".to_string(),
                        format!("{MISSING_DECORATOR} via a.lost()"),
                    ]
                );
                assert_eq!(bound(applications(&got, "a", "a.s")), ["a.tag via a.short(label: \"x\")"]);
                assert_eq!(bound(applications(&got, "a", "a.S")), ["a.many via a.first(first: \"z\")"]);
            },
        );
        t.case(
            "classify のケースに付けた適用は、`caseTargets` のどれかが、その classify に当たる、先頭の宣言に結ぶ: classify の名前、対象の型、絞りのない `case`。どれも当たらなければ、代わり",
            || {
                let content = "namespace a {\n  model M { id: string; }\n  model N { id: string; }\n  state rows: list<M>;\n  decorator byName(n: string) for case of Size;\n  decorator byType(t: string) for case of M;\n  decorator byNever(v: string) for case of never;\n  decorator anyCase(a: string) for case of any;\n  decorator bare(b: string) for case;\n  decorator mixed(m: string) for op, case of never, case of Size;\n  classify Size of M { @byName(\"v\") @byType(\"v\") @byNever(\"v\") @anyCase(\"v\") @bare(\"v\") @mixed(\"v\") Small; Large; }\n  classify Actor of never { @byName(\"v\") @byType(\"v\") @byNever(\"v\") @anyCase(\"v\") @bare(\"v\") @mixed(\"v\") Customer; }\n  classify Other of N { @byName(\"v\") @byType(\"v\") @byNever(\"v\") @mixed(\"v\") A; B; }\n  classify Maybe of M? { @byType(\"v\") @bare(\"v\") Here: M? as M; Gone: M? as else; }\n  classify Load of rows { @byType(\"v\") @byNever(\"v\") @anyCase(\"v\") Idle; Busy; }\n}\n";
                let got = ir(content);
                let first = |name: &str| bound(&classify_named(&got, name).cases[0].decorators);
                let lost = format!("{MISSING_DECORATOR}()");
                assert_eq!(
                    first("a.Size"),
                    [
                        "a.byName(n: \"v\")".to_string(),
                        "a.byType(t: \"v\")".to_string(),
                        lost.clone(),
                        "a.anyCase(a: \"v\")".to_string(),
                        "a.bare(b: \"v\")".to_string(),
                        "a.mixed(m: \"v\")".to_string(),
                    ]
                );
                assert_eq!(
                    first("a.Actor"),
                    [
                        lost.clone(),
                        lost.clone(),
                        "a.byNever(v: \"v\")".to_string(),
                        "a.anyCase(a: \"v\")".to_string(),
                        "a.bare(b: \"v\")".to_string(),
                        "a.mixed(m: \"v\")".to_string(),
                    ]
                );
                assert_eq!(first("a.Other"), vec![lost.clone(); 4]);
                assert_eq!(first("a.Maybe"), [lost.clone(), "a.bare(b: \"v\")".to_string()]);
                assert_eq!(first("a.Load"), [lost.clone(), lost, "a.anyCase(a: \"v\")".to_string()]);
            },
        );
        t.case(
            "同じ名前の、ケースのデコレータの宣言は、その classify に当たる、先頭のものに結ぶ。対象の型が、代わりを含めば、どの classify にも当たる",
            || {
                let content = "namespace a {\n  model M { id: string; }\n  decorator d(byType: string) for case of M;\n  decorator d(onModel: string) for model;\n  decorator lost(l: string) for case of Nope;\n  classify Size of M { @d(\"v\") @lost(\"v\") Small; Large; }\n  classify Actor of never { @d(\"v\") @lost(\"v\") Customer; }\n  classify Gone of Missing { @d(\"v\") A; B; }\n}\n";
                let got = ir(content);
                let first = |name: &str| bound(&classify_named(&got, name).cases[0].decorators);
                assert_eq!(first("a.Size"), ["a.d(byType: \"v\")", "a.lost(l: \"v\")"]);
                assert_eq!(first("a.Actor"), [format!("{MISSING_DECORATOR}()"), "a.lost(l: \"v\")".to_string()]);
                assert_eq!(first("a.Gone"), ["a.d(byType: \"v\")"]);
            },
        );
        t.case(
            "引数の表: 名前を書いた引数は、書いた名前。位置の引数は、同じ位置の宣言の引数の `name`。同じ位置に、宣言の引数がなければ、並べない",
            || {
                let content = "decorator d(first: string, second: int) for model;\n@d(1, 2, 3, second: 4, other: 5)\nmodel M { }\n@d(\"x\")\nmodel N { }\n@d(second: 1, first: 2)\nmodel Named { }\n";
                let got = ir(content);
                assert_eq!(
                    bound(applications(&got, "", "M")),
                    ["d(first: 1, second: 2, second: 4, other: 5)"]
                );
                assert_eq!(bound(applications(&got, "", "N")), ["d(first: \"x\")"]);
                assert_eq!(bound(applications(&got, "", "Named")), ["d(second: 1, first: 2)"]);
            },
        );
        t.case(
            "引数の表: 残りの引数の位置と、それより後ろの、位置の引数は、まとめて一つの `ListValue`",
            || {
                let content = "decorator d(first: string, ...more: int) for model;\n@d(\"x\", 1, 2, 3, named: 0)\nmodel M { }\n@d(\"x\", 1)\nmodel One { }\n@d(\"x\")\nmodel None { }\ndecorator all(...more: int) for model;\n@all(1, 2)\nmodel All { }\n";
                let got = ir(content);
                assert_eq!(
                    bound(applications(&got, "", "M")),
                    ["d(first: \"x\", more: [1, 2, 3], named: 0)"]
                );
                assert_eq!(bound(applications(&got, "", "One")), ["d(first: \"x\", more: [1])"]);
                assert_eq!(bound(applications(&got, "", "None")), ["d(first: \"x\")"]);
                assert_eq!(bound(applications(&got, "", "All")), ["all(more: [1, 2])"]);
            },
        );
        t.case(
            "値の表: `[…]` は `ListValue`（中も、同じ表）、リテラル一つは `LiteralValue`、`duration` は、ナノ秒の `DurationLiteral`",
            || {
                let content = "decorator d(...values: string) for model;\nmodel T { }\n@d(\"s\", 3, 1.5, true, false, 5s, 2ms, [\"a\", [T, 1]], [])\nmodel M { }\n";
                let got = ir(content);
                assert_eq!(
                    bound(applications(&got, "", "M")),
                    ["d(values: [\"s\", 3, 1.5, true, false, 5000000000ns, 2000000ns, [\"a\", [ref T, 1]], []])"]
                );
            },
        );
        t.case(
            "名前の表: 宣言を指す名前は `RefValue`、アームを持つ union の後ろの名前は `VariantValue`、classify の後ろの名前は `CaseValue`（アームとケースにあるかは、見ない）、ほかは、代わり `$missing:decl`",
            || {
                let content = "namespace b {\n  export model T { }\n}\nnamespace a {\n  decorator d(...values: string) for model;\n  model Ready { }\n  union Page { Ready: Ready; }\n  union Names { }\n  state phase: single<int>;\n  classify Actor of int { Customer; Staff; }\n  exception Gone;\n  classify Phase of phase { Early: 0; Late; }\n  classify Failure of any exception { Soft: any exception as Gone; }\n  @d(b.T, Page, Page.Ready, Page.Nope, Actor.Customer, Actor.Nope, Phase.Late, Failure.Soft, a.Page.Ready, Names.X, Ready.X, nope, nope.X, b.T.X)\n  model M { }\n}\n";
                let got = ir(content);
                assert_eq!(
                    bound(applications(&got, "a", "a.M")),
                    [format!(
                        "a.d(values: [ref b.T, ref a.Page, variant a.Page Ready, variant a.Page Nope, case a.Actor Customer, case a.Actor Nope, case a.Phase Late, case a.Failure Soft, variant a.Page Ready, ref {MISSING_DECL}, ref {MISSING_DECL}, ref {MISSING_DECL}, ref {MISSING_DECL}, ref {MISSING_DECL}])"
                    )]
                );
            },
        );
        t.case(
            "名前の表: op、exception、effect、read と、その引数に付けた適用の、修飾しない名前で、その宣言の引数の名前は、`$param:名前`。同じ名前の宣言より、先。ほかの要素では、引数の名前でない",
            || {
                let content = "namespace a {\n  decorator d(...values: string) for op, exception, effect, read, param, model;\n  state s: single<int>;\n  model id { }\n  @d(id, a.id, other)\n  fn o(@d(id, other) id: int, @d(id) other: int): void;\n  @d(id)\n  exception E(@d(id) id: string);\n  @d(id)\n  effect fn e(@d(id) id: int): effects s.put;\n  @d(id)\n  read fn r(@d(id) id: int): int reads s;\n  @d(id, other)\n  model M { }\n}\n";
                let got = ir(content);
                let own = |names: &str| vec![format!("a.d(values: [{names}])")];
                assert_eq!(
                    bound(applications(&got, "a", "a.o")),
                    own("ref $param:id, ref a.id, ref $param:other")
                );
                let params: Vec<Vec<String>> = param_applications(&got, "a", "a.o").into_iter().map(bound).collect();
                assert_eq!(
                    params,
                    [own("ref $param:id, ref $param:other"), own("ref $param:id")]
                );
                for name in ["a.E", "a.e", "a.r"] {
                    assert_eq!(bound(applications(&got, "a", name)), own("ref $param:id"), "{name}");
                    let params: Vec<Vec<String>> = param_applications(&got, "a", name).into_iter().map(bound).collect();
                    assert_eq!(params, [own("ref $param:id")], "{name}");
                }
                assert_eq!(
                    bound(applications(&got, "a", "a.M")),
                    own(&format!("ref a.id, ref {MISSING_DECL}"))
                );
            },
        );
        t.case(
            "値の表: `|` でつないだ名前は `RefsValue`。名前だけの union は、その `members` の `target`（代わり `$missing:member` は、`$missing:decl`）、ほかの宣言は、その `name`、ほか（リテラルも）は、代わり `$missing:decl`",
            || {
                let content = "namespace a {\n  decorator d(...values: string) for model;\n  exception E1;\n  exception E2;\n  union Errors { E1; E2; Nope; }\n  model T { }\n  union Page { Ready: T; }\n  @d(T | Page, Errors | T | nope | \"x\" | Page.Ready, [T | T])\n  model M { }\n}\n";
                let got = ir(content);
                assert_eq!(
                    bound(applications(&got, "a", "a.M")),
                    [format!(
                        "a.d(values: [refs a.T | a.Page, refs a.E1 | a.E2 | {MISSING_DECL} | a.T | {MISSING_DECL} | {MISSING_DECL} | {MISSING_DECL}, [refs a.T | a.T]])"
                    )]
                );
            },
        );
        t.case(
            "説明のコメントの、文章のあるデコレータのタグは、文章を、位置の引数に書いた適用で、要素の前の適用より先に、書いた順に並ぶ。`span` は、`@` から、名前まで。名前付きデコレータを指すタグの `args` は、その `alias.args`",
            || {
                let content = "namespace a {\n  decorator note(text: string) for op, field;\n  decorator other(words: string) for op, field;\n  decorator short = note(\"x\");\n  decorator fn tag(next: fn, label: string);\n  /**\n   * 説明。\n   * @a.note 一つ目の\n   *   続き\n   * @param p 引数\n   * @a.other 二つ目\n   * @b.nope 三つ目\n   * @a.short 四つ目\n   */\n  @tag(\"x\")\n  fn o(p: int): void;\n  model M {\n    /** @a.other フィールド */\n    f: string;\n  }\n}\n";
                let got = ir(content);
                let found = applications(&got, "a", "a.o");
                assert_eq!(
                    bound(found),
                    [
                        "a.note(text: \"一つ目の\\n  続き\")".to_string(),
                        "a.other(words: \"二つ目\")".to_string(),
                        format!("{MISSING_DECORATOR}()"),
                        "a.note via a.short(text: \"x\")".to_string(),
                        "a.tag(label: \"x\")".to_string(),
                    ]
                );
                let spans: Vec<&Span> = found.iter().map(|application| &application.span).collect();
                assert_eq!(
                    spans,
                    [
                        &span_of(PATH, content, "@a.note"),
                        &head_span(content, "@a.other 二つ目", 8),
                        &span_of(PATH, content, "@b.nope"),
                        &span_of(PATH, content, "@a.short"),
                        &span_of(PATH, content, "@tag(\"x\")"),
                    ]
                );
                let fields: Vec<Vec<String>> = models(&got, "a")[0]
                    .fields
                    .iter()
                    .map(|field| bound(&field.decorators))
                    .collect();
                assert_eq!(fields, [["a.other(words: \"フィールド\")"]]);
            },
        );
        t.case(
            "同じ種類を `targets` に持つ宣言が、いくつもあれば、先頭。名前が、頭に誤りのある宣言を指せば、指す宣言は、ない",
            || {
                let content = "namespace a {\n  decorator b(broken: string) for nope;\n  decorator b(first: string) for scalar;\n  @b(\"v\") scalar T extends string;\n  decorator k(first: string) for scalar;\n  decorator k(second: string) for scalar, model;\n  @k(\"v\") scalar S extends string;\n  @k(\"v\") model M { }\n}\n";
                let got = ir(content);
                assert_eq!(bound(applications(&got, "a", "a.S")), ["a.k(first: \"v\")"]);
                assert_eq!(bound(applications(&got, "a", "a.T")), [format!("{MISSING_DECORATOR}()")]);
                assert_eq!(bound(applications(&got, "a", "a.M")), ["a.k(second: \"v\")"]);
            },
        );
        t.case(
            "適用は、名前の指す先が、デコレータでなくても、同じ名前のデコレータの宣言に結ぶ。名前付きデコレータの元は、名前がデコレータを指すときだけで、ほかは、`decorator` が、代わりで、`args` は、空",
            || {
                let content = "namespace a {\n  model X { }\n  decorator X(label: string) for model;\n  decorator y = X(\"v\");\n  @X(\"v\")\n  @y\n  model M { }\n}\n";
                let got = ir(content);
                assert_eq!(
                    bound(applications(&got, "a", "a.M")),
                    ["a.X(label: \"v\")".to_string(), format!("{MISSING_DECORATOR} via a.y()")]
                );
                let alias = decorators(&got, "a")
                    .into_iter()
                    .find_map(|decorator| decorator.alias.clone());
                assert_eq!(
                    alias.map(|alias| (alias.target, alias.args)),
                    Some((MISSING_DECORATOR.to_string(), vec![]))
                );
            },
        );
        t.case(
            "語彙のファイルのデコレータにも結ぶ",
            || {
                let vocabulary =
                    "namespace http {\n  export decorator route(path: string) for op, effect;\n}\n";
                let content = "namespace a {\n  @http.route(\"/x\")\n  fn o(): void;\n}\n";
                let got = analyzed(&[(PATH, content)], &[(HTTP, vocabulary)]).program;
                assert_eq!(
                    bound(applications(&got, "a", "a.o")),
                    ["http.route(path: \"/x\")"]
                );
            },
        );
    }

    fn analyzer_req63(&self, t: &mut Suite) {
        const STATES: &str = "state rows: list<int>;\n  state other: single<int>;\n  read fn all(): int[] reads rows;\n  effect fn add(): effects rows.post;\n  effect fn del(): effects rows.delete;\n";
        let op_carried = |content: &str, name: &str| -> Carried {
            let got = ir(content);
            let found = ops(&got, "a").into_iter().find(|op| op.name == name);
            found
                .unwrap_or_else(|| panic!("want the op {name}"))
                .carried
                .clone()
        };
        t.case(
            "op の `carried.reads` と `carried.effects` は、宣言の適用の順に、運ぶ宣言の `reads` と `effects` の要素。中身の同じ要素は、最初の一つだけ。`calls` は、空",
            || {
                let content = format!(
                    "namespace a {{\n  {STATES}  decorator fn first(next: fn): reads other, all effects add, rows.put;\n  @repeatable\n  decorator fn second(next: fn): reads rows, other effects del, add, rows.put;\n  @second\n  @first\n  @second\n  fn o(): void reads rows effects add;\n}}\n"
                );
                assert_eq!(
                    op_carried(&content, "a.o"),
                    Carried {
                        reads: vec![
                            ReadRef::Direct(DirectRead { state: "a.rows".to_string() }),
                            ReadRef::Direct(DirectRead { state: "a.other".to_string() }),
                            named_read("a.all"),
                        ],
                        effects: vec![
                            named_effect("a.del"),
                            named_effect("a.add"),
                            direct_effect("a.rows", Operation::Put),
                        ],
                        calls: vec![],
                    }
                );
            },
        );
        t.case(
            "`state` が `$param:名前` の `DirectRead` は、その名前の引数の値の名前ごとに、`DirectRead`。state の `name` でない名前は、代わり `$missing:state`。その名前の引数がなければ、何も並べない",
            || {
                let content = format!(
                    "namespace a {{\n  {STATES}  @repeatable\n  decorator fn takes(next: fn, table: any state?, ...more: any state): reads table, other, more;\n  @takes(rows)\n  fn one(): void;\n  @takes()\n  fn empty(): void;\n  @takes(add, rows, other | rows, [rows, nope], \"x\")\n  fn many(): void;\n  @takes(table: rows)\n  @takes(table: other)\n  fn twice(): void;\n}}\n"
                );
                let states = |name: &str| -> Vec<String> {
                    let reads = op_carried(&content, name).reads.into_iter();
                    reads
                        .map(|read| match read {
                            ReadRef::Direct(read) => read.state,
                            ReadRef::Named(read) => format!("named {}", read.read),
                        })
                        .collect()
                };
                assert_eq!(states("a.one"), ["a.rows", "a.other"]);
                assert_eq!(states("a.empty"), ["a.other"]);
                assert_eq!(states("a.many"), [MISSING_STATE, "a.other", "a.rows"]);
                assert_eq!(states("a.twice"), ["a.rows", "a.other"]);
            },
        );
        t.case(
            "`effect` が `$param:名前` の `NamedEffect` は、その名前の引数の値の名前ごとに: effect は、その `name`、名前だけの union は、その `members` ごとに（effect でない `target` は、代わり）、ほかは、代わり `$missing:effect`",
            || {
                let content = format!(
                    "namespace a {{\n  {STATES}  exception Gone;\n  union Both {{ del; Gone; add; }}\n  decorator fn takes(next: fn, ...write: any effect): effects write, rows.put;\n  @takes(add)\n  fn one(): void;\n  @takes()\n  fn empty(): void;\n  @takes(Both)\n  fn opened(): void;\n  @takes(del | add, [add, rows])\n  fn many(): void;\n  @takes(3)\n  fn literal(): void;\n  implicit effect fn log();\n  @takes(log)\n  fn quiet(): void;\n}}\n"
                );
                let put = direct_effect("a.rows", Operation::Put);
                assert_eq!(op_carried(&content, "a.one").effects, [named_effect("a.add"), put.clone()]);
                assert_eq!(op_carried(&content, "a.empty").effects, std::slice::from_ref(&put));
                assert_eq!(
                    op_carried(&content, "a.opened").effects,
                    [named_effect("a.del"), named_effect(MISSING_EFFECT), named_effect("a.add"), put.clone()]
                );
                assert_eq!(
                    op_carried(&content, "a.many").effects,
                    [named_effect("a.del"), named_effect("a.add"), named_effect(MISSING_EFFECT), put.clone()]
                );
                assert_eq!(op_carried(&content, "a.literal").effects, [named_effect(MISSING_EFFECT), put.clone()]);
                assert_eq!(op_carried(&content, "a.quiet").effects, [named_effect("a.log"), put]);
            },
        );
        t.case(
            "名前付きデコレータを指す適用は、`=` の後ろの名前が指す、先頭のデコレータの宣言が、その `alias.args` で運ぶ。`decorator` が代わりの適用と、運ぶ宣言が名前付きデコレータの適用は、何も運ばない",
            || {
                let content = format!(
                    "namespace a {{\n  {STATES}  decorator fn takes(next: fn, table: any state): reads table effects add;\n  decorator short = takes(other);\n  decorator twice = short();\n  @short\n  fn o(): void;\n  @twice\n  @nope\n  fn empty(): void;\n}}\n"
                );
                assert_eq!(
                    op_carried(&content, "a.o"),
                    Carried {
                        reads: vec![ReadRef::Direct(DirectRead { state: "a.other".to_string() })],
                        effects: vec![named_effect("a.add")],
                        calls: vec![],
                    }
                );
                assert_eq!(
                    op_carried(&content, "a.empty"),
                    Carried { reads: vec![], effects: vec![], calls: vec![] }
                );
            },
        );
        const HOOKS: &str = "implicit fn hook(): void;\n  implicit fn check(): void;\n  implicit read fn peek(): int;\n  read fn plain(): int reads rows;\n  implicit effect fn log();\n";
        let told = |calls: &[CarriedCall]| -> Vec<String> {
            calls
                .iter()
                .map(|call| {
                    let callee = match &call.callee {
                        Callee::Op(callee) => callee.op.clone(),
                        Callee::Read(callee) => callee.read.clone(),
                        Callee::Effect(callee) => match &callee.effect {
                            EffectRef::Named(effect) => effect.effect.clone(),
                            EffectRef::Direct(effect) => effect.state.clone(),
                        },
                        Callee::Proceed(_) => "next".to_string(),
                    };
                    let from = match &call.from {
                        CarriedFrom::Decl(from) => format!("decl[{}]", from.index),
                        CarriedFrom::Param(from) => format!("{}[{}]", from.param, from.index),
                    };
                    let state = call.state.as_deref().unwrap_or("-");
                    let writes = call
                        .writes
                        .as_ref()
                        .map_or("-".to_string(), |writes| writes.join("+"));
                    let target = if call.target.is_some() { "target" } else { "-" };
                    format!("{callee} {from} {state} {target} {writes}")
                })
                .collect()
        };
        t.case(
            "`carried.calls` は、宣言の適用、引数の適用（引数を書いた順）の順に、運ぶ宣言の `implicitCalls` の要素ごとに、一つ。中身の同じものも、寄せない。`from` の `index` は、その `decorators` の中の番号",
            || {
                let content = format!(
                    "namespace a {{\n  {STATES}  {HOOKS}  @repeatable\n  decorator fn both(next: fn): implicit calls hook, check;\n  decorator plain for op, param;\n  @repeatable\n  decorator onParam for param: implicit calls check;\n  @plain\n  @both\n  @both\n  fn o(p: int, @onParam q: int, @plain @onParam @onParam r: int): void;\n}}\n"
                );
                assert_eq!(
                    told(&op_carried(&content, "a.o").calls),
                    [
                        "a.hook decl[1] - - -",
                        "a.check decl[1] - - -",
                        "a.hook decl[2] - - -",
                        "a.check decl[2] - - -",
                        "a.check q[0] - - -",
                        "a.check r[1] - - -",
                        "a.check r[2] - - -",
                    ]
                );
            },
        );
        t.case(
            "read の宣言の `carried.calls` の `state` は、`callee` が、`implicit` を書いた read のときだけ、その宣言の `state`。effect の宣言の `target` と `writes` は、`callee` が、`implicit` を書いた effect のときだけ、その宣言のもの。op の宣言は、どれも持たない",
            || {
                let content = format!(
                    "namespace a {{\n  {STATES}  {HOOKS}  decorator each for read, effect, op, param: implicit calls hook, peek, plain, log, add;\n  @each\n  read fn byId(@each id: int): int reads other;\n  @each\n  effect fn put(): effects other.put;\n  @each\n  implicit effect fn quiet();\n  @each\n  fn o(): void;\n}}\n"
                );
                let got = ir(&content);
                let read = reads(&got, "a").into_iter().find(|read| read.name == "a.byId").expect("read byId");
                assert_eq!(
                    told(&read.carried.calls),
                    [
                        "a.hook decl[0] - - -",
                        "a.peek decl[0] a.other - -",
                        "a.plain decl[0] - - -",
                        "a.log decl[0] - - -",
                        "a.add decl[0] - - -",
                        "a.hook id[0] - - -",
                        "a.peek id[0] a.other - -",
                        "a.plain id[0] - - -",
                        "a.log id[0] - - -",
                        "a.add id[0] - - -",
                    ]
                );
                let effect = |name: &str| {
                    let found = effects(&got, "a").into_iter().find(|effect| effect.name == name);
                    found.unwrap_or_else(|| panic!("want the effect {name}"))
                };
                let put = effect("a.put");
                assert_eq!(
                    told(&put.carried.calls),
                    [
                        "a.hook decl[0] - - -",
                        "a.peek decl[0] - - -",
                        "a.plain decl[0] - - -",
                        "a.log decl[0] - target a.other",
                        "a.add decl[0] - - -",
                    ]
                );
                assert_eq!(put.carried.calls[3].target, put.target);
                assert!(put.target.is_some());
                assert_eq!(
                    told(&effect("a.quiet").carried.calls)[3],
                    "a.log decl[0] - - -"
                );
                let op = ops(&got, "a").into_iter().find(|op| op.name == "a.o").expect("op o");
                assert_eq!(
                    told(&op.carried.calls),
                    [
                        "a.hook decl[0] - - -",
                        "a.peek decl[0] - - -",
                        "a.plain decl[0] - - -",
                        "a.log decl[0] - - -",
                        "a.add decl[0] - - -",
                    ]
                );
            },
        );
        t.case(
            "運ぶ宣言は、適用の指す宣言: 同じ名前の宣言は、付けた要素の種類を `targets` に持つ、先頭のもの。名前付きデコレータを指す適用では、元の、先頭のもの。同じ `name` の宣言が、いくつもあれば、名前の指す宣言は、先頭",
            || {
                let content = format!(
                    "namespace a {{\n  {STATES}  {HOOKS}  decorator k for param: implicit calls hook;\n  decorator k for read: implicit calls peek;\n  decorator k for read, op: implicit calls check;\n  decorator k for effect: implicit calls log;\n  decorator viaK = k();\n  decorator fn takes(next: fn, table: any state, write: any effect): reads table effects write;\n  @k\n  read fn byId(@k id: int): int reads other;\n  @k\n  fn o(): void;\n  @k\n  effect fn e(): effects rows.put;\n  fn viaAlias(@viaK id: int): void;\n  model peek2 {{ }}\n  implicit read fn peek2(): int;\n  decorator late for read: implicit calls peek2;\n  @late\n  read fn byKey(): int reads other;\n  model twin {{ }}\n  state twin: single<int>;\n  effect fn twin(): effects rows.post;\n  @takes(twin, twin)\n  fn p(): void;\n}}\n"
                );
                let got = ir(&content);
                let read = reads(&got, "a").into_iter().find(|read| read.name == "a.byId").expect("read byId");
                assert_eq!(
                    told(&read.carried.calls),
                    ["a.peek decl[0] a.other - -", "a.hook id[0] - - -"]
                );
                assert_eq!(told(&op_carried(&content, "a.o").calls), ["a.check decl[0] - - -"]);
                let late = reads(&got, "a").into_iter().find(|read| read.name == "a.byKey").expect("read byKey");
                assert_eq!(late.carried.calls.len(), 1);
                assert_eq!(late.carried.calls[0].state, None);
                let effect = effects(&got, "a").into_iter().find(|effect| effect.name == "a.e").expect("effect e");
                assert_eq!(told(&effect.carried.calls), ["a.log decl[0] - target a.rows"]);
                assert_eq!(told(&op_carried(&content, "a.viaAlias").calls), ["a.hook id[0] - - -"]);
                assert_eq!(
                    op_carried(&content, "a.p"),
                    Carried {
                        reads: vec![ReadRef::Direct(DirectRead { state: MISSING_STATE.to_string() })],
                        effects: vec![named_effect(MISSING_EFFECT)],
                        calls: vec![],
                    }
                );
            },
        );
        t.case("語彙のファイルのデコレータの宣言も、運ぶ", || {
            let vocabulary = "namespace http {\n  implicit fn hook(): void;\n  export decorator route for op, effect: implicit calls hook;\n}\n";
            let content = "namespace a {\n  @http.route\n  fn o(): void;\n}\n";
            let got = analyzed(&[(PATH, content)], &[(HTTP, vocabulary)]).program;
            let op = ops(&got, "a").into_iter().find(|op| op.name == "a.o").expect("op o");
            assert_eq!(told(&op.carried.calls), ["http.hook decl[0] - - -"]);
        });
    }

    fn analyzer_req64(&self, t: &mut Suite) {
        const DECLS: &str = "model M { id: string; n: int?; }\n  state rows: list<M>;\n  state cur: nullable<M>;\n  ambient now: string;\n  union Status { NotFound: 404; Big: M; }\n  exception E(code: int, why: string);\n  exception F;\n  exception G;\n  classify C of M { A; B; D; }\n  classify X of any exception { Mine: any exception as E | F; Other: any exception as G; Rest: any exception as else; }\n  read fn byId(id: string): M? reads rows;\n  effect fn add(m: M): effects rows.post;\n  fn fail(): never throws E;\n  fn g(m: M, k: int): M;\n";
        // 名前空間 `a` の op `o(m: M, xs: M[]): M` の本体に、`body` を書いた仕様
        let spec = |body: &str| -> String {
            format!("namespace a {{\n  {DECLS}  fn o(m: M, xs: M[]): M {{\n{body}\n  }}\n}}\n")
        };
        let wired = move |body: &str| -> Vec<String> { said(&body_of(&ir(&spec(body)), "a.o")) };
        t.case(
            "`val` は、名前ごとに、書いた順に、`ValStmt` 一つ。`expr` は、書いた式",
            || {
                assert_eq!(
                    wired("val a = g(m, 1);\nval b: M?, c;\nval n: Nope = m;"),
                    [
                        "val a = op a.g(m: name m, k: 1)".to_string(),
                        "val b".to_string(),
                        "val c".to_string(),
                        "val n = name m".to_string(),
                    ]
                );
            },
        );
        t.case(
            "値を入れる文、呼び出しの文、`match` の文、`return` は、書いた順に、`AssignStmt`、`CallStmt`、`MatchStmt`、`ReturnStmt`",
            || {
                assert_eq!(
                    wired("val b: M?;\nb = byId(m.id);\nadd(m);\nmatch (m by C) { A => none; else => add(m); };\nreturn m;")[1..],
                    [
                        "b = read a.byId(id: name m.id)",
                        "effect a.add(m: name m)",
                        "match name m by a.C { A => none body | else B, D => effect a.add(m: name m) }",
                        "return name m",
                    ]
                );
            },
        );
        t.case(
            "`collected` は、式を持たず、その名前の見えている所に、その `val` を指す名前を左に書いた、集める文があるか",
            || {
                let got = wired(
                    "val out, kept, later, shadow, inner, viaArm, viaElse, viaTry, viaCatch, viaCatchArm, hidden, viaDisjoint, viaSingle, viaValue, viaAssign, viaCollect, viaReturn, viaVal;\nval full = m;\nval nested = match (m by C) { A => { val acc; return match (m by C) { A => { acc collect m; return m; }; else => m; }; }; else => m; };\nval later;\nfor (val x of xs) {\n  out collect x;\n  later collect x;\n  val shadow;\n  shadow collect x;\n  full collect x;\n  viaCollect collect match (m by C) { A => { viaValue collect x; return x; }; else => x; };\n}\nfor (val inner of xs) { inner collect inner; }\nmatch (m by C) { A => { viaArm collect m; }; else => { viaElse collect m; }; };\ntry { viaTry collect m; } catch (e) { viaCatch collect m; }\ntry { add(m); } catch (hidden) { hidden collect m; }\ntry { add(m); } catch (e by X) { Mine => { viaCatchArm collect m; }; else => none; }\ndisjoint { viaSingle collect m; { viaDisjoint collect m; } }\nkept = match (m by C) { A => { viaAssign collect m; return m; }; else => m; };\nval held = match (m by C) { A => { viaVal collect m; return m; }; else => m; };\nreturn match (m by C) { A => { viaReturn collect m; return m; }; else => m; };",
                );
                let collected = |name: &str| -> Vec<bool> {
                    let head = format!("val {name}");
                    let named = got.iter().filter(|line| {
                        let rest = line.strip_prefix(&head);
                        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
                    });
                    named.map(|line| line.ends_with(" collected")).collect()
                };
                for name in [
                    "out", "viaArm", "viaElse", "viaTry", "viaCatch", "viaCatchArm", "viaDisjoint",
                    "viaSingle", "viaValue", "viaAssign", "viaCollect", "viaReturn", "viaVal",
                ] {
                    assert_eq!(collected(name), [true], "{name}");
                }
                // 式を持つ val、集める文のない val、`for` の変数と `catch` の名前に隠れた val
                for name in ["full", "kept", "inner", "hidden"] {
                    assert_eq!(collected(name), [false], "{name}");
                }
                // 同じ名前を宣言し直した後ろの集める文は、後ろの val を指す
                // 値の `match` のアームのブロックの、最後の `return` の式の中の集める文
                let nested = got.iter().find(|line| line.starts_with("val nested "));
                assert!(nested.is_some_and(|line| line.contains("{ val acc collected }")));
                assert_eq!(collected("later"), [false, true]);
                assert_eq!(collected("shadow"), [false]);
                let looped = got.iter().find(|line| line.starts_with("for x "));
                assert!(looped.is_some_and(|line| line.contains("; val shadow collected; ")));
            },
        );
        t.case(
            "`disjoint` の `arms` は、アームごとに `Arm`: `block` は、ブロックのアームか。`for` は、`var`、`of`、`body`、前に `disjoint` を書いたか",
            || {
                assert_eq!(
                    wired("disjoint { add(m); { val q = 1; g(m, q); } }\nfor (val x of xs) { add(x); }\ndisjoint for (val y of rows) { add(y); }"),
                    [
                        "disjoint { effect a.add(m: name m) } | block { val q = 1; op a.g(m: name m, k: name q) }",
                        "for x of name xs { effect a.add(m: name x) }",
                        "disjoint for y of state a.rows [] { effect a.add(m: name y) }",
                    ]
                );
            },
        );
        t.case(
            "`try` は、`body` と `Catch`。ブロックの最後の `throw` は、最後の `ThrowStmt`。`by` を書いた `catch` の `body` は、対象が `CaughtSubject` の `MatchStmt` 一つ",
            || {
                assert_eq!(
                    wired("try { add(m); } catch (e) { g(m, 1); throw F; }\ntry { add(m); } catch (e by X) { Mine => none; else => throw e; }"),
                    [
                        "try { effect a.add(m: name m) } catch e never { op a.g(m: name m, k: 1); throw \"a.F\"() }",
                        "try { effect a.add(m: name m) } catch e { match caught e by a.X { Mine => none body | else Other, Rest => throw \"\" caught e() } }",
                    ]
                );
            },
        );
        t.case(
            "呼び出し先の表: op、read、効果、state の `post`、`put`、`delete`、ほかは、代わり `$missing:fn`。`param` は、相手の引数の、同じ番号の `name`。なければ、`$missing:param`",
            || {
                assert_eq!(
                    wired("g(m, 1, 2);\nbyId(m.id);\nadd(m);\nrows.post(m);\ncur.put(m, m);\ncur.delete(m);\na.rows.post(m);\na.g(m);\nnope(m);\nrows.patch(m);\nM(m);\nnext();"),
                    [
                        "op a.g(m: name m, k: 1, $missing:param: 2)",
                        "read a.byId(id: name m.id)",
                        "effect a.add(m: name m)",
                        "Post a.rows(value: name m)",
                        "Put a.cur(value: name m, $missing:param: name m)",
                        "Delete a.cur($missing:param: name m)",
                        "Post a.rows(value: name m)",
                        "op a.g(m: name m)",
                        "op $missing:fn($missing:param: name m)",
                        "op $missing:fn($missing:param: name m)",
                        "op $missing:fn($missing:param: name m)",
                        "op $missing:fn()",
                    ]
                );
            },
        );
        t.case(
            "先頭の要素が、見えている名前の呼び出しは、代わり `$missing:fn`。同じ名前の宣言が、いくつもあれば、相手は、先頭。頭に誤りのある宣言は、指さない",
            || {
                let content = "namespace a {\n  model M { }\n  state rows: list<M>;\n  fn g(m: M): void;\n  fn h(one: int): void;\n  fn h(two: int, three: int): never;\n  fn bad() void;\n  fn o(rows: M, g: M): void {\n    rows.post(rows);\n    g(g);\n    h(1, 2);\n    bad();\n  }\n}\n";
                assert_eq!(
                    said(&body_of(&ir(content), "a.o")),
                    [
                        "op $missing:fn($missing:param: name rows)",
                        "op $missing:fn($missing:param: name g)",
                        "op a.h(one: 1, $missing:param: 2)",
                        "op $missing:fn()",
                    ]
                );
            },
        );
        t.case(
            "値の表: `??` は、右へ結ぶ `CoalesceAtom`。リテラル、`none`、レコードリテラル（値を省いたフィールドは、名前の値）、並びのリテラル",
            || {
                assert_eq!(
                    wired("val b: M?;\nval d = b ?? cur ?? m;\nval r = { id: \"x\", n: none, m, rows };\nval l = [1, 2.5, true, 5m];\nval none0 = [];")[1..],
                    [
                        "val d = (name b ?? (state a.cur [] ?? name m))",
                        "val r = {id: \"x\", n: none, m: name m, rows: state a.rows []}",
                        "val l = [1, 2.5, true, 300000000000ns]",
                        "val none0 = []",
                    ]
                );
            },
        );
        t.case(
            "名前の表: 見えている名前、state、ambient、リテラルの型のアーム。ほかは、要素のままの `NameAtom`",
            || {
                assert_eq!(
                    wired("val v1 = m.id;\nval v2 = rows;\nval v3 = cur.id.x;\nval v4 = now;\nval v5 = now.len;\nval v6 = Status.NotFound;\nval v7 = Status.Big;\nval v8 = Status.NotFound.x;\nval v9 = Status.Nope;\nval v10 = M.id;\nval v11 = zzz.y;\nval v12 = g;"),
                    [
                        "val v1 = name m.id",
                        "val v2 = state a.rows []",
                        "val v3 = state a.cur [id.x]",
                        "val v4 = ambient a.now []",
                        "val v5 = ambient a.now [len]",
                        "val v6 = 404",
                        "val v7 = name Status.Big",
                        "val v8 = name Status.NotFound.x",
                        "val v9 = name Status.Nope",
                        "val v10 = name M.id",
                        "val v11 = name zzz.y",
                        "val v12 = name g",
                    ]
                );
            },
        );
        t.case(
            "宣言の部分は、宣言を指す、最も短い、先頭からの要素。要素が二つ以上で、先頭の要素が、名前空間の名前なら、先頭の要素一つは、宣言の部分にしない。頭に誤りのある宣言は、指さない",
            || {
                let content = "state top: single<int>;\nnamespace b {\n  model M { id: string; }\n  state own: single<M>;\n}\nnamespace first.sub {\n  state x: single<int>;\n}\nnamespace a {\n  state b: single<int>;\n  state first: single<int>;\n  state bad list<int>;\n  fn o(): void {\n    val v1 = top;\n    val v2 = b.own.id;\n    val v3 = b;\n    val v4 = b.id;\n    val v5 = a.b.x;\n    val v6 = bad;\n    val v7 = first.sub.x;\n  }\n}\n";
                assert_eq!(
                    said(&body_of(&ir(content), "a.o")),
                    [
                        "val v1 = state top []",
                        "val v2 = state b.own [id]",
                        "val v3 = state a.b []",
                        "val v4 = name b.id",
                        "val v5 = state a.b [x]",
                        "val v6 = name bad",
                        "val v7 = state a.first [sub.x]",
                    ]
                );
            },
        );
        t.case(
            "見えている名前: 引数は、本体のすべて。`val` は、次の文から、ブロックの終わりまで。`for` の変数は、その `for` のブロック。`catch` の名前は、その波括弧の中。同じ名前は、最も後ろに書いたもの",
            || {
                let content = "namespace a {\n  model M { id: string; }\n  classify C of M { A; B; }\n  state p: single<M>;\n  state s: single<M>;\n  state cur: single<M>;\n  state t: single<M>;\n  state e: single<M>;\n  fn g(m: M): void;\n  fn o(p: M, xs: M[]): void {\n    val viaParam = p;\n    val before = s;\n    val s = s;\n    val after = s;\n    for (val cur of xs) { val t = cur; val seen = t; }\n    for (val cur of cur) { g(cur); }\n    val outside = cur;\n    val gone = t;\n    match (p by C) { A => { val t = 1; val inArm = t; }; else => none; };\n    disjoint { g(p); { val t = 3; val inBlock = t; } }\n    val still = t;\n    try { val inTry = e; } catch (e) { val held = e.id; val alone = e; val e = 1; val late = e.id; }\n    val freed = e;\n  }\n}\n";
                assert_eq!(
                    said(&body_of(&ir(content), "a.o")),
                    [
                        "val viaParam = name p",
                        "val before = state a.s []",
                        "val s = state a.s []",
                        "val after = name s",
                        "for cur of name xs { val t = name cur; val seen = name t }",
                        "for cur of state a.cur [] { op a.g(m: name cur) }",
                        "val outside = state a.cur []",
                        "val gone = state a.t []",
                        "match name p by a.C { A => block { val t = 1; val inArm = name t } | else B => none body }",
                        "disjoint { op a.g(m: name p) } | block { val t = 3; val inBlock = name t }",
                        "val still = state a.t []",
                        "try { val inTry = state a.e [] } catch e { val held = caught e [id] of []; val alone = name e; val e = 1; val late = name e.id }",
                        "val freed = state a.e []",
                    ]
                );
            },
        );
        t.case(
            "受ける例外は、その `catch` の名前を対象にした `match` のアームのうち、最も内側のものの、`cases` のケースの `exceptions` を、分類の宣言の順につないだもの。アームの外は、空",
            || {
                assert_eq!(
                    wired("try { add(m); } catch (e by X) {\n  Mine => g(m, e.code);\n  Other, Mine => {\n    match (e by X) { Rest => g(m, e.code); else => g(m, e.code); };\n    match (m by C) { A => g(m, e.code); else => none; };\n    try { add(m); } catch (e) { g(m, e.code); }\n    try { add(m); } catch (f by X) { Other => g(m, e.code); else => g(m, f.code); }\n    match (e by list) { Empty => g(m, e.code); else => none; };\n  };\n  else => g(m, e.code);\n}\ntry { add(m); } catch (e) {\n  match (e by X) { Mine => g(m, e.code); else => none; };\n  g(m, e.code);\n}"),
                    [
                        concat!(
                            "try { effect a.add(m: name m) } catch e { match caught e by a.X { ",
                            "Mine => op a.g(m: name m, k: caught e [code] of [a.E, a.F]) | ",
                            "Other, Mine => block { ",
                            "match caught e by a.X { Rest => op a.g(m: name m, k: caught e [code] of []) | else Mine, Other => op a.g(m: name m, k: caught e [code] of [a.E, a.F, a.G]) }; ",
                            "match name m by a.C { A => op a.g(m: name m, k: caught e [code] of [a.E, a.F, a.G]) | else B, D => none body }; ",
                            "try { effect a.add(m: name m) } catch e { op a.g(m: name m, k: caught e [code] of []) }; ",
                            "try { effect a.add(m: name m) } catch f { match caught f by a.X { Other => op a.g(m: name m, k: caught e [code] of [a.E, a.F, a.G]) | else Mine, Rest => op a.g(m: name m, k: caught f [code] of [a.E, a.F]) } }; ",
                            "match caught e by list { Empty => op a.g(m: name m, k: caught e [code] of []) | else HasItems => none body } } | ",
                            "else Rest => op a.g(m: name m, k: caught e [code] of []) } }",
                        ),
                        concat!(
                            "try { effect a.add(m: name m) } catch e { ",
                            "match caught e by a.X { Mine => op a.g(m: name m, k: caught e [code] of [a.E, a.F]) | else Other, Rest => none body }; ",
                            "op a.g(m: name m, k: caught e [code] of []) }",
                        ),
                    ]
                );
            },
        );
        t.case(
            "`match` の表: `subject` は、対象を書かなければ `ClassifyOwnedSubject`、見えている `catch` の名前なら `CaughtSubject`、ほかは `ValueSubject`。`classify` は、`list`、`nullable`、classify の `name`、ほかは、代わり",
            || {
                let content = spec("match (m by C) { B, A => none; };\nmatch (xs by list) { HasItems => none; else => none; };\nmatch (by nullable) { Some => none; else => none; };\nmatch (cur by nullable) { None => none; else => none; };\nmatch (by Phase) { Idle => none; else => none; };\nmatch (m ?? m by Nope) { A => none; else => none; };\nmatch (m by M) { A => none; };\nmatch (e by X) { Mine => none; };\ntry { add(m); } catch (e) {\n  match (e by X) { Mine => none; };\n  match (e.code by C) { A => none; };\n  val e = 1;\n  match (e by X) { Mine => none; };\n}");
                let content = content.replace("  fn o(", "  classify Phase of rows { Idle; Busy; }\n  fn o(");
                assert_eq!(
                    said(&body_of(&ir(&content), "a.o")),
                    [
                        "match name m by a.C { B, A => none body }",
                        "match name xs by list { HasItems => none body | else Empty => none body }",
                        "match owned by nullable { Some => none body | else None => none body }",
                        "match state a.cur [] by nullable { None => none body | else Some => none body }",
                        "match owned by a.Phase { Idle => none body | else Busy => none body }",
                        "match (name m ?? name m) by $missing:classify { A => none body | else  => none body }",
                        "match name m by $missing:classify { A => none body }",
                        "match name e by a.X { Mine => none body }",
                        concat!(
                            "try { effect a.add(m: name m) } catch e { ",
                            "match caught e by a.X { Mine => none body }; ",
                            "match caught e [code] of [] by a.C { A => none body }; ",
                            "val e = 1; ",
                            "match name e by a.X { Mine => none body } }",
                        ),
                    ]
                );
            },
        );
        t.case(
            "`else` のアームの `cases` は、分類のケースのうち、ほかのアームに書いていないものを、分類の宣言の順に。`list` は、`Empty`、`HasItems`。`nullable` は、`None`、`Some`",
            || {
                assert_eq!(
                    wired("match (m by C) { D => none; else => none; };\nmatch (m by C) { B => none; Nope, A => none; else => none; };\nmatch (m by C) { A, B => none; D => none; else => none; };\nmatch (xs by list) { Nope => none; else => none; };\nmatch (cur by nullable) { Nope => none; else => none; };"),
                    [
                        "match name m by a.C { D => none body | else A, B => none body }",
                        "match name m by a.C { B => none body | Nope, A => none body | else D => none body }",
                        "match name m by a.C { A, B => none body | D => none body | else  => none body }",
                        "match name xs by list { Nope => none body | else Empty, HasItems => none body }",
                        "match state a.cur [] by nullable { Nope => none body | else None, Some => none body }",
                    ]
                );
            },
        );
        t.case(
            "本体の表: 呼び出し、`none` 一つだけの値、ほかの値、`throw`、ブロック。値の `match` のアームのブロックの、最後の `return` の式は、`value` で、`statements` に入らない",
            || {
                assert_eq!(
                    wired("val k = match (m by C) { A => g(m, 1); B => m; D => none; };\nval k2 = match (m by C) { A => throw F; B => none ?? m; else => { val t = 1; return g(m, t); }; };\nval b: M?;\nb = match (m by C) { A => { return m; }; else => { add(m); }; };\nfor (val x of xs) { b collect match (x by C) { A => { return x; }; else => x; }; }\nreturn match (m by C) { A => { return m; }; else => { throw F; }; };")
                    .iter()
                    .filter(|line| !line.starts_with("val b"))
                    .collect::<Vec<_>>(),
                    [
                        "val k = match name m by a.C { A => op a.g(m: name m, k: 1) | B => name m | D => none body }",
                        "val k2 = match name m by a.C { A => throw \"a.F\"() | B => (none ?? name m) | else D => block { val t = 1 } value op a.g(m: name m, k: name t) }",
                        "b = match name m by a.C { A => block {  } value name m | else B, D => block { effect a.add(m: name m) } }",
                        "for x of name xs { b collect match name x by a.C { A => block {  } value name x | else B, D => name x } }",
                        "return match name m by a.C { A => block {  } value name m | else B, D => block never { throw \"a.F\"() } }",
                    ]
                );
            },
        );
        t.case(
            "`match` の文と、`by` を書いた `catch` のアームのブロックの、最後の `return` は、`statements` に入り、`value` は、持たない。最後の文が `throw` のブロックの `return` も、同じ",
            || {
                assert_eq!(
                    wired("match (m by C) { A => { return m; }; else => none; };\ntry { add(m); } catch (e by X) { Mine => { return m; }; else => none; }\nval k = match (m by C) { A => { return m; throw F; }; else => m; };"),
                    [
                        "match name m by a.C { A => block { return name m } | else B, D => none body }",
                        "try { effect a.add(m: name m) } catch e { match caught e by a.X { Mine => block { return name m } | else Other, Rest => none body } }",
                        "val k = match name m by a.C { A => block never { return name m; throw \"a.F\"() } | else B, D => name m }",
                    ]
                );
            },
        );
        t.case(
            "`throw` の表: 見えている `catch` の名前は、`exception` が空で、`caught` がその名前。例外は、その `name` で、`args` の相手は、その `params`。ほかは、代わり `$missing:exception`",
            || {
                assert_eq!(
                    wired("try { add(m); } catch (e by X) { Mine => throw E(1, \"x\", 2); Other => throw Nope(1); Rest => throw M(1); }\ntry { add(m); } catch (e by X) { Mine => throw e; Other => throw e(1); Rest => { val e = 1; throw e; }; }\nmatch (m by C) { A => throw e; B => throw a.F; else => none; };"),
                    [
                        concat!(
                            "try { effect a.add(m: name m) } catch e never { match caught e by a.X { ",
                            "Mine => throw \"a.E\"(code: 1, why: \"x\", $missing:param: 2) | ",
                            "Other => throw \"$missing:exception\"($missing:param: 1) | ",
                            "Rest => throw \"$missing:exception\"($missing:param: 1) } }",
                        ),
                        concat!(
                            "try { effect a.add(m: name m) } catch e never { match caught e by a.X { ",
                            "Mine => throw \"\" caught e() | ",
                            "Other => throw \"\" caught e($missing:param: 1) | ",
                            "Rest => block never { val e = 1; throw \"$missing:exception\"() } } }",
                        ),
                        "match name m by a.C { A => throw \"$missing:exception\"() | B => throw \"a.F\"() | else D => none body }",
                    ]
                );
            },
        );
        t.case(
            "`Catch.never` は、最後の文が、`ThrowStmt` か、返らない式の `CallStmt` か `MatchStmt` のとき、真。返らない式は、`returns` が `NeverType` の op の呼び出しと、どのアームの本体も返らない `match`",
            || {
                let never = |handler: &str| -> bool {
                    let body = format!("try {{ add(m); }} catch (e) {{ {handler} }}");
                    let got = body_of(&ir(&spec(&body)), "a.o");
                    let Statement::Try(found) = &got[0] else {
                        panic!("want a try: {got:?}")
                    };
                    found.catch.never
                };
                assert!(never("throw F;"));
                assert!(never("g(m, 1); fail();"));
                assert!(never("match (m by C) { A => throw F; B => fail(); else => { fail(); }; };"));
                assert!(never("match (m by C) { A => throw F; else => { add(m); throw F; }; };"));
                // 最後の文でない、返らない式
                assert!(!never("fail(); g(m, 1);"));
                // 返る op、read、効果、代わり
                assert!(!never("g(m, 1);"));
                assert!(!never("byId(m.id);"));
                assert!(!never("add(m);"));
                assert!(!never("nope();"));
                // 返らない式を持つ、ほかの種類の文
                assert!(!never("val x = fail();"));
                // 返るアームを持つ match
                assert!(!never("match (m by C) { A => throw F; B => none; else => fail(); };"));
                assert!(!never("match (m by C) { A => throw F; B => m; else => fail(); };"));
                assert!(!never("match (m by C) { A => throw F; B => g(m, 1); else => fail(); };"));
                assert!(!never("match (m by C) { A => throw F; else => { fail(); add(m); }; };"));
                assert!(!never(""));
                // アームが一つも木に入らなかった match
                assert!(!never("match (m by C) { A none; };"));
            },
        );
        t.case(
            "`by` を書いた `catch` の `never` は、その `match` が返らない式か。`value` を持つ `BlockBody` の `never` は、`value` が返らない式か",
            || {
                assert_eq!(
                    wired("try { add(m); } catch (e by X) { Mine => throw e; else => fail(); }\nval k = match (m by C) { A => { return fail(); }; B => { return match (m by C) { A => throw F; else => fail(); }; }; else => { fail(); return m; }; };"),
                    [
                        "try { effect a.add(m: name m) } catch e never { match caught e by a.X { Mine => throw \"\" caught e() | else Other, Rest => op a.fail() } }",
                        concat!(
                            "val k = match name m by a.C { ",
                            "A => block never {  } value op a.fail() | ",
                            "B => block never {  } value match name m by a.C { A => throw \"a.F\"() | else B, D => op a.fail() } | ",
                            "else D => block { op a.fail() } value name m }",
                        ),
                    ]
                );
            },
        );
        t.case(
            "例外と `decorator fn` の本体も、`body` に入る。引数（残りの引数も）は、見えている名前。包む相手を受ける引数の名前の呼び出しは、`ProceedCallee` で、その名前は、見えている名前に入らない",
            || {
                let content = "namespace a {\n  model M { id: string; }\n  state id: single<string>;\n  state label: single<string>;\n  state more: single<string>;\n  state next: single<string>;\n  fn g(one: string, two: string): void;\n  exception Gone(id: string): M { val copy = id; return { id: copy }; }\n  decorator fn wrap(next: fn, label: string, ...more: string) { next(); g(label, more); next(label); g(next, id); }\n  fn o(): void { next(); }\n}\n";
                let got = ir(content);
                let exception = exceptions(&got, "a")[0].body.as_ref().expect("a body");
                assert_eq!(
                    said(&exception.statements),
                    ["val copy = name id", "return {id: name copy}"]
                );
                let decorator = decorators(&got, "a")[0].body.as_ref().expect("a body");
                assert_eq!(
                    said(&decorator.statements),
                    [
                        "proceed()",
                        "op a.g(one: name label, two: name more)",
                        "proceed($missing:param: name label)",
                        "op a.g(one: state a.next [], two: state a.id [])",
                    ]
                );
                // `decorator fn` の本体でなければ、`next` は、ただの名前
                assert_eq!(said(&body_of(&got, "a.o")), ["op $missing:fn()"]);
            },
        );
        t.case(
            "本体を書かない宣言は、`body` を持たない。木から欠けた文は、IR にも、ない",
            || {
                let content = "namespace a {\n  model M { }\n  exception Plain;\n  decorator fn bare();\n  fn leaf(m: M): void;\n  fn o(m: M): void {\n    leaf(m);\n    val = 3;\n    match (m by list) { Empty => leaf(m); HasItems leaf(m); };\n  }\n}\n";
                let got = analyzed(&[(PATH, content)], &[]);
                assert_eq!(codes(&got.diagnostics), [SYN, SYN]);
                assert_eq!(exceptions(&got.program, "a")[0].body, None);
                assert_eq!(decorators(&got.program, "a")[0].body, None);
                assert_eq!(ops(&got.program, "a")[0].body, None);
                assert_eq!(
                    said(&body_of(&got.program, "a.o")),
                    [
                        "op a.leaf(m: name m)",
                        "match name m by list { Empty => op a.leaf(m: name m) }",
                    ]
                );
            },
        );
        t.case(
            "語彙のファイルの宣言の本体も、IR に入る",
            || {
                let got = analyzed(
                    &[(PATH, "fn leaf(): void;\n")],
                    &[(HTTP, "namespace http { fn top(): void { leaf(); } }\n")],
                );
                let found = ops(&got.program, "http")[0].body.as_ref().expect("a body");
                assert_eq!(said(&found.statements), ["op leaf()"]);
                let Statement::Call(call) = &found.statements[0] else {
                    panic!("want a call")
                };
                assert_eq!(call.span.file, HTTP);
            },
        );
        t.case(
            "`span`: 文、`Arm`、`Call`、`Match`、`MatchArm`、`RecordAtom`、`ListAtom` は、木の位置。`ValStmt` は、名前ごとに、同じ範囲",
            || {
                let content = spec("val p, q: M?;\nq = g(m, 11);\nfor (val x of xs) { add(x); }\ndisjoint { g(m, 21); { rows.post(m); } }\nval r = match (m by C) { A => { id: \"x\", n: none }; else => m; };\nval l = [cur ?? m, now];\nreturn Status.NotFound;");
                let got = body_of(&ir(&content), "a.o");
                let at = |needle: &str| span_of(PATH, &content, needle);
                let head = |needle: &str, width: i64| head_span(&content, needle, width);
                let [Statement::Val(p), Statement::Val(q), Statement::Assign(assign), Statement::For(looped), Statement::Disjoint(disjoint), Statement::Val(r), Statement::Val(l), Statement::Return(returned)] =
                    got.as_slice()
                else {
                    panic!("{got:?}")
                };
                assert_eq!([&p.span, &q.span], [&at("val p, q: M?;"); 2]);
                assert_eq!(assign.span, at("q = g(m, 11);"));
                let Expr::Call(called) = &assign.expr else { panic!("want a call") };
                assert_eq!(called.call.span, at("g(m, 11)"));
                let [first, second] = called.call.args.as_slice() else { panic!("want two") };
                let (Atom::Name(first), Atom::Literal(second)) = (&first.value, &second.value) else {
                    panic!("want a name and a literal")
                };
                assert_eq!((&first.span, &second.span), (&head("m, 11)", 1), &at("11")));
                assert_eq!(looped.span, at("for (val x of xs) { add(x); }"));
                let Atom::Name(source) = &looped.of else { panic!("want a name") };
                assert_eq!(source.span, head("xs) {", 2));
                let [Statement::Call(inner)] = looped.body.as_slice() else { panic!("want a call") };
                assert_eq!((&inner.span, &inner.call.span), (&at("add(x);"), &at("add(x)")));
                assert_eq!(disjoint.span, at("disjoint { g(m, 21); { rows.post(m); } }"));
                let spans: Vec<&Span> = disjoint.arms.iter().map(|arm| &arm.span).collect();
                assert_eq!(spans, [&at("g(m, 21);"), &at("{ rows.post(m); }")]);
                let Some(Expr::Match(matched)) = &r.expr else { panic!("want a match") };
                let matched = &matched.match_;
                assert_eq!(matched.span, at("match (m by C) { A => { id: \"x\", n: none }; else => m; }"));
                let spans: Vec<&Span> = matched.arms.iter().map(|arm| &arm.span).collect();
                assert_eq!(spans, [&at("A => { id: \"x\", n: none };"), &at("else => m;")]);
                let ArmBody::Atom(record) = &matched.arms[0].body else { panic!("want a value") };
                let Atom::Record(record) = &record.atom else { panic!("want a record") };
                assert_eq!(record.span, at("{ id: \"x\", n: none }"));
                let Atom::None(none) = &record.fields[1].value else { panic!("want none") };
                assert_eq!(none.span, at("none"));
                let Some(Expr::Atom(list)) = &l.expr else { panic!("want a value") };
                let Atom::List(list) = &list.atom else { panic!("want a list") };
                assert_eq!(list.span, at("[cur ?? m, now]"));
                let (Atom::Coalesce(joined), Atom::Ambient(ambient)) = (&list.items[0].value, &list.items[1].value) else {
                    panic!("want a coalesce and an ambient")
                };
                assert_eq!((&joined.span, &ambient.span), (&at("cur ?? m"), &head("now]", 3)));
                let Atom::State(state) = &joined.value else { panic!("want a state") };
                assert_eq!(state.span, head("cur ?? m", 3));
                assert_eq!(returned.span, at("return Status.NotFound;"));
                let Expr::Atom(arm) = &returned.expr else { panic!("want a value") };
                let Atom::Literal(arm) = &arm.atom else { panic!("want a literal") };
                assert_eq!(arm.span, at("Status.NotFound"));
            },
        );
        t.case(
            "`span`: `ThrowStmt` と `ThrowBody` は、`throw` の位置。`Catch` と、`by` を書いた `catch` の `MatchStmt`、`Match` は、`catch` の部分。`CoalesceAtom` は、`value` の始まりから、`fallback` の終わりまで",
            || {
                let content = spec("try { add(m); } catch (e by X) { Mine => throw E(e.code, \"w\"); else => none; }\ntry { g(m, 31); } catch (err) { throw err; }\nval d = cur ?? { id: \"y\" } ?? m;");
                let got = body_of(&ir(&content), "a.o");
                let at = |needle: &str| span_of(PATH, &content, needle);
                let [Statement::Try(armed), Statement::Try(plain), Statement::Val(joined)] = got.as_slice() else {
                    panic!("{got:?}")
                };
                let catching = at("catch (e by X) { Mine => throw E(e.code, \"w\"); else => none; }");
                assert_eq!(armed.span, at("try { add(m); } catch (e by X) { Mine => throw E(e.code, \"w\"); else => none; }"));
                assert_eq!(armed.catch.span, catching);
                let [Statement::Match(matched)] = armed.catch.body.as_slice() else { panic!("want a match") };
                assert_eq!((&matched.span, &matched.match_.span), (&catching, &catching));
                let ArmBody::Throw(thrown) = &matched.match_.arms[0].body else { panic!("want a throw") };
                assert_eq!(thrown.span, at("throw E(e.code, \"w\")"));
                let Atom::Caught(caught) = &thrown.args[0].value else { panic!("want a caught value") };
                assert_eq!(caught.span, at("e.code"));
                assert_eq!(plain.catch.span, at("catch (err) { throw err; }"));
                let [Statement::Throw(thrown)] = plain.catch.body.as_slice() else { panic!("want a throw") };
                assert_eq!((&thrown.span, &thrown.throw.span), (&at("throw err"), &at("throw err")));
                let Some(Expr::Atom(joined)) = &joined.expr else { panic!("want a value") };
                let Atom::Coalesce(outer) = &joined.atom else { panic!("want a coalesce") };
                assert_eq!(outer.span, at("cur ?? { id: \"y\" } ?? m"));
                let Atom::Coalesce(inner) = &outer.fallback else { panic!("want a coalesce") };
                assert_eq!(inner.span, at("{ id: \"y\" } ?? m"));
            },
        );
    }

    fn analyzer_req61(&self, t: &mut Suite) {
        t.case(
            "行ごとに、頭の空白、`*` 一つ、空白一つ、終わりの空白を除く。`body` は、頭と終わりの空の行を除き、`summary` は、最初の空の行より前。コメントを付けない宣言は、持たない",
            || {
                let got = clean_ir(concat!(
                    "/**\n",
                    " * 最初の  段落\n",
                    " *   字下げ   \n",
                    " *\n",
                    " * 次の段落\n",
                    " *\n",
                    " */\n",
                    "model M { }\n",
                    "/** 一行 */\n",
                    "model N { }\n",
                    "/** */\n",
                    "model O { }\n",
                    "/**\n",
                    "   星のない行\n",
                    " *星の後ろに空白のない行\n",
                    " */\n",
                    "model P { }\n",
                    "model Q { }\n",
                ));
                assert_eq!(
                    descriptions(&got, ""),
                    [
                        ("M", Some(&prose("最初の  段落\n  字下げ", "最初の  段落\n  字下げ\n\n次の段落"))),
                        ("N", Some(&prose("一行", "一行"))),
                        ("O", Some(&prose("", ""))),
                        ("P", Some(&prose("星のない行\n星の後ろに空白のない行", "星のない行\n星の後ろに空白のない行"))),
                        ("Q", None),
                    ]
                );
            },
        );
        t.case(
            "`params`、`throws`、`see` は、タグごとに、書いた順。タグの後ろの、タグでない行は、そのタグの続きで、`body` に入らない。例外を指さない `@throws` と、宣言を指さない `@see` は、代わり",
            || {
                let content = concat!(
                    "namespace a {\n",
                    "  exception E;\n",
                    "  model M { }\n",
                    "  /**\n",
                    "   * 要約\n",
                    "   *\n",
                    "   * @param m 入力\n",
                    "   *   続き\n",
                    "   *\n",
                    "   * @param n\n",
                    "   * @throws E   失敗\n",
                    "   * @throws M\n",
                    "   * @throws g\n",
                    "   * @throws Nope 文章\n",
                    "   * @see g\n",
                    "   * 本文ではない\n",
                    "   * @see M\n",
                    "   * @see Nope\n",
                    "   */\n",
                    "  fn f(m: M, n: M): M throws E;\n",
                    "  fn g();\n",
                    "}\n",
                );
                let got = ir(content);
                assert_eq!(
                    described(&got, "a", "a.f"),
                    Some(&Doc {
                        summary: "要約".to_string(),
                        body: "要約".to_string(),
                        params: vec![doc_param("m", "入力\n  続き"), doc_param("n", "")],
                        throws: vec![
                            doc_throws("a.E", "失敗"),
                            doc_throws(MISSING_EXCEPTION, ""),
                            doc_throws(MISSING_EXCEPTION, ""),
                            doc_throws(MISSING_EXCEPTION, "文章"),
                        ],
                        see: vec!["a.g".to_string(), "a.M".to_string(), MISSING_DECL.to_string()],
                    })
                );
            },
        );
        t.case(
            "`@see` は、どの種類の宣言も指す。名前空間を指す名前、宣言の先を辿る名前、頭に誤りのある宣言の名前は、代わり",
            || {
                let got = analyzed(
                    &[(
                        PATH,
                        concat!(
                            "namespace a { model M { id: string; } decorator fn d(); }\n",
                            "namespace b {\n",
                            "  /**\n",
                            "   * @see a.M\n",
                            "   * @see a.d\n",
                            "   * @see a\n",
                            "   * @see a.M.id\n",
                            "   * @see broken\n",
                            "   */\n",
                            "  model N { }\n",
                            "  state broken list<N>;\n",
                            "}\n",
                        ),
                    )],
                    &[],
                )
                .program;
                let doc = described(&got, "b", "b.N").expect("want the description of b.N");
                assert_eq!(doc.see, ["a.M", "a.d", MISSING_DECL, MISSING_DECL, MISSING_DECL]);
            },
        );
        t.case(
            "誤りのあるタグと、デコレータのタグは、続きの行ごと、入らない",
            || {
                let got = analyzed(
                    &[(
                        PATH,
                        concat!(
                            "namespace x { decorator fn note(text: string); }\n",
                            "/**\n",
                            " * 本文\n",
                            " *\n",
                            " * @param\n",
                            " *   誤りのあるタグの続き\n",
                            " * @x.note 文章\n",
                            " *   デコレータのタグの続き\n",
                            " * @see f 余り\n",
                            " * @throws\n",
                            " * @param m 後ろのタグ\n",
                            " */\n",
                            "fn f(m: string);\n",
                        ),
                    )],
                    &[],
                )
                .program;
                assert_eq!(
                    described(&got, "", "f"),
                    Some(&Doc {
                        params: vec![doc_param("m", "後ろのタグ")],
                        ..prose("本文", "本文")
                    })
                );
            },
        );
        t.case(
            "除いた後も、頭に空白の残る行と、`*` を二つ書いた行は、タグの行でない。`@param` の名前は、引数になくても、書いたまま",
            || {
                let got = ir(concat!(
                    "/**\n",
                    " * 本文\n",
                    " ** 星二つ\n",
                    " *   @param m 字下げは、本文\n",
                    " * @param nope 入力\n",
                    " *   @see f 字下げは、続き\n",
                    " */\n",
                    "fn f(m: string);\n",
                    "/** @param x 引数のない宣言 */\n",
                    "model M { }\n",
                ));
                assert_eq!(
                    described(&got, "", "f"),
                    Some(&Doc {
                        params: vec![doc_param("nope", "入力\n  @see f 字下げは、続き")],
                        ..prose("本文\n* 星二つ\n  @param m 字下げは、本文", "本文\n* 星二つ\n  @param m 字下げは、本文")
                    })
                );
                assert_eq!(
                    described(&got, "", "M"),
                    Some(&Doc { params: vec![doc_param("x", "引数のない宣言")], ..prose("", "") })
                );
            },
        );
        t.case(
            "同じ名前の宣言は、先頭に書いたものを指す。頭に誤りのある宣言の名前と、名前空間でも宣言でもある所を通る名前は、代わり",
            || {
                let got = analyzed(
                    &[(
                        PATH,
                        concat!(
                            "model X { }\n",
                            "exception X;\n",
                            "exception Bad Bad;\n",
                            "namespace a { model b { } }\n",
                            "namespace a { namespace b { model c { } } }\n",
                            "/**\n",
                            " * @throws X\n",
                            " * @throws Bad\n",
                            " * @see X\n",
                            " * @see a.b.c\n",
                            " */\n",
                            "fn f();\n",
                        ),
                    )],
                    &[],
                )
                .program;
                let doc = described(&got, "", "f").expect("want the description of f");
                assert_eq!(doc.throws, [doc_throws(MISSING_EXCEPTION, ""), doc_throws(MISSING_EXCEPTION, "")]);
                assert_eq!(doc.see, ["X", MISSING_DECL]);
            },
        );
        t.case(
            "名前空間のコメントのタグの名前は、ブロックを書いた所から探す。ファイルは、渡した順",
            || {
                let outer = "namespace b {\n  model X { }\n  /**\n   * @see X\n   * @see Y\n   */\n  namespace c { model Y { } }\n}\n";
                let got = analyzed(&[(PATH, outer), ("spec/b.hozo", "/** 後 */\nnamespace n { }\n"), ("spec/c.hozo", "/** 先 */\nnamespace n { }\n")], &[]).program;
                let found = |name: &str| {
                    got.namespaces.iter().find(|space| space.name == name).and_then(|space| space.description.clone())
                };
                assert_eq!(found("b.c").map(|doc| doc.see), Some(vec!["b.X".to_string(), MISSING_DECL.to_string()]));
                assert_eq!(found("n").map(|doc| doc.summary), Some("後".to_string()));
            },
        );
        t.case(
            "どの種類の宣言も、model のフィールド、union のアームと、名前だけのメンバー、classify のケースも、前のコメントを持つ。開いた union のメンバーは、この union に書いたメンバーのコメント",
            || {
                let got = clean_ir(concat!(
                    "namespace a {\n",
                    "  /** scalar */ scalar S extends string;\n",
                    "  /** model */ model M { /** フィールド */ f: string; g: string; }\n",
                    "  /** union */ union U { /** アーム */ A: M; B: S; }\n",
                    "  /** 状態 */ state rows: list<M>;\n",
                    "  /** 例外 */ exception E;\n",
                    "  exception F;\n",
                    "  /** 効果 */ effect fn e(m: M): effects rows.post;\n",
                    "  /** 名前だけ */ union N { /** メンバー */ E; F; }\n",
                    "  /** 開く */ union O { /** 開いた */ N; }\n",
                    "  /** 読み取り */ read fn r(): M[] reads rows;\n",
                    "  /** 分類 */ classify C of M { /** ケース */ X; Y; }\n",
                    "  /** デコレータ */ decorator fn d();\n",
                    "  /** 付け先 */ decorator k for model;\n",
                    "  /** 別名 */ decorator al = d();\n",
                    "  /** op */ fn o();\n",
                    "  /** ambient */ ambient now: string;\n",
                    "}\n",
                ));
                let found: Vec<(&str, Option<&str>)> =
                    descriptions(&got, "a").into_iter().map(|(name, doc)| (name, summary(doc))).collect();
                assert_eq!(
                    found,
                    [
                        ("a.S", Some("scalar")),
                        ("a.M", Some("model")),
                        ("a.U", Some("union")),
                        ("a.rows", Some("状態")),
                        ("a.E", Some("例外")),
                        ("a.F", None),
                        ("a.e", Some("効果")),
                        ("a.N", Some("名前だけ")),
                        ("a.O", Some("開く")),
                        ("a.r", Some("読み取り")),
                        ("a.C", Some("分類")),
                        ("a.d", Some("デコレータ")),
                        ("a.k", Some("付け先")),
                        ("a.al", Some("別名")),
                        ("a.o", Some("op")),
                        ("a.now", Some("ambient")),
                    ]
                );
                let fields: Vec<Option<&str>> =
                    models(&got, "a")[0].fields.iter().map(|field| summary(field.description.as_ref())).collect();
                assert_eq!(fields, [Some("フィールド"), None]);
                let arms: Vec<Option<&str>> =
                    union_named(&got, "a.U").arms.iter().map(|arm| summary(arm.description.as_ref())).collect();
                assert_eq!(arms, [Some("アーム"), None]);
                let members = |name| -> Vec<Option<&str>> {
                    union_named(&got, name).members.iter().map(|member| summary(member.description.as_ref())).collect()
                };
                assert_eq!(members("a.N"), [Some("メンバー"), None]);
                assert_eq!(members("a.O"), [Some("開いた"), Some("開いた")]);
                let cases: Vec<Option<&str>> = classify_named(&got, "a.C")
                    .cases
                    .iter()
                    .map(|case| summary(case.description.as_ref()))
                    .collect();
                assert_eq!(cases, [Some("ケース"), None]);
            },
        );
        t.case(
            "名前空間は、コメントを付けたブロックのうち、仕様のファイル、語彙のファイルの順で、最初のもの。グローバルと、コメントを付けない名前空間は、持たない",
            || {
                let got = analyzed(
                    &[(
                        PATH,
                        "namespace a { }\n/** 二つ目 */\nnamespace a { }\n/** 三つ目 */\nnamespace a { }\n/** 外 */\nnamespace b { /** 内 */ namespace c { } namespace e { } }\n",
                    )],
                    &[(HTTP, "/** 語彙 */\nnamespace a { }\n/** 語彙だけ */\nnamespace v { }\n")],
                );
                let found: Vec<(&str, Option<&str>)> = got
                    .program
                    .namespaces
                    .iter()
                    .map(|space| (space.name.as_str(), summary(space.description.as_ref())))
                    .collect();
                assert_eq!(
                    found,
                    [
                        ("", None),
                        ("a", Some("二つ目")),
                        ("b", Some("外")),
                        ("b.c", Some("内")),
                        ("b.e", None),
                        ("v", Some("語彙だけ")),
                    ]
                );
            },
        );
        t.case(
            "元から写したフィールドは、元のフィールドのコメント。コメントを付けた `override` は、替える",
            || {
                let got = clean_ir(concat!(
                    "decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\n",
                    "model B { /** 元 a */ a: string; /** 元 b */ b: string; c: string; }\n",
                    "model D extends B {\n",
                    "  /** 替えた */ @tag() override a;\n",
                    "  @tag() override b;\n",
                    "  /** 足した */ d: string;\n",
                    "}\n",
                ));
                let fields: Vec<(&str, Option<&str>)> = models(&got, "")[1]
                    .fields
                    .iter()
                    .map(|field| (field.name.as_str(), summary(field.description.as_ref())))
                    .collect();
                assert_eq!(
                    fields,
                    [("a", Some("替えた")), ("b", Some("元 b")), ("c", None), ("d", Some("足した"))]
                );
            },
        );
    }

    fn analyzer_req65(&self, t: &mut Suite) {
        /// 診断の、コードと、始まりの行と列と、長さ（一行の中）。
        fn found(content: &str) -> Vec<(String, i64, i64, i64)> {
            parse_with(&[(PATH, content)], &[])
                .iter()
                .map(|d| {
                    let range = d.range.as_ref().expect("a range");
                    (
                        d.code.clone(),
                        range.start.line,
                        range.start.col,
                        range.end.col - range.start.col,
                    )
                })
                .collect()
        }
        let at = |line, col, len| (NARROWING.to_string(), line, col, len);
        const DECLS: &str = "namespace a {\n  model M { id: string; }\n  model N { id: string; }\n  scalar Id extends string;\n  classify K of M { A; B; }\n  classify L of M { A; X; }\n  classify S of string { P; Q; }\n  fn find(): M?;\n  classify F of find { Hit; Miss; }\n  state rows: list<M>;\n  classify Rows of rows { Empty; Full; }\n  exception Gone;\n  classify Failure of any exception { Soft: any exception as Gone; }\n";
        t.case(
            "`on` の前の型が、classify の対象の型の、部分集合でない: 位置は、その型の式の、最初の字句。op の分類の対象の型は、その op の戻り値の型",
            || {
                let content = format!("{DECLS}  fn f1(a: N on K.A, b: M[] on K.A, c: M? on K.A | K.B);\n  fn f2(a: M[] on F.Hit, b: a.N on F.Hit | F.Miss);\n  fn f3(a: string on S.P, b: list<N on K.A>);\n}}\n");
                assert_eq!(
                    found(&content),
                    [
                        at(14, 12, 1),
                        at(14, 25, 1),
                        at(14, 40, 1),
                        at(15, 12, 1),
                        at(15, 29, 3),
                        at(16, 35, 1),
                    ]
                );
            },
        );
        t.case(
            "部分集合になる型: 等しい型、scalar、リテラルの型、省略できる対象の型の、中の型、`of` が部分集合になる `CaseType`",
            || {
                let content = format!("{DECLS}  fn f(a: M on K.A | K.B, b: Id on S.P, c: \"x\" on S.Q, d: M? on F.Hit, e: M on F.Miss);\n  classify Deep of M {{ X; }}\n  fn g(a: single<M on K.A> on Deep.X);\n}}\n");
                assert_eq!(found(&content), []);
            },
        );
        t.case(
            "最初のケースと、別の classify のケース: 位置は、そのケース。ケースごとに、一つ（前に書いたケースと、同じでも）。`on` の前の型は、見ない",
            || {
                let content = format!("{DECLS}  fn f(a: M on K.A | L.X, b: N on L.A | K.B | a.L.X | F.Hit);\n  fn g(a: M on K.A | L.A | L.A);\n}}\n");
                assert_eq!(
                    found(&content),
                    [at(14, 22, 3), at(14, 41, 3), at(14, 55, 5), at(15, 22, 3), at(15, 28, 3)]
                );
            },
        );
        t.case(
            "前に書いたケースと、classify も、名前も、同じケース: 位置は、そのケース。修飾の書き方が違っても、同じケース。別の classify の、同じ名前のケースは、別の classify の誤り",
            || {
                let content = format!("{DECLS}  fn f(a: M on K.A | K.A, b: N on K.B | K.A | a.K.B | K.B, c: M on K.A | L.A | K.A, d: M on K.B | L.A | K.A);\n}}\n");
                assert_eq!(
                    found(&content),
                    [
                        at(14, 22, 3),
                        at(14, 47, 5),
                        at(14, 55, 3),
                        at(14, 74, 3),
                        at(14, 80, 3),
                        at(14, 99, 3)
                    ]
                );
            },
        );
        t.case(
            "絞り込みの診断にしない型の式（診断は、名前の診断だけ）: ケースのどれかの classify が、代わりになる（何も指さない名前、状態の分類、例外の分類）。ケースのどれかが、その classify にない名前",
            || {
                let content = format!("{DECLS}  fn f(a: N on Nope.A, b: N on K.A | Nope.B | K.A, c: N on Rows.Full, d: N on K.A | Failure.Soft, e: N on K.Zed, g: N on K.A | K.A | L.Zed);\n}}\n");
                let named = |code: &str, col, len| (code.to_string(), 14, col, len);
                assert_eq!(
                    found(&content),
                    [
                        named(MISSING, 16, 6),
                        named(MISSING, 38, 6),
                        named(REJECTED, 60, 9),
                        named(REJECTED, 85, 12),
                        named(REACH, 109, 3),
                        named(REACH, 136, 3),
                    ]
                );
            },
        );
        t.case(
            "中の型の式は、外の型の式と、別に見る: 外が、診断にしない型の式でも、誤りのある型の式でも",
            || {
                let content = format!("{DECLS}  fn f(a: list<N on K.A> on Nope.a, b: list<N on K.A> on K.A | K.A);\n}}\n");
                assert_eq!(
                    found(&content),
                    [
                        (MISSING.to_string(), 14, 29, 6),
                        at(14, 16, 1),
                        at(14, 45, 1),
                        at(14, 64, 3)
                    ]
                );
            },
        );
        t.case(
            "`on` の前の型は、書いた位置の型として写す: デコレータの引数の型では、名前だけの union は、その union",
            || {
                let content = format!("{DECLS}  union Names {{ Gone; }}\n  decorator fn wrap(next: fn, limit: list<Names on K.A>);\n  fn f(a: list<Names on K.A>);\n}}\n");
                let narrowing: Vec<_> =
                    found(&content).into_iter().filter(|(code, ..)| code == NARROWING).collect();
                assert_eq!(narrowing, [at(15, 43, 5)]);
            },
        );
        t.case(
            "対象の型が、代わりを含む classify のケースは、`on` の前の型を、見ない（重なったケースは、診断にする）。`of never` の classify の対象の型は、`never`",
            || {
                assert_eq!(
                    found("model M { }\nclassify D of never { A; }\nstate s: M on C.A;\nstate t: M on D.A;\nstate u: M on C.A | C.A;\nclassify C of Nope { A; }\n"),
                    [
                        ("RES_REQ1".to_string(), 6, 15, 4),
                        at(4, 10, 1),
                        at(5, 21, 3)
                    ]
                );
            },
        );
        t.case(
            "見る型の式: 宣言の木の型の式と、その中の型の式",
            || {
                let content = format!("{DECLS}  decorator fn wrap(next: fn, limit: list<N on K.A>, ...rest: list<N on K.A>);\n  decorator mark(limit: list<N on K.A>) for model;\n  model W {{ f: N on K.A; }}\n  model Ix {{ [key: N on K.A]: nullable<N on K.A>; }}\n  model V extends W {{ override f: N on K.A; }}\n  scalar Sc extends N on K.A;\n  union U {{ One: N on K.A; Two: {{ g: N on K.A; }}; }}\n  state st: N on K.A;\n  ambient amb: N on K.A;\n  fn run(p: N on K.A): N on K.A;\n  read fn rd(p: N on K.A): N on K.A reads st;\n  effect fn ef(p: N on K.A): N on K.A effects st.put;\n  exception Ex(p: N on K.A): N on K.A {{ return p; }}\n  classify Sub of N on K.A {{ Hit: N on K.A as N on K.A; }}\n}}\n");
                let lines: Vec<i64> = found(&content)
                    .iter()
                    .filter(|(code, ..)| code == NARROWING)
                    .map(|(_, line, ..)| *line)
                    .collect();
                assert_eq!(
                    lines,
                    [
                        14, 14, 15, 16, 17, 17, 18, 19, 20, 20, 21, 22, 23, 23, 24, 24, 25, 25, 26, 26, 27,
                        27
                    ]
                );
            },
        );
        t.case(
            "見ない型の式: classify のケースの `as` の前と、デコレータの `any case of` と、付ける先の `case of` の後ろ",
            || {
                let content = format!("{DECLS}  decorator fn wrap(next: fn, c: any case of N on K.A);\n  decorator mark for case of N on K.A;\n  classify Sub of M {{ Hit: N on K.A as M; }}\n}}\n");
                let narrowing = found(&content).into_iter().filter(|(code, ..)| code == NARROWING);
                assert_eq!(narrowing.count(), 0);
            },
        );
        t.case(
            "配線の本体の `val` の型: 入れ子の文の中も（集める文の値と、`disjoint` の文のアームも）。op、例外、`decorator fn` の本体",
            || {
                let content = format!("{DECLS}  fn one(m: M): M;\n  fn run(m: M, ms: M[]): M throws Gone {{\n    val a: N on K.A = one(m);\n    val b: N on K.A, c: N on K.B;\n    for (val each of ms) {{\n      val d: N on K.A = one(each);\n    }}\n    disjoint {{\n      {{ val e: N on K.A = one(m); }}\n      one(m);\n    }}\n    try {{\n      val g: N on K.A = one(m);\n    }} catch (e) {{\n      val h: N on K.A = one(m);\n    }}\n    try {{\n      one(m);\n    }} catch (e by Failure) {{\n      Soft => {{ val i: N on K.A = one(m); }};\n    }}\n    match (m by K) {{\n      A => {{ val j: N on K.A = one(m); }};\n      else => {{ val k: N on K.A = one(m); }};\n    }}\n    val l = match (m by K) {{\n      A => {{ val n: N on K.A = one(m); return n; }};\n      B => m;\n    }};\n    b = match (m by K) {{ A => {{ val o: N on K.A = one(m); return o; }}; B => m; }};\n    val acc: M[];\n    for (val each of ms) {{\n      acc collect match (each by K) {{ A => {{ val s: N on K.A = one(each); return s; }}; B => each; }};\n    }}\n    disjoint {{\n      match (m by K) {{ A => {{ val t: N on K.A = one(m); }}; else => {{ one(m); }}; }}\n      one(m);\n    }}\n    return match (m by K) {{ A => {{ val p: N on K.A = one(m); return p; }}; B => m; }};\n  }}\n  exception Ex(m: M): M {{\n    val q: N on K.A = m;\n    return q;\n  }}\n  decorator fn wrap(next: fn, m: M) {{\n    val r: N on K.A = m;\n    next();\n  }}\n}}\n");
                let lines: Vec<i64> = found(&content)
                    .iter()
                    .filter(|(code, ..)| code == NARROWING)
                    .map(|(_, line, ..)| *line)
                    .collect();
                assert_eq!(lines, [16, 17, 17, 19, 22, 26, 28, 33, 36, 37, 40, 43, 46, 49, 52, 55, 59]);
            },
        );
        t.case(
            "語彙のファイルの型の式も、見る。診断の並びは、classify のケースの診断の後ろで、read と効果の戻り値の診断の前。ファイルの順と、宣言の順。一つの宣言の中は、位置の順",
            || {
                let got = parse_with(
                    &[(PATH, "model M { }\nmodel N { }\nclassify K of M { A; B; }\nread fn r(): void reads s;\nstate s: list<N on K.A | K.A> on K.B | K.B;\nfn f(a: N on K.A): N on K.B;\nclassify Bad of M? { Rest: M? as else; }\n")],
                    &[(HTTP, "namespace http { model P { } model Q { } classify C of P { A; } state t: Q on C.A; }\n")],
                );
                let found: Vec<(&str, Option<&str>, i64, i64)> = got
                    .iter()
                    .map(|d| {
                        let start = &d.range.as_ref().expect("a range").start;
                        (d.code.as_str(), d.file.as_deref(), start.line, start.col)
                    })
                    .collect();
                assert_eq!(
                    found,
                    [
                        ("CLS_REQ7", Some(PATH), 7, 34),
                        (NARROWING, Some(PATH), 5, 26),
                        (NARROWING, Some(PATH), 5, 40),
                        (NARROWING, Some(PATH), 6, 9),
                        (NARROWING, Some(PATH), 6, 20),
                        (NARROWING, Some(HTTP), 1, 74),
                        (RESULT, Some(PATH), 4, 14),
                    ]
                );
            },
        );
    }

    fn analyzer_req66(&self, t: &mut Suite) {
        const DECLS: &str = "  model M { id: string; n: int?; sub: Sub; opt: Sub?; tag: \"t\"; ids: Id[]; }\n  model Sub { v: int; deep: Sub?; }\n  model N { id: string; }\n  scalar Id extends string;\n  ambient scalar Tok;\n  ambient who: Tok;\n  union Color { Red: \"red\"; Blue: \"blue\"; }\n  union Shape { One: M; Two: N; }\n  classify K of M { A; B; C; }\n  classify Opt of M? { Has: M? as M; Not: M? as none; }\n  state rows: list<M>;\n  state cur: nullable<M>;\n  state alt: nullable<M>;\n  state one: single<M>;\n  fn same(m: M): M;\n  fn maybe(m: M): M?;\n  fn many(): M[];\n  fn nothing(m: M): void;\n  exception Gone(id: string, n: int);\n  exception Lost(id: string, n: float);\n  fn gone(): never throws Gone;\n  read fn first(): M? reads rows;\n  effect fn drop(m: M): effects rows.delete;";
        t.case(
            "集める文の式から型を決めた `val` は、後ろの集める文の式の型が、その型と等しくなければ、その文から後ろで、型を持たない。等しければ、持ったまま。型を書いた `val` は、書いた型",
            || {
                assert_eq!(typed_run(DECLS, "m: M, ms: M[]", "    val xs;\n    val ys;\n    val zs: M[];\n    for (val each of ms) {\n      xs collect same(each);\n      val mid = xs;\n      xs collect maybe(each);\n      val late = xs;\n      xs collect same(each);\n      ys collect same(each);\n      ys collect each;\n      zs collect maybe(each);\n    }\n    val after = xs;\n    val kept = ys;\n    val typed = zs;\n    xs = ms;\n    val again = xs;"), ["val xs", "val ys: a.M[]", "val zs: a.M[]", "for each: a.M", "val mid: a.M[]", "val late", "val after", "val kept: a.M[]", "val typed: a.M[]", "val again"]);
            },
        );
        t.case(
            "状態の分類の、対象の外の型は、state の値の型: 中が省略できる並びの state は、中の型の並び",
            || {
                assert_eq!(typed_run("  model M { id: string; }\n  state opts: list<M?>;\n  classify L of opts { Full: opts as M[]; Rest; }\n  fn nothing(m: M): void;", "m: M", "    match (by L) { Full => nothing(m); else => nothing(m); };"), ["Full =>", "Rest =>"]);
            },
        );
        t.case(
            "集める文は、`val` でない名前の型を、決めない",
            || {
                let got = ir(&format!(
                    "namespace a {{
{DECLS}
  decorator fn wrap(next: fn, e: any exception) {{
    e collect 1;
    val g = e;
    next();
  }}
}}
"
                ));
                let decorator = decorators(&got, "a")
                    .into_iter()
                    .find(|decl| decl.name == "a.wrap");
                let body = decorator
                    .and_then(|decl| decl.body.clone())
                    .expect("a body");
                assert_eq!(typings_in(&body.statements), ["val g"]);
            },
        );
        t.case(
            "`StateAtom` の型: 中の型が、省略できる型の並びの state は、その省略できる型の中の型の、並び",
            || {
                assert_eq!(typed_run(&format!("{DECLS}\n  state opts: list<M?>;\n  state nested: list<M[]>;"), "m: M", "    val a = opts;\n    val b = nested;\n    val c = cur;"), ["val a: a.M[]", "val b: a.M[][]", "val c: a.M?"]);
            },
        );
        t.case(
            "アームの中の型: 二つ以上のケースを受ける `else` のアームでは、`as` の型は、そろわない。名前で並べたアームと、一つのケースを受ける `else` のアームでは、そろう",
            || {
                assert_eq!(typed_run(&format!("{DECLS}\n  classify Three of M? {{ P: M? as M; Q: M? as M; R: M? as none; }}\n  classify Both of cur, alt {{ Two: cur as M, alt as M; OneOnly: cur as M; Zero; }}"), "m: M, o: M?", "    match (o by Three) { R => nothing(m); else => nothing(m); };\n    match (o by Three) { P, Q => nothing(m); R => nothing(m); };\n    match (o by Three) { P => nothing(m); R => nothing(m); else => nothing(m); };\n    match (by Both) { Zero => nothing(m); else => nothing(m); };\n    match (by Both) { Zero => nothing(m); Two => nothing(m); else => nothing(m); };"), ["R => (a.M? on a.Three[R])", "P,Q => (a.M? on a.Three[P,Q])", "P,Q => (a.M on a.Three[P,Q])", "R => (a.M? on a.Three[R])", "P => (a.M on a.Three[P])", "R => (a.M? on a.Three[R])", "Q => (a.M on a.Three[Q])", "Zero =>", "Two,OneOnly =>", "Zero =>", "Two => a.cur: a.M, a.alt: a.M", "OneOnly => a.cur: a.M"]);
            },
        );
        t.case(
            "`ValStmt.type`: 型を書いた `val` は、その型（指す先のない型は、代わり）。書かない `val` は、式の型。リテラルの値は、核の型",
            || {
                assert_eq!(
                    typed_run(DECLS, "m: M", "    val a: M? = none;\n    val b: list<M on K.A>;\n    val n: Nope = m;\n    val c = m;\n    val d = \"x\";\n    val e = 1;\n    val f = 1.5;\n    val g = true;\n    val h = 5s;\n    val i = Color.Red;"),
                    [
                        "val a: a.M?",
                        "val b: (a.M on a.K[A])[]",
                        format!("val n: {MISSING_TYPE}").as_str(),
                        "val c: a.M",
                        "val d: string",
                        "val e: int",
                        "val f: float",
                        "val g: boolean",
                        "val h: duration",
                        "val i: string",
                    ]
                );
            },
        );
        t.case(
            "入れる式: 式のない `val` は、その名前に、値を入れる文と、集める文の式のうち、型を持つ、最初のもの。集める文は、並びの型。どれも型を持たなければ、持たない",
            || {
                assert_eq!(
                    typed_run(DECLS, "m: M, k: M on K.A, ms: M[]", "    val a;\n    a = none;\n    a = k;\n    a = m;\n    val b;\n    val c;\n    val d;\n    for (val each of ms) {\n      b collect each;\n      c collect \"x\";\n      d collect none;\n    }\n    val e;\n    e = nothing(m);\n    val f, g;\n    g = m;\n    val h = none;\n    h = m;\n    val lit;\n    lit = 1;\n    val mixed = [m, \"x\"];"),
                    [
                        "val a: (a.M on a.K[A])",
                        "val b: a.M[]",
                        "val c: string[]",
                        "val d",
                        "for each: a.M",
                        "val e",
                        "val f",
                        "val g: a.M",
                        "val h: a.M",
                        "val lit: int",
                        "val mixed",
                    ]
                );
            },
        );
        t.case(
            "式の型: op の呼び出しは、`returns`（持たないものと、`never` は、持たない）。read の呼び出しは、`returns`。効果の呼び出し、組み込みの効果、指す先のない呼び出しは、持たない",
            || {
                assert_eq!(
                    typed_run(DECLS, "m: M", "    val a = same(m);\n    val b = maybe(m);\n    val c = many();\n    val d = nothing(m);\n    val e = gone();\n    val f = first();\n    val g = drop(m);\n    val h = rows.post(m);\n    val i = nope(m);"),
                    [
                        "val a: a.M",
                        "val b: a.M?",
                        "val c: a.M[]",
                        "val d",
                        "val e",
                        "val f: a.M?",
                        "val g",
                        "val h",
                        "val i",
                    ]
                );
            },
        );
        t.case(
            "値の型: 名前の値は、見えている名前の型から、要素を辿る。state と ambient は、その `type` から。リテラルの型の引数とフィールドは、リテラルの型のまま。`none`、レコード、見えていない名前は、持たない。並びは、その `type`",
            || {
                assert_eq!(
                    typed_run(DECLS, "m: M, o: M?, k: M on K.A, lit: \"x\", u: unknown", "    val a = m.id;\n    val b = m.n;\n    val c = o.id;\n    val d = m.opt.v;\n    val e = o.opt.deep.v;\n    val f = k;\n    val g = k.id;\n    val h = m.tag;\n    val i = m.ids;\n    val j = lit;\n    val l = u;\n    val p = cur;\n    val q = cur.id;\n    val r = one.sub.v;\n    val s = rows;\n    val t = who;\n    val v = none;\n    val w = { id: \"x\" };\n    val x = [m, m];\n    val y = nope;\n    val z = nope.id;"),
                    [
                        "val a: string",
                        "val b: int?",
                        "val c: string?",
                        "val d: int?",
                        "val e: int?",
                        "val f: (a.M on a.K[A])",
                        "val g: string",
                        "val h: \"t\"",
                        "val i: a.Id[]",
                        "val j: \"x\"",
                        "val l: unknown",
                        "val p: a.M?",
                        "val q: string?",
                        "val r: int",
                        "val s: a.M[]",
                        "val t: a.Tok",
                        "val v",
                        "val w",
                        "val x: a.M[]",
                        "val y",
                        "val z",
                    ]
                );
            },
        );
        t.case(
            "要素を辿れない型: model にないフィールド、model でない型（核の型、scalar、並び、union、`unknown`、ambient の型）、型を持たない名前。同じ名前の model は、先頭の宣言",
            || {
                assert_eq!(
                    typed_run(&format!("{DECLS}\n  model Twice {{ first: int; }}\n  model Twice {{ second: int; }}"), "m: M, ms: M[], id: Id, s: Shape, u: unknown, w: Twice", "    val a = m.nope;\n    val b = m.id.len;\n    val c = id.len;\n    val d = ms.id;\n    val e = s.id;\n    val f = u.id;\n    val g = who.id;\n    val h;\n    val i = h.id;\n    val j = w.first;\n    val l = w.second;\n    val p = m.sub.deep.nope;"),
                    [
                        "val a", "val b", "val c", "val d", "val e", "val f", "val g", "val h", "val i",
                        "val j: int", "val l", "val p",
                    ]
                );
            },
        );
        t.case(
            "名前の型: `val` の名前は、型を決めた文より、後ろから。`for` の変数は、`varType`。`catch` の名前は、持たない。後ろに書いた、同じ名前が、先",
            || {
                assert_eq!(
                    typed_run(DECLS, "m: M, ms: M[]", "    val a;\n    val b = a;\n    a = m;\n    val c = a;\n    for (val each of ms) {\n      val d = each;\n      val m = each.id;\n      val e = m;\n    }\n    val f = m;\n    try {\n      nothing(m);\n    } catch (err) {\n      val g = err;\n    }"),
                    [
                        "val a: a.M",
                        "val b",
                        "val c: a.M",
                        "for each: a.M",
                        "val d: a.M",
                        "val m: string",
                        "val e: string",
                        "val f: a.M",
                        "val g",
                    ]
                );
            },
        );
        t.case(
            "`ForStmt.varType`: `of` の値の型が `ArrayType` なら、中の型。ほか（省略できる並び、絞り込んだ並び、並びでない型、型を持たない値）は、代わり。並びのリテラルは、その `type`",
            || {
                assert_eq!(
                    typed_run(&format!("{DECLS}\n  classify Size of M[] {{ Few; Lots; }}"), "m: M, ms: M[], ks: list<M on K.A>, os: M[]?, few: M[] on Size.Few", "    for (val a of ms) { nothing(a); }\n    for (val b of ks) { nothing(b); }\n    for (val c of rows) { nothing(c); }\n    for (val d of m.ids) { nothing(m); }\n    for (val e of os) { nothing(e); }\n    for (val f of few) { nothing(f); }\n    for (val g of m) { nothing(g); }\n    for (val h of nope) { nothing(h); }\n    for (val i of [m]) { nothing(i); }"),
                    [
                        "for a: a.M",
                        "for b: (a.M on a.K[A])",
                        "for c: a.M",
                        "for d: a.Id",
                        format!("for e: {MISSING_TYPE}").as_str(),
                        format!("for f: {MISSING_TYPE}").as_str(),
                        format!("for g: {MISSING_TYPE}").as_str(),
                        format!("for h: {MISSING_TYPE}").as_str(),
                        "for i: a.M",
                    ]
                );
            },
        );
        t.case(
            "受けた例外の値の型: アームの受ける例外の、どれもが持つ、同じ型の引数。型がそろわない引数、ない引数、残りのケースを含むアーム、`by` のない `catch` は、持たない",
            || {
                assert_eq!(
                    typed_run(&format!("{DECLS}\n  exception Deep(id: string, m: M);\n  classify Failure of any exception {{ Soft: any exception as Gone | Lost; One: any exception as Deep; Hard: any exception as else; }}"), "m: M", "    try {\n      nothing(m);\n    } catch (err by Failure) {\n      Soft => { val a = err.id; val b = err.n; val c = err.m; };\n      One => { val d = err.m.sub.v; val e = err.n; };\n      Hard => { val f = err.id; };\n    }\n    try {\n      nothing(m);\n    } catch (err by Failure) {\n      Soft, One => { val g = err.id; val h = err.m; };\n      else => { val i = err.id; };\n    }\n    try {\n      nothing(m);\n    } catch (err by Failure) {\n      One, Hard => { val j = err.id; };\n      Soft => { val l = err.id; };\n    }\n    try {\n      nothing(m);\n    } catch (err) {\n      val p = err.id;\n      match (err by Failure) { One => { val q = err.id; }; else => { val r = err.id; }; };\n    }"),
                    [
                        "Soft =>", "val a: string", "val b", "val c",
                        "One =>", "val d: int", "val e",
                        "Hard =>", "val f",
                        "Soft,One =>", "val g: string", "val h",
                        "Hard =>", "val i",
                        "One,Hard =>", "val j",
                        "Soft =>", "val l: string",
                        "val p",
                        "One =>", "val q: string",
                        "Soft,Hard =>", "val r",
                    ]
                );
            },
        );
        t.case(
            "`??` の型: 左の型（絞り込みの中も）が、省略できる型 `T?` なら、右が `none` か、省略できる型のとき `T?`、ほかは `T`。左が、省略できる型でなければ、代わり",
            || {
                assert_eq!(
                    typed_run(DECLS, "m: M, o: M?, p: M?, h: M? on Opt.Has, ko: nullable<M on K.A>", "    val a = m.n ?? 0;\n    val b = o ?? m;\n    val c = o ?? p;\n    val d = o ?? none;\n    val e = o ?? h;\n    val f = h ?? m;\n    val g = ko ?? m;\n    val i = o ?? p ?? m;\n    val j = o ?? nope;\n    val l = o ?? { id: \"x\" };\n    val q = m ?? o;\n    val r = nope ?? m;\n    val s = m.id ?? \"x\";\n    nothing(o ?? m);\n    val t = [o ?? m];\n    val u = { m: o ?? p };\n    val v = cur ?? alt ?? none;"),
                    [
                        "val a: int", "?? int",
                        "val b: a.M", "?? a.M",
                        "val c: a.M?", "?? a.M?",
                        "val d: a.M?", "?? a.M?",
                        "val e: a.M?", "?? a.M?",
                        "val f: a.M", "?? a.M",
                        "val g: (a.M on a.K[A])", "?? (a.M on a.K[A])",
                        "val i: a.M", "?? a.M", "?? a.M",
                        "val j: a.M", "?? a.M",
                        "val l: a.M", "?? a.M",
                        format!("val q: {MISSING_TYPE}").as_str(), format!("?? {MISSING_TYPE}").as_str(),
                        format!("val r: {MISSING_TYPE}").as_str(), format!("?? {MISSING_TYPE}").as_str(),
                        format!("val s: {MISSING_TYPE}").as_str(), format!("?? {MISSING_TYPE}").as_str(),
                        "?? a.M",
                        "val t: a.M[]", "?? a.M",
                        "val u", "?? a.M?",
                        "val v: a.M?", "?? a.M?", "?? a.M?",
                    ]
                );
            },
        );
        t.case(
            "アームの中の型: `nullable` の `Some` だけのアームは、省略できる型（絞り込みの中も）の、中の型。`None` のアーム、`list` のアーム、省略できない型の対象は、持たない",
            || {
                assert_eq!(
                    typed_run(DECLS, "m: M, o: M?, h: M? on Opt.Has, ms: M[]", "    match (o by nullable) { Some => nothing(m); None => nothing(m); };\n    match (h by nullable) { Some => nothing(m); None => nothing(m); };\n    match (cur by nullable) { Some => nothing(m); None => nothing(m); };\n    match (m.opt by nullable) { Some => nothing(m); None => nothing(m); };\n    match (o by nullable) { Some, None => nothing(m); };\n    match (ms by list) { Empty => nothing(m); HasItems => nothing(m); };\n    match (m by nullable) { Some => nothing(m); None => nothing(m); };\n    match (nope by nullable) { Some => nothing(m); None => nothing(m); };\n    match (o ?? none by nullable) { Some => nothing(m); None => nothing(m); };"),
                    [
                        "Some => a.M", "None =>",
                        "Some => a.M", "None =>",
                        "Some => a.M", "None =>",
                        "Some => a.Sub", "None =>",
                        "Some,None =>",
                        "Empty =>", "HasItems =>",
                        "Some =>", "None =>",
                        "Some =>", "None =>",
                        "?? a.M?", "Some => a.M", "None =>",
                    ]
                );
            },
        );
        t.case(
            "アームの中の型: 値か op を対象にした classify は、`cases` がアームのケースの `CaseType`。`of` は、ケースの `as` の型がそろえば、その型（対象の型が、その部分集合なら、対象の型）。そろわなければ、対象の型。`as` の型が `CaseType` なら、その型。ケースのないアームと、型を持たない対象は、持たない",
            || {
                assert_eq!(
                    typed_run(&format!("{DECLS}\n  classify V of Shape {{ IsM: Shape as M; IsN: Shape as N; }}\n  classify W of Shape {{ IsM: Shape as M; Rest: Shape as else; }}\n  classify Q of M {{ Hot: M as M on K.A; Cold; }}\n  classify S of string {{ P: string as string; R; }}\n  classify F of maybe {{ Hit: maybe as M; Miss: maybe as else; }}"), "m: M, k: M on K.A, o: M? on Opt.Has, p: M?, s: Shape, id: Id", "    match (m by K) { A => nothing(m); B, C => nothing(m); };\n    match (m by K) { A => nothing(m); else => nothing(m); };\n    match (m by K) { A, B, C => nothing(m); };\n    match (k by K) { A => nothing(m); else => nothing(m); };\n    match (p by Opt) { Has => nothing(m); Not => nothing(m); };\n    match (o by Opt) { Has => nothing(m); Not => nothing(m); };\n    match (p by Opt) { Has, Not => nothing(m); };\n    match (s by V) { IsM => nothing(m); IsN => nothing(m); };\n    match (s by W) { IsM => nothing(m); Rest => nothing(m); };\n    match (m by Q) { Hot => nothing(m); Cold => nothing(m); };\n    match (k by Q) { Hot => nothing(m); Cold => nothing(m); };\n    match (id by S) { P => nothing(m); R => nothing(m); };\n    val w = maybe(m);\n    match (w by F) { Hit => nothing(m); Miss => nothing(m); };\n    match (nope by K) { A => nothing(m); else => nothing(m); };\n    match (m by Nope) { A => nothing(m); else => nothing(m); };\n    match (m by K) { A => nothing(m); B, C => nothing(m); else => nothing(m); };\n    match (s by V) { IsM, IsN => nothing(m); };\n    match (5s by K) { A => nothing(m); else => nothing(m); };\n    match (\"x\" by K) { A => nothing(m); else => nothing(m); };"),
                    [
                        "A => (a.M on a.K[A])", "B,C => (a.M on a.K[B,C])",
                        "A => (a.M on a.K[A])", "B,C => (a.M on a.K[B,C])",
                        "A,B,C => (a.M on a.K[A,B,C])",
                        "A =>", "B,C => (a.M on a.K[B,C])",
                        "Has => (a.M on a.Opt[Has])", "Not => (a.M? on a.Opt[Not])",
                        "Has => (a.M on a.Opt[Has])", "Not => (a.M? on a.Opt[Not])",
                        "Has,Not => (a.M? on a.Opt[Has,Not])",
                        "IsM => (a.M on a.V[IsM])", "IsN => (a.N on a.V[IsN])",
                        "IsM => (a.M on a.W[IsM])", "Rest => (a.N on a.W[Rest])",
                        "Hot => (a.M on a.K[A])", "Cold => (a.M on a.Q[Cold])",
                        "Hot =>", "Cold => (a.M on a.Q[Cold])",
                        "P => (a.Id on a.S[P])", "R => (a.Id on a.S[R])",
                        "val w: a.M?",
                        "Hit => (a.M on a.F[Hit])", "Miss => (a.M? on a.F[Miss])",
                        "A =>", "B,C =>",
                        "A =>", " =>",
                        "A => (a.M on a.K[A])", "B,C => (a.M on a.K[B,C])", " =>",
                        "IsM,IsN => (a.Shape on a.V[IsM,IsN])",
                        "A => (duration on a.K[A])", "B,C => (duration on a.K[B,C])",
                        "A => (\"x\" on a.K[A])", "B,C => (\"x\" on a.K[B,C])",
                    ]
                );
            },
        );
        t.case(
            "アームの中の型: 状態の分類は、state ごとに、アームのどのケースも持つ、同じ `as` の型。state の型が、その部分集合なら、持たない。値を対象にした、状態の分類は、持たない",
            || {
                assert_eq!(
                    typed_run(&format!("{DECLS}\n  classify Both of cur, alt {{ Two: cur as M, alt as M; OneOnly: cur as M; Zero; }}\n  classify Kept of one {{ Same: one as M; Other; }}\n  classify Wide of one {{ Any: one as M?; Other; }}"), "m: M", "    match (by Both) { Two => nothing(m); OneOnly => nothing(m); Zero => nothing(m); };\n    match (by Both) { Two, OneOnly => nothing(m); Zero => nothing(m); };\n    match (by Both) { Two => nothing(m); else => nothing(m); };\n    match (by Kept) { Same => nothing(m); Other => nothing(m); };\n    match (by Wide) { Any => nothing(m); Other => nothing(m); };\n    match (cur by Both) { Two => nothing(m); else => nothing(m); };"),
                    [
                        "Two => a.cur: a.M, a.alt: a.M", "OneOnly => a.cur: a.M", "Zero =>",
                        "Two,OneOnly => a.cur: a.M", "Zero =>",
                        "Two => a.cur: a.M, a.alt: a.M", "OneOnly,Zero =>",
                        "Same =>", "Other =>",
                        "Any =>", "Other =>",
                        "Two =>", "OneOnly,Zero =>",
                    ]
                );
            },
        );
        t.case(
            "アームの本体の中の、対象と同じ値と、それより長い値の型は、アームの中の型から。内側のアームが、また絞り込めば、内側の型。別の対象の絞り込みは、残る",
            || {
                assert_eq!(
                    typed_run(DECLS, "m: M, o: M?", "    match (m by K) {\n      A => {\n        val a = m;\n        val b = m.sub;\n        match (m by K) { A => nothing(m); B => { val c = m; }; };\n        val d = m;\n      };\n      else => { val e = m; };\n    };\n    val f = m;\n    match (m.opt by nullable) {\n      Some => {\n        val g = m.opt;\n        val h = m.opt.v;\n        val i = m;\n        match (m by K) { A => { val j = m.opt; val l = m; }; else => nothing(m); };\n      };\n      None => { val p = m.opt; };\n    };\n    match (o by nullable) { Some => { val q = o.id; val r = o ?? m; }; None => nothing(m); };\n    match (by nullable) { Some => nothing(m); None => nothing(m); };\n    match (cur by nullable) { Some => { val s = cur; val t = cur.id; val u = alt; }; None => nothing(m); };\n    match (who by K) { A => { val v = who; }; else => nothing(m); };"),
                    [
                        "A => (a.M on a.K[A])",
                        "val a: (a.M on a.K[A])",
                        "val b: a.Sub",
                        "A =>",
                        "B => (a.M on a.K[B])",
                        "val c: (a.M on a.K[B])",
                        "val d: (a.M on a.K[A])",
                        "B,C => (a.M on a.K[B,C])",
                        "val e: (a.M on a.K[B,C])",
                        "val f: a.M",
                        "Some => a.Sub",
                        "val g: a.Sub",
                        "val h: int",
                        "val i: a.M",
                        "A => (a.M on a.K[A])",
                        "val j: a.Sub",
                        "val l: (a.M on a.K[A])",
                        "B,C => (a.M on a.K[B,C])",
                        "None =>",
                        "val p: a.Sub?",
                        "Some => a.M",
                        "val q: string",
                        format!("val r: {MISSING_TYPE}").as_str(),
                        format!("?? {MISSING_TYPE}").as_str(),
                        "None =>",
                        "Some =>", "None =>",
                        "Some => a.M",
                        "val s: a.M",
                        "val t: string",
                        "val u: a.M?",
                        "None =>",
                        "A => (a.Tok on a.K[A])",
                        "val v: (a.Tok on a.K[A])",
                        "B,C => (a.Tok on a.K[B,C])",
                    ]
                );
            },
        );
        t.case(
            "状態の分類のアームの中では、その state の値の型が、アームの中の型（内側の、同じ分類のアームの、対象の外の型も）。アームの中で宣言した `val` と `for` の変数は、同じ名前で始まる、外の対象の絞り込みを、隠す",
            || {
                assert_eq!(
                    typed_run(&format!("{DECLS}\n  classify Cur of cur {{ Has: cur as M; Not; }}"), "m: M, o: M?, ms: M[]", "    match (by Cur) { Has => { val a = cur; val b = cur.id; match (by Cur) { Has => nothing(m); Not => nothing(m); }; }; Not => { val c = cur; }; };\n    match (o by nullable) {\n      Some => {\n        val d = o;\n        val o = m.n;\n        val e = o;\n        for (val each of ms) { val f = o; }\n      };\n      None => nothing(m);\n    };\n    match (m.opt by nullable) {\n      Some => {\n        for (val m of ms) { val g = m.opt; }\n        val h = m.opt;\n      };\n      None => nothing(m);\n    };"),
                    [
                        "Has => a.cur: a.M",
                        "val a: a.M",
                        "val b: string",
                        "Has =>",
                        "Not =>",
                        "Not =>",
                        "val c: a.M?",
                        "Some => a.M",
                        "val d: a.M",
                        "val o: int?",
                        "val e: int?",
                        "for each: a.M",
                        "val f: int?",
                        "None =>",
                        "Some => a.Sub",
                        "for m: a.M",
                        "val g: a.Sub?",
                        "val h: a.Sub",
                        "None =>",
                    ]
                );
            },
        );
        t.case(
            "型を書かない `val` の名前の型は、型を決めた文より、後ろに書いた値から（中のブロックと、ほかのアームの値も）。前の値は、持たない。`catch` の名前も、外の対象の絞り込みを、隠す。環境の値の `path` も、辿る",
            || {
                assert_eq!(
                    typed_run(&format!("{DECLS}\n  ambient me: M;"), "m: M, ms: M[]", "    val a;\n    val z = a;\n    match (m by K) {\n      A => { a = m; val y = a; };\n      else => { val b = a; };\n    };\n    for (val each of ms) { val c = a; }\n    match (m.opt by nullable) {\n      Some => {\n        try {\n          nothing(m);\n        } catch (m) {\n          val k = m.opt;\n        }\n        val l = m.opt;\n      };\n      None => nothing(m);\n    };\n    val x = me.sub;\n    match (me.opt by nullable) { Some => { val w = me.opt.v; }; None => { val v = me.opt; }; };"),
                    [
                        "val a: (a.M on a.K[A])",
                        "val z",
                        "A => (a.M on a.K[A])",
                        "val y: (a.M on a.K[A])",
                        "B,C => (a.M on a.K[B,C])",
                        "val b: (a.M on a.K[A])",
                        "for each: a.M",
                        "val c: (a.M on a.K[A])",
                        "Some => a.Sub",
                        "val k",
                        "val l: a.Sub",
                        "None =>",
                        "val x: a.Sub",
                        "Some => a.Sub",
                        "val w: int",
                        "None =>",
                        "val v: a.Sub?",
                    ]
                );
            },
        );
        t.case(
            "例外と `decorator fn` の本体: 例外の引数は、その `type`。`decorator fn` の引数は、型が一つの `TypeParam` なら、その型（省略できる引数は、省略できる型）。残りの引数と、ほかの引数は、持たない（値を入れる文があっても）",
            || {
                let got = ir(&format!("namespace a {{\n{DECLS}\n  exception Ex(m: M, o: M?): M {{\n    val a = m;\n    val b = o ?? m;\n    return b;\n  }}\n  decorator fn wrap(next: fn, m: M, o: M?, both: int | float, e: any exception, ...rest: M) {{\n    val c = m;\n    val d = o;\n    val f = both;\n    val g = e;\n    val h = rest;\n    val i = next;\n    both = m;\n    val j = both;\n    next();\n  }}\n}}\n"));
                let exception = exceptions(&got, "a").into_iter().find(|decl| decl.name == "a.Ex");
                let body = exception.and_then(|decl| decl.body.clone()).expect("a body");
                assert_eq!(typings_in(&body.statements), ["val a: a.M", "val b: a.M", "?? a.M"]);
                let decorator = decorators(&got, "a").into_iter().find(|decl| decl.name == "a.wrap");
                let body = decorator.and_then(|decl| decl.body.clone()).expect("a body");
                assert_eq!(
                    typings_in(&body.statements),
                    ["val c: a.M", "val d: a.M?", "val f", "val g", "val h", "val i", "val j"]
                );
            },
        );
    }
    fn analyzer_req67(&self, t: &mut Suite) {
        const DECLS: &str = "  model M { id: string; }\n  model N { id: string; n: int; }\n  model P { id: int; }\n  model Box { s: Shape; so: Shape?; ss: Shape[]; c: Color; t: Txt; inner: M; }\n  scalar Id extends string;\n  union Shape { One: M; Two: N; }\n  union MP { One: M; Two: P; }\n  union Color { Red: \"red\"; Blue: \"blue\"; }\n  union Txt { Short: Id; Long: string; Num: int; }\n  union Deep { One: Box; Two: M; }\n  union Wide { Any: Shape; Other: P; }\n  model Q { id: string; opt: int?; }\n  union MQ { One: M; Two: Q; }\n  union Solo { Only: M; }\n  union Ids { Many: Shape[]; One: M; }\n  union Num { I: int; F: float; }\n  model Hold { ids: Ids; }\n  union HU { A: Hold; B: P; }\n  union Maybe { Has: M?; Not: P; }\n  classify Opt of M? { Present: M? as M; Absent: M? as none; }\n  classify K of M { A; B; }\n  state rows: list<Shape>;\n  state cur: nullable<Shape>;\n  exception Gone(s: Shape, ms: M[]);\n  fn take(s: Shape, so: Shape?, ss: Shape[]): void;\n  fn same(m: M): M;\n  fn nothing(m: M): void;\n  read fn find(s: Shape): M? reads rows;\n  effect fn put(s: Shape): effects rows.post;";
        t.case(
            "アームの型が union なら、等しい型の値だけが、入る: 絞り込んだ型は、絞り込む前の型で比べ、省略できるアームの型は、中の型とも比べる。部分集合の型の値は、入らない",
            || {
                assert_eq!(placed_run(&format!("{DECLS}
  classify KS of Shape {{ X; Y; }}
  union WideO {{ Any: Shape?; Other: P; }}"), "s: Shape, sk: Shape on KS.X, so: Shape?, m: M", "void", "    val a: Wide = sk;\n    val b: WideO = s;\n    val c: WideO = so;\n    val d: WideO = m;\n    val e: Wide = so;\n    val f: Wide = m;"), ["val a -> a.Wide.Any", "val b -> a.WideO.Any", "val c -> a.WideO.Any"]);
            },
        );
        t.case(
            "入るアーム: 受ける側の型（省略できる型なら、中の型）が、アームを持つ union で、値か式の型が、ちょうど一つのアームの型の部分集合なら、そのアーム。どのアームにも入らない値、二つのアームに入る値、型を持たない値、代わりを含む型の値、union の中の union のアームの型の値、`none`、union でない位置は、持たない",
            || {
                assert_eq!(
                    placed_run(DECLS, "m: M, n: N, k: M on K.A, mo: M?, ms: M[], id: Id, s: Shape, x: Nope", "Shape", "    val a: Shape = m;\n    val b: Shape? = n;\n    val c: Shape? = mo;\n    val d: Shape[] = ms;\n    val e: Shape = k;\n    val f: Shape = s;\n    val g: Shape = same(m);\n    val h: Shape? = none;\n    val t1: Txt = \"x\";\n    val t2: Txt = 1;\n    val t3: Txt = id;\n    val c1: Color = \"red\";\n    val c2: Color = Color.Blue;\n    val c3: Color = \"green\";\n    val u: Shape = nope;\n    val v: Shape = nope(m);\n    val w: M = m;\n    val x: Nope = m;\n    val w3: Wide = m;\n    val w4: Wide = s;\n    val s1: Solo = nope;\n    val s2: Solo = nope(m);\n    val s3: Maybe? = none;\n    val s4: Solo = m;\n    val n1: Num = 1;\n    val n2: Num = 1.5;\n    val k1: Solo = x;\n    val k2: Shape = mo ?? m;\n    return m;"),
                    [
                        "val a -> a.Shape.One",
                        "val b -> a.Shape.Two",
                        "val e -> a.Shape.One",
                        "val g -> a.Shape.One",
                        "val t1 -> a.Txt.Long",
                        "val t2 -> a.Txt.Num",
                        "val c1 -> a.Color.Red",
                        "val c2 -> a.Color.Blue",
                        "val w4 -> a.Wide.Any",
                        "val s4 -> a.Solo.Only",
                        "val n2 -> a.Num.F",
                        "val k2 -> a.Shape.One",
                        "return -> a.Shape.One",
                    ]
                );
            },
        );
        t.case(
            "受ける側の型: 値を入れる文は、左の名前の型（型を書いた `val`、引数）。集める文は、左の名前の並びの型の、中の型。型を書かない `val` と、型を持たない名前は、持たない",
            || {
                assert_eq!(
                    placed_run(DECLS, "m: M, n: N, ms: M[], s: Shape", "void", "    val l: Shape;\n    l = n;\n    val j: Shape[];\n    val z;\n    val y;\n    z = m;\n    z = s;\n    for (val each of ms) {\n      j collect each;\n      y collect s;\n      y collect m;\n      l collect m;\n    }\n    val q;\n    q = s;\n    q = m;\n    s = n;\n    nope = m;"),
                    [
                        "l = -> a.Shape.Two",
                        "j collect -> a.Shape.One",
                        "s = -> a.Shape.Two",
                    ]
                );
            },
        );
        t.case(
            "受ける側の型: 呼び出しの引数は、相手（op、read、効果、組み込みの効果、例外）の、同じ名前の引数の型。組み込みの効果は、state の要素の型。相手のない呼び出しと、余った引数は、持たない",
            || {
                assert_eq!(
                    placed_run(DECLS, "m: M, n: N, s: Shape", "void", "    take(m, n, [m, n]);\n    take(s, none, []);\n    find(n);\n    put(m);\n    rows.post(n);\n    cur.put(m);\n    nope(m);\n    take(s, s, [], m);\n    match (m by K) { A => throw Gone(n, [m]); B => take(n, m, []); };"),
                    [
                        "arg s -> a.Shape.One",
                        "arg so -> a.Shape.Two",
                        "[] a.Shape[]",
                        "item -> a.Shape.One",
                        "item -> a.Shape.Two",
                        "[] a.Shape[]",
                        "arg s -> a.Shape.Two",
                        "arg s -> a.Shape.One",
                        "arg value -> a.Shape.Two",
                        "arg value -> a.Shape.One",
                        "[] a.Shape[]",
                        "arg s -> a.Shape.Two",
                        "[] a.M[]",
                        "arg s -> a.Shape.Two",
                        "arg so -> a.Shape.One",
                        "[] a.Shape[]",
                    ]
                );
            },
        );
        t.case(
            "レコード: 入るアームは、項目の名前と値が、ちょうど一つのアームの model に当てはまるもの。項目の受ける側の型は、レコードの model（入るアームがあれば、そのアームの model）の、同じ名前の項目の型。アームの型そのものが union なら、レコードは、入らない。項目と要素は、union に入る",
            || {
                assert_eq!(
                    placed_run(DECLS, "m: M, n: N, id: Id", "void", "    val g: Shape = { id: \"x\" };\n    val h: Shape = { id: \"x\", n: 1 };\n    val a: MP = { id: \"x\" };\n    val b: MP = { id: 1 };\n    val c: MP = { id: nope };\n    val bx: Box = { s: m, so: n, ss: [m, n], c: \"red\", t: id, inner: { id: \"y\" } };\n    val e: Deep = { s: { id: \"x\", n: 1 }, t: \"x\" };\n    val e2: Deep = { s: m, nope: m };\n    val f: Deep = { s: { id: 1 } };\n    val o: Box? = { s: n, nope: m };\n    val r: M? = { id: \"x\" };\n    val w: Wide = { id: 1 };\n    val w2: Wide = { id: \"x\", n: 1 };\n    val x = { s: m, ss: [m] };\n    val y: Shape = { id: \"x\", n: none };\n    val y2: Shape = { id: nope, n: 1 };\n    val y3: MQ = { id: \"x\", opt: none };\n    val y4: Deep = { ss: [{ id: \"x\", n: 1 }] };\n    val y5: Deep = { ss: [{ id: 1 }] };\n    val y6: Shape = { id: [\"x\"], n: 1 };\n    val mb: Maybe = { id: \"x\" };\n    val hu: HU = { ids: [m] };"),
                    [
                        "val h -> a.Shape.Two",
                        "val a -> a.MP.One",
                        "val b -> a.MP.Two",
                        "field s -> a.Shape.One",
                        "field so -> a.Shape.Two",
                        "[] a.Shape[]",
                        "item -> a.Shape.One",
                        "item -> a.Shape.Two",
                        "field c -> a.Color.Red",
                        "val e -> a.Deep.One",
                        "field s -> a.Shape.Two",
                        "field t -> a.Txt.Long",
                        "field s -> a.Shape.Two",
                        "val w -> a.Wide.Other",
                        "[] a.M[]",
                        "val y2 -> a.Shape.Two",
                        "val y3 -> a.MQ.Two",
                        "val y4 -> a.Deep.One",
                        "[] a.Shape[]",
                        "item -> a.Shape.Two",
                        format!("[] {MISSING_TYPE}").as_str(),
                        "[] string[]",
                        "val mb -> a.Maybe.Has",
                        "val hu -> a.HU.A",
                        "field ids -> a.Ids.Many",
                        "[] a.Shape[]",
                        "item -> a.Shape.One",
                    ]
                );
            },
        );
        t.case(
            "`ListAtom.type`: 当てはめる先（入るアームがあれば、そのアームの型）が、並びの型（省略できる型の中も）なら、その型。ほかは、要素の型をそろえた型の並び: 最初の、ほかのどの要素の型も、その部分集合になる型。なければ、絞り込みを外して探す。リテラルは、核の型。`none` があれば、省略できる型。型を持たない要素か、代わりを含む型の要素があれば、そろわない。そろわなければ、代わり",
            || {
                assert_eq!(
                    placed_run(DECLS, "m: M, n: N, k: M on K.A, k2: M on K.B, mo: M?, ms: M[], id: Id, s: Shape, ho: M? on Opt.Present, x: Nope", "void", "    val i1: Ids = [m, n];\n    val i3 = [x, m];\n    val i4 = [m, x];\n    val i5 = [5s, 1s];\n    val a = [m, m];\n    val b = [k, m];\n    val c = [k, k];\n    val c2 = [k, k2];\n    val d = [\"a\", \"b\"];\n    val e = [1, 1.5];\n    val f = [mo, m];\n    val g = [m, none];\n    val h = [mo, none];\n    val i = [[k], [m]];\n    val i2 = [[k], [k2]];\n    val j = [];\n    val l = [none];\n    val o = [{ id: \"x\" }];\n    val o2 = [{ id: \"x\" }, m];\n    val p = [m, n];\n    val p2 = [nope];\n    val q: M[]? = [m];\n    val r: M = [m];\n    val t: unknown = [m];\n    val u: Nope = [m];\n    val v: Shape[] = [s, m, { id: \"x\", n: 1 }];\n    val w: M[][] = [[k], []];\n    val y = [id, \"a\"];\n    val z = [ms, [m]];\n    val z2 = [m, nope];\n    val z3: Shape[]? = [m];\n    val z4 = [ho, none];\n    for (val each of [m, m]) {\n      match ([each] by list) { Empty => nothing(m); HasItems => nothing(m); };\n    }"),
                    [
                        "val i1 -> a.Ids.Many",
                        "[] a.Shape[]",
                        "item -> a.Shape.One",
                        "item -> a.Shape.Two",
                        format!("[] {MISSING_TYPE}").as_str(),
                        format!("[] {MISSING_TYPE}").as_str(),
                        "[] duration[]",
                        "[] a.M[]",
                        "[] a.M[]",
                        "[] (a.M on a.K[A])[]",
                        "[] a.M[]",
                        "[] string[]",
                        format!("[] {MISSING_TYPE}").as_str(),
                        "[] a.M?[]",
                        "[] a.M?[]",
                        "[] a.M?[]",
                        "[] a.M[][]",
                        "[] (a.M on a.K[A])[]",
                        "[] a.M[]",
                        "[] a.M[][]",
                        "[] (a.M on a.K[A])[]",
                        "[] (a.M on a.K[B])[]",
                        format!("[] {MISSING_TYPE}").as_str(),
                        format!("[] {MISSING_TYPE}").as_str(),
                        format!("[] {MISSING_TYPE}").as_str(),
                        format!("[] {MISSING_TYPE}").as_str(),
                        format!("[] {MISSING_TYPE}").as_str(),
                        format!("[] {MISSING_TYPE}").as_str(),
                        "[] a.M[]",
                        "[] a.M[]",
                        "[] a.M[]",
                        "[] a.M[]",
                        "[] a.Shape[]",
                        "item -> a.Shape.One",
                        "item -> a.Shape.Two",
                        "[] a.M[][]",
                        "[] a.M[]",
                        "[] a.M[]",
                        "[] string[]",
                        "[] a.M[][]",
                        "[] a.M[]",
                        format!("[] {MISSING_TYPE}").as_str(),
                        "[] a.Shape[]",
                        "item -> a.Shape.One",
                        "[] a.M?[]",
                        "[] a.M[]",
                        "[] a.M[]",
                    ]
                );
            },
        );
        t.case(
            "`CoalesceAtom.arm`: 右の受ける側の型は、左の、省略できる型の、中の型。左が、省略できる型でなければ、持たない",
            || {
                assert_eq!(
                    placed_run(DECLS, "m: M, n: N, so: Shape?, mlo: M[]?, bo: Box?, s: Shape", "void", "    val f = so ?? m;\n    take(so ?? n, none, []);\n    val l = mlo ?? [m];\n    val t = bo ?? { s: m, inner: m };\n    val u = s ?? m;\n    val v = so ?? s;\n    val w = so ?? none;\n    val x = [m] ?? ms;\n    val c = so ?? so ?? m;"),
                    [
                        "?? -> a.Shape.One",
                        "?? -> a.Shape.Two",
                        "[] a.Shape[]",
                        "[] a.M[]",
                        "field s -> a.Shape.One",
                        "[] a.M[]",
                        "?? -> a.Shape.One",
                    ]
                );
            },
        );
        t.case(
            "`MatchArm.arm`: 値の `match` のアームの本体（値、呼び出し、ブロックの最後の `return` の式）の受ける側の型は、その `match` を書いた位置の型。中の `match` にも、伝わる。`match` の式を書いた文、文の `match`、`none` の本体は、持たない",
            || {
                assert_eq!(
                    placed_run(DECLS, "m: M, n: N", "Shape", "    val q: Shape = match (m by K) { A => m; B => n; };\n    val r: Shape = match (m by K) { A => { nothing(m); return m; }; B => same(m); };\n    val r2: Shape = match (m by K) { A => { return same(m); }; B => n; };\n    val w: Shape? = match (m by K) { A => none; B => n; };\n    val z;\n    z = match (m by K) { A => m; B => m; };\n    val l: Shape;\n    l = match (m by K) { A => n; else => m; };\n    match (m by K) { A => take(m, none, []); B => nothing(m); };\n    return match (m by K) {\n      A => { return match (m by K) { A => m; else => n; }; };\n      B => { id: \"x\", n: 1 };\n    };"),
                    [
                        "A => -> a.Shape.One",
                        "B => -> a.Shape.Two",
                        "A => -> a.Shape.One",
                        "B => -> a.Shape.One",
                        "A => -> a.Shape.One",
                        "B => -> a.Shape.Two",
                        "B => -> a.Shape.Two",
                        "A => -> a.Shape.Two",
                        "B => -> a.Shape.One",
                        "arg s -> a.Shape.One",
                        "[] a.Shape[]",
                        "A => -> a.Shape.One",
                        "B => -> a.Shape.Two",
                        "B => -> a.Shape.Two",
                    ]
                );
            },
        );
        t.case(
            "受ける側の型: `return` は、例外の本体では、その形の model。`decorator fn` の本体では、持たない（`val` と、呼び出しの引数は、持つ。包む相手の呼び出しの引数は、持たない）",
            || {
                let got = ir(&format!("namespace a {{\n{DECLS}\n  exception Ex(m: M): Box {{\n    return {{ s: m }};\n  }}\n  decorator fn wrap(next: fn, m: M) {{\n    val a: Shape = m;\n    take(m, none, []);\n    next(m);\n    return m;\n  }}\n}}\n"));
                let exception = exceptions(&got, "a").into_iter().find(|decl| decl.name == "a.Ex");
                let body = exception.and_then(|decl| decl.body.clone()).expect("a body");
                assert_eq!(placings_in(&body.statements), ["field s -> a.Shape.One"]);
                let decorator = decorators(&got, "a").into_iter().find(|decl| decl.name == "a.wrap");
                let body = decorator.and_then(|decl| decl.body.clone()).expect("a body");
                assert_eq!(
                    placings_in(&body.statements),
                    ["val a -> a.Shape.One", "arg s -> a.Shape.One", "[] a.Shape[]"]
                );
            },
        );
    }

    fn analyzer_req68(&self, t: &mut Suite) {
        const DECLS: &str = "  model M { id: string; }\n  model N { id: string; n: int; }\n  model Box { s: Shape; }\n  scalar Id extends string;\n  union Shape { One: M; Two: N; }\n  classify K of M { A; B; C; }\n  exception Gone;\n  fn nothing(m: M): void;\n  fn same(m: M): M;\n  fn maybe(m: M): M?;\n  fn box(): Box;\n  fn pick(s: Shape): Shape;\n  fn bad(): Nope;\n  state rows: list<M>;\n  read fn first(): M? reads rows;\n  fn fail(): never throws Gone;";
        const PARAMS: &str = "m: M, n: N, mo: M?, k: M on K.B, id: Id, ms: M[], s: Shape, x: Nope";
        // `val` に入れた、値の `match` の、式の型。
        let vals = |body: &str| -> Vec<String> {
            let mut found = typed_run(DECLS, PARAMS, body);
            found.retain(|said| said.starts_with("val "));
            found
        };
        t.case(
            "リテラルかレコードの本体があれば、型を持つ本体からそろえた型の絞り込みを、外す（並びの中も。省略できる型の中は、外さない）。なければ、絞り込んだまま",
            || {
                assert_eq!({ let mut found = typed_run(DECLS, "m: M, k: M on K.B, ks: list<M on K.B>, ko: nullable<M on K.B>", "    val a = match (m by K) { A => k; else => { id: \"x\" }; };\n    val b = match (m by K) { A => k; else => k; };\n    val c = match (m by K) { A => ks; else => { id: \"x\" }; };\n    val d = match (m by K) { A => ko; else => { id: \"x\" }; };\n    val e = match (m by K) { A => k; else => \"x\"; };\n    val f = match (m by K) { A => k; B => none; C => { id: \"x\" }; };"); found.retain(|said| said.starts_with("val ")); found }, ["val a: a.M", "val b: (a.M on a.K[B])", "val c: a.M[]", "val d: (a.M on a.K[B])?", "val e: a.M", "val f: a.M?"]);
            },
        );
        t.case(
            "型を持つ本体がなければ、リテラルの核の型が、どれも等しいときだけ。レコードだけなら、持たない",
            || {
                assert_eq!(vals("    val a = match (m by K) { A => 1; else => \"x\"; };\n    val b = match (m by K) { A => 1; B => { id: \"x\" }; C => 2; };\n    val c = match (m by K) { A => { id: \"x\" }; else => none; };"), ["val a", "val b: int", "val c"]);
            },
        );
        t.case(
            "式の型: 型を持つ本体の型をそろえた型。絞り込みは、どれかが残りを含まなければ、外してそろえる。型を持つ本体がなければ、リテラルの核の型（どれも等しいとき）。`none` の本体があれば、省略できる型。決まらなければ、持たない",
            || {
                assert_eq!(
                    vals("    val a = match (m by K) { A => m; else => m; };\n    val b = match (m by K) { A => k; else => same(m); };\n    val c = match (m by K) { A => none; else => same(m); };\n    val d = match (m by K) { A => mo; B => none; C => same(m); };\n    val f = match (m by K) { A => \"a\"; else => \"b\"; };\n    val g = match (m by K) { A => 1; else => 2; };\n    val i = match (m by K) { A => id; else => \"x\"; };\n    val r = match (m by K) { A => \"a\"; else => none; };\n    val s2 = match (m by K) { A => k; B => k; C => k; };\n    val t = match (m by K) { A => 5s; else => 1s; };\n    val u = match (m by K) { A => same(m); else => n; };\n    val w = match (m by K) { A => 1; else => 1.5; };\n    val p = match (m by K) { A => ms; else => ms; };\n    val z = match (m by K) { A => none; else => none; };"),
                    [
                        "val a: a.M",
                        "val b: a.M",
                        "val c: a.M?",
                        "val d: a.M?",
                        "val f: string",
                        "val g: int",
                        "val i: a.Id",
                        "val r: string?",
                        "val s2: (a.M on a.K[B])",
                        "val t: duration",
                        "val u",
                        "val w",
                        "val p: a.M[]",
                        "val z",
                    ]
                );
            },
        );
        t.case(
            "数えない本体: `throw`、`never` の op の呼び出し、`never` のブロック（返らない `match` を返すもの、`throw` で終わるものも）、レコード。数える本体が残らなければ、持たない",
            || {
                assert_eq!(
                    vals("    val a = match (m by K) { A => throw Gone; B => fail(); C => same(m); };\n    val b = match (m by K) { A => { fail(); }; else => same(m); };\n    val c = match (m by K) { A => { id: \"x\" }; else => same(m); };\n    val d = match (m by K) { A => throw Gone; else => fail(); };\n    val e = match (m by K) { A => { id: \"x\" }; else => { id: \"y\" }; };\n    val f = match (m by K) { A => { return fail(); }; else => maybe(m); };\n    val g = match (m by K) { A => { return match (m by K) { A => throw Gone; else => fail(); }; }; else => same(m); };\n    val h = match (m by K) { A => { nothing(m); throw Gone; }; else => same(m); };"),
                    [
                        "val a: a.M",
                        "val b: a.M",
                        "val c: a.M",
                        "val d",
                        "val e",
                        "val f: a.M?",
                        "val g: a.M",
                        "val h: a.M",
                    ]
                );
            },
        );
        t.case(
            "決まらない本体か、値のない本体があれば、そろわない: 決まらない本体は、指す先のない呼び出し、代わりを含む型の値と呼び出し、型を持たない `match` を返すブロック。値のない本体は、`returns` を持たない op の呼び出し、効果の呼び出し、値を持たないブロック。read の呼び出しは、その `returns`。型の決まらない並びは、並びの本体で、型を持つ本体の型にそろえる",
            || {
                assert_eq!(
                    vals("    val a = match (m by K) { A => nothing(m); else => nothing(m); };\n    val b = match (m by K) { A => nothing(m); else => same(m); };\n    val c = match (m by K) { A => nope(m); else => same(m); };\n    val d = match (m by K) { A => x; else => same(m); };\n    val e = match (m by K) { A => { nothing(m); }; else => same(m); };\n    val f = match (m by K) { A => nope; else => same(m); };\n    val g = match (m by K) { A => rows.post(m); else => same(m); };\n    val h = match (m by K) { A => bad(); else => same(m); };\n    val q = match (m by K) { A => []; else => ms; };\n    val q2 = match (m by K) { A => [{ id: \"x\" }]; else => ms; };\n    val v = match (m by K) { A => { return match (m by K) { A => { id: \"x\" }; else => { id: \"y\" }; }; }; else => same(m); };\n    val r = match (m by K) { A => first(); else => first(); };"),
                    [
                        "val a", "val b", "val c", "val d", "val e", "val f", "val g", "val h", "val q: a.M[]", "val q2: a.M[]",
                        "val v", "val r: a.M?",
                    ]
                );
            },
        );
        t.case(
            "ブロックの本体: 最後の `return` の式を、値、呼び出しの本体と同じに数える。式が `match` なら、その式の型（省略できる型の中の絞り込みは、外さないので、そろわないことがある）。本体の値の型は、そのアームの中の型",
            || {
                assert_eq!(
                    vals("    val a = match (m by K) { A => { nothing(m); return same(m); }; else => maybe(m); };\n    val b = match (m by K) { A => { return \"a\"; }; else => \"b\"; };\n    val c = match (m by K) { A => { return none; }; else => same(m); };\n    val d = match (m by K) { A => { return { id: \"x\" }; }; else => same(m); };\n    val e = match (m by K) { A => { return match (m by K) { A => same(m); else => none; }; }; else => same(m); };\n    val f = match (m by K) { A => { return match (m by K) { A => m; else => none; }; }; else => same(m); };\n    val g = match (m by K) { A => { return [m]; }; else => ms; };\n    val h = match (m by K) { A => { val l = n; return l; }; else => n; };\n    val j = match (m by K) { B => m; else => k; };"),
                    [
                        "val a: a.M?",
                        "val b: string",
                        "val c: a.M?",
                        "val d: a.M",
                        "val e: a.M?",
                        "val f",
                        "val g: a.M[]",
                        "val h: a.N",
                        "val l: a.N",
                        "val j: (a.M on a.K[B])",
                    ]
                );
            },
        );
        t.case(
            "受ける側の型を持たない位置の、値の `match`: アームの本体の受ける側の型は、その式の型。レコードは、その model に当てはめ、union の式の型には、本体が入り、並びは、その並びの型になる。式の型を持たなければ、持たない。文の `match` のアームの本体は、受ける側の型を持たない",
            || {
                assert_eq!(
                    placed_run(DECLS, PARAMS, "void", "    val a = match (m by K) { A => { s: m }; else => box(); };\n    val b = match (m by K) { A => s; B => m; C => n; };\n    val c = match (m by K) { A => { val l = n; return l; }; else => s; };\n    val d = match (m by K) { A => { s: m }; else => { s: n }; };\n    val e;\n    e = match (m by K) { A => s; else => { return match (m by K) { A => m; else => { id: \"x\", n: 1 }; }; }; };\n    val f = match (m by K) { A => m; else => n; };\n    val g = match (m by K) { A => { return [m]; }; else => ms; };\n    val h = match (m by K) { A => none; else => s; };\n    match (m by K) { A => pick(s); else => same(m); };"),
                    [
                        "field s -> a.Shape.One",
                        "B => -> a.Shape.One",
                        "C => -> a.Shape.Two",
                        "A => -> a.Shape.Two",
                        "A => -> a.Shape.One",
                        "B,C => -> a.Shape.Two",
                        "[] a.M[]",
                    ]
                );
            },
        );
        t.case(
            "写し直し: アームの中で決めた、外の `val` の型は、決める文より前の値と、前に書いたアームの値には、見えない",
            || {
                assert_eq!(
                    vals("    val x;\n    val y = match (m by K) { A => { val z = x; x = n; return m; }; else => m; };\n    val x2;\n    val y2 = match (m by K) { A => { val z2 = x2; return m; }; B => { x2 = n; return m; }; C => m; };"),
                    ["val x: a.N", "val y: a.M", "val z", "val x2: a.N", "val y2: a.M", "val z2"]
                );
                assert_eq!(
                    placed_run(DECLS, PARAMS, "void", "    val xs;\n    val y = match (m by K) {\n      A => {\n        for (val each of ms) { xs collect { id: \"x\", n: 1 }; xs collect s; }\n        return m;\n      };\n      else => m;\n    };"),
                    [] as [&str; 0]
                );
            },
        );
    }

    fn analyzer_req69(&self, t: &mut Suite) {
        const A: &str = "  export model Tok { v: string; }\n  model Other { v: string; }\n  model In { token: Tok; name: string; }\n  model Wrap { in: In; opt: Tok?; }\n  model Loop { next: Loop?; t: Tok; }\n  model Arr { ts: Tok[]; o: Other; }\n  model Pair { left: In; right: In; }\n  model Outer { maybe: In?; }\n  union U { T: Tok; O: Other; }\n  classify K of Tok { Hot; Cold; }\n  state cur: single<Tok>;\n  state alt: nullable<Other>;\n  state lp: single<Loop>;\n  fn whole(l: Loop): void;\n  fn leaf(n: string, t: Tok): void;\n  fn deep(w: Wrap): void;\n  fn two(x: Tok, y: Tok?): void;\n  fn loop(l: Loop): void;\n  fn arr(r: Arr, o: Other?): void;\n  fn hot(t: Tok on K.Hot, ts: Tok[], u: U): void;\n  fn pair(p: Pair): void;\n  fn opt(o: Outer, i: In?): void;\n  fn mix(t: Tok, o: Other): void;\n  export fn pub(n: string, t: Tok): void;";
        // 名前空間 `a` に、`binds` と、op `run` の本体 `body` を書いたときの、`bind` が埋める位置。
        let run = |binds: &str, body: &str| {
            let content = format!("namespace a {{\n{A}\n{binds}\n  fn run(t: Tok, i: In, ts: Tok[]): void {{\n{body}\n  }}\n}}\n");
            bound_of(&ir(&content), "a", "a.run")
        };
        t.case(
            "当たる位置: 型が、state の要素の型か、その省略できる型の、引数。引数の順",
            || {
                assert_eq!(
                    run("  bind cur to a.*;", "    leaf(\"x\");\n    two();"),
                    ["t <- a.cur", "x <- a.cur, y <- a.cur"]
                );
            },
        );
        t.case(
            "model の引数は、フィールドを辿る: フィールドの順。省略できる model の中も。同じ model を、別のフィールドから、二度辿る。集めている途中の model と、位置になった model の中は、辿らない",
            || {
                assert_eq!(
                    run("  bind cur to a.*;\n  bind lp to a.*;", "    deep({ });\n    opt({ });\n    pair({ });\n    loop({ });\n    whole();"),
                    [
                        "w.in.token <- a.cur, w.opt <- a.cur",
                        "o.maybe.token <- a.cur, i.token <- a.cur",
                        "p.left.token <- a.cur, p.right.token <- a.cur",
                        "l.t <- a.cur",
                        "l.t <- a.cur, l <- a.lp",
                    ]
                );
            },
        );
        t.case(
            "辿らない型: 並びの中、絞り込んだ型、union、代わりを含む型（state の要素の型が、代わりでも、等しいとしない）",
            || {
                assert_eq!(
                    run("  bind cur to a.*;\n  bind alt to a.*;", "    arr({ ts: [] });\n    hot();"),
                    ["r.o <- a.alt, o <- a.alt", ""]
                );
                let got = ir("namespace a {\n  state cur: single<Nope>;\n  bind cur to a.*;\n  fn f(x: Gone, y: Nope, n: string): void;\n  fn run(): void {\n    f();\n  }\n}\n");
                assert_eq!(bound_of(&got, "a", "a.run"), [""]);
            },
        );
        t.case(
            "並び: `Program.binds` の順が、引数の順より先。呼び出しを書いた所（`val`、`match` のアーム、`for`、`try`、`disjoint` の中）によらない",
            || {
                assert_eq!(
                    run("  bind alt to a.*;\n  bind cur to a.*;", "    mix();\n    val x = pub(\"x\");\n    match (t by K) { Hot => leaf(\"x\"); Cold => { leaf(\"y\"); }; };\n    for (val each of ts) { leaf(\"x\"); }\n    try {\n      leaf(\"x\");\n    } catch (e) {\n      leaf(\"y\");\n    }\n    disjoint { leaf(\"x\"); leaf(\"y\"); }"),
                    [
                        "o <- a.alt, t <- a.cur",
                        "t <- a.cur",
                        "t <- a.cur",
                        "t <- a.cur",
                        "t <- a.cur",
                        "t <- a.cur",
                        "t <- a.cur",
                        "t <- a.cur",
                        "t <- a.cur",
                    ]
                );
            },
        );
        t.case(
            "明示した位置は、入らない: 位置の引数に、レコードでない値を書いたか、レコードの項目を、その位置まで書いた呼び出し。途中の項目に、レコードでない値を書いても、明示。同じ名前の項目が、いくつもあれば、先頭のもの",
            || {
                assert_eq!(
                    run("  bind cur to a.*;", "    leaf(\"x\", t);\n    deep({ in: { name: \"x\", token: t } });\n    deep({ in: i });\n    deep({ in: { name: \"x\" }, opt: t });\n    deep({ opt: none });\n    deep(nope);\n    two(t);\n    two(t, none);\n    loop({ next: { } });\n    loop({ t: { v: \"x\" } });\n    deep({ in: { name: \"x\" }, in: i });\n    two(t, t, t);"),
                    [
                        "",
                        "w.opt <- a.cur",
                        "w.opt <- a.cur",
                        "w.in.token <- a.cur",
                        "w.in.token <- a.cur",
                        "",
                        "y <- a.cur",
                        "",
                        "l.t <- a.cur",
                        "",
                        "w.in.token <- a.cur, w.opt <- a.cur",
                        "",
                    ]
                );
            },
        );
        t.case(
            "当たらない `bind`: `list` の state、指す先のない state",
            || {
                assert_eq!(
                    run(
                        "  state many: list<Tok>;\n  bind many to a.*;\n  bind nope to a.*;",
                        "    leaf(\"x\");"
                    ),
                    [""]
                );
            },
        );
        t.case(
            "`decorator fn` の本体の呼び出しを埋めるのは、その `decorator fn` を宣言した名前空間の `bind`",
            || {
                let wrapped = |others: &str| {
                    let content = format!("namespace a {{\n{A}\n  bind cur to a.*;\n}}\nnamespace b {{\n{others}\n  decorator fn wrap(next: fn) {{\n    a.pub(\"x\");\n    next();\n  }}\n}}\n");
                    let got = ir(&content);
                    let decorator = decorators(&got, "b").into_iter().find(|decl| decl.name == "b.wrap");
                    let body = decorator.and_then(|decl| decl.body.clone()).expect("a body");
                    bounds_in(&body.statements)
                };
                assert_eq!(wrapped(""), ["", ""]);
                assert_eq!(wrapped("  state mine: single<a.Tok>;\n  bind mine to a.*;"), ["t <- b.mine", ""]);
            },
        );
        t.case(
            "持たない呼び出し: read、効果、指す先のない呼び出し。例外と `decorator fn` の本体の中の、op の呼び出しは、持つ",
            || {
                let content = format!("namespace a {{\n{A}\n  bind cur to a.*;\n  read fn get(t: Tok): Tok? reads cur;\n  effect fn set(t: Tok): effects cur.put;\n  fn run(t: Tok): void {{\n    leaf(\"x\");\n    get();\n    set();\n    cur.put();\n    nope(\"x\");\n  }}\n  exception Ex(t: Tok): In {{\n    val x = pub(\"x\");\n    return {{ token: t, name: \"x\" }};\n  }}\n  decorator fn wrap(next: fn) {{\n    pub(\"x\");\n    next();\n  }}\n}}\n");
                let got = ir(&content);
                assert_eq!(bound_of(&got, "a", "a.run"), ["t <- a.cur", "", "", "", ""]);
                let exception = exceptions(&got, "a").into_iter().find(|decl| decl.name == "a.Ex");
                let body = exception.and_then(|decl| decl.body.clone()).expect("a body");
                assert_eq!(bounds_in(&body.statements), ["t <- a.cur"]);
                let decorator = decorators(&got, "a").into_iter().find(|decl| decl.name == "a.wrap");
                let body = decorator.and_then(|decl| decl.body.clone()).expect("a body");
                assert_eq!(bounds_in(&body.statements), ["t <- a.cur", ""]);
            },
        );
        t.case(
            "ファイルの直下: 直下に書いた `bind` は、直下の op の本体の呼び出しを、埋める",
            || {
                let content = format!("state cur: single<a.Tok>;\nbind cur to a.*;\nfn run(): void {{\n  a.pub(\"x\");\n}}\nnamespace a {{\n{A}\n}}\n");
                assert_eq!(bound_of(&ir(&content), "", "run"), ["t <- cur"]);
            },
        );
        t.case(
            "`bind` の名前空間と、対象: 呼ぶ側の名前空間に書いた `bind` だけが、埋める。相手の名前空間が、対象（`.*` は、その名前空間、`.**` は、その下も）の外か、別の名前空間の、`export` のない op には、当たらない。同じ位置は、先の `bind`",
            || {
                let content = format!("namespace a {{\n{A}\n  bind cur to a.*;\n  fn run(): void {{\n    b.far(\"x\");\n    b.hidden(\"x\");\n    b.sub.below(\"x\");\n    pub(\"x\");\n  }}\n}}\nnamespace b {{\n  state mine: single<a.Tok>;\n  bind mine to a.*;\n  bind mine to b.*;\n  export fn far(n: string, t: a.Tok): void;\n  fn hidden(n: string, t: a.Tok): void;\n  fn inner(): void {{\n    hidden(\"x\");\n    far(\"x\");\n    a.pub(\"x\");\n    a.leaf(\"x\");\n    b.sub.below(\"x\");\n    bb.near(\"x\");\n  }}\n}}\nnamespace b.sub {{\n  export fn below(n: string, t: a.Tok): void;\n}}\nnamespace bb {{\n  export fn near(n: string, t: a.Tok): void;\n}}\nnamespace c {{\n  export fn other(n: string, t: a.Tok): void;\n}}\nnamespace d {{\n  state own: single<a.Tok>;\n  state second: nullable<a.Tok>;\n  bind own to b.**;\n  bind second to c.*;\n  bind own to c.*;\n  bind own to b.**;\n  fn go(): void {{\n    b.far(\"x\");\n    b.sub.below(\"x\");\n    bb.near(\"x\");\n    c.other(\"x\");\n    a.pub(\"x\");\n  }}\n}}\n");
                let got = ir(&content);
                assert_eq!(bound_of(&got, "a", "a.run"), ["", "", "", "t <- a.cur"]);
                assert_eq!(
                    bound_of(&got, "b", "b.inner"),
                    ["t <- b.mine", "t <- b.mine", "t <- b.mine", "", "", ""]
                );
                assert_eq!(
                    bound_of(&got, "d", "d.go"),
                    ["t <- d.own", "t <- d.own", "", "t <- d.second", ""]
                );
            },
        );
    }

    fn analyzer_req70(&self, t: &mut Suite) {
        const A: &str = "  model M { id: string; }\n  model Box { id: string; m: M[]; }\n  state s1: list<M>;\n  state s2: nullable<M>;\n  state s3: single<M>;\n  state s4: nullable<M>;\n  state s5: nullable<M>;\n  state s6: list<M>;\n  classify Cur of s4 { Has: s4 as M; Not; }\n  classify K of M { A; B; }\n  classify Fail of any exception { Soft: any exception as Gone; Hard: any exception as else; }\n  read fn byId(id: string): M? reads s1;\n  implicit read fn anyRead(): M?;\n  effect fn add(m: M): effects s6.post;\n  exception Gone(m: M?);\n  decorator fn readsDeco(extra: any state): reads s5, extra;\n  decorator fn bodied(next: fn) { val x = s5; next(); needs(s4); }\n  decorator plain = bodied();\n  decorator named = plain();\n  decorator fn carry(): implicit calls byId, anyRead, leafReads;\n  fn leaf(): void;\n  fn leafReads(): void reads s2, byId, nope, anyRead;\n  fn needs(m: M?): void;\n  fn box(b: Box): void;";
        // 名前空間 `a` に、宣言 `decls` を書いたときの、op `name` の読む state。
        let reads = |decls: &str, name: &str| {
            let content = format!("namespace a {{\n{A}\n{decls}\n}}\n");
            let mut found = reads_of(&ir(&content), "a", name);
            assert_eq!(found.len(), 1, "one op {name}");
            found.remove(0)
        };
        t.case(
            "本体も `calls` も持たない op: 節の state（read の名前は、その read の state。state を持たない read、代わりの state を持つ read、指す先のない名前は、入らない）、運ばれた reads の state、運ばれた呼び出しの相手の読む state。同じ名前は、最初の一つ",
            || {
                assert_eq!(reads("", "a.leaf"), [] as [&str; 0]);
                assert_eq!(reads("", "a.leafReads"), ["a.s2", "a.s1"]);
                assert_eq!(reads("  read fn lost(id: string): M? reads nope;\n  fn viaLost(): void reads lost, s1;", "a.viaLost"), ["a.s1"]);
                assert_eq!(reads("  @readsDeco(s2) fn deco(): void reads s3;", "a.deco"), ["a.s3", "a.s5", "a.s2"]);
                assert_eq!(reads("  @carry @readsDeco(s1) fn c(): void;", "a.c"), ["a.s5", "a.s1", "a.s2"]);
            },
        );
        t.case(
            "`calls` を持つ op: `calls` の順に、相手の読む state。その後ろに、節と、運ばれた state",
            || {
                assert_eq!(
                    reads("  @readsDeco(s4) fn via(): void calls leaf, leafReads, byId, add, nope reads s3;", "a.via"),
                    ["a.s2", "a.s1", "a.s3", "a.s5", "a.s4"]
                );
            },
        );
        t.case(
            "値の読む state: `StateAtom` の state。レコードの項目、並びの要素、`??` の両側の中も。書いた順",
            || {
                assert_eq!(
                    reads("  fn atoms(m: M): void {\n    val a = s2.id;\n    val b = [s2, s4];\n    box({ id: \"x\", m: [s1] });\n    val d = s5 ?? s3;\n    val e = m;\n  }", "a.atoms"),
                    ["a.s2", "a.s4", "a.s1", "a.s5", "a.s3"]
                );
            },
        );
        t.case(
            "呼び出しの読む state: 引数の値、`bound` の state、相手の読む state の順。相手が op なら、その op の読む state、read なら、その `state`。効果と、指す先のない相手は、読まない",
            || {
                assert_eq!(
                    reads("  bind s3 to a.*;\n  fn takes(a: M?, b: M): void { val x = s6; }\n  fn callsOp(m: M): void {\n    takes(s2);\n    val r = byId(\"x\");\n    add(m);\n    s6.post(m);\n    nope(s4);\n    anyRead();\n  }", "a.callsOp"),
                    ["a.s2", "a.s3", "a.s6", "a.s1", "a.s4"]
                );
            },
        );
        t.case(
            "文の読む state: `for` の並び、`match` の対象の値、対象を書かない `match` の classify の state、`throw` の引数。中のブロック（`for`、`disjoint`、`try` と `catch`、アームの本体）も、書いた順",
            || {
                assert_eq!(
                    reads("  fn stmts(m: M): void {\n    for (val each of s1) { needs(s2); }\n    match (by Cur) { Has => leaf(); Not => leaf(); };\n    match (by K) { A => leaf(); B => leaf(); };\n    val v = match (m by K) { A => { val z = s5; return s6; }; B => s3; };\n  }", "a.stmts"),
                    ["a.s1", "a.s2", "a.s4", "a.s5", "a.s6", "a.s3"]
                );
                assert_eq!(
                    reads("  fn more(m: M): void {\n    match (s2 by nullable) { Some => throw Gone(s4); None => { needs(s6); throw Gone(s5); }; };\n    disjoint { needs(s3); leaf(); }\n    try {\n      needs(s1);\n    } catch (e by Fail) {\n      Soft => needs(s1);\n      Hard => { val q; q = s3; };\n    }\n  }", "a.more"),
                    ["a.s2", "a.s4", "a.s6", "a.s5", "a.s3", "a.s1"]
                );
                assert_eq!(
                    reads("  fn inner(m: M): void {\n    match (m by K) { A => needs(s2); B => leaf(); };\n    val q;\n    q = s3;\n    try {\n      needs(s1);\n    } catch (e by Fail) {\n      Soft => needs(s4);\n      Hard => needs(s5);\n    }\n  }", "a.inner"),
                    ["a.s2", "a.s3", "a.s1", "a.s4", "a.s5"]
                );
                assert_eq!(
                    reads("  fn last(ms: M[]): M[] {\n    val all;\n    for (val each of ms) { all collect s2; }\n    return s1;\n  }", "a.last"),
                    ["a.s2", "a.s1"]
                );
            },
        );
        t.case(
            "本体を持つ op: 本体の文、`decorators` の順に、本体を持つデコレータ（適用の運ぶ宣言が、`body` を持つもの）の本体の文、節、運ばれた state の順",
            || {
                assert_eq!(
                    reads("  @readsDeco(s6) @plain @carry fn wrapped(): void reads s2 {\n    val a = s3;\n  }", "a.wrapped"),
                    ["a.s3", "a.s5", "a.s4", "a.s2", "a.s6", "a.s1"]
                );
                assert_eq!(reads("  @named fn far(): void {\n    val a = s3;\n  }", "a.far"), ["a.s3"]);
                assert_eq!(reads("  decorator loop = loop();\n  @loop @nope fn odd(): void {\n    val a = s3;\n  }", "a.odd"), ["a.s3"]);
            },
        );
        t.case(
            "循環の op: 呼び出しの辺（本体、本体を持つデコレータの本体、`calls`）を辿って、自分に戻る op は、節と、運ばれた state だけ。循環の op を呼ぶ op は、その state を読む",
            || {
                let decls = "  fn rec1(): void reads s2 { rec2(); val a = s1; }\n  fn rec2(): void { rec1(); val b = s5; }\n  fn own(): void reads s3 { own(); val c = s1; }\n  decorator fn back(next: fn) { next(); deco(); }\n  @back @readsDeco(s6) fn deco(): void { val d = s1; }\n  fn c1(): void calls c2 reads s4;\n  fn c2(): void calls c1, leafReads;\n  fn outside(): void { rec1(); rec2(); val e = s6; }\n  fn tail(): void { val f = s1; rec1(); }";
                assert_eq!(reads(decls, "a.rec1"), ["a.s2"]);
                assert_eq!(reads(decls, "a.rec2"), [] as [&str; 0]);
                assert_eq!(reads(decls, "a.own"), ["a.s3"]);
                assert_eq!(reads(decls, "a.deco"), ["a.s5", "a.s6"]);
                assert_eq!(reads(decls, "a.c1"), ["a.s4"]);
                assert_eq!(reads(decls, "a.c2"), [] as [&str; 0]);
                assert_eq!(reads(decls, "a.outside"), ["a.s2", "a.s6"]);
                assert_eq!(reads(decls, "a.tail"), ["a.s1", "a.s2"]);
            },
        );
        t.case(
            "本体を持たない op も、本体を持つデコレータの本体の文を読む。`calls` の相手の後ろ、節の前。本体を持つ op は、`calls` の相手を読まない",
            || {
                let decls = "  decorator fn wrap(next: fn) { val x = s4; next(); }\n  @wrap fn bare(): void;\n  @wrap fn listed(): void calls leafReads reads s3;";
                assert_eq!(reads(decls, "a.bare"), ["a.s4"]);
                assert_eq!(reads("  fn both(): void calls leafReads { val a = s3; }", "a.both"), ["a.s3"]);
                assert_eq!(reads(decls, "a.listed"), ["a.s2", "a.s1", "a.s4", "a.s3"]);
            },
        );
        t.case(
            "本体を持つデコレータの本体の呼び出しの、`bind` が埋める位置の state も、付けた op が読む",
            || {
                let decls = "  bind s3 to a.*;\n  fn needs(m: M): void;\n  decorator fn filled(next: fn) { needs(); next(); }\n  @filled fn worn(): void;";
                assert_eq!(reads(decls, "a.worn"), ["a.s3"]);
            },
        );
        t.case(
            "運ばれた呼び出しも、呼び出しの辺。循環の op は、運ばれた呼び出しのうち、相手が循環の op のものを、読まない。循環でない op は、読む",
            || {
                let decls = "  decorator fn toSelf(): implicit calls me;\n  @toSelf fn me(): void reads s1;\n  decorator fn toB(): implicit calls b2, leafReads;\n  @toB fn a2(): void reads s3;\n  fn b2(): void reads s4 { a2(); val x = s5; }\n  decorator fn again(next: fn) { next(); bodiless(); }\n  @again fn bodiless(): void calls leafReads;";
                assert_eq!(reads(decls, "a.me"), ["a.s1"]);
                assert_eq!(reads(decls, "a.a2"), ["a.s3", "a.s2", "a.s1"]);
                assert_eq!(reads(decls, "a.b2"), ["a.s4"]);
                assert_eq!(reads(decls, "a.bodiless"), [] as [&str; 0]);
                assert_eq!(reads(&format!("{decls}\n  @toB fn outer(): void;"), "a.outer"), ["a.s4", "a.s2", "a.s1"]);
            },
        );
        t.case(
            "同じ名前の op の、後ろの宣言は、循環の op でない",
            || {
                let content = format!("namespace a {{\n{A}\n  fn twin(): void {{ twin(); val a = s1; }}\n  fn twin(): void {{ twin(); val b = s2; }}\n}}\n");
                assert_eq!(reads_of(&ir(&content), "a", "a.twin"), [vec![], vec!["a.s2"]]);
            },
        );
        t.case(
            "指す先のない classify の、対象を書かない `match` は、アームの本体だけを読む",
            || {
                assert_eq!(
                    reads(
                        "  fn lost(): void {\n    match (by Nope) { A => needs(s2); };\n  }",
                        "a.lost"
                    ),
                    ["a.s2"]
                );
            },
        );
        t.case(
            "同じ名前の op: 名前の指す先は、先頭の宣言。後ろの宣言の読む state は、その宣言の中身から",
            || {
                let content = format!("namespace a {{\n{A}\n  fn twin(): void {{ val a = s1; }}\n  fn twin(): void {{ val b = s2; }}\n  fn user(): void {{ twin(); }}\n}}\n");
                let got = ir(&content);
                assert_eq!(reads_of(&got, "a", "a.twin"), [["a.s1"], ["a.s2"]]);
                assert_eq!(reads_of(&got, "a", "a.user"), [["a.s1"]]);
            },
        );
    }

    fn analyzer_req71(&self, t: &mut Suite) {
        const A: &str = "  model M { id: string; }\n  state s1: list<M>;\n  state s2: list<M>;\n  exception X1;\n  exception X2;\n  exception X3;\n  exception X4;\n  exception X5;\n  classify K of M { A; B; }\n  classify Fail of any exception { Soft: any exception as X1; Hard: any exception as else; }\n  effect fn add(m: M): effects s1.post;\n  effect fn risky(m: M): throws X3 effects s2.post;\n  effect fn log(m: M): effects s2.post;\n  read fn first(): M? reads s1;\n  fn leafA(): void throws X1, X2;\n  fn leafB(): void throws X2;\n  fn mixed(m: M): void { leafA(); add(m); }\n  fn make(m: M): M throws X5;\n  classify Twice of any exception { P: any exception as X1; Q: any exception as X1; R: any exception as else; }";
        // 名前空間 `a` に、宣言 `decls` を書き、名前空間 `b` に、`others` を書いたときの、op `name` の例外と効果。
        let signed = |decls: &str, others: &str, name: &str| {
            let content =
                format!("namespace a {{\n{A}\n{decls}\n}}\nnamespace b {{\n{others}\n}}\n");
            let space = name.split('.').next().unwrap_or_default();
            let mut found = signed_of(&ir(&content), space, name);
            assert_eq!(found.len(), 1, "one op {name}");
            let (exceptions, effects, _) = found.remove(0);
            (exceptions.join(" "), effects.join(" "))
        };
        let own = |decls: &str, name: &str| signed(decls, "", name);
        let pair = |exceptions: &str, effects: &str| (exceptions.to_string(), effects.to_string());
        t.case(
            "本体を持たない op: `calls` の順に、相手の例外と効果。続けて、`throws` の節の例外と、`effects` の節の効果。同じものは、最初の一つ。代わりの名前は、入らない",
            || {
                assert_eq!(own("", "a.leafA"), pair("a.X1 a.X2", ""));
                assert_eq!(
                    own("  fn via(m: M): void throws X4, X1 effects log, add calls leafB, mixed, nope;", "a.via"),
                    pair("a.X2 a.X1 a.X4", "a.add a.log")
                );
                assert_eq!(own("  fn bad(): void throws Nope, X1 effects nope, log, X1.post;", "a.bad"), pair("a.X1", "a.log"));
            },
        );
        t.case(
            "本体の文: 書いた順に、呼び出しの相手の例外と効果。op は、その op の例外と効果。effect は、その効果と、効果の宣言の `throws`。read と、指す先のない相手は、なし。続けて、`throws` の節の例外",
            || {
                assert_eq!(
                    own("  fn wired(m: M): void throws X5, X2 {\n    val r = first();\n    risky(m);\n    leafA();\n    s2.post(m);\n    add(m);\n    nope();\n  }", "a.wired"),
                    pair("a.X3 a.X1 a.X2 a.X5", "a.risky a.s2.post a.add")
                );
            },
        );
        t.case(
            "`throw 例外` は、その例外。アームの本体も、ブロックの中の文も、書いた順",
            || {
                assert_eq!(
                    own("  fn arms(m: M): void {\n    match (m by K) { A => throw X4; B => { leafB(); throw X5; }; };\n    val v = match (m by K) { A => { add(m); return m; }; B => mixed(m); };\n    for (val each of s1) { disjoint { risky(each); log(each); } }\n  }", "a.arms"),
                    pair("a.X4 a.X2 a.X5 a.X1 a.X3", "a.add a.risky a.log")
                );
            },
        );
        t.case(
            "値を持つ文（`val`、代入、`collect`、`return`）の呼び出しと、ブロックのアームの、最後の値の呼び出しも、見る",
            || {
                assert_eq!(own("  fn held(m: M): void {\n    val x = make(m);\n  }", "a.held"), pair("a.X5", ""));
                assert_eq!(own("  fn put(m: M): void {\n    val q;\n    q = make(m);\n  }", "a.put"), pair("a.X5", ""));
                assert_eq!(own("  fn gathers(ms: M[]): M[] {\n    val all;\n    for (val each of ms) { all collect make(each); }\n    return all;\n  }", "a.gathers"), pair("a.X5", ""));
                assert_eq!(own("  fn back(m: M): M {\n    return make(m);\n  }", "a.back"), pair("a.X5", ""));
                assert_eq!(own("  fn last(m: M): void {\n    val v = match (m by K) { A => { return make(m); }; B => m; };\n  }", "a.last"), pair("a.X5", ""));
            },
        );
        t.case(
            "try のブロックの中の例外は、文の例外にならず、その try の受ける例外。効果は、残る。catch のブロックの例外は、文の例外",
            || {
                assert_eq!(own("  fn all(m: M): void {\n    try { leafA(); add(m); } catch (e) { risky(m); }\n  }", "a.all"), pair("a.X3", "a.add a.risky"));
            },
        );
        t.case(
            "`throw e` は、その try の受ける例外。`match (e by C)` のアームの中（ブロックの中も。囲むアームのうち、最も内側のもの）では、当たるケース（例外を持つ、先頭のケース。なければ、残りのケース）を、そのアームが受ける例外だけ。指す先のない classify では、なし",
            || {
                assert_eq!(own("  fn again(): void {\n    try { leafA(); } catch (e) { leafB(); throw e; }\n  }", "a.again"), pair("a.X2 a.X1", ""));
                assert_eq!(
                    own("  fn soft(): void throws X3 {\n    try { leafA(); } catch (e by Fail) { Soft => throw e; Hard => leafB(); }\n  }", "a.soft"),
                    pair("a.X1 a.X2 a.X3", "")
                );
                assert_eq!(
                    own("  fn twice(): void {\n    try { leafA(); } catch (e by Twice) { P => leafB(); Q => throw e; R => leafB(); }\n  }", "a.twice"),
                    pair("a.X2", "")
                );
                assert_eq!(
                    own("  fn unknown(): void throws X3 {\n    try { leafA(); } catch (e by Nope) { A => throw e; }\n  }", "a.unknown"),
                    pair("a.X3", "")
                );
                assert_eq!(
                    own("  fn narrow(): void {\n    try { leafA(); } catch (e by Fail) {\n      Hard => { match (e by Twice) { P => throw e; Q => leafB(); R => leafB(); }; };\n      Soft => leafB();\n    }\n  }", "a.narrow"),
                    pair("a.X1 a.X2", "")
                );
                assert_eq!(
                    own("  fn hard(): void throws X3 {\n    try { leafA(); } catch (e by Fail) { Soft => { throw X4; }; Hard => { throw e; }; }\n  }", "a.hard"),
                    pair("a.X4 a.X2 a.X3", "")
                );
            },
        );
        t.case(
            "中の try の catch のブロックは、外の try のブロックの中: その例外は、外の try の受ける例外。受けた例外の名前は、いちばん内側の、囲む catch",
            || {
                assert_eq!(
                    own("  fn nested(m: M): void {\n    try {\n      try { leafA(); } catch (e) { risky(m); throw e; }\n    } catch (f by Fail) {\n      Soft => throw f;\n      Hard => add(m);\n    }\n  }", "a.nested"),
                    pair("a.X1", "a.risky a.add")
                );
                assert_eq!(
                    own("  fn after(m: M): void {\n    try { leafA(); } catch (e) {\n      try { risky(m); } catch (e) { leafB(); }\n      throw e;\n    }\n  }", "a.after"),
                    pair("a.X2 a.X1", "a.risky")
                );
                assert_eq!(
                    own("  fn inner(m: M): void {\n    try { leafA(); } catch (e by Fail) {\n      Soft => leafB();\n      Hard => { try { risky(m); } catch (e by Fail) { Soft => throw e; Hard => leafB(); } };\n    }\n  }", "a.inner"),
                    pair("a.X2", "a.risky")
                );
                assert_eq!(
                    own("  fn shadow(m: M): void {\n    try { leafA(); } catch (e by Fail) {\n      Soft => leafB();\n      Hard => { try { risky(m); } catch (e) { throw e; } };\n    }\n  }", "a.shadow"),
                    pair("a.X2 a.X3", "a.risky")
                );
            },
        );
        t.case(
            "運ばれた効果は、その効果と、効果の宣言の `throws`。運ばれた呼び出しは、相手の例外と効果。節の後ろ",
            || {
                let decls = "  decorator fn carries(): effects risky implicit calls mixed;\n  @carries fn c(): void throws X5 effects log;";
                assert_eq!(own(decls, "a.c"), pair("a.X5 a.X3 a.X1 a.X2", "a.log a.risky a.add"));
            },
        );
        t.case(
            "本体を持たないデコレータの `catches`: 今の例外にある例外を、除く。`halts` は、除いたときだけ、その効果と、効果の宣言の `throws` を足す。足した例外も、後ろの節と、後ろの例外の対象",
            || {
                let decls = "  decorator fn swallow(): catches X1 ignores;\n  decorator fn mend(): catches X2, X5 recovers;\n  decorator fn stop(): catches X2 halts risky;\n  decorator fn chain(): catches X2 halts risky catches X3 ignores;\n  decorator fn again(): catches X2, X3 halts risky;\n  @chain fn ch(): void throws X2;\n  @again fn ag(): void throws X2, X3;\n  @swallow fn sw(): void { leafA(); }\n  @mend fn me(): void { leafA(); }\n  @stop fn st(): void { leafA(); }\n  @stop fn idle(): void throws X1;";
                assert_eq!(own(decls, "a.sw"), pair("a.X2", ""));
                assert_eq!(own(decls, "a.me"), pair("a.X1", ""));
                assert_eq!(own(decls, "a.st"), pair("a.X1 a.X3", "a.risky"));
                assert_eq!(own(decls, "a.idle"), pair("a.X1", ""));
                assert_eq!(own(decls, "a.ch"), pair("", "a.risky"));
                assert_eq!(own(decls, "a.ag"), pair("a.X3", "a.risky"));
            },
        );
        t.case(
            "デコレータは、後ろの適用から。`catches` の後ろに、`throws` の節の例外を足す",
            || {
                let decls = "  decorator fn swallow(): catches X1 ignores;\n  decorator fn adds(): throws X1;\n  decorator fn both(): throws X1 catches X1 ignores;\n  @swallow @adds fn inner(): void throws X2;\n  @adds @swallow fn outer(): void throws X2;\n  @both fn same(): void throws X1, X2;\n  @nope @swallow fn lost(): void throws X1, X2;";
                assert_eq!(own(decls, "a.inner"), pair("a.X2", ""));
                assert_eq!(own(decls, "a.outer"), pair("a.X2 a.X1", ""));
                assert_eq!(own(decls, "a.same"), pair("a.X2 a.X1", ""));
                assert_eq!(own(decls, "a.lost"), pair("a.X2", ""));
            },
        );
        t.case(
            "節の例外と、`halts` の名前の `$param:名前` は、適用の引数の値の名前",
            || {
                let decls = "  decorator fn turn(from: any exception, write: any effect, ...more: any exception):\n    throws more\n    catches from halts write;\n  @turn(X1, risky, X4, X5) fn p(): void throws X1, X2;\n  @turn(X3, add) fn q(): void throws X1;";
                assert_eq!(own(decls, "a.p"), pair("a.X2 a.X3 a.X4 a.X5", "a.risky"));
                assert_eq!(own(decls, "a.q"), pair("a.X1", ""));
            },
        );
        t.case(
            "`outer throws` の節の例外は、op の名前空間の外から見るときだけ、足す。`signature` は、op の名前空間から。op の中の相手は、その op の名前空間から見る",
            || {
                let decls = "  decorator fn gate(): outer throws X4;\n  decorator fn inside(next: fn): outer throws X5 { next(); }\n  @gate export fn open(): void throws X1;\n  @inside export fn held(): void throws X2;\n  export fn near(): void { open(); held(); }";
                let others = "  fn far(): void { a.open(); a.held(); }\n  fn listed(): void calls a.open;\n  fn through(): void { a.near(); }";
                assert_eq!(signed(decls, others, "a.open"), pair("a.X1", ""));
                assert_eq!(signed(decls, others, "a.near"), pair("a.X1 a.X2", ""));
                assert_eq!(signed(decls, others, "b.far"), pair("a.X1 a.X4 a.X2 a.X5", ""));
                assert_eq!(signed(decls, others, "b.listed"), pair("a.X1 a.X4", ""));
                assert_eq!(signed(decls, others, "b.through"), pair("a.X1 a.X2", ""));
            },
        );
        t.case(
            "本体を持つデコレータ: 例外と効果を、その本体の文の例外と効果に置き換える。包んだ関数の呼び出しは、置き換える前の例外と効果。続けて、`throws` の節の例外。`catches` は、見ない",
            || {
                let decls = "  decorator fn wrap(next: fn): throws X4 { leafB(); next(); }\n  decorator fn guard(next: fn) {\n    try { next(); } catch (e by Fail) { Soft => leafB(); Hard => throw e; }\n  }\n  decorator fn logs(next: fn, m: M) { next(); log(m); }\n  decorator fn keep(next: fn): catches X1 ignores { next(); }\n  decorator fn named(next: fn, x: any exception): throws x { next(); }\n  @logs(m) fn lg(m: M): void effects add;\n  @keep fn kp(): void throws X1;\n  @named(X5) fn nm(): void;\n  @wrap fn wr(m: M): void { leafA(); add(m); }\n  @guard fn g(): void throws X1, X3;\n  @guard @wrap fn gw(m: M): void throws X1 effects add;\n  @wrap fn bare(): void;";
                assert_eq!(own(decls, "a.wr"), pair("a.X2 a.X1 a.X4", "a.add"));
                assert_eq!(own(decls, "a.g"), pair("a.X2 a.X3", ""));
                assert_eq!(own(decls, "a.gw"), pair("a.X2 a.X4", "a.add"));
                assert_eq!(own(decls, "a.bare"), pair("a.X2 a.X4", ""));
                assert_eq!(own(decls, "a.lg"), pair("", "a.add a.log"));
                assert_eq!(own(decls, "a.kp"), pair("a.X1", ""));
                assert_eq!(own(decls, "a.nm"), pair("a.X5", ""));
            },
        );
        t.case(
            "デコレータの本体の中の相手も、付けた op の名前空間から見る",
            || {
                let decls = "  decorator fn gate(): outer throws X4;\n  @gate export fn open(): void throws X1;\n  export decorator fn opens(next: fn) { open(); next(); }\n  @opens fn here(): void;";
                let others = "  @a.opens fn there(): void;";
                assert_eq!(signed(decls, others, "a.here"), pair("a.X1", ""));
                assert_eq!(signed(decls, others, "b.there"), pair("a.X1 a.X4", ""));
            },
        );
        t.case(
            "循環の op: 中身と、本体を持つデコレータの置き換えを飛ばす（その `throws` の節は、足す）。運ばれた呼び出しのうち、相手が循環の op のものを、飛ばす",
            || {
                let decls = "  decorator fn back(next: fn): throws X4 { next(); selfy(); }\n  decorator fn swallow(): catches X1 ignores;\n  decorator fn toMe(): implicit calls me, leafB;\n  fn r1(m: M): void throws X1 effects log { r2(); leafB(); add(m); }\n  fn r2(): void { r1(); }\n  @swallow @back fn selfy(): void throws X1, X3;\n  @toMe fn me(): void throws X5;\n  fn uses(m: M): void { r1(m); }";
                assert_eq!(own(decls, "a.r1"), pair("a.X1", "a.log"));
                assert_eq!(own(decls, "a.r2"), pair("", ""));
                assert_eq!(own(decls, "a.selfy"), pair("a.X3 a.X4", ""));
                assert_eq!(own(decls, "a.me"), pair("a.X5 a.X2", ""));
                assert_eq!(own(decls, "a.uses"), pair("a.X1", "a.log"));
            },
        );
        t.case(
            "同じ名前の op: 名前の指す先は、先頭の宣言。後ろの宣言は、循環の op でなく、その宣言の中身から",
            || {
                let content = format!("namespace a {{\n{A}\n  fn twin(): void throws X1 {{ twin(); leafB(); }}\n  fn twin(): void throws X3 {{ twin(); leafB(); }}\n  fn user(): void {{ twin(); }}\n}}\n");
                let got = ir(&content);
                let exceptions = |name: &str| -> Vec<String> {
                    signed_of(&got, "a", name).into_iter().map(|(exceptions, ..)| exceptions.join(" ")).collect()
                };
                assert_eq!(exceptions("a.twin"), ["a.X1", "a.X1 a.X2 a.X3"]);
                assert_eq!(exceptions("a.user"), ["a.X1"]);
            },
        );
    }

    fn analyzer_req72(&self, t: &mut Suite) {
        const A: &str = "  model M { id: string; }\n  state s1: list<M>;\n  exception X1;\n  decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\n  effect fn add(m: M): effects s1.post;\n  read fn first(): M? reads s1;\n  fn leaf(m: M): M throws X1;\n  @tag fn tagged(): void;\n  fn reading(): void reads s1;\n  fn writing(): void effects add;";
        let pure = |decls: &str, name: &str| {
            let content = format!("namespace a {{\n{A}\n{decls}\n}}\n");
            let found = signed_of(&ir(&content), "a", name);
            found
                .into_iter()
                .map(|(_, _, pure)| pure)
                .collect::<Vec<bool>>()
        };
        t.case(
            "デコレータを持たず、読む state も、効果もない op は、純粋。例外は、問わない",
            || {
                assert_eq!(pure("", "a.leaf"), [true]);
                assert_eq!(pure("", "a.tagged"), [false]);
                assert_eq!(pure("", "a.reading"), [false]);
                assert_eq!(pure("", "a.writing"), [false]);
            },
        );
        t.case(
            "本体の中の呼び出し（中のブロックも）と、`calls` の op が、どれも純粋なら、純粋。指す先のない相手は、問わない",
            || {
                let decls = "  fn clean(m: M): M { nope(); return leaf(m); }\n  fn deep(m: M): void { for (val each of [m]) { clean(each); } }\n  fn dirty(m: M): void { for (val each of [m]) { tagged(); } }\n  fn listed(): void calls leaf, nope;\n  fn stained(): void calls leaf, tagged;\n  fn far(m: M): void { deep(m); }\n  fn farDirty(m: M): void { dirty(m); }";
                assert_eq!(pure(decls, "a.clean"), [true]);
                assert_eq!(pure(decls, "a.deep"), [true]);
                assert_eq!(pure(decls, "a.dirty"), [false]);
                assert_eq!(pure(decls, "a.listed"), [true]);
                assert_eq!(pure(decls, "a.stained"), [false]);
                assert_eq!(pure(decls, "a.far"), [true]);
                assert_eq!(pure(decls, "a.farDirty"), [false]);
            },
        );
        t.case(
            "循環の op は、呼ぶ op を、問わない（デコレータ、読む state、効果は、問う）。同じ名前の、後ろの宣言は、循環の op でない",
            || {
                let decls = "  fn p1(): void { p2(); tagged(); }\n  fn p2(): void { p1(); }\n  fn twin(): void { twin(); tagged(); }\n  fn twin(): void { twin(); tagged(); }\n  fn q(): void reads s1 { q(); }";
                assert_eq!(pure(decls, "a.p1"), [true]);
                assert_eq!(pure(decls, "a.p2"), [true]);
                assert_eq!(pure(decls, "a.twin"), [true, false]);
                assert_eq!(pure(decls, "a.q"), [false]);
            },
        );
    }

    fn analyzer_req73(&self, t: &mut Suite) {
        const A: &str = "  model M { id: string; }\n  state s1: list<M>;\n  state s2: list<M>;\n  exception X1;\n  exception X2;\n  exception X3;\n  exception X4;\n  exception X5;\n  classify K of M { A; B; }\n  classify Fail of any exception { Soft: any exception as X1; Hard: any exception as else; }\n  effect fn add(m: M): effects s1.post;\n  effect fn log(m: M): effects s2.post;\n  effect fn mark(): effects s2.post;\n  effect fn note(): throws X3 effects s2.post;\n  fn leafA(): void throws X1, X2;\n  fn leafB(): void throws X2;\n  fn halt(): never throws X4;\n  fn make(m: M): M throws X5;\n  fn both(): void { mark(); leafB(); }
  fn failThenAdd(m: M): void { leafB(); add(m); }
  fn maybe(m: M): void { match (m by K) { A => mark(); B => log(m); }; }";
        // 名前空間 `a` に、宣言 `decls` を書き、名前空間 `b` に、`others` を書いたときの、op `name` の `relations` と `successEffects`。
        let states = |decls: &str, others: &str, name: &str| {
            let content =
                format!("namespace a {{\n{A}\n{decls}\n}}\nnamespace b {{\n{others}\n}}\n");
            let space = name.split('.').next().unwrap_or_default();
            let mut found = states_of(&ir(&content), space, name);
            assert_eq!(found.len(), 1, "one op {name}");
            found.remove(0)
        };
        let pair = |relations: &str, success: &str| (relations.to_string(), success.to_string());
        t.case(
            "本体を持たない op: `calls` の相手の例外と効果の組と、その効果の成功の状態は、`unknown`。`throws` の節で足した例外と、`effects` の節で足した効果は、節の状態（`prevents` だけなら `prevented`、`keeps` だけなら `kept`、ほかは `unknown`）。足した効果の成功の状態は、`kept`。本体から出た例外は、`throws` の節に書いても、本体の文の状態のまま",
            || {
                let decls = "  fn decl(): void throws X1 prevents effects throws X2 keeps effects throws X4 effects mark, note;\n  fn mixedly(): void throws X1 keeps effects prevents effects throws X2 keeps effects throws X2 prevents effects throws X4 keeps effects throws X4, X5 keeps effects effects mark;\n  fn via(): void throws X5 prevents effects effects note calls both;\n  fn written(m: M): void throws X2 prevents effects { add(m); leafB(); }";
                let others = "";
                assert_eq!(states(decls, others, "a.decl"), pair("a.X1/a.mark=prevented a.X1/a.note=prevented a.X2/a.mark=kept a.X2/a.note=kept a.X4/a.mark=unknown a.X4/a.note=unknown", "a.mark=kept a.note=kept"), "a.decl");
                assert_eq!(states(decls, others, "a.mixedly"), pair("a.X1/a.mark=unknown a.X2/a.mark=unknown a.X4/a.mark=kept a.X5/a.mark=kept", "a.mark=kept"), "a.mixedly");
                assert_eq!(states(decls, others, "a.via"), pair("a.X2/a.mark=unknown a.X2/a.note=unknown a.X5/a.mark=prevented a.X5/a.note=prevented", "a.mark=unknown a.note=kept"), "a.via");
                assert_eq!(states(decls, others, "a.written"), pair("a.X2/a.add=kept", "a.add=kept"), "a.written");
            },
        );
        t.case(
            "本体の文: 書いた順に辿る。例外の出どころは、そのときの状態。同じ例外の出どころが、いくつもあれば、合流。成功の状態は、終わりまで進んだときの状態",
            || {
                let decls = "  fn seq(m: M): void { leafA(); add(m); leafB(); log(m); }";
                let others = "";
                assert_eq!(states(decls, others, "a.seq"), pair("a.X1/a.add=prevented a.X1/a.log=prevented a.X2/a.add=unknown a.X2/a.log=prevented", "a.add=kept a.log=kept"), "a.seq");
            },
        );
        t.case(
            "相手の状態: effect は、成功の状態が `kept`、効果の投げる例外との組が `prevented`。op は、その op の状態を、今の状態に続ける。相手の効果でない効果は、今の状態のまま",
            || {
                let decls = "  fn seq(m: M): void { leafA(); add(m); leafB(); log(m); }\n  fn eff(m: M): void { add(m); note(); s2.post(m); leafB(); }\n  fn outerly(m: M): void { log(m); both(); seq(m); }\n  fn mixes(m: M): void { match (m by K) { A => add(m); B => mark(); }; failThenAdd(m); }\n  fn stays(m: M): void { mark(); maybe(m); leafB(); }";
                let others = "";
                assert_eq!(states(decls, others, "a.eff"), pair("a.X3/a.add=kept a.X3/a.note=prevented a.X3/a.s2.post=prevented a.X2/a.add=kept a.X2/a.note=kept a.X2/a.s2.post=kept", "a.add=kept a.note=kept a.s2.post=kept"), "a.eff");
                assert_eq!(states(decls, others, "a.outerly"), pair("a.X2/a.log=kept a.X2/a.mark=kept a.X2/a.add=unknown a.X1/a.log=kept a.X1/a.mark=kept a.X1/a.add=prevented", "a.log=kept a.mark=kept a.add=kept"), "a.outerly");
                assert_eq!(states(decls, others, "a.mixes"), pair("a.X2/a.add=unknown a.X2/a.mark=unknown", "a.add=kept a.mark=unknown"), "a.mixes");
                assert_eq!(states(decls, others, "a.stays"), pair("a.X2/a.mark=kept a.X2/a.log=unknown", "a.mark=kept a.log=unknown"), "a.stays");
            },
        );
        t.case(
            "`throw 例外` は、今の状態で、その例外の出どころになり、進まない。`match` は、アームごとに、今の状態から辿り、進んだアームの状態を、合流。値を持つ文と、ブロックのアームの、最後の値も、辿る",
            || {
                let decls = "  fn arms(m: M): void { match (m by K) { A => add(m); B => throw X4; }; log(m); leafB(); }\n  fn joined(m: M): void { match (m by K) { A => add(m); B => { mark(); log(m); }; }; leafB(); }\n  fn valued(m: M): void {\n    val v = match (m by K) { A => { mark(); return make(m); }; B => m; };\n  }\n  fn held(m: M): void {\n    mark();\n    val x = make(m);\n  }\n  fn put(m: M): void {\n    mark();\n    val q;\n    q = make(m);\n  }\n  fn gathers(ms: M[]): M[] {\n    val all;\n    for (val each of ms) { mark(); all collect make(each); }\n    return all;\n  }\n  fn back(m: M): M {\n    mark();\n    return make(m);\n  }";
                let others = "";
                assert_eq!(states(decls, others, "a.arms"), pair("a.X4/a.add=prevented a.X4/a.log=prevented a.X2/a.add=kept a.X2/a.log=kept", "a.add=kept a.log=kept"), "a.arms");
                assert_eq!(states(decls, others, "a.joined"), pair("a.X2/a.add=unknown a.X2/a.mark=unknown a.X2/a.log=unknown", "a.add=unknown a.mark=unknown a.log=unknown"), "a.joined");
                assert_eq!(states(decls, others, "a.valued"), pair("a.X5/a.mark=kept", "a.mark=unknown"), "a.valued");
                assert_eq!(states(decls, others, "a.held"), pair("a.X5/a.mark=kept", "a.mark=kept"), "a.held");
                assert_eq!(states(decls, others, "a.put"), pair("a.X5/a.mark=kept", "a.mark=kept"), "a.put");
                assert_eq!(states(decls, others, "a.gathers"), pair("a.X5/a.mark=kept", "a.mark=unknown"), "a.gathers");
                assert_eq!(states(decls, others, "a.back"), pair("a.X5/a.mark=kept", "a.mark=kept"), "a.back");
            },
        );
        t.case(
            "進まない本体の、成功の状態は、`prevented`。進むアームのない `match` と、`returns` が `never` の op の呼び出しは、進まない。その後ろに書いた例外の組は、`unknown`",
            || {
                let decls = "  fn always(m: M): void { add(m); match (m by K) { A => throw X4; B => throw X5; }; log(m); }\n  fn dead(m: M): void { add(m); halt(); leafB(); }\n  fn spins(ms: M[]): void { mark(); for (val each of ms) { add(each); halt(); } leafB(); }";
                let others = "";
                assert_eq!(states(decls, others, "a.always"), pair("a.X4/a.add=kept a.X4/a.log=prevented a.X5/a.add=kept a.X5/a.log=prevented", "a.add=prevented a.log=prevented"), "a.always");
                assert_eq!(states(decls, others, "a.dead"), pair("a.X4/a.add=kept a.X2/a.add=unknown", "a.add=prevented"), "a.dead");
                assert_eq!(states(decls, others, "a.spins"), pair("a.X4/a.mark=kept a.X4/a.add=kept a.X2/a.mark=kept a.X2/a.add=prevented", "a.mark=kept a.add=prevented"), "a.spins");
            },
        );
        t.case(
            "`for` の回の初めの状態は、`for` の前の状態と、`body` を進んだ状態の、合流。`for` の後ろも、その状態。`disjoint` は、書いた順",
            || {
                let decls = "  fn early(ms: M[]): void { for (val each of ms) { leafB(); add(each); } }\n  fn late(ms: M[], m: M): void { for (val each of ms) { add(each); leafB(); } val w = make(m); }\n  fn kept(ms: M[]): void { mark(); for (val each of ms) { mark(); leafB(); } }\n  fn apart(m: M): void { disjoint { add(m); leafB(); } }";
                let others = "";
                assert_eq!(states(decls, others, "a.early"), pair("a.X2/a.add=unknown", "a.add=unknown"), "a.early");
                assert_eq!(states(decls, others, "a.late"), pair("a.X2/a.add=kept a.X5/a.add=unknown", "a.add=unknown"), "a.late");
                assert_eq!(states(decls, others, "a.kept"), pair("a.X2/a.mark=kept", "a.mark=kept"), "a.kept");
                assert_eq!(states(decls, others, "a.apart"), pair("a.X2/a.add=kept", "a.add=kept"), "a.apart");
            },
        );
        t.case(
            "try: `body` の中の出どころは、その try の受ける例外の出どころ。受ける例外ごとに、その出どころの状態の合流から、`catch.body` を辿る。先へ進む状態は、`body` を進んだ状態と、`catch.body` を進んだ状態の、合流。受ける例外がなければ、`catch.body` を辿らない。代わりの名前の例外は、出どころにならない",
            || {
                let decls = "  fn tried(m: M): void { try { add(m); leafA(); log(m); } catch (e) { leafB(); } }\n  fn again(m: M): void { try { leafA(); add(m); leafB(); } catch (e) { throw e; } }\n  fn quiet(m: M): void { try { mark(); } catch (e) { add(m); leafB(); } }\n  fn ends(m: M): void { try { add(m); halt(); } catch (e) { throw e; } mark(); }\n  fn lost(m: M): void { try { match (m by K) { A => throw Nope; B => add(m); }; } catch (e) { leafB(); } }";
                let others = "";
                assert_eq!(states(decls, others, "a.tried"), pair("a.X2/a.add=kept a.X2/a.log=prevented", "a.add=kept a.log=unknown"), "a.tried");
                assert_eq!(states(decls, others, "a.again"), pair("a.X1/a.add=prevented a.X2/a.add=unknown", "a.add=kept"), "a.again");
                assert_eq!(states(decls, others, "a.quiet"), pair("a.X2/a.mark=unknown a.X2/a.add=unknown", "a.mark=kept a.add=prevented"), "a.quiet");
                assert_eq!(states(decls, others, "a.ends"), pair("a.X4/a.add=kept a.X4/a.mark=prevented", "a.add=prevented a.mark=prevented"), "a.ends");
                assert_eq!(states(decls, others, "a.lost"), pair("a.X2/a.add=unknown", "a.add=kept"), "a.lost");
            },
        );
        t.case(
            "`catch.body` の中の、受けた例外を対象にする `match` は、その例外の当たるケースを持つアームだけを、辿る。受けた例外の名前は、いちばん内側の、囲む catch",
            || {
                let decls = "  fn only(m: M): void { try { leafB(); } catch (e by Fail) { Soft => add(m); Hard => throw e; } }\n  fn nested(m: M): void {\n    try {\n      try { leafA(); } catch (e) { add(m); throw e; }\n    } catch (f by Fail) {\n      Soft => throw f;\n      Hard => log(m);\n    }\n  }\n  fn shadow(): void {\n    try { leafA(); } catch (e) {\n      try { note(); } catch (e) { throw e; }\n    }\n  }\n  fn shadowed(m: M): void {\n    try { leafA(); } catch (e) {\n      try { note(); } catch (e by Fail) { Soft => add(m); Hard => throw e; }\n    }\n  }";
                let others = "";
                assert_eq!(states(decls, others, "a.only"), pair("a.X2/a.add=prevented", "a.add=prevented"), "a.only");
                assert_eq!(states(decls, others, "a.nested"), pair("a.X1/a.add=kept a.X1/a.log=prevented", "a.add=unknown a.log=unknown"), "a.nested");
                assert_eq!(states(decls, others, "a.shadow"), pair("a.X3/a.note=prevented", "a.note=unknown"), "a.shadow");
                assert_eq!(states(decls, others, "a.shadowed"), pair("a.X3/a.note=prevented a.X3/a.add=prevented", "a.note=unknown a.add=prevented"), "a.shadowed");
            },
        );
        t.case(
            "運ばれた効果: 足した効果は、節の状態と、成功の `kept`。前からある効果は、節の状態と違う組と、`kept` でない成功の状態が、`unknown`。続けて、効果の投げる例外: 自分の効果との組は、`prevented`（前からあり、`prevented` でなければ、`unknown`）、ほかの効果との組は、`unknown`",
            || {
                let decls = "  decorator fn carries(): effects note;\n  @carries fn fresh(): void throws X5 prevents effects effects mark;\n  @carries fn had(): void throws X5 prevents effects { note(); leafB(); }\n  @carries fn gone(): void { note(); halt(); }\n  @carries fn same(): void throws X3 prevents effects;\n  @carries fn clash(): void throws X2 prevents effects { note(); leafB(); }";
                let others = "";
                assert_eq!(states(decls, others, "a.fresh"), pair("a.X5/a.mark=prevented a.X5/a.note=prevented a.X3/a.mark=unknown a.X3/a.note=prevented", "a.mark=kept a.note=kept"), "a.fresh");
                assert_eq!(states(decls, others, "a.had"), pair("a.X3/a.note=unknown a.X2/a.note=unknown a.X5/a.note=prevented", "a.note=kept"), "a.had");
                assert_eq!(states(decls, others, "a.gone"), pair("a.X3/a.note=unknown a.X4/a.note=unknown", "a.note=unknown"), "a.gone");
                assert_eq!(states(decls, others, "a.same"), pair("a.X3/a.note=prevented", "a.note=kept"), "a.same");
                assert_eq!(states(decls, others, "a.clash"), pair("a.X3/a.note=unknown a.X2/a.note=unknown", "a.note=kept"), "a.clash");
            },
        );
        t.case(
            "運ばれた呼び出し: 相手の例外と、今の効果の組、相手の効果と、今の例外の組、相手の効果の成功の状態は、`unknown`",
            || {
                let decls = "  decorator fn calling(): implicit calls both;\n  @calling fn cc(): void { note(); }\n  @calling fn thrown(m: M): void { add(m); leafB(); }\n  @calling fn caused(m: M): void { mark(); val x = make(m); }";
                let others = "";
                assert_eq!(states(decls, others, "a.cc"), pair("a.X3/a.note=prevented a.X3/a.mark=unknown a.X2/a.note=unknown a.X2/a.mark=unknown", "a.note=kept a.mark=unknown"), "a.cc");
                assert_eq!(states(decls, others, "a.thrown"), pair("a.X2/a.add=unknown a.X2/a.mark=unknown", "a.add=kept a.mark=unknown"), "a.thrown");
                assert_eq!(states(decls, others, "a.caused"), pair("a.X5/a.mark=unknown a.X2/a.mark=unknown", "a.mark=unknown"), "a.caused");
            },
        );
        t.case(
            "本体を持つデコレータ: 状態を、その本体の文の状態に置き換える。包んだ関数の呼び出しの状態は、置き換える前の状態。`throws` の節の例外のうち、ここで足したものだけが、節の状態",
            || {
                let decls = "  decorator fn before(next: fn) { mark(); next(); }\n  decorator fn after(next: fn) { next(); mark(); }\n  decorator fn guard(next: fn): throws X5 prevents effects { next(); }\n  @before fn b(): void { leafB(); }\n  @after fn c(m: M): void { add(m); leafB(); }\n  @guard fn g(m: M): void { add(m); leafB(); }\n  @guard fn own(): void throws X5 keeps effects effects mark;\n  decorator fn split(next: fn): throws X4 prevents effects throws X5 keeps effects { next(); }\n  @split fn s(m: M): void { add(m); }";
                let others = "";
                assert_eq!(states(decls, others, "a.b"), pair("a.X2/a.mark=kept", "a.mark=kept"), "a.b");
                assert_eq!(states(decls, others, "a.c"), pair("a.X2/a.add=kept a.X2/a.mark=prevented", "a.add=kept a.mark=kept"), "a.c");
                assert_eq!(states(decls, others, "a.g"), pair("a.X2/a.add=kept a.X5/a.add=prevented", "a.add=kept"), "a.g");
                assert_eq!(states(decls, others, "a.own"), pair("a.X5/a.mark=kept", "a.mark=kept"), "a.own");
                assert_eq!(states(decls, others, "a.s"), pair("a.X4/a.add=prevented a.X5/a.add=kept", "a.add=kept"), "a.s");
            },
        );
        t.case(
            "本体を持たないデコレータの `catches`: `recovers` と `ignores` は、除く例外との組が `kept` でない効果の、成功の状態を、`unknown`。`halts` は、足した効果の組と、成功の状態が、`prevented`。続けて、効果の投げる例外（効果を、ここで足さなければ、どの効果も、ほかの効果）",
            || {
                let decls = "  decorator fn recover(): catches X2 recovers;\n  decorator fn ignore(): catches X2 ignores;\n  decorator fn halting(): catches X2 halts note;\n  @recover fn r(m: M): void { add(m); leafB(); log(m); }\n  @ignore fn i(m: M): void { add(m); leafB(); log(m); }\n  @halting fn h(m: M): void { add(m); leafB(); }\n  @halting fn h2(): void { note(); leafB(); }\n  @halting fn h3(m: M): void throws X1 { add(m); leafB(); }\n  @halting fn h4(m: M): void { leafB(); add(m); }\n  @recover fn ru(m: M): void { leafB(); add(m); leafB(); }";
                let others = "";
                assert_eq!(states(decls, others, "a.r"), pair("", "a.add=kept a.log=unknown"), "a.r");
                assert_eq!(states(decls, others, "a.i"), pair("", "a.add=kept a.log=unknown"), "a.i");
                assert_eq!(states(decls, others, "a.h"), pair("a.X3/a.add=unknown a.X3/a.note=prevented", "a.add=kept a.note=prevented"), "a.h");
                assert_eq!(states(decls, others, "a.h2"), pair("a.X3/a.note=unknown", "a.note=kept"), "a.h2");
                assert_eq!(states(decls, others, "a.h3"), pair("a.X1/a.add=unknown a.X1/a.note=prevented a.X3/a.add=unknown a.X3/a.note=prevented", "a.add=kept a.note=prevented"), "a.h3");
                assert_eq!(states(decls, others, "a.h4"), pair("a.X3/a.add=unknown a.X3/a.note=prevented", "a.add=kept a.note=prevented"), "a.h4");
                assert_eq!(states(decls, others, "a.ru"), pair("", "a.add=unknown"), "a.ru");
            },
        );
        t.case(
            "節を足す（本体を持たないデコレータの `throws` と、外から見るときの `outer throws`）: 節の例外と、今の効果の組を、その節一つの、節の状態にする。前からある例外は、状態が違えば、`unknown`。`$param:名前` は、適用の引数の値の名前",
            || {
                let decls = "  decorator fn limited(): throws X5 prevents effects;\n  decorator fn twice(): throws X5 prevents effects throws X5 keeps effects;\n  decorator fn turn(x: any exception): throws x keeps effects;\n  decorator fn parted(): throws X4 prevents effects throws X5 keeps effects;\n  @parted fn pt(m: M): void { add(m); }\n  decorator fn gate(): outer throws X4 prevents effects;\n  decorator fn inside(next: fn): outer throws X4 keeps effects { next(); }\n  @limited fn l(m: M): void { add(m); leafB(); }\n  @limited fn differs(m: M): void throws X5 keeps effects { add(m); }\n  @limited fn agrees(m: M): void throws X5 prevents effects { add(m); }\n  @twice fn t(m: M): void { add(m); }\n  @turn(X1) fn p(m: M): void { add(m); }\n  @gate export fn open(): void { mark(); leafB(); }\n  @inside export fn held(): void { mark(); leafB(); }\n  fn near(): void { open(); held(); }";
                let others = "  fn far(): void { a.open(); }\n  fn farther(): void { a.held(); }";
                assert_eq!(states(decls, others, "a.l"), pair("a.X2/a.add=kept a.X5/a.add=prevented", "a.add=kept"), "a.l");
                assert_eq!(states(decls, others, "a.differs"), pair("a.X5/a.add=unknown", "a.add=kept"), "a.differs");
                assert_eq!(states(decls, others, "a.agrees"), pair("a.X5/a.add=prevented", "a.add=kept"), "a.agrees");
                assert_eq!(states(decls, others, "a.t"), pair("a.X5/a.add=unknown", "a.add=kept"), "a.t");
                assert_eq!(states(decls, others, "a.p"), pair("a.X1/a.add=kept", "a.add=kept"), "a.p");
                assert_eq!(states(decls, others, "a.pt"), pair("a.X4/a.add=prevented a.X5/a.add=kept", "a.add=kept"), "a.pt");
                assert_eq!(states(decls, others, "a.open"), pair("a.X2/a.mark=kept", "a.mark=kept"), "a.open");
                assert_eq!(states(decls, others, "a.near"), pair("a.X2/a.mark=kept", "a.mark=kept"), "a.near");
                assert_eq!(states(decls, others, "b.far"), pair("a.X2/a.mark=kept a.X4/a.mark=prevented", "a.mark=kept"), "b.far");
                assert_eq!(states(decls, others, "b.farther"), pair("a.X2/a.mark=kept a.X4/a.mark=kept", "a.mark=kept"), "b.farther");
            },
        );
        t.case(
            "循環の op: 中身と、本体を持つデコレータの置き換えを飛ばす。節の状態と、デコレータの `throws` の節の状態は、決まる。運ばれた呼び出しのうち、相手が循環の op のものを、飛ばす",
            || {
                let decls = "  decorator fn guard(next: fn): throws X5 prevents effects { next(); mark(); }\n  @guard fn ping(): void throws X1 keeps effects effects note calls pong;\n  fn pong(): void { ping(); }\n  decorator fn toMe(): implicit calls me, both;\n  @toMe fn me(): void throws X5 keeps effects effects note;";
                let others = "";
                assert_eq!(states(decls, others, "a.ping"), pair("a.X1/a.note=kept a.X5/a.note=prevented", "a.note=kept"), "a.ping");
                assert_eq!(states(decls, others, "a.me"), pair("a.X5/a.note=kept a.X5/a.mark=unknown a.X2/a.note=unknown a.X2/a.mark=unknown", "a.note=kept a.mark=unknown"), "a.me");
            },
        );
        t.case(
            "同じ名前の op: 後ろの宣言は、その宣言の中身から",
            || {
                let content = format!("namespace a {{\n{A}\n  fn twin(m: M): void {{ add(m); leafB(); }}\n  fn twin(m: M): void {{ leafB(); add(m); }}\n}}\n");
                let pairs = [pair("a.X2/a.add=kept", "a.add=kept"), pair("a.X2/a.add=prevented", "a.add=kept")];
                assert_eq!(states_of(&ir(&content), "a", "a.twin"), pairs);
            },
        );
    }

    fn analyzer_req77(&self, t: &mut Suite) {
        t.case(
            "`unknown` を書けない位置は TYPE_REQ20（位置は、型の式の最初の字句）: `ambient` でない scalar の元、型の式一つの classify の対象、union のアームの型。`?` と `nullable`、`single` の付いたものも。並びと、その場で書いた model の中と、ほかの位置は、診断にしない。`ambient` の scalar の元と、名前だけでない元は TYPE_REQ9。対象を二つ以上書いた classify は、見ない",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; x: unknown; y: unknown?; }\n  scalar R1 extends unknown;\n  scalar R2 extends string;\n  ambient scalar R3 extends unknown;\n  scalar R5 extends unknown?;\n  classify C1 of unknown { A; B; }\n  classify C2 of unknown? { A; B; }\n  classify C3 of nullable<unknown> { A; B; }\n  classify C4 of single<unknown> { A; B; }\n  classify C5 of unknown[] { A; B; }\n  classify C6 of unknown, s { A; B; }\n  union U1 { T: string; O: unknown; P: unknown?; }\n  union U2 { T: string; O: unknown[]; P: { x: unknown; }; }\n  state s: nullable<unknown>;\n  exception E(x: unknown);\n  fn f(x: unknown): unknown;\n}\nnamespace b {\n  union V { T: string; O: unknown; }\n}\n"), marks(&[("TYPE_REQ9", "unknown"), ("TYPE_REQ9", "unknown"), ("TYPE_REQ20", "unknown"), ("TYPE_REQ20", "unknown"), ("TYPE_REQ20", "unknown"), ("TYPE_REQ20", "nullable"), ("TYPE_REQ20", "single"), ("TYPE_REQ20", "unknown"), ("TYPE_REQ20", "unknown"), ("TYPE_REQ20", "unknown"), ("CLS_REQ3", "unknown")]));
            },
        );
    }

    fn analyzer_req78(&self, t: &mut Suite) {
        t.case(
            "ambient の型を書けない位置は TYPE_REQ24（位置は、型の式の最初の字句）: model のフィールド、`override`、インデックスの値、その場で書いた model のフィールド、state、union のアーム、例外の引数、型の式一つの classify の対象。`?`、`[]`、`list`、`on` の中も。op の引数と戻り値、ambient の値、デコレータの引数、op を対象にした classify、代わりを含む型、同じ名前の、前の宣言が `ambient` の scalar でない名前は、診断にしない",
            || {
                assert_eq!(marked("namespace a {\n  ambient scalar Tree;\n  ambient scalar Leaf extends Tree;\n  scalar S extends string;\n  model M { id: string; t: Tree; o: Tree?; l: list<Tree?>; s: S; n: Nope; }\n  model I { [k: string]: Leaf; }\n  model D extends M { override t: Leaf; }\n  model C { c: Tree on KT.A; }\n  classify KT of Tree { A; B; }\n  classify KL of Tree[] { A; B; }\n  fn g(): Tree;\n  classify KG of g { A; B; }\n  state s1: list<Tree>;\n  state s2: Tree?;\n  state s3: list<M>;\n  union U { A: Tree; B: { t: Tree[]; }; C: M; }\n  exception E(t: Tree, m: M);\n  fn h(t: Tree, ts: Tree[]): Tree?;\n  ambient root: Tree;\n  decorator fn d(t: Tree);\n  scalar Dup extends string;\n  ambient scalar Dup;\n  model X { d: Dup; }\n  model Dup2 { id: string; }\n  ambient scalar Dup2;\n  model Y { d: Dup2; }\n}\n"), marks(&[("RES_REQ6", "Dup"), ("RES_REQ6", "Dup2"), ("RES_REQ1", "Nope"), ("TYPE_REQ24", "Tree"), ("TYPE_REQ24", "Tree"), ("TYPE_REQ24", "list"), ("TYPE_REQ24", "Leaf"), ("TYPE_REQ24", "Leaf"), ("TYPE_REQ24", "Tree"), ("TYPE_REQ24", "Tree"), ("TYPE_REQ24", "Tree"), ("TYPE_REQ24", "list"), ("TYPE_REQ24", "Tree"), ("TYPE_REQ24", "Tree"), ("TYPE_REQ24", "Tree"), ("TYPE_REQ24", "Tree")]));
            },
        );
    }

    fn analyzer_req79(&self, t: &mut Suite) {
        t.case(
            "辿れない要素は RES_REQ3（位置は、辿れない最初の要素。値一つにつき、一つ）: model にないフィールド、model でない型（核の型、並び、scalar、union、インデックスの model、`unknown`、ambient の型）の先。省略できる model と、絞り込んだ型は、中の model から辿る。state と ambient の値、型を決めた `val` も",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; sub: N; opt: N?; subs: N[]; bad: Nope; }\n  model N { n: int; }\n  model Idx { [k: string]: N; }\n  scalar Email extends string;\n  ambient scalar Tree;\n  union U { One: M; Two: N; }\n  classify K of M { A; B; }\n  classify W of U { IsM: U as M; IsN: U as N; }\n  exception Lost(m: M);\n  exception Gone(m: M);\n  exception Odd(m: N);\n  exception Away(m: M);\n  classify Why of any exception { L: any exception as Lost | Gone; O: any exception as Away | Odd; Rest: any exception as else; }\n  state rows: list<M>;\n  state cur: nullable<M>;\n  ambient root: M;\n  fn one(m: M): M;\n  fn bad(): Nope;\n  fn raw(): unknown;\n  fn tree(): Tree;\n  fn take(x: unknown): void;\n  fn takeO(x: unknown?): void;\n  fn three(a: unknown, s: string, b: unknown): void;\n  fn run(m: M, mo: M?, ms: M[], e: Email, u: U, i: Idx, ka: M on K.A): void {\n    take(m.sub.n);\n    takeO(mo.sub.n);\n    takeO(m.opt.n);\n    take(m.zz);\n    take(m.sub.zz);\n    take(m.id.zz);\n    take(m.zz.yy);\n    take(mo.zz);\n    take(ms.id);\n    take(e.zz);\n    take(u.id);\n    take(i.k);\n    take(ka.zz);\n    take(m.subs.n);\n    take(m.opt.zz);\n    takeO(cur.id);\n    take(cur.zz);\n    take(rows.zz);\n    take(a.rows.zz);\n    take(root.sub.n);\n    take(root.sub.zz);\n    val w = one(m);\n    take(w.zz);\n    val r = raw();\n    take(r.name);\n    val t = tree();\n    take(t.id);\n  }\n}\n"), marks(&[("RES_REQ1", "Nope"), ("RES_REQ1", "Nope"), ("RES_REQ3", "zz"), ("RES_REQ3", "zz"), ("RES_REQ3", "zz"), ("RES_REQ3", "zz"), ("RES_REQ3", "zz"), ("RES_REQ3", "id"), ("RES_REQ3", "zz"), ("RES_REQ3", "id"), ("RES_REQ3", "k"), ("RES_REQ3", "zz"), ("RES_REQ3", "n"), ("RES_REQ3", "zz"), ("RES_REQ3", "zz"), ("RES_REQ3", "zz"), ("RES_REQ3", "zz"), ("RES_REQ3", "zz"), ("RES_REQ3", "zz"), ("RES_REQ3", "name"), ("RES_REQ3", "id")]));
            },
        );
        t.case(
            "どの位置の値も見る: レコードの項目、並びの要素、`??` の左と右、`val`、`for` の `of`、`match` の対象、`return`。アームの中は、絞り込んだ型から辿る。受けた例外は、形の型から辿る。辿れない要素の診断は、その値を中に持つ値と式の診断の前（`match` の対象も）。`for` の変数と、対象より長い要素の絞り込みも。診断にしない: 型を持たない名前、代わりを含む型の先。受けた例外の、型の決まらない値は、`WIRE_REQ16`",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; sub: N; opt: N?; subs: N[]; bad: Nope; }\n  model N { n: int; }\n  model Idx { [k: string]: N; }\n  scalar Email extends string;\n  ambient scalar Tree;\n  union U { One: M; Two: N; }\n  classify K of M { A; B; }\n  classify W of U { IsM: U as M; IsN: U as N; }\n  exception Lost(m: M);\n  exception Gone(m: M);\n  exception Odd(m: N);\n  exception Away(m: M);\n  classify Why of any exception { L: any exception as Lost | Gone; O: any exception as Away | Odd; Rest: any exception as else; }\n  state rows: list<M>;\n  state cur: nullable<M>;\n  ambient root: M;\n  fn one(m: M): M;\n  fn bad(): Nope;\n  fn raw(): unknown;\n  fn tree(): Tree;\n  fn take(x: unknown): void;\n  fn takeO(x: unknown?): void;\n  fn three(a: unknown, s: string, b: unknown): void;\n  fn run(m: M, u: U, x: Nope): int {\n    take({ a: m.zz });\n    take([m.zz]);\n    take(m.zz ?? m.yy);\n    val y = m.zz;\n    for (val q of m.zz) {\n      take(q);\n    }\n    match (m.zz by K) {\n      A => none;\n      B => none;\n    };\n    match (u by W) {\n      IsM => take(u.id);\n      IsN => take(u.id);\n    };\n    take(x.zz);\n    take(m.bad.zz);\n    val v = bad();\n    take(v.zz);\n    take(y.zz);\n    try {\n      take(m);\n    } catch (ex by Why) {\n      L => take(ex.m.zz);\n      O => take(ex.m.zz);\n      Rest => take(ex.m.zz);\n    }\n    try {\n      take(m);\n    } catch (ex) {\n      match (ex by Why) {\n        L => take(ex.nope.zz);\n        O => none;\n        Rest => none;\n      };\n      take(ex.m.zz);\n    }\n    three(m.zz, 1, m.yy);\n    val k = match (m.zz by K) { A => 1; B => \"s\"; };\n    match (m.opt by nullable) {\n      Some => take(m.opt.zz);\n      None => take(m.opt.zz);\n    };\n    for (val each of m.subs) {\n      take(each.zz);\n    }\n    return m.zz;\n  }\n}\n"), marks(&[("RES_REQ1", "Nope"), ("RES_REQ1", "Nope"), ("RES_REQ1", "Nope"), ("RES_REQ3", "zz"), ("TYPE_REQ4", "{ a: m.zz }"), ("RES_REQ3", "zz"), ("TYPE_REQ4", "[m.zz]"), ("RES_REQ3", "zz"), ("RES_REQ3", "yy"), ("RES_REQ3", "zz"), ("RES_REQ3", "zz"), ("RES_REQ3", "zz"), ("RES_REQ3", "id"), ("RES_REQ3", "zz"), ("WIRE_REQ16", "ex.m.zz"), ("WIRE_REQ16", "ex.m.zz"), ("WIRE_REQ16", "ex.nope.zz"), ("WIRE_REQ16", "ex.m.zz"), ("RES_REQ3", "zz"), ("TYPE_REQ4", "1"), ("RES_REQ3", "yy"), ("RES_REQ3", "zz"), ("TYPE_REQ8", "match (m.zz by K) { A => 1; B => \"s\"; }"), ("RES_REQ3", "zz"), ("RES_REQ3", "zz"), ("RES_REQ3", "zz"), ("RES_REQ3", "zz")]));
            },
        );
    }

    fn analyzer_req80(&self, t: &mut Suite) {
        t.case(
            "`as` を書かなければ、`row` を持たない。`as else` は、`classify` と `to` を持たない。`as C.K` の `classify` は、`C` の指す classify（別の名前空間、名前空間から書いた名前、状態の分類、例外の分類も）で、`to` は、最後の要素（ケースでなくても）。classify を指さない `C`（ない名前、名前空間、model、先頭でない同じ名前の classify、頭に誤りのある classify）は、代わり",
            || {
                let got = ir("namespace a {\n  model Order { id: string; }\n  state orders: list<Order>;\n  state draft: nullable<Order>;\n  classify Stage of Order { Draft; Accepted; }\n  classify Fill of orders { Some; None; }\n  exception Failed;\n  classify Why of any exception { Soft: any exception as Failed; Rest: any exception as else; }\n  classify Twice of Order { A; }\n  model Twice { id: string; }\n  model First { id: string; }\n  classify First of Order { A; }\n  effect fn plain(order: Order): effects orders.put;\n  effect fn other(order: Order): effects orders.put as else;\n  effect fn into(order: Order): effects orders.post as Stage.Accepted;\n  effect fn far(order: Order): effects draft.post as b.Kind.Fresh;\n  effect fn full(order: Order): effects orders.delete as a.Stage.Draft;\n  effect fn stray(order: Order): effects orders.put as Stage.Nope;\n  effect fn filled(order: Order): effects orders.put as Fill.Some;\n  effect fn raised(order: Order): effects orders.put as Why.Soft;\n  effect fn lost(order: Order): effects orders.put as Nope.X;\n  effect fn shaped(order: Order): effects orders.put as Order.X;\n  effect fn twice(order: Order): effects orders.put as Twice.A;\n  effect fn first(order: Order): effects orders.put as First.A;\n  effect fn space(order: Order): effects orders.put as a.X;\n  classify Broken Order { A; }\n  effect fn broken(order: Order): effects orders.put as Broken.A;\n}\nnamespace b {\n  classify Kind of a.Order { Fresh; Old; }\n}\n");
                assert_eq!(
                    rows(&got, "a"),
                    [
                        ("a.plain", None),
                        ("a.other", Some(row("order", None))),
                        ("a.into", Some(row("order", Some(("a.Stage", "Accepted"))))),
                        ("a.far", Some(row("order", Some(("b.Kind", "Fresh"))))),
                        ("a.full", Some(row("order", Some(("a.Stage", "Draft"))))),
                        ("a.stray", Some(row("order", Some(("a.Stage", "Nope"))))),
                        ("a.filled", Some(row("order", Some(("a.Fill", "Some"))))),
                        ("a.raised", Some(row("order", Some(("a.Why", "Soft"))))),
                        ("a.lost", Some(row("order", Some(("$missing:classify", "X"))))),
                        ("a.shaped", Some(row("order", Some(("$missing:classify", "X"))))),
                        ("a.twice", Some(row("order", Some(("a.Twice", "A"))))),
                        ("a.first", Some(row("order", Some(("$missing:classify", "A"))))),
                        ("a.space", Some(row("order", Some(("$missing:classify", "X"))))),
                        ("a.broken", Some(row("order", Some(("$missing:classify", "A"))))),
                    ]
                );
            },
        );
        t.case(
            "`param` は、型が、state の `element` か、それを絞り込んだ型の、ただ一つの引数（model でない `element`、`single` の state、絞り込んだ型の `element`、先頭の同じ名前の state も）。そういう引数が、ないか、二つ以上なら、代わり: 並び、省略できる型、別の型、代わりの型の引数（`element` も、代わりの型のときも）、別のケースに絞り込んだ型の引数は、数えない。state が、代わりのときも",
            || {
                let got = ir("namespace a {\n  model Order { id: string; }\n  model Job { id: string; }\n  state orders: list<Order>;\n  state one: single<Order>;\n  state tags: list<string>;\n  state both: list<Order>;\n  state both: list<Job>;\n  classify Stage of Order { Draft; Accepted; }\n  classify Life of Order? { Open: Order? as Order; Absent: Order? as none; }\n  effect fn narrowed(reason: string, order: Order on Stage.Draft | Stage.Accepted): effects orders.put as Stage.Accepted;\n  effect fn alive(order: Order on Life.Open): effects orders.put as else;\n  effect fn zero(id: string): effects orders.put as else;\n  effect fn two(before: Order, after: Order on Stage.Draft): effects orders.put as else;\n  effect fn many(changed: Order[]): effects orders.put as else;\n  effect fn maybe(order: Order?): effects orders.put as else;\n  effect fn wrong(job: Job): effects orders.put as else;\n  effect fn text(n: int, tag: string): effects tags.put as else;\n  effect fn lone(order: Order): effects one.put as else;\n  effect fn nowhere(order: Order): effects nope.put as else;\n  effect fn untyped(order: Nope): effects orders.put as else;\n  effect fn leading(job: Job, order: Order): effects both.put as else;\n  state bad: list<Nope>;\n  effect fn unknown2(x: Nope): effects bad.put as else;\n  effect fn unknown3(x: Nope on Stage.Draft): effects bad.put as else;\n  state drafts: list<Order on Stage.Draft>;\n  effect fn kept(order: Order, draft: Order on Stage.Draft): effects drafts.put as else;\n  effect fn off(order: Order on Stage.Accepted): effects drafts.put as else;\n}\n");
                let params: Vec<(&str, String)> = rows(&got, "a")
                    .into_iter()
                    .map(|(name, row)| (name, row.expect("row").param))
                    .collect();
                assert_eq!(
                    params,
                    [
                        ("a.narrowed", "order"),
                        ("a.alive", "order"),
                        ("a.zero", "$missing:param"),
                        ("a.two", "$missing:param"),
                        ("a.many", "$missing:param"),
                        ("a.maybe", "$missing:param"),
                        ("a.wrong", "$missing:param"),
                        ("a.text", "tag"),
                        ("a.lone", "order"),
                        ("a.nowhere", "$missing:param"),
                        ("a.untyped", "$missing:param"),
                        ("a.leading", "order"),
                        ("a.unknown2", "$missing:param"),
                        ("a.unknown3", "$missing:param"),
                        ("a.kept", "draft"),
                        ("a.off", "$missing:param"),
                    ]
                    .map(|(name, param)| (name, param.to_string()))
                );
            },
        );
    }

    fn analyzer_req81(&self, t: &mut Suite) {
        t.case(
            "値の位置の名前: 宣言の部分を持たない名前は RES_REQ1（名前の全体）。別の名前空間の state は RES_REQ5、ambient の値は RES_REQ10（宣言の部分）。辿れない要素は RES_REQ3。リテラルの型でないアームは RES_REQ9。ほかは RES_REQ4（名前の全体）。同じ名前空間の state と ambient、リテラルの型のアーム、見えている名前は、診断にしない。レコードの、名前だけの項目も見る。診断は、その名前を中に持つ値の診断の前",
            || {
                assert_eq!(marked("state shared: list<string>;\nnamespace b {\n  ambient label: string;\n  state far: list<string>;\n  model FarM { id: string; }\n}\nnamespace a {\n  model M { id: string; }\n  union Pet { D: M; Count: 1; }\n  exception E;\n  state s: list<string>;\n  ambient here: string;\n  classify K of M { A; B; }\n  fn take(x: unknown): void;\n  read fn rd(): string? reads s;\n  fn run(m: M, o: M?): void {\n    take(nope);\n    take(nope.x);\n    take(b.nope);\n    take(b);\n    take(M);\n    take(b.FarM);\n    take(take);\n    take(rd);\n    take(E);\n    take(K);\n    take(Pet);\n    take(K.A);\n    take(K.Zed);\n    take(K.A.x);\n    take(M.id);\n    take(E.x.y);\n    take(Pet.D);\n    take(Pet.Count);\n    take(Pet.Zed);\n    take(Pet.Count.x);\n    take(b.label);\n    take(b.far);\n    take(b.far.zz);\n    take(shared);\n    take(here);\n    take(s);\n    take(a.s);\n    take({ nope });\n    take(o ?? nope);\n    take(m);\n  }\n}\n"), marks(&[("RES_REQ1", "nope"), ("RES_REQ1", "nope.x"), ("RES_REQ1", "b.nope"), ("RES_REQ1", "b"), ("RES_REQ4", "M"), ("RES_REQ4", "b.FarM"), ("RES_REQ4", "take"), ("RES_REQ4", "rd"), ("RES_REQ4", "E"), ("RES_REQ4", "K"), ("RES_REQ4", "Pet"), ("RES_REQ4", "K.A"), ("RES_REQ3", "Zed"), ("RES_REQ3", "x"), ("RES_REQ3", "id"), ("RES_REQ3", "x"), ("RES_REQ9", "Pet.D"), ("RES_REQ3", "Zed"), ("RES_REQ3", "x"), ("RES_REQ10", "b.label"), ("RES_REQ5", "b.far"), ("RES_REQ5", "b.far"), ("RES_REQ3", "zz"), ("RES_REQ5", "shared"), ("RES_REQ1", "nope"), ("TYPE_REQ4", "{ nope }"), ("RES_REQ1", "nope")]));
            },
        );
        t.case(
            "呼び出しの名前: 見えている名前で始まるものは、辿れない要素が RES_REQ3、辿れた値が RES_REQ4（型を持たないか、代わりを含む型は、診断にしない）。宣言の部分を持たない名前は RES_REQ1。辿れない要素は RES_REQ3。`implicit` の op、read、効果と、呼べない宣言は RES_REQ4。別の名前空間の state の操作は RES_REQ5。op、read、効果、同じ名前空間の state の操作は、診断にしない",
            || {
                assert_eq!(marked("namespace b {\n  export fn pub(): string;\n  state far: list<string>;\n}\nnamespace a {\n  model M { id: string; n: N; bad: Nope; }\n  model N { v: int; }\n  union Pet { D: M; Count: 1; }\n  exception E;\n  state s: list<string>;\n  classify K of M { A; B; }\n  fn take(x: unknown): void;\n  implicit fn note(text: string);\n  implicit read fn pick(): M[];\n  implicit effect fn put(row: M);\n  read fn rd(): string? reads s;\n  effect fn ef(x: string): effects s.post;\n  fn run(m: M, x: Nope, rows: M[]): void {\n    nope(m);\n    b.nope();\n    m(m);\n    m.id(m);\n    m.zz(m);\n    m.n.zz(m);\n    rows.post(m);\n    x(m);\n    x.y(m);\n    m.bad.zz(m);\n    M(m);\n    s(m);\n    E(m);\n    K(m);\n    K.A();\n    Pet.D();\n    Pet.Count();\n    take.x(m);\n    b.pub.x();\n    s.zap(\"x\");\n    s.post.x(\"a\");\n    note(\"t\");\n    put(m);\n    pick();\n    b.far.post(\"x\");\n    take(m);\n    b.pub();\n    rd();\n    ef(\"x\");\n    s.post(\"x\");\n    a.s.delete();\n  }\n}\n"), marks(&[("RES_REQ1", "Nope"), ("RES_REQ1", "Nope"), ("RES_REQ1", "nope"), ("RES_REQ1", "b.nope"), ("RES_REQ4", "m"), ("RES_REQ4", "m.id"), ("RES_REQ3", "zz"), ("RES_REQ3", "zz"), ("RES_REQ3", "post"), ("RES_REQ4", "M"), ("RES_REQ4", "s"), ("RES_REQ4", "E"), ("RES_REQ4", "K"), ("RES_REQ4", "K.A"), ("RES_REQ4", "Pet.D"), ("RES_REQ4", "Pet.Count"), ("RES_REQ3", "x"), ("RES_REQ3", "x"), ("RES_REQ3", "zap"), ("RES_REQ3", "x"), ("RES_REQ4", "note"), ("RES_REQ4", "put"), ("RES_REQ4", "pick"), ("RES_REQ5", "b.far.post")]));
            },
        );
        t.case(
            "`throw` の名前と、`by` の後ろの名前: 宣言を指さなければ RES_REQ1（`catch` の名前でない、見えている名前も）。例外でない宣言の `throw` と、classify でない宣言の `by` は RES_REQ4。別の名前空間の状態の分類は RES_REQ5。`catch` の名前の `throw`、`list`、`nullable`、別の名前空間の値の分類は、診断にしない",
            || {
                assert_eq!(marked("namespace b {\n  exception FarE;\n  state far: list<string>;\n  classify FarS of far { Idle; Busy; }\n  model FarM { id: string; }\n  classify FarK of FarM { A; B; }\n}\nnamespace a {\n  model M { id: string; }\n  exception E;\n  union Names { E; }\n  state s: list<string>;\n  classify K of M { A; B; }\n  classify S of s { Idle; Busy; }\n  classify Why of any exception { L: any exception as E; Rest: any exception as else; }\n  fn take(x: unknown): void;\n  fn run(m: M, o: M?, f: b.FarM): void {\n    match (m by K) { A => throw Nope; B => throw M; };\n    match (m by K) { A => throw b.FarE; B => throw Names; };\n    match (m by K) { A => throw m; B => throw E; };\n    match (by b.FarS) { Idle => none; Busy => none; };\n    match (by S) { Idle => none; Busy => none; };\n    match (f by b.FarK) { A => none; B => none; };\n    match (m by Nope) { A => none; };\n    match (m by b.Nope) { A => none; };\n    match (m by M) { A => none; };\n    match (o by nullable) { Some => none; None => none; };\n    try { take(m); } catch (ex by Nope) { A => none; }\n    try { take(m); } catch (ex by E) { A => none; }\n    try { take(m); } catch (ex by Why) { L => throw ex; Rest => none; }\n    try { take(m); } catch (ex) { throw ex; }\n  }\n}\n"), marks(&[("RES_REQ1", "Nope"), ("RES_REQ4", "M"), ("RES_REQ4", "Names"), ("RES_REQ1", "m"), ("RES_REQ5", "b.FarS"), ("RES_REQ1", "Nope"), ("RES_REQ1", "b.Nope"), ("RES_REQ4", "M"), ("RES_REQ1", "Nope"), ("RES_REQ4", "E")]));
            },
        );
        t.case(
            "`decorator fn` の、包む相手を受ける引数の名前で始まる名前は、値の位置でも、呼び出しの名前でも、この表の診断にしない（値の位置の名前は、ANALYZER_REQ91 の DEC_REQ15）。ほかの名前は、`decorator fn` の本体でも、診断にする",
            || {
                assert_eq!(
                    marked("namespace a {\n  fn note(label: unknown): void;\n  decorator fn wrap(next: fn) {\n    note(next);\n    note(next.label);\n    next.run();\n    note(nope);\n    gone();\n    next();\n  }\n}\n"),
                    marks(&[("DEC_REQ15", "next"), ("DEC_REQ15", "next"), ("RES_REQ1", "nope"), ("RES_REQ1", "gone")])
                );
            },
        );
        t.case(
            "語彙のファイルの本体の名前も、診断にする",
            || {
                assert_with(
                    &[],
                    &[(
                        HTTP,
                        "namespace http {\n  fn run(): void {\n    gone();\n  }\n}\n",
                    )],
                    &[in_file(spans(MISSING, 3, 5, 4), HTTP)],
                );
            },
        );
        t.case(
            "`by` の後ろの `list` と `nullable` は、宣言がなくても、診断にしない",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  fn run(ms: M[], o: M?): void {\n    match (ms by list) {\n      Empty => none;\n      else => none;\n    };\n    match (o by nullable) {\n      Some => none;\n      else => none;\n    };\n  }\n}\n"),
                    marks(&[])
                );
            },
        );
        t.case(
            "`throw` の名前と、`by` の後ろの名前も、名前空間の名前でも、宣言の名前でもある所を通れば、診断にしない",
            || {
                assert_eq!(
                    marked("namespace b {\n  export model pub { id: string; }\n}\nnamespace b.pub {\n  export exception Lost;\n  export classify K of string { A; B; }\n}\nnamespace a {\n  fn run(s: string): void {\n    match (s by b.pub.K) {\n      A => throw b.pub.Lost;\n      else => none;\n    };\n  }\n}\n"),
                    marks(&[])
                );
            },
        );
        t.case(
            "修飾した名前の、最初の要素は、名前空間の名前として読む: 同じ名前の model の先を辿る RES_REQ3 に、ならない",
            || {
                assert_eq!(
                    marked("namespace c {\n  export fn go(): string;\n}\nnamespace a {\n  model c { id: string; }\n  fn take(x: unknown): void;\n  fn run(): void {\n    c.go();\n    take(c.go);\n  }\n}\n"),
                    marks(&[("RES_REQ4", "c.go")])
                );
            },
        );
        t.case(
            "先頭の要素が、名前空間の名前でも、宣言の名前でもある名前は、名前空間の名前から読む。名前空間の名前でも、宣言の名前でもある所を通る名前は、診断にしない",
            || {
                assert_eq!(
                    marked("namespace b {\n  export fn pub(): string;\n}\nnamespace b.pub {\n  fn deep(): string;\n}\nnamespace a {\n  model b { id: string; }\n  fn take(x: unknown): void;\n  fn run(): void {\n    b.pub();\n    b.pub.deep();\n    take(b.pub.deep);\n  }\n}\n"),
                    marks(&[])
                );
            },
        );
        t.case(
            "頭に誤りのある宣言を指す名前は、診断にしない",
            || {
                let found = marked("namespace a {\n  model M { id: string; }\n  classify Broken M { A; }\n  fn Odd(: void;\n  fn take(x: unknown): void;\n  fn run(m: M): void {\n    take(Odd);\n    Odd(m);\n    match (m by Broken) { A => none; };\n  }\n}\n");
                assert!(found.iter().all(|(code, _)| !code.starts_with("RES_")), "{found:?}");
            },
        );
    }

    fn analyzer_req83(&self, t: &mut Suite) {
        t.case(
            "型を一つ書いた引数に、リテラル: 当てはまらなければ TYPE_REQ4、scalar の引数は TYPE_REQ1、union の二つ以上のアームに当てはまれば TYPE_REQ19。省略できる引数は、省略できる型に当てはめる",
            || {
                assert_eq!(
                    marked("namespace a {\n  scalar Email extends string;\n  union Word { Any: string; Fixed: \"x\"; }\n  model M { id: string; }\n  decorator fn s(x: string);\n  decorator fn f(x: float);\n  decorator fn d(x: duration);\n  decorator fn e(x: Email);\n  decorator fn o(x: string?);\n  decorator fn w(x: Word);\n  decorator fn m(x: M);\n  @s(\"a\") @s(1) @f(1) @f(\"b\") @d(5s) @d(2) @e(\"c\") @o(\"e\") @o(3) @w(\"y\") @w(\"x\") @w(4) @m(\"g\")\n  fn t(): void;\n}\n"),
                    marks(&[("TYPE_REQ4", "1"), ("TYPE_REQ4", "\"b\""), ("TYPE_REQ4", "2"), ("TYPE_REQ1", "\"c\""), ("TYPE_REQ4", "3"), ("TYPE_REQ19", "\"x\""), ("TYPE_REQ4", "4"), ("TYPE_REQ4", "\"g\"")]),
                );
            },
        );
        t.case(
            "`[…]` の値: 並びの型に当てはまらなければ、`[` から `]` までが TYPE_REQ4。当てはまる並びは、中を確かめる（union のアームに入る並びも）",
            || {
                assert_eq!(
                    marked("namespace a {\n  union Word { Any: string; Fixed: \"x\"; }\n  decorator fn s(x: string);\n  decorator fn l(x: string[]);\n  decorator fn ws(x: Word[]);\n  union Mixed { Count: int; Items: Word[]; }\n  decorator fn mx(x: Mixed);\n  @l([\"a\"]) @l([]) @l(\"b\") @l([\"c\", 1]) @s([\"d\"]) @s([]) @ws([\"y\", \"x\"]) @mx([\"x\", \"z\"]) @mx(1)\n  fn t(): void;\n}\n"),
                    marks(&[("TYPE_REQ4", "\"b\""), ("TYPE_REQ4", "[\"c\", 1]"), ("TYPE_REQ4", "[\"d\"]"), ("TYPE_REQ4", "[]"), ("TYPE_REQ19", "\"x\""), ("TYPE_REQ19", "\"x\"")]),
                );
            },
        );
        t.case(
            "型を二つ以上書いた引数: 値が、どの型にも当てはまらなければ TYPE_REQ4。代わりを含む型があれば、診断にしない。省略できる引数は、どの型も、省略できる型にする",
            || {
                assert_eq!(
                    marked("namespace a {\n  decorator fn u(x: int | float);\n  decorator fn ul(x: int | string[]);\n  decorator fn uo(x: int | float?);\n  decorator fn bad(x: Nope | int);\n  @u(1) @u(1.5) @u(\"x\") @ul([\"a\"]) @ul([2]) @ul(3) @bad(\"z\") @uo(q) @uo(r)\n  fn t(q: int?, r: string): void;\n}\n"),
                    marks(&[(MISSING, "Nope"), ("TYPE_REQ4", "\"x\""), ("TYPE_REQ4", "[2]"), ("TYPE_REQ4", "r")]),
                );
            },
        );
        t.case(
            "`|` でつないだ値: 型の引数は TYPE_REQ4（位置は、最初の項から、最後の項まで）。名前だけの union を指す型があれば、受ける。並びの中では、型を持たない値",
            || {
                assert_eq!(
                    marked("namespace a {\n  exception E;\n  exception F;\n  union Errors { E; F; }\n  union Word { Any: string; Fixed: \"x\"; }\n  decorator fn s(x: string);\n  decorator fn w(x: Word);\n  decorator fn er(x: Errors);\n  decorator fn ser(x: string | Errors);\n  decorator fn oer(x: Errors?);\n  decorator fn l(x: string[]);\n  @s(E | F) @w(E | F | E) @er(E | F) @ser(F | E) @oer(E | F) @er(\"x\") @l([E | F])\n  fn t(): void;\n}\n"),
                    marks(&[("TYPE_REQ4", "E | F"), ("TYPE_REQ4", "E | F | E"), ("TYPE_REQ4", "\"x\"")]),
                );
            },
        );
        t.case(
            "`any` の引数: リテラルと `[…]` は TYPE_REQ4。`|` でつないだ値は、`exception` と `effect` のほかが TYPE_REQ4。名前は、診断にしない。残りの引数は、値ごとに受ける",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  exception E;\n  exception F;\n  state rows: M[];\n  effect fn add(): effects rows.post;\n  decorator fn ae(x: any exception);\n  decorator fn aef(x: any effect);\n  decorator fn ast(x: any state);\n  decorator fn am(x: any model);\n  decorator fn ra(...more: any exception);\n  @ae(\"x\") @ae([\"y\"]) @ae(5s) @ae(true) @ae(E | F) @ae(E) @ae(nope) @aef(add | add) @ast(rows | rows) @am(M | M) @ra(E, \"z\", [E], E | F)\n  fn t(): void;\n}\n"),
                    marks(&[("TYPE_REQ4", "\"x\""), ("TYPE_REQ4", "[\"y\"]"), ("TYPE_REQ4", "5s"), ("TYPE_REQ4", "true"), ("TYPE_REQ4", "rows | rows"), ("TYPE_REQ4", "M | M"), ("TYPE_REQ4", "\"z\""), ("TYPE_REQ4", "[E]")]),
                );
            },
        );
        t.case(
            "値に書いた、宣言の引数の名前は、その引数の型を持つ値: 引数に付けた適用でも。ほかの名前と、型が代わりを含む引数の名前は、型を持たない値",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  scalar Email extends string;\n  classify K of M { A; B; }\n  exception E;\n  decorator fn s(x: string);\n  decorator fn e(x: Email);\n  decorator fn o(x: string?);\n  decorator fn l(x: string[]);\n  decorator p(x: string) for param;\n  decorator tm(x: string) for model;\n  @s(p) @s(q) @e(q) @o(r) @s(r) @s(E) @s(nope) @s(K.A) @s(z) @l([q, p])\n  fn t(p: int, q: string, r: string?, z: Nope, @p(p) @p(q) last: string): void;\n  @tm(p) model M2 { }\n}\n"),
                    marks(&[(MISSING, "Nope"), ("TYPE_REQ4", "p"), ("TYPE_REQ1", "q"), ("TYPE_REQ4", "r"), ("TYPE_REQ4", "[q, p]"), ("TYPE_REQ4", "p")]),
                );
            },
        );
        t.case(
            "値を受ける宣言の引数: 名前を書いた引数は、同じ名前の引数。位置の引数は、同じ位置の引数か、残りの引数。受ける引数のない値（宣言にない名前、残りの引数の名前、多い位置の引数）の型は、見ない",
            || {
                assert_eq!(
                    marked("namespace a {\n  decorator fn two(x: string, y: int);\n  decorator fn r(x: string, ...more: int);\n  @two(y: \"a\", x: 1) @two(zz: 2, x: \"ok\") @two(\"b\", 3, 4) @r(\"c\", 5, \"d\", [6]) @r(more: \"s\", x: 8) @two(9)\n  fn t(): void;\n}\n"),
                    marks(&[("DEC_REQ11", "zz"), ("DEC_REQ11", "two"), ("DEC_REQ11", "4"), ("DEC_REQ11", "more"), ("DEC_REQ11", "two"), ("TYPE_REQ4", "\"a\""), ("TYPE_REQ4", "1"), ("TYPE_REQ4", "\"d\""), ("TYPE_REQ4", "[6]"), ("TYPE_REQ4", "8"), ("TYPE_REQ4", "9")]),
                );
            },
        );
        t.case(
            "適用を書ける、どの要素の前の適用も、見る: 宣言、フィールド、`override`、アームに、その場で書いた model のフィールド、ケース、引数。説明のコメントのタグは、見ない。並びは、宣言を書いた順で、宣言の中は、書いた順",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  decorator t(x: int) for model, field, case, classify, scalar, union, state, exception, effect, read, decorator;\n  decorator p(x: string) for param;\n  @t(\"c\") classify C2 of M { @t(\"d\") A; B; }\n  @t(\"u\") union U2 { X: { @t(\"in\") f: string; }; Y: M; }\n  @t(\"sc\") scalar S2 extends string;\n  @t(\"st\") state st2: M[];\n  @t(\"ex\") exception X2(@p(1) a: string);\n  @t(\"ef\") effect fn ef2(@p(2) a: string): effects st2.post;\n  @t(\"rd\") read fn rd2(@p(3) a: string): M[] reads st2;\n  @t(\"de\") decorator fn d2();\n  @t(\"m\") model D2 extends M { @t(\"fl\") extra: string; @t(\"ov\") override id: string; }\n  /** @a.t 文章 */\n  model Tagged { }\n}\n"),
                    marks(&[("TYPE_REQ4", "\"c\""), ("TYPE_REQ4", "\"d\""), ("TYPE_REQ4", "\"u\""), ("TYPE_REQ4", "\"in\""), ("TYPE_REQ4", "\"sc\""), ("TYPE_REQ4", "\"st\""), ("TYPE_REQ4", "\"ex\""), ("TYPE_REQ4", "1"), ("TYPE_REQ4", "\"ef\""), ("TYPE_REQ4", "2"), ("TYPE_REQ4", "\"rd\""), ("TYPE_REQ4", "3"), ("TYPE_REQ4", "\"de\""), ("TYPE_REQ4", "\"m\""), ("TYPE_REQ4", "\"fl\""), ("TYPE_REQ4", "\"ov\""), ("DEC_REQ25", "a.t")]),
                );
            },
        );
        t.case(
            "名前付きデコレータ: 宣言の `=` の後ろの適用の引数は、元の、先頭の宣言の引数に当てる。元が、名前付きデコレータなら、受ける宣言の引数がないので、型は、見ない。名前付きデコレータを指す適用に書いた引数の型も、見ない（同じ名前の `decorator fn` が後ろにあっても）",
            || {
                assert_eq!(
                    marked("namespace a {\n  decorator fn s(x: string);\n  decorator a1 = s(1);\n  decorator a2 = a1(2);\n  decorator a3 = s(\"ok\");\n  decorator a4 = nope(4);\n  decorator a5 = s(\"ok\");\n  decorator fn a5(x: int);\n  @a1(3) @a3 @a2 @a5(\"n\")\n  fn t(): void;\n}\n"),
                    marks(&[("RES_REQ6", "a5"), (MISSING, "nope"), ("DEC_REQ12", "a1"), ("DEC_REQ11", "3"), ("DEC_REQ11", "\"n\""), ("TYPE_REQ4", "1")]),
                );
            },
        );
        t.case(
            "ケースの絞りの違う、同じ名前の宣言（RES_REQ6）は、ケースの classify に当たる宣言の引数に当てる",
            || {
                assert_eq!(
                    marked("namespace a {\n  classify K of int { @c(\"x\") @c(1) Low; High; }\n  classify L of int { @c(\"y\") @c(2) Small; Large; }\n  decorator c(n: int) for case of K;\n  decorator c(s: string) for case of L;\n}\n"),
                    marks(&[("RES_REQ6", "c"), ("TYPE_REQ4", "\"x\""), ("TYPE_REQ4", "2")]),
                );
            },
        );
        t.case(
            "付け先ごとに重ねた宣言は、付けた要素の種類に当たる宣言の引数に当てる。指す宣言のない適用と、付け先の種類に当たらない適用は、見ない。修飾した名前の適用も、見る",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  state rows: M[];\n  decorator fn s(x: string);\n  decorator t(x: int) for model;\n  decorator t(x: string) for read;\n  @t(\"x\") @t(1) model T1 { id: string; }\n  @t(2) @t(\"y\") read fn rd(): M[] reads rows;\n  @nope(3) @a.s(4) fn f(): void;\n  @s(5) model T2 { }\n}\n"),
                    marks(&[(MISSING, "nope"), ("DEC_REQ1", "s"), ("TYPE_REQ4", "\"x\""), ("TYPE_REQ4", "2"), ("TYPE_REQ4", "4")]),
                );
            },
        );
        t.case(
            "診断は、配線の本体の診断の後ろ",
            || {
                assert_eq!(
                    marked("namespace a {\n  decorator fn s(x: string);\n  fn take(n: int): void;\n  @s(7) fn f(): void {\n    take(\"b\");\n  }\n}\n"),
                    marks(&[("TYPE_REQ4", "\"b\""), ("TYPE_REQ4", "7")]),
                );
            },
        );
        t.case("語彙のファイルの適用も、見る", || {
            assert_with(
                &[],
                &[(HTTP, "decorator fn vs(x: string);\n@vs(1) fn vf(): void;\n")],
                &[in_file(spans("TYPE_REQ4", 2, 5, 1), HTTP)],
            );
        });
    }

    fn analyzer_req84(&self, t: &mut Suite) {
        t.case(
            "呼び出し: 相手の引数のうち、書いていない、省略できないもの。位置は、呼び出しの全体。呼び出し一つに、一つ",
            || {
                assert_eq!(
                    marked("namespace a {\n  fn g(x: string, y: string, z: string?);\n  fn f() {\n    g(\"x\");\n    g(\"x\", \"y\");\n    g();\n  }\n}\n"),
                    marks(&[("BIND_REQ4", "g(\"x\")"), ("BIND_REQ4", "g()")]),
                );
            },
        );
        t.case(
            "引数のレコード: レコードの model の、書いていない、省略できないフィールド。入れ子のレコードと、並びの要素の中も",
            || {
                assert_eq!(
                    marked("namespace a {\n  model In { id: string; name: string; note: string?; }\n  model Wrap { in: In; tag: string?; }\n  fn take(in: In);\n  fn wrap(w: Wrap);\n  fn all(ins: In[]);\n  fn f() {\n    take({ id: \"x\" });\n    take({ id: \"x\", name: \"n\" });\n    wrap({ in: { name: \"n\" } });\n    wrap({ });\n    all([{ id: \"a\", name: \"n\" }, { id: \"b\" }]);\n  }\n}\n"),
                    marks(&[("BIND_REQ4", "take({ id: \"x\" })"), ("BIND_REQ4", "wrap({ in: { name: \"n\" } })"), ("BIND_REQ4", "wrap({ })"), ("BIND_REQ4", "all([{ id: \"a\", name: \"n\" }, { id: \"b\" }])")]),
                );
            },
        );
        t.case(
            "`bind` が埋める位置（`Call.bound`）は、欠けていない。`bind` の相手でない名前空間の op は、埋まらない",
            || {
                assert_eq!(
                    marked("namespace a {\n  export scalar Token extends string;\n  state token: single<Token>;\n  bind token to b.*;\n  model In { id: string; token: Token; }\n  fn take(in: In);\n  fn f(t: Token) {\n    b.take({ id: \"x\" });\n    b.take({ id: \"x\", token: t });\n    b.one();\n    b.take({ });\n    take({ id: \"x\" });\n  }\n}\nnamespace b {\n  export model In { id: string; token: a.Token; }\n  export fn take(in: In);\n  export fn one(t: a.Token);\n}\n"),
                    marks(&[("BIND_REQ4", "b.take({ })"), ("BIND_REQ4", "take({ id: \"x\" })")]),
                );
            },
        );
        t.case(
            "read、効果、状態の操作を直に呼ぶ効果、`throw` も、見る。`bind` は、op でない相手の引数を、埋めない",
            || {
                assert_eq!(
                    marked("namespace a {\n  scalar Token extends string;\n  model M { id: string; note: string; }\n  exception Busy(wait: duration, note: string?);\n  state token: single<Token>;\n  state rows: list<M>;\n  bind token to a.*;\n  read fn byToken(t: Token, id: string?): M? reads rows;\n  effect fn add(m: M): effects rows.post;\n  classify K of M { A; B; }\n  fn viaOp(t: Token): M?;\n  fn f(m: M): M? throws Busy {\n    add();\n    add({ id: \"x\" });\n    rows.post();\n    val found = byToken();\n    val bound = viaOp();\n    return match (m by K) {\n      A => throw Busy;\n      B => byToken(token, m.id);\n    };\n  }\n}\n"),
                    marks(&[("BIND_REQ4", "add()"), ("BIND_REQ4", "add({ id: \"x\" })"), ("BIND_REQ4", "rows.post()"), ("BIND_REQ4", "byToken()"), ("BIND_REQ4", "throw Busy")]),
                );
            },
        );
        t.case(
            "呼び出しの引数の外の値の、最も外のレコード: `return`、`val`、値を入れる文、集める文、アームの本体、`??` の右。位置は、そのレコード。並びの要素は、要素ごと",
            || {
                assert_eq!(
                    marked("namespace a {\n  model U { id: string; name: string; note: string?; }\n  model W { u: U; tag: string; }\n  classify K of U { A; B; }\n  fn mk(): U {\n    return { id: \"x\" };\n  }\n  fn mkW(): W {\n    return { u: { name: \"n\" } };\n  }\n  fn ok(): U {\n    return { id: \"x\", name: \"n\" };\n  }\n  fn take(u: U);\n  fn f(us: U[], maybe: U?) {\n    val x: U = { name: \"n\" };\n    val y: U;\n    y = { id: \"y\" };\n    val zs: U[];\n    for (val u of us) {\n      zs collect { id: \"z\" };\n    }\n    val both: U[] = [{ id: \"a\", name: \"n\" }, { id: \"b\" }, { name: \"c\" }];\n    val z: U = maybe ?? { id: \"q\" };\n    take(maybe ?? { name: \"r\" });\n  }\n  fn g(u: U): U {\n    return match (u by K) {\n      A => { id: \"a\", name: \"a\" };\n      B => { id: \"b\" };\n    };\n  }\n}\n"),
                    marks(&[("BIND_REQ4", "{ id: \"x\" }"), ("BIND_REQ4", "{ u: { name: \"n\" } }"), ("BIND_REQ4", "{ name: \"n\" }"), ("BIND_REQ4", "{ id: \"y\" }"), ("BIND_REQ4", "{ id: \"z\" }"), ("BIND_REQ4", "{ id: \"b\" }"), ("BIND_REQ4", "{ name: \"c\" }"), ("BIND_REQ4", "{ id: \"q\" }"), ("BIND_REQ4", "{ name: \"r\" }"), ("BIND_REQ4", "{ id: \"b\" }")]),
                );
            },
        );
        t.case(
            "union のアームに入るレコードは、そのアームの型の model で、見る",
            || {
                assert_eq!(
                    marked("namespace a {\n  model Dog { name: string; owner: string; }\n  model Cat { lives: int; }\n  union Pet { D: Dog; C: Cat; }\n  model Home { pet: Pet; }\n  fn adopt(pet: Pet);\n  fn move(home: Home);\n  fn mk(): Pet {\n    return { name: \"pochi\" };\n  }\n  fn f() {\n    adopt({ name: \"pochi\" });\n    move({ home: 1 });\n    move({ pet: { name: \"pochi\" } });\n    adopt({ lives: 9 });\n  }\n}\n"),
                    marks(&[("BIND_REQ4", "{ name: \"pochi\" }"), ("BIND_REQ4", "adopt({ name: \"pochi\" })"), ("TYPE_REQ5", "home"), ("BIND_REQ4", "move({ home: 1 })"), ("BIND_REQ4", "move({ pet: { name: \"pochi\" } })")]),
                );
            },
        );
        t.case(
            "`decorator fn` と、例外の本体も、呼び出しと、呼び出しの引数の外の値を、見る",
            || {
                assert_eq!(
                    marked("namespace a {\n  model U { id: string; name: string; }\n  fn put(u: U, n: int);\n  decorator fn stamped(next: fn) {\n    val u: U = { id: \"d\" };\n    put(u);\n    put({ id: \"e\" }, 1);\n    next();\n  }\n  exception Bad(code: int): U {\n    put({ id: \"f\", name: \"n\" });\n    return { id: \"g\" };\n  }\n}\n"),
                    marks(&[("BIND_REQ4", "{ id: \"d\" }"), ("BIND_REQ4", "put(u)"), ("BIND_REQ4", "put({ id: \"e\" }, 1)"), ("BIND_REQ4", "put({ id: \"f\", name: \"n\" })"), ("BIND_REQ4", "{ id: \"g\" }")]),
                );
            },
        );
        t.case(
            "引数を確かめない呼び出しと、代わりを含む型の位置は、見ない。型の診断のある値でも、欠けは、見る: 診断は、その値の、型の診断の後ろ",
            || {
                assert_eq!(
                    marked("namespace a {\n  model U { id: string; name: string; }\n  state rows: list<U>;\n  fn typed(u: U, n: Nope, m: Nope2?);\n  fn two(a: string, u: U);\n  fn f() {\n    nope();\n    rows.put();\n    typed({ id: \"x\", name: \"n\" });\n    two(1, { id: 2 });\n  }\n}\n"),
                    marks(&[("RES_REQ1", "Nope"), ("RES_REQ1", "Nope2"), ("RES_REQ1", "nope"), ("TYPE_REQ4", "1"), ("TYPE_REQ4", "2"), ("BIND_REQ4", "two(1, { id: 2 })")]),
                );
            },
        );
        t.case(
            "代わりを含む型のフィールドと引数は、書いていなくても、欠けに数えない",
            || {
                assert_eq!(
                    marked("namespace a {\n  model U { id: string; x: Nope; }\n  fn take(u: U, n: Nope);\n  fn mk(): U {\n    return { id: \"a\" };\n  }\n  fn f() {\n    take({ id: \"b\" });\n    take({ });\n  }\n}\n"),
                    marks(&[("RES_REQ1", "Nope"), ("RES_REQ1", "Nope"), ("BIND_REQ4", "take({ })")]),
                );
            },
        );
        t.case(
            "同じ名前の項目（`TYPE_REQ6`）は、最初のものを見る",
            || {
                assert_eq!(
                    marked("namespace a {\n  model U { id: string; name: string; }\n  model W { u: U; }\n  fn wrap(w: W);\n  fn f() {\n    wrap({ u: { id: \"a\", name: \"n\" }, u: { id: \"b\" } });\n    wrap({ u: { id: \"c\" }, u: { id: \"d\", name: \"n\" } });\n  }\n}\n"),
                    marks(&[("TYPE_REQ6", "u"), ("TYPE_REQ6", "u"), ("BIND_REQ4", "wrap({ u: { id: \"c\" }, u: { id: \"d\", name: \"n\" } })")]),
                );
            },
        );
        t.case(
            "アームのブロックの `return` の値も、見る。`??` の右の値は、見ない呼び出しの引数の中でも、見る。`decorator fn` の本体の `throw` も、見る",
            || {
                assert_eq!(
                    marked("namespace a {\n  model U { id: string; name: string; }\n  classify K of U { A; B; }\n  exception Busy(wait: duration);\n  state rows: list<U>;\n  fn put(u: U, n: int);\n  fn g(u: U): U {\n    return match (u by K) {\n      A => u;\n      B => {\n        return { id: \"b\" };\n      };\n    };\n  }\n  fn f(maybe: U?) {\n    nope(maybe ?? { id: \"c\" });\n    rows.put(maybe ?? { id: \"d\" });\n  }\n  decorator fn stamped(next: fn, maybe: U?): throws Busy {\n    put(maybe ?? { id: \"e\" });\n    match (maybe by nullable) {\n      None => throw Busy;\n      Some => next();\n    };\n  }\n}\n"),
                    marks(&[("BIND_REQ4", "{ id: \"b\" }"), ("RES_REQ1", "nope"), ("BIND_REQ4", "{ id: \"c\" }"), ("BIND_REQ4", "{ id: \"d\" }"), ("BIND_REQ4", "{ id: \"e\" }"), ("BIND_REQ4", "put(maybe ?? { id: \"e\" })"), ("BIND_REQ4", "throw Busy")]),
                );
            },
        );
        t.case(
            "`decorator fn` と、例外の本体の呼び出しも、宣言した名前空間の `bind` が埋める",
            || {
                assert_eq!(
                    marked("namespace a {\n  scalar Token extends string;\n  state token: single<Token>;\n  bind token to a.*;\n  fn audit(label: string, t: Token);\n  exception Late(t: Token): Shape {\n    audit(\"y\");\n    audit();\n    return { t };\n  }\n  model Shape { t: Token; }\n  decorator fn audited(next: fn) {\n    audit(\"x\");\n    audit();\n    next();\n  }\n}\n"),
                    marks(&[("BIND_REQ4", "audit()"), ("BIND_REQ4", "audit()")]),
                );
            },
        );
        t.case("診断の文は、欠けている道を、`.` でつないで、並べる", || {
            let got = parse_with(
                &[(PATH, "model U { id: string; name: string; }\nmodel W { u: U; tag: string; us: U[]; }\nfn take(w: W, n: int);\nfn f() {\n  take({ u: { id: \"x\" }, us: [{ id: \"y\" }] });\n}\n")],
                &[],
            );
            assert_eq!(codes(&got), ["BIND_REQ4"]);
            assert!(got[0].message.contains("w.u.name、w.tag、w.us[0].name、n"), "{}", got[0].message);
        });
        t.case("語彙のファイルの本体も、見る", || {
            assert_with(
                &[],
                &[(
                    HTTP,
                    "namespace http {\n  fn g(x: string);\n  fn f() {\n    g();\n  }\n}\n",
                )],
                &[in_file(spans("BIND_REQ4", 4, 5, 3), HTTP)],
            );
        });
    }

    fn analyzer_req85(&self, t: &mut Suite) {
        t.case(
            "`catch` の名前だけの値は、どの値の位置でも、当たる（値を省いたレコードの項目も）。位置は、その名前。`match` の対象、`throw` の名前、呼び出しの名前は、当たらない",
            || {
                assert_eq!(
                    marked("namespace a {\n  model Body { status: int; note: string; }\n  model Other { status: string; }\n  model Deep { body: Body; }\n  exception Missing(status: int);\n  exception Gone: Body { return { status: 410, note: \"gone\" }; }\n  exception Shaped(code: int): Body { return { status: code, note: \"n\" }; }\n  exception Wrong: Other { return { status: \"x\" }; }\n  exception Nested(body: Body);\n  exception Plain;\n  classify Lost of any exception { Found: any exception as Missing | Gone; Rest: any exception as else; }\n  classify Mixed of any exception { Found: any exception as Missing | Wrong; Rest: any exception as else; }\n  classify Bare of any exception { Found: any exception as Plain | Gone; Rest: any exception as else; }\n  classify Form of any exception { Found: any exception as Shaped; Deep: any exception as Nested; Rest: any exception as else; }\n  classify Kind of Body { A; B; }\n  fn send(): throws Missing, Gone, Shaped, Wrong, Nested, Plain;\n  fn use(code: int);\n  fn note(text: string);\n  fn two(text: string, code: int);\n  fn f(maybe: int?): int {\n    try {\n      send();\n    } catch (e) {\n      use(e);\n      val x = e;\n      val xs: int[] = [1, e];\n      val b: Body = { status: e, note: \"n\" };\n      for (val each of e) {\n        note(\"n\");\n      }\n      use(e ?? 1);\n      use(maybe ?? e);\n      val w: Held = { e };\n      e(1);\n      e.status(1);\n      match (e by Lost) {\n        Found => note(\"f\");\n        Rest => throw e;\n      };\n    }\n    return 1;\n  }\n  model Held { e: int; }\n}\n"),
                    marks(&[("WIRE_REQ16", "e"), ("WIRE_REQ16", "e"), ("WIRE_REQ16", "e"), ("WIRE_REQ16", "e"), ("WIRE_REQ16", "e"), ("WIRE_REQ16", "e"), ("WIRE_REQ16", "e"), ("WIRE_REQ16", "e")]),
                );
            },
        );
        t.case(
            "`throw` に引数を書いた、受けた例外は、当たる。位置は、`throw` の名前。引数の中の診断は、その後ろ",
            || {
                assert_eq!(
                    marked("namespace a {\n  model Body { status: int; note: string; }\n  model Other { status: string; }\n  model Deep { body: Body; }\n  exception Missing(status: int);\n  exception Gone: Body { return { status: 410, note: \"gone\" }; }\n  exception Shaped(code: int): Body { return { status: code, note: \"n\" }; }\n  exception Wrong: Other { return { status: \"x\" }; }\n  exception Nested(body: Body);\n  exception Plain;\n  classify Lost of any exception { Found: any exception as Missing | Gone; Rest: any exception as else; }\n  classify Mixed of any exception { Found: any exception as Missing | Wrong; Rest: any exception as else; }\n  classify Bare of any exception { Found: any exception as Plain | Gone; Rest: any exception as else; }\n  classify Form of any exception { Found: any exception as Shaped; Deep: any exception as Nested; Rest: any exception as else; }\n  classify Kind of Body { A; B; }\n  fn send(): throws Missing, Gone, Shaped, Wrong, Nested, Plain;\n  fn use(code: int);\n  fn note(text: string);\n  fn two(text: string, code: int);\n  fn f() {\n    try {\n      send();\n    } catch (e) {\n      throw e(1, nope);\n    }\n    try {\n      send();\n    } catch (e) {\n      throw e;\n    }\n  }\n}\n"),
                    marks(&[("WIRE_REQ16", "e"), ("RES_REQ1", "nope")]),
                );
            },
        );
        t.case(
            "受けた例外の値: `by` のない `catch`、残りのケースのアーム、形に持たない例外、型の等しくない例外は、当たる。位置は、名前の全体",
            || {
                assert_eq!(
                    marked("namespace a {\n  model Body { status: int; note: string; }\n  model Other { status: string; }\n  model Deep { body: Body; }\n  exception Missing(status: int);\n  exception Gone: Body { return { status: 410, note: \"gone\" }; }\n  exception Shaped(code: int): Body { return { status: code, note: \"n\" }; }\n  exception Wrong: Other { return { status: \"x\" }; }\n  exception Nested(body: Body);\n  exception Plain;\n  classify Lost of any exception { Found: any exception as Missing | Gone; Rest: any exception as else; }\n  classify Mixed of any exception { Found: any exception as Missing | Wrong; Rest: any exception as else; }\n  classify Bare of any exception { Found: any exception as Plain | Gone; Rest: any exception as else; }\n  classify Form of any exception { Found: any exception as Shaped; Deep: any exception as Nested; Rest: any exception as else; }\n  classify Kind of Body { A; B; }\n  fn send(): throws Missing, Gone, Shaped, Wrong, Nested, Plain;\n  fn use(code: int);\n  fn note(text: string);\n  fn two(text: string, code: int);\n  fn f() {\n    try {\n      send();\n    } catch (e) {\n      use(e.status);\n      throw e;\n    }\n    try {\n      send();\n    } catch (e by Lost) {\n      Found => { use(e.status); note(e.note); };\n      Rest => use(e.status);\n    }\n    try {\n      send();\n    } catch (e by Mixed) {\n      Found => use(e.status);\n      Rest => throw e;\n    }\n    try {\n      send();\n    } catch (e by Bare) {\n      Found => use(e.status);\n      Rest => throw e;\n    }\n  }\n}\n"),
                    marks(&[("WIRE_REQ16", "e.status"), ("WIRE_REQ16", "e.note"), ("WIRE_REQ16", "e.status"), ("WIRE_REQ16", "e.status"), ("WIRE_REQ16", "e.status")]),
                );
            },
        );
        t.case(
            "例外の形は、形を書いた例外では、その model のフィールド。受ける例外は、最も内側のアームが決める。先の要素が辿れないだけなら、当たらない",
            || {
                assert_eq!(
                    marked("namespace a {\n  model Body { status: int; note: string; }\n  model Other { status: string; }\n  model Deep { body: Body; }\n  exception Missing(status: int);\n  exception Gone: Body { return { status: 410, note: \"gone\" }; }\n  exception Shaped(code: int): Body { return { status: code, note: \"n\" }; }\n  exception Wrong: Other { return { status: \"x\" }; }\n  exception Nested(body: Body);\n  exception Plain;\n  classify Lost of any exception { Found: any exception as Missing | Gone; Rest: any exception as else; }\n  classify Mixed of any exception { Found: any exception as Missing | Wrong; Rest: any exception as else; }\n  classify Bare of any exception { Found: any exception as Plain | Gone; Rest: any exception as else; }\n  classify Form of any exception { Found: any exception as Shaped; Deep: any exception as Nested; Rest: any exception as else; }\n  classify Kind of Body { A; B; }\n  fn send(): throws Missing, Gone, Shaped, Wrong, Nested, Plain;\n  fn use(code: int);\n  fn note(text: string);\n  fn two(text: string, code: int);\n  fn f() {\n    try {\n      send();\n    } catch (e by Form) {\n      Found => { use(e.status); use(e.code); };\n      Deep => { use(e.body.status); use(e.body.zz); use(e.zz.status); };\n      Rest => {\n        match (e by Form) {\n          Found => use(e.status);\n          Deep, Rest => use(e.status);\n        };\n      };\n    }\n  }\n}\n"),
                    marks(&[("WIRE_REQ16", "e.code"), ("RES_REQ3", "zz"), ("WIRE_REQ16", "e.zz.status"), ("WIRE_REQ16", "e.status")]),
                );
            },
        );
        t.case(
            "見つからない分類、分類にないケースのアーム、代わりの例外か、形が model を指さない例外を受けるアームの中は、当たらない。例外の分類でない分類のアームの中は、当たる",
            || {
                assert_eq!(
                    marked("namespace a {\n  model Body { status: int; note: string; }\n  model Other { status: string; }\n  model Deep { body: Body; }\n  exception Missing(status: int);\n  exception Gone: Body { return { status: 410, note: \"gone\" }; }\n  exception Shaped(code: int): Body { return { status: code, note: \"n\" }; }\n  exception Wrong: Other { return { status: \"x\" }; }\n  exception Nested(body: Body);\n  exception Plain;\n  classify Lost of any exception { Found: any exception as Missing | Gone; Rest: any exception as else; }\n  classify Mixed of any exception { Found: any exception as Missing | Wrong; Rest: any exception as else; }\n  classify Bare of any exception { Found: any exception as Plain | Gone; Rest: any exception as else; }\n  classify Form of any exception { Found: any exception as Shaped; Deep: any exception as Nested; Rest: any exception as else; }\n  classify Kind of Body { A; B; }\n  fn send(): throws Missing, Gone, Shaped, Wrong, Nested, Plain;\n  fn use(code: int);\n  fn note(text: string);\n  fn two(text: string, code: int);\n  exception Odd: Nobody { return { status: 1 }; }\n  classify Loose of any exception { Found: any exception as Missing | Nope; Odd: any exception as Shaped | Odd; Rest: any exception as else; }\n  fn f() {\n    try {\n      send();\n    } catch (e) {\n      match (e by Nowhere) {\n        Found => use(e.status);\n        Rest => throw e;\n      };\n      match (e by Lost) {\n        Found => use(e.status);\n        Zzz => use(e.status);\n        Rest => throw e;\n      };\n      match (e by Loose) {\n        Found => use(e.status);\n        Odd => use(e.status);\n        Rest => throw e;\n      };\n      match (e by Kind) {\n        A => use(e.status);\n        B => throw e;\n      };\n    }\n  }\n}\n"),
                    marks(&[("RES_REQ1", "Nobody"), ("RES_REQ1", "Nope"), ("RES_REQ1", "Nowhere"), ("WIRE_REQ16", "e.status")]),
                );
            },
        );
        t.case(
            "診断の並びは、型の診断と合わせて、書いた順",
            || {
                assert_eq!(
                    marked("namespace a {\n  model Body { status: int; note: string; }\n  model Other { status: string; }\n  model Deep { body: Body; }\n  exception Missing(status: int);\n  exception Gone: Body { return { status: 410, note: \"gone\" }; }\n  exception Shaped(code: int): Body { return { status: code, note: \"n\" }; }\n  exception Wrong: Other { return { status: \"x\" }; }\n  exception Nested(body: Body);\n  exception Plain;\n  classify Lost of any exception { Found: any exception as Missing | Gone; Rest: any exception as else; }\n  classify Mixed of any exception { Found: any exception as Missing | Wrong; Rest: any exception as else; }\n  classify Bare of any exception { Found: any exception as Plain | Gone; Rest: any exception as else; }\n  classify Form of any exception { Found: any exception as Shaped; Deep: any exception as Nested; Rest: any exception as else; }\n  classify Kind of Body { A; B; }\n  fn send(): throws Missing, Gone, Shaped, Wrong, Nested, Plain;\n  fn use(code: int);\n  fn note(text: string);\n  fn two(text: string, code: int);\n  fn f() {\n    try {\n      send();\n    } catch (e by Lost) {\n      Found => two(e.status, e.note);\n      Rest => two(e.note, 1);\n    }\n  }\n}\n"),
                    marks(&[("TYPE_REQ4", "e.status"), ("WIRE_REQ16", "e.note"), ("WIRE_REQ16", "e.note")]),
                );
            },
        );
        t.case(
            "入れ子の `catch`: 名前の指す `catch` は、いちばん内側のもの。ほかの名前の `catch` と、値の `match` のアームは、受ける例外を変えない",
            || {
                assert_eq!(
                    marked("namespace a {\n  model Body { status: int; note: string; }\n  model Other { status: string; }\n  model Deep { body: Body; }\n  exception Missing(status: int);\n  exception Gone: Body { return { status: 410, note: \"gone\" }; }\n  exception Shaped(code: int): Body { return { status: code, note: \"n\" }; }\n  exception Wrong: Other { return { status: \"x\" }; }\n  exception Nested(body: Body);\n  exception Plain;\n  classify Lost of any exception { Found: any exception as Missing | Gone; Rest: any exception as else; }\n  classify Mixed of any exception { Found: any exception as Missing | Wrong; Rest: any exception as else; }\n  classify Bare of any exception { Found: any exception as Plain | Gone; Rest: any exception as else; }\n  classify Form of any exception { Found: any exception as Shaped; Deep: any exception as Nested; Rest: any exception as else; }\n  classify Kind of Body { A; B; }\n  fn send(): throws Missing, Gone, Shaped, Wrong, Nested, Plain;\n  fn use(code: int);\n  fn note(text: string);\n  fn two(text: string, code: int);\n  fn f(b: Body) {\n    try {\n      send();\n    } catch (e by Lost) {\n      Found => {\n        try {\n          send();\n        } catch (e) {\n          use(e.status);\n        }\n        try {\n          send();\n        } catch (g) {\n          use(e.status);\n          use(g.status);\n        }\n        match (b by Kind) {\n          A => use(e.status);\n          B => note(e.zz);\n        };\n      };\n      Rest => throw e;\n    }\n    try {\n      send();\n    } catch (e) {\n      match (b by Kind) {\n        A => use(e.status);\n        B => send();\n      };\n    }\n  }\n}\n"),
                    marks(&[("WIRE_REQ16", "e.status"), ("WIRE_REQ16", "g.status"), ("WIRE_REQ16", "e.zz"), ("WIRE_REQ16", "e.status")]),
                );
            },
        );
        t.case(
            "`else` のアーム: 受けるケースに、残りのケースがあれば、当たる。見つからない分類では、当たらない",
            || {
                assert_eq!(
                    marked("namespace a {\n  model Body { status: int; note: string; }\n  model Other { status: string; }\n  model Deep { body: Body; }\n  exception Missing(status: int);\n  exception Gone: Body { return { status: 410, note: \"gone\" }; }\n  exception Shaped(code: int): Body { return { status: code, note: \"n\" }; }\n  exception Wrong: Other { return { status: \"x\" }; }\n  exception Nested(body: Body);\n  exception Plain;\n  classify Lost of any exception { Found: any exception as Missing | Gone; Rest: any exception as else; }\n  classify Mixed of any exception { Found: any exception as Missing | Wrong; Rest: any exception as else; }\n  classify Bare of any exception { Found: any exception as Plain | Gone; Rest: any exception as else; }\n  classify Form of any exception { Found: any exception as Shaped; Deep: any exception as Nested; Rest: any exception as else; }\n  classify Kind of Body { A; B; }\n  fn send(): throws Missing, Gone, Shaped, Wrong, Nested, Plain;\n  fn use(code: int);\n  fn note(text: string);\n  fn two(text: string, code: int);\n  fn f() {\n    try {\n      send();\n    } catch (e) {\n      match (e by Lost) {\n        Found => use(e.status);\n        else => use(e.status);\n      };\n      match (e by Nowhere) {\n        Found => use(e.status);\n        else => use(e.status);\n      };\n    }\n  }\n}\n"),
                    marks(&[("WIRE_REQ16", "e.status"), ("RES_REQ1", "Nowhere")]),
                );
            },
        );
        t.case("語彙のファイルの本体も、見る", || {
            assert_with(
                &[],
                &[(
                    HTTP,
                    "namespace http {\n  exception Down;\n  fn send(): throws Down;\n  fn use(code: int);\n  fn f() {\n    try {\n      send();\n    } catch (e) {\n      use(e);\n      use(e.code);\n      throw e(1);\n    }\n  }\n}\n",
                )],
                &[in_file(spans("WIRE_REQ16", 9, 11, 1), HTTP), in_file(spans("WIRE_REQ16", 10, 11, 6), HTTP), in_file(spans("WIRE_REQ16", 11, 13, 1), HTTP)],
            );
        });
    }

    fn analyzer_req86(&self, t: &mut Suite) {
        t.case(
            "付け先の種類に当たる宣言のない適用は、DEC_REQ1。位置は、適用の名前。宣言、フィールド、引数、ケースのどれに付けても。一つの宣言の中は、書いた順",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  state rows: list<M>;\n  decorator fn onlyOp();\n  decorator onlyModel for model;\n  decorator onlyField for field;\n  @onlyModel\n  fn f(@onlyOp x: string);\n  @onlyOp\n  model N { @onlyModel id: string; @onlyField ok: string; }\n  @onlyOp scalar S extends string;\n  @onlyOp union U { Ready: M; }\n  @onlyOp state other: list<M>;\n  @onlyOp exception E;\n  @onlyOp effect fn add(m: M): effects rows.post;\n  @onlyOp read fn all(): M[] reads rows;\n  @onlyOp classify K of M { @onlyOp A; B; }\n  @onlyOp decorator fn wrap();\n  @onlyOp @onlyModel\n  fn g();\n  @onlyModel\n  model O { id: string; }\n}\n"),
                    marks(&[("DEC_REQ1", "onlyModel"), ("DEC_REQ1", "onlyOp"), ("DEC_REQ1", "onlyOp"), ("DEC_REQ1", "onlyModel"), ("DEC_REQ1", "onlyOp"), ("DEC_REQ1", "onlyOp"), ("DEC_REQ1", "onlyOp"), ("DEC_REQ1", "onlyOp"), ("DEC_REQ1", "onlyOp"), ("DEC_REQ1", "onlyOp"), ("DEC_REQ1", "onlyOp"), ("DEC_REQ1", "onlyOp"), ("DEC_REQ1", "onlyOp"), ("DEC_REQ1", "onlyModel")]),
                );
            },
        );
        t.case(
            "同じ名前の宣言が、いくつもあれば、どの宣言も、付けた要素に当たらない適用だけを、DEC_REQ1 にする。修飾した名前の位置は、名前の全体",
            || {
                assert_eq!(
                    marked("namespace x {\n  decorator only for model;\n  decorator pair(a: string) for read;\n  decorator pair(b: string) for param;\n}\nnamespace a {\n  model M { id: string; }\n  state rows: list<M>;\n  @x.only\n  fn f();\n  @x.pair(\"v\")\n  fn g(@x.pair(\"v\") id: string);\n  @x.pair(\"v\")\n  read fn all(@x.pair(\"v\") id: string): M[] reads rows;\n}\n"),
                    marks(&[("DEC_REQ1", "x.only"), ("DEC_REQ1", "x.pair")]),
                );
            },
        );
        t.case(
            "classify のケースに付けた適用は、絞りが、その classify に当たらなければ、DEC_REQ1 にする: classify の名前、対象の型（省略可能な型と、状態の分類は、別）、`never`",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  model N { id: string; }\n  state rows: list<M>;\n  decorator anyCase for case;\n  decorator bySubject for case of never;\n  decorator byType for case of M;\n  decorator byName for case of Size;\n  decorator mixed for op, case of never, case of Size;\n  classify Size of M { @anyCase @byName @byType @mixed @bySubject Small; Large; }\n  classify Actor of never { @anyCase @bySubject @mixed @byName @byType Customer; }\n  classify Other of N { @byType A; B; }\n  classify Maybe of M? { @byType Here: M? as M; Gone: M? as else; }\n  classify Load of rows { @anyCase @byType @bySubject Idle; Busy; }\n}\n"),
                    marks(&[("DEC_REQ1", "bySubject"), ("DEC_REQ1", "byName"), ("DEC_REQ1", "byType"), ("DEC_REQ1", "byType"), ("DEC_REQ1", "byType"), ("DEC_REQ1", "byType"), ("DEC_REQ1", "bySubject")]),
                );
            },
        );
        t.case(
            "絞りの型か、classify の対象の型が、代わりを含めば、DEC_REQ1 にしない",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  decorator byLost for case of Nope;\n  decorator byType for case of M;\n  classify K of M { @byLost A; B; }\n  classify L of Gone { @byType A; @byLost B; }\n}\n"),
                    marks(&[("RES_REQ1", "Nope"), ("RES_REQ1", "Gone")]),
                );
            },
        );
        t.case(
            "名前付きデコレータは、元の、先頭の宣言が、付けた要素に当たらなければ、DEC_REQ1 にする。元が、名前付きデコレータか、ないときは、DEC_REQ1 にしない",
            || {
                assert_eq!(
                    marked("namespace a {\n  decorator tag(label: string) for state;\n  decorator short = tag(\"x\");\n  decorator many(first: string) for scalar;\n  decorator many(second: string) for model;\n  decorator first = many(\"z\");\n  decorator twice = short();\n  decorator lost = nope(\"x\");\n  @short @first @twice @lost\n  model M { }\n  @short\n  state s: single<int>;\n  @first\n  scalar S extends string;\n}\n"),
                    marks(&[("RES_REQ1", "nope"), ("DEC_REQ1", "short"), ("DEC_REQ1", "first"), ("DEC_REQ12", "short")]),
                );
            },
        );
        t.case(
            "名前付きデコレータの元が、ケースを絞っていれば、ケースの classify で決める",
            || {
                assert_eq!(
                    marked("namespace a {\n  classify K of int { @viaK Low; High; }\n  classify L of int { @viaK Small; Large; }\n  decorator c(n: int) for case of K;\n  decorator viaK = c(1);\n}\n"),
                    marks(&[("DEC_REQ1", "viaK")]),
                );
                let got = ir("namespace a {\n  classify K of int { @viaK Low; High; }\n  classify L of int { @viaK Small; Large; }\n  decorator c(n: int) for case of K;\n  decorator viaK = c(1);\n}\n");
                assert_eq!(bound(&classify_named(&got, "a.K").cases[0].decorators), ["a.c via a.viaK(n: 1)"]);
                assert_eq!(bound(&classify_named(&got, "a.L").cases[0].decorators), [format!("{MISSING_DECORATOR}()")]);
            },
        );
        t.case(
            "説明のコメントの、デコレータのタグも、見る。位置は、タグの名前",
            || {
                assert_eq!(
                    marked("namespace note {\n  @hint\n  decorator context(text: string) for case of never;\n}\nnamespace a {\n  /**\n   * 注文\n   * @note.context model には、付けられない\n   */\n  model Order { id: string; }\n  classify Actor of never {\n    /** @note.context 客 */\n    Customer;\n  }\n}\n"),
                    marks(&[("DEC_REQ1", "note.context")]),
                );
            },
        );
        t.case(
            "一つの要素では、説明のコメントのタグが先で、書いた適用が後ろ",
            || {
                assert_eq!(
                    marked("namespace a {\n  decorator fn onlyOp();\n  decorator onCase(text: string) for case;\n  /** @a.onCase 文章 */\n  @onlyOp\n  model M { }\n}\n"),
                    marks(&[("DEC_REQ1", "a.onCase"), ("DEC_REQ1", "onlyOp")]),
                );
            },
        );
        t.case(
            "名前が、デコレータの宣言を指さない適用は、DEC_REQ1 にしない",
            || {
                assert_eq!(
                    marked(
                        "namespace a {\n  model M { id: string; }\n  @nope\n  @M\n  fn f();\n}\n"
                    ),
                    marks(&[("RES_REQ1", "nope"), ("RES_REQ4", "M")]),
                );
            },
        );
        t.case(
            "診断の並びは、配線の本体の診断の後ろ、適用の引数の値の診断の前。語彙のファイルの適用も、見る",
            || {
                assert_eq!(
                    marked("namespace a {\n  decorator fn d(x: string);\n  decorator onModel for model;\n  fn g(n: int);\n  @d(1)\n  @onModel\n  fn f() { g(\"s\"); }\n}\n"),
                    marks(&[("TYPE_REQ4", "\"s\""), ("DEC_REQ1", "onModel"), ("TYPE_REQ4", "1")]),
                );
                let found = parse_with(
                    &[(PATH, "namespace a {\n  fn f();\n}\n")],
                    &[(HTTP, "namespace http {\n  decorator onModel for model;\n  @onModel\n  fn g();\n}\n")],
                );
                let got: Vec<(&str, Option<&str>)> = found.iter().map(|d| (d.code.as_str(), d.file.as_deref())).collect();
                assert_eq!(got, [("DEC_REQ1", Some(HTTP))]);
            },
        );
    }

    fn analyzer_req87(&self, t: &mut Suite) {
        t.case(
            "位置の引数が、宣言の引数より多ければ、多い値ごとに DEC_REQ11。位置は、その値。残りの引数を持つ宣言では、診断にしない",
            || {
                assert_eq!(
                    marked("namespace a {\n  decorator fn d(code: int, name: string?);\n  decorator fn r(first: int, ...more: string);\n  @d(1, \"x\", true, [2])\n  fn f();\n  @r(1, \"a\", \"b\")\n  fn g();\n  @d(1, \"x\")\n  fn h();\n}\n"),
                    marks(&[("DEC_REQ11", "true"), ("DEC_REQ11", "[2]")]),
                );
            },
        );
        t.case(
            "名前を書いた引数: 宣言にない名前と、残りの引数の名前は DEC_REQ11。位置は、書いた名前",
            || {
                assert_eq!(
                    marked("namespace a {\n  decorator fn d(code: int, name: string?);\n  decorator fn r(first: int, ...more: string);\n  @d(code: 1, nope: \"x\")\n  fn f();\n  @r(1, more: \"a\")\n  fn g();\n  @d(name: \"x\", code: 1)\n  fn h();\n}\n"),
                    marks(&[("DEC_REQ11", "nope"), ("DEC_REQ11", "more")]),
                );
            },
        );
        t.case(
            "同じ宣言の引数に、二度渡せば、後ろの、名前を書いた引数が DEC_REQ11。位置の引数の後ろでも、名前を書いた引数の後ろでも",
            || {
                assert_eq!(
                    marked("namespace a {\n  decorator fn d(code: int, name: string?);\n  decorator fn r(first: int, ...more: string);\n  @d(1, code: 2)\n  fn f();\n  @d(code: 1, name: \"a\", name: \"b\")\n  fn g();\n  @r(1, \"a\", first: 2)\n  fn h();\n}\n"),
                    marks(&[("DEC_REQ11", "code"), ("DEC_REQ11", "name"), ("DEC_REQ11", "first")]),
                );
            },
        );
        t.case(
            "省けない引数に、渡していなければ DEC_REQ11。位置は、適用の名前。いくつ欠けても、一つ。省ける引数と、残りの引数は、渡さなくてよい",
            || {
                assert_eq!(
                    marked("namespace a {\n  decorator fn d(code: int, name: string?);\n  decorator fn r(first: int, ...more: string);\n  decorator fn two(x: int, y: int);\n  @d\n  fn f();\n  @a.d(name: \"x\")\n  fn g();\n  @two\n  fn h();\n  @two(y: 1)\n  fn i();\n  @d(1) @r(1)\n  fn j();\n}\n"),
                    marks(&[("DEC_REQ11", "d"), ("DEC_REQ11", "a.d"), ("DEC_REQ11", "two"), ("DEC_REQ11", "two")]),
                );
            },
        );
        t.case(
            "一つの適用の中は、引数を書いた順で、渡していない引数の診断は、その後ろ。一つの宣言の中は、適用を書いた順",
            || {
                assert_eq!(
                    marked("namespace a {\n  decorator fn d(code: int, name: string?);\n  decorator fn r(first: int, ...more: string);\n  decorator fn two(x: int, y: int);\n  decorator p(x: int) for param;\n  @two(zzz: 1)\n  @r\n  fn f(@p(1, 2) id: string);\n}\n"),
                    marks(&[("DEC_REQ11", "zzz"), ("DEC_REQ11", "two"), ("DEC_REQ11", "r"), ("DEC_REQ11", "2")]),
                );
            },
        );
        t.case(
            "名前付きデコレータを指す適用は、引数を書けば DEC_REQ11 一つ。位置は、最初の引数から、最後の引数まで。`()` だけなら、診断にしない",
            || {
                assert_eq!(
                    marked("namespace a {\n  decorator fn d(code: int, name: string?);\n  decorator fn r(first: int, ...more: string);\n  decorator fixed = d(1);\n  @fixed(2, name: \"x\")\n  fn f();\n  @fixed(name: \"x\")\n  fn g();\n  @fixed @fixed()\n  fn h();\n}\n"),
                    marks(&[("DEC_REQ11", "2, name: \"x\""), ("DEC_REQ11", "name: \"x\"")]),
                );
            },
        );
        t.case(
            "名前付きデコレータの宣言の、`=` の後ろの引数は、同じ決まりで DEC_REQ12。元が、名前付きデコレータなら、`=` の後ろの名前が DEC_REQ12 で、引数は、見ない。元のない宣言は、見ない",
            || {
                assert_eq!(
                    marked("namespace a {\n  decorator fn d(code: int, name: string?);\n  decorator fn r(first: int, ...more: string);\n  decorator a1 = d(1);\n  decorator a2 = a1(9, 9);\n  decorator a3 = d();\n  decorator a4 = d(1, \"x\", 2);\n  decorator a5 = d(nope: 1, code: 1, code: 2);\n  decorator a6 = r(1, \"a\", \"b\");\n  decorator a7 = nope(1, 2);\n}\n"),
                    marks(&[("RES_REQ1", "nope"), ("DEC_REQ12", "a1"), ("DEC_REQ12", "d"), ("DEC_REQ12", "2"), ("DEC_REQ12", "nope"), ("DEC_REQ12", "code")]),
                );
            },
        );
        t.case(
            "付け先ごとに重ねた宣言は、付けた要素に当たる宣言の引数で数える。指す宣言のない適用と、説明のコメントのタグは、見ない",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  state rows: list<M>;\n  decorator t(x: int) for model;\n  decorator t for read;\n  @hint\n  decorator note for model;\n  /** @a.note 文章 */\n  @t\n  model T { }\n  @t(1)\n  read fn all(): M[] reads rows;\n  @t(1, 2)\n  fn f();\n  @nope(1)\n  fn g();\n}\n"),
                    marks(&[("RES_REQ1", "nope"), ("DEC_REQ1", "t"), ("DEC_REQ11", "t"), ("DEC_REQ11", "1"), ("DEC_REQ25", "a.note")]),
                );
            },
        );
        t.case(
            "ケースの絞りの違う、同じ名前の宣言（RES_REQ6）は、ケースの classify に当たる宣言の引数で数える",
            || {
                assert_eq!(
                    marked("namespace a {\n  classify K of int { @c @c(1) Low; High; }\n  classify L of int { @c @c(2) Small; Large; }\n  decorator c(n: int) for case of K;\n  decorator c for case of L;\n}\n"),
                    marks(&[("RES_REQ6", "c"), ("DEC_REQ11", "c"), ("DEC_REQ11", "2")]),
                );
            },
        );
        t.case(
            "診断の並びは、適用の付け先の診断の後ろ、適用の引数の値の診断の前",
            || {
                assert_eq!(
                    marked("namespace a {\n  decorator fn d(x: string);\n  decorator onModel for model;\n  @d(1, 2)\n  @onModel\n  fn f();\n}\n"),
                    marks(&[("DEC_REQ1", "onModel"), ("DEC_REQ11", "2"), ("TYPE_REQ4", "1")]),
                );
            },
        );
        t.case("語彙のファイルの適用も、見る", || {
            let found = parse_with(
                &[(PATH, "namespace a {\n  fn f();\n}\n")],
                &[(HTTP, "namespace http {\n  decorator fn d(x: string);\n  @d\n  fn g();\n  decorator fixed = d();\n}\n")],
            );
            let got: Vec<(&str, Option<&str>)> = found.iter().map(|d| (d.code.as_str(), d.file.as_deref())).collect();
            assert_eq!(got, [("DEC_REQ11", Some(HTTP)), ("DEC_REQ12", Some(HTTP))]);
        });
    }

    fn analyzer_req88(&self, t: &mut Suite) {
        t.case(
            "`any effect on 状態.操作` の引数: 宛先が、その状態と操作でない効果は DEC_REQ7。位置は、その名前。遷移の効果も。`on` のない `any effect` は、どの効果も受ける。効果でない宣言を指す名前は、DEC_REQ7 にしない",
            || {
                assert_eq!(
                    marked("namespace a {\n  state s: single<string>;\n  state t: list<string>;\n  effect fn put(): effects s.put;\n  effect fn post(): effects t.post;\n  decorator fn onPut(e: any effect on s.put);\n  effect fn drain(): effects t as HasItems -> Empty;\n  decorator fn anyEffect(e: any effect);\n  exception X;\n  @onPut(put) @onPut(post) @onPut(drain) @onPut(e: post) @anyEffect(post) @onPut(X)\n  fn f();\n}\n"),
                    marks(&[("DEC_REQ7", "post"), ("DEC_REQ7", "drain"), ("DEC_REQ7", "post")]),
                );
            },
        );
        t.case(
            "`any effect on 状態.操作` の引数: 名前だけの union は、メンバーの効果のどれかが外れれば、その union の名前が DEC_REQ7。`|` でつないだ値は、項ごと。残りの引数は、値ごと",
            || {
                assert_eq!(
                    marked("namespace a {\n  state s: single<string>;\n  state t: list<string>;\n  effect fn put(): effects s.put;\n  effect fn post(): effects t.post;\n  decorator fn onPut(e: any effect on s.put);\n  union Puts { put; }\n  union Mixed { put; post; }\n  decorator fn posts(...es: any effect on t.post);\n  @onPut(Puts) @onPut(Mixed) @onPut(put | post | Mixed)\n  fn f();\n  @posts(post, put, post)\n  fn g();\n}\n"),
                    marks(&[("DEC_REQ7", "Mixed"), ("DEC_REQ7", "post"), ("DEC_REQ7", "Mixed"), ("DEC_REQ7", "put")]),
                );
            },
        );
        t.case(
            "名前だけの union の引数: メンバーでない宣言を指す名前は DEC_REQ7。`|` でつないだ値は、項ごと。名前だけの union を渡せば、そのメンバーで比べる",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  exception E;\n  exception F;\n  exception G;\n  exception H;\n  union Errors { E; F; }\n  decorator fn onError(error: Errors);\n  union All { Errors; H; }\n  decorator fn onAll(error: All);\n  @onError(E) @onError(G) @onError(E | G | F) @onError(Errors) @onError(All) @onError(M)\n  fn f();\n  @onAll(Errors) @onAll(H) @onAll(G)\n  fn g();\n}\n"),
                    marks(&[("DEC_REQ7", "G"), ("DEC_REQ7", "G"), ("DEC_REQ7", "All"), ("DEC_REQ7", "M"), ("DEC_REQ7", "G")]),
                );
            },
        );
        t.case(
            "`|` でつないだ型の引数: どれもが、名前だけの union なら、どれかのメンバーであればよい。名前だけの union でない型が混じれば、見ない",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  exception E;\n  exception F;\n  exception G;\n  exception H;\n  union Errors { E; F; }\n  decorator fn onError(error: Errors);\n  union Two { E; G; }\n  decorator fn either(error: Errors | Two);\n  decorator fn loose(error: Errors | string);\n  @either(F) @either(G) @either(H) @loose(H)\n  fn f();\n}\n"),
                    marks(&[("DEC_REQ7", "H")]),
                );
            },
        );
        t.case(
            "`any case of …` の引数: 絞りが、渡したケースの classify に当たらなければ DEC_REQ7。位置は、ケースの名前の全体。絞りのない `any case` は、どのケースも受ける",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  classify Actor of never { Customer; }\n  classify Role of never { Admin; }\n  classify Size of M { Small; Large; }\n  decorator fn anyCase(x: any case);\n  decorator fn subj(x: any case of never);\n  decorator fn typed(x: any case of M);\n  decorator fn named(x: any case of Actor);\n  @anyCase(Size.Small) @subj(Role.Admin) @subj(Size.Small) @typed(Size.Large) @typed(Actor.Customer)\n  fn f();\n  @named(Actor.Customer) @named(Role.Admin)\n  fn g();\n}\n"),
                    marks(&[("DEC_REQ7", "Size.Small"), ("DEC_REQ7", "Actor.Customer"), ("DEC_REQ7", "Role.Admin")]),
                );
            },
        );
        t.case(
            "DEC_REQ7 にしない名前: 付けた宣言の引数の名前（同じ名前の宣言があっても。型の誤りは TYPE_REQ4）、宣言を指さない名前、代わりのメンバーを持つ union に触れる名前、代わりを含む型の絞り、`[…]` の中",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  exception E;\n  exception F;\n  exception G;\n  exception H;\n  union Errors { E; F; }\n  decorator fn onError(error: Errors);\n  union Holed { E; Nope; }\n  classify Size of M { Small; Large; }\n  decorator fn onHoled(error: Holed);\n  decorator fn lost(x: any case of Nope2);\n  decorator fn listed(xs: Errors[]);\n  @onError(g) @onError(nope) @onHoled(G) @onError(Holed) @lost(Size.Small) @listed([G])\n  fn f(g: string);\n  @onError(G)\n  fn h(G: string);\n}\n"),
                    marks(&[("RES_REQ1", "Nope"), ("RES_REQ1", "Nope2"), ("TYPE_REQ4", "g"), ("TYPE_REQ4", "G")]),
                );
            },
        );
        t.case(
            "名前付きデコレータの宣言の、`=` の後ろの引数も、DEC_REQ7。名前付きデコレータを指す適用に書いた引数と、受ける宣言の引数のない値は、見ない",
            || {
                assert_eq!(
                    marked("namespace a {\n  state s: single<string>;\n  state t: list<string>;\n  effect fn put(): effects s.put;\n  effect fn post(): effects t.post;\n  decorator fn onPut(e: any effect on s.put);\n  decorator fixed = onPut(post);\n  decorator again = fixed(post);\n  @fixed(post)\n  @onPut(put, post, nope: post)\n  fn f();\n}\n"),
                    marks(&[("DEC_REQ12", "fixed"), ("DEC_REQ11", "post"), ("DEC_REQ11", "post"), ("DEC_REQ11", "nope"), ("DEC_REQ7", "post")]),
                );
            },
        );
        t.case(
            "付け先ごとに重ねた宣言は、付けた要素に当たる宣言の引数で見る。診断の並びは、適用の引数の値の型の診断の後ろ",
            || {
                assert_eq!(
                    marked("namespace a {\n  state s: single<string>;\n  state t: list<string>;\n  effect fn put(): effects s.put;\n  effect fn post(): effects t.post;\n  decorator fn onPut(e: any effect on s.put);\n  model M { id: string; }\n  decorator k(e: any effect on s.put) for model;\n  decorator k(e: any effect on t.post) for read;\n  decorator fn typed(x: int);\n  @k(post) @k(put)\n  model T { }\n  @k(post) @k(put)\n  read fn all(): string[] reads t;\n  @onPut(post) @typed(\"x\")\n  fn f();\n}\n"),
                    marks(&[("TYPE_REQ4", "\"x\""), ("DEC_REQ7", "post"), ("DEC_REQ7", "put"), ("DEC_REQ7", "post")]),
                );
            },
        );
        t.case(
            "`any effect on 状態.操作` の引数: 代わりのメンバーを持つ union と、`on` の状態が、代わりの引数は、DEC_REQ7 にしない",
            || {
                assert_eq!(
                    marked("namespace a {\n  state s: single<string>;\n  state t: list<string>;\n  effect fn post(): effects t.post;\n  union Holed { post; Nope; }\n  decorator fn onPut(e: any effect on s.put);\n  decorator fn lostOn(e: any effect on nope.put);\n  @onPut(Holed) @lostOn(post)\n  fn f();\n}\n"),
                    marks(&[("RES_REQ1", "Nope"), ("RES_REQ1", "nope.put")]),
                );
            },
        );
        t.case("語彙のファイルの適用も、見る", || {
            let found = parse_with(
                &[(PATH, "namespace a {\n  fn f();\n}\n")],
                &[(HTTP, "namespace http {\n  exception E;\n  exception G;\n  union Errors { E; }\n  decorator fn onError(error: Errors);\n  @onError(G)\n  fn g();\n}\n")],
            );
            let got: Vec<(&str, Option<&str>)> = found.iter().map(|d| (d.code.as_str(), d.file.as_deref())).collect();
            assert_eq!(got, [("DEC_REQ7", Some(HTTP))]);
        });
    }

    fn analyzer_req89(&self, t: &mut Suite) {
        t.case(
            "`@param`: 名前が、コメントを付けた要素の引数になければ DOC_REQ1。位置は、タグの後ろの名前。引数を持つのは、op、exception、effect、read、デコレータの宣言だけ。名前空間のブロックのコメントが、先",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  /**\n   * @param m ある\n   * @param nope ない\n   */\n  fn f(m: M): M;\n  /** @param wait ある\n   * @param delay ない */\n  exception Busy(wait: duration);\n  /** @param s 状態 */\n  state rows: list<M>;\n  /** @param m ある\n   * @param row ない */\n  effect fn add(m: M): effects rows.post;\n  /** @param id ある\n   * @param key ない */\n  read fn byId(id: string): M? reads rows;\n  /** @param code ある\n   * @param other ない */\n  decorator fn d(code: int);\n  /** @param n ある\n   * @param o ない */\n  decorator weight(n: int) for model;\n  /** @param w 名前付き */\n  decorator heavy = weight(3);\n  /** @param x フィールド */\n  model N {\n    /** @param y フィールド */\n    x: string;\n  }\n  /** @param u union */\n  union U {\n    /** @param v アーム */\n    A: M;\n  }\n  /** @param e union */\n  union Es {\n    /** @param g メンバー */\n    Busy;\n  }\n  /** @param c classify */\n  classify K of M {\n    /** @param k ケース */\n    A;\n  }\n  /** @param q scalar */\n  scalar Id extends string;\n}\n/** @param ns 名前空間 */\nnamespace b { }\n"),
                    marks(&[("DOC_REQ1", "ns"), ("DOC_REQ1", "nope"), ("DOC_REQ1", "delay"), ("DOC_REQ1", "s"), ("DOC_REQ1", "row"), ("DOC_REQ1", "key"), ("DOC_REQ1", "other"), ("DOC_REQ1", "o"), ("DOC_REQ1", "w"), ("DOC_REQ1", "x"), ("DOC_REQ1", "y"), ("DOC_REQ1", "u"), ("DOC_REQ1", "v"), ("DOC_REQ1", "e"), ("DOC_REQ1", "g"), ("DOC_REQ1", "c"), ("DOC_REQ1", "k"), ("DOC_REQ1", "q")]),
                );
            },
        );
        t.case(
            "`@throws` と `@see`: 例外を指さない `@throws` の名前と、宣言を指さない `@see` の名前は DOC_REQ1。op と effect のほかの要素の `@throws` は、投げる例外にあるかを、見ない",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  exception E;\n  exception F;\n  union Errs { E; F; }\n  /**\n   * @throws E ある\n   * @throws Nope ない\n   * @throws M 例外でない\n   * @throws Errs union\n   * @see g\n   * @see M\n   * @see Nothing\n   * @see M.id\n   */\n  fn f(): throws E;\n  /**\n   * @throws F\n   * @throws Lost\n   */\n  model N { x: string; }\n  /** @throws E */\n  exception G(n: int);\n  /** @throws E */\n  decorator fn d(code: int);\n  state rows: list<M>;\n  /** @throws E */\n  read fn g(): M[] reads rows;\n}\n/** @throws a.E\n * @throws a.Gone\n * @see a.M */\nnamespace b { }\n"),
                    marks(&[("DOC_REQ1", "a.Gone"), ("DOC_REQ1", "Nope"), ("DOC_REQ1", "M"), ("DOC_REQ1", "Errs"), ("DOC_REQ1", "Nothing"), ("DOC_REQ1", "M.id"), ("DOC_REQ1", "Lost")]),
                );
            },
        );
        t.case(
            "二度書いた `@param` の名前と、同じ例外を指す `@throws` は、二つ目から DOC_REQ2。引数にない名前と、例外を指さない名前は、二度書いても DOC_REQ1。`@see` は、何度でも書ける",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  exception E;\n  /**\n   * @param m 一度目\n   * @param m 二度目\n   * @param m 三度目\n   * @param x 一度目\n   * @param x 二度目\n   * @throws E 一度目\n   * @throws a.E 二度目\n   * @throws Nope 一度目\n   * @throws Nope 二度目\n   * @see M\n   * @see M\n   */\n  fn f(m: M): M throws E;\n  /**\n   * @throws E\n   * @throws E\n   */\n  model N { x: string; }\n}\n"),
                    marks(&[("DOC_REQ2", "m"), ("DOC_REQ2", "m"), ("DOC_REQ1", "x"), ("DOC_REQ1", "x"), ("DOC_REQ2", "a.E"), ("DOC_REQ1", "Nope"), ("DOC_REQ1", "Nope"), ("DOC_REQ2", "E")]),
                );
            },
        );
        t.case(
            "op の `@throws`: ほかの名前空間から見た、その op の例外になければ DOC_REQ1。配線が伝える例外と、`outer throws` の例外は、書ける。effect の `@throws` は、その `throws` になければ DOC_REQ1",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  exception E;\n  exception F;\n  exception Net;\n  state rows: list<M>;\n  /**\n   * @throws E 投げる\n   * @throws F 投げない\n   */\n  fn leaf(m: M): M throws E;\n  /**\n   * @throws E 伝える\n   * @throws F 投げない\n   */\n  fn wiring(m: M): M {\n    return leaf(m);\n  }\n  decorator fn door(): outer throws Net;\n  /**\n   * @throws Net 外から見たときだけ\n   * @throws E 投げない\n   */\n  @door\n  fn fetch(m: M): M;\n  /**\n   * @throws E 投げる\n   * @throws F 投げない\n   */\n  effect fn add(m: M): throws E effects rows.post;\n  /** @throws E 投げない */\n  effect fn put(m: M): effects rows.put;\n}\n"),
                    marks(&[("DOC_REQ1", "F"), ("DOC_REQ1", "F"), ("DOC_REQ1", "E"), ("DOC_REQ1", "F"), ("DOC_REQ1", "E")]),
                );
            },
        );
        t.case(
            "op の `throws` の節か、effect の `throws` に、代わりの例外があれば、投げる例外は、見ない",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  exception E;\n  exception F;\n  state rows: list<M>;\n  /** @throws F */\n  fn f(): throws E, Nope;\n  /** @throws F */\n  effect fn add(m: M): throws Lost effects rows.post;\n}\n"),
                    marks(&[("RES_REQ1", "Nope"), ("RES_REQ1", "Lost")]),
                );
            },
        );
        t.case(
            "デコレータのタグ: 指す宣言が、`@hint` の付いた、`rest` でない `string` の引数一つの `decorator fn` か `decorator … for` でなければ DEC_REQ25。位置は、`@` の後ろの名前。省ける引数は、書ける。指す宣言のないタグは、見ない",
            || {
                assert_eq!(
                    marked("namespace note {\n  @hint\n  decorator context(text: string) for model, field, case, classify;\n  @hint\n  decorator opt(text: string?) for model;\n  @hint\n  decorator fn onOp(text: string);\n  decorator plain(text: string) for model;\n  @hint\n  decorator mark for model;\n  @hint\n  decorator weight(n: int) for model;\n  @hint\n  decorator owner(doc: string, heading: string) for model;\n  @hint\n  decorator words(...texts: string) for model;\n  @hint\n  decorator either(value: string | int) for model;\n  decorator fixed = context(\"決まった文章\");\n}\nnamespace a {\n  /**\n   * @note.context 書ける\n   * @note.opt 書ける\n   * @note.plain 印がない\n   * @note.mark 引数がない\n   * @note.weight 3\n   * @note.owner 二つ\n   * @note.words 残り\n   * @note.either 二つの型\n   * @note.fixed 名前付き\n   * @note.nope ない\n   * @note.onOp 付け先が違う\n   */\n  model M {\n    /** @note.context 書ける\n     * @note.plain 印がない */\n    id: string;\n  }\n  /** @note.context 書ける */\n  classify K of M {\n    /** @note.context 書ける\n     * @note.fixed 名前付き */\n    A;\n  }\n  /** @note.onOp 書ける */\n  fn f();\n}\n"),
                    marks(&[("RES_REQ1", "note.nope"), ("DEC_REQ1", "note.onOp"), ("DEC_REQ1", "note.plain"), ("DEC_REQ25", "note.plain"), ("DEC_REQ25", "note.mark"), ("DEC_REQ25", "note.weight"), ("DEC_REQ25", "note.owner"), ("DEC_REQ25", "note.words"), ("DEC_REQ25", "note.either"), ("DEC_REQ25", "note.fixed"), ("DEC_REQ25", "note.fixed")]),
                );
            },
        );
        t.case(
            "アームに、その場で書いた model のフィールドと、`ambient` の値のコメントも、見る。名前空間のブロックのコメントの名前は、ブロックを書いた所から探す。ケースのタグは、そのケースに当たる宣言で確かめる: 当たる宣言がなければ、DEC_REQ1 だけ",
            || {
                assert_eq!(
                    marked("/** @see inner */\nnamespace a {\n  model M { id: string; }\n  fn inner();\n  union U {\n    X: {\n      /** @param z フィールド */\n      f: string;\n    };\n  }\n  classify K of M {\n    /** @a.plainK 印がない */\n    A;\n  }\n  classify J of M {\n    /** @a.plainK 当たらない */\n    B;\n  }\n  decorator plainK(text: string) for case of K;\n  /** @param x ambient\n   * @see Nothing */\n  ambient bounds: M;\n}\n"),
                    marks(&[("DEC_REQ1", "a.plainK"), ("DOC_REQ1", "inner"), ("DOC_REQ1", "z"), ("DEC_REQ25", "a.plainK"), ("DOC_REQ1", "x"), ("DOC_REQ1", "Nothing")]),
                );
            },
        );
        t.case(
            "同じ名前の op の、後ろの宣言（RES_REQ6）の `@throws` は、その宣言の例外で確かめる",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  exception E;\n  exception Net;\n  decorator fn door(): outer throws Net;\n  fn fetch(m: M): M throws E;\n  /**\n   * @throws Net 外から見たときだけ\n   * @throws E 投げない\n   */\n  @door\n  fn fetch(m: M): M;\n}\n"),
                    marks(&[("RES_REQ6", "fetch"), ("DOC_REQ1", "E")]),
                );
            },
        );
        t.case("語彙のファイルのコメントも、見る。一つのコメントの中は、タグを書いた順", || {
            let found = parse_with(
                &[(PATH, "namespace a {\n  fn f();\n}\n")],
                &[(HTTP, "namespace http {\n  decorator plain(text: string) for model;\n  /**\n   * @http.plain 印がない\n   * @param nope ない\n   * @see Nothing\n   */\n  model G { }\n}\n")],
            );
            let got: Vec<(&str, Option<&str>)> = found.iter().map(|d| (d.code.as_str(), d.file.as_deref())).collect();
            assert_eq!(got, [("DEC_REQ25", Some(HTTP)), ("DOC_REQ1", Some(HTTP)), ("DOC_REQ1", Some(HTTP))]);
        });
    }

    fn analyzer_req90(&self, t: &mut Suite) {
        t.case(
            "例外の分類: `any exception as …` を持たないケースと、二つ持つケースと、`X as …` を持つケースは CLS_REQ10。位置は、ケースの名前",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  exception Failed;\n  exception Broken;\n  model M { id: string; }\n  classify C of any exception {\n    None;\n    Twice: any exception as Failed, any exception as Broken;\n    Value: M as M;\n    Mixed: any exception as Failed, M as M;\n    Rest: any exception as else;\n  }\n}\n", "CLS_REQ10"),
                    marks(&[("CLS_REQ10", "None"), ("CLS_REQ10", "Twice"), ("CLS_REQ10", "Value"), ("CLS_REQ10", "Mixed")]),
                );
            },
        );
        t.case(
            "例外の分類: 前に書いた名前と、同じ例外を指す名前は CLS_REQ10。位置は、その名前。前のケースの名前も、同じケースの前の名前も数え、例外の union は、メンバーの例外に開く",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  exception Failed;\n  exception Broken;\n  exception Lost;\n  union Transport { Broken; Lost; }\n  classify C of any exception {\n    Soft: any exception as Failed | Failed;\n    Hard: any exception as Transport;\n    Late: any exception as Lost | Failed;\n    Other: any exception as else;\n  }\n}\n", "CLS_REQ10"),
                    marks(&[("CLS_REQ10", "Failed"), ("CLS_REQ10", "Lost"), ("CLS_REQ10", "Failed")]),
                );
            },
        );
        t.case(
            "例外の分類: 同じ例外は、別の classify の名前と比べない。union の名前が、前の名前と同じ例外を指せば、その union の名前が CLS_REQ10",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  exception Failed;\n  exception Broken;\n  union Transport { Broken; Failed; }\n  classify C of any exception {\n    Soft: any exception as Failed;\n  }\n  classify D of any exception {\n    Soft: any exception as Failed;\n    Hard: any exception as Transport;\n  }\n}\n", "CLS_REQ10"),
                    marks(&[("CLS_REQ10", "Transport")]),
                );
            },
        );
        t.case(
            "例外の分類: 指す例外が代わり `$missing:exception` の名前は、診断にせず、前に書いた名前にも数えない。数が合わないケースの名前は、前に書いた名前に数えない",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  exception Failed;\n  model M { id: string; }\n  union Odd { M; }\n  classify C of any exception {\n    Soft: any exception as Nope | Nope;\n    Hard: any exception as Odd | Odd;\n    Twice: any exception as Failed, any exception as Failed;\n    Once: any exception as Failed;\n  }\n}\n", "CLS_REQ10"),
                    marks(&[("CLS_REQ10", "Twice")]),
                );
            },
        );
        t.case(
            "例外の分類: union の指す例外の一部が代わり `$missing:exception` でも、残りの例外は、前に書いた名前と比べる",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  exception Failed;\n  model M { id: string; }\n  union Part { M; Failed; }\n  classify C of any exception {\n    Soft: any exception as Failed;\n    Hard: any exception as Part;\n  }\n}\n", "CLS_REQ10"),
                    marks(&[("CLS_REQ10", "Part")]),
                );
            },
        );
        t.case(
            "例外の分類でない classify の `any exception as …` は CLS_REQ10。位置は、その `any`。対象が `never` の classify も",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  exception Failed;\n  model M { id: string; }\n  classify C of M {\n    A: any exception as Failed, any exception as else;\n    B;\n  }\n  classify N of never {\n    A: any exception as Failed;\n  }\n}\n", "CLS_REQ10"),
                    marks(&[("CLS_REQ10", "any"), ("CLS_REQ10", "any"), ("CLS_REQ10", "any")]),
                );
            },
        );
        t.case(
            "診断の並び: CLS_REQ10 は、どの classify の `as else`（CLS_REQ7）と `as none`（CLS_REQ8）の診断よりも後ろで、classify を書いた順",
            || {
                assert_eq!(
                    marked("namespace a {\n  exception Failed;\n  model M { id: string; }\n  classify C of any exception {\n    A;\n  }\n  classify D of M {\n    A: M as else;\n  }\n  classify E of M {\n    A: any exception as Failed;\n  }\n}\n"),
                    marks(&[("CLS_REQ7", "else"), ("CLS_REQ10", "A"), ("CLS_REQ10", "any")]),
                );
            },
        );
    }

    fn analyzer_req91(&self, t: &mut Suite) {
        t.case(
            "包む相手を受ける引数の名前で始まる、値の位置の名前は DEC_REQ15。位置は、最初の要素。呼び出しの名前は、当たらない",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  fn note(label: string);\n  decorator fn d(next: fn) {\n    note(next);\n    note(next.label);\n    next();\n  }\n}\n", "DEC_REQ15"),
                    marks(&[("DEC_REQ15", "next"), ("DEC_REQ15", "next")]),
                );
            },
        );
        t.case(
            "型を持たない `decorator fn` の引数（`any …`、`|` でつないだ型、残りの引数）で始まる、値の位置と呼び出しの名前は DEC_REQ19。型を一つ書いた引数は、当たらない",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  state log: list<string>;\n  fn note(text: string);\n  decorator fn d(next: fn, target: any state, value: string | int, label: string, ...labels: string) {\n    note(target);\n    note(value);\n    note(label);\n    note(labels);\n    target.post(label);\n    next();\n  }\n}\n", "DEC_REQ19"),
                    marks(&[("DEC_REQ19", "target"), ("DEC_REQ19", "value"), ("DEC_REQ19", "labels"), ("DEC_REQ19", "target")]),
                );
            },
        );
        t.case(
            "診断の並び: ほかの、本体の名前の診断と合わせて、書いた順",
            || {
                assert_eq!(
                    marked("namespace a {\n  fn note(text: string);\n  decorator fn d(next: fn, ...labels: string) {\n    note(nope);\n    note(next);\n    note(labels);\n    next();\n  }\n}\n"),
                    marks(&[("RES_REQ1", "nope"), ("DEC_REQ15", "next"), ("DEC_REQ19", "labels")]),
                );
            },
        );
    }

    fn analyzer_req92(&self, t: &mut Suite) {
        t.case(
            "包む相手の呼び出しに書いた引数は DEC_REQ15。位置は、最初の引数",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  decorator fn d(next: fn) {\n    next(\"x\", \"y\");\n  }\n}\n", "DEC_REQ15"),
                    marks(&[("DEC_REQ15", "\"x\"")]),
                );
            },
        );
        t.case(
            "`for` の本体と、`disjoint` のアームの中の呼び出しは DEC_REQ15。位置は、呼び出し。`match` のアームの中は、当たらない",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  model T { ok: boolean; }\n  fn ticket(): T;\n  classify Gate of T { Open; Closed; }\n  fn ids(): string[];\n  fn note();\n  decorator fn d(next: fn) {\n    val all = ids();\n    for (val id of all) {\n      next();\n    }\n    disjoint {\n      note();\n      next();\n    }\n    val t = ticket();\n    match (t by Gate) {\n      Open => next();\n      Closed => note();\n    }\n  }\n}\n", "DEC_REQ15"),
                    marks(&[("DEC_REQ15", "next()"), ("DEC_REQ15", "next()")]),
                );
            },
        );
        t.case(
            "囲む `try` の、`catch` のブロックの中と、`try` のブロックの最初の文でない呼び出しは DEC_REQ15。外の `try` のブロックの最初の文が、中の `try` なら、中の呼び出しも、当たる",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  fn note();\n  decorator fn first(next: fn) {\n    try {\n      next();\n    } catch (e) {\n      throw e;\n    }\n  }\n  decorator fn late(next: fn) {\n    try {\n      note();\n      next();\n    } catch (e) {\n      next();\n    }\n  }\n  decorator fn nested(next: fn) {\n    try {\n      try {\n        next();\n      } catch (e) {\n        throw e;\n      }\n    } catch (e) {\n      throw e;\n    }\n  }\n}\n", "DEC_REQ15"),
                    marks(&[("DEC_REQ15", "next()"), ("DEC_REQ15", "next()"), ("DEC_REQ15", "next()")]),
                );
            },
        );
        t.case(
            "`try` の中の `for` の中の呼び出しは、`for` の行にだけ当たり、診断は一つ",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  fn ids(): string[];\n  decorator fn d(next: fn) {\n    try {\n      val all = ids();\n      for (val id of all) {\n        next();\n      }\n    } catch (e) {\n      throw e;\n    }\n  }\n}\n", "DEC_REQ15"),
                    marks(&[("DEC_REQ15", "next()")]),
                );
            },
        );
        t.case(
            "引数を書いた呼び出しが、`for` の中にもあれば、診断は二つで、引数の診断が、先",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  fn ids(): string[];\n  decorator fn d(next: fn) {\n    val all = ids();\n    for (val id of all) {\n      next(id);\n    }\n  }\n}\n", "DEC_REQ15"),
                    marks(&[("DEC_REQ15", "id"), ("DEC_REQ15", "next(id)")]),
                );
            },
        );
    }

    fn analyzer_req93(&self, t: &mut Suite) {
        t.case(
            "`decorator fn`: 本体と、包む相手を受ける引数の、どちらかだけを持てば DEC_REQ24。位置は、本体だけなら宣言の名前、引数だけなら、その引数の名前",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  fn note();\n  decorator fn bodied() {\n    note();\n  }\n  decorator fn bare(next: fn);\n  decorator fn both(next: fn) {\n    next();\n  }\n  decorator fn neither();\n}\n", "DEC_REQ24"),
                    marks(&[("DEC_REQ24", "bodied"), ("DEC_REQ24", "next")]),
                );
            },
        );
        t.case(
            "`decorator fn`: 本体を持ち、包む相手を受ける引数と同じ名前の引数（残りの引数も）を持てば DEC_REQ24。位置は、包む相手を受ける引数の名前",
            || {
                assert_eq!(
                    marked("namespace a {\n  decorator fn twice(next: fn, next: int) {\n    next();\n  }\n  decorator fn rest(go: fn, ...go: string) {\n    go();\n  }\n}\n")
                        .into_iter()
                        .filter(|(code, _)| code == "DEC_REQ24")
                        .collect::<Vec<_>>(),
                    marks(&[("DEC_REQ24", "next"), ("DEC_REQ24", "go")]),
                );
            },
        );
        t.case(
            "`decorator fn`: 本体の道のどれかで、包む相手を、一度も呼ばないか、二度以上呼べば DEC_REQ16。宣言ごとに一つ。位置は、宣言の名前",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  exception Denied;\n  model T { ok: boolean; }\n  fn ticket(): T;\n  fn label(): string;\n  classify Gate of T { Open; Closed; Held; }\n  fn note();\n  \
                     decorator fn none(next: fn) {\n    note();\n  }\n  \
                     decorator fn many(next: fn) {\n    next();\n    next();\n    next();\n  }\n  \
                     decorator fn half(next: fn) {\n    val t = ticket();\n    match (t by Gate) {\n      Open => next();\n      Closed => note();\n      Held => throw Denied;\n    }\n  }\n  \
                     decorator fn blocks(next: fn) {\n    val t = ticket();\n    match (t by Gate) {\n      Open => {\n        note();\n        next();\n      };\n      else => {\n        next();\n        next();\n      };\n    }\n  }\n  \
                     decorator fn valued(next: fn) {\n    val t = ticket();\n    val s = match (t by Gate) {\n      Open => {\n        next();\n        return label();\n      };\n      else => \"none\";\n    };\n    note();\n  }\n  \
                     decorator fn both(next: fn) {\n    val t = ticket();\n    match (t by Gate) {\n      Open => note();\n      Closed => next();\n      Held => {\n        next();\n        next();\n      };\n    }\n  }\n}\n", "DEC_REQ16"),
                    marks(&[("DEC_REQ16", "none"), ("DEC_REQ16", "many"), ("DEC_REQ16", "half"), ("DEC_REQ16", "blocks"), ("DEC_REQ16", "valued"), ("DEC_REQ16", "both")]),
                );
            },
        );
        t.case(
            "`decorator fn`: 例外を投げて終わる道（`throw` のアームと、`throw` で終わるアームのブロック）は数えず、`try` の文は、`try` のブロックの中で数える。包む相手を受ける引数のない宣言は、当たらない",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  exception Denied;\n  model T { ok: boolean; }\n  fn ticket(): T;\n  fn label(): string;\n  classify Gate of T { Open; Closed; }\n  fn note();\n  \
                     decorator fn guarded(next: fn) {\n    val t = ticket();\n    match (t by Gate) {\n      Open => next();\n      Closed => throw Denied;\n    }\n  }\n  \
                     decorator fn blocked(next: fn) {\n    val t = ticket();\n    match (t by Gate) {\n      Open => next();\n      Closed => {\n        note();\n        throw Denied;\n      };\n    }\n  }\n  \
                     decorator fn tried(next: fn) {\n    try {\n      next();\n      note();\n    } catch (e) {\n      note();\n    }\n  }\n  \
                     decorator fn valued(next: fn) {\n    val t = ticket();\n    val s = match (t by Gate) {\n      Open => {\n        next();\n        return label();\n      };\n      Closed => {\n        next();\n        return label();\n      };\n    };\n    note();\n  }\n  \
                     decorator fn assigned(next: fn) {\n    val t = ticket();\n    val s: string;\n    s = match (t by Gate) {\n      Open => {\n        next();\n        return label();\n      };\n      Closed => {\n        next();\n        return label();\n      };\n    };\n    note();\n  }\n  \
                     decorator fn bodied() {\n    note();\n  }\n}\n", "DEC_REQ16"),
                    marks(&[]),
                );
            },
        );
        t.case(
            "`implicit calls` の節: 本体を持つ `decorator fn` と、付け先に op、read、effect、param でないものを持つ `for` の形は DEC_REQ26。位置は、最初の節の `implicit`",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  implicit fn note();\n  implicit fn trace();\n  decorator fn wrapped(next: fn): implicit calls note {\n    next();\n  }\n  decorator fn plain(): implicit calls note;\n  decorator onModel for model: implicit calls note;\n  decorator mixed for op, state: implicit calls note;\n  decorator fine for op, read fn, effect fn, param: implicit calls note;\n  decorator twice for case:\n    implicit calls note\n    implicit calls trace;\n}\n", "DEC_REQ26"),
                    marks(&[("DEC_REQ26", "implicit"), ("DEC_REQ26", "implicit"), ("DEC_REQ26", "implicit"), ("DEC_REQ26", "implicit")]),
                );
            },
        );
        t.case(
            "`implicit calls` の相手: `implicit read fn` は、付け先が `read fn` だけ、`implicit effect fn` は `effect fn` だけでなければ DEC_REQ27。位置は、書いた名前ごと",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  model M { id: string; }\n  implicit read fn pick(): M[];\n  implicit effect fn put(row: M);\n  implicit fn note();\n  decorator fn onOp(): implicit calls pick, note;\n  decorator both for read fn, effect fn: implicit calls pick, put, pick;\n  decorator onRead for read fn: implicit calls pick, put;\n  decorator onEffect for effect fn: implicit calls put;\n}\n", "DEC_REQ27"),
                    marks(&[("DEC_REQ27", "pick"), ("DEC_REQ27", "pick"), ("DEC_REQ27", "put"), ("DEC_REQ27", "pick"), ("DEC_REQ27", "put")]),
                );
            },
        );
        t.case(
            "診断の並び: 説明のコメントのタグ（DOC_REQ1）の診断の後ろ。宣言を書いた順で、一つの宣言の中は、書いた順",
            || {
                let found = marked("namespace a {\n  implicit read fn pick(): string[];\n  fn note();\n  decorator fn early(next: fn): implicit calls pick;\n  decorator fn dup(go: fn, go: int) {\n    note();\n  }\n  /**\n   * @param nope ない\n   */\n  fn f();\n}\n");
                assert_eq!(found, marks(&[("DOC_REQ1", "nope"), ("DEC_REQ24", "next"), ("DEC_REQ27", "pick"), ("DEC_REQ16", "dup"), ("DEC_REQ24", "go")]));
            },
        );
    }

    fn analyzer_req82(&self, t: &mut Suite) {
        t.case(
            "配線の本体の `val` の型の式の、宣言の先を辿る名前と、`on` の後ろのケースも、同じ",
            || {
                assert_diagnostics(
                    "model M { id: string; }\nclassify K of M { A; B; }\nunion U { X: M; Y: string; }\nfn f() {\n  val q: M.id;\n  val r: M on K.Q;\n  val t: U.X;\n  val v: M on K.A;\n}\n",
                    &[spans(REACH, 5, 12, 2), spans(REACH, 6, 17, 1), at(REJECTED, "U.X")],
                );
            },
        );
        t.case(
            "型の式、節、`extends` の先、名前だけの union のメンバー、デコレータの適用: 辿れない要素は RES_REQ3（位置は、辿れない、最初の要素。二つ目から後ろの要素は、辿れない）。辿れる要素一つは RES_REQ4（位置は、名前の全体）",
            || {
                assert_eq!(
                    marked("namespace o {\n  model P { id: string; }\n  state os: list<P>;\n  classify OPhase of os { Idle; Busy; }\n  fn og(): void;\n}\nnamespace a {\n  model M { x: string; }\n  scalar S extends string;\n  exception E;\n  union V { Ready: M; }\n  state s: list<M>;\n  classify C of M { A; B; }\n  classify Stock of s { None; Some; }\n  classify Failure of any exception { Soft: any exception as E; Rest: any exception as else; }\n  fn plain(): void;\n  fn t1(): S.foo;\n  fn t2(): M.x;\n  fn t3(): V.Ready;\n  fn t4(): E.x;\n  fn t5(): s.post;\n  fn t6(): C.A;\n  fn t7(): o.P.id;\n  fn t8(): M.x.y;\n  fn t9(): V.Ready.x;\n  fn t10(): V.Nope;\n  fn k1(): void reads M.x;\n  fn k2(): void reads s.post;\n  fn k3(): void throws E.x;\n  model X extends M.x { }\n  union W { E.x; }\n  @M.x\n  fn k4(): void;\n}\n"),
                    marks(&[("RES_REQ3", "foo"), ("RES_REQ3", "x"), ("RES_REQ4", "V.Ready"), ("RES_REQ3", "x"), ("RES_REQ4", "s.post"), ("RES_REQ4", "C.A"), ("RES_REQ3", "id"), ("RES_REQ3", "x"), ("RES_REQ3", "x"), ("RES_REQ3", "Nope"), ("RES_REQ3", "x"), ("RES_REQ4", "s.post"), ("RES_REQ3", "x"), ("RES_REQ3", "x"), ("RES_REQ3", "x"), ("RES_REQ3", "x")])
                );
            },
        );
        t.case(
            "`on` の後ろのケース: 値か op を対象にした classify のケースは、診断にしない。classify にないケースと、ケースの先は RES_REQ3。状態の分類、例外の分類、union のアームは RES_REQ4",
            || {
                assert_eq!(
                    marked("namespace o {\n  model P { id: string; }\n  state os: list<P>;\n  classify OPhase of os { Idle; Busy; }\n  fn og(): void;\n}\nnamespace a {\n  model M { x: string; }\n  scalar S extends string;\n  exception E;\n  union V { Ready: M; }\n  state s: list<M>;\n  classify C of M { A; B; }\n  classify Stock of s { None; Some; }\n  classify Failure of any exception { Soft: any exception as E; Rest: any exception as else; }\n  fn plain(): void;\n  fn n0(m: M on C.A | C.B): void;\n  fn n1(m: M on C.Z): void;\n  fn n2(m: M on V.Ready): void;\n  fn n3(m: M on Stock.Some): void;\n  fn n4(m: M on Failure.Soft): void;\n  fn n5(m: M on M.x): void;\n  fn n6(m: M on C.A.B): void;\n  fn n7(m: M on Stock.Zzz): void;\n  fn n8(m: M on C.A | C.Z): void;\n}\n"),
                    marks(&[("RES_REQ3", "Z"), ("RES_REQ4", "V.Ready"), ("RES_REQ4", "Stock.Some"), ("RES_REQ4", "Failure.Soft"), ("RES_REQ3", "x"), ("RES_REQ3", "B"), ("RES_REQ3", "Zzz"), ("RES_REQ3", "Z")])
                );
            },
        );
        t.case(
            "効果の宛先 `effects S.op`: 別の名前空間の state は RES_REQ5（位置は、宣言の部分）。同じ名前空間の state は、診断にしない。state でない宣言の先は RES_REQ3。op の `effects` の節の state は、別の名前空間でも、診断にしない",
            || {
                assert_eq!(
                    marked("namespace o {\n  model P { id: string; }\n  state os: list<P>;\n  classify OPhase of os { Idle; Busy; }\n  fn og(): void;\n}\nnamespace a {\n  model M { x: string; }\n  scalar S extends string;\n  exception E;\n  union V { Ready: M; }\n  state s: list<M>;\n  classify C of M { A; B; }\n  classify Stock of s { None; Some; }\n  classify Failure of any exception { Soft: any exception as E; Rest: any exception as else; }\n  fn plain(): void;\n  effect fn e0(): effects s.post;\n  effect fn e1(): effects o.os.post;\n  effect fn e2(): effects M.put;\n  effect fn e3(): effects plain.post;\n  fn k1(): void effects s.post { e0(); }\n  fn k2(): void effects o.os.post { e0(); }\n  fn k3(): void effects M.put { e0(); }\n}\n"),
                    marks(&[("RES_REQ5", "o.os"), ("RES_REQ3", "put"), ("RES_REQ3", "post"), ("RES_REQ3", "put")])
                );
            },
        );
        t.case(
            "遷移の宛先 `effects X as A -> B`: 別の名前空間の state と、状態の分類は RES_REQ5（位置は、その名前）。同じ名前空間のものは、診断にしない。state の先は RES_REQ3",
            || {
                assert_eq!(
                    marked("namespace o {\n  model P { id: string; }\n  state os: list<P>;\n  classify OPhase of os { Idle; Busy; }\n  fn og(): void;\n}\nnamespace a {\n  model M { x: string; }\n  scalar S extends string;\n  exception E;\n  union V { Ready: M; }\n  state s: list<M>;\n  classify C of M { A; B; }\n  classify Stock of s { None; Some; }\n  classify Failure of any exception { Soft: any exception as E; Rest: any exception as else; }\n  fn plain(): void;\n  effect fn r0(): effects Stock as None -> Some;\n  effect fn r1(): effects s as Empty -> HasItems;\n  effect fn r2(): effects o.os as Empty -> HasItems;\n  effect fn r3(): effects o.OPhase as Idle -> Busy;\n  effect fn r4(): effects s.x as A -> B;\n}\n"),
                    marks(&[("RES_REQ5", "o.os"), ("RES_REQ5", "o.OPhase"), ("RES_REQ3", "x")])
                );
            },
        );
        t.case(
            "op の `calls` の節: 同じ名前空間の state の操作は、診断にしない。別の名前空間の state の操作は RES_REQ5（位置は、名前の全体）。辿れない要素は RES_REQ3。ケースとアームは RES_REQ4。`implicit calls` の節の state の操作は RES_REQ4",
            || {
                assert_eq!(
                    marked("namespace o {\n  model P { id: string; }\n  state os: list<P>;\n  classify OPhase of os { Idle; Busy; }\n  fn og(): void;\n}\nnamespace a {\n  model M { x: string; }\n  scalar S extends string;\n  exception E;\n  union V { Ready: M; }\n  state s: list<M>;\n  classify C of M { A; B; }\n  classify Stock of s { None; Some; }\n  classify Failure of any exception { Soft: any exception as E; Rest: any exception as else; }\n  fn plain(): void;\n  fn c0(): calls s.post, o.og;\n  fn c1(): calls o.os.post;\n  fn c2(): calls s.patch;\n  fn c3(): calls plain.x;\n  fn c4(): calls C.A, V.Ready;\n  decorator fn d1(): implicit calls s.post;\n}\n"),
                    marks(&[("RES_REQ5", "o.os.post"), ("RES_REQ3", "patch"), ("RES_REQ3", "x"), ("RES_REQ4", "C.A"), ("RES_REQ4", "V.Ready"), ("RES_REQ4", "s.post")])
                );
            },
        );
        t.case(
            "行の遷移の `as` の後ろの名前: classify の先の要素一つは、対象を問わず、その classify のケースでなくても、診断にしない。残りが、二つ以上なら RES_REQ3（位置は、辿れない、最初の要素: `C.A.B` の `B`、`C.Z.B` の `Z`）。classify でない宣言の、辿れない要素は RES_REQ3、辿れる要素は RES_REQ4",
            || {
                assert_eq!(
                    marked("namespace o {\n  model P { id: string; }\n  state os: list<P>;\n  classify OPhase of os { Idle; Busy; }\n  fn og(): void;\n}\nnamespace a {\n  model M { x: string; }\n  scalar S extends string;\n  exception E;\n  union V { Ready: M; }\n  state s: list<M>;\n  classify C of M { A; B; }\n  classify Stock of s { None; Some; }\n  classify Failure of any exception { Soft: any exception as E; Rest: any exception as else; }\n  fn plain(): void;\n  effect fn w1(m: M): effects s.post as C.A;\n  effect fn w2(m: M): effects s.post as Stock.Some;\n  effect fn w3(m: M): effects s.post as Failure.Soft;\n  effect fn w4(m: M): effects s.post as else;\n  effect fn w5(m: M): effects s.post as C.Z;\n  effect fn w9(m: M): effects s.post as C.Z.B;\n  effect fn w6(m: M): effects s.post as M.x;\n  effect fn w7(m: M): effects s.post as V.Ready;\n  effect fn w8(m: M): effects s.post as C.A.B;\n}\n"),
                    marks(&[("RES_REQ3", "Z"), ("RES_REQ3", "x"), ("RES_REQ4", "V.Ready"), ("RES_REQ3", "B")])
                );
            },
        );
        t.case(
            "宣言の部分が、頭に誤りのある宣言を指す名前は、診断にしない",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  classify Broken M { A; }\n  fn Odd(: void;\n  fn f(m: M on Broken.A): Broken.A;\n  fn g(): calls Odd.x;\n  effect fn e(): effects Odd.post;\n}\n")
                        .into_iter()
                        .filter(|(code, _)| code.starts_with("RES_"))
                        .collect::<Vec<_>>(),
                    marks(&[])
                );
            },
        );
        t.case(
            "名前空間の名前でもある、先頭の要素一つは、宣言の部分に、しない: 同じ名前の model の先を辿る RES_REQ3 に、ならない",
            || {
                assert_eq!(
                    marked("namespace c {\n  model T { id: string; }\n}\nnamespace a {\n  model c { id: string; }\n  fn f(): c.T;\n  fn g(): c.T.id;\n  fn h(): c.id;\n}\n"),
                    marks(&[("RES_REQ1", "c.id"), ("RES_REQ3", "id")])
                );
            },
        );
        t.case(
            "語彙のファイルに書いた名前も、診断にする",
            || {
                assert_with(
                    &[],
                    &[(
                        HTTP,
                        "namespace http {\n  model M { id: string; }\n  fn f(): M.id;\n}\n",
                    )],
                    &[in_file(spans(REACH, 3, 13, 2), HTTP)],
                );
            },
        );
        t.case(
            "見ない位置の名前は、診断にしない: `any effect on` の後ろ、デコレータの宣言の引数の型。その位置の型の式の、`on` の後ろのケースは、見る",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  state s: list<M>;\n  classify C of M { A; B; }\n  decorator fn d1(e: any effect on s.put);\n  decorator fn d2(m: M.id);\n  decorator fn d3(m: M on C.Z);\n}\n"),
                    marks(&[("RES_REQ3", "Z")])
                );
            },
        );
        t.case(
            "辿れる要素は、宣言の部分が指す宣言（同じ名前の宣言のうち、先頭に書いたもの）の、アームと、ケース: 名前だけのメンバーと、後ろに書いた宣言のものは、辿れない",
            || {
                let found = marked("namespace a {\n  model M { id: string; }\n  exception E;\n  union V { Ready: M; E; }\n  union V { Late: M; }\n  classify C of M { A; }\n  classify C of M { Z; }\n  fn f(a: V.E, b: V.Late, c: M on C.Z, d: M on C.A): void;\n}\n");
                let reached: Vec<_> = found
                    .into_iter()
                    .filter(|(code, _)| code == REACH)
                    .collect();
                assert_eq!(
                    reached,
                    marks(&[("RES_REQ3", "E"), ("RES_REQ3", "Late"), ("RES_REQ3", "Z")])
                );
            },
        );
        t.case(
            "仕様と語彙に、同じ名前の宣言があれば、辿れる要素は、仕様の宣言のもの",
            || {
                let found = parse_with(
                    &[(PATH, "classify C of M { A; }\nmodel M { id: string; }\nfn f(m: M on C.Z): void;\n")],
                    &[(HTTP, "classify C of M { Z; }\n")],
                );
                let reached: Vec<_> = found.into_iter().filter(|d| d.code == REACH).collect();
                assert_matches("", reached, &[spans(REACH, 3, 16, 1)]);
            },
        );
        t.case(
            "ファイルの直下の state は、名前空間の中から見て、別の名前空間のもの",
            || {
                assert_eq!(
                    marked("state rows: list<string>;\neffect fn top(): effects rows.post;\nnamespace b {\n  effect fn e(): effects rows.post;\n  fn c(): calls rows.post;\n}\n"),
                    marks(&[("RES_REQ5", "rows"), ("RES_REQ5", "rows.post")])
                );
            },
        );
        t.case(
            "診断にしない名前: 効果の戻り値、型の式を二つ以上書いた classify の対象、ケースの `as` の前、scalar の `extends` の先の、形の中、アームと混ざった union の、名前だけのメンバー",
            || {
                let found = marked("namespace a {\n  model M { id: string; }\n  exception E;\n  state s: list<M>;\n  effect fn e(): M.id effects s.post;\n  classify K of M.id, s { A; }\n  classify L of M { A: M.id as M; }\n  scalar S extends M.id[];\n  union W { Ready: M; E.x; }\n}\n");
                let named: Vec<_> = found
                    .into_iter()
                    .filter(|(code, _)| code.starts_with("RES_"))
                    .collect();
                assert_eq!(named, marks(&[]));
            },
        );
    }

    fn analyzer_req76(&self, t: &mut Suite) {
        t.case(
            "`match` の診断は TYPE_REQ8（位置は、`match` の式）: 型を持つ本体の型が、そろわない。値のない本体（`returns` を持たない op、効果、値を返さないブロック）と、ほかの本体が、混ざる（受ける側の型を持つ位置も）。リテラルの本体の型が、等しくない。値のない本体だけ、型を持たない本体、返らない本体、受ける側の型を持つ位置は、診断にしない",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { n: int; }\n  model Box { m: M; e: Email; }\n  scalar Email extends string;\n  union Word { Any: string; Fixed: \"x\"; }\n  classify K of M { A; B; }\n  fn one(m: M): M;\n  fn other(m: M): N;\n  fn maybe(m: M): M?;\n  fn log(m: M): void;\n  fn text(m: M): string;\n  fn lit(m: M): \"a\";\n  fn use(m: M?): void;\n  fn note(s: string): void;\n  fn count(n: int): void;\n  fn fail(m: M): never;\n  fn bad(m: M): Nope;\n  classify K3 of M { P; Q; R; }\n  state rows: list<M>;\n  read fn first(): M? reads rows;\n  fn run(m: M): void {\n    val a = match (m by K) { A => one(m); B => other(m); };\n    val b = match (m by K) { A => one(m); B => log(m); };\n    val c = match (m by K) { A => 1; B => \"x\"; };\n    val d = match (m by K) { A => none; B => log(m); };\n    val e = match (m by K) { A => log(m); B => log(m); };\n    val f = match (m by K) { A => one(m); B => nope(m); };\n    val g = match (m by K) { A => one(m); B => { log(m); }; };\n    val h: M = match (m by K) { A => one(m); B => log(m); };\n    val i: M? = match (m by K) { A => one(m); B => maybe(m); };\n    val j = match (m by K) { A => one(m); B => fail(m); };\n    val k = match (m by K) { A => 1; B => 1; };\n    val l: N = match (m by K) { A => other(m); B => other(m); };\n    val n = match (m by K3) { P => one(m); Q => other(m); R => nope(m); };\n    val o: M = match (m by K) { A => 1; B => log(m); };\n    val p = match (m by K) { A => one(m); B => bad(m); };\n    val q = match (m by K) { A => one(m); B => { return log(m); }; };\n    val r = match (m by K) { A => one(m); B => rows.post(m); };\n    val s = match (m by K) { A => first(); B => maybe(m); };\n    val t = match (m by K) { A => []; B => log(m); };\n    val u;\n    u = match (m by K) { A => one(m); B => log(m); };\n    val us;\n    us collect match (m by K) { A => one(m); B => log(m); };\n    val v = match (m by K) { A => { note(1); return one(m); }; B => log(m); };\n  }\n}\n"), marks(&[("RES_REQ1", "Nope"), ("TYPE_REQ8", "match (m by K) { A => one(m); B => other(m); }"), ("TYPE_REQ8", "match (m by K) { A => one(m); B => log(m); }"), ("TYPE_REQ8", "match (m by K) { A => 1; B => \"x\"; }"), ("TYPE_REQ8", "match (m by K) { A => none; B => log(m); }"), ("RES_REQ1", "nope"), ("TYPE_REQ8", "match (m by K) { A => one(m); B => { log(m); }; }"), ("TYPE_REQ8", "match (m by K) { A => one(m); B => log(m); }"), ("RES_REQ1", "nope"), ("TYPE_REQ8", "match (m by K) { A => 1; B => log(m); }"), ("TYPE_REQ8", "1"), ("TYPE_REQ8", "match (m by K) { A => one(m); B => { return log(m); }; }"), ("TYPE_REQ8", "match (m by K) { A => one(m); B => rows.post(m); }"), ("TYPE_REQ8", "match (m by K) { A => []; B => log(m); }"), ("TYPE_REQ8", "match (m by K) { A => one(m); B => log(m); }"), ("TYPE_REQ8", "match (m by K) { A => one(m); B => log(m); }"), ("TYPE_REQ8", "match (m by K) { A => { note(1); return one(m); }; B => log(m); }"), ("TYPE_REQ4", "1")]));
            },
        );
        t.case(
            "アームの本体は、受ける側の型（位置の型。なければ、式の型）に当てはめる: 外れれば TYPE_REQ8、scalar の位置の、リテラルは TYPE_REQ1。レコードは、中を確かめる。`none` の本体も、ブロックの `return` の式も、呼び出しも。中の `match` は、そのアームの本体を、外と同じ受ける側の型で確かめる",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { n: int; }\n  model Box { m: M; e: Email; }\n  scalar Email extends string;\n  union Word { Any: string; Fixed: \"x\"; }\n  classify K of M { A; B; }\n  fn one(m: M): M;\n  fn other(m: M): N;\n  fn maybe(m: M): M?;\n  fn log(m: M): void;\n  fn text(m: M): string;\n  fn lit(m: M): \"a\";\n  fn use(m: M?): void;\n  fn note(s: string): void;\n  fn count(n: int): void;\n  fn run(m: M, e: Email): M {\n    val a = match (m by K) { A => one(m); B => 1; };\n    val b = match (m by K) { A => e; B => \"x\"; };\n    val c = match (m by K) { A => one(m); B => { zz: 1 }; };\n    val d = match (m by K) { A => { return [m]; }; B => { return [none]; }; };\n    val f: N = match (m by K) { A => one(m); B => { return other(m); }; };\n    val g: M? = match (m by K) { A => { id: 1 }; B => none; };\n    val h: M = match (m by K) { A => one(m); B => { return match (m by K) { A => 1; B => other(m); }; }; };\n    val i = match (m by K) { A => one(m); B => { return match (m by K) { A => 1; B => 2; }; }; };\n    val j: N = match (m by K) { A => other(m); B => { return one(m); }; };\n    val k = match (m by K) { A => text(m); B => { return match (m by K) { A => e; B => \"x\"; }; }; };\n    val l: Email = match (m by K) { A => e; B => text(m); };\n    val n: Email? = match (m by K) { A => e; B => \"x\"; };\n    val o: Word = match (m by K) { A => text(m); B => \"x\"; };\n    val p: M = match (m by K) { A => one(m); B => none; };\n    val q: M = match (m by K) { A => one(m); B => { return none; }; };\n    val r: M? = match (m by K) { A => one(m); B => none; };\n    return match (m by K) { A => other(m); B => { id: \"a\" }; };\n  }\n}\n"), marks(&[("TYPE_REQ8", "1"), ("TYPE_REQ1", "\"x\""), ("TYPE_REQ5", "zz"), ("BIND_REQ4", "{ zz: 1 }"), ("TYPE_REQ8", "[none]"), ("TYPE_REQ8", "one(m)"), ("TYPE_REQ4", "1"), ("TYPE_REQ8", "1"), ("TYPE_REQ8", "other(m)"), ("TYPE_REQ8", "match (m by K) { A => one(m); B => { return match (m by K) { A => 1; B => 2; }; }; }"), ("TYPE_REQ8", "one(m)"), ("TYPE_REQ1", "text(m)"), ("TYPE_REQ1", "\"x\""), ("TYPE_REQ19", "\"x\""), ("TYPE_REQ8", "none"), ("TYPE_REQ8", "none"), ("TYPE_REQ8", "other(m)")]));
            },
        );
    }

    fn analyzer_req75(&self, t: &mut Suite) {
        t.case(
            "型を書いた `val` と、引数に入れる式が、その型に当てはまらなければ TYPE_REQ16: scalar の位置のリテラルも、呼び出しも。中の位置は、引数のコード。union の二つ以上のアームに当てはまれば TYPE_REQ19。`match` の式は、アームの本体を確かめる（TYPE_REQ8）。代わりを含む型の `val` は、確かめない",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { n: int; }\n  model Box { m: M; e: Email; }\n  scalar Email extends string;\n  union Word { Any: string; Fixed: \"x\"; }\n  classify K of M { A; B; }\n  fn one(m: M): M;\n  fn other(m: M): N;\n  fn maybe(m: M): M?;\n  fn log(m: M): void;\n  fn text(m: M): string;\n  fn lit(m: M): \"a\";\n  fn use(m: M?): void;\n  fn note(s: string): void;\n  fn count(n: int): void;\n  fn run(m: M, s: string, p: M): void {\n    val a: M = maybe(m);\n    val b: N;\n    b = one(m);\n    val c: Email = \"x\";\n    val d: Box = { m: { id: 1 }, e: \"x\", zz: 1 };\n    val e: Nope = 1;\n    val f: M = match (m by K) { A => 1; B => 2; };\n    val g: Word = \"x\";\n    val h: M? = none;\n    p = other(m);\n    val i: M = one(m);\n  }\n}\n"), marks(&[(MISSING, "Nope"), ("TYPE_REQ16", "maybe(m)"), ("TYPE_REQ16", "one(m)"), ("TYPE_REQ16", "\"x\""), ("TYPE_REQ4", "1"), ("TYPE_REQ1", "\"x\""), ("TYPE_REQ5", "zz"), ("TYPE_REQ8", "1"), ("TYPE_REQ8", "2"), ("TYPE_REQ19", "\"x\""), ("TYPE_REQ16", "other(m)")]));
            },
        );
        t.case(
            "型を書かない `val` に入れる式: `none` は TYPE_REQ23。レコードと、型の決まらない並びと、レコードと並びと `none` だけの `match` は TYPE_REQ7。比べる型が、最初のものと等しくなければ TYPE_REQ16（リテラルは、リテラルの型で比べる）。型を持たない式は、比べない",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { n: int; }\n  model Box { m: M; e: Email; }\n  scalar Email extends string;\n  union Word { Any: string; Fixed: \"x\"; }\n  classify K of M { A; B; }\n  fn one(m: M): M;\n  fn other(m: M): N;\n  fn maybe(m: M): M?;\n  fn log(m: M): void;\n  fn text(m: M): string;\n  fn lit(m: M): \"a\";\n  fn use(m: M?): void;\n  fn note(s: string): void;\n  fn count(n: int): void;\n  exception Lost(m: M);\n  fn fail(m: M): never;\n  fn bad(m: M): Nope;\n  fn run(m: M, ms: M[]): void {\n    val a = none;\n    val b = { id: \"x\" };\n    val c = [];\n    val d = [{ id: \"a\" }, none, [1, \"a\"]];\n    val e = [nope];\n    val f = match (m by K) { A => { id: \"a\" }; B => none; };\n    val g = match (m by K) { A => none; B => none; };\n    val h = match (m by K) { A => { id: \"a\" }; B => 1; };\n    val h2 = match (m by K) { A => { id: \"a\" }; B => log(m); };\n    val h3 = match (m by K) { A => { id: \"b\" }; B => fail(m); };\n    val h4 = match (m by K) { A => { id: \"c\" }; B => { throw Lost(m); }; };\n    val h5 = match (m by K) { A => { return [none]; }; B => none; };\n    val z;\n    z = bad(m);\n    z = one(m);\n    val x;\n    x = none;\n    x = one(m);\n    x = { id: \"a\" };\n    x = maybe(m);\n    x = log(m);\n    x = one(m);\n    val y = \"a\";\n    y = \"b\";\n    y = text(m);\n    y = \"a\";\n  }\n}\n"), marks(&[("RES_REQ1", "Nope"), ("TYPE_REQ23", "none"), ("TYPE_REQ7", "{ id: \"x\" }"), ("TYPE_REQ7", "[]"), ("TYPE_REQ7", "[{ id: \"a\" }, none, [1, \"a\"]]"), ("RES_REQ1", "nope"), ("TYPE_REQ7", "match (m by K) { A => { id: \"a\" }; B => none; }"), ("TYPE_REQ8", "{ id: \"a\" }"), ("TYPE_REQ8", "match (m by K) { A => { id: \"a\" }; B => log(m); }"), ("TYPE_REQ7", "match (m by K) { A => { id: \"b\" }; B => fail(m); }"), ("TYPE_REQ7", "match (m by K) { A => { id: \"c\" }; B => { throw Lost(m); }; }"), ("TYPE_REQ7", "match (m by K) { A => { return [none]; }; B => none; }"), ("TYPE_REQ23", "none"), ("TYPE_REQ7", "{ id: \"a\" }"), ("TYPE_REQ16", "maybe(m)"), ("TYPE_REQ16", "\"b\""), ("TYPE_REQ16", "text(m)")]));
            },
        );
        t.case(
            "集める式: 並びでない型の先は TYPE_REQ16。並びの型の先は、中の型に当てはめる。型を書かない `val` は、`none` が TYPE_REQ23、レコードが TYPE_REQ7、比べる型（リテラルは、核の型の並び）が、最初のものと等しくなければ TYPE_REQ16（型を持たなくなった後ろも）",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { n: int; }\n  model Box { m: M; e: Email; }\n  scalar Email extends string;\n  union Word { Any: string; Fixed: \"x\"; }\n  classify K of M { A; B; }\n  fn one(m: M): M;\n  fn other(m: M): N;\n  fn maybe(m: M): M?;\n  fn log(m: M): void;\n  fn text(m: M): string;\n  fn lit(m: M): \"a\";\n  fn use(m: M?): void;\n  fn note(s: string): void;\n  fn count(n: int): void;\n  fn run(m: M, ms: M[], p: M[]): void {\n    val xs: M;\n    val ys: N[];\n    val zs;\n    val ws: Nope;\n    for (val i of ms) {\n      xs collect one(i);\n      xs collect { id: \"d\" };\n      ys collect one(i);\n      ys collect { n: \"x\" };\n      zs collect none;\n      zs collect { id: \"c\" };\n      zs collect \"a\";\n      zs collect lit(i);\n      zs collect \"b\";\n      zs collect one(i);\n      ws collect one(i);\n      p collect other(i);\n      p collect one(i);\n    }\n  }\n}\n"), marks(&[(MISSING, "Nope"), ("TYPE_REQ16", "one(i)"), ("TYPE_REQ16", "{ id: \"d\" }"), ("TYPE_REQ16", "one(i)"), ("TYPE_REQ4", "\"x\""), ("TYPE_REQ23", "none"), ("TYPE_REQ7", "{ id: \"c\" }"), ("TYPE_REQ16", "lit(i)"), ("TYPE_REQ16", "one(i)"), ("TYPE_REQ16", "other(i)")]));
            },
        );
        t.case(
            "`for` の `of`: 型の決まらない並びは TYPE_REQ7。並びでない型の値は TYPE_REQ16（省略できる並びも）。型を持たない値は、診断にしない",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { n: int; }\n  model Box { m: M; e: Email; }\n  scalar Email extends string;\n  union Word { Any: string; Fixed: \"x\"; }\n  classify K of M { A; B; }\n  fn one(m: M): M;\n  fn other(m: M): N;\n  fn maybe(m: M): M?;\n  fn log(m: M): void;\n  fn text(m: M): string;\n  fn lit(m: M): \"a\";\n  fn use(m: M?): void;\n  fn note(s: string): void;\n  fn count(n: int): void;\n  fn run(m: M, ms: M[], opt: M[]?): void {\n    for (val i of m) {\n      use(i);\n    }\n    for (val i of opt) {\n      use(m);\n    }\n    for (val i of []) {\n      use(m);\n    }\n    for (val i of nope) {\n      use(m);\n    }\n    for (val i of [m]) {\n      use(i);\n    }\n  }\n}\n"), marks(&[("TYPE_REQ16", "m"), ("TYPE_REQ16", "opt"), ("TYPE_REQ7", "[]"), ("RES_REQ1", "nope")]));
            },
        );
        t.case(
            "`??`: 左が、省略できる型でなければ TYPE_REQ22（位置は、左）。右が、左の中の型にも、その省略できる型にも当てはまらなければ TYPE_REQ22（位置は、右）。右の中も確かめる。左が型を持たなければ、診断にしない。並びは、外の左、中、外の右",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { n: int; }\n  model Box { m: M; e: Email; }\n  scalar Email extends string;\n  union Word { Any: string; Fixed: \"x\"; }\n  classify K of M { A; B; }\n  fn one(m: M): M;\n  fn other(m: M): N;\n  fn maybe(m: M): M?;\n  fn log(m: M): void;\n  fn text(m: M): string;\n  fn lit(m: M): \"a\";\n  fn use(m: M?): void;\n  fn note(s: string): void;\n  fn count(n: int): void;\n  fn run(s: string, o: string?, n: int?, m: M, om: M?, w: Word?): void {\n    note(s ?? \"x\");\n    count(n ?? \"x\");\n    val a = o ?? none;\n    val b = o ?? o ?? \"z\";\n    val c = s ?? n ?? \"x\";\n    val d = om ?? { id: 1 };\n    val e = nope ?? 1;\n    val f = w ?? \"x\";\n    val g = n ?? o ?? 1;\n  }\n}\n"), marks(&[("TYPE_REQ22", "s"), ("TYPE_REQ22", "\"x\""), ("TYPE_REQ22", "s"), ("TYPE_REQ22", "\"x\""), ("TYPE_REQ4", "1"), ("RES_REQ1", "nope"), ("TYPE_REQ19", "\"x\""), ("TYPE_REQ22", "1"), ("TYPE_REQ22", "o ?? 1")]));
            },
        );
        t.case(
            "分かれ道の、別々の道が入れる式も、書いた順に、最初のものと比べる。値の `match` のアームのブロックの中の診断は、一度だけ",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { n: int; }\n  model Box { m: M; e: Email; }\n  scalar Email extends string;\n  union Word { Any: string; Fixed: \"x\"; }\n  classify K of M { A; B; }\n  fn one(m: M): M;\n  fn other(m: M): N;\n  fn maybe(m: M): M?;\n  fn log(m: M): void;\n  fn text(m: M): string;\n  fn lit(m: M): \"a\";\n  fn use(m: M?): void;\n  fn note(s: string): void;\n  fn count(n: int): void;\n  fn run(m: M, a: M on K.A, b: M on K.B): void {\n    val x;\n    match (m by K) {\n      A => { x = a; };\n      B => { x = b; };\n    }\n    val y;\n    val r = match (m by K) {\n      A => { y = one(m); return one(m); };\n      B => { y = maybe(m); return one(m); };\n    };\n  }\n}\n"), marks(&[("TYPE_REQ16", "b"), ("TYPE_REQ16", "maybe(m)")]));
            },
        );
        t.case(
            "ほかの形: `throw` と、ブロックの `return` の本体を持つ `match`。値を入れる文と集める文の、型の決まらない並びと `match`。`for` の変数に入れる式。`match` の式の型と比べる。値を入れた後に集める。型を持たない名前に集める文と、代わりを含む型の `of` は、診断にしない。`for` の `of` と `return` の中の `??`",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { n: int; }\n  model Box { m: M; e: Email; }\n  scalar Email extends string;\n  union Word { Any: string; Fixed: \"x\"; }\n  classify K of M { A; B; }\n  fn one(m: M): M;\n  fn other(m: M): N;\n  fn maybe(m: M): M?;\n  fn log(m: M): void;\n  fn text(m: M): string;\n  fn lit(m: M): \"a\";\n  fn use(m: M?): void;\n  fn note(s: string): void;\n  fn count(n: int): void;\n  exception Lost(m: M);\n  classify G of string { Custom; Standard; }\n  fn run(m: M, ms: M[], o: M?, t: string on G.Custom, bad: Nope): M? {\n    val a = match (m by K) { A => { id: \"a\" }; B => throw Lost(m); };\n    val b = match (m by K) { A => { return { id: \"a\" }; }; B => { return none; }; };\n    val x;\n    x = [];\n    x = match (m by K) { A => { id: \"a\" }; B => none; };\n    val xs;\n    for (val i of ms) {\n      xs collect [];\n      i = other(m);\n    }\n    val y = match (m by K) { A => one(m); B => one(m); };\n    y = maybe(m);\n    val z = one(m);\n    z collect m;\n    try {\n      log(m);\n    } catch (e) {\n      e collect m;\n    }\n    for (val i of bad) {\n      log(m);\n    }\n    for (val i of [[]]) {\n      log(m);\n    }\n    val w = t ?? \"x\";\n    val v = bad ?? m;\n    for (val i of o ?? 1) {\n      log(m);\n    }\n    return o ?? 1;\n  }\n}\n"), marks(&[("RES_REQ1", "Nope"), ("TYPE_REQ7", "match (m by K) { A => { id: \"a\" }; B => throw Lost(m); }"), ("TYPE_REQ7", "match (m by K) { A => { return { id: \"a\" }; }; B => { return none; }; }"), ("TYPE_REQ7", "[]"), ("TYPE_REQ7", "match (m by K) { A => { id: \"a\" }; B => none; }"), ("TYPE_REQ7", "[]"), ("TYPE_REQ16", "other(m)"), ("TYPE_REQ16", "maybe(m)"), ("TYPE_REQ16", "m"), ("TYPE_REQ7", "[[]]"), ("TYPE_REQ22", "t"), ("TYPE_REQ22", "1"), ("TYPE_REQ16", "o ?? 1"), ("TYPE_REQ22", "1")]));
            },
        );
    }

    fn analyzer_req74(&self, t: &mut Suite) {
        t.case(
            "引数の値が、受ける側の型に当てはまらない: 位置は、その値。scalar の位置の、リテラルと、核の型か、リテラルの型の値は TYPE_REQ1（省略できる scalar も）。ほかは TYPE_REQ4",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { id: string; n: int; }\n  model Dog { name: string; }\n  model Cat { name: string; }\n  model Box { m: M; ms: M[]; e: Email; o: M?; }\n  model ABox { a: M on K.A; }\n  scalar Email extends string;\n  union Shape { One: M; Two: N; }\n  union Pet { D: Dog; C: Cat; }\n  union Num { I: int; F: float; }\n  union Word { Any: string; Fixed: \"x\"; }\n  classify K of M { A; B; }\n  exception Busy(after: duration);\n  exception Wrong(m: M on K.A);\n  state rows: list<M>;\n  state cur: nullable<M>;\n  fn takeM(m: M): void;\n  fn takeA(m: M on K.A): void;\n  fn takeEmail(e: Email): void;\n  fn takeOptEmail(e: Email?): void;\n  fn takeInt(n: int): void;\n  fn takeBox(b: Box): void;\n  fn takeABox(b: ABox): void;\n  fn takeMs(ms: M[]): void;\n  fn takeShape(s: Shape): void;\n  fn takePet(p: Pet): void;\n  fn takeNum(n: Num): void;\n  fn takeWord(w: Word): void;\n  fn make(): M;\n  fn other(): N;\n  read fn first(): M? reads rows;\n  effect fn add(m: M): effects rows.post;\n  fn run(m: M, n: N, s: string, lit: \"x\", mo: M?): void {\n    takeM(n);\n    takeInt(\"x\");\n    takeEmail(\"a@b\");\n    takeEmail(s);\n    takeOptEmail(lit);\n    takeEmail(n);\n    takeEmail({ id: \"x\" });\n    takeM(none);\n    takeInt(mo ?? n);\n    add(n);\n    cur.put(n);\n    match (m by K) {\n      A => throw Busy(\"soon\");\n      B => none;\n    };\n  }\n}\n"), marks(&[("TYPE_REQ4", "n"), ("TYPE_REQ4", "\"x\""), ("TYPE_REQ1", "\"a@b\""), ("TYPE_REQ1", "s"), ("TYPE_REQ1", "lit"), ("TYPE_REQ4", "n"), ("TYPE_REQ4", "{ id: \"x\" }"), ("TYPE_REQ4", "none"), ("TYPE_REQ22", "n"), ("TYPE_REQ4", "mo ?? n"), ("TYPE_REQ4", "n"), ("TYPE_REQ4", "n"), ("TYPE_REQ4", "\"soon\"")]));
            },
        );
        t.case(
            "診断にしない: 当てはまる値、型を持たない値、代わりを含む型の値、受ける側の型を持たない位置、代わりを含む受ける側の型、指す先のない呼び出し、包む相手の呼び出し（引数を書いたことは、ANALYZER_REQ92 の DEC_REQ15）、list の state の `put` と `delete`",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { id: string; n: int; }\n  model Dog { name: string; }\n  model Cat { name: string; }\n  model Box { m: M; ms: M[]; e: Email; o: M?; }\n  model ABox { a: M on K.A; }\n  scalar Email extends string;\n  union Shape { One: M; Two: N; }\n  union Pet { D: Dog; C: Cat; }\n  union Num { I: int; F: float; }\n  union Word { Any: string; Fixed: \"x\"; }\n  classify K of M { A; B; }\n  exception Busy(after: duration);\n  exception Wrong(m: M on K.A);\n  state rows: list<M>;\n  state cur: nullable<M>;\n  fn takeM(m: M): void;\n  fn takeA(m: M on K.A): void;\n  fn takeEmail(e: Email): void;\n  fn takeOptEmail(e: Email?): void;\n  fn takeInt(n: int): void;\n  fn takeBox(b: Box): void;\n  fn takeABox(b: ABox): void;\n  fn takeMs(ms: M[]): void;\n  fn takeShape(s: Shape): void;\n  fn takePet(p: Pet): void;\n  fn takeNum(n: Num): void;\n  fn takeWord(w: Word): void;\n  fn make(): M;\n  fn other(): N;\n  read fn first(): M? reads rows;\n  effect fn add(m: M): effects rows.post;\n  fn takeNope(x: Nope): void;\n  fn run(m: M, n: N, x: Nope, e: Email, k: M on K.A): void {\n    takeM(m);\n    takeM(k);\n    takeA(k);\n    takeEmail(e);\n    takeOptEmail(none);\n    takeM(nope);\n    takeM(x);\n    takeNope(m);\n    takeNope({ id: 1 });\n    nope(m, m);\n    takeShape(n);\n    takeNum(1.5);\n    takeBox({ m: m, ms: [m, k], e: e, o: none });\n    takeBox({ m: nope });\n    rows.put(n);\n    rows.delete(m, m);\n    cur.put(m);\n    cur.delete();\n  }\n  decorator fn wrap(next: fn, m: M) {\n    next(m, m);\n  }\n}\n"), marks(&[("RES_REQ1", "Nope"), ("RES_REQ1", "Nope"), ("RES_REQ1", "nope"), ("RES_REQ1", "nope"), ("RES_REQ1", "nope"), ("BIND_REQ4", "takeBox({ m: nope })"), ("DEC_REQ15", "m")]));
            },
        );
        t.case(
            "`return` の式は TYPE_REQ3: 値も、呼び出しも（位置は、呼び出しの全体）、scalar の位置のリテラルも。`match` の式は、アームの本体を確かめる（TYPE_REQ8）。中の位置は、引数のコード",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { id: string; n: int; }\n  model Dog { name: string; }\n  model Cat { name: string; }\n  model Box { m: M; ms: M[]; e: Email; o: M?; }\n  model ABox { a: M on K.A; }\n  scalar Email extends string;\n  union Shape { One: M; Two: N; }\n  union Pet { D: Dog; C: Cat; }\n  union Num { I: int; F: float; }\n  union Word { Any: string; Fixed: \"x\"; }\n  classify K of M { A; B; }\n  exception Busy(after: duration);\n  exception Wrong(m: M on K.A);\n  state rows: list<M>;\n  state cur: nullable<M>;\n  fn takeM(m: M): void;\n  fn takeA(m: M on K.A): void;\n  fn takeEmail(e: Email): void;\n  fn takeOptEmail(e: Email?): void;\n  fn takeInt(n: int): void;\n  fn takeBox(b: Box): void;\n  fn takeABox(b: ABox): void;\n  fn takeMs(ms: M[]): void;\n  fn takeShape(s: Shape): void;\n  fn takePet(p: Pet): void;\n  fn takeNum(n: Num): void;\n  fn takeWord(w: Word): void;\n  fn make(): M;\n  fn other(): N;\n  read fn first(): M? reads rows;\n  effect fn add(m: M): effects rows.post;\n  fn a(n: N): M {\n    return n;\n  }\n  fn b(): M {\n    return other();\n  }\n  fn c(): Email {\n    return \"a@b\";\n  }\n  fn d(): M {\n    return none;\n  }\n  fn e(m: M, n: N): M {\n    return match (m by K) { A => n; B => m; };\n  }\n  fn f(): Box {\n    return { m: { id: 1 }, e: \"x\" };\n  }\n  fn g(): M {\n    return make();\n  }\n  fn h(): M {\n    return nope();\n  }\n  fn i(e: string): Box {\n    return { e };\n  }\n}\n"), marks(&[("TYPE_REQ3", "n"), ("TYPE_REQ3", "other()"), ("TYPE_REQ3", "\"a@b\""), ("TYPE_REQ3", "none"), ("TYPE_REQ8", "n"), ("TYPE_REQ4", "1"), ("TYPE_REQ1", "\"x\""), ("BIND_REQ4", "{ m: { id: 1 }, e: \"x\" }"), ("RES_REQ1", "nope"), ("TYPE_REQ1", "e"), ("BIND_REQ4", "{ e }")]));
            },
        );
        t.case(
            "union の二つ以上のアームに当てはまる値は TYPE_REQ19: レコード、整数のリテラル、リテラルの型の値、`return` の式。受ける側の型に当てはまる行より、先",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { id: string; n: int; }\n  model Dog { name: string; }\n  model Cat { name: string; }\n  model Box { m: M; ms: M[]; e: Email; o: M?; }\n  model ABox { a: M on K.A; }\n  scalar Email extends string;\n  union Shape { One: M; Two: N; }\n  union Pet { D: Dog; C: Cat; }\n  union Num { I: int; F: float; }\n  union Word { Any: string; Fixed: \"x\"; }\n  classify K of M { A; B; }\n  exception Busy(after: duration);\n  exception Wrong(m: M on K.A);\n  state rows: list<M>;\n  state cur: nullable<M>;\n  fn takeM(m: M): void;\n  fn takeA(m: M on K.A): void;\n  fn takeEmail(e: Email): void;\n  fn takeOptEmail(e: Email?): void;\n  fn takeInt(n: int): void;\n  fn takeBox(b: Box): void;\n  fn takeABox(b: ABox): void;\n  fn takeMs(ms: M[]): void;\n  fn takeShape(s: Shape): void;\n  fn takePet(p: Pet): void;\n  fn takeNum(n: Num): void;\n  fn takeWord(w: Word): void;\n  fn make(): M;\n  fn other(): N;\n  read fn first(): M? reads rows;\n  effect fn add(m: M): effects rows.post;\n  fn run(lit: \"x\", s: string): void {\n    takePet({ name: \"x\" });\n    takeNum(1);\n    takeWord(lit);\n    takeWord(\"x\");\n    takeWord(s);\n    takeNum(1.5);\n  }\n  fn back(): Pet {\n    return { name: \"x\" };\n  }\n}\n"), marks(&[("TYPE_REQ19", "{ name: \"x\" }"), ("TYPE_REQ19", "1"), ("TYPE_REQ19", "lit"), ("TYPE_REQ19", "\"x\""), ("TYPE_REQ19", "{ name: \"x\" }")]));
            },
        );
        t.case(
            "レコードの中: 前に同じ名前のある項目は TYPE_REQ6、model にない項目は TYPE_REQ5（位置は、項目の名前）。ほかは、項目の値を、その型に。値を書かない項目の位置は、その名前。当てはまらない要素を持つ並びは、並びが TYPE_REQ4。当てはまる並びは、要素の中を確かめる",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { id: string; n: int; }\n  model Dog { name: string; }\n  model Cat { name: string; }\n  model Box { m: M; ms: M[]; e: Email; o: M?; }\n  model ABox { a: M on K.A; }\n  scalar Email extends string;\n  union Shape { One: M; Two: N; }\n  union Pet { D: Dog; C: Cat; }\n  union Num { I: int; F: float; }\n  union Word { Any: string; Fixed: \"x\"; }\n  classify K of M { A; B; }\n  exception Busy(after: duration);\n  exception Wrong(m: M on K.A);\n  state rows: list<M>;\n  state cur: nullable<M>;\n  fn takeM(m: M): void;\n  fn takeA(m: M on K.A): void;\n  fn takeEmail(e: Email): void;\n  fn takeOptEmail(e: Email?): void;\n  fn takeInt(n: int): void;\n  fn takeBox(b: Box): void;\n  fn takeABox(b: ABox): void;\n  fn takeMs(ms: M[]): void;\n  fn takeShape(s: Shape): void;\n  fn takePet(p: Pet): void;\n  fn takeNum(n: Num): void;\n  fn takeWord(w: Word): void;\n  fn make(): M;\n  fn other(): N;\n  read fn first(): M? reads rows;\n  effect fn add(m: M): effects rows.post;\n  fn run(m: M, n: N, e: string): void {\n    takeBox({ m: { id: 1 }, ms: [m, n], e: \"x\", o: none, nope: 1, m: n });\n    takeBox({ m, e });\n    takeBox({ zz: 1, zz: 2 });\n    takeBox({ o: { id: 2 } });\n    takeMs([{ id: 3 }, { yy: 1 }]);\n    takeMs([{ id: \"a\", id: \"b\" }]);\n    takeM([m]);\n  }\n}\n"), marks(&[("TYPE_REQ4", "1"), ("TYPE_REQ4", "[m, n]"), ("TYPE_REQ1", "\"x\""), ("TYPE_REQ5", "nope"), ("TYPE_REQ6", "m"), ("TYPE_REQ1", "e"), ("BIND_REQ4", "takeBox({ m, e })"), ("TYPE_REQ5", "zz"), ("TYPE_REQ6", "zz"), ("BIND_REQ4", "takeBox({ zz: 1, zz: 2 })"), ("TYPE_REQ4", "2"), ("BIND_REQ4", "takeBox({ o: { id: 2 } })"), ("TYPE_REQ4", "[{ id: 3 }, { yy: 1 }]"), ("BIND_REQ4", "takeMs([{ id: 3 }, { yy: 1 }])"), ("TYPE_REQ6", "id"), ("TYPE_REQ4", "[m]")]));
            },
        );
        t.case(
            "union の位置のレコード: 一つのアームに入れば、そのアームの model で、中を確かめる。どのアームにも入らなければ、レコードが TYPE_REQ4",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { id: string; n: int; }\n  model Dog { name: string; }\n  model Cat { name: string; }\n  model Box { m: M; ms: M[]; e: Email; o: M?; }\n  model ABox { a: M on K.A; }\n  scalar Email extends string;\n  union Shape { One: M; Two: N; }\n  union Pet { D: Dog; C: Cat; }\n  union Num { I: int; F: float; }\n  union Word { Any: string; Fixed: \"x\"; }\n  classify K of M { A; B; }\n  exception Busy(after: duration);\n  exception Wrong(m: M on K.A);\n  state rows: list<M>;\n  state cur: nullable<M>;\n  fn takeM(m: M): void;\n  fn takeA(m: M on K.A): void;\n  fn takeEmail(e: Email): void;\n  fn takeOptEmail(e: Email?): void;\n  fn takeInt(n: int): void;\n  fn takeBox(b: Box): void;\n  fn takeABox(b: ABox): void;\n  fn takeMs(ms: M[]): void;\n  fn takeShape(s: Shape): void;\n  fn takePet(p: Pet): void;\n  fn takeNum(n: Num): void;\n  fn takeWord(w: Word): void;\n  fn make(): M;\n  fn other(): N;\n  read fn first(): M? reads rows;\n  effect fn add(m: M): effects rows.post;\n  fn run(): void {\n    takeShape({ id: \"x\", n: 1, n: 2 });\n    takeShape({ zz: 1 });\n    takeShape({ id: \"x\", n: \"y\" });\n  }\n}\n"), marks(&[("TYPE_REQ6", "n"), ("TYPE_REQ4", "{ zz: 1 }"), ("TYPE_REQ4", "{ id: \"x\", n: \"y\" }")]));
            },
        );
        t.case(
            "引数を確かめない `throw`: 指す例外のないものと、`catch` の名前を投げるもの（引数を書けば、`WIRE_REQ16`）",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { id: string; n: int; }\n  union Word { Any: string; Fixed: \"x\"; }\n  model WBox { w: Word; }\n  classify K of M { A; B; }\n  exception Busy(after: duration);\n  fn takeM(m: M): void;\n  fn takeB(m: M on K.B): M;\n  fn takeInt(n: int): void;\n  fn takeMs(ms: M[]): void;\n  fn takeWord(w: Word): void;\n  fn takeOptWord(w: Word?): void;\n  fn takeWBox(b: WBox): void;\n  fn make(): M;\n  fn run(m: M): void {\n    match (m by K) {\n      A => throw Nope(1, 2);\n      B => none;\n    };\n    try {\n      takeM(m);\n    } catch (e) {\n      match (m by K) {\n        A => throw e(1);\n        B => none;\n      };\n    }\n  }\n}\n"), marks(&[("RES_REQ1", "Nope"), ("WIRE_REQ16", "e")]));
            },
        );
        t.case(
            "値の `match` のアームの本体の引数も MATCH_REQ4: 診断は、アーム一つにつき、一つ",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { id: string; n: int; }\n  union Word { Any: string; Fixed: \"x\"; }\n  model WBox { w: Word; }\n  classify K of M { A; B; }\n  exception Busy(after: duration);\n  fn takeM(m: M): void;\n  fn takeB(m: M on K.B): M;\n  fn takeInt(n: int): void;\n  fn takeMs(ms: M[]): void;\n  fn takeWord(w: Word): void;\n  fn takeOptWord(w: Word?): void;\n  fn takeWBox(b: WBox): void;\n  fn make(): M;\n  fn run(m: M): void {\n    val r = match (m by K) {\n      A => takeB(m);\n      B => takeB(m);\n    };\n  }\n}\n"), marks(&[("MATCH_REQ4", "m")]));
            },
        );
        t.case(
            "TYPE_REQ19 は、`match` の対象と同じ値の位置、省略できる union の位置、レコードの項目の値にも",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { id: string; n: int; }\n  union Word { Any: string; Fixed: \"x\"; }\n  model WBox { w: Word; }\n  classify K of M { A; B; }\n  exception Busy(after: duration);\n  fn takeM(m: M): void;\n  fn takeB(m: M on K.B): M;\n  fn takeInt(n: int): void;\n  fn takeMs(ms: M[]): void;\n  fn takeWord(w: Word): void;\n  fn takeOptWord(w: Word?): void;\n  fn takeWBox(b: WBox): void;\n  fn make(): M;\n  fn run(o: \"x\"?, lit: \"x\"): void {\n    match (o by nullable) {\n      Some => takeWord(o);\n      else => none;\n    };\n    takeOptWord(lit);\n    takeWBox({ w: \"x\" });\n  }\n}\n"), marks(&[("TYPE_REQ19", "o"), ("TYPE_REQ19", "lit"), ("TYPE_REQ19", "\"x\"")]));
            },
        );
        t.case(
            "値の `match` のアームのブロックの中で、集める文から型を決めた `val` も、決めた文から、等しくない集める文の前まで、型を持つ",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { id: string; n: int; }\n  union Word { Any: string; Fixed: \"x\"; }\n  model WBox { w: Word; }\n  classify K of M { A; B; }\n  exception Busy(after: duration);\n  fn takeM(m: M): void;\n  fn takeB(m: M on K.B): M;\n  fn takeInt(n: int): void;\n  fn takeMs(ms: M[]): void;\n  fn takeWord(w: Word): void;\n  fn takeOptWord(w: Word?): void;\n  fn takeWBox(b: WBox): void;\n  fn make(): M;\n  fn run(m: M, n: N): void {\n    val xs;\n    val r = match (m by K) {\n      A => {\n        xs collect m;\n        takeInt(xs);\n        xs collect n;\n        takeInt(xs);\n        return make();\n      };\n      B => make();\n    };\n  }\n}\n"), marks(&[("TYPE_REQ4", "xs"), ("TYPE_REQ16", "n")]));
            },
        );
        t.case(
            "書いた引数が、相手の引数より多い: TYPE_REQ4 を、多い分の最初の引数に、一つ。op、read、効果、state の操作、`throw`。前の引数の型も、確かめる",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { id: string; n: int; }\n  model Dog { name: string; }\n  model Cat { name: string; }\n  model Box { m: M; ms: M[]; e: Email; o: M?; }\n  model ABox { a: M on K.A; }\n  scalar Email extends string;\n  union Shape { One: M; Two: N; }\n  union Pet { D: Dog; C: Cat; }\n  union Num { I: int; F: float; }\n  union Word { Any: string; Fixed: \"x\"; }\n  classify K of M { A; B; }\n  exception Busy(after: duration);\n  exception Wrong(m: M on K.A);\n  state rows: list<M>;\n  state cur: nullable<M>;\n  fn takeM(m: M): void;\n  fn takeA(m: M on K.A): void;\n  fn takeEmail(e: Email): void;\n  fn takeOptEmail(e: Email?): void;\n  fn takeInt(n: int): void;\n  fn takeBox(b: Box): void;\n  fn takeABox(b: ABox): void;\n  fn takeMs(ms: M[]): void;\n  fn takeShape(s: Shape): void;\n  fn takePet(p: Pet): void;\n  fn takeNum(n: Num): void;\n  fn takeWord(w: Word): void;\n  fn make(): M;\n  fn other(): N;\n  read fn first(): M? reads rows;\n  effect fn add(m: M): effects rows.post;\n  fn run(m: M, n: N, s: string, t: string): void {\n    takeM(m, n, s);\n    takeM(n, s);\n    first(m);\n    add(m, t);\n    rows.post(m, s);\n    cur.delete(t);\n    match (m by K) {\n      A => throw Busy(5m, 1, 2);\n      B => none;\n    };\n  }\n}\n"), marks(&[("TYPE_REQ4", "n"), ("TYPE_REQ4", "n"), ("TYPE_REQ4", "s"), ("TYPE_REQ4", "m"), ("TYPE_REQ4", "t"), ("TYPE_REQ4", "s"), ("TYPE_REQ4", "t"), ("TYPE_REQ4", "1")]));
            },
        );
        t.case(
            "アームの本体の呼び出しと `throw` の引数で、値が、`match` の対象と同じ値なら MATCH_REQ4。別の値、ブロックの中、値の中の位置、`match` の後ろは、引数のコード",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { id: string; n: int; }\n  model Dog { name: string; }\n  model Cat { name: string; }\n  model Box { m: M; ms: M[]; e: Email; o: M?; }\n  model ABox { a: M on K.A; }\n  scalar Email extends string;\n  union Shape { One: M; Two: N; }\n  union Pet { D: Dog; C: Cat; }\n  union Num { I: int; F: float; }\n  union Word { Any: string; Fixed: \"x\"; }\n  classify K of M { A; B; }\n  exception Busy(after: duration);\n  exception Wrong(m: M on K.A);\n  state rows: list<M>;\n  state cur: nullable<M>;\n  fn takeM(m: M): void;\n  fn takeA(m: M on K.A): void;\n  fn takeEmail(e: Email): void;\n  fn takeOptEmail(e: Email?): void;\n  fn takeInt(n: int): void;\n  fn takeBox(b: Box): void;\n  fn takeABox(b: ABox): void;\n  fn takeMs(ms: M[]): void;\n  fn takeShape(s: Shape): void;\n  fn takePet(p: Pet): void;\n  fn takeNum(n: Num): void;\n  fn takeWord(w: Word): void;\n  fn make(): M;\n  fn other(): N;\n  read fn first(): M? reads rows;\n  effect fn add(m: M): effects rows.post;\n  fn run(m: M, other: M, box: Box): void {\n    match (m by K) {\n      A => takeA(m);\n      B => takeA(m);\n    };\n    match (m by K) {\n      A => none;\n      else => throw Wrong(m);\n    };\n    match (m by K) {\n      A => takeA(other);\n      B => { takeA(m); };\n    };\n    match (box.m by K) {\n      A => takeA(box.m);\n      B => takeA(box.m);\n    };\n    match (box.m by K) {\n      A => takeA(box.o);\n      B => takeABox({ a: box.m });\n    };\n    takeA(box.m);\n  }\n}\n"), marks(&[("MATCH_REQ4", "m"), ("MATCH_REQ4", "m"), ("TYPE_REQ4", "other"), ("TYPE_REQ4", "m"), ("MATCH_REQ4", "box.m"), ("TYPE_REQ4", "box.o"), ("TYPE_REQ4", "box.m"), ("TYPE_REQ4", "box.m")]));
            },
        );
        t.case(
            "受ける側の型を持たない位置の、値の `match` は、アームを二度写しても、診断は、一つ",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { id: string; n: int; }\n  model Dog { name: string; }\n  model Cat { name: string; }\n  model Box { m: M; ms: M[]; e: Email; o: M?; }\n  model ABox { a: M on K.A; }\n  scalar Email extends string;\n  union Shape { One: M; Two: N; }\n  union Pet { D: Dog; C: Cat; }\n  union Num { I: int; F: float; }\n  union Word { Any: string; Fixed: \"x\"; }\n  classify K of M { A; B; }\n  exception Busy(after: duration);\n  exception Wrong(m: M on K.A);\n  state rows: list<M>;\n  state cur: nullable<M>;\n  fn takeM(m: M): void;\n  fn takeA(m: M on K.A): void;\n  fn takeEmail(e: Email): void;\n  fn takeOptEmail(e: Email?): void;\n  fn takeInt(n: int): void;\n  fn takeBox(b: Box): void;\n  fn takeABox(b: ABox): void;\n  fn takeMs(ms: M[]): void;\n  fn takeShape(s: Shape): void;\n  fn takePet(p: Pet): void;\n  fn takeNum(n: Num): void;\n  fn takeWord(w: Word): void;\n  fn make(): M;\n  fn other(): N;\n  read fn first(): M? reads rows;\n  effect fn add(m: M): effects rows.post;\n  fn run(m: M, n: N): void {\n    val v = match (m by K) {\n      A => { takeM(n); return m; };\n      B => m;\n    };\n  }\n}\n"), marks(&[("TYPE_REQ4", "n")]));
            },
        );
    }
}

#[test]
fn requirements() {
    run_requirements(&Analyzer);
}

/// op `trees` が返す、型の式の木（`main/spec/grammar.hozo`「型」）。木の形の持ち主は、`Tree` を実装する型（決定 ANALYZER_ADR16）。
#[test]
fn type_trees() {
    let mut suite = Suite::new();
    let t = &mut suite;
    t.case(
        "Type: 頭、後ろの印、絞り込みを持つ、型 TypeExpr",
        || {
            let source = "state s: Order[]? on Stage.Open;";
            let want = type_expr(
                TypePrefix::Named(token(source, "Order", 0)),
                vec![token(source, "[", 0), token(source, "?", 0)],
                vec![token(source, "Stage.Open", 0)],
            );
            assert_eq!(type_of(source), want);
        },
    );
    for core in [
        "string", "boolean", "int", "float", "datetime", "date", "time", "duration", "unknown",
    ] {
        t.case(&format!("CoreType は、アーム Named: {core}"), || {
            let source = format!("state s: {core};");
            let want = plain(TypePrefix::Named(token(&source, core, 0)));
            assert_eq!(type_of(&source), want);
        });
    }
    t.case("QualifiedName は、アーム Named", || {
        let source = "state s: Order;";
        let want = plain(TypePrefix::Named(token(source, "Order", 0)));
        assert_eq!(type_of(source), want);
    });
    t.case(
        "修飾した名前は、字句一つで、要素に分けない",
        || {
            let source = "state s: shop.orders.Order;";
            let want = plain(TypePrefix::Named(token(source, "shop.orders.Order", 0)));
            assert_eq!(type_of(source), want);
        },
    );
    for value in ["\"error\"", "0", "-1", "1.5", "true", "false"] {
        t.case(
            &format!("LiteralType は、アーム Literal: {value}"),
            || {
                let source = format!("state s: {value};");
                let want = plain(TypePrefix::Literal(token(&source, value, 0)));
                assert_eq!(type_of(&source), want);
            },
        );
    }
    for shape in ["list", "nullable", "single"] {
        t.case(&format!("形の語は、アーム Shaped: {shape}"), || {
            let source = format!("state s: {shape}<Order>;");
            let inner = plain(TypePrefix::Named(token(&source, "Order", 0)));
            let want = plain(shaped(token(&source, shape, 0), inner));
            assert_eq!(type_of(&source), want);
        });
    }
    t.case("形の語の中の型も、TypeExpr", || {
        let source = "state s: list<nullable<Order>[]>?;";
        let innermost = plain(TypePrefix::Named(token(source, "Order", 0)));
        let inner = type_expr(
            shaped(token(source, "nullable", 0), innermost),
            vec![token(source, "[", 0)],
            vec![],
        );
        let want = type_expr(
            shaped(token(source, "list", 0), inner),
            vec![token(source, "?", 0)],
            vec![],
        );
        assert_eq!(type_of(source), want);
    });
    t.case(
        "形の語の中の型も、TypeExpr: リテラルの型",
        || {
            let source = "state s: list<\"a\">;";
            let inner = plain(TypePrefix::Literal(token(source, "\"a\"", 0)));
            let want = plain(shaped(token(source, "list", 0), inner));
            assert_eq!(type_of(source), want);
        },
    );
    t.case("後ろの印は、書いた順: []?", || {
        let source = "state s: string[]?;";
        let want = type_expr(
            TypePrefix::Named(token(source, "string", 0)),
            vec![token(source, "[", 0), token(source, "?", 0)],
            vec![],
        );
        assert_eq!(type_of(source), want);
    });
    t.case("後ろの印は、書いた順: ?[]", || {
        let source = "state s: string?[];";
        let want = type_expr(
            TypePrefix::Named(token(source, "string", 0)),
            vec![token(source, "?", 0), token(source, "[", 0)],
            vec![],
        );
        assert_eq!(type_of(source), want);
    });
    t.case(
        "間を空けない二つの ? は、字句一つ: ??",
        || {
            let source = "state s: string??;";
            let want = type_expr(
                TypePrefix::Named(token(source, "string", 0)),
                vec![token(source, "??", 0)],
                vec![],
            );
            assert_eq!(type_of(source), want);
        },
    );
    t.case(
        "形の語の中の型の絞り込みは、中の型の cases",
        || {
            let source = "state s: list<Order on Stage.Open>;";
            let inner = type_expr(
                TypePrefix::Named(token(source, "Order", 0)),
                vec![],
                vec![token(source, "Stage.Open", 0)],
            );
            let want = plain(shaped(token(source, "list", 0), inner));
            assert_eq!(type_of(source), want);
        },
    );
    t.case("[] 一つにつき、「[」の字句", || {
        let source = "state s: string[][];";
        let want = type_expr(
            TypePrefix::Named(token(source, "string", 0)),
            vec![token(source, "[", 0), token(source, "[", 1)],
            vec![],
        );
        assert_eq!(type_of(source), want);
    });
    t.case("絞り込みのケースは、書いた順", || {
        let source = "state s: Order on Stage.Accepted | Stage.Shipped | Stage.Done;";
        let want = type_expr(
            TypePrefix::Named(token(source, "Order", 0)),
            vec![],
            vec![
                token(source, "Stage.Accepted", 0),
                token(source, "Stage.Shipped", 0),
                token(source, "Stage.Done", 0),
            ],
        );
        assert_eq!(type_of(source), want);
    });
    t.case(
        "on を書いていなければ、ケースは、空",
        || {
            assert!(type_of("state s: Order[];").cases.is_empty());
        },
    );
    for word in ["void", "never"] {
        t.case(&format!("{word} は、TypeExpr にならない"), || {
            let source = format!("state s: {word};");
            assert_diagnostics(&source, &[at(SYN, word)]);
            assert_trees(&source, &[]);
        });
    }
    suite.finish();
}

/// op `trees` が返す、修飾と、デコレータの適用の木（`main/spec/grammar.hozo`「デコレータの適用」）。木の形の持ち主は、`Tree` を実装する型（決定 ANALYZER_ADR16）。
#[test]
fn modifier_trees() {
    let mut suite = Suite::new();
    let t = &mut suite;
    tree_cases(
        t,
        &[
            (
                "宣言の、説明のコメント、デコレータの適用、export",
                "/** 注文 */\n@db.table(\"orders\")\n@audited\nexport model Order { id: string; }\n",
                &["Model: /** 注文 */ @db.table(\"orders\") @audited export Order { id: string; }"],
            ),
            (
                "修飾を書いていない宣言",
                "model Order { id: string; }\n",
                &["Model: Order { id: string; }"],
            ),
            (
                "export だけの宣言",
                "export fn login();\n",
                &["Op: export login()"],
            ),
            (
                "Field と Override の修飾",
                "model B extends A {\n  /** 番号 */\n  @db.key id: string;\n  /** 作った時 */ @db.index override created;\n}\n",
                &["Model: B extends A { /** 番号 */ @db.key id: string; /** 作った時 */ @db.index override created; }"],
            ),
            (
                "UnionMember の修飾は、説明のコメント",
                "union U {\n  /** 用意できた */\n  Ready: M;\n  Failed: N;\n}\n",
                &["Union: U { /** 用意できた */ Ready: M; Failed: N; }"],
            ),
            (
                "ClassifyCase の修飾",
                "classify K of M {\n  /** 見つかった */\n  @http.status(200) Found;\n}\n",
                &["Classify: K of M { /** 見つかった */ @http.status(200) Found; }"],
            ),
            (
                "Decorator の名前は、DecoratorRef の字句",
                "@a.b.mark\n@effects\nfn f();\n",
                &["Op: @a.b.mark @effects f()"],
            ),
            (
                "Args: 括弧を書いていなければ、空。空の括弧も、空",
                "@m\n@n()\nfn f();\n",
                &["Op: @m @n f()"],
            ),
            (
                "Arg: 位置で渡す引数と、名前を付けた引数",
                "@m(1, name: \"x\", flag: true)\nfn f();\n",
                &["Op: @m(1, name: \"x\", flag: true) f()"],
            ),
            (
                "ArgValue.Terms: リテラルか、名前を、「|」で並べる",
                "@m(A | b.C | \"d\", -1, 1.5, 5m)\nfn f();\n",
                &["Op: @m(A | b.C | \"d\", -1, 1.5, 5m) f()"],
            ),
            (
                "ArgValue.List: 角括弧の中の値",
                "@m([1, 2], keys: [A | B, [\"x\"], []])\nfn f();\n",
                &["Op: @m([1, 2], keys: [A | B, [\"x\"], []]) f()"],
            ),
            (
                "デコレータの宣言の、核の印は、decorators に入らない",
                "@repeatable\ndecorator filter(column: string) for read;\n@note(\"x\")\ndecorator sort(column: string) for read;\n",
                &[
                    "DecoratorFor: marks=[repeatable] filter(column: string) for read",
                    "DecoratorFor: marks=[] @note(\"x\") sort(column: string) for read",
                ],
            ),
            (
                "UnionMember の修飾は、説明のコメントだけ: デコレータの適用を書いたメンバーは、木に入らない",
                "union U { @m C: M; D: M; /** e */ E: N; }\n",
                &["Union: U { D: M; /** e */ E: N; }"],
            ),
        ],
    );
    t.case(
        "UnionMember の前のデコレータの適用は、SYN_REQ3",
        || {
            assert_diagnostics(
                "union U { @m C: M; D: M; }\n",
                &[on_line(SYN, 1), spans(MISSING, 1, 23, 1)],
            );
        },
    );
    tree_cases(
        t,
        &[
            (
                "ArgValue.Terms: 空白を含む文字列、0、true、修飾した名前も、字句一つ",
                "@m(\"a b\", \"s\", 0, -1, 1.5, true, 5m, a.b.C)\nfn f();\n",
                &["Op: @m(\"a b\", \"s\", 0, -1, 1.5, true, 5m, a.b.C) f()"],
            ),
            (
                "ArgValue.Terms: 複数行の文字列も、字句一つ",
                "@m(\"\"\"\n  a\n  \"\"\")\nfn f();\n",
                &["Op: @m(\"\"\"\n  a\n  \"\"\") f()"],
            ),
        ],
    );
    suite.finish();
}

/// op `trees` が返す、`model`、`scalar`、`union`、`state`、`ambient` の宣言の木（`main/spec/grammar.hozo`「ファイルと宣言」）。木の形の持ち主は、`Tree` を実装する型（決定 ANALYZER_ADR16）。
#[test]
fn type_declaration_trees() {
    let mut suite = Suite::new();
    let t = &mut suite;
    tree_cases(
        t,
        &[
            (
                "ModelDecl: 名前と、extends の後ろの名前",
                "model Order extends shop.Base { id: string; }\n",
                &["Model: Order extends shop.Base { id: string; }"],
            ),
            (
                "ModelDecl: extends を書いていなければ、base は、ない",
                "model Order { }\n",
                &["Model: Order { }"],
            ),
            (
                "Field: 名前と、型",
                "model M { id: string; tags: list<string>[]; note: Text? on Kind.Short; state: \"open\"; }\n",
                &["Model: M { id: string; tags: list<string>[]; note: Text? on Kind.Short; state: lit(\"open\"); }"],
            ),
            (
                "Field: フィールドの名前は、予約語でもよい",
                "model M { op: string; override: string; }\n",
                &["Model: M { op: string; override: string; }"],
            ),
            (
                "Override: 型を書かない、型を書く、never",
                "model B extends A { override a; override b: string?; override c: never; override override: never; }\n",
                &["Model: B extends A { override a; override b: string?; override c: kw(never); override override: kw(never); }"],
            ),
            (
                "Index: キーの名前、キーの型、値の型",
                "model Attrs { [name: string]: string[]; }\n",
                &["Model: Attrs { [name: string]: string[]; }"],
            ),
            (
                "ScalarDecl: 名前と、extends の後ろの型",
                "scalar Count extends int;\nexport scalar Email extends string;\n",
                &["Scalar: Count extends int", "Scalar: export Email extends string"],
            ),
            (
                "ScalarDecl: ambient の字句。ambient の形で extends を書いていなければ、base は、ない",
                "ambient scalar Tree;\nexport ambient scalar B extends A;\n/** 木の葉 */\nambient scalar Leaf extends Tree;\n",
                &[
                    "Scalar: ambient Tree",
                    "Scalar: export ambient B extends A",
                    "Scalar: /** 木の葉 */ ambient Leaf extends Tree",
                ],
            ),
            (
                "ambient の次の字句が scalar でなければ、AmbientDecl",
                "ambient tree: Tree;\nambient scalar Tree;\nambient scalars: int;\n",
                &["Ambient: tree: Tree", "Scalar: ambient Tree", "Ambient: scalars: int"],
            ),
            (
                "UnionMember: 型、その場で書く model、名前だけ",
                "union Result {\n  Ready: { count: int; };\n  Failed: Broken[];\n  shop.Offline;\n  Local;\n  Empty: { };\n}\n",
                &["Union: Result { Ready: { count: int; }; Failed: Broken[]; shop.Offline; Local; Empty: { }; }"],
            ),
            (
                "UnionDecl: メンバーがなければ、空",
                "union U { }\n",
                &["Union: U { }"],
            ),
            (
                "StateDecl: 名前と、型",
                "state users: list<User>;\nstate token: Token?;\n",
                &["State: users: list<User>", "State: token: Token?"],
            ),
            (
                "AmbientDecl: 名前と、型",
                "ambient now: datetime;\n",
                &["Ambient: now: datetime"],
            ),
        ],
    );
    suite.finish();
}

/// op `trees` が返す、関数の宣言と、例外の宣言の木（`main/spec/grammar.hozo`「op」「exception / effect / read」）。木の形の持ち主は、`Tree` を実装する型（決定 ANALYZER_ADR16）。
#[test]
fn function_trees() {
    let mut suite = Suite::new();
    let t = &mut suite;
    tree_cases(
        t,
        &[
            (
                "FnHead: 名前と、引数",
                "fn register(input: Input, tags: list<string>[]): User;\n",
                &["Op: register(input: Input, tags: list<string>[]) : User"],
            ),
            (
                "OpDecl: 「:」を書いていなければ、type は、ない",
                "fn f(a: int);\n",
                &["Op: f(a: int)"],
            ),
            (
                "OpDecl: 戻り値を書かず、節だけ",
                "fn f(): throws Taken;\n",
                &["Op: f() : throws Taken"],
            ),
            (
                "OpClause: 節は、書いた順",
                "fn f(): User reads users throws Taken, a.Gone effects add, users.post reads sessions {\n  g();\n}\n",
                &["Op: f() : User reads users throws Taken, a.Gone effects add, users.post reads sessions { g(); }"],
            ),
            (
                "ThrowsClause: 例外の並びと、関係",
                "fn f(): throws A prevents effects throws B throws C, D keeps effects;\n",
                &["Op: f() : throws A prevents throws B throws C, D keeps"],
            ),
            (
                "ReadDecl: 戻り値の型と、reads の後ろの名前",
                "read fn find(id: string): User? reads users;\n",
                &["Read: find(id: string) : User? reads users"],
            ),
            (
                "ReadDecl: 戻り値の型を書いていなければ、returns は、ない",
                "read fn all(): reads a.users;\n",
                &["Read: all() : reads a.users"],
            ),
            (
                "EffectDecl: 戻り値の型、EffectThrows、BuiltinEffect",
                "effect fn add(user: User): User throws Taken, a.Gone effects users.post;\n",
                &["Effect: add(user: User) : User throws Taken, a.Gone effects users.post"],
            ),
            (
                "EffectDecl: 戻り値の型も、throws も、書かない",
                "effect fn drop(): effects a.users.delete;\n",
                &["Effect: drop() : effects a.users.delete"],
            ),
            (
                "EffectDecl: 戻り値の型の void",
                "effect fn put(): void effects users.put;\n",
                &["Effect: put() : kw(void) effects users.put"],
            ),
            (
                "RowClause: ケースの名前と、else",
                "effect fn accept(): effects orders.put as Stage.Accepted;\neffect fn other(): effects orders.put as else;\n",
                &[
                    "Effect: accept() : effects orders.put as Stage.Accepted",
                    "Effect: other() : effects orders.put as else",
                ],
            ),
            (
                "Transition と CaseSet: ケースの名前の並びか、any",
                "effect fn touch(): effects Checkout as Shopping, Ordered -> any;\neffect fn move(): effects Checkout as any -> Ordered, Shipped;\n",
                &[
                    "Effect: touch() : effects Checkout as Shopping, Ordered -> any",
                    "Effect: move() : effects Checkout as any -> Ordered, Shipped",
                ],
            ),
            (
                "Transition: 対象は、修飾した名前でもよい",
                "effect fn pay(): effects shop.Checkout as Ordered -> Paid;\neffect fn ship(): effects a.b.Checkout as any -> Shipped;\n",
                &[
                    "Effect: pay() : effects shop.Checkout as Ordered -> Paid",
                    "Effect: ship() : effects a.b.Checkout as any -> Shipped",
                ],
            ),
            (
                "op の節では、outer は、戻り値の型の名前",
                "fn f(): outer throws E;\n",
                &["Op: f() : outer throws E"],
            ),
            (
                "op の、戻り値の型の後ろの outer は、順序の違反で、宣言は、木にならない",
                "fn f(): User outer throws E;\n",
                &[],
            ),
            (
                "ExceptionDecl: 名前だけ",
                "exception Gone;\n",
                &["Exception: Gone()"],
            ),
            (
                "ExceptionDecl: 引数",
                "export exception Taken(name: string, count: int);\n",
                &["Exception: export Taken(name: string, count: int)"],
            ),
            (
                "ExceptionDecl: 形",
                "exception NotFound: HttpError {\n  return { status: Status.NotFound };\n}\n",
                &["Exception: NotFound(): HttpError { return rec{status: Status.NotFound}; }"],
            ),
        ],
    );
    t.case(
        "op の、戻り値の型の後ろの outer は、SYN_REQ3",
        || {
            assert_diagnostics("fn f(): User outer throws E;\n", &[on_line(SYN, 1)]);
        },
    );
    tree_cases(
        t,
        &[
            (
                "OpDecl: 形の語と「[]」の戻り値の型の後ろの、本体",
                "fn f(): list<User>[] {\n  g();\n}\n",
                &["Op: f() : list<User>[] { g(); }"],
            ),
            (
                "EffectDecl: 戻り値の型の後ろの effects と、never の後ろの throws",
                "effect fn put(): User effects users.put;\neffect fn stop(): never throws Gone effects users.put;\n",
                &[
                    "Effect: put() : User effects users.put",
                    "Effect: stop() : kw(never) throws Gone effects users.put",
                ],
            ),
        ],
    );
    suite.finish();
}

/// op `trees` が返す、`classify`、`decorator`、`bind` の宣言の木（`main/spec/grammar.hozo`「classify」「decorator の宣言」「bind」）。木の形の持ち主は、`Tree` を実装する型（決定 ANALYZER_ADR16）。
#[test]
fn classify_decorator_bind_trees() {
    let mut suite = Suite::new();
    let t = &mut suite;
    tree_cases(
        t,
        &[
            (
                "ClassifySubject: never",
                "classify Requirement of never {\n  First;\n  Second;\n}\n",
                &["Classify: Requirement of kw(never) { First; Second; }"],
            ),
            (
                "ClassifySubject: any exception と、ExceptionTyping",
                "classify Failure of any exception {\n  Order: any exception as OutOfOrder | a.Unreadable;\n  Rest: any exception as else;\n}\n",
                &["Classify: Failure of any-exception(any) { Order: any exception as OutOfOrder | a.Unreadable; Rest: any exception as kw(else); }"],
            ),
            (
                "ClassifySubject: 型の並びと、ValueTyping",
                "export classify Stage of carts, a.orders {\n  Open: carts as Cart, a.orders as else;\n  Gone: carts as none;\n  Plain;\n}\n",
                &["Classify: export Stage of carts, a.orders { Open: carts as Cart, a.orders as kw(else); Gone: carts as kw(none); Plain; }"],
            ),
            (
                "ClassifyDecl: ケースがなければ、空",
                "classify K of M { }\n",
                &["Classify: K of M { }"],
            ),
            (
                "decorator fn: 引数がなく、節を持つ",
                "decorator fn limited(): throws LimitExceeded prevents effects;\n",
                &["DecoratorFn: marks=[] limited(): throws LimitExceeded prevents"],
            ),
            (
                "decorator fn: 核の印、包んだ関数の引数、引数、残りの引数、節",
                "@repeatable\nexport decorator fn audited(next: fn, label: string?, ...more: string | int): outer throws Offline catches Gone halts Stop reads counter effects step {\n  next();\n}\n",
                &["DecoratorFn: marks=[repeatable] export audited(next: fn, label: string?, ...more: string | int): outer+throws Offline catches Gone halts Stop reads counter effects step { next(); }"],
            ),
            (
                "CatchesClause: recovers と ignores は、target を持たない",
                "decorator fn safe(): catches A, B recovers catches C ignores;\n",
                &["DecoratorFn: marks=[] safe(): catches A, B recovers catches C ignores"],
            ),
            (
                "AnyType: 種類、on、後ろの「?」",
                "decorator fn opt(table: any state, x: any case of M?, y: any state on orders.put?, z: any case, w: any effect?);\n",
                &["DecoratorFn: marks=[] opt(table: any state, x: any case of M ?, y: any state on-state orders.put ?, z: any case, w: any effect ?)"],
            ),
            (
                "AnyType: いちばん後ろの「?」だけが、引数を省ける印",
                "decorator fn inner(x: any case of M?[], y: any case of M?[]?);\n",
                &["DecoratorFn: marks=[] inner(x: any case of M?[], y: any case of M?[] ?)"],
            ),
            (
                "decorator fn: 残りの引数だけ",
                "decorator fn effects(...targets: any effect): effects targets;\n",
                &["DecoratorFn: marks=[] effects(...targets: any effect): effects targets"],
            ),
            (
                "for の形: 引数、残りの引数、付ける先",
                "decorator tags(first: string, ...more: string | int) for op, effect;\n",
                &["DecoratorFor: marks=[] tags(first: string, ...more: string | int) for op, effect"],
            ),
            (
                "for の形: 核の印と、CaseKind の付ける先",
                "@repeatable\n@hint\ndecorator known for case of Known, case, field;\n",
                &["DecoratorFor: marks=[repeatable, hint] known() for case of Known, case, field"],
            ),
            (
                "decorator fn と for の形: 核の印 fakeable",
                "@entry @fakeable\ndecorator fn viaNetwork(host: string): outer throws Offline;\n@fakeable\ndecorator stored(table: string) for read;\n",
                &[
                    "DecoratorFn: marks=[entry, fakeable] viaNetwork(host: string): outer+throws Offline",
                    "DecoratorFor: marks=[fakeable] stored(table: string) for read",
                ],
            ),
            (
                "名前付きのデコレータ",
                "decorator alias = plain(1, name: \"x\");\nexport decorator short = a.b();\n",
                &[
                    "DecoratorAlias: alias = @plain(1, name: \"x\")",
                    "DecoratorAlias: export short = @a.b",
                ],
            ),
            (
                "BindDecl: 名前、名前空間の名前、「*」か「**」",
                "bind orders to store.*;\nbind all to a.b.**;\n",
                &["Bind: orders to store.*", "Bind: all to a.b.**"],
            ),
            (
                "CaseKind.subject: 絞り込みのケースは、TypeExpr.cases",
                "decorator d for case of M on K.A, case of a.M on K.A | K.B;\n",
                &["DecoratorFor: marks=[] d() for case of M on K.A, case of a.M on K.A|K.B"],
            ),
            (
                "AnyType: any case of の型の絞り込みは、AnyType.on ではなく、TypeExpr.cases",
                "decorator fn d(x: any case of M on K.A);\n",
                &["DecoratorFn: marks=[] d(x: any case of M on K.A)"],
            ),
            (
                "AnyType.optional: nullable の後ろの「?」は、引数を省ける印",
                "decorator fn d(x: any case of M[]?);\n",
                &["DecoratorFn: marks=[] d(x: any case of M[] ?)"],
            ),
            (
                "CaseKind の型の絞り込みの後ろに、「?」は続かない。宣言は、木にならない",
                "decorator fn d(x: any case of M on K.A?);\n",
                &[],
            ),
            (
                "of のない any case の後ろに、on 状態.操作 は書けない。宣言は、木にならない",
                "decorator fn d(x: any case on orders.put);\n",
                &[],
            ),
            (
                "any case of never の後ろに、on 状態.操作 は書けない。宣言は、木にならない",
                "decorator fn d(x: any case of never on orders.put);\n",
                &[],
            ),
            (
                "付ける先の CaseKind の型は、省略可能にできない: 「?」。宣言は、木にならない",
                "decorator d for case of M?;\n",
                &[],
            ),
            (
                "付ける先の CaseKind の型は、省略可能にできない: nullable。宣言は、木にならない",
                "decorator d for case of nullable<M>;\n",
                &[],
            ),
            (
                "any case of の型は、省略可能にできない: 「??」。宣言は、木にならない",
                "decorator fn d(x: any case of M??);\n",
                &[],
            ),
            (
                "any case of の型は、省略可能にできない: nullable。宣言は、木にならない",
                "decorator fn d(x: any case of nullable<M>);\n",
                &[],
            ),
        ],
    );
    t.case(
        "CaseKind の型の絞り込みの後ろに、「?」は続かない。SYN_REQ3",
        || {
            assert_diagnostics(
                "decorator fn d(x: any case of M on K.A?);\n",
                &[on_line(SYN, 1)],
            );
        },
    );
    t.case(
        "of のない any case の後ろに、on 状態.操作 は書けない。SYN_REQ3",
        || {
            assert_diagnostics(
                "decorator fn d(x: any case on orders.put);\n",
                &[on_line(SYN, 1)],
            );
        },
    );
    t.case(
        "any case of never の後ろに、on 状態.操作 は書けない。SYN_REQ3",
        || {
            assert_diagnostics(
                "decorator fn d(x: any case of never on orders.put);\n",
                &[on_line(SYN, 1)],
            );
        },
    );
    t.case(
        "付ける先の CaseKind の型は、省略可能にできない: 「?」。SYN_REQ3",
        || {
            assert_diagnostics("decorator d for case of M?;\n", &[on_line(SYN, 1)]);
        },
    );
    t.case(
        "付ける先の CaseKind の型は、省略可能にできない: nullable。SYN_REQ3",
        || {
            assert_diagnostics("decorator d for case of nullable<M>;\n", &[on_line(SYN, 1)]);
        },
    );
    t.case(
        "any case of の型は、省略可能にできない: 「??」。SYN_REQ3",
        || {
            assert_diagnostics("decorator fn d(x: any case of M??);\n", &[on_line(SYN, 1)]);
        },
    );
    t.case(
        "any case of の型は、省略可能にできない: nullable。SYN_REQ3",
        || {
            assert_diagnostics(
                "decorator fn d(x: any case of nullable<M>);\n",
                &[on_line(SYN, 1)],
            );
        },
    );
    tree_cases(
        t,
        &[
            (
                "ClassifySubject: 後ろの印、形の語、リテラルの型",
                "classify K of Order?, list<Order>, \"x\" { }\n",
                &["Classify: K of Order?, list<Order>, lit(\"x\") { }"],
            ),
            (
                "ValueTyping: 後ろの印と、形の語の型",
                "classify K of User?, list<A> {\n  A: User? as none, list<A> as B[];\n}\n",
                &["Classify: K of User?, list<A> { A: User? as kw(none), list<A> as B[]; }"],
            ),
            (
                "decorator fn: 説明のコメント、核の印、export",
                "/** d */\n@repeatable\nexport decorator fn audited(next: fn) {\n  next();\n}\n",
                &["DecoratorFn: marks=[repeatable] /** d */ export audited(next: fn) { next(); }"],
            ),
            (
                "decorator fn: 核の印でないデコレータの適用は、decorators",
                "@note(\"x\")\ndecorator fn tagged();\n",
                &["DecoratorFn: marks=[] @note(\"x\") tagged()"],
            ),
            (
                "decorator fn: any state と any effect の引数と、それを書いた節",
                "decorator fn limit(counter: any state, step: any effect): reads counter effects step;\n",
                &["DecoratorFn: marks=[] limit(counter: any state, step: any effect): reads counter effects step"],
            ),
            (
                "for の形: 付ける先に、op と、ほかの先",
                "decorator m for op, model;\n",
                &["DecoratorFor: marks=[] m() for op, model"],
            ),
        ],
    );
    suite.finish();
}
