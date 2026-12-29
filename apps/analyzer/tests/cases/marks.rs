//! ソースに書いた印と、診断の位置を読む補助。

use super::*;

/// コード `code` の診断の、始まりの行。
pub(super) fn lines_of(content: &str, code: &str) -> Vec<i64> {
    parse_with(&[(PATH, content)], &[])
        .iter()
        .filter(|d| d.code == code)
        .map(|d| d.range.as_ref().expect("a range").start.line)
        .collect()
}

/// 仕様 `content` の診断の、コードと、範囲の文字の並び（一行の中）を、位置の順に。
pub(super) fn marked(content: &str) -> Vec<(String, String)> {
    let found = parse_with(&[(PATH, content)], &[]);
    let texts = found.iter().map(|d| {
        let range = d.range.as_ref().expect("a range");
        assert_eq!(range.start.line, range.end.line);
        let line = content
            .lines()
            .nth(range.start.line as usize - 1)
            .expect("a line");
        let text = line.chars().skip(range.start.col as usize - 1);
        let text = text.take((range.end.col - range.start.col) as usize);
        (d.code.clone(), text.collect())
    });
    texts.collect()
}

/// `marked` のうち、コードが `BIND_REQ1`、`BIND_REQ2`、`BIND_REQ5` のもの。
pub(super) fn bind_marks(content: &str) -> Vec<(String, String)> {
    let codes = ["BIND_REQ1", "BIND_REQ2", "BIND_REQ5"];
    let found = marked(content).into_iter();
    found
        .filter(|(code, _)| codes.contains(&code.as_str()))
        .collect()
}

/// コード `code` の診断の、始まりの行と、列の幅。
pub(super) fn lined(content: &str, code: &str) -> Vec<(i64, i64)> {
    let found = parse_with(&[(PATH, content)], &[]).into_iter();
    found
        .filter(|d| d.code == code)
        .map(|d| {
            let range = d.range.expect("a range");
            assert_eq!(range.start.line, range.end.line);
            (range.start.line, range.end.col - range.start.col)
        })
        .collect()
}

/// `marked` のうち、コード `code` のもの。
pub(super) fn coded_marks(content: &str, code: &str) -> Vec<(String, String)> {
    let found = marked(content).into_iter();
    found.filter(|(found, _)| found == code).collect()
}

pub(super) fn marks(wants: &[(&str, &str)]) -> Vec<(String, String)> {
    let owned = wants
        .iter()
        .map(|(code, text)| (code.to_string(), text.to_string()));
    owned.collect()
}

/// 型の組に使う宣言。
pub(super) const SETS: &str = "model M { id: string; } model N { id: string; } model Sub extends M { } scalar Email extends string; scalar Work extends Email; ambient scalar Element; ambient scalar Button extends Element; union Page { Ready: M; Missing: N; } union Word { Any: string; Fixed: \"x\"; } union Outer { In: Page; Other: N; } union Sev { E: \"error\"; W: \"warning\"; } union Mixed { Count: int; Items: string[]; } union Holed { A: Nope; B: N; } scalar Lost extends Nope; scalar Ring extends Loop; scalar Loop extends Ring; classify K of M { A; B; } classify L of M { A; X; } classify T of string { P; Q; } union Tagged { Hot: M on K.A | K.B; Plain: N; }";

/// 組 `(S, T)` ごとに、`classify … of S { A: S as T; }` を書き、コード `code` の診断になった組の番号を返す。
pub(super) fn judged(pairs: &[(&str, &str)], code: &str) -> Vec<usize> {
    let mut content = format!("namespace a {{\n{SETS}\n");
    for (at, (whole, part)) in pairs.iter().enumerate() {
        content.push_str(&format!(
            "classify C{at} of {whole} {{ A: {whole} as {part}; }}\n"
        ));
    }
    content.push_str("}\n");
    lines_of(&content, code)
        .into_iter()
        .map(|line| (line - 3) as usize)
        .collect()
}

/// 分類の宣言 `classifies` を、決まった宣言の後ろに書いた仕様。
pub(super) fn classified(classifies: &str) -> String {
    format!(
        "namespace a {{\n  model M {{ id: string; }}\n  model N {{ id: string; }}\n  model O {{ id: string; }}\n  union Page {{ Ready: M; Missing: N; Broken: O; }}\n  state carts: list<M>;\n  state token: nullable<string>;\n  state other: nullable<string>;\n  state p: single<Page>;\n  state q: single<Page>;\n  fn find(): M?;\n  fn quiet();\n  fn gone(): never throws Failed;\n  read fn peek(): string? reads token;\n  exception Failed;\n  exception Broken;\n  exception Lost;\n  union Transport {{ Broken; Lost; }}\n  {classifies}\n}}\nnamespace b {{ fn lookup(): a.M; state far: single<string>; }}\n"
    )
}
