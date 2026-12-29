use super::*;

pub(super) fn cases(t: &mut Suite) {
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
}
