//! カーソルの位置の名前と、それが指す宣言。

use hozo_analyzer::generated::Reference;
use hozo_common::generated::{Position as At, SourceFile};

use crate::positions::{counted, placed};
use crate::types::{Location, PositionEncoding, Range, TextDocumentPositionParams};
use crate::uris::{path_of, uri_of};

/// カーソルのあるファイルと、カーソルの位置の名前の参照。
///
/// 1. カーソルのあるファイルは、`files` のうち、`path` が、`params.textDocument.uri` を `uris::path_of` でパスにした
///    ものと同じもの。なければ、ない。
/// 2. カーソルの位置は、`params.position` を、`positions::placed` で hozoc の位置にしたもの（行は、そのファイルの中身）。
/// 3. 名前は、`references` のうち、`file` がそのファイルの `path` で、`name.range` の始まりから終わりまで（終わりも
///    含む）にカーソルの位置があるものの、最初のもの。なければ、ない。
pub(crate) fn pointed<'a>(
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
