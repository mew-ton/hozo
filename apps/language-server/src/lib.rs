//! 言語サーバー: LSP の形と、hozoc の形を、写し合う。

use std::rc::Rc;

use generated::{
    Changed, Closed, Definition, Diagnostic, DidChangeTextDocumentParams,
    DidCloseTextDocumentParams, DidOpenTextDocumentParams, DocumentSymbol, Exit, Hover,
    HoverResult, Incoming, Initialize, InitializeParams, Initialized, Location, MarkupContent,
    OpenDocument, Opened, Position, PositionEncoding, PublishDiagnosticsParams, Range, Saved,
    Shutdown, Symbols, TextDocumentPositionParams, Unsupported, Vocabulary, VocabularyParams,
    VocabularyResult, Watched,
};
use hozo_analyzer::generated::{Reference, Symbol, SymbolKind};
use hozo_common::generated::{
    Diagnostic as Found, Position as At, Range as Span, Severity, SourceFile,
};
use hozo_ir::generated::{Decl, Doc, EffectRef, EffectState, Operation, Program, Signature};
use hozo_runtime::{json, Error};
use serde_json::Value;

#[rustfmt::skip]
pub mod generated;

/// 葉の実装。
pub struct LanguageServer;

/// 葉の実装を持たせた、この名前空間の op。
pub fn ops() -> generated::Impl {
    generated::Impl::new(Rc::new(LanguageServer))
}

impl generated::Leaves for LanguageServer {
    fn received(&self, body: &String) -> Result<Incoming, Error> {
        Ok(received(body))
    }

    fn encoding(&self, params: &InitializeParams) -> Result<PositionEncoding, Error> {
        let general = params
            .capabilities
            .as_ref()
            .and_then(|c| c.general.as_ref());
        let offered = general.and_then(|g| g.position_encodings.as_ref());
        let utf8 = offered.is_some_and(|all| all.iter().any(|each| each == "utf-8"));
        Ok(if utf8 {
            PositionEncoding::Utf8
        } else {
            PositionEncoding::Utf16
        })
    }

    fn file_path(&self, uri: &String) -> Result<Option<String>, Error> {
        Ok(file_path(uri))
    }

    fn root_of(&self, params: &InitializeParams) -> Result<Option<String>, Error> {
        let folders = params.workspace_folders.as_ref();
        let first = || {
            folders
                .and_then(|all| all.first())
                .map(|folder| &folder.uri)
        };
        Ok(params
            .root_uri
            .as_ref()
            .or_else(first)
            .and_then(|uri| file_path(uri)))
    }

    fn path_of(&self, root: &String, uri: &String) -> Result<Option<String>, Error> {
        Ok(path_of(root, uri))
    }

    fn replaced(
        &self,
        documents: &Vec<OpenDocument>,
        document: &OpenDocument,
    ) -> Result<Vec<OpenDocument>, Error> {
        Ok(replaced(documents, document.clone()))
    }

    fn opened(
        &self,
        documents: &Vec<OpenDocument>,
        root: &String,
        params: &DidOpenTextDocumentParams,
    ) -> Result<Vec<OpenDocument>, Error> {
        let text = Some(&params.text_document.text);
        Ok(updated(documents, root, &params.text_document.uri, text))
    }

    fn changed(
        &self,
        documents: &Vec<OpenDocument>,
        root: &String,
        params: &DidChangeTextDocumentParams,
    ) -> Result<Vec<OpenDocument>, Error> {
        let text = params.content_changes.last().map(|change| &change.text);
        Ok(updated(documents, root, &params.text_document.uri, text))
    }

    fn closed(
        &self,
        documents: &Vec<OpenDocument>,
        root: &String,
        params: &DidCloseTextDocumentParams,
    ) -> Result<Vec<OpenDocument>, Error> {
        let path = path_of(root, &params.text_document.uri);
        let kept = documents
            .iter()
            .filter(|each| Some(&each.path) != path.as_ref());
        Ok(kept.cloned().collect())
    }

    fn open_at(
        &self,
        documents: &Vec<OpenDocument>,
        root: &String,
        uri: &String,
    ) -> Result<Option<OpenDocument>, Error> {
        let path = path_of(root, uri);
        let open = |path| documents.iter().find(|each| each.path == path);
        Ok(path.and_then(open).cloned())
    }

    fn symbols(
        &self,
        encoding: &PositionEncoding,
        content: &String,
        outline: &Vec<Symbol>,
    ) -> Result<Vec<DocumentSymbol>, Error> {
        Ok(symbols(encoding, content, outline))
    }

    fn placed(
        &self,
        encoding: &PositionEncoding,
        content: &String,
        position: &Position,
    ) -> Result<At, Error> {
        Ok(placed(encoding, content, position))
    }

