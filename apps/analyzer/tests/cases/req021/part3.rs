use super::*;

pub(super) fn cases(t: &mut Suite) {
    // 修飾した名前の診断の位置は、書いた名前の字句の全体。修飾した名前の、位置を比べる入力は、ここに集める。
    let qualified: &[(&str, &str, &[Want])] = &[
            (
                "修飾した名前: 名前空間に、その宣言がない",
                "namespace a {\n  model A { id: string; }\n}\nmodel M {\n  x: a.Nope;\n}\n",
                &[spans(MISSING, 5, 6, 6)],
            ),
            (
                "修飾した名前: その名前空間がない",
                "model A { id: string; }\nmodel M {\n  x: nope.A;\n  y: a.b.A;\n}\n",
                &[spans(MISSING, 3, 6, 6), spans(MISSING, 4, 6, 5)],
            ),
            (
                "修飾した名前: 書いた所の名前空間からの、相対の名前は、ない",
                "namespace a {\n  namespace b {\n    model Inner { id: string; }\n  }\n  model M { x: b.Inner; }\n}\n",
                &[spans(MISSING, 5, 16, 7)],
            ),
            (
                "修飾した名前: 名前空間の名前の、後ろの要素だけでは、指せない",
                "namespace a.b {\n  model Inner { id: string; }\n  model M { x: b.Inner; }\n}\n",
                &[spans(MISSING, 3, 16, 7)],
            ),
            (
                "修飾した名前: extends の後ろ",
                "model M extends shop.Base { id: string; }\n",
                &[spans(MISSING, 1, 17, 9)],
            ),
            (
                "修飾した名前: union の、名前だけのメンバー",
                "union U {\n  shop.Offline;\n}\n",
                &[spans(MISSING, 2, 3, 12)],
            ),
            (
                "修飾した名前: デコレータの適用",
                "@db.table(\"orders\")\nmodel M {\n  @db.key id: string;\n}\n",
                &[spans(MISSING, 1, 2, 8), spans(MISSING, 3, 4, 6)],
            ),
            (
                "修飾した名前: 名前付きのデコレータの宣言の、「=」の後ろ",
                "decorator short = a.b();\n",
                &[spans(MISSING, 1, 19, 3)],
            ),
            (
                "修飾した名前: 説明のコメントの、文章のあるデコレータのタグ。位置は、コメントの中の、名前の部分",
                "/**\n * 説明\n * @note.context 文章\n */\nmodel M {\n  /** @db.note 文章 */\n  id: string;\n}\n",
                &[spans(MISSING, 3, 5, 12), spans(MISSING, 6, 8, 7)],
            ),
            (
                "修飾した名前: 節の要素",
                "fn f(): void throws shop.Gone reads shop.all effects shop.add { }\n",
                &[
                    spans(MISSING, 1, 21, 9),
                    spans(MISSING, 1, 37, 8),
                    spans(MISSING, 1, 54, 8),
                ],
            ),
            (
                "状態の名前と操作: 状態も、名前空間も、ない",
                "effect fn e(): effects nothing.post;\nfn f(): void effects nothing.put { }\ndecorator d(x: any effect on nothing.put) for state;\n",
                &[
                    spans(MISSING, 1, 24, 12),
                    spans(MISSING, 2, 22, 11),
                    spans(MISSING, 3, 30, 11),
                ],
            ),
            (
                "修飾した名前: 形の語の中",
                "state s: list<shop.Order>;\n",
                &[spans(MISSING, 1, 15, 10)],
            ),
        ];
    for (name, content, wants) in qualified {
        t.case(name, || assert_diagnostics(content, wants));
    }
    t.case("語彙のファイルの、節とデコレータの適用に書いた、宣言のない名前", || {
            assert_with(
                &[],
                &[(
                    HTTP,
                    "namespace http {\n  decorator fn get(): throws Nope;\n  @gone\n  model Page { id: string; }\n}\n",
                )],
                &[
                    in_file(spans(MISSING, 2, 30, 4), HTTP),
                    in_file(spans(MISSING, 3, 4, 4), HTTP),
                ],
            );
        });
    t.case(
        "仕様に書いたデコレータの適用は、語彙のデコレータも指す",
        || {
            assert_with(
                &[(PATH, "@http.get\nfn f();\n")],
                &[(HTTP, "namespace http {\n  decorator fn get();\n}\n")],
                &[],
            );
        },
    );
    t.case(
        "語彙のファイルに書いた、宣言のない名前",
        || {
            assert_with(
                &[],
                &[(HTTP, "namespace http {\n  model Page { x: Nope; }\n}\n")],
                &[in_file(spans(MISSING, 2, 19, 4), HTTP)],
            );
        },
    );
    t.case(
        "仕様に書いた名前は、語彙の宣言も指す: 修飾した名前",
        || {
            assert_with(
                &[(PATH, "model M { p: http.Page; }\n")],
                &[(HTTP, "namespace http {\n  model Page { id: string; }\n}\n")],
                &[],
            );
        },
    );
    t.case(
        "仕様に書いた名前は、語彙の宣言も指す: 語彙のファイルの直下の宣言",
        || {
            assert_with(
                &[(PATH, "namespace a {\n  model M { s: Shared; }\n}\n")],
                &[(WEB, "model Shared { id: string; }\n")],
                &[],
            );
        },
    );
    t.case(
        "語彙に書いた名前は、仕様の宣言も指す",
        || {
            assert_with(
                &[(PATH, "model Order { id: string; }\n")],
                &[(HTTP, "namespace http {\n  model Page { o: Order; }\n}\n")],
                &[],
            );
        },
    );
    t.case(
        "語彙に書いた名前は、ほかの語彙のファイルの宣言も指す",
        || {
            assert_with(
                &[],
                &[
                    (
                        HTTP,
                        "namespace http {\n  model Page { o: web.Frame; }\n}\n",
                    ),
                    (WEB, "namespace web {\n  model Frame { id: string; }\n}\n"),
                ],
                &[],
            );
        },
    );
    t.case("ほかの仕様のファイルの宣言を指す名前に、診断はない", || {
            assert_files(
                &[
                    (PATH, "namespace a {\n  model A { id: string; }\n}\nmodel Top { id: string; }\n"),
                    (
                        "spec/b.hozo",
                        "namespace a {\n  model B { a: A; t: Top; }\n}\nmodel C { a: a.A; t: Top; }\n",
                    ),
                ],
                &[],
            );
        });
    t.case(
        "返す並びは、名前空間のブロックの診断の後ろに、仕様に書いた名前、語彙に書いた名前",
        || {
            let got = parse_with(
                &[(
                    PATH,
                    "namespace http {\n}\nmodel M { x: Nope; }\nmodel M { y: int; }\n",
                )],
                &[(HTTP, "namespace http {\n  model Page { z: Gone; }\n}\n")],
            );
            let got: Vec<(&str, Option<&str>)> = got
                .iter()
                .map(|d| (d.code.as_str(), d.file.as_deref()))
                .collect();
            assert_eq!(
                got,
                vec![
                    (DUP, Some(PATH)),
                    (CLAIM, Some(PATH)),
                    (MISSING, Some(PATH)),
                    (MISSING, Some(HTTP)),
                ]
            );
        },
    );
    t.case(
        "診断は、重さが error で、ファイルは、名前を書いたファイル",
        || {
            let got = parse_with(&[(PATH, "model M { x: Nope; }\n")], &[]);
            assert_eq!(got.len(), 1, "{got:?}");
            assert_eq!(got[0].severity, Severity::Error);
            assert_eq!(got[0].code, MISSING);
            assert_eq!(got[0].file.as_deref(), Some(PATH));
            assert!(!got[0].message.is_empty());
        },
    );
    t.case(
            "宣言の前のデコレータの適用の名前: どの種類の宣言の前でも、探す",
            || {
                assert_diagnostics(
                    "@nope model M { id: int; }\n@nope scalar Email extends string;\n@nope union U { A: int; }\n@nope exception Gone;\n@nope classify K of boolean { A: boolean as true; B: boolean as false; }\n@nope state s: int;\n@nope fn f();\n@nope read fn all(): int reads rows;\n@nope effect fn add(): effects rows.post;\n@nope decorator d(x: int) for state;\n@nope decorator fn wrap();\n@nope decorator alias = plain(1);\n",
                    &[
                        spans(MISSING, 1, 2, 4),
                        spans(MISSING, 2, 2, 4),
                        spans(MISSING, 3, 2, 4),
                        spans(MISSING, 4, 2, 4),
                        spans(MISSING, 5, 2, 4),
                        spans(MISSING, 6, 2, 4),
                        spans(MISSING, 7, 2, 4),
                        spans(MISSING, 8, 2, 4),
                        spans(MISSING, 8, 32, 4),
                        spans(MISSING, 9, 2, 4),
                        spans(MISSING, 9, 32, 9),
                        spans(MISSING, 10, 2, 4),
                        spans(MISSING, 11, 2, 4),
                        spans(MISSING, 12, 2, 4),
                        spans(MISSING, 12, 25, 5),
                    ],
                );
            },
        );
    t.case(
            "decorator fn の節に書いた、引数でない名前は、探す: 引数の名前と、残りの引数の名前は、探さない",
            || {
                assert_diagnostics(
                    "decorator fn both(extra: any state?, ...more: any effect): reads logs, extra throws Busy effects more, add;\n",
                    &[at(MISSING, "logs"), at(MISSING, "Busy"), at(MISSING, "add")],
                );
            },
        );
    t.case(
            "decorator fn の節の、綴りが、引数の名前で始まるだけの名前は、探す",
            || {
                assert_diagnostics(
                    "decorator fn keep(table: any state): reads tables, tables.rows effects other.table, table.put;\n",
                    &[
                        spans(MISSING, 1, 44, 6),
                        spans(MISSING, 1, 52, 11),
                        spans(MISSING, 1, 72, 11),
                    ],
                );
            },
        );
    t.case(
            "修飾した名前の、先頭の一部が、語彙の宣言を指せば、宣言の先を辿る名前: RES_REQ1 はない（診断は、辿れない要素の RES_REQ3 だけ）",
            || {
                assert_with(
                    &[(PATH, "model T { p: http.Page.id; }\n")],
                    &[(HTTP, "namespace http {\n  model Page { id: string; }\n}\n")],
                    &[spans(REACH, 1, 24, 2)],
                );
            },
        );
    t.case(
            "`calls` と `implicit calls` の相手、`on` の後ろのケース、行の遷移の `as` の後ろの名前も、解決する: 宣言のない名前は RES_REQ1。デコレータの宣言の引数の名前は、解決しない",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  state s: list<M>;\n  fn leaf(): void;\n  fn f(): calls leaf, Nope;\n  decorator fn d(other: string): implicit calls Gone, other;\n  fn g(m: M on Lost.A): void;\n  effect fn e(m: M): effects s.post as Far.A;\n}\n"),
                    marks(&[("RES_REQ1", "Nope"), ("RES_REQ1", "Gone"), ("RES_REQ1", "Lost.A"), ("RES_REQ1", "Far.A")])
                );
            },
        );
}
