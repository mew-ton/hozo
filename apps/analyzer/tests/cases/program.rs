//! 診断のコードと、IR から宣言や型を取り出す補助。

use super::*;

/// 渡すファイルのパス。
pub(super) const PATH: &str = "spec/a.hozo";

/// 同じスコープの、同じ名前の宣言のコード。
pub(super) const DUP: &str = "RES_REQ6";

/// 核の型と形の名前を持つ、型と分類の宣言のコード。
pub(super) const CORE: &str = "RES_REQ7";

/// 語彙の宣言どうしの、同じスコープの、同じ名前の宣言のコード。
pub(super) const VOC: &str = "NS_REQ3";

/// 語彙のファイルの、診断に書くパス。
/// 語彙の名前空間に、仕様が書いたブロックの診断のコード（`Requirement.ANALYZER_REQ18`）。
pub(super) const CLAIM: &str = "RES_REQ8";
/// 辿れない要素の診断のコード（`Requirement.ANALYZER_REQ82`）。
pub(super) const REACH: &str = "RES_REQ3";
/// 似た名前の宣言の診断のコード（`Requirement.ANALYZER_REQ19`）。
pub(super) const ALIKE: &str = "RES_REQ11";
/// 指す宣言が見つからない名前の診断のコード（`Requirement.ANALYZER_REQ21`）。
pub(super) const MISSING: &str = "RES_REQ1";
/// 名前空間でも、宣言でもある所を通る名前の診断のコード（`Requirement.ANALYZER_REQ22`）。
pub(super) const AMBIGUOUS: &str = "RES_REQ2";
/// 書いた位置が受け付けない種類の宣言を指す名前の診断のコード（`Requirement.ANALYZER_REQ25`）。
pub(super) const REJECTED: &str = "RES_REQ4";
/// 宣言の中の、相手と重なる名前の診断のコード（`Requirement.ANALYZER_REQ20`）。
pub(super) const RIVAL: &str = "RES_REQ12";
pub(super) const HTTP: &str = "hozo:plugin/http/spec/http.hozo";
pub(super) const WEB: &str = "hozo:plugin/web/spec/web.hozo";

/// 核の型と形の名前（`plugins/language/spec/grammar.hozo`「予約語」の 14 語）。
pub(super) const CORE_NAMES: [&str; 14] = [
    "string", "boolean", "int", "float", "datetime", "date", "time", "duration", "unknown", "void",
    "never", "list", "nullable", "single",
];

/// 順序の違反と、読めない字句のコード。
pub(super) const SYN: &str = "SYN_REQ3";
/// 範囲を超えるリテラルのコード。
pub(super) const LIT: &str = "LIT_REQ1";

/// scalar の `extends` の先の誤りの診断のコード（`Requirement.ANALYZER_REQ29`）。
pub(super) const BASE: &str = "TYPE_REQ9";
/// 指す宣言が一つに決まらない名前の代わり（`plugins/language/spec/ir-spec.hozo` の `IRSpec.Missing`）。
pub(super) const MISSING_SCALAR: &str = "$missing:scalar";
pub(super) const MISSING_TYPE: &str = "$missing:type";
pub(super) const MISSING_MODEL: &str = "$missing:model";
pub(super) const MISSING_STATE: &str = "$missing:state";
pub(super) const MISSING_EXCEPTION: &str = "$missing:exception";
pub(super) const MISSING_MEMBER: &str = "$missing:member";
pub(super) const MISSING_DECL: &str = "$missing:decl";

/// model の継承の誤りの診断のコード（`Requirement.ANALYZER_REQ31`）。
pub(super) const INHERIT: &str = "TYPE_REQ10";
/// インデックスのキーの型の誤りの診断のコード（`Requirement.ANALYZER_REQ32`）。
pub(super) const KEY: &str = "TYPE_REQ11";
/// 元の model にある名前のフィールドの診断のコード（`Requirement.ANALYZER_REQ33`）。
pub(super) const ADDED: &str = "TYPE_REQ13";

