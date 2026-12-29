//! ホバー: カーソルの位置のものの説明。

use hozo_analyzer::generated::{Declared, Reference};
use hozo_common::generated::{Position as At, Range as Span_, SourceFile};
use hozo_ir::generated::{
    ArmBody, Decl, Doc, EffectState, Expr, Match, OpParam, Program, Signature, Span, Statement,
};

use crate::heads::{decl_name, Heads};
use crate::pointing::{cursor, pointed};
use crate::positions::counted;
use crate::types::{
    HoverResult, MarkupContent, PositionEncoding, Range, TextDocumentPositionParams,
};

/// カーソルの位置のものの説明。`program` は `references` の指す宣言の IR。ほかの引数は [`crate::definition`] と同じ。
///
/// 1. カーソルのあるファイルと位置は、`pointing::cursor`。なければ、ない。
/// 2. 説明するものは、表の上の行が先。見つからなければ、ない。
///
/// | カーソルの位置 | 説明するもの |
/// |---|---|
/// | 参照（`pointing::pointed`）で、`local` が偽 | 参照の指す宣言: `program.namespaces` のうち、`name` が `target.namespace` のものの `decls` で、`name` が、`target.namespace` と `target.name.text` を `.` でつないだもの（`target.namespace` が空なら、`target.name.text`）の、最初のもの |
/// | 参照で、`local` が真 | 参照の指す字句（`target.name`）を `span` に含む宣言の、その名前の引数か、本体の `val`、`for` の変数、`catch` の名前 |
/// | 参照でない語 | 語を `span` に含む宣言、その宣言のフィールド、union のアーム、分類のケース、引数、本体の `val`、`for` の変数、`catch` の名前のうち、名前（宣言なら、名前空間を除いた名前）が語と同じもの。内側のものが先 |
///
/// - 語は、カーソルの位置の、英数字と `_` の続き。
/// - 「`span` に含む」は、`span.file` がカーソルのファイルの `path` で、`span.start` から `span.end` まで（両端も含む）に位置があること。
///
/// 3. `contents.kind` は、`markdown`。`contents.value` は、次を順につないだもの。名前は、見ている名前空間（カーソルの位置を
///    `span` に含む宣言の名前空間。なければ、空）から見た名前（`heads::Heads`）。
///    - 言語 `hozo` のコードブロック一つ: 宣言の見出し（`Heads::head`）の一行。宣言の中のもの（フィールド、アーム、ケース、
///      引数、`val`、`for`、`catch`）なら、その後ろに、空白二つと、その行（表）。
///    - 説明があれば、空の行と、それと、改行。宣言、フィールド、アーム、ケースは `description.body`、引数は、宣言の説明の
///      `params` のうち、同じ名前のものの `text`。空なら、説明はない。
///    - 宣言が op なら、`signature` の一覧（[`signed`]）。
/// 4. `range` は、参照なら `name.range`、語ならその字句の範囲を、`positions::counted` で LSP の位置にしたもの。
///
/// | もの | 行 |
/// |---|---|
/// | フィールド、op・effect・read・exception の引数 | `名前: 型` |
/// | union のアーム | `名前: 型` |
/// | 分類のケース | `Heads::case_line` |
/// | デコレータの引数 | `Heads::decorator_param` |
/// | `val` | `val 名前: 型`。型が決まらない `val` は `val 名前` |
/// | `for` の変数 | `for (val 名前: 型 of …)` |
/// | `catch` の名前 | `catch (名前)` |
pub fn hover(
    root: &str,
    encoding: &PositionEncoding,
    params: &TextDocumentPositionParams,
    references: &[Reference],
    program: &Program,
    files: &[SourceFile],
) -> Option<HoverResult> {
    let (file, at) = cursor(root, encoding, params, files)?;
    let viewer = program
        .namespaces
        .iter()
        .find(|space| {
            space
                .decls
                .iter()
                .any(|decl| holds(span_of(decl), &file.path, &at))
        })
        .map_or("", |space| space.name.as_str());
    let heads = Heads { program, viewer };
    let (said, range) = match pointed(file, &at, references) {
        Some(reference) if reference.local => {
            (bound(&heads, reference)?, reference.name.range.clone())
        }
        Some(reference) => (
            declared(&heads, &reference.target)?,
            reference.name.range.clone(),
        ),
        None => {
            let (word, range) = word(&file.content, &at)?;
            (named(&heads, &file.path, &at, &word)?, range)
        }
    };
    let lines = Some(file.content.as_str());
    Some(HoverResult {
        contents: MarkupContent {
            value: said.markdown(&heads),
        },
        range: Range {
            start: counted(encoding, lines, &range.start),
            end: counted(encoding, lines, &range.end),
        },
    })
}