    fn definition(
        &self,
        root: &String,
        encoding: &PositionEncoding,
        params: &TextDocumentPositionParams,
        references: &Vec<Reference>,
        files: &Vec<SourceFile>,
    ) -> Result<Option<Location>, Error> {
        Ok(definition(root, encoding, params, references, files))
    }

    fn hover(
        &self,
        root: &String,
        encoding: &PositionEncoding,
        params: &TextDocumentPositionParams,
        references: &Vec<Reference>,
        program: &Program,
        files: &Vec<SourceFile>,
    ) -> Result<Option<HoverResult>, Error> {
        Ok(hover(root, encoding, params, references, program, files))
    }

    fn vocabulary(
        &self,
        params: &VocabularyParams,
        files: &Vec<SourceFile>,
    ) -> Result<Option<VocabularyResult>, Error> {
        let found = files.iter().find(|file| file.path == params.uri);
        Ok(found.map(|file| VocabularyResult {
            content: file.content.clone(),
        }))
    }

    fn interrupted(&self, reason: &String) -> Result<Found, Error> {
        Ok(Found {
            severity: Severity::Warning,
            code: "LSP_REQ2".to_string(),
            message: format!(
                "プラグインの check が、最後まで走らなかった（プラグインの診断は、出ていない）: {reason}"
            ),
            file: None,
            range: None,
        })
    }

    fn unconfigured(&self, files: &Vec<SourceFile>) -> Result<Vec<Found>, Error> {
        let start = At { line: 1, col: 1 };
        let warning = |file: &SourceFile| Found {
            severity: Severity::Warning,
            code: "LSP_REQ1".to_string(),
            message: "hozo.toml が見つからない。設定の検査は行っていない".to_string(),
            file: Some(file.path.clone()),
            range: Some(Span {
                start: start.clone(),
                end: start.clone(),
            }),
        };
        Ok(files.iter().map(warning).collect())
    }

    fn uri_of(&self, root: &String, path: &String) -> Result<String, Error> {
        Ok(uri_of(root, path))
    }

    fn counted(
        &self,
        encoding: &PositionEncoding,
        content: &Option<String>,
        at: &At,
    ) -> Result<Position, Error> {
        Ok(counted(encoding, content.as_deref(), at))
    }

    fn grouped(
        &self,
        root: &String,
        encoding: &PositionEncoding,
        found: &Vec<Found>,
        files: &Vec<SourceFile>,
    ) -> Result<Vec<PublishDiagnosticsParams>, Error> {
        Ok(grouped(root, encoding, found, files))
    }

    fn changed_since(
        &self,
        current: &Vec<PublishDiagnosticsParams>,
        previous: &Vec<PublishDiagnosticsParams>,
    ) -> Result<Vec<PublishDiagnosticsParams>, Error> {
        let fresh = current.iter().filter(|each| !previous.contains(each));
        let gone = previous
            .iter()
            .filter(|old| current.iter().all(|each| each.uri != old.uri));
        let cleared = gone.map(|old| PublishDiagnosticsParams {
            uri: old.uri.clone(),
            diagnostics: Vec::new(),
        });
        Ok(fresh.cloned().chain(cleared).collect())
    }
}

fn received(body: &str) -> Incoming {
    let unsupported = |id: Option<String>| Incoming::Unsupported(Unsupported { id });
    let Ok(Value::Object(message)) = serde_json::from_str::<Value>(body) else {
        return unsupported(None);
    };
    let Some(Value::String(method)) = message.get("method") else {
        return unsupported(None);
    };
    let id = message
        .get("id")
        .filter(|id| !id.is_null())
        .map(Value::to_string);
    let params = message.get("params").map(Value::to_string);
    read(method, id.clone(), params.as_deref().unwrap_or("null")).unwrap_or(unsupported(id))
}

/// 表にある `method` のメッセージ。表にないか、形に読めなければ、ない。
fn read(method: &str, id: Option<String>, params: &str) -> Option<Incoming> {
    Some(match method {
        "initialize" => Incoming::Initialize(Initialize {
            id: id?,
            params: json::from_str(params).ok()?,
        }),
        "initialized" => Incoming::Initialized(Initialized {}),
        "shutdown" => Incoming::Shutdown(Shutdown { id: id? }),
        "exit" => Incoming::Exit(Exit {}),
        "textDocument/didOpen" => Incoming::Opened(Opened {
            params: json::from_str(params).ok()?,
        }),
        "textDocument/didChange" => Incoming::Changed(Changed {
            params: json::from_str(params).ok()?,
        }),
        "textDocument/didClose" => Incoming::Closed(Closed {
            params: json::from_str(params).ok()?,
        }),
        "textDocument/didSave" => Incoming::Saved(Saved {}),
        "workspace/didChangeWatchedFiles" => Incoming::Watched(Watched {}),
        "textDocument/definition" => Incoming::Definition(Definition {
            id: id?,
            params: json::from_str(params).ok()?,
        }),
        "textDocument/hover" => Incoming::Hover(Hover {
            id: id?,
            params: json::from_str(params).ok()?,
        }),
        "hozo/vocabulary" => Incoming::Vocabulary(Vocabulary {
            id: id?,
            params: json::from_str(params).ok()?,
        }),
        "textDocument/documentSymbol" => Incoming::Symbols(Symbols {
            id: id?,
            params: json::from_str(params).ok()?,
        }),
        _ => return None,
    })
}

