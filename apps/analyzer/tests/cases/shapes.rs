//! 木、範囲、位置を比べる補助。

use super::*;

/// 状態の宣言一つの、一行の `source`（`state s: 型;`）から、op `trees` が返す、状態の型。`range` は、[`no_range`] に替える
/// （`range` は、`Requirement.ANALYZER_REQ8` のケースで比べる）。
pub(super) fn type_of(source: &str) -> TypeExpr {
    let file = SourceFile {
        path: PATH.to_string(),
        content: source.to_string(),
    };
    let trees = match hozo_analyzer::ops().trees(&file) {
        Ok(trees) => trees,
        Err(err) => panic!("{source}: want the trees, got {err}"),
    };
    match trees.as_slice() {
        [Tree::State(decl)] => unranged(&decl.type_),
        _ => panic!("{source}: want one state, got {trees:?}"),
    }
}

/// 一行の `source` の中の、`nth` 番目（0 始まり）の `text` の字句。
pub(super) fn token(source: &str, text: &str, nth: usize) -> Token {
    let (offset, _) = source
        .match_indices(text)
        .nth(nth)
        .unwrap_or_else(|| panic!("{text:?} is not in {source:?} {} times", nth + 1));
    Token {
        text: text.to_string(),
        range: Range {
            start: position_at(source, offset),
            end: position_at(source, offset + text.len()),
        },
    }
}

/// 型の式: 頭 `prefix`、後ろの印 `suffixes`、絞り込みのケース `cases`。
pub(super) fn type_expr(prefix: TypePrefix, suffixes: Vec<Token>, cases: Vec<Token>) -> TypeExpr {
    TypeExpr {
        prefix,
        suffixes,
        cases,
        range: no_range(),
    }
}

/// 後ろの印も、絞り込みもない、型の式。
pub(super) fn plain(prefix: TypePrefix) -> TypeExpr {
    type_expr(prefix, vec![], vec![])
}

/// 型の式の頭: 形の語 `shape` と、中の型 `inner`。
pub(super) fn shaped(shape: Token, inner: TypeExpr) -> TypePrefix {
    TypePrefix::Shaped(Box::new(ShapedType { shape, inner }))
}

/// op `trees` が、`source` から返す木が、`want`（木ごとの一行。書き方は `common`）で、木の字句が、どれも、`source` の、その
/// 位置にあることを確かめる。
pub(super) fn assert_trees(source: &str, want: &[&str]) {
    let file = SourceFile {
        path: PATH.to_string(),
        content: source.to_string(),
    };
    let trees = match hozo_analyzer::ops().trees(&file) {
        Ok(trees) => trees,
        Err(err) => panic!("{source}: want the trees, got {err}"),
    };
    let lines: Vec<_> = trees.iter().map(|tree| shown(|s| s.tree(tree))).collect();
    let texts: Vec<&str> = lines.iter().map(|line| line.text.as_str()).collect();
    assert_eq!(texts, want, "source: {source:?}");
    for line in &lines {
        line.assert_in(source);
    }
}

/// `cases`（ケースの名前、ソース、期待する木）を、ケースにして走らせる。
pub(super) fn tree_cases(t: &mut Suite, cases: &[(&str, &str, &[&str])]) {
    for (name, source, want) in cases {
        t.case(name, || assert_trees(source, want));
    }
}

/// op `trees` が、`source` から返す木の `range` が、木を書いた順に、`want`（`種類: ソースの、その範囲の文字`。種類は `common`）で
/// あることを確かめる。
pub(super) fn assert_ranges(source: &str, want: &[&str]) {
    for range in want {
        let text = range.split_once(": ").map_or("", |(_, text)| text);
        assert!(source.contains(text), "{range:?} is not in {source:?}");
    }
    let file = SourceFile {
        path: PATH.to_string(),
        content: source.to_string(),
    };
    let trees = match hozo_analyzer::ops().trees(&file) {
        Ok(trees) => trees,
        Err(err) => panic!("{source}: want the trees, got {err}"),
    };
    let got: Vec<String> = trees
        .iter()
        .flat_map(|tree| shown(|s| s.tree(tree)).ranges(source))
        .collect();
    assert_eq!(got, want, "source: {source:?}");
}

/// op `trees` が、`source` から返す宣言の木の `range` が、木を書いた順に、`want`（`種類: ソースの、その範囲の文字`。種類は
/// `common`）であることを確かめる。
pub(super) fn assert_spans(source: &str, want: &[&str]) {
    for span in want {
        let text = span.split_once(": ").map_or("", |(_, text)| text);
        assert!(source.contains(text), "{span:?} is not in {source:?}");
    }
    let file = SourceFile {
        path: PATH.to_string(),
        content: source.to_string(),
    };
    let trees = match hozo_analyzer::ops().trees(&file) {
        Ok(trees) => trees,
        Err(err) => panic!("{source}: want the trees, got {err}"),
    };
    let got: Vec<String> = trees
        .iter()
        .flat_map(|tree| shown(|s| s.tree(tree)).spans(source))
        .collect();
    assert_eq!(got, want, "source: {source:?}");
}

/// `cases`（ケースの名前、ソース、期待する宣言の木の `range`）を、ケース「範囲: 名前」にして走らせる。
pub(super) fn span_cases(t: &mut Suite, cases: &[(&str, &str, &[&str])]) {
    for (name, source, want) in cases {
        t.case(&format!("範囲: {name}"), || assert_spans(source, want));
    }
}
