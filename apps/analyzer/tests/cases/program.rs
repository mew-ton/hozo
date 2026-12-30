//! IR の宣言と型を作り、取り出す補助。

use super::*;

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
        ArgValue::Record(value) => {
            let fields: Vec<String> = value
                .fields
                .iter()
                .map(|field| format!("{}: {}", field.name, told(&field.value)))
                .collect();
            format!("{{{}}}", fields.join(", "))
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
