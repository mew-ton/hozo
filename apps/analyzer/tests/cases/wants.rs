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

/// 本体が `inner` の op `f` の、一行のソース。
pub(super) fn op_source(inner: &str) -> String {
    format!("fn f() {{ {inner} }}\n")
}

/// `cases`（ケースの名前、op `f` の本体の中身、期待する本体の木）を、ケースにして走らせる。
pub(super) fn body_cases(t: &mut Suite, cases: &[(&str, &str, &str)]) {
    for (name, inner, want) in cases {
        t.case(name, || {
            assert_trees(&op_source(inner), &[&format!("Op: f() {want}")]);
        });
    }
}

/// 一行の `source` の中の、`nth` 番目（0 から）の `needle` を指す、コード `code` の診断。
pub(super) fn at_nth(code: &'static str, source: &str, needle: &str, nth: usize) -> Want {
    let (offset, _) = source
        .match_indices(needle)
        .nth(nth)
        .unwrap_or_else(|| panic!("{source:?} has no {needle:?} #{nth}"));
    let col = source[..offset].chars().count() + 1;
    spans(
        code,
        1,
        i64::try_from(col).unwrap(),
        i64::try_from(needle.chars().count()).unwrap(),
    )
}

/// 診断のケース一つ: ケースの名前、op `f` の本体の中身、SYN_REQ3 の診断が指す字句、RES_REQ1 の診断が指す名前。字句と
/// 名前は、それが、ソースの中で何番目か（0 から）を添える。
pub(super) type FaultCase<'a> = (
    &'a str,
    &'a str,
    &'a [(&'a str, usize)],
    &'a [(&'a str, usize)],
);

/// `cases` を、ケースにして走らせる。期待する診断は、二つの並びを合わせて、位置、コードの順。
pub(super) fn fault_cases(t: &mut Suite, cases: &[FaultCase]) {
    for (name, inner, faults, missing) in cases {
        t.case(name, || {
            let source = op_source(inner);
            let mut wants: Vec<Want> = faults
                .iter()
                .map(|(needle, nth)| at_nth(SYN, &source, needle, *nth))
                .chain(
                    missing
                        .iter()
                        .map(|(needle, nth)| at_nth(MISSING, &source, needle, *nth)),
                )
                .collect();
            wants.sort_by_key(|want| match want.at {
                At::Span(_, col, _) => (col, want.code),
                _ => unreachable!("at_nth は、At::Span を返す"),
            });
            assert_diagnostics(&source, &wants);
        });
    }
}

/// どの種類の宣言も、`plugins/language/spec/grammar.hozo` の生成規則のとおりに書いたファイル。
pub(super) const WELL_FORMED: &str = r#"/** 注文の名前空間 */
namespace shop.orders {
  /** 注文 */
  @db.table("orders")
  export model Order extends Base {
    /** 番号 */
    id: string;
    @db.key override created;
    override hash: never;
    note: string?;
    tags: list<string>[];
    state: "open";
  }
  model Attrs { [name: string]: string[]; }
  export scalar Email extends string;
  union Result {
    /** 用意できた */
    Ready: { count: int; };
    Failed: Broken;
    shop.Offline;
  }
  state orders: list<Order>;
  ambient label: string;
  export ambient scalar Element;
  ambient scalar Anchor extends Element;
  export exception Broken(reason: string);
  exception Gone;
  read fn all(): Order[] reads orders;
  effect fn add(order: Order): effects orders.post;
  classify Size of Order { Small; Large; }
  @repeatable export decorator mark(name: string) for model, state;
  fn find(id: string): Order?;
  fn ping();
  export fn place(order: Order): Order throws Broken, Gone reads all effects add {
    val size = find(order.id);
    match (order by Size) {
      Small => add(order);
      else => throw Gone;
    };
    return order;
  }
  namespace inner {
    fn leaf();
  }
  bind orders to store.*;
}
fn global();
"#;

/// 名前 `name` の宣言の `uses`: 使う宣言の FQN、名前空間、プロジェクト。
pub(super) fn uses_of(program: &Program, name: &str) -> Vec<(String, String, Option<i64>)> {
    let decls = program.namespaces.iter().flat_map(|space| &space.decls);
    let uses = decls
        .filter_map(|decl| match decl {
            Decl::Model(d) => Some((&d.name, &d.uses)),
            Decl::Scalar(d) => Some((&d.name, &d.uses)),
            Decl::Union(d) => Some((&d.name, &d.uses)),
            Decl::State(d) => Some((&d.name, &d.uses)),
            Decl::Exception(d) => Some((&d.name, &d.uses)),
            Decl::Effect(d) => Some((&d.name, &d.uses)),
            Decl::Read(d) => Some((&d.name, &d.uses)),
            Decl::Classify(d) => Some((&d.name, &d.uses)),
            Decl::Op(d) => Some((&d.name, &d.uses)),
            Decl::Decorator(_) | Decl::Ambient(_) => None,
        })
        .find(|(found, _)| *found == name)
        .unwrap_or_else(|| panic!("no declaration {name}"))
        .1;
    uses.iter()
        .map(|used| (used.decl.clone(), used.namespace.clone(), used.project))
        .collect()
}

/// 読む側の宣言の `uses` の期待: 使う宣言の FQN と、名前空間。
pub(super) fn used(pairs: &[(&str, &str)]) -> Vec<(String, String, Option<i64>)> {
    pairs
        .iter()
        .map(|(decl, namespace)| (decl.to_string(), namespace.to_string(), None))
        .collect()
}
