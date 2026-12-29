//! `Requirement.ANALYZER_REQ2` から `Requirement.ANALYZER_REQ4` までのケース。

use super::*;

pub(super) fn analyzer_req2(t: &mut Suite) {
    // `$` と、ASCII でない英字は、どの字句にもならない（`plugins/language/spec/grammar.hozo`「識別子」「記号」）。
    t.case("宣言の名前の位置の、読めない文字", || {
        assert_diagnostics("model $ { }", &[at(SYN, "$")]);
    });
    t.case("フィールドの中の、読めない文字", || {
        assert_diagnostics("model A { x $ int; }", &[at(SYN, "$")]);
    });
    t.case("型の位置の、ASCII でない英字", || {
        assert_diagnostics("state s: 型;", &[at(SYN, "型")]);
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
    t.case("effect の名前の位置の、読めない文字", || {
        assert_diagnostics("effect fn $(): effects users.post;", &[at(SYN, "$")]);
    });
    t.case(
        "デコレータの宣言の名前の位置の、読めない文字: 表に入らない",
        || {
            assert_diagnostics(
                "decorator $ for model;\ndecorator $ for model;\n",
                &[spans(SYN, 1, 11, 1), spans(SYN, 2, 11, 1)],
            );
        },
    );
    t.case(
        "classify の名前の位置の、読めない文字",
        || {
            assert_diagnostics("classify $ of carts { }", &[at(SYN, "$")]);
        },
    );
    t.case(
        "classify のケースの名前の位置の、読めない文字",
        || {
            assert_diagnostics(
                "classify K of M {\n  $;\n}\n",
                &[spans(MISSING, 1, 15, 1), at(SYN, "$")],
            );
        },
    );
    t.case("配線の文の中の、読めない文字", || {
        assert_diagnostics("fn f() {\n  g($);\n}\n", &[at(SYN, "$")]);
    });
    let more: &[(&str, &str)] = &[
        ("型の、形の語の中の、読めない文字", "state s: list<$>;"),
        (
            "デコレータの適用の引数の、読めない文字",
            "@a.b($)\nmodel M { id: string; }\n",
        ),
        ("op の節の、読めない文字", "fn f(): User throws $;"),
        ("効果の宛先の、読めない文字", "effect fn add(): effects $;"),
        ("classify の対象の、読めない文字", "classify K of $ { }"),
        (
            "名前付きのデコレータの宣言の、読めない文字",
            "decorator alias = plain($);",
        ),
    ];
    for (name, content) in more {
        t.case(name, || assert_diagnostics(content, &[at(SYN, "$")]));
    }
    t.case(
        "classify のケースの型付けの、読めない文字",
        || {
            assert_diagnostics(
                "classify K of M {\n  A: $ as M;\n}\n",
                &[spans(MISSING, 1, 15, 1), at(SYN, "$")],
            );
        },
    );
    t.case(
        "配線の、アームの本体の、読めない文字",
        || {
            assert_diagnostics(
                &op_source("match (x by K) { A => $; C => g(); }"),
                &[
                    spans(MISSING, 1, 17, 1),
                    spans(MISSING, 1, 22, 1),
                    at(SYN, "$"),
                    spans(MISSING, 1, 40, 1),
                ],
            );
        },
    );
    t.case(
        "配線の、disjoint のアームの、読めない文字",
        || {
            assert_diagnostics(
                &op_source("disjoint { f($); g(); }"),
                &[at(SYN, "$"), spans(MISSING, 1, 27, 1)],
            );
        },
    );

    // 数のリテラル（`plugins/language/spec/grammar.hozo`「リテラル」の `Int` と `Duration`）。数字に続く英字が、単位でないとき、
    // `-` の付いた `Duration` は、字句として読めない。どこを指すかは、仕様が決めていないので、比べない。
    let numbers: &[(&str, &str)] = &[
        (
            "数字に、単位でない英字が続く並び",
            "@a.b(5x)\nmodel M { id: string; }\n",
        ),
        (
            "duration のリテラルに、「-」は付けられない",
            "@a.b(-5s)\nmodel M { id: string; }\n",
        ),
    ];
    for (name, content) in numbers {
        t.case(name, || assert_diagnostics(content, &[anywhere(SYN)]));
    }

    // 文字列のリテラルの、エスケープ（`plugins/language/spec/grammar.hozo`「リテラル」の `Escape`）。読めない文字列のどこを指すかは、
    // 仕様が決めていないので、比べない。
    t.case(
        "エスケープ: \\\"、\\\\、\\n、\\t、\\r は、文字列の中に書ける",
        || {
            assert_diagnostics("model M { s: \"a\\\"b\\\\c\\nd\\te\\rf\"; }\n", &[]);
        },
    );
    t.case(
        "エスケープ: \\u{16進数} は、文字列の中に書ける",
        || {
            assert_diagnostics("model M { s: \"ab\\u{1F600}c\\u{41}\"; }\n", &[]);
        },
    );
    let escapes: &[(&str, &str)] = &[
        (
            "エスケープ: \\ の後ろに、エスケープの文字でない文字",
            "model M { s: \"a\\xb\"; }\n",
        ),
        (
            "エスケープ: \\u{ } の中に、16進数がない",
            "model M { s: \"a\\u{}b\"; }\n",
        ),
        (
            "エスケープ: \\u の後ろに、「{」がない",
            "model M { s: \"a\\ux1}\"; }\n",
        ),
        (
            "エスケープ: \\u{ } の中に、16進数でない文字",
            "model M { s: \"a\\u{41x}\"; }\n",
        ),
    ];
    for (name, content) in escapes {
        t.case(name, || assert_diagnostics(content, &[anywhere(SYN)]));
    }

    // 複数行の文字列（`plugins/language/spec/grammar.hozo`「リテラル」の `TextBlock`）。読めない並びのどこを指すかは、仕様が決めて
    // いないので、比べない。
    let blocks: &[(&str, &str)] = &[
        (
            "TextBlock: 中身の行は、字下げで始まる。空白だけの行は、字下げより短くてよい",
            "model M {\n  s: \"\"\"\n    a\n      b\n  \n    \"\"\";\n}\n",
        ),
        (
            "TextBlock: 開きの後ろの空白と、タブの字下げと、空白だけの行のタブ",
            "model M {\n  s: \"\"\"  \n\t\ta\n\t\n\t\t\"\"\";\n}\n",
        ),
        (
            "TextBlock: 改行の \\r\\n と、空の行",
            "model M {\r\n  s: \"\"\"\r\n    a\r\n\r\n    \"\"\";\r\n}\r\n",
        ),
        (
            "TextBlock: 中身の行のない TextBlock",
            "model M {\n  s: \"\"\"\n    \"\"\";\n}\n",
        ),
        (
            "TextBlock: 中身の行の頭の、エスケープ",
            "model M {\n  s: \"\"\"\n  \\n\n  \"\"\";\n}\n",
        ),
        (
            "TextBlock: 中身の、エスケープと、\\\"\"\"",
            "model M {\n  s: \"\"\"\n    a\\n\\\"\"\"\n    \"\"\";\n}\n",
        ),
    ];
    for (name, content) in blocks {
        t.case(name, || assert_diagnostics(content, &[]));
    }
    let broken_blocks: &[(&str, &str)] = &[
        (
            "TextBlock: 開きの後ろに、空白のほかの文字",
            "model M {\n  s: \"\"\"x\n    a\n    \"\"\";\n}\n",
        ),
        (
            "TextBlock: 字下げで始まらない、空白だけでない行",
            "model M {\n  s: \"\"\"\n    a\n  b\n    \"\"\";\n}\n",
        ),
        (
            "TextBlock: 閉じの前に、空白のほかの文字",
            "model M {\n  s: \"\"\"\n    a\n    x\"\"\";\n}\n",
        ),
        (
            "TextBlock: 閉じの前に、空白のほかの文字（中身の行がない）",
            "model M {\n  s: \"\"\"\n    x\"\"\";\n}\n",
        ),
        (
            "TextBlock: 開きと同じ行の閉じ",
            "model M { s: \"\"\"a\"\"\"; }\n",
        ),
        (
            "TextBlock: エスケープでない \\",
            "model M {\n  s: \"\"\"\n    a\\x\n    \"\"\";\n}\n",
        ),
        (
            "TextBlock: 閉じないまま、ファイルが終わる",
            "state s: \"\"\"\n  a\n",
        ),
    ];
    for (name, content) in broken_blocks {
        t.case(name, || assert_diagnostics(content, &[anywhere(SYN)]));
    }
}

pub(super) fn analyzer_req3(t: &mut Suite) {
    t.case("64 ビット符号付きの範囲の端と、ナノ秒で収まる duration に、リテラルの診断はない", || {
            assert_diagnostics(
                "@m.between(-9223372036854775808, 9223372036854775807)\n@m.wait(9223372036s)\n@m.wait(106751d)\nfn f();\n",
                &[spans(MISSING, 1, 2, 9), spans(MISSING, 2, 2, 6), spans(MISSING, 3, 2, 6)],
            );
        });
    let cases: &[(&str, &str, &'static str)] = &[
        (
            "effect の引数の型の、範囲を超える整数",
            "effect fn add(n: 9223372036854775808): effects users.post;\n",
            "9223372036854775808",
        ),
        (
            "classify の対象の、範囲を超える整数",
            "classify Stage of 9223372036854775808 { }\n",
            "9223372036854775808",
        ),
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
    t.case(
        "classify のケースの、範囲を超える整数",
        || {
            assert_diagnostics(
                "classify K of M {\n  Big: 9223372036854775808 as M;\n}\n",
                &[spans(MISSING, 1, 15, 1), at(LIT, "9223372036854775808")],
            );
        },
    );
    // 名前空間の頭にある、型の範囲を超えるリテラルは、順序の違反になる（決定 ANALYZER_ADR16 の段の表、`Mistakes.scopes`）。
    t.case("名前空間の頭にあれば、順序の違反", || {
        assert_diagnostics(
            "namespace 9223372036854775808 { }",
            &[at(SYN, "9223372036854775808")],
        );
    });
    let more: &[(&str, &str)] = &[
        (
            "op の戻り値の型の、範囲を超える整数",
            "fn f(): 9223372036854775808 throws Taken;\n",
        ),
        (
            "効果の戻り値の型の、範囲を超える整数",
            "effect fn add(): 9223372036854775808 effects users.post;\n",
        ),
        (
            "名前付きのデコレータの宣言の、範囲を超える整数",
            "decorator alias = plain(9223372036854775808);\n",
        ),
    ];
    for (name, content) in more {
        t.case(name, || {
            assert_diagnostics(content, &[at(LIT, "9223372036854775808")]);
        });
    }
    t.case("配線の、アームの本体の、範囲を超える整数", || {
            assert_diagnostics(
                "fn f() {\n  match (x by K) {\n    A => 9223372036854775808;\n    C => g();\n  };\n}\n",
                &[
                    spans(MISSING, 2, 10, 1),
                    spans(MISSING, 2, 15, 1),
                    at(LIT, "9223372036854775808"),
                    spans(MISSING, 4, 10, 1),
                ],
            );
        });
    t.case(
        "配線の、disjoint のアームの、範囲を超える整数",
        || {
            assert_diagnostics(
                "fn f() {\n  disjoint {\n    f(9223372036854775808);\n    g();\n  }\n}\n",
                &[at(LIT, "9223372036854775808"), spans(MISSING, 4, 5, 1)],
            );
        },
    );
    t.case(
        "範囲に収まる整数は、名前の位置にあれば、順序の違反",
        || {
            assert_diagnostics(
                "fn 9223372036854775807();\n",
                &[at(SYN, "9223372036854775807")],
            );
        },
    );
}

pub(super) fn analyzer_req4(t: &mut Suite) {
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
                &[
                    spans(MISSING, 1, 15, 1),
                    at(SYN, "default"),
                    at(SYN, "else"),
                ],
            );
        },
    );
    t.case("アームの頭に誤りがあっても、アームのブロックの中の文は解析する", || {
            assert_diagnostics(
                "fn f(m: M) {\n  match (m by K) {\n    A | B => {\n      val = g();\n    };\n    else => none;\n  };\n}\n",
                &[spans(MISSING, 1, 9, 1), spans(MISSING, 2, 15, 1), at(SYN, "|"), spans(SYN, 4, 11, 1)],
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
                &[spans(MISSING, 1, 9, 1), spans(MISSING, 2, 15, 1), spans(MISSING, 3, 10, 1), at(SYN, "B"), at(SYN, "|")],
            );
        });
    t.case(
        "配線の文一つが出す診断は、一つまで",
        || {
            assert_diagnostics("fn f() {\n  val 1 2 = g();\n}\n", &[at(SYN, "1")]);
        },
    );
    t.case(
        "誤りのある文は、ほかの文の解析を止めない",
        || {
            assert_diagnostics(
                "fn f() {\n  val = g();\n  h();\n  first second;\n}\n",
                &[at(SYN, "="), spans(MISSING, 3, 3, 1), at(SYN, "second")],
            );
        },
    );
    t.case(
        "try の文は、try の頭と、catch の頭の、二つの単位",
        || {
            assert_diagnostics(
                "fn f() {\n  try now {\n    g();\n  } catch (e extra) {\n    h();\n  }\n}\n",
                &[at(SYN, "now"), at(SYN, "extra")],
            );
        },
    );
    t.case(
        "文の頭に誤りがあっても、その文のブロックの中の文は解析する",
        || {
            assert_diagnostics(
                "fn f(xs: X) {\n  for (val of xs) {\n    val = g();\n  }\n}\n",
                &[spans(MISSING, 1, 10, 1), at(SYN, "of"), at(SYN, "=")],
            );
        },
    );
    t.case(
        "ブロック一つの、並びの誤りが出す診断は、一つまで",
        || {
            assert_diagnostics(
                "fn f() {\n  throw A;\n  g();\n  throw B;\n}\n",
                &[spans(SYN, 2, 3, 5), spans(MISSING, 3, 3, 1)],
            );
        },
    );
    t.case(
        "ブロックの並びの誤りは、ほかのブロックの並びの解析を止めない",
        || {
            assert_diagnostics(
                "fn f(xs: X) {\n  throw A;\n  for (val x of xs) {\n    throw B;\n  }\n}\n",
                &[
                    spans(MISSING, 1, 10, 1),
                    spans(SYN, 2, 3, 5),
                    spans(SYN, 4, 5, 5),
                ],
            );
        },
    );
    t.case("exception と decorator fn の本体も、文ごとに解析する", || {
            assert_diagnostics(
                "exception Gone: HttpError {\n  val = g();\n  first second;\n}\ndecorator fn audited(next: fn) {\n  third fourth;\n  next();\n}\n",
                &[
                    spans(MISSING, 1, 17, 9),
                    at(SYN, "="),
                    at(SYN, "second"),
                    at(SYN, "fourth"),
                ],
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
    // 宣言の頭の診断は、一つまで（`Requirement.ANALYZER_REQ4`）。
    let both: [(&str, &str, i64); 4] = [
        ("model", "export export model 1 { }\n", 21),
        ("op", "export export fn 1();\n", 18),
        ("read fn", "export export read fn 1(): int reads s;\n", 23),
        ("decorator fn", "export export decorator fn 1();\n", 28),
    ];
    for (kind, source, col) in both {
        t.case(
            &format!(
                "修飾と名前の、両方に誤りのある宣言の診断は、一つで、名前の位置の字句: {kind}"
            ),
            || assert_diagnostics(source, &[spans(SYN, 1, col, 1)]),
        );
    }
    t.case(
        "修飾と、名前の後ろの、両方に誤りのある宣言の診断は、一つ",
        || {
            assert_diagnostics(
                "export export model X extends { }\nstate X: int;\n",
                &[on_line(SYN, 1), spans(DUP, 2, 7, 1)],
            );
        },
    );
    t.case(
        "修飾に誤りのある宣言の診断は、修飾の中の、順序を外した字句",
        || {
            assert_diagnostics(
                "export export model X { id: string; }\n",
                &[spans(SYN, 1, 8, 6)],
            );
        },
    );
}
