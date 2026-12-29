//! 期待する診断と、解析を走らせて比べる補助。

use super::*;

/// 診断のコード（返した順）。
pub(super) fn codes(diagnostics: &[Diagnostic]) -> Vec<&str> {
    diagnostics
        .iter()
        .map(|found| found.code.as_str())
        .collect()
}

/// 期待する診断一つ。重さは error。
#[derive(Clone, Copy)]
pub(super) struct Want {
    pub(super) code: &'static str,
    pub(super) file: &'static str,
    pub(super) at: At,
}

/// 期待する診断の位置。`needle` は、ファイルの中身に、ちょうど一度だけ現れる文字の並び。
#[derive(Clone, Copy)]
pub(super) enum At {
    /// 範囲が、`needle` と同じ
    Token(&'static str),
    /// 範囲の始まりが、`needle` の始まり。終わりは、比べない
    Start(&'static str),
    /// 範囲の始まりが、この行。列は、比べない
    Line(i64),
    /// 範囲が、この行と列から始まる、この文字数（一行の中）
    Span(i64, i64, i64),
    /// 範囲が、ファイルの終わりの、長さのない位置
    EndOfFile,
    /// 位置は、比べない
    Anywhere,
}

/// 字句 `needle` を指す診断。
pub(super) fn at(code: &'static str, needle: &'static str) -> Want {
    Want {
        code,
        file: PATH,
        at: At::Token(needle),
    }
}

/// `needle` から始まる診断。
pub(super) fn starts(code: &'static str, needle: &'static str) -> Want {
    Want {
        code,
        file: PATH,
        at: At::Start(needle),
    }
}

/// `RES_REQ4` が分ける種類ごとの宣言（15 行）を持つ名前空間 `a` の頭に、`rest`（16 行目から。名前空間を閉じる `}` まで）を続けた仕様。
pub(super) fn kinds(rest: &str) -> String {
    const HEAD: &str = concat!(
        "namespace a {\n",
        "  model M { id: string; }\n",
        "  scalar S extends string;\n",
        "  ambient scalar AS;\n",
        "  union V { Ready: M; }\n",
        "  exception E;\n",
        "  union XU { E; }\n",
        "  union EU { }\n",
        "  state sl: list<M>;\n",
        "  effect fn eff(m: M): effects sl.post;\n",
        "  union FU { eff; }\n",
        "  fn op1(m: M): M;\n",
        "  read fn rd(): M[] reads sl;\n",
        "  classify CV of M { A; B; }\n",
        "  decorator fn deco();\n",
    );
    format!("{HEAD}{rest}")
}

/// 行 `line` から始まる診断。
pub(super) fn on_line(code: &'static str, line: i64) -> Want {
    Want {
        code,
        file: PATH,
        at: At::Line(line),
    }
}

/// 行 `line`、列 `col` から、`len` 文字を指す診断。`len` が 0 なら、長さのない位置。
pub(super) fn spans(code: &'static str, line: i64, col: i64, len: i64) -> Want {
    Want {
        code,
        file: PATH,
        at: At::Span(line, col, len),
    }
}

/// 診断 `want` のファイルを、`file` にする。
pub(super) fn in_file(want: Want, file: &'static str) -> Want {
    Want { file, ..want }
}

/// ファイルの終わりを指す診断。
pub(super) fn at_end(code: &'static str) -> Want {
    Want {
        code,
        file: PATH,
        at: At::EndOfFile,
    }
}

/// 位置を比べない診断。
pub(super) fn anywhere(code: &'static str) -> Want {
    Want {
        code,
        file: PATH,
        at: At::Anywhere,
    }
}

/// `content` の中の、ちょうど一度だけ現れる `needle` の範囲。
pub(super) fn range_of(content: &str, needle: &str) -> Range {
    let mut found = content.match_indices(needle);
    let (offset, _) = found
        .next()
        .unwrap_or_else(|| panic!("{needle:?} is not in {content:?}"));
    assert!(
        found.next().is_none(),
        "{needle:?} is in {content:?} more than once"
    );
    let start = position_at(content, offset);
    let end = position_at(content, offset + needle.len());
    Range { start, end }
}

/// バイトのオフセット `offset` の位置: 1 始まりの行と、コードポイントで数えた 1 始まりの列。
pub(super) fn position_at(content: &str, offset: usize) -> Position {
    let before = &content[..offset];
    let line_start = before.rfind('\n').map_or(0, |newline| newline + 1);
    Position {
        line: i64::try_from(before.matches('\n').count()).unwrap() + 1,
        col: i64::try_from(before[line_start..].chars().count()).unwrap() + 1,
    }
}

/// 診断を、ファイル、位置、コードの順に並べる。位置のない診断は、そのファイルの先頭。
pub(super) fn sorted(mut diagnostics: Vec<Diagnostic>) -> Vec<Diagnostic> {
    diagnostics.sort_by_key(|d| {
        (
            d.file.clone(),
            d.range
                .as_ref()
                .map(|range| (range.start.line, range.start.col)),
            d.code.clone(),
        )
    });
    diagnostics
}

/// 返った診断 `got` が、`wants`（位置の順）と、一つずつ合うことを確かめる。
pub(super) fn assert_matches(content: &str, got: Vec<Diagnostic>, wants: &[Want]) {
    let got = sorted(got);
    assert_eq!(
        got.len(),
        wants.len(),
        "content: {content:?}\ndiagnostics: {got:#?}"
    );
    for (d, want) in got.iter().zip(wants) {
        let context = format!("content: {content:?}\ndiagnostic: {d:#?}");
        assert_eq!(d.severity, Severity::Error, "{context}");
        assert_eq!(d.code, want.code, "{context}");
        assert_eq!(d.file.as_deref(), Some(want.file), "{context}");
        let range = d
            .range
            .as_ref()
            .unwrap_or_else(|| panic!("the diagnostic has no range\n{context}"));
        match want.at {
            At::Token(needle) => assert_eq!(*range, range_of(content, needle), "{context}"),
            At::Start(needle) => {
                assert_eq!(range.start, range_of(content, needle).start, "{context}");
            }
            At::Line(line) => assert_eq!(range.start.line, line, "{context}"),
            At::Span(line, col, len) => {
                let want = Range {
                    start: Position { line, col },
                    end: Position {
                        line,
                        col: col + len,
                    },
                };
                assert_eq!(*range, want, "{context}");
            }
            At::EndOfFile => {
                let end = position_at(content, content.len());
                assert_eq!((&range.start, &range.end), (&end, &end), "{context}");
            }
            At::Anywhere => {}
        }
    }
}

/// ファイル一つ `content` を解析した診断が、`wants`（位置の順）であることを確かめる。
pub(super) fn assert_diagnostics(content: &str, wants: &[Want]) {
    assert_matches(content, parse_files(&[(PATH, content)]), wants);
}

/// ファイルの並び `files`（パスと中身）を、一度に解析した診断が、`wants`（ファイル、位置、コードの順）であることを確かめる。
/// `wants` の位置は、行と列で書く（`spans`、`on_line`、`anywhere`）。
pub(super) fn assert_files(files: &[(&str, &str)], wants: &[Want]) {
    assert_matches("", parse_files(files), wants);
}