/// `override` で変えられない型の診断のコード（`Requirement.ANALYZER_REQ37`）。
pub(super) const CHANGE: &str = "TYPE_REQ14";
/// `override` の形の誤りの診断のコード（`Requirement.ANALYZER_REQ38`）。
pub(super) const SHAPE: &str = "TYPE_REQ15";
/// 値を、有限に作れない宣言の循環の診断のコード（`Requirement.ANALYZER_REQ39`）。
pub(super) const FINITE: &str = "TYPE_REQ18";
pub(super) const NARROWED_CYCLE: &str = "TYPE_REQ25";
/// `Requirement.ANALYZER_REQ65`
pub(super) const NARROWING: &str = "TYPE_REQ12";
/// model への参照でない exception の形の診断のコード（`Requirement.ANALYZER_REQ42`）。
pub(super) const SHAPED: &str = "TYPE_REQ21";
/// `Requirement.ANALYZER_REQ54`
pub(super) const RESULT: &str = "TYPE_REQ17";
/// `Requirement.ANALYZER_REQ57`
pub(super) const TRANSITION: &str = "STATE_REQ4";
pub(super) const MISSING_CLASSIFY: &str = "$missing:classify";
pub(super) const MISSING_READ: &str = "$missing:read";
pub(super) const MISSING_EFFECT: &str = "$missing:effect";
pub(super) const MISSING_FN: &str = "$missing:fn";
pub(super) const MISSING_DECORATOR: &str = "$missing:decorator";
/// `Requirement.ANALYZER_REQ44` の診断のコード
pub(super) const SUBJECT: &str = "CLS_REQ3";
/// `Requirement.ANALYZER_REQ45` の診断のコード
pub(super) const VALUELESS: &str = "CLS_REQ4";
/// `Requirement.ANALYZER_REQ46` の診断のコード
pub(super) const STRAY: &str = "CLS_REQ5";
pub(super) const REST: &str = "CLS_REQ7";
pub(super) const NONE_CASE: &str = "CLS_REQ8";
pub(super) const NARROWED: &str = "CLS_REQ6";
pub(super) const UNDIVIDED: &str = "CLS_REQ11";
pub(super) const OVERLAP: &str = "CLS_REQ12";
/// union のメンバーの誤りの診断のコード（`Requirement.ANALYZER_REQ35`）。
pub(super) const MEMBER: &str = "UNION_REQ1";
/// 等しいリテラルの型のアームの診断のコード（`Requirement.ANALYZER_REQ36`）。
pub(super) const LITERAL: &str = "UNION_REQ2";

/// IR の、名前空間 `namespace` の union の宣言（IR の順）。
pub(super) fn unions<'a>(program: &'a Program, namespace: &str) -> Vec<&'a Union> {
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
pub(super) fn union_named<'a>(program: &'a Program, name: &str) -> &'a Union {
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
pub(super) fn member_targets<'a>(program: &'a Program, name: &str) -> Vec<&'a str> {
    union_named(program, name)
        .members
        .iter()
        .map(|member| member.target.as_str())
        .collect()
}

/// IR の、名前空間 `namespace` の宣言の `name`（IR の順）。
pub(super) fn decl_names<'a>(program: &'a Program, namespace: &str) -> Vec<&'a str> {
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
pub(super) fn decorators<'a>(program: &'a Program, namespace: &str) -> Vec<&'a Decorator> {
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

pub(super) fn typed(types: Vec<Type>) -> ParamType {
    ParamType::Type(TypeParam { types })
}

pub(super) fn by_classify(classify: &str) -> CaseKind {
    CaseKind {
        classify: Some(classify.to_string()),
        subject: None,
    }
}

pub(super) fn by_subject(subject: Type) -> CaseKind {
    CaseKind {
        classify: None,
        subject: Some(subject),
    }
}

/// IR の、名前空間 `namespace` の op の宣言（IR の順）。
pub(super) fn ops<'a>(program: &'a Program, namespace: &str) -> Vec<&'a Op> {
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

pub(super) fn named_read(read: &str) -> ReadRef {
    ReadRef::Named(NamedRead {
        read: read.to_string(),
    })
}

