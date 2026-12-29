//! 開いている文書の並び。
//!
//! 文書の `path` は、URI を `uris::path_of` でパスにしたもの。パスにならない URI の通知は、並びを変えない。

use hozo_common::generated::SourceFile;

use crate::types::{
    DidChangeTextDocumentParams, DidCloseTextDocumentParams, DidOpenTextDocumentParams,
    OpenDocument, VocabularyParams, VocabularyResult,
};
use crate::uris::path_of;

/// 同じ `path` の文書があれば、その `content` を `textDocument.text` に替える。なければ、後ろに足す。
pub fn opened(
    documents: &[OpenDocument],
    root: &str,
    params: &DidOpenTextDocumentParams,
) -> Vec<OpenDocument> {
    let text = Some(&params.text_document.text);
    updated(documents, root, &params.text_document.uri, text)
}

/// `contentChanges` が空なら、変えない。空でなければ、最後の要素の `text` で、[`opened`] と同じ。
pub fn changed(
    documents: &[OpenDocument],
    root: &str,
    params: &DidChangeTextDocumentParams,
) -> Vec<OpenDocument> {
    let text = params.content_changes.last().map(|change| &change.text);
    updated(documents, root, &params.text_document.uri, text)
}

/// 同じ `path` の文書を除く。
pub fn closed(
    documents: &[OpenDocument],
    root: &str,
    params: &DidCloseTextDocumentParams,
) -> Vec<OpenDocument> {
    let path = path_of(root, &params.text_document.uri);
    let kept = documents
        .iter()
        .filter(|each| Some(&each.path) != path.as_ref());
    kept.cloned().collect()
}

/// `path` が、`uri` をパスにしたものと同じ文書。パスにならない URI と、開いていない文書は、ない。
pub fn open_at(documents: &[OpenDocument], root: &str, uri: &str) -> Option<OpenDocument> {
    let path = path_of(root, uri)?;
    documents.iter().find(|each| each.path == path).cloned()
}

/// 語彙のファイルの中身: `files` のうち、`path` が `params.uri` と同じものの `content`。なければ、ない。語彙のファイルの
/// URI は、そのパス（`hozo:` で始まる）と同じ。
pub fn vocabulary(params: &VocabularyParams, files: &[SourceFile]) -> Option<VocabularyResult> {
    let found = files.iter().find(|file| file.path == params.uri)?;
    Some(VocabularyResult {
        content: found.content.clone(),
    })
}

/// URI `uri` の文書の中身を、`text` にした並び。パスにならない URI と、`text` がないときは、変えない。
fn updated(
    documents: &[OpenDocument],
    root: &str,
    uri: &str,
    text: Option<&String>,
) -> Vec<OpenDocument> {
    let mut all = documents.to_vec();
    if let (Some(path), Some(text)) = (path_of(root, uri), text) {
        let content = text.clone();
        match all.iter_mut().find(|each| each.path == path) {
            Some(same) => same.content = content,
            None => all.push(OpenDocument { path, content }),
        }
    }
    all
}
