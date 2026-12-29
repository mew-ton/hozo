//! クライアントから届くメッセージと、その引数を作る。

use hozo_language_server::types::{
    ClientCapabilities, DidChangeTextDocumentParams, DidCloseTextDocumentParams,
    DidOpenTextDocumentParams, GeneralClientCapabilities, Incoming, InitializeParams, OpenDocument,
    TextDocumentContentChangeEvent, TextDocumentIdentifier, TextDocumentItem, WorkspaceFolder,
};

pub fn unsupported(id: Option<&str>) -> Incoming {
    Incoming::Unsupported {
        id: id.map(ToString::to_string),
    }
}

pub fn params(
    root: Option<&str>,
    folders: &[&str],
    encodings: Option<&[&str]>,
) -> InitializeParams {
    InitializeParams {
        root_uri: root.map(ToString::to_string),
        workspace_folders: Some(
            folders
                .iter()
                .map(|uri| WorkspaceFolder {
                    uri: uri.to_string(),
                })
                .collect(),
        ),
        capabilities: Some(ClientCapabilities {
            general: Some(GeneralClientCapabilities {
                position_encodings: encodings
                    .map(|all| all.iter().map(ToString::to_string).collect()),
            }),
        }),
    }
}

pub fn document(path: &str, content: &str) -> OpenDocument {
    OpenDocument {
        path: path.to_string(),
        content: content.to_string(),
    }
}

pub fn open(uri: &str, text: &str) -> DidOpenTextDocumentParams {
    DidOpenTextDocumentParams {
        text_document: TextDocumentItem {
            uri: uri.to_string(),
            text: text.to_string(),
        },
    }
}

pub fn change(uri: &str, texts: &[&str]) -> DidChangeTextDocumentParams {
    DidChangeTextDocumentParams {
        text_document: TextDocumentIdentifier {
            uri: uri.to_string(),
        },
        content_changes: texts
            .iter()
            .map(|text| TextDocumentContentChangeEvent {
                text: text.to_string(),
            })
            .collect(),
    }
}

pub fn close(uri: &str) -> DidCloseTextDocumentParams {
    DidCloseTextDocumentParams {
        text_document: TextDocumentIdentifier {
            uri: uri.to_string(),
        },
    }
}