pub(super) fn named_effect(effect: &str) -> EffectRef {
    EffectRef::Named(NamedEffect {
        effect: effect.to_string(),
    })
}

pub(super) fn direct_effect(state: &str, operation: Operation) -> EffectRef {
    EffectRef::Direct(DirectEffect {
        state: state.to_string(),
        operation,
    })
}

/// IR の、名前空間 `namespace` の効果の宣言（IR の順）。
pub(super) fn effects<'a>(program: &'a Program, namespace: &str) -> Vec<&'a Effect> {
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
pub(super) fn builtin(
    state: &str,
    operation: Operation,
) -> (Option<EffectTarget>, Option<Vec<String>>) {
    let target = EffectTarget::Builtin(BuiltinTarget {
        state: state.to_string(),
        operation,
    });
    (Some(target), Some(vec![state.to_string()]))
}

pub(super) fn transition(of: &str, from: CaseSet, to: CaseSet) -> EffectTarget {
    EffectTarget::Transition(TransitionTarget {
        of: of.to_string(),
        from,
        to,
    })
}

pub(super) fn listed(cases: &[&str]) -> CaseSet {
    CaseSet::Cases(ListedCases {
        cases: cases.iter().map(|case| case.to_string()).collect(),
    })
}

/// IR の、名前空間 `namespace` の read の宣言（IR の順）。
pub(super) fn reads<'a>(program: &'a Program, namespace: &str) -> Vec<&'a Read> {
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
pub(super) fn ambients<'a>(program: &'a Program, namespace: &str) -> Vec<&'a Ambient> {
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
pub(super) fn states<'a>(program: &'a Program, namespace: &str) -> Vec<&'a State> {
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
pub(super) fn exceptions<'a>(program: &'a Program, namespace: &str) -> Vec<&'a Exception> {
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
pub(super) fn classify_named<'a>(program: &'a Program, name: &str) -> &'a Classify {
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
pub(super) fn typings(classify: &Classify) -> Vec<Vec<(Option<&str>, NarrowBy, Type)>> {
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
pub(super) fn lines_of(content: &str, code: &str) -> Vec<i64> {
    parse_with(&[(PATH, content)], &[])
        .iter()
        .filter(|d| d.code == code)
        .map(|d| d.range.as_ref().expect("a range").start.line)
        .collect()
}

/// 仕様 `content` の診断の、コードと、範囲の文字の並び（一行の中）を、位置の順に。
pub(super) fn marked(content: &str) -> Vec<(String, String)> {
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

/// `marked` のうち、コードが `BIND_REQ1`、`BIND_REQ2`、`BIND_REQ5` のもの。
pub(super) fn bind_marks(content: &str) -> Vec<(String, String)> {
    let codes = ["BIND_REQ1", "BIND_REQ2", "BIND_REQ5"];
    let found = marked(content).into_iter();
    found
        .filter(|(code, _)| codes.contains(&code.as_str()))
        .collect()
}

/// コード `code` の診断の、始まりの行と、列の幅。
pub(super) fn lined(content: &str, code: &str) -> Vec<(i64, i64)> {
    let found = parse_with(&[(PATH, content)], &[]).into_iter();
    found
        .filter(|d| d.code == code)
        .map(|d| {
            let range = d.range.expect("a range");
            assert_eq!(range.start.line, range.end.line);
            (range.start.line, range.end.col - range.start.col)
        })
        .collect()
}

/// `marked` のうち、コード `code` のもの。
pub(super) fn coded_marks(content: &str, code: &str) -> Vec<(String, String)> {
    let found = marked(content).into_iter();
    found.filter(|(found, _)| found == code).collect()
}

pub(super) fn marks(wants: &[(&str, &str)]) -> Vec<(String, String)> {
    let owned = wants
        .iter()
        .map(|(code, text)| (code.to_string(), text.to_string()));
    owned.collect()
}

/// 型の組に使う宣言。
pub(super) const SETS: &str = "model M { id: string; } model N { id: string; } model Sub extends M { } scalar Email extends string; scalar Work extends Email; ambient scalar Element; ambient scalar Button extends Element; union Page { Ready: M; Missing: N; } union Word { Any: string; Fixed: \"x\"; } union Outer { In: Page; Other: N; } union Sev { E: \"error\"; W: \"warning\"; } union Mixed { Count: int; Items: string[]; } union Holed { A: Nope; B: N; } scalar Lost extends Nope; scalar Ring extends Loop; scalar Loop extends Ring; classify K of M { A; B; } classify L of M { A; X; } classify T of string { P; Q; } union Tagged { Hot: M on K.A | K.B; Plain: N; }";

/// 組 `(S, T)` ごとに、`classify … of S { A: S as T; }` を書き、コード `code` の診断になった組の番号を返す。
pub(super) fn judged(pairs: &[(&str, &str)], code: &str) -> Vec<usize> {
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
pub(super) fn classified(classifies: &str) -> String {
    format!(
        "namespace a {{\n  model M {{ id: string; }}\n  model N {{ id: string; }}\n  model O {{ id: string; }}\n  union Page {{ Ready: M; Missing: N; Broken: O; }}\n  state carts: list<M>;\n  state token: nullable<string>;\n  state other: nullable<string>;\n  state p: single<Page>;\n  state q: single<Page>;\n  fn find(): M?;\n  fn quiet();\n  fn gone(): never throws Failed;\n  read fn peek(): string? reads token;\n  exception Failed;\n  exception Broken;\n  exception Lost;\n  union Transport {{ Broken; Lost; }}\n  {classifies}\n}}\nnamespace b {{ fn lookup(): a.M; state far: single<string>; }}\n"
    )
}

/// 説明のないアームの IR。
pub(super) fn arm(name: &str, type_: Type, span: Span) -> UnionArm {
    UnionArm {
        name: name.to_string(),
        type_,
        description: None,
        span,
    }
}

/// IR の、名前空間 `namespace` の model の宣言（IR の順）。
pub(super) fn models<'a>(program: &'a Program, namespace: &str) -> Vec<&'a Model> {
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
pub(super) fn field(name: &str, type_: Type, span: Span) -> Field {
    Field {
        name: name.to_string(),
        description: None,
        type_,
        decorators: vec![],
        span,
    }
}

pub(super) fn field_names(model: &Model) -> Vec<&str> {
    model
        .fields
        .iter()
        .map(|field| field.name.as_str())
        .collect()
}

pub(super) fn extends(base: &str, removed: &[&str], overridden: &[&str]) -> ModelExtends {
    let owned = |names: &[&str]| names.iter().map(|name| (*name).to_string()).collect();
    ModelExtends {
        base: base.to_string(),
        removed: owned(removed),
        overridden: owned(overridden),
    }
}

/// 仕様のファイル `files` と、語彙のファイル `vocabulary` から、op `analyze` が返すもの。
pub(super) fn analyzed(files: &[(&str, &str)], vocabulary: &[(&str, &str)]) -> Analysis {
    match hozo_analyzer::ops().analyze(&source_files(files), &source_files(vocabulary), &vec![]) {
        Ok(analysis) => analysis,
        Err(err) => panic!("want the analysis, got {err}"),
    }
}

/// 別のプロジェクト: `dir`、`direct`、ファイル（パスと中身）。
pub(super) type Other<'a> = (&'a str, bool, &'a [(&'a str, &'a str)]);

/// 仕様のファイル `files`、語彙のファイル `vocabulary`、別のプロジェクト `projects` から、op `analyze` が返すもの。
pub(super) fn analyzed_across(
    files: &[(&str, &str)],
    vocabulary: &[(&str, &str)],
    projects: &[Other],
) -> Analysis {
    let projects = projects
        .iter()
        .map(|(dir, direct, files)| ProjectFiles {
            dir: (*dir).to_string(),
            direct: *direct,
            files: source_files(files),
        })
        .collect();
    match hozo_analyzer::ops().analyze(&source_files(files), &source_files(vocabulary), &projects) {
        Ok(analysis) => analysis,
        Err(err) => panic!("want the analysis, got {err}"),
    }
}

/// 診断の、コードと、ファイル `path` の中身 `content` で、位置が指す字句（返した順）。ほかのファイルの診断は、落とす。
pub(super) fn spotted(
    path: &str,
    content: &str,
    diagnostics: &[Diagnostic],
) -> Vec<(String, String)> {
    let texts = diagnostics.iter().map(|d| {
        assert_eq!(d.file.as_deref(), Some(path), "{d:?}");
        let range = d.range.as_ref().expect("a range");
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

/// IR の、名前空間 `namespace` の宣言の、`name` と `project`（IR の順）。
pub(super) fn decl_projects<'a>(
    program: &'a Program,
    namespace: &str,
) -> Vec<(&'a str, Option<i64>)> {
    program
        .namespaces
        .iter()
        .filter(|space| space.name == namespace)
        .flat_map(|space| &space.decls)
        .map(|decl| match decl {
            Decl::Scalar(decl) => (decl.name.as_str(), decl.project),
            Decl::Model(decl) => (decl.name.as_str(), decl.project),
            Decl::Union(decl) => (decl.name.as_str(), decl.project),
            Decl::State(decl) => (decl.name.as_str(), decl.project),
            Decl::Exception(decl) => (decl.name.as_str(), decl.project),
            Decl::Classify(decl) => (decl.name.as_str(), decl.project),
            Decl::Ambient(decl) => (decl.name.as_str(), decl.project),
            Decl::Read(decl) => (decl.name.as_str(), decl.project),
            Decl::Effect(decl) => (decl.name.as_str(), decl.project),
            Decl::Op(decl) => (decl.name.as_str(), decl.project),
            Decl::Decorator(decl) => (decl.name.as_str(), decl.project),
        })
        .collect()
}

/// IR の、名前空間 `namespace` の op `name`。
pub(super) fn op_named<'a>(program: &'a Program, namespace: &str, name: &str) -> &'a Op {
    let spaces = program
        .namespaces
        .iter()
        .filter(|space| space.name == namespace);
    let found = spaces
        .flat_map(|space| &space.decls)
        .find_map(|decl| match decl {
            Decl::Op(op) if op.name == name => Some(op),
            _ => None,
        });
    found.unwrap_or_else(|| panic!("want the op {name}"))
}

/// IR の、名前空間 `namespace` の、`name` の宣言の `decorators`（同じ名前は、先頭）。
pub(super) fn applications<'a>(
    program: &'a Program,
    namespace: &str,
    name: &str,
) -> &'a [Application] {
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
pub(super) fn param_applications<'a>(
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
pub(super) fn head_span(content: &str, needle: &str, width: i64) -> Span {
    let whole = span_of(PATH, content, needle);
    let end = Pos {
        line: whole.start.line,
        col: whole.start.col + width,
    };
    Span { end, ..whole }
}

/// `needle` の頭の `@tag()` の、デコレータ `decorator` の適用。
pub(super) fn tagged(decorator: &str, content: &str, needle: &str) -> Application {
    Application {
        decorator: decorator.to_string(),
        via: None,
        args: Vec::new(),
        span: head_span(content, needle, 6),
    }
}

/// IR の、名前空間 `a` の、`name` の op の本体の文（同じ名前は、先頭）。
pub(super) fn body_of(program: &Program, name: &str) -> Vec<Statement> {
    let found = ops(program, "a").into_iter().find(|op| op.name == name);
    let op = found.unwrap_or_else(|| panic!("want the op {name}"));
    let body = op.body.as_ref();
    body.unwrap_or_else(|| panic!("want a body of {name}"))
        .statements
        .clone()
}

/// 引数の値の、短い書き方。
pub(super) fn told(value: &ArgValue) -> String {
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
pub(super) fn bound(applications: &[Application]) -> Vec<String> {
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
pub(super) fn descriptions<'a>(
    program: &'a Program,
    namespace: &str,
) -> Vec<(&'a str, Option<&'a Doc>)> {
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
pub(super) fn described<'a>(program: &'a Program, namespace: &str, name: &str) -> Option<&'a Doc> {
    let found = descriptions(program, namespace);
    match found.iter().find(|(known, _)| *known == name) {
        Some((_, doc)) => *doc,
        None => panic!("want the declaration {name}, got {found:?}"),
    }
}

/// `description` の `summary`（持たなければ、`None`）。
pub(super) fn summary(doc: Option<&Doc>) -> Option<&str> {
    doc.map(|doc| doc.summary.as_str())
}

/// タグを持たない `Doc`。
pub(super) fn prose(summary: &str, body: &str) -> Doc {
    Doc {
        summary: summary.to_string(),
        body: body.to_string(),
        params: Vec::new(),
        throws: Vec::new(),
        see: Vec::new(),
    }
}

pub(super) fn doc_param(name: &str, text: &str) -> DocParam {
    DocParam {
        name: name.to_string(),
        text: text.to_string(),
    }
}

pub(super) fn doc_throws(exception: &str, text: &str) -> DocThrows {
    DocThrows {
        exception: exception.to_string(),
        text: text.to_string(),
    }
}

/// 仕様のファイル一つ（`PATH`）の、診断のない IR。
pub(super) fn clean_ir(content: &str) -> Program {
    let got = analyzed(&[(PATH, content)], &[]);
    assert_eq!(codes(&got.diagnostics), Vec::<&str>::new());
    got.program
}

/// 仕様のファイル一つ（`PATH`）の IR。
pub(super) fn ir(content: &str) -> Program {
    analyzed(&[(PATH, content)], &[]).program
}

/// 効果の `name` と `row`（IR の順）。
pub(super) fn rows<'a>(
    program: &'a Program,
    namespace: &str,
) -> Vec<(&'a str, Option<RowTransition>)> {
    effects(program, namespace)
        .into_iter()
        .map(|effect| (effect.name.as_str(), effect.row.clone()))
        .collect()
}

