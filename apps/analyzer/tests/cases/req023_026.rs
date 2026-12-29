//! `Requirement.ANALYZER_REQ23` から `Requirement.ANALYZER_REQ26` までのケース。

use super::*;

pub(super) fn analyzer_req23(t: &mut Suite) {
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

pub(super) fn analyzer_req25(t: &mut Suite) {
    t.case(
            "配線の本体の `val` の型は、型の式の位置: state を指せば RES_REQ4。model は、受け付ける",
            || {
                assert_diagnostics(
                    "model M { id: string; }\nstate s: M[];\nfn f(m: M) {\n  val a: s = m;\n  val b: M = m;\n}\n",
                    &[spans(REJECTED, 4, 10, 1)],
                );
            },
        );
    t.case("型の式: model、scalar、アームを持つ union でない宣言を指す名前は、RES_REQ4", || {
            assert_diagnostics(&kinds("  model T { a: E; b: sl; c: XU; d: CV; e: op1; f: deco; g: EU; h: FU; i: rd; j: eff; }\n}\n"), &[spans(REJECTED, 16, 16, 1), spans(REJECTED, 16, 22, 2), spans(REJECTED, 16, 29, 2), spans(REJECTED, 16, 36, 2), spans(REJECTED, 16, 43, 3), spans(REJECTED, 16, 51, 4), spans(REJECTED, 16, 60, 2), spans(REJECTED, 16, 67, 2), spans(REJECTED, 16, 74, 2), spans(REJECTED, 16, 81, 3)]);
        });
    t.case(
        "型の式: model、scalar、ambient の scalar、アームを持つ union は、受け付ける",
        || {
            assert_diagnostics(
                &kinds("  model T { a: M; b: S; c: V; }\n  fn t(x: AS): AS;\n}\n"),
                &[],
            );
        },
    );
    t.case(
        "形の中と、`[]`、`?` の付いた型の式でも、位置は、名前",
        || {
            assert_diagnostics(
                &kinds("  model T { a: list<E>; b: E[]; c: E?; }\n}\n"),
                &[
                    spans(REJECTED, 16, 21, 1),
                    spans(REJECTED, 16, 28, 1),
                    spans(REJECTED, 16, 36, 1),
                ],
            );
        },
    );
    t.case("op と read の引数と戻り値、効果の引数、状態の型、union のアーム、index の値、override、例外の引数も、型の式", || {
            assert_diagnostics(&kinds("  fn t(x: E): E;\n  read fn r(x: E): E reads sl;\n  effect fn e2(x: E): effects sl.post;\n  state st: nullable<E>;\n  union W { A: E; B: { x: E; }; }\n  model I { [k: S]: E; }\n  model D extends M { override id: E; }\n  exception X(e: E);\n}\n"), &[spans(REJECTED, 16, 11, 1), spans(REJECTED, 16, 15, 1), spans(REJECTED, 17, 16, 1), spans(REJECTED, 17, 20, 1), spans(REJECTED, 18, 19, 1), spans(REJECTED, 19, 22, 1), spans(REJECTED, 20, 16, 1), spans(REJECTED, 20, 27, 1), spans(REJECTED, 21, 21, 1), spans(REJECTED, 22, 36, 1), spans(REJECTED, 23, 18, 1)]);
        });
    t.case("scalar の extends の先に、名前だけを書いたもの: scalar だけ（ambient の scalar を含む）。ambient の違いは、TYPE_REQ9", || {
            assert_diagnostics(&kinds("  scalar T1 extends M;\n  scalar T2 extends V;\n  scalar T3 extends E;\n  scalar T4 extends S;\n  scalar T5 extends AS;\n  ambient scalar T6 extends M;\n  ambient scalar T7 extends AS;\n}\n"), &[spans(REJECTED, 16, 21, 1), spans(REJECTED, 17, 21, 1), spans(REJECTED, 18, 21, 1), spans(BASE, 20, 21, 2), spans(REJECTED, 21, 29, 1)]);
        });
    t.case("model の extends の先: model だけ", || {
            assert_diagnostics(&kinds("  model T1 extends S { x: string; }\n  model T2 extends V { x: string; }\n  model T3 extends E { x: string; }\n  model T4 extends M { x: string; }\n}\n"), &[spans(REJECTED, 16, 20, 1), spans(REJECTED, 17, 20, 1), spans(REJECTED, 18, 20, 1)]);
        });
    t.case("throws の節、効果の throws、例外の分類のケースの as の先: 例外と、名前だけの union（メンバーのない union を含む）", || {
            assert_diagnostics(&kinds("  fn t1(): void throws M;\n  fn t2(): void throws sl, op1;\n  fn t3(): void throws E, XU, EU;\n  effect fn t4(): throws M effects sl.post;\n  effect fn t5(): throws E effects sl.post;\n  classify CX of any exception { Soft: any exception as M; Hard: any exception as E; Rest: any exception as else; }\n}\n"), &[spans(REJECTED, 16, 24, 1), spans(REJECTED, 17, 24, 2), spans(REJECTED, 17, 28, 3), spans(REJECTED, 19, 26, 1), spans(REJECTED, 21, 57, 1)]);
        });
    t.case("catches の例外は、例外と、名前だけの union。halts の先は、効果", || {
            assert_diagnostics(&kinds("  decorator fn c1(): catches M recovers;\n  decorator fn c2(): catches E halts E;\n  decorator fn c3(): catches E halts eff;\n  decorator fn c4(): throws M;\n}\n"), &[spans(REJECTED, 16, 30, 1), spans(REJECTED, 17, 38, 1), spans(REJECTED, 19, 29, 1)]);
        });
    t.case("effects の節: 効果と、名前だけの union", || {
            assert_diagnostics(&kinds("  fn t1(): void effects M, sl, E { }\n  fn t2(m: M): void effects eff, FU { }\n  decorator fn d1(): effects M, eff, FU;\n}\n"), &[spans(REJECTED, 16, 25, 1), spans(REJECTED, 16, 28, 2), spans(REJECTED, 16, 32, 1), spans(REJECTED, 18, 30, 1)]);
        });
    t.case("reads の節: read と、状態", || {
            assert_diagnostics(&kinds("  fn t1(): void reads M, CV, eff { }\n  fn t2(): void reads rd, sl { }\n  decorator fn d1(): reads M, sl;\n}\n"), &[spans(REJECTED, 16, 23, 1), spans(REJECTED, 16, 26, 2), spans(REJECTED, 16, 30, 3), spans(REJECTED, 18, 28, 1)]);
        });
    t.case("デコレータの適用、説明のコメントのタグ、名前付きデコレータの元: デコレータだけ", || {
            assert_diagnostics(&kinds("  @M fn t1(): void;\n  @deco fn t2(): void;\n  @E model T3 { @sl id: string; }\n  fn t4(@M x: string): void;\n  decorator t5 = M();\n  decorator t6 = deco();\n  /**\n   * 説明\n   * @a.M 文章\n   */\n  fn t7(): void;\n}\n"), &[spans(REJECTED, 16, 4, 1), spans(REJECTED, 18, 4, 1), spans(REJECTED, 18, 18, 2), spans(REJECTED, 19, 10, 1), spans(REJECTED, 20, 18, 1), spans(REJECTED, 24, 7, 3)]);
        });
    t.case("名前だけの union のメンバー: 例外、効果、名前だけの union。アームと混ざった union の、名前だけのメンバーは、見ない", || {
            assert_diagnostics(&kinds("  union T1 { M; sl; op1; V; }\n  union T2 { E; XU; EU; }\n  union T3 { eff; FU; }\n  union T4 { A: M; sl; }\n}\n"), &[spans(REJECTED, 16, 14, 1), spans(REJECTED, 16, 17, 2), spans(REJECTED, 16, 21, 3), spans(REJECTED, 16, 26, 1), spans(MEMBER, 19, 9, 2)]);
        });
    t.case("read の reads の先と、bind の状態: 状態だけ", || {
            assert_diagnostics(&kinds("  read fn t1(): M[] reads M;\n  read fn t2(): M[] reads E;\n  read fn t3(): M[] reads sl;\n  bind M to a.*;\n  bind sl to a.*;\n}\n"), &[spans(REJECTED, 16, 27, 1), spans(REJECTED, 17, 27, 1), spans(REJECTED, 19, 8, 1)]);
        });
    t.case("見ない位置: 効果の戻り値、デコレータの宣言の引数の型と付け先、scalar の extends の先の、形の中（型の式そのものは、TYPE_REQ9）", || {
            assert_diagnostics(&kinds("  effect fn t1(): E effects sl.post;\n  decorator fn t4(x: sl);\n  decorator t5 for case of E;\n  decorator fn t7(x: any case of E);\n  scalar T8 extends M[];\n  scalar T9 extends list<M>;\n  scalar T10 extends M?;\n}\n"), &[spans(RESULT, 16, 19, 1), spans(BASE, 20, 21, 1), spans(BASE, 21, 21, 4), spans(BASE, 22, 22, 1)]);
        });
    t.case("classify の対象に、名前だけを、一つ書いた位置は、model、scalar、アームを持つ union、fn、state、状態の分類を受け付け、ほかは `RES_REQ4`", || {
            assert_diagnostics(
                &kinds("  classify T1 of M { A; }\n  classify T2 of S { A; }\n  classify T3 of V { A; }\n  classify T4 of op1 { A; }\n  classify T5 of sl { A; }\n  classify T6 of E { A; }\n  classify T7 of rd { A; }\n  classify T8 of eff { A; }\n  classify T9 of XU { A; }\n  classify T10 of deco { A; }\n  classify T11 of CV { A; }\n  classify SC of sl { A; }\n  classify T12 of SC { A; }\n}\n"),
                &[
                    spans(REJECTED, 21, 18, 1),
                    spans(REJECTED, 22, 18, 2),
                    spans(REJECTED, 23, 18, 3),
                    spans(REJECTED, 24, 18, 2),
                    spans(REJECTED, 25, 19, 4),
                    spans(REJECTED, 26, 19, 2),
                    spans(SUBJECT, 28, 19, 2),
                ],
            );
        });
    t.case("classify の対象の、名前だけでない型の式と、ケースの `X as T` の `T` は、型の式", || {
            assert_diagnostics(
                &kinds("  classify T1 of sl? { A; }\n  classify T2 of string { A: string as E; B: string as sl[]; D: string as S; }\n}\n"),
                &[spans(REJECTED, 16, 18, 2), spans(REJECTED, 17, 40, 1), spans(REJECTED, 17, 56, 2)],
            );
        });
    t.case(
            "見ない位置: classify の、二つ以上の対象と、ケースの `as` の前の `X`",
            || {
                let got = parse_with(
                    &[(
                        PATH,
                        &kinds(
                            "  classify T1 of sl, E { A; }\n  classify T2 of M { A: E as M; }\n  classify T3 of M { A: E as else; }\n  classify T4 of M { A: E as none; }\n}\n",
                        ),
                    )],
                    &[],
                );
                assert!(got.iter().all(|d| d.code != REJECTED), "{got:?}");
            },
        );
    t.case(
        "index のキー、ambient の型、例外の形も、型の式",
        || {
            assert_diagnostics(
                &kinds(
                    "  model I { [k: E]: string; }\n  ambient label: E;\n  exception X: E { }\n}\n",
                ),
                &[
                    spans(REJECTED, 16, 17, 1),
                    spans(REJECTED, 17, 18, 1),
                    spans(REJECTED, 18, 16, 1),
                ],
            );
        },
    );
    t.case(
        "名前だけの union を受け付ける位置は、メンバーの種類を、見ない",
        || {
            assert_diagnostics(
                &kinds("  fn t1(): void throws FU;\n  fn t2(): void effects XU { }\n}\n"),
                &[],
            );
        },
    );
    t.case("read と効果は、implicit の付いたものを含む", || {
            assert_diagnostics(
                &kinds("  implicit read fn ird(): M[];\n  implicit effect fn ieff(m: M);\n  fn t1(): void reads ird effects ieff { }\n  union T2 { ieff; }\n}\n"),
                &[],
            );
        });
    t.case(
        "ambient の値を指す名前は、型の式でも、reads の節でも、RES_REQ4",
        || {
            assert_diagnostics(
                &kinds(
                    "  ambient amb: M;\n  model T { x: amb; }\n  fn t1(): void reads amb { }\n}\n",
                ),
                &[spans(REJECTED, 17, 16, 3), spans(REJECTED, 18, 23, 3)],
            );
        },
    );
    t.case(
        "頭に誤りがあって欠けたメンバーは、union の種類に、数えない",
        || {
            let got = parse_with(
                &[(
                    PATH,
                    "exception E;\nunion U { A: ; E; }\nmodel T { u: U; }\n",
                )],
                &[],
            );
            let rejected: Vec<_> = got.iter().filter(|found| found.code == REJECTED).collect();
            assert_eq!(rejected.len(), 1, "{got:?}");
            assert_eq!(
                rejected[0].range.as_ref().map(|range| range.start.line),
                Some(3)
            );
        },
    );
    t.case(
        "効果の宛先 `effects S.op` は、名前の全体が、宣言を指せば、`RES_REQ4`",
        || {
            assert_diagnostics(
                "namespace q {\n  model post { id: string; }\n}\neffect fn e(): effects q.post;\n",
                &[spans(REJECTED, 4, 24, 6)],
            );
        },
    );
    t.case("`any effect on` の後ろの名前は、宣言を指していても、見ない", || {
            assert_diagnostics(
                "namespace q {\n  model post { id: string; }\n}\ndecorator fn d(e: any effect on q.post);\n",
                &[],
            );
        });
    t.case(
        "修飾した名前でも、位置は、名前の全体",
        || {
            assert_diagnostics(
                "namespace b {\n  exception BE;\n}\nnamespace c {\n  model T { x: b.BE; }\n}\n",
                &[spans(REJECTED, 5, 16, 4)],
            );
        },
    );
    t.case(
        "語彙のファイルに書いた名前と、語彙の宣言を指す名前も、同じ",
        || {
            assert_with(
                &[(PATH, "model T { x: v.E; }\n")],
                &[(
                    HTTP,
                    "namespace v {\n  exception E;\n  model U { y: E; }\n}\n",
                )],
                &[
                    in_file(spans(REJECTED, 3, 16, 1), HTTP),
                    spans(REJECTED, 1, 14, 3),
                ],
            );
        },
    );
    t.case(
        "scalar の `extends` の先に書いた、`on` の付いた型の式の中の名前は、見ない",
        || {
            let got = parse_with(&[(PATH, &kinds("  scalar K extends M on CV.A;\n}\n"))], &[]);
            assert_eq!(codes(&got), [BASE]);
        },
    );
    t.case(
        "頭に誤りのある宣言を指す名前は、診断にしない",
        || {
            let got = parse_with(&[(PATH, "exception B(;\nmodel T { x: B; }\n")], &[]);
            assert!(!got.is_empty(), "want the syntax diagnostic");
            assert!(got.iter().all(|found| found.code != REJECTED), "{got:?}");
        },
    );
    t.case("診断の並びは、見つからない名前、曖昧な名前の後ろ", || {
            let got = parse_with(
                &[(
                    PATH,
                    "namespace a {\n  fn x(): void;\n  namespace x { model Y { id: string; } }\n}\nexception E;\nmodel T { a: E; b: a.x.Y; c: Nope; }\n",
                )],
                &[],
            );
            let codes: Vec<&str> = got.iter().map(|found| found.code.as_str()).collect();
            assert_eq!(codes, [MISSING, AMBIGUOUS, REJECTED], "{got:?}");
        });
    t.case(
        "診断は、重さが error で、ファイルは、名前を書いたファイル",
        || {
            let got = parse_with(&[(PATH, "exception E;\nmodel T { x: E; }\n")], &[]);
            assert_eq!(got.len(), 1, "{got:?}");
            assert_eq!(got[0].severity, Severity::Error);
            assert_eq!(got[0].code, REJECTED);
            assert_eq!(got[0].file.as_deref(), Some(PATH));
            assert!(!got[0].message.is_empty());
        },
    );
    t.case(
            "遷移の宛先 `X` は、state と、状態の分類を受け付ける。op の `calls` の節は、`implicit` の付かない op、read、効果を受け付ける。`implicit calls` の節は、`implicit` の付いたものも、受け付ける。`on` の後ろのケースと、行の遷移の `as` の後ろの名前は、宣言そのものを、受け付けない",
            || {
                assert_eq!(
                    marked("namespace k {\n  classify C of a.M { A; }\n}\nnamespace a {\n  model M { id: string; }\n  exception E;\n  state s: list<M>;\n  classify Kind of M { A; B; }\n  classify Stock of s { None; Some; }\n  classify Failure of any exception { Soft: any exception as E; Rest: any exception as else; }\n  fn leaf(): void;\n  read fn rd(): M[] reads s;\n  effect fn ef(m: M): effects s.post;\n  implicit fn note(t: string);\n  implicit read fn pick(): M[];\n  implicit effect fn put(m: M);\n  effect fn r1(): effects s as Empty -> HasItems;\n  effect fn r2(): effects Stock as None -> Some;\n  effect fn r3(): effects Kind as A -> B;\n  effect fn r4(): effects M as A -> B;\n  effect fn r5(): effects Failure as Soft -> Rest;\n  fn c1(): calls leaf, rd, ef;\n  fn c2(): calls note, pick, put, M;\n  decorator fn d1(): implicit calls leaf, rd, ef, note;\n  decorator d3 for read fn: implicit calls pick;\n  decorator d4 for effect fn: implicit calls put;\n  decorator fn d2(): implicit calls M;\n  fn o1(m: M on k.C): void;\n  effect fn w1(m: M): effects s.post as k.C;\n}\n"),
                    marks(&[("RES_REQ4", "Kind"), ("RES_REQ4", "M"), ("RES_REQ4", "Failure"), ("RES_REQ4", "note"), ("RES_REQ4", "pick"), ("RES_REQ4", "put"), ("RES_REQ4", "M"), ("RES_REQ4", "M"), ("RES_REQ4", "k.C"), ("RES_REQ4", "k.C")])
                );
            },
        );
}

pub(super) fn analyzer_req26(t: &mut Suite) {
    t.case(
        "誤りのない仕様: IR と、空の診断を返す",
        || {
            let content = "scalar S extends string;\n";
            let got = analyzed(&[(PATH, content)], &[]);
            assert_eq!(got.diagnostics, []);
            assert_eq!(
                scalars(&got.program, ""),
                [&plain_scalar(
                    "S",
                    span_of(PATH, content, "scalar S extends string;"),
                    Some(core_type(CoreName::String)),
                )]
            );
        },
    );
    t.case(
        "構文の誤りのある宣言があっても、IR を返す: ほかの宣言は、IR に入る",
        || {
            let got = analyzed(
                &[(PATH, "scalar A extends ;\nscalar B extends string;\n")],
                &[],
            );
            assert_eq!(codes(&got.diagnostics), [SYN]);
            let program = got.program;
            let names: Vec<&str> = scalars(&program, "")
                .iter()
                .map(|s| s.name.as_str())
                .collect();
            assert_eq!(names, ["B"]);
        },
    );
    t.case(
        "名前の誤りと、型の誤りがあっても、IR を返す: 誤りのある宣言も、IR に入る",
        || {
            let got = analyzed(
                &[(PATH, "scalar A extends Nope;\nscalar B extends string[];\n")],
                &[],
            );
            assert_eq!(codes(&got.diagnostics), [MISSING, BASE]);
            let program = got.program;
            let names: Vec<&str> = scalars(&program, "")
                .iter()
                .map(|s| s.name.as_str())
                .collect();
            assert_eq!(names, ["A", "B"]);
        },
    );
    t.case("診断は、op `parse` が返すものと同じ", || {
            let vocabulary = [(HTTP, "namespace http {\n  scalar V extends Gone;\n}\n")];
            for content in [
                "",
                "scalar S extends string;\n",
                "scalar A extends ;\nmodel M { x: Nope; }\nscalar B extends B;\nexception E;\nmodel T { e: E; }\nmodel T { }\n",
            ] {
                let files = [(PATH, content)];
                assert_eq!(
                    analyzed(&files, &vocabulary).diagnostics,
                    parse_with(&files, &vocabulary),
                    "{content}"
                );
            }
        });
}