fn file_path(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix("file:")?;
    let path = match rest.strip_prefix("//") {
        Some(after) => &after[after.find('/')?..],
        None => rest,
    };
    if !path.starts_with('/') {
        return None;
    }
    let mut bytes = Vec::with_capacity(path.len());
    let mut rest = path.as_bytes();
    while let Some((&first, tail)) = rest.split_first() {
        let hex = |digits: &[u8]| {
            let text = std::str::from_utf8(digits).ok()?;
            u8::from_str_radix(text, 16).ok()
        };
        match (first, tail.get(..2).and_then(hex)) {
            (b'%', Some(byte)) => {
                bytes.push(byte);
                rest = &tail[2..];
            }
            _ => {
                bytes.push(first);
                rest = tail;
            }
        }
    }
    let path = String::from_utf8(bytes).ok()?;
    Some(match path.as_bytes() {
        [b'/', letter, b':', rest @ ..]
            if letter.is_ascii_alphabetic() && rest.first().is_none_or(|c| *c == b'/') =>
        {
            format!("{}{}", letter.to_ascii_uppercase() as char, &path[2..])
        }
        _ => path,
    })
}

/// Windows のドライブ（英字一つと `:/`）で始まるパスか。
fn on_drive(path: &str) -> bool {
    matches!(path.as_bytes(), [letter, b':', b'/', ..] if letter.is_ascii_alphabetic())
}

fn path_of(root: &str, uri: &str) -> Option<String> {
    if uri.starts_with("hozo:") {
        return Some(uri.to_string());
    }
    let path = file_path(uri)?;
    let under = path.strip_prefix(root.trim_end_matches('/'));
    let relative = under.and_then(|rest| rest.strip_prefix('/'));
    Some(relative.map(ToString::to_string).unwrap_or(path))
}

fn replaced(documents: &[OpenDocument], document: OpenDocument) -> Vec<OpenDocument> {
    let mut all = documents.to_vec();
    match all.iter_mut().find(|each| each.path == document.path) {
        Some(same) => *same = document,
        None => all.push(document),
    }
    all
}

/// URI `uri` の文書の中身を、`text` にした並び。パスにならない URI と、`text` がないときは、変えない。
fn updated(
    documents: &[OpenDocument],
    root: &str,
    uri: &str,
    text: Option<&String>,
) -> Vec<OpenDocument> {
    match (path_of(root, uri), text) {
        (Some(path), Some(text)) => {
            let content = text.clone();
            replaced(documents, OpenDocument { path, content })
        }
        _ => documents.to_vec(),
    }
}

fn uri_of(root: &str, path: &str) -> String {
    if path.starts_with("hozo:") {
        return path.to_string();
    }
    let mut absolute = if path.starts_with('/') || on_drive(path) {
        path.to_string()
    } else {
        format!("{}/{path}", root.trim_end_matches('/'))
    };
    if on_drive(&absolute) {
        absolute.insert(0, '/');
    }
    let mut uri = String::from("file://");
    for byte in absolute.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
            uri.push(byte as char);
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    uri
}

fn counted(encoding: &PositionEncoding, content: Option<&str>, at: &At) -> Position {
    let before = usize::try_from(at.col - 1).unwrap_or(0);
    let row = usize::try_from(at.line - 1).ok();
    let line = content
        .zip(row)
        .and_then(|(text, row)| text.split('\n').nth(row));
    let character = match line {
        Some(line) => {
            let line = line.strip_suffix('\r').unwrap_or(line);
            let width = |c: char| width(encoding, c);
            line.chars().take(before).map(width).sum()
        }
        None => before,
    };
    Position {
        line: at.line - 1,
        character: i64::try_from(character).unwrap_or(i64::MAX),
    }
}

fn width(encoding: &PositionEncoding, c: char) -> usize {
    match encoding {
        PositionEncoding::Utf8 => c.len_utf8(),
        PositionEncoding::Utf16 => c.len_utf16(),
    }
}

