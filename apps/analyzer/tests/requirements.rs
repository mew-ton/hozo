//! IR 生成のツールの、要求ごとのテスト（`spec/analyzer.hozo` の `hozo.analyzer.Requirement`）。
//!
//! 相乗り `rust-design` が出す口 `Requirements` を実装し、`run_requirements` で走らせる。期待する診断は、次から、手で書く:
//!
//! - 何が、生成規則の順序でないかは、`main/docs/grammar.md`。
//! - 診断の重さ、コード、位置は、要求の文。位置は、行と列が 1 始まりで、列は、Unicode のコードポイントで数え、終わりは、
//!   その位置を含まない（`main/docs/diagnostics.md`「位置」）。
//! - 型の範囲は、`Requirement.ANALYZER_REQ3`: 整数は、64 ビット符号付き。`duration` は、ナノ秒で、同じ範囲。
//!
//! メッセージの文面は、仕様が決めていないので、比べない。

use hozo_analyzer::generated::rust_design::{run_requirements, Requirements};
use hozo_common::generated::{Diagnostic, Position, Range, Severity, SourceFile};
use hozo_runtime::testing::Suite;

/// 渡すファイルのパス。
const PATH: &str = "spec/a.hozo";

/// 順序の違反と、読めない字句のコード。
const SYN: &str = "SYN_REQ3";
/// 範囲を超えるリテラルのコード。
const LIT: &str = "LIT_REQ1";

/// 期待する診断一つ。重さは error。
struct Want {
    code: &'static str,
    file: &'static str,
    at: At,
}

