use super::*;

pub(super) fn cases(t: &mut Suite) {
    t.case(
            "op の参照は、引数の型、戻り値の型、節の名前の、書いた順",
            || {
                assert_references(
                    &[(
                        PATH,
                        "model Order { }\nmodel Receipt { }\nexception Broken;\nstate rows: int;\nread fn all(): int reads rows;\neffect fn add(): effects rows.post;\nfn place(order: Order, count: int): Receipt throws Broken reads all effects add;\n",
                    )],
                    &[],
                    &[
                        reference((PATH, "rows", 5, 26), (PATH, "", "rows", 4, 7)),
                        reference((PATH, "Order", 7, 17), (PATH, "", "Order", 1, 7)),
                        reference((PATH, "Receipt", 7, 37), (PATH, "", "Receipt", 2, 7)),
                        reference((PATH, "Broken", 7, 52), (PATH, "", "Broken", 3, 11)),
                        reference((PATH, "all", 7, 65), (PATH, "", "all", 5, 9)),
                        reference((PATH, "add", 7, 77), (PATH, "", "add", 6, 11)),
                    ],
                );
            },
        );
    t.case(
            "分類の対象とケースの型、デコレータの case of の後ろの型も、参照になる",
            || {
                assert_references(
                    &[(
                        PATH,
                        "model M { id: string; }\nmodel N { id: string; }\nclassify K of M {\n  A: M as N;\n}\ndecorator e for case of M;\n",
                    )],
                    &[],
                    &[
                        reference((PATH, "M", 3, 15), (PATH, "", "M", 1, 7)),
                        reference((PATH, "M", 4, 6), (PATH, "", "M", 1, 7)),
                        reference((PATH, "N", 4, 11), (PATH, "", "N", 2, 7)),
                        reference((PATH, "M", 6, 25), (PATH, "", "M", 1, 7)),
                    ],
                );
            },
        );
    t.case(
            "説明のコメントの、デコレータのタグも、参照になる: 書いた名前は、コメントの中の、名前の部分",
            || {
                assert_references(
                    &[(
                        PATH,
                        "namespace note {\n  decorator context(text: string) for model;\n}\n/** @note.context 文章 */\nmodel M { id: string; }\n",
                    )],
                    &[],
                    &[reference(
                        (PATH, "note.context", 4, 6),
                        (PATH, "note", "context", 2, 13),
                    )],
                );
            },
        );
    t.case(
        "位置ごとに受け付ける種類は、確かめない: throws に書いた model も、参照になる",
        || {
            assert_references(
                &[(PATH, "model M { id: string; }\nfn f(): void throws M;\n")],
                &[],
                &[reference((PATH, "M", 2, 21), (PATH, "", "M", 1, 7))],
            );
        },
    );
    t.case(
            "decorator fn の節に書いた、引数の名前は、同じ名前の宣言があっても、参照にならない",
            || {
                assert_references(
                    &[(
                        PATH,
                        "model error { id: string; }\ndecorator fn four(error: any exception): catches error recovers;\n",
                    )],
                    &[],
                    &[],
                );
            },
        );
    t.case(
        "仕様のファイルの名前は、渡したファイルの順",
        || {
            assert_references(
                &[
                    (PATH, "model A { b: B; }\n"),
                    ("spec/b.hozo", "model B { a: A; }\n"),
                ],
                &[],
                &[
                    reference((PATH, "B", 1, 14), ("spec/b.hozo", "", "B", 1, 7)),
                    reference(("spec/b.hozo", "A", 1, 14), (PATH, "", "A", 1, 7)),
                ],
            );
        },
    );
    t.case(
            "仕様のファイルの名前、語彙のファイルの名前の順。指す宣言のファイルは、宣言のあるファイル",
            || {
                assert_references(
                    &[(PATH, "model M { p: http.Page; }\n")],
                    &[(
                        HTTP,
                        "namespace http {\n  model Page { o: Other; m: M; }\n  model Other { id: string; }\n}\n",
                    )],
                    &[
                        reference((PATH, "http.Page", 1, 14), (HTTP, "http", "Page", 2, 9)),
                        reference((HTTP, "Other", 2, 19), (HTTP, "http", "Other", 3, 9)),
                        reference((HTTP, "M", 2, 29), (PATH, "", "M", 1, 7)),
                    ],
                );
            },
        );
    t.case("先頭の要素が、名前空間の名前でも、ファイルの直下の宣言でもある名前は、その名前空間の宣言を指す", || {
            assert_references(&[(PATH, "decorator error(code: string) for model;\nnamespace error {\n  classify Severity of boolean { Fatal: boolean as true; Light: boolean as false; }\n}\ndecorator fn guard(level: any case of error.Severity?);\n")], &[], &[reference((PATH, "error.Severity", 5, 39), (PATH, "error", "Severity", 3, 12))]);
        });
    t.case(
            "修飾しない名前は、書いた所の名前空間にも、ファイルの直下にもあれば、書いた所の名前空間の宣言を指す",
            || {
                assert_references(
                    &[(
                        PATH,
                        "model A { id: string; }\nnamespace a {\n  model A { id: string; }\n  model B { x: A; }\n}\n",
                    )],
                    &[],
                    &[reference((PATH, "A", 4, 16), (PATH, "a", "A", 3, 9))],
                );
            },
        );
    t.case(
        "インデックスの参照は、鍵の型、値の型の順",
        || {
            assert_references(
                &[(
                    PATH,
                    "model K { id: string; }\nmodel V { id: string; }\nmodel M { [key: K]: V; }\n",
                )],
                &[],
                &[
                    reference((PATH, "K", 3, 17), (PATH, "", "K", 1, 7)),
                    reference((PATH, "V", 3, 21), (PATH, "", "V", 2, 7)),
                ],
            );
        },
    );
    t.case(
            "デコレータの適用の名前も、参照: 宣言の前と、本体の要素の前。書いた順",
            || {
                let base = (PATH, "", "Base", 1, 7);
                let table = (PATH, "", "table", 2, 11);
                let key = (PATH, "", "key", 3, 11);
                let mark = (PATH, "", "mark", 4, 11);
                assert_references(
                    &[(
                        PATH,
                        "model Base { id: string; }\ndecorator table(name: string) for model;\ndecorator key for model;\ndecorator mark for model;\n@table(\"orders\") model M extends Base { @key code: Base; @mark override id; }\nunion U { A: { @mark x: int; }; }\nclassify K of Base { @mark A; B; }\n@mark @key state s: int;\n",
                    )],
                    &[],
                    &[
                        reference((PATH, "table", 5, 2), table),
                        reference((PATH, "Base", 5, 34), base),
                        reference((PATH, "key", 5, 42), key),
                        reference((PATH, "Base", 5, 52), base),
                        reference((PATH, "mark", 5, 59), mark),
                        reference((PATH, "mark", 6, 17), mark),
                        reference((PATH, "Base", 7, 15), base),
                        reference((PATH, "mark", 7, 23), mark),
                        reference((PATH, "mark", 8, 2), mark),
                        reference((PATH, "key", 8, 8), key),
                    ],
                );
            },
        );
    t.case("`calls` の相手も、参照になる", || {
        assert_references(
            &[(PATH, "fn leaf(): void;\nfn f(): calls leaf;\n")],
            &[],
            &[reference((PATH, "leaf", 2, 15), (PATH, "", "leaf", 1, 4))],
        );
    });
}
