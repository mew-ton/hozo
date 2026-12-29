//! 受け取ったメッセージの読み方と、始まりの取り決め。

use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::types::{
    Incoming, InitializeParams, InitializeResult, PositionEncoding, SaveOptions,
    ServerCapabilities, TextDocumentSyncOptions,
};
use crate::uris::file_path;

/// JSON-RPC のメッセージ一つの本文を読む。表の上の行が、先。
///
/// | 本文 | 結果 |
/// |---|---|
/// | JSON のオブジェクトでないか、`method` が文字列でない | `id` のない `Unsupported` |
/// | `method` が下の表にあり、`params` がその形に読める | 下の表のもの |
/// | ほか | `Unsupported`。`id` は、本文が `id` を持てば、それ |
///
/// | `method` | 結果 | `params` の形 |
/// |---|---|---|
/// | `initialize` | `Initialize` | `InitializeParams` |
/// | `initialized` | `Initialized` | 読まない |
/// | `shutdown` | `Shutdown` | 読まない |
/// | `exit` | `Exit` | 読まない |
/// | `textDocument/didOpen` | `Opened` | `DidOpenTextDocumentParams` |
/// | `textDocument/didChange` | `Changed` | `DidChangeTextDocumentParams` |
/// | `textDocument/didClose` | `Closed` | `DidCloseTextDocumentParams` |
/// | `textDocument/didSave` | `Saved` | 読まない |
/// | `workspace/didChangeWatchedFiles` | `Watched` | 読まない |
/// | `textDocument/documentSymbol` | `Symbols` | `DocumentSymbolParams` |
/// | `textDocument/definition` | `Definition` | `TextDocumentPositionParams` |
/// | `textDocument/hover` | `Hover` | `TextDocumentPositionParams` |
/// | `hozo/vocabulary` | `Vocabulary` | `VocabularyParams` |
///
/// - `id` は、本文の `id` の JSON の字句（数なら `7`、文字列なら `"a"`）。`null` は、ないのと同じ。`id` を持つ結果は、
///   `id` がなければ `Unsupported`。
/// - 形に読めるのは、型の項目が、その型で読めるとき。型にない項目は、読まない。
pub fn received(body: &str) -> Incoming {
    let unsupported = |id: Option<String>| Incoming::Unsupported { id };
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
    let params = message.get("params").cloned().unwrap_or(Value::Null);
    read(method, id.clone(), params).unwrap_or(unsupported(id))
}

/// 表にある `method` のメッセージ。表にないか、形に読めなければ、ない。
fn read(method: &str, id: Option<String>, params: Value) -> Option<Incoming> {
    fn of<T: DeserializeOwned>(params: Value) -> Option<T> {
        serde_json::from_value(params).ok()
    }
    Some(match method {
        "initialize" => Incoming::Initialize {
            id: id?,
            params: of(params)?,
        },
        "initialized" => Incoming::Initialized,
        "shutdown" => Incoming::Shutdown { id: id? },
        "exit" => Incoming::Exit,
        "textDocument/didOpen" => Incoming::Opened {
            params: of(params)?,
        },
        "textDocument/didChange" => Incoming::Changed {
            params: of(params)?,
        },
        "textDocument/didClose" => Incoming::Closed {
            params: of(params)?,
        },
        "textDocument/didSave" => Incoming::Saved,
        "workspace/didChangeWatchedFiles" => Incoming::Watched,
        "textDocument/documentSymbol" => Incoming::Symbols {
            id: id?,
            params: of(params)?,
        },
        "textDocument/definition" => Incoming::Definition {
            id: id?,
            params: of(params)?,
        },
        "textDocument/hover" => Incoming::Hover {
            id: id?,
            params: of(params)?,
        },
        "hozo/vocabulary" => Incoming::Vocabulary {
            id: id?,
            params: of(params)?,
        },
        _ => return None,
    })
}

/// 位置の数え方: `capabilities.general.positionEncodings` に `utf-8` があれば `Utf8`。なければ `Utf16`。
pub fn encoding(params: &InitializeParams) -> PositionEncoding {
    let general = params
        .capabilities
        .as_ref()
        .and_then(|c| c.general.as_ref());
    let offered = general.and_then(|g| g.position_encodings.as_ref());
    if offered.is_some_and(|all| all.iter().any(|each| each == "utf-8")) {
        PositionEncoding::Utf8
    } else {
        PositionEncoding::Utf16
    }
}

/// ワークスペースのディレクトリ: `rootUri` を持てば、それをパスにしたもの。持たなければ、`workspaceFolders` の先頭の
/// `uri` を、同じにしたもの。どちらも持たなければ、ない。パスにするのは、`uris::file_path`。
pub fn root_of(params: &InitializeParams) -> Option<String> {
    let folders = params.workspace_folders.as_ref();
    let first = || {
        folders
            .and_then(|all| all.first())
            .map(|folder| &folder.uri)
    };
    params
        .root_uri
        .as_ref()
        .or_else(first)
        .and_then(|uri| file_path(uri))
}

/// `initialize` の結果: 位置の数え方は `encoding`。文書は全文で同期し、保存の通知に中身を載せない。宣言の木、定義、
/// ホバーに答える。
pub fn capabilities(encoding: &PositionEncoding) -> InitializeResult {
    InitializeResult {
        capabilities: ServerCapabilities {
            position_encoding: encoding.clone(),
            text_document_sync: TextDocumentSyncOptions {
                open_close: true,
                change: 1,
                save: SaveOptions {
                    include_text: false,
                },
            },
            document_symbol_provider: true,
            definition_provider: true,
            hover_provider: true,
        },
    }
}
