//! ホバー: カーソルの位置の名前が指す宣言の説明。

use hozo_analyzer::generated::Reference;
use hozo_common::generated::SourceFile;
use hozo_ir::generated::{Decl, Doc, EffectRef, EffectState, Operation, Program, Signature};

use crate::pointing::pointed;
use crate::positions::counted;
use crate::types::{
    HoverResult, MarkupContent, PositionEncoding, Range, TextDocumentPositionParams,
};

/// カーソルの位置の名前が指す宣言の説明。`program` は `references` の指す宣言の IR。ほかの引数は [`crate::definition`] と同じ。
///
/// 1. 名前は、`definition` と同じに探す。なければ、ない。
/// 2. 参照の `local` が真なら、ない。宣言は、`program.namespaces` のうち、`name` が `target.namespace` のものの `decls` で、
///    `name` が、`target.namespace` と `target.name.text` を `.` でつないだもの（`target.namespace` が空なら、
///    `target.name.text`）の、最初のもの。なければ、ない。
/// 3. `contents.value` は、次を順につないだもの。
///    - 言語 `hozo` のコードブロック一つ: 中身は、下の表の語、空白、宣言の `name` の一行。
///    - 宣言の `description.body` が空でなければ、空の行と、それと、改行。
///    - op なら、`signature` の一覧（[`signed`]）。
/// 4. `range` は、名前の `name.range` の始まりと終わりを、`positions::counted` で LSP の位置にしたもの。
///
/// | 宣言 | 語 |
/// |---|---|
/// | model、union、state、exception、classify | `model`、`union`、`state`、`exception`、`classify` |
/// | scalar | `ambient` が真なら `ambient scalar`、ほかは `scalar` |
/// | effect、read、op | `effect fn`、`read fn`、`fn` |
/// | decorator | `fn` が真なら `decorator fn`、ほかは `decorator` |
/// | ambient の値 | `ambient` |
pub fn hover(
    root: &str,
    encoding: &PositionEncoding,
    params: &TextDocumentPositionParams,
    references: &[Reference],
    program: &Program,
    files: &[SourceFile],
) -> Option<HoverResult> {
    let (file, reference) = pointed(root, encoding, params, references, files)?;
    if reference.local {
        return None;
    }
    let target = &reference.target;
    let name = match target.namespace.as_str() {
        "" => target.name.text.clone(),
        namespace => format!("{namespace}.{}", target.name.text),
    };
    let spaces = program.namespaces.iter();
    let mut decls = spaces
        .filter(|space| space.name == target.namespace)
        .flat_map(|space| &space.decls);
    let decl = decls.find(|decl| headed(decl).1 == name)?;
    let (word, _, description) = headed(decl);
    let mut value = format!("```hozo\n{word} {name}\n```\n");
    let body = description.as_ref().map(|doc| doc.body.as_str());
    if let Some(body) = body.filter(|body| !body.is_empty()) {
        value.push_str(&format!("\n{body}\n"));
    }
    if let Decl::Op(op) = decl {
        value.push_str(&signed(&op.signature));
    }
    let lines = Some(file.content.as_str());
    Some(HoverResult {
        contents: MarkupContent { value },
        range: Range {
            start: counted(encoding, lines, &reference.name.range.start),
            end: counted(encoding, lines, &reference.name.range.end),
        },
    })
}

/// 宣言の語と、名前と、説明。
fn headed(decl: &Decl) -> (&'static str, &str, &Option<Doc>) {
    match decl {
        Decl::Model(decl) => ("model", &decl.name, &decl.description),
        Decl::Scalar(decl) if decl.ambient == Some(true) => {
            ("ambient scalar", &decl.name, &decl.description)
        }
        Decl::Scalar(decl) => ("scalar", &decl.name, &decl.description),
        Decl::Union(decl) => ("union", &decl.name, &decl.description),
        Decl::State(decl) => ("state", &decl.name, &decl.description),
        Decl::Exception(decl) => ("exception", &decl.name, &decl.description),
        Decl::Effect(decl) => ("effect fn", &decl.name, &decl.description),
        Decl::Read(decl) => ("read fn", &decl.name, &decl.description),
        Decl::Classify(decl) => ("classify", &decl.name, &decl.description),
        Decl::Decorator(decl) if decl.fn_ => ("decorator fn", &decl.name, &decl.description),
        Decl::Decorator(decl) => ("decorator", &decl.name, &decl.description),
        Decl::Op(decl) => ("fn", &decl.name, &decl.description),
        Decl::Ambient(decl) => ("ambient", &decl.name, &decl.description),
    }
}

/// op の `signature` の一覧: 次を順につないだもの。効果の名前は、[`effect_name`]。
///
/// - 空の行と、`exceptions` が空なら `throws: なし` の一行。ほかは、`throws:` の一行と、例外ごとに `` - `例外` `` の一行。
///   その例外の `relations` のうち、`state` が `prevented` のものがあれば、行の後ろに ` — prevents ` と、その効果の名前を
///   ` | ` でつないだもの。`kept` のものがあれば、`keeps ` と、同じつなぎ方。両方あれば、`prevents` が先で、間は `, `。
/// - 空の行と、`effects` が空なら `effects: なし` の一行。ほかは、`effects:` の一行と、効果ごとに `` - `効果の名前` `` の一行。
/// - `reads` が空でなければ、空の行と、`reads:` の一行と、状態ごとに `` - `状態` `` の一行。
/// - `pure` が真なら、空の行と、`純粋` の一行。
fn signed(signature: &Signature) -> String {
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
                .map(|each| effect_name(&each.effect))
                .collect();
            (!effects.is_empty()).then(|| format!("{word} {}", effects.join(" | ")))
        };
        let notes = [
            related(EffectState::Prevented, "prevents"),
            related(EffectState::Kept, "keeps"),
        ];
        let notes: Vec<String> = notes.into_iter().flatten().collect();
        said.push_str(&format!("- `{exception}`"));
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
        said.push_str(&format!("- `{}`\n", effect_name(effect)));
    }
    if !signature.reads.is_empty() {
        said.push_str("\nreads:\n");
        for state in &signature.reads {
            said.push_str(&format!("- `{state}`\n"));
        }
    }
    if signature.pure {
        said.push_str("\n純粋\n");
    }
    said
}

/// `NamedEffect` なら `effect`。`DirectEffect` なら、`state`、`.`、操作（`post`、`put`、`delete`）。
fn effect_name(effect: &EffectRef) -> String {
    match effect {
        EffectRef::Named(named) => named.effect.clone(),
        EffectRef::Direct(direct) => {
            let operation = match direct.operation {
                Operation::Post => "post",
                Operation::Put => "put",
                Operation::Delete => "delete",
            };
            format!("{}.{operation}", direct.state)
        }
    }
}