/// 説明するもの: 宣言と、その中のものの行と、説明。
struct Said<'a> {
    decl: &'a Decl,
    line: Option<String>,
    about: Option<&'a str>,
}

impl Said<'_> {
    fn markdown(&self, heads: &Heads) -> String {
        let mut value = format!("```hozo\n{}\n", heads.head(self.decl));
        if let Some(line) = &self.line {
            value.push_str(&format!("  {line}\n"));
        }
        value.push_str("```\n");
        if let Some(about) = self.about.filter(|about| !about.is_empty()) {
            value.push_str(&format!("\n{about}\n"));
        }
        if let Decl::Op(op) = self.decl {
            value.push_str(&signed(heads, &op.signature));
        }
        value
    }
}

/// 宣言 `decl` そのものの説明。
fn whole(decl: &Decl) -> Said<'_> {
    Said {
        decl,
        line: None,
        about: description(decl).as_ref().map(|doc| doc.body.as_str()),
    }
}

fn declared<'a>(heads: &Heads<'a>, target: &Declared) -> Option<Said<'a>> {
    let name = match target.namespace.as_str() {
        "" => target.name.text.clone(),
        namespace => format!("{namespace}.{}", target.name.text),
    };
    let spaces = heads.program.namespaces.iter();
    let mut decls = spaces
        .filter(|space| space.name == target.namespace)
        .flat_map(|space| &space.decls);
    decls.find(|decl| decl_name(decl) == name).map(whole)
}

/// 見えている名前の参照 `reference` が指す、引数、`val`、`for` の変数、`catch` の名前。
fn bound<'a>(heads: &Heads<'a>, reference: &Reference) -> Option<Said<'a>> {
    let target = &reference.target;
    let at = &target.name.range.start;
    let name = target.name.text.as_str();
    let decl = decls(heads.program).find(|decl| holds(span_of(decl), &target.file, at))?;
    if let Some(said) = parameter(heads, decl, name, None) {
        return Some(said);
    }
    let line = bodies(decl)
        .iter()
        .find_map(|statements| binding(heads, statements, name, &target.file, at))?;
    Some(Said {
        decl,
        line: Some(line),
        about: None,
    })
}

/// 参照でない語 `word` の、カーソルの位置 `at` を `span` に含むもの。
fn named<'a>(heads: &Heads<'a>, path: &str, at: &At, word: &str) -> Option<Said<'a>> {
    let decl = decls(heads.program).find(|decl| holds(span_of(decl), path, at))?;
    let inner = parameter(heads, decl, word, Some((path, at)))
        .or_else(|| member(heads, decl, word, path, at))
        .or_else(|| {
            let line = bodies(decl)
                .into_iter()
                .find_map(|statements| binding(heads, statements, word, path, at))?;
            Some(Said {
                decl,
                line: Some(line),
                about: None,
            })
        });
    let short = decl_name(decl).rsplit('.').next().unwrap_or_default();
    inner.or_else(|| (short == word).then(|| whole(decl)))
}

/// 宣言 `decl` の、名前が `name` の引数。`placed` があれば、引数の `span` がその位置を含むものだけ（デコレータの引数は、`span` を持たないので、名前だけで探す）。
fn parameter<'a>(
    heads: &Heads<'a>,
    decl: &'a Decl,
    name: &str,
    placed: Option<(&str, &At)>,
) -> Option<Said<'a>> {
    let about = |name: &str| {
        let doc = description(decl).as_ref()?;
        let param = doc.params.iter().find(|param| param.name == name)?;
        Some(param.text.as_str())
    };
    let params: &[OpParam] = match decl {
        Decl::Op(op) => &op.params,
        Decl::Effect(effect) => &effect.params,
        Decl::Read(read) => &read.params,
        Decl::Exception(exception) => &exception.params,
        Decl::Decorator(decorator) => {
            let param = decorator.params.iter().find(|param| param.name == name)?;
            let line = heads.decorator_param(param);
            return Some(Said {
                decl,
                line: Some(line),
                about: about(name),
            });
        }
        _ => return None,
    };
    let found = params.iter().find(|param| {
        param.name == name && placed.is_none_or(|(path, at)| holds(&param.span, path, at))
    })?;
    Some(Said {
        decl,
        line: Some(heads.param_line(found)),
        about: about(name),
    })
}

