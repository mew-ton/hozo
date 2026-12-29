//! カーソルの位置の名前と、それが指す宣言。

use hozo_analyzer::generated::Reference;
use hozo_common::generated::{Position as At, SourceFile};

use crate::positions::{counted, placed};
use crate::types::{Location, PositionEncoding, Range, TextDocumentPositionParams};
use crate::uris::{path_of, uri_of};

/// カーソルのあるファイルと、カーソルの位置。ファイルは、`files` のうち、`path` が、`params.textDocument.uri` を
/// `uris::path_of` でパスにしたものと同じもの。なければ、ない。位置は、`params.position` を、`positions::placed` で
/// hozoc の位置にしたもの（行は、そのファイルの中身）。
pub(crate) fn cursor<'a>(
    root: &str,
    encoding: &PositionEncoding,
    params: &TextDocumentPositionParams,
    files: &'a [SourceFile],
) -> Option<(&'a SourceFile, At)> {
    let path = path_of(root, &params.text_document.uri)?;
    let file = files.iter().find(|file| file.path == path)?;
    Some((file, placed(encoding, &file.content, &params.position)))
}

/// カーソル（[`cursor`]）の位置の名前の参照: `references` のうち、`file` がそのファイルの `path` で、`name.range` の
/// 始まりから終わりまで（終わりも含む）にカーソルの位置があるものの、最初のもの。なければ、ない。
pub(crate) fn pointed<'a>(
    file: &SourceFile,
    at: &At,
    references: &'a [Reference],
) -> Option<&'a Reference> {
    let key = |at: &At| (at.line, at.col);
    let under = |each: &&Reference| {
        let range = &each.name.range;
        each.file == file.path && key(&range.start) <= key(at) && key(at) <= key(&range.end)
    };
    references.iter().find(under)
}

/// カーソルの位置の名前（[`pointed`]）が指す宣言の、名前の位置。`uri` は、`target.file` を `uris::uri_of` で URI に
/// したもの。`range` は、`target.name.range` の始まりと終わりを、`positions::counted` で LSP の位置にしたもの（行は、
/// `files` の、`path` が `target.file` のファイルの中身）。
///
/// `root` はワークスペースのディレクトリ、`references` は名前とそれが指す宣言、`files` は `references` の指すファイルの中身。
pub fn definition(
    root: &str,
    encoding: &PositionEncoding,
    params: &TextDocumentPositionParams,
    references: &[Reference],
    files: &[SourceFile],
) -> Option<Location> {
    let (file, at) = cursor(root, encoding, params, files)?;
    let reference = pointed(file, &at, references)?;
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