/// 行の遷移。`after` は、`classify` と `to`。
pub(super) fn row(param: &str, after: Option<(&str, &str)>) -> RowTransition {
    RowTransition {
        param: param.to_string(),
        classify: after.map(|(classify, _)| classify.to_string()),
        to: after.map(|(_, to)| to.to_string()),
    }
}

/// IR の名前空間の名前（IR の順）。
pub(super) fn spaces(program: &Program) -> Vec<&str> {
    program
        .namespaces
        .iter()
        .map(|space| space.name.as_str())
        .collect()
}

/// IR の、名前空間 `namespace` の scalar の宣言（IR の順）。
pub(super) fn scalars<'a>(program: &'a Program, namespace: &str) -> Vec<&'a Scalar> {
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
pub(super) fn bases(content: &str) -> Vec<Option<Type>> {
    scalars(&ir(content), "")
        .into_iter()
        .map(|scalar| scalar.base.clone())
        .collect()
}

/// `content` の中の、ちょうど一度だけ現れる `needle` の範囲の、IR の位置。
pub(super) fn span_of(file: &str, content: &str, needle: &str) -> Span {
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
pub(super) fn plain_scalar(name: &str, span: Span, base: Option<Type>) -> Scalar {
    Scalar {
        uses: Vec::new(),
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

pub(super) fn core_type(name: CoreName) -> Type {
    Type::Core(CoreType { name })
}

pub(super) fn ref_type(target: &str) -> Type {
    Type::Ref(RefType {
        target: target.to_string(),
    })
}

pub(super) fn array_type(of: Type) -> Type {
    Type::Array(Box::new(ArrayType { of }))
}

pub(super) fn case_type(classify: &str, cases: &[&str], of: Type) -> Type {
    Type::Case(Box::new(CaseType {
        classify: classify.to_string(),
        cases: cases.iter().map(|case| case.to_string()).collect(),
        of,
    }))
}

pub(super) fn optional_type(of: Type) -> Type {
    Type::Optional(Box::new(OptionalType { of }))
}

pub(super) fn literal_type(literal: Literal) -> Type {
    Type::Literal(LiteralType { literal })
}

pub(super) fn string_literal(value: &str) -> Type {
    literal_type(Literal::String(StringLiteral {
        value: value.to_string(),
    }))
}
