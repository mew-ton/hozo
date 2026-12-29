//! `Requirement.ANALYZER_REQ44` のケース。

use super::*;

pub(super) fn analyzer_req44(t: &mut Suite) {
    // 行ごとの、`code` の診断の、始まりの桁と、長さ
    fn found(content: &str, code: &str) -> Vec<(i64, i64, i64)> {
        parse_with(&[(PATH, content)], &[])
            .iter()
            .filter(|d| d.code == code)
            .map(|d| {
                let range = d.range.as_ref().expect("a range");
                (
                    range.start.line,
                    range.start.col,
                    range.end.col - range.start.col,
                )
            })
            .collect()
    }
    type Spots = Vec<(i64, i64, i64)>;
    let cases: Vec<(&str, &str, Spots)> = vec![
            (
                "対象が二つ以上: state を指さない型の式それぞれ。位置は、最初の字句",
                "classify C of carts, M, find, M[], list<M>, token { A; }",
                vec![(19, 24, 1), (19, 27, 4), (19, 33, 1), (19, 38, 4)],
            ),
            (
                "対象が二つ以上: 前に書いた型の式と、同じ state を指すもの",
                "classify C of carts, token, carts, a.carts { A; }",
                vec![(19, 31, 5), (19, 38, 7)],
            ),
            (
                "対象が一つ: 名前だけで、状態の分類を指すもの。値の分類と、op の分類を指すものは、`CLS_REQ3` にしない",
                "classify V of M { A; }\n  classify S of carts { A; }\n  classify C of V { A; }\n  classify D of S { A; }\n  classify E of V? { A; }\n  classify W of carts, token { A; }\n  classify F of W { A; }\n  classify O of find { A; }\n  classify G of O { A; }\n  classify P of M, N { A; }\n  classify H of P { A; }",
                vec![(22, 17, 1), (25, 17, 1), (28, 17, 1), (28, 20, 1), (29, 17, 1)],
            ),
            (
                "別の名前空間の state は、対象が一つでも、二つ以上でも",
                "classify C of b.far { A; }\n  classify D of carts, b.far { A; }",
                vec![(19, 17, 5), (20, 24, 5)],
            ),
            (
                "一つの型の式が、二つの行に当たっても、診断は一つ",
                "classify C of b.far, b.far { A; }",
                vec![(19, 17, 5), (19, 24, 5)],
            ),
            (
                "対象が一つなら、state、型、fn は、診断にしない。`never` と `any exception` も",
                "classify C of carts { A; }\n  classify D of M[] { A; }\n  classify E of find { A; }\n  classify F of never { A; }\n  classify G of any exception { A; }\n  classify H of carts, token { A; }",
                vec![],
            ),
            (
                "指す宣言が一つに決まらない名前だけの型の式は、診断にしない。名前だけでなければ、する",
                "classify C of carts, Nope, Nope[] { A; }",
                vec![(19, 30, 4)],
            ),
            (
                "名前空間を指す名前と、宣言の先を辿る名前は、どの宣言も指さない名前として、表に当てる",
                "classify C of carts, b, M.id { A; }",
                vec![(19, 24, 1), (19, 27, 4)],
            ),
        ];
    for (name, written, want) in cases {
        t.case(name, || {
            assert_eq!(found(&classified(written), SUBJECT), want);
        });
    }
    t.case("頭に誤りのある宣言を指す名前だけの型の式は、診断にしない", || {
            assert_eq!(
                found("state ok: single<string>;\nstate broken single<string>;\nclassify C of ok, broken { A; }\n", SUBJECT),
                []
            );
        });
    t.case("値の分類、op の分類、`of never`、`of any exception` の classify を、名前だけで書いた対象は、`RES_REQ4`", || {
            let spec = "model M { }\nfn find(): M?;\nclassify V of M { A; }\nclassify O of find { A; }\nclassify N of never { A; }\nclassify X of any exception { A; }\nclassify C1 of V { A; }\nclassify C2 of O { A; }\nclassify C3 of N { A; }\nclassify C4 of X { A; }\n";
            assert_eq!(found(spec, REJECTED), [(7, 16, 1), (8, 16, 1), (9, 16, 1), (10, 16, 1)]);
            assert_eq!(found(spec, SUBJECT), []);
        });
    t.case(
        "頭に誤りのある classify を、名前だけで書いた対象は、診断にしない",
        || {
            let spec = "state s: single<string>;\nclassify B s { A; }\nclassify C of B { A; }\n";
            assert_eq!(found(spec, REJECTED), []);
            assert_eq!(found(spec, SUBJECT), []);
        },
    );
    t.case("同じ名前の classify が、いくつもあれば、状態の分類かは、先頭に書いたもので決まる", || {
            let spec = "state s: single<string>;\nmodel M { }\nclassify X of M { A; }\nclassify X of s { A; }\nclassify Y of s { A; }\nclassify Y of M { A; }\nclassify C of X { A; }\nclassify D of Y { A; }\n";
            assert_eq!(found(spec, REJECTED), [(7, 15, 1)]);
            assert_eq!(found(spec, SUBJECT), [(8, 15, 1)]);
        });
    t.case("`RES_REQ2` の診断のある名前だけの型の式は、診断にしない", || {
            let spec = "namespace a {\n  fn x(): void;\n  namespace x { state Y: single<string>; }\n}\nnamespace b {\n  state t: single<string>;\n  classify C of t, a.x.Y { A; }\n}\n";
            assert_eq!(found(spec, AMBIGUOUS), [(7, 20, 5)]);
            assert_eq!(found(spec, SUBJECT), []);
        });
    t.case("ファイルの直下の state は、名前空間の classify と、違う所に書いた state", || {
            assert_eq!(
                found("state top: single<string>;\nnamespace a {\n  classify C of top { A; }\n}\nclassify D of top { A; }\n", SUBJECT),
                [(3, 17, 3)]
            );
        });
    t.case("同じ名前の宣言が、いくつもあれば、名前の指す宣言は、先頭に書いたもの", || {
            assert_eq!(
                found("state s: single<string>;\nmodel s { }\nmodel t { }\nstate t: single<string>;\nstate u: single<string>;\nclassify C of u, s, t { A; }\n", SUBJECT),
                [(6, 21, 1)]
            );
        });
    t.case(
            "語彙のファイルの classify も、見る。診断の並びは、exception の形の診断の後ろで、ファイルの順、宣言の順、書いた順",
            || {
                let got = parse_with(
                    &[(PATH, "model M { }\nmodel N { }\nnamespace a { classify P of M, N { A; } }\nclassify Q of N, M { A; }\nexception X: string { return \"x\"; }\n")],
                    &[(HTTP, "namespace http { model R { } classify V of R, R { A; } }\n")],
                );
                let found: Vec<(&str, Option<&str>, i64, i64)> = got
                    .iter()
                    .map(|d| {
                        let start = &d.range.as_ref().expect("a range").start;
                        (d.code.as_str(), d.file.as_deref(), start.line, start.col)
                    })
                    .collect();
                assert_eq!(
                    found,
                    [
                        (SHAPED, Some(PATH), 5, 14),
                        (SUBJECT, Some(PATH), 4, 15),
                        (SUBJECT, Some(PATH), 4, 18),
                        (SUBJECT, Some(PATH), 3, 29),
                        (SUBJECT, Some(PATH), 3, 32),
                        (SUBJECT, Some(HTTP), 1, 44),
                        (SUBJECT, Some(HTTP), 1, 47),
                    ]
                );
            },
        );
    t.case(
        "診断は、重さが error で、メッセージを持つ",
        || {
            let got = parse_with(
                &[(
                    PATH,
                    "model M { }\nmodel N { }\nclassify C of M, N { A; }\n",
                )],
                &[],
            );
            assert_eq!(got.len(), 2, "{got:?}");
            assert!(got.iter().all(|d| d.severity == Severity::Error
                && d.code == SUBJECT
                && !d.message.is_empty()));
        },
    );
}
