//! `Requirement.ANALYZER_REQ22` のケース。

use super::*;

pub(super) fn analyzer_req22(t: &mut Suite) {
    t.case("配線の本体の `val` の型の式も、同じ", || {
            assert_diagnostics("namespace a {\n  fn x(): void;\n  namespace x { model Y { id: string; } }\n}\nnamespace b {\n  fn f(n: int) {\n    val y: a.x.Y = n;\n  }\n}\n", &[spans(AMBIGUOUS, 7, 12, 5)]);
        });
    t.case("修飾した名前の、途中までが、名前空間の名前でも、宣言でもある", || {
            assert_diagnostics("namespace a {\n  fn x(): void;\n  namespace x { model Y { id: string; } }\n}\nnamespace b {\n  fn f(): a.x.Y;\n}\n", &[spans(AMBIGUOUS, 6, 11, 5)]);
        });
    t.case("子の名前空間と、宣言の名前が違えば、診断はない", || {
            assert_diagnostics("namespace a {\n  fn y(): void;\n  namespace x { model Y { id: string; } }\n}\nnamespace b {\n  fn f(): a.x.Y;\n}\n", &[]);
        });
    t.case("名前空間のブロックを、修飾した名前で、宣言より前に書いても、同じ", || {
            assert_diagnostics("namespace a.x {\n  model Y { id: string; }\n}\nnamespace a {\n  state x: int;\n}\nmodel M { y: a.x.Y; }\n", &[spans(AMBIGUOUS, 7, 14, 5)]);
        });
    t.case("extends の後ろと、union の、名前だけのメンバー", || {
            assert_diagnostics("namespace a {\n  fn x(): void;\n  namespace x { exception Y; }\n}\nunion U {\n  a.x.Y;\n}\nmodel M extends a.x.Y { id: string; }\n", &[spans(AMBIGUOUS, 6, 3, 5), spans(AMBIGUOUS, 8, 17, 5)]);
        });
    t.case("途中の、二つ目より後ろの要素でも、同じ", || {
            assert_diagnostics("namespace a.b {\n  state c: int;\n  namespace c { model Y { id: string; } }\n}\nmodel M { y: a.b.c.Y; }\n", &[spans(AMBIGUOUS, 5, 14, 7)]);
        });
    t.case("名前の全体が、名前空間の名前でも、宣言でもある", || {
            assert_diagnostics("namespace a {\n  model X { id: string; }\n  namespace X { model Y { id: string; } }\n}\nmodel M { v: a.X; }\n", &[spans(AMBIGUOUS, 5, 14, 3)]);
        });
    t.case("途中までが、名前空間の名前でも、宣言でもあれば、最後の要素の宣言がなくても、RES_REQ2", || {
            assert_diagnostics("namespace a {\n  fn x(): void;\n  namespace x { model Y { id: string; } }\n}\nmodel M { v: a.x.Nope; }\n", &[spans(AMBIGUOUS, 5, 14, 8)]);
        });
    t.case("同じ名前を、二度書けば、診断は、二つ", || {
            assert_diagnostics("namespace a {\n  fn x(): void;\n  namespace x { model Y { id: string; } }\n}\nmodel M {\n  v: a.x.Y;\n  w: a.x.Y;\n}\n", &[spans(AMBIGUOUS, 6, 6, 5), spans(AMBIGUOUS, 7, 6, 5)]);
        });
    t.case("ほかの名前空間の、同じ名前の宣言では、曖昧にならない", || {
            assert_diagnostics("namespace a {\n  namespace x { model Y { id: string; } }\n}\nnamespace b {\n  fn x(): void;\n  fn f(): a.x.Y;\n}\nnamespace a.x {\n  fn x(): void;\n}\n", &[]);
        });
    t.case(
            "名前空間のブロックの名前の、前の要素だけの名前は、名前空間の名前でない: 同じ名前の宣言があっても、診断はない",
            || {
                assert_diagnostics(
                    "namespace a {\n  model b { id: string; }\n}\nnamespace a.b.c {\n  model T { id: string; }\n}\nmodel M { t: a.b.c.T; }\n",
                    &[],
                );
            },
        );
    t.case("節と、デコレータの適用に書いた名前でも、同じ", || {
            assert_diagnostics(
                "namespace a {\n  fn x(): void;\n  namespace x {\n    exception Y;\n    decorator mark for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\n  }\n}\n@a.x.mark\nfn f(): void throws a.x.Y;\n",
                &[spans(AMBIGUOUS, 8, 2, 8), spans(AMBIGUOUS, 9, 21, 5)],
            );
        });
    t.case("語彙の、名前空間と宣言でも、同じ", || {
            assert_with(
                &[(PATH, "model M { o: http.get.Options; }\n")],
                &[(
                    HTTP,
                    "namespace http {\n  fn get();\n  namespace get { model Options { id: string; } }\n  model Page { o: http.get.Options; }\n}\n",
                )],
                &[
                    in_file(spans(AMBIGUOUS, 4, 19, 16), HTTP),
                    spans(AMBIGUOUS, 1, 14, 16),
                ],
            );
        });
    t.case(
        "仕様の宣言と、語彙の名前空間でも、同じ",
        || {
            assert_with(
                &[(
                    PATH,
                    "namespace a {\n  fn x(): void;\n}\nmodel M { y: a.x.Y; }\n",
                )],
                &[(HTTP, "namespace a.x {\n  model Y { id: string; }\n}\n")],
                &[spans(AMBIGUOUS, 4, 14, 5)],
            );
        },
    );
    t.case("先頭の要素一つだけが、名前空間の名前でも、ファイルの直下の宣言でもあれば、名前空間として読む: 診断はない", || {
            assert_diagnostics("decorator error(code: string) for model;\nnamespace error {\n  classify Severity of boolean { Fatal: boolean as true; Light: boolean as false; }\n}\ndecorator fn guard(level: any case of error.Severity?);\n", &[]);
        });
    t.case("先頭の要素を、名前空間として読んで、その名前空間に宣言がなければ、RES_REQ2 でなく、RES_REQ1", || {
            assert_diagnostics("decorator error(code: string) for model;\nnamespace error {\n  model Info { id: string; }\n}\nmodel M { n: error.Nope; }\n", &[spans(MISSING, 5, 14, 10)]);
        });
    t.case("診断は、重さが error で、ファイルは、名前を書いたファイル", || {
            let got = parse_with(
                &[(
                    PATH,
                    "namespace a {\n  fn x(): void;\n  namespace x { model Y { id: string; } }\n}\nmodel M { y: a.x.Y; }\n",
                )],
                &[],
            );
            assert_eq!(got.len(), 1, "{got:?}");
            assert_eq!(got[0].severity, Severity::Error);
            assert_eq!(got[0].code, AMBIGUOUS);
            assert_eq!(got[0].file.as_deref(), Some(PATH));
            assert!(!got[0].message.is_empty());
        });
}
