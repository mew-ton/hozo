use super::*;

pub(super) fn cases(t: &mut Suite) {
    t.case("decorator fn の、残りの引数の型", || {
        assert_diagnostics(
            "decorator fn d(...more: Nope);\n",
            &[spans(MISSING, 1, 25, 4)],
        );
    });
    t.case(
        "decorator fn の、包む相手を受ける引数の後ろの、引数と、残りの引数の型",
        || {
            assert_diagnostics(
                "decorator fn limited(next: fn, a: Nope, ...more: Gone | string) {\n  next();\n}\n",
                &[spans(MISSING, 1, 35, 4), spans(MISSING, 1, 50, 4)],
            );
        },
    );
    t.case(
        "名前空間のブロックの名前の、前の要素だけの名前は、名前空間の名前でない",
        || {
            assert_diagnostics(
                "namespace a.b {\n  model X { id: string; }\n}\nmodel M { v: a; }\n",
                &[spans(MISSING, 4, 14, 1)],
            );
        },
    );
    t.case("節と宛先に書いた、宣言のある名前に、診断はない: 状態の名前と操作は、状態があれば、診断にならない", || {
            assert_diagnostics("exception Broken;\nstate rows: int;\nread fn all(): int reads rows;\neffect fn add(): throws Broken effects rows.post;\nfn f(): void throws Broken reads all, rows effects add, rows.put { }\n", &[]);
        });
    t.case("ほかの名前空間の状態を、宛先に書いた効果と read に、RES_REQ1 はない（効果の診断は、RES_REQ5 だけ）", || {
            assert_diagnostics("namespace a {\n  state rows: int;\n}\nread fn all(): int reads a.rows;\neffect fn add(): effects a.rows.put;\n", &[spans("RES_REQ5", 5, 26, 6)]);
        });
    t.case("効果の throws の、宣言のない名前", || {
        assert_diagnostics(
            "state rows: int;\neffect fn add(): throws Nope effects rows.post;\n",
            &[spans(MISSING, 2, 25, 4)],
        );
    });
    t.case(
        "op の節の要素は、一つずつ、診断になる",
        || {
            assert_diagnostics(
                "fn f(): void throws Nope, Gone reads lost, other { }\n",
                &[
                    spans(MISSING, 1, 21, 4),
                    spans(MISSING, 1, 27, 4),
                    spans(MISSING, 1, 38, 4),
                    spans(MISSING, 1, 44, 5),
                ],
            );
        },
    );
    t.case(
        "遷移の、状態か分類の名前。遷移のケースの名前は、解決しない",
        || {
            assert_diagnostics(
                "effect fn close(): effects orders as Open -> Closed;\n",
                &[spans(MISSING, 1, 28, 6)],
            );
        },
    );
    t.case("decorator fn の節の、例外の名前、halts の後ろの名前、reads と effects の要素", || {
            assert_diagnostics("exception Broken;\ndecorator fn guarded(): throws Broken, Nope;\ndecorator fn g(): catches Gone halts Lost reads rows effects add;\n", &[spans(MISSING, 2, 40, 4), spans(MISSING, 3, 27, 4), spans(MISSING, 3, 38, 4), spans(MISSING, 3, 49, 4), spans(MISSING, 3, 62, 3)]);
        });
    t.case("分類の、any exception のケースの、例外の名前", || {
            assert_diagnostics("exception Broken;\nclassify F of any exception {\n  Known: any exception as Broken | Nope;\n  Rest: any exception as else;\n}\n", &[spans(MISSING, 3, 36, 4)]);
        });
    t.case(
        "分類の対象とケースの型の、核の型の名前に、診断はない",
        || {
            assert_diagnostics(
                "classify K of float? {\n  A: float? as float;\n  B: float? as none;\n}\n",
                &[],
            );
        },
    );
    t.case(
        "デコレータの適用の、宣言のない名前: 宣言の前",
        || {
            assert_diagnostics(
                "decorator mark for model;\n@mark\n@nope\nmodel M { id: string; }\n",
                &[spans(MISSING, 3, 2, 4)],
            );
        },
    );
    t.case("デコレータの適用の、宣言のない名前: フィールド、override、分類のケースの前", || {
            assert_diagnostics("decorator key for field;\nmodel A { f: int; }\nmodel M extends A {\n  @key a: int;\n  @nope b: int;\n  @gone override f;\n}\nclassify K of M {\n  @lost Big;\n}\n", &[spans(MISSING, 5, 4, 4), spans(MISSING, 6, 4, 4), spans(MISSING, 9, 4, 4)]);
        });
    t.case("名前付きのデコレータの宣言の、「=」の後ろの、宣言のない名前", || {
            assert_diagnostics("decorator plain(n: int) for model;\ndecorator a = plain(1);\ndecorator b = nope(1);\n", &[spans(MISSING, 3, 15, 4)]);
        });
    t.case(
        "デコレータの適用に書いた、核の型と形の名前は、解決する",
        || {
            assert_diagnostics(
                "@string\n@list\nmodel M { id: string; }\n",
                &[spans(MISSING, 1, 2, 6), spans(MISSING, 2, 2, 4)],
            );
        },
    );
    t.case("書いた所の名前空間のデコレータの適用に、診断はない", || {
            assert_diagnostics("namespace a {\n  decorator mark for model;\n  @mark\n  model M { id: string; }\n}\n@a.mark\nmodel N { id: string; }\n", &[]);
        });
    t.case("説明のコメントの、文章のあるデコレータのタグが、宣言のあるデコレータを指せば、診断はない", || {
            assert_diagnostics("namespace note {\n  @hint\n  decorator context(text: string) for model;\n}\n/**\n * 説明\n * @note.context 文章\n */\nmodel M { id: string; }\n", &[]);
        });
    t.case(
            "説明のコメントの、言語のタグの名前が、宣言を指せば、診断はない",
            || {
                assert_diagnostics(
                    "exception Gone;\n/**\n * 説明\n * @param a 引数\n * @throws Gone 説明\n */\nfn f(a: int): throws Gone;\n",
                    &[],
                );
            },
        );
    t.case("bind の、宣言のない状態の名前", || {
        assert_diagnostics(
            "namespace store {\n}\nbind nope to store.*;\n",
            &[spans(MISSING, 3, 6, 4)],
        );
    });
    t.case(
        "bind の、宣言のある状態の名前に、診断はない",
        || {
            assert_diagnostics(
                "namespace store {\n}\nstate orders: int;\nbind orders to store.*;\n",
                &[],
            );
        },
    );
    t.case(
            "decorator fn の節に書いた、その宣言の引数の名前は、解決しない: 残りの引数も。同じ名前の宣言があっても",
            || {
                assert_diagnostics(
                    "model error { id: string; }\ndecorator fn four(error: any exception, ...more: any effect): catches error recovers effects more;\ndecorator fn list(table: any state): reads table;\n",
                    &[],
                );
            },
        );
    t.case(
        "decorator fn の節に書いた、引数でない名前は、解決する",
        || {
            assert_diagnostics(
                "decorator fn four(error: any exception): catches error, Nope recovers;\n",
                &[spans(MISSING, 1, 57, 4)],
            );
        },
    );
    t.case(
            "decorator fn の、包む相手を受ける引数の名前は、節に書けば、解決する",
            || {
                assert_diagnostics(
                    "decorator fn wrap(next: fn): throws next;\n",
                    &[spans("DEC_REQ24", 1, 19, 4), spans(MISSING, 1, 37, 4)],
                );
                assert_diagnostics(
                    "decorator fn wrap(next: fn, error: any exception): catches error, next recovers;\n",
                    &[spans("DEC_REQ24", 1, 19, 4), spans(MISSING, 1, 67, 4)],
                );
            },
        );
    t.case(
        "decorator fn の節に書いた、引数の名前で始まる名前は、解決しない",
        || {
            assert_diagnostics(
                "decorator fn keep(table: any state): reads table.rows effects table.put;\n",
                &[],
            );
            assert_diagnostics(
                "decorator fn keep(...more: any effect): effects more.post;\n",
                &[],
            );
        },
    );
    t.case(
            "節に書いた、状態の名前の後ろの、状態にない操作の名前に、RES_REQ1 はない（診断は、辿れない要素の RES_REQ3 だけ）",
            || {
                assert_diagnostics(
                    "state rows: int;\nfn f(): void reads rows.zap effects rows.zap { }\n",
                    &[spans(REACH, 2, 25, 3), spans(REACH, 2, 42, 3)],
                );
            },
        );
    t.case(
        "名前空間の中の bind に書いた、ファイルの直下の状態は、診断にならない",
        || {
            assert_diagnostics(
                "state orders: int;\nnamespace a {\n  bind orders to store.*;\n}\n",
                &[],
            );
        },
    );
    t.case(
        "節に書いた、核の型の名前は、解決する",
        || {
            assert_diagnostics("fn f(): void throws string;\n", &[spans(MISSING, 1, 21, 6)]);
        },
    );
    t.case(
        "op の節に書いた、引数と同じ名前は、解決する",
        || {
            assert_diagnostics(
                "fn f(error: string): void throws error;\n",
                &[spans(MISSING, 1, 34, 5)],
            );
        },
    );
    t.case(
        "頭に誤りのある宣言に書いた名前は、解決しない",
        || {
            assert_diagnostics("union U extends X {\n  A: Nope;\n}\n", &[on_line(SYN, 1)]);
        },
    );
    t.case(
        "誤りのあるフィールドに書いた名前は、解決しない",
        || {
            assert_diagnostics(
                "model M {\n  first second: Nope;\n  x: int;\n}\n",
                &[on_line(SYN, 2)],
            );
        },
    );
    t.case(
        "頭に誤りがあって、名前の読めた宣言を指す名前に、RES_REQ1 はない",
        || {
            assert_diagnostics(
                "union Target extends X { }\nmodel M { t: Target; }\n",
                &[on_line(SYN, 1)],
            );
        },
    );
}