fn placed(encoding: &PositionEncoding, content: &str, position: &Position) -> At {
    let character = usize::try_from(position.character).unwrap_or(0);
    let row = usize::try_from(position.line).ok();
    let line = row.and_then(|row| content.split('\n').nth(row));
    let before = match line {
        Some(line) => {
            let mut length = 0;
            let fits = |c: &char| {
                length += width(encoding, *c);
                length <= character
            };
            line.chars().take_while(fits).count()
        }
        None => character,
    };
    At {
        line: position.line + 1,
        col: i64::try_from(before).unwrap_or(i64::MAX - 1) + 1,
    }
}

/// カーソルのあるファイルと、カーソルの位置の名前の参照。
fn pointed<'a>(
    root: &str,
    encoding: &PositionEncoding,
    params: &TextDocumentPositionParams,
    references: &'a [Reference],
    files: &'a [SourceFile],
) -> Option<(&'a SourceFile, &'a Reference)> {
    let path = path_of(root, &params.text_document.uri)?;
    let file = files.iter().find(|file| file.path == path)?;
    let at = placed(encoding, &file.content, &params.position);
    let key = |at: &At| (at.line, at.col);
    let under = |each: &&Reference| {
        let range = &each.name.range;
        each.file == file.path && key(&range.start) <= key(&at) && key(&at) <= key(&range.end)
    };
    Some((file, references.iter().find(under)?))
}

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

/// op の `signature` の一覧（LANGUAGESERVER_REQ12）。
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

fn hover(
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

fn definition(
    root: &str,
    encoding: &PositionEncoding,
    params: &TextDocumentPositionParams,
    references: &[Reference],
    files: &[SourceFile],
) -> Option<Location> {
    let (_, reference) = pointed(root, encoding, params, references, files)?;
    let target = &reference.target;
    let lines = files.iter().find(|file| file.path == target.file);
    let lines = lines.map(|file| file.content.as_str());
    Some(Location {
        uri: uri_of(root, &target.file),
        range: Range {
            start: counted(encoding, lines, &target.name.range.start),
            end: counted(encoding, lines, &target.name.range.end),
        },
    })
}

fn symbols(encoding: &PositionEncoding, content: &str, outline: &[Symbol]) -> Vec<DocumentSymbol> {
    let range = |range: &hozo_common::generated::Range| Range {
        start: counted(encoding, Some(content), &range.start),
        end: counted(encoding, Some(content), &range.end),
    };
    let symbol = |each: &Symbol| DocumentSymbol {
        name: each.name.clone(),
        kind: match each.kind {
            SymbolKind::Namespace => 3,
            SymbolKind::Exception => 5,
            SymbolKind::Bind => 7,
            SymbolKind::Field => 8,
            SymbolKind::Union | SymbolKind::Classify => 10,
            SymbolKind::Decorator => 11,
            SymbolKind::Op => 12,
            SymbolKind::State => 13,
            SymbolKind::Read => 20,
            SymbolKind::Arm | SymbolKind::Case => 22,
            SymbolKind::Model => 23,
            SymbolKind::Effect => 24,
            SymbolKind::Scalar => 26,
        },
        range: range(&each.range),
        selection_range: range(&each.selection),
        children: symbols(encoding, content, &each.children),
    };
    outline.iter().map(symbol).collect()
}

fn grouped(
    root: &str,
    encoding: &PositionEncoding,
    found: &[Found],
    files: &[SourceFile],
) -> Vec<PublishDiagnosticsParams> {
    let mut all: Vec<PublishDiagnosticsParams> = Vec::new();
    for each in found {
        let path = each.file.as_deref().unwrap_or("hozo.toml");
        let content = files.iter().find(|file| file.path == path);
        let content = content.map(|file| file.content.as_str());
        let zero = Position {
            line: 0,
            character: 0,
        };
        let range = match &each.range {
            Some(range) => Range {
                start: counted(encoding, content, &range.start),
                end: counted(encoding, content, &range.end),
            },
            None => Range {
                start: zero.clone(),
                end: zero,
            },
        };
        let diagnostic = Diagnostic {
            range,
            severity: match each.severity {
                Severity::Error => 1,
                Severity::Warning => 2,
            },
            code: each.code.clone(),
            source: "hozoc".to_string(),
            message: each.message.clone(),
        };
        let uri = uri_of(root, path);
        match all.iter_mut().find(|params| params.uri == uri) {
            Some(params) => params.diagnostics.push(diagnostic),
            None => all.push(PublishDiagnosticsParams {
                uri,
                diagnostics: vec![diagnostic],
            }),
        }
    }
    all
}
