use super::*;

pub(super) fn cases(t: &mut Suite) {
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
