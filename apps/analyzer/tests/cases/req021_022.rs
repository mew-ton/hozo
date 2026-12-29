//! `Requirement.ANALYZER_REQ21` から `Requirement.ANALYZER_REQ22` までのケース。

use super::*;

pub(super) fn analyzer_req21(t: &mut Suite) {
    t.case(
            "配線の本体の `val` の型の式も、名前を解決する: op、例外、`decorator fn` の本体。中の型の式、二つ目の名前の型、`match` と `for` と `try` の中も",
            || {
                assert_diagnostics(
                    "namespace a {\n  model M { id: string; }\n  classify K of M { A; B; }\n  fn g(m: M): void;\n  fn f(m: M, ms: M[]) {\n    val a: Nope1 = m;\n    val b: list<Nope2> = ms;\n    val c: M, d: Nope3;\n    match (m by K) { A => { val e: Nope4 = m; }; else => g(m); };\n    for (val each of ms) { val h: Nope5 = each; }\n    try { val z: Nope9 = m; g(m); } catch (x) { val i: Nope6 = m; }\n    val ok: M = m;\n  }\n  exception Gone: M { val j: Nope7 = 1; return { id: \"x\" }; }\n  decorator fn audited(next: fn) { val k: Nope8 = 1; next(); }\n}\n",
                    &[
                        at(MISSING, "Nope1"),
                        at(MISSING, "Nope2"),
                        at(MISSING, "Nope3"),
                        at(MISSING, "Nope4"),
                        at(MISSING, "Nope5"),
                        at(MISSING, "Nope9"),
                        at(MISSING, "Nope6"),
                        at(MISSING, "Nope7"),
                        at(MISSING, "Nope8"),
                    ],
                );
            },
        );
    t.case(
        "語彙のファイルの、配線の本体の `val` の型の式も、同じ",
        || {
            assert_with(
                &[],
                &[(
                    HTTP,
                    "model M { id: string; }\nfn f(m: M) {\n  val a: Nope = m;\n}\n",
                )],
                &[in_file(spans(MISSING, 3, 10, 4), HTTP)],
            );
        },
    );
    t.case(
        "引数に付けたデコレータの適用も、名前を解決する",
        || {
            assert_diagnostics(
                "decorator raw for param;\nfn f(@raw a: string, @nope b: string);\n",
                &[spans(MISSING, 2, 23, 4)],
            );
        },
    );
    t.case(
        "宣言のない名前を書いたフィールドの型",
        || {
            assert_diagnostics("model M {\n  x: Nope;\n}\n", &[spans(MISSING, 2, 6, 4)]);
        },
    );
    t.case(
        "書いた所の名前空間の宣言を指す名前に、診断はない",
        || {
            assert_diagnostics(
                "namespace a {\n  model A { id: string; }\n  model B { a: A; }\n}\n",
                &[],
            );
        },
    );
    t.case(
        "後ろに書いた宣言を指す名前に、診断はない",
        || {
            assert_diagnostics("model B { a: A; }\nmodel A { id: string; }\n", &[]);
        },
    );
    t.case(
        "自分の宣言を指す名前に、診断はない",
        || {
            assert_diagnostics("model Node { next: Node?; }\n", &[]);
        },
    );
    t.case(
        "書いた所の名前空間になければ、ファイルの直下の宣言",
        || {
            assert_diagnostics(
                "model Top { id: string; }\nnamespace a {\n  model B { t: Top; }\n}\n",
                &[],
            );
        },
    );
    t.case("外側の名前空間の宣言は、探さない: 入れ子に書いたブロック", || {
            assert_diagnostics("namespace a {\n  model InA { id: string; }\n  namespace b {\n    model B { x: InA; }\n  }\n}\n", &[spans(MISSING, 4, 18, 3)]);
        });
    t.case("外側の名前空間の宣言は、探さない: 修飾した名前で書いたブロック", || {
            assert_diagnostics("namespace a {\n  model InA { id: string; }\n}\nnamespace a.b {\n  model B { x: InA; }\n}\n", &[spans(MISSING, 5, 16, 3)]);
        });
    t.case("内側の名前空間の宣言は、探さない", || {
            assert_diagnostics("namespace a {\n  model B { x: Inner; }\n  namespace b {\n    model Inner { id: string; }\n  }\n}\n", &[spans(MISSING, 2, 16, 5)]);
        });
    t.case("ほかの名前空間の宣言は、修飾しない名前では、指せない", || {
            assert_diagnostics("namespace a {\n  model A { id: string; }\n}\nnamespace b {\n  model B { a: A; }\n}\nmodel C { a: A; }\n", &[spans(MISSING, 5, 16, 1), spans(MISSING, 7, 14, 1)]);
        });
    t.case("修飾した名前は、その名前空間の宣言を指す: export は、見ない", || {
            assert_diagnostics("namespace a {\n  model Hidden { id: string; }\n}\nnamespace b {\n  model B { x: a.Hidden; }\n}\nmodel C { x: a.Hidden; }\n", &[]);
        });
    t.case("修飾した名前の名前空間は、書いた所によらず、いちばん外側から読む", || {
            assert_diagnostics("namespace a.b {\n  model Deep { id: string; }\n}\nnamespace a {\n  model M { x: a.b.Deep; }\n}\nnamespace a.b {\n  model N { x: a.b.Deep; }\n}\n", &[]);
        });
    t.case("同じ名前空間の、別のブロックの宣言", || {
            assert_diagnostics("namespace a {\n  model A { id: string; }\n}\nnamespace a {\n  model B { a: A; }\n}\n", &[]);
        });
    t.case("extends の後ろの、宣言のない名前", || {
        assert_diagnostics(
            "model M extends Nope { id: string; }\n",
            &[spans(MISSING, 1, 17, 4)],
        );
    });
    t.case(
        "extends の後ろの、宣言のある名前に、診断はない",
        || {
            assert_diagnostics(
                "model Base { id: string; }\nmodel M extends Base { x: int; }\n",
                &[],
            );
        },
    );
    t.case(
        "union の、名前だけのメンバーの、宣言のない名前",
        || {
            assert_diagnostics(
                "exception Gone;\nunion U {\n  Gone;\n  Lost;\n}\n",
                &[spans(MISSING, 4, 3, 4)],
            );
        },
    );
    t.case("核の型の名前に、診断はない", || {
            assert_diagnostics("model M {\n  a: string;\n  b: boolean;\n  c: int;\n  d: float;\n  e: datetime;\n  f: date;\n  g: time;\n  h: duration;\n  i: unknown;\n}\nfn f(): void;\nexception E;\nfn g(): never throws E;\n", &[]);
        });
    t.case("リテラルの型に、診断はない", || {
        assert_diagnostics("model M {\n  a: \"open\";\n  b: 1;\n}\n", &[]);
    });
    t.case("形の語の中の型と、「[]」「?」を付けた型の名前", || {
            assert_diagnostics("model M {\n  a: list<Nope>;\n  b: Gone[]?;\n  c: nullable<Lost>[];\n  d: list<string>;\n}\n", &[spans(MISSING, 2, 11, 4), spans(MISSING, 3, 6, 4), spans(MISSING, 4, 15, 4)]);
        });
    t.case(
        "同じ名前を、二度書けば、診断は、二つ",
        || {
            assert_diagnostics(
                "model M {\n  a: Nope;\n  b: Nope;\n}\n",
                &[spans(MISSING, 2, 6, 4), spans(MISSING, 3, 6, 4)],
            );
        },
    );
    t.case("op の引数の型と、戻り値の型", || {
        assert_diagnostics(
            "fn f(a: Nope): Gone;\n",
            &[spans(MISSING, 1, 9, 4), spans(MISSING, 1, 16, 4)],
        );
    });
    t.case("read の引数の型と、戻り値の型", || {
        assert_diagnostics(
            "state s: int;\nread fn r(a: Nope): Gone reads s;\n",
            &[spans(MISSING, 2, 14, 4), spans(MISSING, 2, 21, 4)],
        );
    });
    t.case("効果の引数の型と、戻り値の型", || {
        assert_diagnostics(
            "effect fn e(a: Nope): Gone effects rows.post;\n",
            &[
                spans(MISSING, 1, 16, 4),
                spans(MISSING, 1, 23, 4),
                spans(RESULT, 1, 23, 4),
                at(MISSING, "rows.post"),
            ],
        );
    });
    t.case("例外の引数の型", || {
        assert_diagnostics("exception E(a: Nope);\n", &[spans(MISSING, 1, 16, 4)]);
    });
    t.case("状態の型", || {
        assert_diagnostics("state s: list<Nope>;\n", &[spans(MISSING, 1, 15, 4)]);
    });
    t.case("ambient の型", || {
        assert_diagnostics("ambient a: Nope;\n", &[spans(MISSING, 1, 12, 4)]);
    });
    t.case("scalar の元の型", || {
        assert_diagnostics("scalar S extends Nope;\n", &[spans(MISSING, 1, 18, 4)]);
    });
    t.case("ambient の scalar の元の型", || {
        assert_diagnostics(
            "ambient scalar S extends Nope;\n",
            &[spans(MISSING, 1, 26, 4)],
        );
    });
    t.case("ambient の scalar を指す名前に、診断はない", || {
            assert_diagnostics(
                "ambient scalar Tree;\nambient scalar Leaf extends Tree;\nfn f(t: Tree): Leaf?;\nambient root: Tree[];\n",
                &[],
            );
        });
    t.case(
        "union のアームの型と、その場で書いた model のフィールドの型",
        || {
            assert_diagnostics(
                "union U {\n  A: Nope;\n  B: { x: Gone; };\n}\n",
                &[spans(MISSING, 2, 6, 4), spans(MISSING, 3, 11, 4)],
            );
        },
    );
    t.case("デコレータの引数の型", || {
        assert_diagnostics(
            "decorator mark(a: Nope, ...more: string | Gone) for model;\n",
            &[spans(MISSING, 1, 19, 4), spans(MISSING, 1, 43, 4)],
        );
    });
    t.case("override の型", || {
        assert_diagnostics(
            "model A { f: int; }\nmodel B extends A {\n  override f: Nope;\n}\n",
            &[spans(MISSING, 3, 15, 4)],
        );
    });
    t.case("インデックスの値の型", || {
        assert_diagnostics(
            "model A { [key: string]: Nope; }\n",
            &[spans(MISSING, 1, 26, 4)],
        );
    });
    t.case("型の式に書けない種類の宣言を指す名前は、RES_REQ1 でなく、RES_REQ4", || {
            assert_diagnostics(
                "fn op1();\nexception Gone;\nstate rows: int;\nmodel M {\n  a: op1;\n  b: Gone;\n  c: rows;\n}\n",
                &[spans(REJECTED, 5, 6, 3), spans(REJECTED, 6, 6, 4), spans(REJECTED, 7, 6, 4)],
            );
        });
    t.case(
        "同じ名前の宣言が二つあっても、その名前に、RES_REQ1 はない",
        || {
            assert_diagnostics(
                "model A { id: string; }\nmodel A { id: string; }\nmodel M { a: A; }\n",
                &[spans(DUP, 2, 7, 1)],
            );
        },
    );
    t.case(
            "節、宛先、デコレータの適用に書いた、宣言のない名前。配線の本体の中の、宣言のない名前は、ANALYZER_REQ81 の診断",
            || {
                assert_diagnostics(
                    "fn f(): void throws Nope reads gone effects lost {\n  val x = g();\n  h(y);\n}\n@nope.mark\nstate s: int;\nbind s to store.*;\nread fn r(): int reads nowhere;\neffect fn e(): effects nothing.post;\n",
                    &[spans(MISSING, 1, 21, 4), spans(MISSING, 1, 32, 4), spans(MISSING, 1, 45, 4), spans(MISSING, 2, 11, 1), spans(MISSING, 3, 3, 1), spans(MISSING, 3, 5, 1), spans(MISSING, 5, 2, 9), spans(MISSING, 8, 24, 7), spans(MISSING, 9, 24, 12)],
                );
            },
        );
    t.case(
            "配線の本体の for の中の、宣言のない名前も、ANALYZER_REQ81 の診断",
            || {
                assert_diagnostics(
                    "model Order { }\nfn f(a: Order) {\n  val b = g();\n  for (val x of xs) {\n    h(x);\n  }\n  return b;\n}\n",
                    &[spans(MISSING, 3, 11, 1), spans(MISSING, 4, 17, 2), spans(MISSING, 5, 5, 1)],
                );
            },
        );
    t.case(
        "フィールド、引数、アーム、宣言の名前は、解決しない",
        || {
            assert_diagnostics(
                "model M { other: int; }\nfn f(unknownName: int);\nunion U { Arm: int; }\n",
                &[],
            );
        },
    );
    t.case(
            "分類の対象とケースの型、any case of と case of の後ろの型",
            || {
                assert_diagnostics(
                    "classify K of Nope {\n  A: Nope as Gone;\n  B;\n}\ndecorator fn d(x: any case of Lost);\ndecorator e for case of Other;\n",
                    &[
                        spans(MISSING, 1, 15, 4),
                        spans(MISSING, 2, 6, 4),
                        spans(MISSING, 2, 14, 4),
                        spans(MISSING, 5, 31, 4),
                        spans(MISSING, 6, 25, 5),
                    ],
                );
            },
        );
    t.case(
            "宣言の先を辿る名前に、RES_REQ1 はない（診断は、辿れない要素の RES_REQ3 だけ）: ファイルの直下の宣言、書いた所の名前空間の宣言、修飾した宣言",
            || {
                assert_diagnostics(
                    "model M { id: string; }\nmodel T { p: M.id; }\nnamespace a {\n  model V { x: int; }\n  model W { p: M.id; q: V.x; r: a.V.x; }\n}\nnamespace b {\n  model U { r: a.V.x; }\n}\n",
                    &[
                        spans(REACH, 2, 16, 2),
                        spans(REACH, 5, 18, 2),
                        spans(REACH, 5, 27, 1),
                        spans(REACH, 5, 37, 1),
                        spans(REACH, 8, 20, 1),
                    ],
                );
            },
        );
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
