//! 言語サーバー: LSP の形と、hozoc の形を、写し合う。

use std::rc::Rc;

use generated::{
    Changed, Closed, Definition, Diagnostic, DidChangeTextDocumentParams,
    DidCloseTextDocumentParams, DidOpenTextDocumentParams, DocumentSymbol, Exit, Incoming,
    Initialize, InitializeParams, Initialized, Location, OpenDocument, Opened, Position,
    PositionEncoding, PublishDiagnosticsParams, Range, Saved, Shutdown, Symbols,
    TextDocumentPositionParams, Unsupported, Vocabulary, VocabularyParams, VocabularyResult,
    Watched,
};
use hozo_analyzer::generated::{Reference, Symbol, SymbolKind};
use hozo_common::generated::{Diagnostic as Found, Position as At, Severity, SourceFile};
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
    String::from_utf8(bytes).ok()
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
    let absolute = if path.starts_with('/') {
        path.to_string()
    } else {
        format!("{}/{path}", root.trim_end_matches('/'))
    };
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

fn definition(
    root: &str,
    encoding: &PositionEncoding,
    params: &TextDocumentPositionParams,
    references: &[Reference],
    files: &[SourceFile],
) -> Option<Location> {
    let content = |path: &str| files.iter().find(|file| file.path == path);
    let file = content(&path_of(root, &params.text_document.uri)?)?;
    let at = placed(encoding, &file.content, &params.position);
    let key = |at: &At| (at.line, at.col);
    let under = |each: &&Reference| {
        let range = &each.name.range;
        each.file == file.path && key(&range.start) <= key(&at) && key(&at) <= key(&range.end)
    };
    let target = &references.iter().find(under)?.target;
    let lines = content(&target.file).map(|file| file.content.as_str());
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