/// op の `signature` の一覧: 次を順につないだもの。名前は、見ている名前空間から見た名前。効果の名前は、`Heads::effect_name`。
///
/// - 空の行と、`exceptions` が空なら `throws: なし` の一行。ほかは、`throws:` の一行と、例外ごとに `` - `例外` `` の一行。
///   その例外の `relations` のうち、`state` が `prevented` のものがあれば、行の後ろに ` — prevents ` と、その効果の名前を
///   ` | ` でつないだもの。`kept` のものがあれば、`keeps ` と、同じつなぎ方。両方あれば、`prevents` が先で、間は `, `。
/// - 空の行と、`effects` が空なら `effects: なし` の一行。ほかは、`effects:` の一行と、効果ごとに `` - `効果の名前` `` の一行。
/// - `reads` が空でなければ、空の行と、`reads:` の一行と、状態ごとに `` - `状態` `` の一行。
/// - `pure` が真なら、空の行と、`純粋` の一行。
fn signed(heads: &Heads, signature: &Signature) -> String {
    let mut said = String::from("\nthrows:");
    if signature.exceptions.is_empty() {
        said.push_str(" なし");
    }
    said.push('\n');
    for exception in &signature.exceptions {
        let related = |state: EffectState, word: &str| {
            let relations = signature.relations.iter();
            let effects: Vec<String> = relations
                .filter(|each| &each.exception == exception && each.state == state)
                .map(|each| heads.effect_name(&each.effect))
                .collect();
            (!effects.is_empty()).then(|| format!("{word} {}", effects.join(" | ")))
        };
        let notes = [
            related(EffectState::Prevented, "prevents"),
            related(EffectState::Kept, "keeps"),
        ];
        let notes: Vec<String> = notes.into_iter().flatten().collect();
        said.push_str(&format!("- `{}`", heads.name(exception)));
        if !notes.is_empty() {
            said.push_str(&format!(" — {}", notes.join(", ")));
        }
        said.push('\n');
    }
    said.push_str("\neffects:");
    if signature.effects.is_empty() {
        said.push_str(" なし");
    }
    said.push('\n');
    for effect in &signature.effects {
        said.push_str(&format!("- `{}`\n", heads.effect_name(effect)));
    }
    if !signature.reads.is_empty() {
        said.push_str("\nreads:\n");
        for state in &signature.reads {
            said.push_str(&format!("- `{}`\n", heads.name(state)));
        }
    }
    if signature.pure {
        said.push_str("\n純粋\n");
    }
    said
}

/// 宣言 `decl` の、名前が `word` で、`span` が位置 `at` を含む、フィールド、union のアーム、分類のケース。
fn member<'a>(
    heads: &Heads<'a>,
    decl: &'a Decl,
    word: &str,
    path: &str,
    at: &At,
) -> Option<Said<'a>> {
    let (line, about) = match decl {
        Decl::Model(model) => {
            let field = model
                .fields
                .iter()
                .find(|f| f.name == word && holds(&f.span, path, at))?;
            (
                format!("{}: {}", field.name, heads.typ(&field.type_)),
                &field.description,
            )
        }
        Decl::Union(union) => {
            let arm = union
                .arms
                .iter()
                .find(|a| a.name == word && holds(&a.span, path, at))?;
            (
                format!("{}: {}", arm.name, heads.typ(&arm.type_)),
                &arm.description,
            )
        }
        Decl::Classify(classify) => {
            let case = classify
                .cases
                .iter()
                .find(|c| c.name == word && holds(&c.span, path, at))?;
            (heads.case_line(classify, case), &case.description)
        }
        _ => return None,
    };
    Some(Said {
        decl,
        line: Some(line),
        about: about.as_ref().map(|doc| doc.body.as_str()),
    })
}

/// 文の並び `statements` の中の、名前が `name` で、`span` が位置 `at` を含む、`val`、`for` の変数、`catch` の名前の行。
fn binding(
    heads: &Heads,
    statements: &[Statement],
    name: &str,
    path: &str,
    at: &At,
) -> Option<String> {
    statements.iter().find_map(|statement| {
        let here = match statement {
            Statement::Val(val) if val.name == name && holds(&val.span, path, at) => {
                Some(match &val.type_ {
                    Some(typ) => format!("val {name}: {}", heads.typ(typ)),
                    None => format!("val {name}"),
                })
            }
            Statement::For(each) if each.var == name && holds(&each.span, path, at) => Some(
                format!("for (val {name}: {} of …)", heads.typ(&each.var_type)),
            ),
            Statement::Try(attempt)
                if attempt.catch.name == name && holds(&attempt.catch.span, path, at) =>
            {
                Some(format!("catch ({name})"))
            }
            _ => None,
        };
        here.or_else(|| {
            nested(statement)
                .into_iter()
                .find_map(|inner| binding(heads, inner, name, path, at))
        })
    })
}

