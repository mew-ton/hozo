//! `Requirement.ANALYZER_REQ4` のケース。

use super::*;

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
