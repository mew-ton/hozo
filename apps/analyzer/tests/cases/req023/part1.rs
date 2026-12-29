use super::*;

pub(super) fn cases(t: &mut Suite) {
    t.case(
        "名前ごとに、参照一つ: 書いたファイル、書いた名前の字句、指す宣言",
        || {
            assert_references(
                &[(PATH, "model A { id: string; }\nmodel B { a: A; }\n")],
                &[],
                &[reference((PATH, "A", 2, 14), (PATH, "", "A", 1, 7))],
            );
        },
    );
    t.case(
            "配線の本体の中の、宣言も、見えている名前も指さない名前は、`val` の型の式のほかは、参照にならない: for の中も",
            || {
                assert_references(
                    &[(
                        PATH,
                        "model Order { }\nmodel g { }\nfn f(a: Order) {\n  val b = g();\n  for (val x of Order) {\n    g(x);\n  }\n  val c: list<Order> = [a];\n  return b;\n}\n",
                    )],
                    &[],
                    &[
                        reference((PATH, "Order", 3, 9), (PATH, "", "Order", 1, 7)),
                        reference((PATH, "Order", 8, 15), (PATH, "", "Order", 1, 7)),
                        local(reference((PATH, "x", 6, 7), (PATH, "", "x", 5, 12))),
                        local(reference((PATH, "a", 8, 25), (PATH, "", "a", 3, 6))),
                        local(reference((PATH, "b", 9, 10), (PATH, "", "b", 4, 7))),
                    ],
                );
            },
        );
    t.case("書いた名前のないファイルは、空", || {
        assert_references(
            &[(PATH, "model A { id: string; }\nfn f(a: int): void;\n")],
            &[],
            &[],
        );
        assert_references(&[], &[], &[]);
    });
    t.case(
            "指す宣言は、宣言のある名前空間と、宣言の名前の字句: 書いた所の名前空間、ファイルの直下、修飾した名前",
            || {
                assert_references(
                    &[(
                        PATH,
                        "model Top { id: string; }\nnamespace a {\n  model A { t: Top; }\n  model B extends A { x: a.A; }\n}\n",
                    )],
                    &[],
                    &[
                        reference((PATH, "Top", 3, 16), (PATH, "", "Top", 1, 7)),
                        reference((PATH, "A", 4, 19), (PATH, "a", "A", 3, 9)),
                        reference((PATH, "a.A", 4, 26), (PATH, "a", "A", 3, 9)),
                    ],
                );
            },
        );
    t.case(
        "修飾した名前のブロックの宣言の、名前空間は、その名前の全体",
        || {
            assert_references(
                &[(
                    PATH,
                    "namespace a.b {\n  model X { id: string; }\n  model Y { x: X; }\n}\n",
                )],
                &[],
                &[reference((PATH, "X", 3, 16), (PATH, "a.b", "X", 2, 9))],
            );
        },
    );
    t.case(
        "同じ宣言を指す名前を、二度書けば、参照は、二つ",
        || {
            assert_references(
                &[(
                    PATH,
                    "model A { id: string; }\nmodel B { a: list<A>; b: A[]?; }\n",
                )],
                &[],
                &[
                    reference((PATH, "A", 2, 19), (PATH, "", "A", 1, 7)),
                    reference((PATH, "A", 2, 26), (PATH, "", "A", 1, 7)),
                ],
            );
        },
    );
    t.case(
            "ambient の scalar の、extends の後ろの名前と、ambient の scalar を指す名前",
            || {
                assert_references(
                    &[(
                        PATH,
                        "ambient scalar Element;\nambient scalar Anchor extends Element;\nfn linkOf(url: string): Anchor;\n",
                    )],
                    &[],
                    &[
                        reference((PATH, "Element", 2, 31), (PATH, "", "Element", 1, 16)),
                        reference((PATH, "Anchor", 3, 25), (PATH, "", "Anchor", 2, 16)),
                    ],
                );
            },
        );
    t.case(
        "union の、名前だけのメンバーと、アームの型",
        || {
            assert_references(
                &[(PATH, "exception Gone;\nunion U {\n  Gone;\n  A: Gone;\n}\n")],
                &[],
                &[
                    reference((PATH, "Gone", 3, 3), (PATH, "", "Gone", 1, 11)),
                    reference((PATH, "Gone", 4, 6), (PATH, "", "Gone", 1, 11)),
                ],
            );
        },
    );
    t.case(
            "核の型の名前、見つからない名前、曖昧な名前は、参照にならない",
            || {
                assert_references(
                    &[(
                        PATH,
                        "namespace a {\n  fn x(): void;\n  namespace x { model Y { id: string; } }\n}\nmodel M {\n  a: string;\n  b: Nope;\n  c: a.x.Y;\n  d: M?;\n}\n",
                    )],
                    &[],
                    &[reference((PATH, "M", 9, 6), (PATH, "", "M", 5, 7))],
                );
            },
        );
    t.case(
        "型の位置に書けない種類の宣言を指す名前も、参照になる",
        || {
            assert_references(
                &[(
                    PATH,
                    "fn op1();\nexception Gone;\nmodel M {\n  a: op1;\n  b: Gone;\n}\n",
                )],
                &[],
                &[
                    reference((PATH, "op1", 4, 6), (PATH, "", "op1", 1, 4)),
                    reference((PATH, "Gone", 5, 6), (PATH, "", "Gone", 2, 11)),
                ],
            );
        },
    );
    t.case(
        "頭に誤りがあって、名前の読めた宣言を指す名前も、参照になる",
        || {
            assert_references(
                &[(PATH, "union Target extends X { }\nmodel M { t: Target; }\n")],
                &[],
                &[reference(
                    (PATH, "Target", 2, 14),
                    (PATH, "", "Target", 1, 7),
                )],
            );
        },
    );
    t.case(
            "同じ名前空間に、同じ名前の宣言が二つあれば、先にある宣言を指す: 同じファイル",
            || {
                assert_references(
                    &[(
                        PATH,
                        "model M { a: A; }\nmodel A { id: string; }\nmodel A { x: int; }\nnamespace n {\n  fn B();\n  model B { id: string; }\n  model N { b: B; }\n}\n",
                    )],
                    &[],
                    &[
                        reference((PATH, "A", 1, 14), (PATH, "", "A", 2, 7)),
                        reference((PATH, "B", 7, 16), (PATH, "n", "B", 5, 6)),
                    ],
                );
            },
        );
    t.case(
        "同じ名前空間に、同じ名前の宣言が二つあれば、修飾した名前も、先にある宣言を指す",
        || {
            assert_references(
                &[(
                    PATH,
                    "namespace n {\n  fn B();\n  model B { id: string; }\n}\nmodel N { b: n.B; }\n",
                )],
                &[],
                &[reference((PATH, "n.B", 5, 14), (PATH, "n", "B", 2, 6))],
            );
        },
    );
    t.case(
        "同じ名前の宣言が、仕様のファイル二つにあれば、先に渡したファイルの宣言を指す",
        || {
            assert_references(
                &[
                    (PATH, "model A { id: string; }\n"),
                    ("spec/b.hozo", "model A { x: int; }\nmodel M { a: A; }\n"),
                ],
                &[],
                &[reference(
                    ("spec/b.hozo", "A", 2, 14),
                    (PATH, "", "A", 1, 7),
                )],
            );
        },
    );
    t.case(
        "同じ名前の宣言が、仕様と語彙にあれば、仕様の宣言を指す: 語彙に書いた名前も",
        || {
            assert_references(
                &[(PATH, "model M { a: A; }\nmodel A { id: string; }\n")],
                &[(WEB, "model A { x: int; }\nmodel N { a: A; }\n")],
                &[
                    reference((PATH, "A", 1, 14), (PATH, "", "A", 2, 7)),
                    reference((WEB, "A", 2, 14), (PATH, "", "A", 2, 7)),
                ],
            );
        },
    );
    t.case(
        "同じ名前の宣言が、語彙のファイル二つにあれば、先に渡したファイルの宣言を指す",
        || {
            assert_references(
                &[(PATH, "model M { p: http.Page; }\n")],
                &[
                    (HTTP, "namespace http {\n  model Page { id: string; }\n}\n"),
                    (WEB, "namespace http {\n  model Page { x: int; }\n}\n"),
                ],
                &[reference(
                    (PATH, "http.Page", 1, 14),
                    (HTTP, "http", "Page", 2, 9),
                )],
            );
        },
    );
    t.case(
            "一つのファイルの中の並びは、木の並び: ファイルの直下の宣言に書いた名前が先、名前空間の中の宣言に書いた名前が後ろ",
            || {
                assert_references(
                    &[(
                        PATH,
                        "namespace a {\n  model A { t: Top; }\n}\nmodel Top { a: a.A; }\nnamespace b {\n  model B { a: a.A; }\n}\nmodel Last { b: b.B; }\n",
                    )],
                    &[],
                    &[
                        reference((PATH, "a.A", 4, 16), (PATH, "a", "A", 2, 9)),
                        reference((PATH, "b.B", 8, 17), (PATH, "b", "B", 6, 9)),
                        reference((PATH, "Top", 2, 16), (PATH, "", "Top", 4, 7)),
                        reference((PATH, "a.A", 6, 16), (PATH, "a", "A", 2, 9)),
                    ],
                );
            },
        );
    t.case("最後の要素の前までが、宣言を指す名前は、参照にならない", || {
            assert_references(
                &[(
                    PATH,
                    "model M { id: string; }\nmodel W { p: M.id; q: M; }\nnamespace a {\n  model V { x: int; }\n  model X { q: V.x; r: a.V.x; }\n}\n",
                )],
                &[],
                &[reference((PATH, "M", 2, 23), (PATH, "", "M", 1, 7))],
            );
        });
    t.case(
            "節、宛先、デコレータの適用、bind の状態の名前も、参照になる。状態の名前と操作は、参照にならない",
            || {
                assert_references(
                    &[(
                        PATH,
                        "exception Broken;\nstate rows: int;\ndecorator mark for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\n@mark\nfn f(): void throws Broken reads rows effects rows.put;\nread fn all(): int reads rows;\neffect fn add(): throws Broken effects rows.post;\nnamespace store {\n}\nbind rows to store.*;\n",
                    )],
                    &[],
                    &[
                        reference((PATH, "mark", 4, 2), (PATH, "", "mark", 3, 11)),
                        reference((PATH, "Broken", 5, 21), (PATH, "", "Broken", 1, 11)),
                        reference((PATH, "rows", 5, 34), (PATH, "", "rows", 2, 7)),
                        reference((PATH, "rows", 6, 26), (PATH, "", "rows", 2, 7)),
                        reference((PATH, "Broken", 7, 25), (PATH, "", "Broken", 1, 11)),
                        reference((PATH, "rows", 10, 6), (PATH, "", "rows", 2, 7)),
                    ],
                );
            },
        );
}