/// 文 `statement` の中の、文の並び。
fn nested(statement: &Statement) -> Vec<&[Statement]> {
    fn arms(matched: &Match) -> Vec<&[Statement]> {
        let blocks = matched.arms.iter().filter_map(|arm| match &arm.body {
            ArmBody::Block(block) => Some(block.statements.as_slice()),
            _ => None,
        });
        blocks.collect()
    }
    match statement {
        Statement::Val(val) => match &val.expr {
            Some(Expr::Match(matched)) => arms(&matched.match_),
            _ => Vec::new(),
        },
        Statement::Match(matched) => arms(&matched.match_),
        Statement::Disjoint(disjoint) => disjoint
            .arms
            .iter()
            .map(|arm| arm.statements.as_slice())
            .collect(),
        Statement::For(each) => vec![each.body.as_slice()],
        Statement::Try(attempt) => vec![attempt.body.as_slice(), attempt.catch.body.as_slice()],
        _ => Vec::new(),
    }
}

/// 宣言の本体の文の並び。
fn bodies(decl: &Decl) -> Vec<&[Statement]> {
    let body = match decl {
        Decl::Op(op) => &op.body,
        Decl::Decorator(decorator) => &decorator.body,
        Decl::Exception(exception) => &exception.body,
        _ => return Vec::new(),
    };
    body.iter()
        .map(|wiring| wiring.statements.as_slice())
        .collect()
}

fn decls(program: &Program) -> impl Iterator<Item = &Decl> {
    program.namespaces.iter().flat_map(|space| &space.decls)
}

/// `span` が、ファイル `path` の位置 `at` を含むか（両端も含む）。
fn holds(span: &Span, path: &str, at: &At) -> bool {
    let at = (at.line, at.col);
    span.file == path
        && (span.start.line, span.start.col) <= at
        && at <= (span.end.line, span.end.col)
}

/// 位置 `at` の、英数字と `_` の続きと、その範囲。位置に、その文字がなければ、ない。
fn word(content: &str, at: &At) -> Option<(String, Span_)> {
    let line = content
        .split('\n')
        .nth(usize::try_from(at.line - 1).ok()?)?;
    let chars: Vec<char> = line.chars().collect();
    let inside = |c: char| c.is_alphanumeric() || c == '_';
    let col = usize::try_from(at.col - 1).ok()?;
    if !chars.get(col).is_some_and(|c| inside(*c)) {
        return None;
    }
    let start = (0..=col).rev().take_while(|i| inside(chars[*i])).last()?;
    let end = (col..chars.len())
        .take_while(|i| inside(chars[*i]))
        .last()?;
    let point = |col: usize| At {
        line: at.line,
        col: i64::try_from(col).unwrap_or(i64::MAX - 1) + 1,
    };
    let text = chars[start..=end].iter().collect();
    Some((
        text,
        Span_ {
            start: point(start),
            end: point(end + 1),
        },
    ))
}

fn span_of(decl: &Decl) -> &Span {
    match decl {
        Decl::Model(decl) => &decl.span,
        Decl::Scalar(decl) => &decl.span,
        Decl::Union(decl) => &decl.span,
        Decl::State(decl) => &decl.span,
        Decl::Exception(decl) => &decl.span,
        Decl::Effect(decl) => &decl.span,
        Decl::Read(decl) => &decl.span,
        Decl::Classify(decl) => &decl.span,
        Decl::Decorator(decl) => &decl.span,
        Decl::Op(decl) => &decl.span,
        Decl::Ambient(decl) => &decl.span,
    }
}

fn description(decl: &Decl) -> &Option<Doc> {
    match decl {
        Decl::Model(decl) => &decl.description,
        Decl::Scalar(decl) => &decl.description,
        Decl::Union(decl) => &decl.description,
        Decl::State(decl) => &decl.description,
        Decl::Exception(decl) => &decl.description,
        Decl::Effect(decl) => &decl.description,
        Decl::Read(decl) => &decl.description,
        Decl::Classify(decl) => &decl.description,
        Decl::Decorator(decl) => &decl.description,
        Decl::Op(decl) => &decl.description,
        Decl::Ambient(decl) => &decl.description,
    }
}
