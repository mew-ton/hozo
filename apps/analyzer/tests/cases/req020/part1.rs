use super::*;

pub(super) fn cases(t: &mut Suite) {
    t.case(
        "同じ名前のフィールドは、後のフィールドの名前に、診断一つ",
        || {
            assert_diagnostics(
                "model M {\n  id: string;\n  id: int;\n}\n",
                &[spans(RIVAL, 3, 3, 2)],
            );
        },
    );
    t.case(
        "大文字と小文字だけが違うフィールド",
        || {
            assert_diagnostics(
                "model M {\n  id: string;\n  Id: int;\n}\n",
                &[spans(RIVAL, 3, 3, 2)],
            );
        },
    );
    t.case("_ だけが違うフィールド", || {
        assert_diagnostics(
            "model M {\n  userId: string;\n  user_id: int;\n}\n",
            &[spans(RIVAL, 3, 3, 7)],
        );
    });
    t.case(
        "前のフィールドのどれかと重なれば、診断になる: id、id、id、ID の、後の三つ",
        || {
            assert_diagnostics(
                "model M {\n  id: int;\n  id: int;\n  id: int;\n  ID: int;\n}\n",
                &[
                    spans(RIVAL, 3, 3, 2),
                    spans(RIVAL, 4, 3, 2),
                    spans(RIVAL, 5, 3, 2),
                ],
            );
        },
    );
    t.case("重なる名前ごとに、診断一つ", || {
        assert_diagnostics(
            "fn f(a: int, A: int, b: int, B: int);\n",
            &[spans(RIVAL, 1, 14, 1), spans(RIVAL, 1, 30, 1)],
        );
    });
    t.case(
        "畳んだ名前の違うフィールドに、診断はない",
        || {
            assert_diagnostics(
                "model M {\n  id: int;\n  ids: int;\n  userId: string;\n  user: string;\n}\n",
                &[],
            );
        },
    );
    t.case(
            "相手は、前のどれでも: すぐ前でない、フィールド、引数、アーム、ケース",
            || {
                assert_diagnostics(
                    "model M {\n  id: string;\n  label: string;\n  Id: int;\n}\nfn f(a: int, b: int, A: int);\nunion U {\n  A: int;\n  B: string;\n  a: int;\n}\nclassify Size of M {\n  Small;\n  Large;\n  small;\n}\n",
                    &[
                        spans(RIVAL, 4, 3, 2),
                        spans(RIVAL, 6, 22, 1),
                        spans(RIVAL, 10, 3, 1),
                        spans(RIVAL, 15, 3, 5),
                    ],
                );
            },
        );
    t.case("op の、同じ名前の引数", || {
        assert_diagnostics("fn f(a: int, a: int);\n", &[spans(RIVAL, 1, 14, 1)]);
    });
    t.case("op の、_ だけが違う引数", || {
        assert_diagnostics(
            "fn f(userId: int, user_id: int): void;\n",
            &[spans(RIVAL, 1, 19, 7)],
        );
    });
    t.case("名前空間の中の op の引数", || {
        assert_diagnostics(
            "namespace a {\n  fn f(a: int, A: int);\n}\n",
            &[spans(RIVAL, 2, 16, 1)],
        );
    });
    t.case("read の引数", || {
        assert_diagnostics(
            "read fn all(a: int, A: int): Order[] reads orders;\n",
            &[
                spans(RIVAL, 1, 21, 1),
                spans(MISSING, 1, 30, 5),
                spans(MISSING, 1, 44, 6),
            ],
        );
    });
    t.case("効果の引数", || {
        assert_diagnostics(
            "effect fn add(order: Order, Order: Order): effects orders.post;\n",
            &[
                spans(MISSING, 1, 22, 5),
                spans(RIVAL, 1, 29, 5),
                spans(MISSING, 1, 36, 5),
                at(MISSING, "orders.post"),
            ],
        );
    });
    t.case("例外の引数", || {
        assert_diagnostics(
            "exception Broken(reason: string, Reason: int);\n",
            &[spans(RIVAL, 1, 34, 6)],
        );
    });
    t.case(
        "対象に付けるデコレータの、残りの引数も、前の引数と比べる",
        || {
            assert_diagnostics(
                "decorator tags(first: string, ...first: string) for state;\n",
                &[spans(RIVAL, 1, 34, 5)],
            );
        },
    );
    t.case("decorator fn の引数どうし", || {
        assert_diagnostics(
            "decorator fn limited(count: int, count: int);\n",
            &[spans(RIVAL, 1, 34, 5)],
        );
    });
    t.case(
        "decorator fn の、包んだ関数の引数と、同じ名前の引数に、RES_REQ12 はない",
        || {
            assert_diagnostics(
                "decorator fn twice(next: fn, next: int) {\n  next();\n}\n",
                &[spans("DEC_REQ24", 1, 20, 4)],
            );
        },
    );
    t.case(
        "decorator fn の、包んだ関数の引数と、大文字と小文字だけが違う引数",
        || {
            assert_diagnostics(
                "decorator fn twice(next: fn, Next: int) {\n  next();\n}\n",
                &[spans(RIVAL, 1, 30, 4)],
            );
        },
    );
    t.case(
        "decorator fn の、包んだ関数の引数と、_ だけが違う、残りの引数",
        || {
            assert_diagnostics(
                "decorator fn twice(next: fn, ...ne_xt: int) {\n  next();\n}\n",
                &[spans(RIVAL, 1, 33, 5)],
            );
        },
    );
    t.case(
        "union の、同じ名前のアームに、RES_REQ12 はない（UNION_REQ1 になる）",
        || {
            assert_diagnostics(
                "union U {\n  A: 1;\n  A: 2;\n}\n",
                &[spans(MEMBER, 3, 3, 1)],
            );
        },
    );
    t.case(
        "union の、大文字と小文字だけが違うアーム",
        || {
            assert_diagnostics(
                "union U {\n  Ready: int;\n  ready: string;\n}\n",
                &[spans(RIVAL, 3, 3, 5)],
            );
        },
    );
    t.case("union の、_ だけが違うアーム", || {
        assert_diagnostics(
            "union U {\n  NotFound: int;\n  Not_Found: string;\n}\n",
            &[spans(RIVAL, 3, 3, 9)],
        );
    });
    t.case("union のアームは、前に、同じ名前のアームがあっても、名前の違う、似たアームがあれば、診断になる", || {
            assert_diagnostics("union U {\n  A: 1;\n  a: 2;\n  A: 3;\n}\n", &[spans(RIVAL, 3, 3, 1), spans(RIVAL, 4, 3, 1), spans(MEMBER, 4, 3, 1)]);
        });
    t.case(
        "union の、名前だけのメンバーどうしは、比べない",
        || {
            assert_diagnostics(
                "union U {\n  Ready;\n  Ready;\n  ready;\n}\n",
                &[
                    spans(MISSING, 2, 3, 5),
                    spans(MISSING, 3, 3, 5),
                    spans(MISSING, 4, 3, 5),
                ],
            );
        },
    );
    t.case(
        "union の、名前だけのメンバーは、アームの相手にしない",
        || {
            assert_diagnostics(
                "union U {\n  Ready;\n  ready: int;\n}\n",
                &[spans(MEMBER, 1, 7, 1), spans(MISSING, 2, 3, 5)],
            );
        },
    );
    t.case(
        "union のアームに、その場で書いた model の、フィールドどうし",
        || {
            assert_diagnostics(
                "union U {\n  A: { id: int; };\n  B: { id: int; ID: int; };\n}\n",
                &[spans(RIVAL, 3, 17, 2)],
            );
        },
    );
    t.case(
        "union の、別のアームに、その場で書いた model のフィールドどうしは、比べない",
        || {
            assert_diagnostics(
                "union U {\n  A: { id: int; };\n  B: { id: int; };\n  C: { Id: int; };\n}\n",
                &[],
            );
        },
    );
    t.case(
        "union のアームの名前と、そのアームに書いた model のフィールドは、比べない",
        || {
            assert_diagnostics(
                "union U {\n  Ready: { ready: int; Ready: string; };\n}\n",
                &[spans(RIVAL, 2, 24, 5)],
            );
        },
    );
    t.case(
        "分類の、同じ名前のケースに、RES_REQ12 はない",
        || {
            assert_diagnostics(
                "classify Size of Order {\n  Big;\n  Big;\n}\n",
                &[spans(MISSING, 1, 18, 5)],
            );
        },
    );
    t.case(
        "分類の、大文字と小文字だけが違うケース",
        || {
            assert_diagnostics(
                "classify Size of Order {\n  Big;\n  big;\n}\n",
                &[spans(MISSING, 1, 18, 5), spans(RIVAL, 3, 3, 3)],
            );
        },
    );
    t.case("分類の、_ だけが違うケース", || {
        assert_diagnostics(
            "classify Size of Order {\n  TooBig;\n  Small;\n  Too_Big;\n}\n",
            &[spans(MISSING, 1, 18, 5), spans(RIVAL, 4, 3, 7)],
        );
    });
    t.case("別の宣言の名前どうしは、比べない", || {
            assert_diagnostics("model A { id: int; }\nmodel B { ID: int; }\nfn f(id: int);\nfn g(Id: int);\nexception E(i_d: int);\n", &[]);
        });
    t.case(
        "種類の違う名前どうしは、比べない: 宣言の名前と、その中の名前",
        || {
            assert_diagnostics("model order { Order: int; }\nfn place(Place: int);\n", &[]);
        },
    );
    t.case("override の名前は、比べない（元にない名前は、TYPE_REQ10。何も変えない override は、TYPE_REQ15）", || {
            assert_diagnostics("model A { first: int; }\nmodel B extends A {\n  second: int;\n  override Second;\n  override first;\n  override First: never;\n}\n", &[spans(INHERIT, 4, 12, 6), spans(SHAPE, 5, 12, 5), spans(INHERIT, 6, 12, 5)]);
        });
    t.case(
            "配線の本体の `val` の名前: 引数、同じブロックの前の `val`、外のブロックの `val` と重なる。診断は、名前一つに、一つ",
            || {
                assert_eq!(
                    marked("fn g(): int;\nfn f(userId: int, xs: int[]) {\n  val user_id = g();\n  val USERID = g();\n  val total = g();\n  for (val x of xs) {\n    val Total = g();\n  }\n}\n"),
                    marks(&[("RES_REQ12", "user_id"), ("RES_REQ12", "USERID"), ("RES_REQ12", "Total")]),
                );
            },
        );
    t.case(
            "`for` の変数と `catch` の名前も、比べ、相手にもなる。`decorator fn` の、包んだ関数の引数と、例外の本体の引数も、相手",
            || {
                assert_eq!(
                    marked("exception Lost;\nfn g(): int throws Lost;\nfn f(items: int[], err: int) {\n  for (val Items of items) {\n    val ITEMS = g();\n  }\n  try {\n    g();\n  } catch (Err) {\n    val ERR = g();\n  }\n}\ndecorator fn w(next: fn, ...more: int) {\n  val Next = g();\n  val MORE = g();\n  next();\n}\nmodel Shape { n: int; }\nexception Bad(code: int): Shape {\n  val Code = g();\n  return { n: Code };\n}\n"),
                    marks(&[("RES_REQ12", "Items"), ("RES_REQ12", "ITEMS"), ("RES_REQ12", "Err"), ("RES_REQ12", "ERR"), ("RES_REQ12", "Next"), ("RES_REQ12", "MORE"), ("RES_REQ12", "Code")]),
                );
            },
        );
    t.case(
            "見えていない名前とは、重ならない: 並んだブロック、`disjoint` の別のアーム、`try` のブロックと `catch`、後ろの `val`、閉じたブロックの `val` と `catch` の名前",
            || {
                assert_eq!(
                    marked("exception Lost;\nfn g(): int throws Lost;\nfn f(items: int[]) {\n  for (val item of items) {\n    val total = g();\n  }\n  for (val Item of items) {\n    val Total = g();\n  }\n  disjoint {\n    {\n      val left = g();\n    }\n    {\n      val Left = g();\n    }\n  }\n  try {\n    val got = g();\n  } catch (Got) {\n    g();\n  }\n  val GOT = g();\n  val TOTAL = g();\n  val LEFT = g();\n  val ITEM = g();\n}\n"),
                    marks(&[]),
                );
            },
        );
}
