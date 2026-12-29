//! `Requirement.ANALYZER_REQ19` から `Requirement.ANALYZER_REQ20` までのケース。

use super::*;

pub(super) fn analyzer_req19(t: &mut Suite) {
    t.case(
        "大文字と小文字だけが違う名前の、後の宣言の名前に、診断一つ",
        || {
            assert_diagnostics(
                "namespace a {\n  model Order { x: int; }\n  model order { x: int; }\n}\n",
                &[spans(ALIKE, 3, 9, 5)],
            );
        },
    );
    t.case("_ だけが違う名前", || {
        assert_diagnostics(
            "namespace a {\n  fn get_user();\n  fn getUser();\n}\n",
            &[spans(ALIKE, 3, 6, 7)],
        );
    });
    t.case("似た名前のない仕様に、診断はない", || {
            assert_diagnostics(
                "namespace a {\n  model Order { x: int; }\n  model OrderItem { x: int; }\n  fn place();\n}\n",
                &[],
            );
        });
    t.case(
            "組の違う宣言は、比べない: 型の位置に書く名前と、呼ぶ、付ける、読む名前",
            || {
                assert_diagnostics(
                    "namespace a {\n  model Order { x: int; }\n  fn order();\n  exception Gone;\n  state gone: int;\n}\n",
                    &[],
                );
            },
        );
    t.case(
            "同じ組なら、宣言の種類が違っても、比べる",
            || {
                assert_diagnostics(
                    "namespace a {\n  model Order { x: int; }\n  exception ORDER;\n  state users: list<string>;\n  fn Users();\n  decorator u_sers for state;\n}\n",
                    &[
                        spans(ALIKE, 3, 13, 5),
                        spans(ALIKE, 5, 6, 5),
                        spans(ALIKE, 6, 13, 6),
                    ],
                );
            },
        );
    t.case(
            "別のスコープの、似た名前に、診断はない",
            || {
                assert_diagnostics(
                    "model ORDER { x: int; }\nnamespace a {\n  model Order { x: int; }\n  namespace sub {\n    model order { x: int; }\n  }\n}\nnamespace b {\n  model Order_ { x: int; }\n}\n",
                    &[],
                );
            },
        );
    t.case("グローバルの、似た名前", || {
        assert_diagnostics(
            "decorator gMark for state;\ndecorator g_mark for state;\n",
            &[spans(ALIKE, 2, 11, 6)],
        );
    });
    t.case(
            "二つに分けて書いた、同じ名前空間の宣言は、一つのスコープ",
            || {
                assert_diagnostics(
                    "namespace a.b {\n  model Order { x: int; }\n}\nnamespace a {\n  namespace b {\n    model order { x: int; }\n  }\n}\n",
                    &[spans(ALIKE, 6, 11, 5)],
                );
            },
        );
    t.case(
        "二つのファイルの、似た名前は、後のファイルの宣言",
        || {
            assert_files(
                &[
                    (
                        "spec/z.hozo",
                        "namespace a {\n  model Order { x: int; }\n}\n",
                    ),
                    (PATH, "namespace a {\n\n  model order { x: int; }\n}\n"),
                ],
                &[spans(ALIKE, 3, 9, 5)],
            );
        },
    );
    t.case("三つあれば、二つ目と、三つ目", || {
        assert_diagnostics(
            "namespace a {\n  fn a_b();\n  fn aB();\n  fn AB();\n}\n",
            &[spans(ALIKE, 3, 6, 2), spans(ALIKE, 4, 6, 2)],
        );
    });
    t.case(
        "同じ名前の宣言は、RES_REQ6 だけ: RES_REQ11 を、重ねない",
        || {
            assert_diagnostics(
                "namespace a {\n  model Order { x: int; }\n  model Order { y: int; }\n}\n",
                &[spans(DUP, 3, 9, 5)],
            );
        },
    );
    t.case(
            "同じ名前の、前の宣言がある宣言は、似た名前の、前の宣言もあっても、RES_REQ6 だけ",
            || {
                assert_diagnostics(
                    "namespace a {\n  model Order { x: int; }\n  model order { x: int; }\n  model order { y: int; }\n}\n",
                    &[spans(ALIKE, 3, 9, 5), spans(DUP, 4, 9, 5)],
                );
            },
        );
    t.case(
        "RES_REQ6 になった宣言も、比べる相手になる",
        || {
            // fn Order は、model Order と同じ名前で RES_REQ6。fn ORDER は、fn Order と、似た名前。
            assert_diagnostics(
                "namespace a {\n  model Order { x: int; }\n  fn Order();\n  fn ORDER();\n}\n",
                &[spans(DUP, 3, 6, 5), spans(ALIKE, 4, 6, 5)],
            );
        },
    );
    let marks = (
        WEB,
        "decorator gMark for state;\nnamespace web {\n  model Page { x: int; }\n}\n",
    );
    t.case(
        "語彙の宣言と、似た名前の、仕様の宣言は、仕様の宣言の名前",
        || {
            assert_with(
                &[(PATH, "\ndecorator g_mark for state;\n")],
                &[marks],
                &[spans(ALIKE, 2, 11, 6)],
            );
        },
    );
    t.case(
        "語彙の宣言と、似た名前の、仕様の宣言は、ファイルの、最初の宣言でも、当たる",
        || {
            assert_with(
                &[(PATH, "namespace web {\n  exception page;\n}\n")],
                &[marks],
                &[spans(CLAIM, 1, 11, 3), spans(ALIKE, 2, 13, 4)],
            );
        },
    );
    t.case(
        "語彙の宣言と、組の違う、似た名前の、仕様の宣言に、診断はない",
        || {
            assert_with(&[(PATH, "model g_mark { x: int; }\n")], &[marks], &[]);
        },
    );
    t.case(
        "語彙の宣言と同じ名前の宣言が、同じ仕様にあっても、似た名前の宣言は、診断になる",
        || {
            assert_with(
                &[(
                    PATH,
                    "model gMark { x: int; }\ndecorator g_mark for state;\n",
                )],
                &[marks],
                &[spans(DUP, 1, 7, 5), spans(ALIKE, 2, 11, 6)],
            );
        },
    );
    t.case(
        "語彙の宣言どうしの、似た名前は、後の語彙の宣言の名前。仕様の宣言とは、比べない",
        || {
            assert_with(
                &[(PATH, "decorator G_MARK for state;\n")],
                &[marks, (HTTP, "\ndecorator gmark for state;\n")],
                &[
                    in_file(spans(ALIKE, 2, 11, 5), HTTP),
                    spans(ALIKE, 1, 11, 6),
                ],
            );
        },
    );
    t.case(
        "一つの語彙のファイルの中の、似た名前は、後の宣言",
        || {
            assert_with(
                &[],
                &[(
                    HTTP,
                    "namespace http {\n  fn get();\n  decorator GET for state;\n}\n",
                )],
                &[in_file(spans(ALIKE, 3, 13, 3), HTTP)],
            );
        },
    );
    t.case(
        "語彙の宣言どうしの、同じ名前は、NS_REQ3 だけ: RES_REQ11 を、重ねない",
        || {
            assert_with(
                &[],
                &[(HTTP, "namespace http {\n  fn get();\n  fn get();\n}\n")],
                &[in_file(spans(VOC, 3, 6, 3), HTTP)],
            );
        },
    );
    t.case(
            "返す並びは、問いごとに、仕様、語彙の順: 同じ名前、語彙の同じ名前、核の名前、似た名前",
            || {
                let got = parse_with(
                    &[(
                        PATH,
                        "model list { x: int; }\nmodel A { x: int; }\nmodel a { x: int; }\nmodel A { y: int; }\n",
                    )],
                    &[(
                        HTTP,
                        "namespace http {\n  model time { x: int; }\n  fn b();\n  fn B();\n  fn b();\n}\n",
                    )],
                );
                let got: Vec<(&str, Option<&str>)> = got
                    .iter()
                    .map(|d| (d.code.as_str(), d.file.as_deref()))
                    .collect();
                assert_eq!(
                    got,
                    vec![
                        (DUP, Some(PATH)),
                        (VOC, Some(HTTP)),
                        (CORE, Some(PATH)),
                        (CORE, Some(HTTP)),
                        (ALIKE, Some(PATH)),
                        (ALIKE, Some(HTTP)),
                    ]
                );
            },
        );
    t.case(
            "畳んで比べる: 大文字を小文字にし、すべての _ を除く",
            || {
                assert_diagnostics(
                    "namespace a {\n  fn __a__B_();\n  fn ab();\n  fn a_1B2();\n  fn a1b2();\n  fn _();\n  fn __();\n}\n",
                    &[
                        spans(ALIKE, 3, 6, 2),
                        spans(ALIKE, 5, 6, 4),
                        spans(ALIKE, 7, 6, 2),
                    ],
                );
            },
        );
    t.case(
        "前後と間の _ だけが違う、三つ目の名前",
        || {
            assert_diagnostics(
                "namespace a {\n  fn get_user();\n  fn getUser();\n  fn _get__user_();\n}\n",
                &[spans(ALIKE, 3, 6, 7), spans(ALIKE, 4, 6, 11)],
            );
        },
    );
    t.case(
            "型の位置に書く名前の組: model、scalar、union、exception、classify",
            || {
                assert_diagnostics(
                    "namespace a {\n  model Order { x: int; }\n  scalar Email extends string;\n  union Result { Failed: Order; }\n  exception Gone;\n  classify Size of Order { Small; }\n  exception ORDER;\n  model e_mail { x: int; }\n  model result_ { x: int; }\n  scalar gone extends string;\n  exception SIZE;\n}\n",
                    &[
                        spans(ALIKE, 7, 13, 5),
                        spans(ALIKE, 8, 9, 6),
                        spans(ALIKE, 9, 9, 7),
                        spans(ALIKE, 10, 10, 4),
                        spans(ALIKE, 11, 13, 4),
                    ],
                );
            },
        );
    t.case(
            "呼ぶ、付ける、読む名前の組: state、ambient、fn、read fn、effect fn、decorator",
            || {
                assert_diagnostics(
                    "namespace a {\n  model User { x: int; }\n  state users: list<User>;\n  ambient label: string;\n  fn ping();\n  read fn all(): User[] reads users;\n  effect fn add(user: User): effects users.post;\n  decorator mark for model;\n  decorator Users for state;\n  fn LABEL();\n  state p_ing: int;\n  ambient A_LL: int;\n  decorator a_d_d for state;\n  fn MARK();\n}\n",
                    &[
                        spans(ALIKE, 9, 13, 5),
                        spans(ALIKE, 10, 6, 5),
                        spans(ALIKE, 11, 9, 5),
                        spans(ALIKE, 12, 11, 4),
                        spans(ALIKE, 13, 13, 5),
                        spans(ALIKE, 14, 6, 4),
                    ],
                );
            },
        );
    t.case(
        "語彙に、同じ名前の宣言と、似た名前の宣言があれば、仕様の宣言は、RES_REQ6 だけ",
        || {
            assert_with(
                &[(PATH, "namespace a {\n  model X { y: int; }\n}\n")],
                &[(
                    HTTP,
                    "namespace a {\n  model X { x: int; }\n  model x { x: int; }\n}\n",
                )],
                &[
                    in_file(spans(ALIKE, 3, 9, 1), HTTP),
                    spans(CLAIM, 1, 11, 1),
                    spans(DUP, 2, 9, 1),
                ],
            );
        },
    );
    t.case(
        "診断は、重さが error で、ファイルは、宣言のファイル",
        || {
            let got = parse_with(&[(PATH, "fn gMark();\nfn g_mark();\n")], &[]);
            assert_eq!(got.len(), 1, "{got:?}");
            assert_eq!(got[0].severity, Severity::Error);
            assert_eq!(got[0].code, ALIKE);
            assert_eq!(got[0].file.as_deref(), Some(PATH));
            assert!(!got[0].message.is_empty());
        },
    );
}

