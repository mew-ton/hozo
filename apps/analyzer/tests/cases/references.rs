//! 宣言を指した名前と、アウトラインを比べる補助。

use super::*;

pub(super) fn parse_files(files: &[(&str, &str)]) -> Vec<Diagnostic> {
    let files: Vec<SourceFile> = files
        .iter()
        .map(|(path, content)| SourceFile {
            path: (*path).to_string(),
            content: (*content).to_string(),
        })
        .collect();
    match hozo_analyzer::ops().parse(&files, &vec![]) {
        Ok(diagnostics) => diagnostics,
        Err(err) => panic!("want no error, got {err}"),
    }
}

/// パスと中身の組の並びを、ファイルの並びにする。
pub(super) fn source_files(files: &[(&str, &str)]) -> Vec<SourceFile> {
    files
        .iter()
        .map(|(path, content)| SourceFile {
            path: (*path).to_string(),
            content: (*content).to_string(),
        })
        .collect()
}

/// 参照一つ: 書いた名前（ファイル、文字、行、列）と、指す宣言（ファイル、名前空間、名前、名前の行、列）。
pub(super) fn reference(
    name: (&str, &str, i64, i64),
    target: (&str, &str, &str, i64, i64),
) -> Reference {
    Reference {
        file: name.0.to_string(),
        name: token_at(name.1, name.2, name.3),
        target: Declared {
            file: target.0.to_string(),
            namespace: target.1.to_string(),
            name: token_at(target.2, target.3, target.4),
        },
        local: false,
    }
}

pub(super) fn local(reference: Reference) -> Reference {
    Reference {
        local: true,
        ..reference
    }
}

/// 文字 `text` の字句。位置は、行 `line` の、列 `col` から。
pub(super) fn token_at(text: &str, line: i64, col: i64) -> Token {
    Token {
        text: text.to_string(),
        range: Range {
            start: Position { line, col },
            end: Position {
                line,
                col: col + i64::try_from(text.chars().count()).unwrap(),
            },
        },
    }
}

/// 仕様のファイル `files` と、語彙のファイル `vocabulary` から、op `references` が返すものが、`want`（返した順のまま）で
/// あることを確かめる。
pub(super) fn assert_references(
    files: &[(&str, &str)],
    vocabulary: &[(&str, &str)],
    want: &[Reference],
) {
    let got = match hozo_analyzer::ops().references(&source_files(files), &source_files(vocabulary))
    {
        Ok(references) => references,
        Err(err) => panic!("want the references, got {err}"),
    };
    assert_eq!(got, want, "files: {files:?}, vocabulary: {vocabulary:?}");
}

/// op `references` が返した参照のうち、名前が、行 `from` から後ろか、語彙のファイルにあるもの（`行:列 名前 -> 名前空間を付けた宣言@行:列`。
/// 語彙のファイルの名前は、頭に `hozo:`）。
pub(super) fn body_references(
    files: &[(&str, &str)],
    vocabulary: &[(&str, &str)],
    from: i64,
) -> Vec<String> {
    let got = match hozo_analyzer::ops().references(&source_files(files), &source_files(vocabulary))
    {
        Ok(references) => references,
        Err(err) => panic!("want the references, got {err}"),
    };
    let own = |found: &&Reference| found.file == PATH;
    let shown = got
        .iter()
        .filter(|found| !found.local)
        .filter(|found| !own(found) || found.name.range.start.line >= from);
    shown
        .map(|found| {
            let prefix = if own(&found) { "" } else { "hozo:" };
            let space = match found.target.namespace.as_str() {
                "" => String::new(),
                space => format!("{space}."),
            };
            let (at, to) = (&found.name.range.start, &found.target.name.range.start);
            format!(
                "{prefix}{}:{} {} -> {space}{}@{}:{}",
                at.line, at.col, found.name.text, found.target.name.text, to.line, to.col
            )
        })
        .collect()
}

/// op `references` が、`source` から返した参照のうち、`local` が真のもの（`行:列 名前 -> 宣言した名前@行:列`）。指す先の
/// ファイルと名前空間が、書いた所のものであることも、確かめる。
pub(super) fn local_references(source: &str) -> Vec<String> {
    let got = match hozo_analyzer::ops().references(&source_files(&[(PATH, source)]), &Vec::new()) {
        Ok(references) => references,
        Err(err) => panic!("want the references, got {err}"),
    };
    let locals = got.iter().filter(|found| found.local);
    locals
        .map(|found| {
            assert_eq!(
                (found.target.file.as_str(), found.target.namespace.as_str()),
                (PATH, "")
            );
            let (at, to) = (&found.name.range.start, &found.target.name.range.start);
            format!(
                "{}:{} {} -> {}@{}:{}",
                at.line, at.col, found.name.text, found.target.name.text, to.line, to.col
            )
        })
        .collect()
}

/// 仕様のファイル `files` と、語彙のファイル `vocabulary` を、一度に解析した診断。op `parse` が返した順のまま。
pub(super) fn parse_with(files: &[(&str, &str)], vocabulary: &[(&str, &str)]) -> Vec<Diagnostic> {
    match hozo_analyzer::ops().parse(&source_files(files), &source_files(vocabulary)) {
        Ok(diagnostics) => diagnostics,
        Err(err) => panic!("want no error, got {err}"),
    }
}

/// 仕様のファイル `files` と、語彙のファイル `vocabulary` を、一度に解析した診断が、`wants`（ファイル、位置、コードの順。
/// 語彙のファイル `hozo:…` は、`spec/…` より前）であることを確かめる。`wants` の位置は、行と列で書く。
pub(super) fn assert_with(files: &[(&str, &str)], vocabulary: &[(&str, &str)], wants: &[Want]) {
    assert_matches("", parse_with(files, vocabulary), wants);
}

/// op `outline` が、`source` から返す木が、`want`（`種類 名前 <selection の文字> range の文字`。子は、字下げ二つ）であることを確かめる。
pub(super) fn assert_outline(source: &str, want: &[&str]) {
    fn text<'a>(source: &'a str, range: &Range) -> &'a str {
        let offset = |at: &Position| {
            let line = source
                .split_inclusive('\n')
                .take(usize::try_from(at.line).unwrap() - 1);
            let start: usize = line.map(str::len).sum();
            let column = source[start..]
                .char_indices()
                .nth(usize::try_from(at.col).unwrap() - 1);
            start + column.map_or(source.len() - start, |(at, _)| at)
        };
        &source[offset(&range.start)..offset(&range.end)]
    }
    fn lines(source: &str, symbols: &[Symbol], depth: usize, out: &mut Vec<String>) {
        for symbol in symbols {
            let kind = hozo_runtime::json::to_string(&symbol.kind).unwrap();
            out.push(format!(
                "{}{} {} <{}> {}",
                "  ".repeat(depth),
                kind.trim_matches('"'),
                symbol.name,
                text(source, &symbol.selection),
                text(source, &symbol.range)
            ));
            lines(source, &symbol.children, depth + 1, out);
        }
    }
    let file = SourceFile {
        path: PATH.to_string(),
        content: source.to_string(),
    };
    let mut got = Vec::new();
    lines(
        source,
        &hozo_analyzer::ops().outline(&file).unwrap(),
        0,
        &mut got,
    );
    assert_eq!(got, want, "source: {source:?}");
}