/// 期待する診断の位置。`needle` は、ファイルの中身に、ちょうど一度だけ現れる文字の並び。
enum At {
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
fn at(code: &'static str, needle: &'static str) -> Want {
    Want {
        code,
        file: PATH,
        at: At::Token(needle),
    }
}

/// `needle` から始まる診断。
fn starts(code: &'static str, needle: &'static str) -> Want {
    Want {
        code,
        file: PATH,
        at: At::Start(needle),
    }
}

/// 行 `line` から始まる診断。
fn on_line(code: &'static str, line: i64) -> Want {
    Want {
        code,
        file: PATH,
        at: At::Line(line),
    }
}

/// 行 `line`、列 `col` から、`len` 文字を指す診断。`len` が 0 なら、長さのない位置。
fn spans(code: &'static str, line: i64, col: i64, len: i64) -> Want {
    Want {
        code,
        file: PATH,
        at: At::Span(line, col, len),
    }
}

/// ファイルの終わりを指す診断。
fn at_end(code: &'static str) -> Want {
    Want {
        code,
        file: PATH,
        at: At::EndOfFile,
    }
}

/// 位置を比べない診断。
fn anywhere(code: &'static str) -> Want {
    Want {
        code,
        file: PATH,
        at: At::Anywhere,
    }
}

fn parse_files(files: &[(&str, &str)]) -> Vec<Diagnostic> {
    let files: Vec<SourceFile> = files
        .iter()
        .map(|(path, content)| SourceFile {
            path: (*path).to_string(),
            content: (*content).to_string(),
        })
        .collect();
    match hozo_analyzer::ops().parse(&files) {
        Ok(diagnostics) => diagnostics,
        Err(err) => panic!("want no error, got {err}"),
    }
}

/// `content` の中の、ちょうど一度だけ現れる `needle` の範囲。
fn range_of(content: &str, needle: &str) -> Range {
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
fn position_at(content: &str, offset: usize) -> Position {
    let before = &content[..offset];
    let line_start = before.rfind('\n').map_or(0, |newline| newline + 1);
    Position {
        line: i64::try_from(before.matches('\n').count()).unwrap() + 1,
        col: i64::try_from(before[line_start..].chars().count()).unwrap() + 1,
    }
}

/// 診断を、位置の順に並べる。位置のない診断は、先頭。
fn sorted(mut diagnostics: Vec<Diagnostic>) -> Vec<Diagnostic> {
    diagnostics.sort_by_key(|d| {
        (
            d.file.clone(),
            d.range
                .as_ref()
                .map(|range| (range.start.line, range.start.col)),
        )
    });
    diagnostics
}

/// 返った診断 `got` が、`wants`（位置の順）と、一つずつ合うことを確かめる。
fn assert_matches(content: &str, got: Vec<Diagnostic>, wants: &[Want]) {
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
fn assert_diagnostics(content: &str, wants: &[Want]) {
    assert_matches(content, parse_files(&[(PATH, content)]), wants);
}

/// どの種類の宣言も、`main/docs/grammar.md` の生成規則のとおりに書いたファイル。
const WELL_FORMED: &str = r#"/** 注文の名前空間 */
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

struct Analyzer;

impl Requirements for Analyzer {
    fn analyzer_req1(&self, t: &mut Suite) {
        t.case(
            "生成規則のとおりの並びに、診断はない",
            || {
                assert_diagnostics(WELL_FORMED, &[]);
            },
        );
        t.case("空のファイルに、診断はない", || {
            assert_diagnostics("", &[]);
        });
        t.case("戻り値の型に、void を書ける", || {
            assert_diagnostics("state s: int;\nread fn r(): void reads s;\n", &[]);
        });
        t.case("戻り値の型に、never を書ける", || {
            assert_diagnostics("fn f(): never;\n", &[]);
        });

        // 期待する位置は、順序を外した字句の範囲。字句が足りない所は、すぐ後ろの字句。本体の要素の並びの違反は、並びを外した
        // 要素の、最初の字句。
        let cases: &[(&str, &str, &'static str)] = &[
            (
                "model: フィールドの名前の後ろは、「:」",
                "model A { first second: int; }",
                "second",
            ),
            ("model: extends の後ろは、名前", "model A extends { }", "{"),
            (
                "model: extends を持つ model に、インデックスは書けない",
                "model A extends B { [key: string]: int; }",
                "[",
            ),
            (
                "union: その場で書く model に、インデックスは書けない",
                "union U { X: { [key: string]: int; }; }",
                "[",
            ),
            (
                "デコレータの適用の名前の、最後でない要素に、予約語は書けない",
                "@a.op.x\nfn f();\n",
                "a.op.x",
            ),
            (
                "model: フィールドの型に、never は書けない",
                "model A { f: never; }",
                "never",
            ),
            (
                "model: フィールドの型に、void は書けない",
                "model A { f: void; }",
                "void",
            ),
            (
                "model: override の型に、void は書けない",
                "model B extends A { override f: void; }",
                "void",
            ),
            (
                "model: 宣言の名前に、予約語は書けない",
                "model else { }",
                "else",
            ),
            (
                "model: インデックスのキーの名前の後ろは、「:」",
                "model A { [key string]: int; }",
                "string",
            ),
            (
                "model: override の名前の後ろは、「:」か、文の終わり",
                "model B extends A { override first second; }",
                "second",
            ),
            ("scalar: 名前の後ろは、extends", "scalar S int;", "int"),
            (
                "union: 名前の後ろは、「{」",
                "union U extends X { }",
                "extends",
            ),
            (
                "state: 名前の後ろは、「:」",
                "state s list<string>;",
                "list",
            ),
            (
                "state: export は書けない",
                "export state s: string;",
                "export",
            ),
            ("型: list の「<」の後ろは、型", "state s: list<>;", ">"),
            (
                "op: 引数の名前の後ろは、「:」",
                "namespace a {\n  fn f(x string);\n}\n",
                "string",
            ),
            ("op: 節の前は、「:」", "fn f() throws E;", "throws"),
            (
                "read: read の後ろは、fn",
                "read lookup(): M reads rows;",
                "lookup",
            ),
            (
                "effect: 名前の後ろは、引数の並び",
                "effect fn old: effects rows.post;",
                ":",
            ),
            ("bind: 名前の後ろは、to", "bind s other.*;", "other"),
            (
                "classify: ケースの名前に、予約語は書けない",
                "classify K of M {\n  A;\n  default;\n}\n",
                "default",
            ),
            (
                "decorator: 付ける先に、namespace は書けない",
                "decorator bad for namespace;",
                "namespace",
            ),
            (
                "配線: val の後ろは、名前",
                "fn f() {\n  val = g();\n}\n",
                "=",
            ),
            (
                "修飾: 説明のコメントは、デコレータの適用より前",
                "@m.k\n/** d */\nstate s: string;\n",
                "/** d */",
            ),
            (
                "宣言の頭の語でない語から始まる宣言",
                "condition Fresh of M;",
                "condition",
            ),
            (
                "字句が足りない所は、すぐ後ろの字句: 型のないフィールド",
                "model A { x: ; }",
                ";",
            ),
            (
                "字句が足りない所は、すぐ後ろの字句: 文の終わりのない、名前空間の最後の宣言",
                "namespace a {\n  state s: int\n}\n",
                "}",
            ),
            (
                "字句が足りない所は、すぐ後ろの字句: 空の、例外の引数の並び",
                "exception X();",
                ")",
            ),
            (
                "字句が足りない所は、すぐ後ろの字句: 「:」の後ろに、戻り値も節もない関数の型",
                "fn f():;",
                ";",
            ),
            (
                "並び: インデックスの後ろに、フィールドは書けない",
                "model A {\n  [key: string]: string;\n  x: int;\n}\n",
                "x",
            ),
            (
                "並び: else のアームの後ろに、アームは書けない",
                "fn f(m: M) {\n  match (m by K) {\n    A => g();\n    else => none;\n    B => h();\n  };\n}\n",
                "B",
            ),
            (
                "並び: else のアームだけの match は書けない",
                "fn f(m: M) {\n  match (m by K) {\n    else => g();\n  };\n}\n",
                "else",
            ),
            (
                "並び: op の本体に、throw の文は書けない",
                "fn f() {\n  g();\n  throw E;\n}\n",
                "throw",
            ),
            (
                "並び: catch のブロックの throw の文は、最後にだけ書ける",
                "fn f() {\n  try {\n    g();\n  } catch (e) {\n    throw e;\n    h();\n  }\n}\n",
                "throw",
            ),
            (
                "名前空間の頭: namespace の後ろは、名前",
                "namespace { }",
                "{",
            ),
            (
                "名前空間の頭: 名前の要素に、予約語は書けない",
                "namespace a.namespace { }",
                "a.namespace",
            ),
        ];
        for (name, content, token) in cases {
            t.case(name, || assert_diagnostics(content, &[at(SYN, token)]));
        }

        t.case("列は、コードポイントで数える", || {
            let got = parse_files(&[(PATH, "/** 説明 */ model else { }")]);
            assert_eq!(got.len(), 1, "diagnostics: {got:#?}");
            assert_eq!(
                got[0].range,
                Some(Range {
                    start: Position { line: 1, col: 17 },
                    end: Position { line: 1, col: 21 },
                })
            );
        });
        t.case("並び: disjoint のアームは、二つ以上", || {
            assert_diagnostics(
                "fn f() {\n  disjoint {\n    g();\n  }\n}\n",
                &[spans(SYN, 4, 3, 1)],
            );
        });
        t.case(
            "字句が足りない所の後ろに、字句がなければ、ファイルの終わり",
            || {
                assert_diagnostics("state s: int", &[at_end(SYN)]);
            },
        );
        t.case(
            "ファイルの終わりは、最後の字句の後ろの、改行とコメントの後ろ",
            || {
                assert_diagnostics("state s: int\n\n// comment\n", &[spans(SYN, 4, 1, 0)]);
            },
        );
        t.case(
            "対の「}」のない名前空間の診断は、ファイルの終わり",
            || {
                assert_diagnostics("namespace a {\n  model M { }\n\n", &[spans(SYN, 4, 1, 0)]);
            },
        );
        t.case(
            "戻り値の型の「??」の後ろの「{」は、本体の始まり",
            || {
                assert_diagnostics("fn f(): M?? {\n  g();\n}\n", &[]);
            },
        );
        t.case("op の戻り値の型に、void を書ける", || {
            assert_diagnostics("fn f(): void;\n", &[]);
        });
        t.case(
            "デコレータの適用の名前の、最後の要素は、予約語でよい",
            || {
                assert_diagnostics("@fn\nfn f();\n", &[]);
            },
        );
        t.case(
            "for の形のデコレータの宣言の、付ける先に、op と、ほかの先",
            || {
                assert_diagnostics("decorator m for op, model;\n", &[]);
            },
        );
        t.case(
            "前に export のある名前空間は、頭の違反",
            || {
                assert_diagnostics(
                    "export namespace c {\n  model M { first second: int; }\n}\n",
                    &[on_line(SYN, 1)],
                );
            },
        );
        for content in [
            "decorator m for op;\n",
            "decorator m(x: int) for op;\n",
            "decorator m;\n",
        ] {
            t.case(content.trim_end(), || {
                assert_diagnostics(content, &[on_line(SYN, 1)]);
            });
        }
        t.case(
            "catch のブロックの、最後の throw の文に、診断はない",
            || {
                assert_diagnostics(
                "fn f() {\n  try {\n    g();\n  } catch (e) {\n    h();\n    throw e;\n  }\n}\n",
                &[],
            );
            },
        );

        // 説明のコメントの中の、タグの違反（`main/docs/grammar.md`「ドキュメンテーションコメント」）。位置は、そのタグ。
        let tags: &[(&str, &str, &'static str)] = &[
            (
                "タグ: 文章のないデコレータのタグ",
                "/**\n * 説明\n * @note.mark\n */\nmodel M { id: string; }\n",
                "@note.mark",
            ),
            (
                "タグ: 名前が修飾された @param",
                "/**\n * @param a.b 説明\n */\nfn f(x: int);\n",
                "@param",
            ),
            (
                "タグ: union のアームの説明のコメントに、デコレータのタグは書けない",
                "union U {\n  /**\n   * アーム\n   * @note.context 文章\n   */\n  X: M;\n}\n",
                "@note.context",
            ),
            (
                "タグ: 名前空間の説明のコメントに、デコレータのタグは書けない",
                "/**\n * 説明\n * @note.context 文章\n */\nnamespace a {\n}\n",
                "@note.context",
            ),
        ];
        for (name, content, tag) in tags {
            t.case(name, || assert_diagnostics(content, &[starts(SYN, tag)]));
        }
        t.case(
            "タグ: 宣言の説明のコメントの、文章のあるデコレータのタグに、診断はない",
            || {
                assert_diagnostics(
                    "/**\n * 説明\n * @note.context 文章\n */\nmodel M { id: string; }\n",
                    &[],
                );
            },
        );
        t.case(
            "診断のファイルは、誤りのあるファイル",
            || {
                let got = parse_files(&[
                    ("spec/a.hozo", "scalar S int;"),
                    ("spec/ok.hozo", "scalar T extends int;"),
                    ("spec/b.hozo", "state s list<string>;"),
                ]);
                let got = sorted(got);
                let files: Vec<Option<&str>> = got.iter().map(|d| d.file.as_deref()).collect();
                assert_eq!(files, vec![Some("spec/a.hozo"), Some("spec/b.hozo")]);
            },
        );
    }

    fn analyzer_req2(&self, t: &mut Suite) {
        // `$` と、ASCII でない英字は、どの字句にもならない（`main/docs/grammar.md`「識別子」「記号」）。
        t.case("宣言の名前の位置の、読めない文字", || {
            assert_diagnostics("model $ { }", &[starts(SYN, "$")]);
        });
        t.case("フィールドの中の、読めない文字", || {
            assert_diagnostics("model A { x $ int; }", &[starts(SYN, "$")]);
        });
        t.case("型の位置の、ASCII でない英字", || {
            assert_diagnostics("state s: 型;", &[starts(SYN, "型")]);
        });
        t.case(
            "全角の空白（U+3000）は、読めない字句",
            || {
                assert_diagnostics("model A\u{3000}{ }", &[at(SYN, "\u{3000}")]);
            },
        );
        t.case(
            "フォームフィード（U+000C）は、読めない字句",
            || {
                assert_diagnostics("model A\u{000C}{ }", &[at(SYN, "\u{000C}")]);
            },
        );
        t.case("スペース、タブ、LF、CR は、空白", || {
            assert_diagnostics("model A\t{\r\n  x: int;\r\n}\r\n", &[]);
        });
        t.case("配線の文の中の、読めない文字", || {
            assert_diagnostics("fn f() {\n  g($);\n}\n", &[starts(SYN, "$")]);
        });
    }

    fn analyzer_req3(&self, t: &mut Suite) {
        t.case("64 ビット符号付きの範囲の端と、ナノ秒で収まる duration に、診断はない", || {
            assert_diagnostics(
                "@m.between(-9223372036854775808, 9223372036854775807)\n@m.wait(9223372036s)\n@m.wait(106751d)\nfn f();\n",
                &[],
            );
        });
        let cases: &[(&str, &str, &'static str)] = &[
            (
                "デコレータの引数の、上の端を超える整数",
                "@m.limit(9223372036854775808)\nfn f();\n",
                "9223372036854775808",
            ),
            (
                "デコレータの引数の、下の端を超える整数",
                "@m.limit(-9223372036854775809)\nfn f();\n",
                "-9223372036854775809",
            ),
            (
                "ナノ秒で範囲を超える、秒の duration",
                "@m.wait(9223372037s)\nfn f();\n",
                "9223372037s",
            ),
            (
                "ナノ秒で範囲を超える、日の duration",
                "@m.wait(106752d)\nfn f();\n",
                "106752d",
            ),
            (
                "リテラルの型の、範囲を超える整数",
                "model M {\n  n: 9223372036854775808;\n}\n",
                "9223372036854775808",
            ),
            (
                "配線の呼び出しの引数の、範囲を超える整数",
                "fn f() {\n  g(9223372036854775808);\n}\n",
                "9223372036854775808",
            ),
        ];
        for (name, content, literal) in cases {
            t.case(name, || assert_diagnostics(content, &[at(LIT, literal)]));
        }
        // 決定 ANALYZER_ADR2 の帰結: 名前空間の頭にある、型の範囲を超えるリテラルは、順序の違反になる。
        t.case("名前空間の頭にあれば、順序の違反", || {
            assert_diagnostics(
                "namespace 9223372036854775808 { }",
                &[at(SYN, "9223372036854775808")],
            );
        });
    }

    fn analyzer_req4(&self, t: &mut Suite) {
        t.case(
            "誤りのあるフィールドは、ほかのフィールドの解析を止めない",
            || {
                assert_diagnostics(
                    "model A {\n  first second: int;\n  ok: string;\n  third fourth: int;\n}\n",
                    &[at(SYN, "second"), at(SYN, "fourth")],
                );
            },
        );
        t.case(
            "フィールド一つが出す診断は、一つまで",
            || {
                assert_diagnostics(
                    "model A {\n  first second third: ;\n}\n",
                    &[at(SYN, "second")],
                );
            },
        );
        t.case(
            "種類の違う誤りが二つあっても、宣言の頭が出す診断は、一つまで",
            || {
                assert_diagnostics(
                    "@m.limit(9223372036854775808)\nstate s string;\n",
                    &[at(LIT, "9223372036854775808")],
                );
            },
        );
        t.case(
            "宣言の頭に誤りがあれば、本体は解析しない",
            || {
                assert_diagnostics(
                    "model else {\n  first second: int;\n}\n",
                    &[at(SYN, "else")],
                );
            },
        );
        t.case(
            "op の頭に誤りがあれば、配線の本体は解析しない",
            || {
                assert_diagnostics("fn f() throws E {\n  val = g();\n}\n", &[at(SYN, "throws")]);
            },
        );
        t.case(
            "誤りのある宣言は、ほかの宣言の解析を止めない",
            || {
                assert_diagnostics(
                    "scalar S int;\nmodel A { id: string; }\nstate s list<string>;\n",
                    &[at(SYN, "int"), at(SYN, "list")],
                );
            },
        );
        t.case("union のメンバーの頭に誤りがあれば、その場で書く model の本体は解析しない", || {
            assert_diagnostics(
                "union U {\n  else: { first second: int; };\n  Ok: {\n    third fourth: int;\n    fifth sixth: int;\n  };\n}\n",
                &[at(SYN, "else"), at(SYN, "fourth"), at(SYN, "sixth")],
            );
        });
        t.case(
            "誤りのあるケースは、ほかのケースの解析を止めない",
            || {
                assert_diagnostics(
                    "classify K of M {\n  A;\n  default;\n  B;\n  else;\n}\n",
                    &[at(SYN, "default"), at(SYN, "else")],
                );
            },
        );
        t.case("アームの頭に誤りがあっても、アームのブロックの中の文は解析する", || {
            assert_diagnostics(
                "fn f(m: M) {\n  match (m by K) {\n    A | B => {\n      val = g();\n    };\n    else => none;\n  };\n}\n",
                &[at(SYN, "|"), spans(SYN, 4, 11, 1)],
            );
        });
        t.case(
            "ブロックの並びに誤りがあっても、そのブロックの要素は解析する",
            || {
                assert_diagnostics(
                    "fn f() {\n  throw E;\n  val = g();\n}\n",
                    &[at(SYN, "throw"), at(SYN, "=")],
                );
            },
        );
        t.case("並びを外した要素の頭の誤りは、並びの誤りと別に出る", || {
            assert_diagnostics(
                "fn f(m: M) {\n  match (m by K) {\n    A => g();\n    else => none;\n    B | C => h();\n  };\n}\n",
                &[at(SYN, "B"), at(SYN, "|")],
            );
        });
        t.case(
            "model の本体の並びに誤りがあれば、その本体の要素は解析しない",
            || {
                assert_diagnostics(
                    "model A {\n  [key: string]: string;\n  first second: int;\n}\n",
                    &[at(SYN, "first")],
                );
            },
        );
        t.case(
            "タグに違反のある宣言の、頭は解析する",
            || {
                assert_diagnostics(
                    "/**\n * @note.mark\n */\nscalar S int;\n",
                    &[starts(SYN, "@note.mark"), at(SYN, "int")],
                );
            },
        );
        t.case(
            "タグに違反のある宣言の、本体は解析する",
            || {
                assert_diagnostics(
                    "/**\n * @note.mark\n */\nmodel M {\n  first second: int;\n}\n",
                    &[starts(SYN, "@note.mark"), at(SYN, "second")],
                );
            },
        );
        t.case("タグに違反のある名前空間の、中は解析する", || {
            assert_diagnostics(
                "/**\n * @note.context 文章\n */\nnamespace a {\n  model M { first second: int; }\n}\n",
                &[starts(SYN, "@note.context"), at(SYN, "second")],
            );
        });
        t.case("前にデコレータの適用のある名前空間の、中は解析せず、ほかの名前空間は解析する", || {
            assert_diagnostics(
                "@m.k\nnamespace a {\n  model M { first second: int; }\n}\nnamespace b {\n  model K { third fourth: int; }\n}\n",
                &[on_line(SYN, 1), at(SYN, "fourth")],
            );
        });
        t.case("名前空間の頭に誤りがあれば、中は、中の名前空間も含めて解析せず、ほかの名前空間は解析する", || {
            assert_diagnostics(
                "namespace a.namespace {\n  model M { first second: int; }\n  namespace inner {\n    model N { third fourth: int; }\n  }\n}\nnamespace b {\n  model K { fifth sixth: int; }\n}\n",
                &[at(SYN, "a.namespace"), at(SYN, "sixth")],
            );
        });
        t.case(
            "対の「}」のない名前空間が出す診断は、一つ",
            || {
                assert_diagnostics(
                    "namespace a {\n  model M { first second: int; }\n",
                    &[anywhere(SYN)],
                );
            },
        );
    }
}

#[test]
fn requirements() {
    run_requirements(&Analyzer);
}