pub(super) fn analyzer_req20(t: &mut Suite) {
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
    t.case(
            "`match` のアームのブロックの中も、見る: 文の `match`、`val` と `return` の値、入れる値、集める値。`val` の値の中では、その `val` の名前は、まだ見えていない",
            || {
                assert_eq!(
                    marked("model M { n: int; }\nclassify K of M { A; B; }\nfn g(): int;\nfn f(m: M, userId: int): int {\n  match (m by K) {\n    A => { val user_id = g(); };\n    else => { val USERID = g(); };\n  };\n  val held = match (m by K) { A => { val UserId = g(); val HELD = g(); return 1; }; else => 2; };\n  val out: int;\n  out = match (m by K) { A => { val Out = g(); return 1; }; else => 2; };\n  val all: int[];\n  all collect match (m by K) { A => { val All = g(); return 1; }; else => 2; };\n  return match (m by K) { A => { val Held = g(); return 1; }; else => 2; };\n}\n"),
                    marks(&[("RES_REQ12", "user_id"), ("RES_REQ12", "USERID"), ("RES_REQ12", "UserId"), ("RES_REQ12", "Out"), ("RES_REQ12", "All"), ("RES_REQ12", "Held")]),
                );
            },
        );
    t.case(
            "見えている名前か、包んだ関数の引数に、同じ名前があれば、当たらない",
            || {
                assert_eq!(
                    marked("fn g(): int;\nfn f(n: int) {\n  val N = g();\n  val n = g();\n}\ndecorator fn w(next: fn, Next: int) {\n  val next = g();\n  next();\n}\n"),
                    marks(&[("RES_REQ12", "N"), ("RES_REQ12", "Next")]),
                );
            },
        );
    t.case(
            "アームの形の `catch` の中と、一文のアームの `disjoint` の中も、見る。`,` で並べた `val` の名前どうしは、比べない",
            || {
                assert_eq!(
                    marked("exception Lost;\nclassify K of any exception { A: any exception as Lost; B: any exception as else; }\nfn g(): int throws Lost;\nfn f(items: int[], err: int) {\n  try {\n    g();\n  } catch (Err by K) {\n    A => { val ERR = g(); };\n    else => { val e_r_r = g(); };\n  }\n  disjoint {\n    for (val Items of items) { g(); }\n    g();\n  }\n  val one: int, ONE: int, I_tems: int;\n  val On_e = g();\n}\n"),
                    marks(&[("RES_REQ12", "Err"), ("RES_REQ12", "ERR"), ("RES_REQ12", "e_r_r"), ("RES_REQ12", "Items"), ("RES_REQ12", "I_tems"), ("RES_REQ12", "On_e")]),
                );
            },
        );
    t.case("語彙のファイルの宣言の、配線の本体の名前と、受け継ぐフィールドも、見る", || {
            assert_with(
                &[],
                &[(HTTP, "namespace http {\n  fn g(): int;\n  fn f(userId: int) {\n    val user_id = g();\n  }\n  model B { createdAt: int; }\n  model D extends B { created_at: int; }\n}\n")],
                &[in_file(spans("RES_REQ12", 4, 9, 7), HTTP), in_file(spans("RES_REQ12", 7, 23, 10), HTTP)],
            );
        });
    t.case(
        "誤りのあるフィールドの名前は、比べない",
        || {
            assert_diagnostics(
                "model M {\n  id: int;\n  ID int;\n  name: string;\n}\n",
                &[on_line(SYN, 3)],
            );
        },
    );
    t.case(
        "誤りのあるフィールドの後ろのフィールドは、前の、誤りのないフィールドと比べる",
        || {
            assert_diagnostics(
                "model M {\n  id: int;\n  first second: int;\n  Id: int;\n}\n",
                &[on_line(SYN, 3), spans(RIVAL, 4, 3, 2)],
            );
        },
    );
    t.case("語彙のファイルの宣言の中の名前も、診断になる", || {
            assert_with(
                &[],
                &[(
                    HTTP,
                    "namespace http {\n  model Page {\n    id: int;\n    Id: int;\n  }\n  decorator fn get(path: string, Path: string);\n}\n",
                )],
                &[
                    in_file(spans(RIVAL, 4, 5, 2), HTTP),
                    in_file(spans(RIVAL, 6, 34, 4), HTTP),
                ],
            );
        });
    t.case(
        "仕様の宣言の中の名前と、語彙の宣言の中の名前は、比べない",
        || {
            assert_with(
                &[(PATH, "model Page { ID: int; }\n")],
                &[(HTTP, "model Page { id: int; }\n")],
                &[spans(DUP, 1, 7, 4)],
            );
        },
    );
    t.case(
            "返す並びは、構文の誤り（仕様、語彙の順）の後ろに、名前の誤り（問いごとに、仕様、語彙の順）: 宣言の中の名前の重なりは、同じ名前の後ろ",
            || {
                let got = parse_with(
                    &[
                        (
                            PATH,
                            "model M { id: int; ID: int; }\nbind s other.*;\nmodel M { x: int; }\n",
                        ),
                        ("spec/b.hozo", "fn f(a: int, a: int);\nbind s other.*;\n"),
                    ],
                    &[(
                        HTTP,
                        "namespace http {\n  fn get(a: int, A: int);\n  bind s other.*;\n  fn get();\n}\n",
                    )],
                );
                let got: Vec<(&str, Option<&str>)> = got
                    .iter()
                    .map(|d| (d.code.as_str(), d.file.as_deref()))
                    .collect();
                assert_eq!(
                    got,
                    vec![
                        (SYN, Some(PATH)),
                        (SYN, Some("spec/b.hozo")),
                        (SYN, Some(HTTP)),
                        (DUP, Some(PATH)),
                        (VOC, Some(HTTP)),
                        (RIVAL, Some(PATH)),
                        (RIVAL, Some("spec/b.hozo")),
                        (RIVAL, Some(HTTP)),
                    ]
                );
            },
        );
    t.case(
        "構文の誤りは、ファイルをまたいで、段の順に並ぶ: 名前空間の頭、宣言の頭、配線の本体",
        || {
            let got = parse_with(
                &[
                    (PATH, "fn f(): void {\n  val = 1;\n}\nmodel 1 { }\n"),
                    ("spec/b.hozo", "namespace 1 { }\n"),
                ],
                &[],
            );
            let got: Vec<(&str, Option<&str>, Option<i64>)> = got
                .iter()
                .map(|d| {
                    (
                        d.code.as_str(),
                        d.file.as_deref(),
                        d.range.as_ref().map(|range| range.start.line),
                    )
                })
                .collect();
            assert_eq!(
                got,
                vec![
                    (SYN, Some("spec/b.hozo"), Some(1)),
                    (SYN, Some(PATH), Some(4)),
                    (SYN, Some(PATH), Some(2)),
                ]
            );
        },
    );
    t.case(
        "診断は、重さが error で、ファイルは、渡したパス",
        || {
            let got = parse_with(&[(PATH, "fn f(a: int, a: int);\n")], &[]);
            assert_eq!(got.len(), 1, "{got:?}");
            assert_eq!(got[0].severity, Severity::Error);
            assert_eq!(got[0].code, RIVAL);
            assert_eq!(got[0].file.as_deref(), Some(PATH));
            assert!(!got[0].message.is_empty());
        },
    );
    t.case(
        "前の引数の、最初でない引数と重なる引数",
        || {
            assert_diagnostics(
                "fn f(name: int, userId: int, age: int, user_Id: int);\n",
                &[at(RIVAL, "user_Id")],
            );
        },
    );
    t.case(
        "畳んだ名前が、前の引数のどれとも違う引数に、RES_REQ12 はない",
        || {
            assert_diagnostics(
                "fn f(user: int, id: int, userIds: int, userId: int);\n",
                &[],
            );
        },
    );
    t.case(
        "分類の、畳んだ名前が、前のケースのどれとも違うケースに、RES_REQ12 はない",
        || {
            assert_diagnostics(
                "classify Size of Order {\n  Large;\n  Smaller;\n  Small;\n}\n",
                &[spans(MISSING, 1, 18, 5)],
            );
        },
    );
    t.case(
        "decorator fn の、包んだ関数の引数と同じ名前でも、前の引数に、同じ名前があれば、診断になる",
        || {
            assert_diagnostics(
                "decorator fn twice(next: fn, next: int, next: int) {\n  next();\n}\n",
                &[spans("DEC_REQ24", 1, 20, 4), spans(RIVAL, 1, 41, 4)],
            );
        },
    );
    t.case(
            "decorator fn の、包んだ関数の引数と同じ名前で、前の引数が、畳んだ名前の違うものだけなら、RES_REQ12 はない",
            || {
                assert_diagnostics(
                    "decorator fn twice(next: fn, count: int, next: int) {\n  next();\n}\n",
                    &[spans("DEC_REQ24", 1, 20, 4)],
                );
            },
        );
}
