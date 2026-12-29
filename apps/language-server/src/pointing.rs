//! カーソルの位置の名前と、それが指す宣言。

use hozo_analyzer::generated::Reference;
use hozo_common::generated::{Position as At, SourceFile};

use hozo_ir::generated::Program;

use crate::members::member;
use crate::positions::{counted, placed};
use crate::types::{Location, PositionEncoding, Range, TextDocumentPositionParams};
use crate::uris::{path_of, uri_of};
use crate::walk::viewer;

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

/// カーソルの位置の名前が指すものの、名前の位置。表の上の行が先。見つからなければ、ない。
///
/// | カーソルの位置 | 指すもの | 位置 |
/// |---|---|---|
/// | 参照（[`pointed`]） | 参照の指す宣言 | `target.name.range`（ファイルは `target.file`） |
/// | 参照でない名前 | `members::member` のフィールドか、分類のケース | その名前の字句 |
///
/// `uri` は、ファイルを `uris::uri_of` で URI にしたもの。`range` は、位置の始まりと終わりを、`positions::counted` で LSP の
/// 位置にしたもの（行は、`files` の、そのファイルの中身）。
///
/// `root` はワークスペースのディレクトリ、`references` は名前とそれが指す宣言、`program` は宣言の IR、`files` は
/// `references` と `program` の指すファイルの中身。
pub fn definition(
    root: &str,
    encoding: &PositionEncoding,
    params: &TextDocumentPositionParams,
    references: &[Reference],
    program: &Program,
    files: &[SourceFile],
) -> Option<Location> {
    let (file, at) = cursor(root, encoding, params, files)?;
    let (path, start, end) = match pointed(file, &at, references) {
        Some(reference) => {
            let target = &reference.target;
            let range = &target.name.range;
            (target.file.clone(), range.start.clone(), range.end.clone())
        }
        None => {
            let viewer = viewer(program, &file.path, &at);
            let found = member(program, viewer, file, files, &at)?;
            (found.file, found.start, found.end)
        }
    };
    let lines = files.iter().find(|file| file.path == path);
    let lines = lines.map(|file| file.content.as_str());
    Some(Location {
        uri: uri_of(root, &path),
        range: Range {
            start: counted(encoding, lines, &start),
            end: counted(encoding, lines, &end),
        },
    })
}
