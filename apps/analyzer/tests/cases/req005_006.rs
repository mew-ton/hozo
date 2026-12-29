//! `Requirement.ANALYZER_REQ5` から `Requirement.ANALYZER_REQ6` までのケース。

use super::*;

pub(super) fn analyzer_req5(t: &mut Suite) {
    t.case(
        "同じ名前空間の、同じ名前の宣言は、後の宣言の名前",
        || {
            assert_diagnostics(
                "namespace a {\n  model X { id: string; }\n  model X { id: string; }\n}\n",
                &[spans(DUP, 3, 9, 1)],
            );
        },
    );
    t.case("宣言の種類が違っても、当たる", || {
        assert_diagnostics(
            "namespace a {\n  model Item { id: string; }\n  fn Item(): void;\n}\n",
            &[spans(DUP, 3, 6, 4)],
        );
    });
    t.case("export の有無が違っても、当たる", || {
        assert_diagnostics(
            "namespace a {\n  export model X { id: string; }\n  model X { id: string; }\n}\n",
            &[spans(DUP, 3, 9, 1)],
        );
    });
    t.case("三つ目の宣言も、当たる", || {
        assert_diagnostics(
            "namespace a {\n  model X { id: string; }\n  fn X(): void;\n  state X: int;\n}\n",
            &[spans(DUP, 3, 6, 1), spans(DUP, 4, 9, 1)],
        );
    });
    t.case("グローバルの、同じ名前の宣言", || {
        assert_diagnostics(
            "model G { id: string; }\nexception G;\n",
            &[spans(DUP, 2, 11, 1)],
        );
    });
    t.case("別のスコープの、同じ名前の宣言に、診断はない", || {
            assert_diagnostics(
                "model X { id: string; }\nnamespace a {\n  model X { id: string; }\n}\nnamespace a.sub {\n  model X { id: string; }\n}\nnamespace b {\n  model X { id: string; }\n}\n",
                &[],
            );
        });
    t.case(
        "名前空間の名前と、グローバルの宣言の名前は、比べない",
        || {
            assert_diagnostics(
                "namespace a {\n  model X { id: string; }\n}\ndecorator a for state;\n",
                &[],
            );
        },
    );
    t.case(
        "大文字と小文字の違う名前に、診断はない",
        || {
            assert_diagnostics(
                "namespace a {\n  model Hover { id: string; }\n  fn hover(): void;\n}\n",
                &[],
            );
        },
    );
    t.case("一つのファイルに、二度書いた、同じ名前の名前空間は、一つのスコープ", || {
            assert_diagnostics(
                "namespace a {\n  model X { id: string; }\n}\nnamespace a {\n  model X { id: string; }\n}\n",
                &[spans(DUP, 5, 9, 1)],
            );
        });
    t.case("入れ子で書いた名前空間と、「.」でつないで書いた名前空間は、一つのスコープ", || {
            assert_diagnostics(
                "namespace a {\n  namespace sub {\n    model X { id: string; }\n  }\n}\nnamespace a.sub {\n  model X { id: string; }\n}\n",
                &[spans(DUP, 7, 9, 1)],
            );
        });

    let first = (
        "spec/a.hozo",
        "namespace a {\n  model X { id: string; }\n}\n",
    );
    let second = ("spec/b.hozo", "namespace a {\n\n  fn X(): void;\n}\n");
    t.case(
        "ファイルが分かれた、同じ名前の名前空間は、一つのスコープ",
        || {
            assert_files(
                &[first, second],
                &[in_file(spans(DUP, 3, 6, 1), "spec/b.hozo")],
            );
        },
    );
    t.case("宣言の順は、渡したファイルの順", || {
        assert_files(
            &[second, first],
            &[in_file(spans(DUP, 2, 9, 1), "spec/a.hozo")],
        );
    });
    t.case(
        "三つのファイルの、同じ名前の宣言は、後の二つ",
        || {
            let third = ("spec/c.hozo", "namespace a {\n  state X: int;\n}\n");
            assert_files(
                &[first, second, third],
                &[
                    in_file(spans(DUP, 3, 6, 1), "spec/b.hozo"),
                    in_file(spans(DUP, 2, 9, 1), "spec/c.hozo"),
                ],
            );
        },
    );
    t.case(
        "ファイルが分かれた、グローバルの、同じ名前の宣言",
        || {
            assert_files(
                &[
                    ("spec/a.hozo", "model G { id: string; }\n"),
                    ("spec/b.hozo", "exception G;\n"),
                ],
                &[in_file(spans(DUP, 1, 11, 1), "spec/b.hozo")],
            );
        },
    );

    // 比べる宣言: 名前の読めた宣言（`Requirement.ANALYZER_REQ5`）。
    t.case(
        "頭に構文の誤りのある宣言も、名前が読めれば、表に入る: 前の宣言",
        || {
            assert_diagnostics(
                "model X extends { }\nmodel X { id: string; }\n",
                &[spans(SYN, 1, 17, 1), spans(DUP, 2, 7, 1)],
            );
        },
    );
    t.case(
        "頭に構文の誤りのある宣言も、名前が読めれば、表に入る: 後の宣言",
        || {
            assert_diagnostics(
                "model X { id: string; }\nmodel X extends { }\n",
                &[spans(DUP, 2, 7, 1), spans(SYN, 2, 17, 1)],
            );
        },
    );
    t.case(
        "本体に構文の誤りのある宣言も、表に入る",
        || {
            assert_diagnostics(
                "model X { first second: int; }\nmodel X { id: string; }\n",
                &[spans(SYN, 1, 17, 6), spans(DUP, 2, 7, 1)],
            );
        },
    );
    t.case("bind は、表に入らない", || {
            assert_diagnostics(
                "namespace a {\n  state orders: int;\n  bind orders to store.*;\n  bind orders to other.*;\n}\n",
                &[],
            );
        });
    t.case(
        "どの種類でもない宣言は、表に入らない",
        || {
            assert_diagnostics("model X { id: string; }\nwidget X;\n", &[at(SYN, "widget")]);
        },
    );
    t.case(
        "名前の読めない宣言は、表に入らない",
        || {
            assert_diagnostics(
                "model else { }\nmodel else { }\n",
                &[spans(SYN, 1, 7, 4), spans(SYN, 2, 7, 4)],
            );
        },
    );
    t.case("頭に誤りのある名前空間の中の宣言は、表に入らない", || {
            assert_diagnostics(
                "namespace a.namespace {\n  model X { id: string; }\n  model X { id: string; }\n}\n",
                &[spans(SYN, 1, 11, 11)],
            );
        });
    // 表に入る宣言（`Requirement.ANALYZER_REQ5`、決定 ANALYZER_ADR16）: 一行目の宣言 `X` と、二行目の `state X: int;` が、同じ名前の宣言になるかで、確かめる。
    let clash = spans(DUP, 2, 7, 1);
    let after_name: [(&str, &str, Want); 13] = [
        ("model", "model X extends { }", spans(SYN, 1, 17, 1)),
        ("scalar", "scalar X int;", spans(SYN, 1, 10, 3)),
        (
            "ambient scalar",
            "ambient scalar X int;",
            spans(SYN, 1, 18, 3),
        ),
        ("union", "union X extends Y { }", spans(SYN, 1, 9, 7)),
        ("state", "state X int;", spans(SYN, 1, 9, 3)),
        ("ambient", "ambient X string;", spans(SYN, 1, 11, 6)),
        ("op", "fn X: int;", spans(SYN, 1, 5, 1)),
        ("read fn", "read fn X: int reads s;", spans(SYN, 1, 10, 1)),
        (
            "effect fn",
            "effect fn X: effects rows.post;",
            spans(SYN, 1, 12, 1),
        ),
        ("exception", "exception X Y;", on_line(SYN, 1)),
        ("classify", "classify X M { A; }", spans(SYN, 1, 12, 1)),
        (
            "decorator",
            "decorator X for namespace;",
            spans(SYN, 1, 17, 9),
        ),
        ("decorator fn", "decorator fn X for model;", on_line(SYN, 1)),
    ];
    for (kind, declaration, mistake) in after_name {
        t.case(
            &format!("名前の後ろに誤りのある宣言は、表に入る: {kind}"),
            || {
                assert_diagnostics(
                    &format!("{declaration}\nstate X: int;\n"),
                    &[mistake, clash],
                );
            },
        );
    }
    // 三つ目は、宣言に書いた、宣言のない名前の診断（`RES_REQ1`）。
    let valid: [(&str, &str, &[Want]); 13] = [
        ("model", "model X { id: string; }", &[]),
        ("scalar", "scalar X extends string;", &[]),
        ("ambient scalar", "ambient scalar X;", &[]),
        ("union", "union X { A: M; }", &[spans(MISSING, 1, 14, 1)]),
        ("state", "state X: int;", &[]),
        ("ambient", "ambient X: string;", &[]),
        ("op", "fn X();", &[]),
        (
            "read fn",
            "read fn X(): int reads s;",
            &[spans(MISSING, 1, 24, 1)],
        ),
        (
            "effect fn",
            "effect fn X(): effects rows.post;",
            &[spans(MISSING, 1, 24, 9)],
        ),
        ("exception", "exception X;", &[]),
        (
            "classify",
            "classify X of M { A; }",
            &[spans(MISSING, 1, 15, 1)],
        ),
        ("decorator", "decorator X for model;", &[]),
        ("decorator fn", "decorator fn X();", &[]),
    ];
    for (kind, declaration, missing) in valid {
        t.case(
            &format!("誤りのない宣言は、表に入る: {kind}"),
            || {
                let mut wants = missing.to_vec();
                wants.push(clash);
                assert_diagnostics(&format!("{declaration}\nstate X: int;\n"), &wants);
            },
        );
        t.case(
            &format!("修飾に誤りのある宣言は、表に入る: {kind}"),
            || {
                assert_diagnostics(
                    &format!("export export {declaration}\nstate X: int;\n"),
                    &[on_line(SYN, 1), clash],
                );
            },
        );
    }
    // 三つ目は、宣言に書いた、宣言のない名前の診断（`RES_REQ1`）。位置は、本体の誤りより前。
    let broken_body: [(&str, &str, &[Want]); 5] = [
        ("union", "union X { B C: M; }", &[]),
        (
            "classify",
            "classify X of M { default; }",
            &[spans(MISSING, 1, 15, 1)],
        ),
        ("op", "fn X() { val = g(); }", &[]),
        (
            "exception",
            "exception X: E { val = g(); }",
            &[spans(MISSING, 1, 14, 1)],
        ),
        (
            "decorator fn",
            "decorator fn X(next: fn) { next(); val = g(); }",
            &[],
        ),
    ];
    for (kind, declaration, missing) in broken_body {
        t.case(
            &format!("本体に誤りのある宣言は、表に入る: {kind}"),
            || {
                let mut wants = missing.to_vec();
                wants.extend([on_line(SYN, 1), clash]);
                assert_diagnostics(&format!("{declaration}\nstate X: int;\n"), &wants);
            },
        );
    }
    t.case(
            "デコレータの宣言どうしは、付け先が一つも重ならなければ、当たらない",
            || {
                assert_diagnostics(
                    "decorator where(column: string) for read fn;\ndecorator where(column: string) for param;\n",
                    &[],
                );
            },
        );
    t.case(
        "デコレータの宣言どうしは、付け先が一つでも重なれば、当たる",
        || {
            assert_diagnostics(
                "decorator d for model, read fn;\ndecorator d for read fn;\n",
                &[spans(DUP, 2, 11, 1)],
            );
        },
    );
    t.case(
        "decorator fn の付け先は op。for op を含む宣言と、当たる",
        || {
            assert_diagnostics(
                "decorator d for model, op;\ndecorator fn d();\n",
                &[spans(DUP, 2, 14, 1)],
            );
        },
    );
    t.case(
        "デコレータの宣言と、ほかの種類の宣言は、付け先によらず、当たる",
        || {
            assert_diagnostics(
                "decorator d for param;\nmodel d { }\n",
                &[spans(DUP, 2, 7, 1)],
            );
        },
    );
    t.case(
        "デコレータの宣言の名前は、予約語でも、表に入る",
        || {
            assert_diagnostics(
                "decorator effects for op, model;\ndecorator fn effects();\n",
                &[spans(DUP, 2, 14, 7)],
            );
        },
    );
    t.case(
        "予約語の名前の、名前の後ろに誤りのあるデコレータの宣言も、表に入る",
        || {
            assert_diagnostics(
                "decorator default for namespace;\ndecorator fn default();\n",
                &[spans(SYN, 1, 23, 9), spans(DUP, 2, 14, 7)],
            );
        },
    );
    // 名前までに誤りのある宣言: 同じ宣言を、二行に書いても、同じ名前の宣言にならない。位置は、名前の位置の字句。
    let before_name: [(&str, &str, i64); 13] = [
        ("model", "model 1 { }", 7),
        ("scalar", "scalar 1 extends string;", 8),
        ("ambient scalar", "ambient scalar 1;", 16),
        ("union", "union 1 { }", 7),
        ("state", "state 1: int;", 7),
        ("ambient", "ambient 1: string;", 9),
        ("op", "fn 1();", 4),
        ("read fn", "read fn 1(): int reads s;", 9),
        ("effect fn", "effect fn 1(): effects rows.post;", 11),
        ("exception", "exception 1;", 11),
        ("classify", "classify 1 of M { A; }", 10),
        ("decorator", "decorator 1 for model;", 11),
        ("decorator fn", "decorator fn 1();", 14),
    ];
    for (kind, declaration, col) in before_name {
        t.case(
            &format!("名前までに誤りのある宣言は、表に入らない: {kind}"),
            || {
                assert_diagnostics(
                    &format!("{declaration}\n{declaration}\n"),
                    &[spans(SYN, 1, col, 1), spans(SYN, 2, col, 1)],
                );
            },
        );
    }
    t.case(
        "fn のない read は、名前までの誤りで、表に入らない",
        || {
            assert_diagnostics(
                "read X(): int reads s;\nstate X: int;\n",
                &[spans(SYN, 1, 6, 1)],
            );
        },
    );
    t.case(
        "fn のない effect は、名前までの誤りで、表に入らない",
        || {
            assert_diagnostics(
                "effect X(): effects rows.post;\nstate X: int;\n",
                &[spans(SYN, 1, 8, 1)],
            );
        },
    );
    t.case(
        "decorator fn の後ろに、名前がなければ、名前までの誤り",
        || {
            assert_diagnostics("decorator fn();\n", &[spans(SYN, 1, 13, 1)]);
        },
    );
    t.case(
            "fn は、デコレータの宣言の名前にならない: 名前までの誤りで、位置は、二つ目の fn。表に入らない",
            || {
                assert_diagnostics(
                    "decorator fn fn();\ndecorator fn fn();\n",
                    &[spans(SYN, 1, 14, 2), spans(SYN, 2, 14, 2)],
                );
            },
        );
    t.case(
        "decorator の直後の fn は、頭の語: decorator fn for model; の名前は for で、表に入る",
        || {
            assert_diagnostics(
                "decorator fn for model;\ndecorator for for model;\n",
                &[on_line(SYN, 1), spans(DUP, 2, 11, 3)],
            );
        },
    );
    t.case(
        "decorator fn の後ろの名前付きの形は、decorator fn の形として読む: 診断は「=」で、表に入る",
        || {
            assert_diagnostics(
                "decorator fn m = @x;\nstate m: int;\n",
                &[spans(SYN, 1, 16, 1), spans(DUP, 2, 7, 1)],
            );
        },
    );
    t.case(
        "名前の後ろに誤りのある bind も、表に入らない",
        || {
            assert_diagnostics("bind X other.*;\nstate X: int;\n", &[spans(SYN, 1, 8, 5)]);
        },
    );
    t.case(
        "どの種類でもない宣言は、前に書いても、表に入らない。診断の位置は、先端の、最初の字句",
        || {
            assert_diagnostics("export widget X;\nstate X: int;\n", &[spans(SYN, 1, 8, 6)]);
        },
    );
    // 行のスコープ（`Declaration.namespace`）。
    t.case(
            "頭に誤りのある宣言の行のスコープ: 入れ子の名前空間",
            || {
                assert_diagnostics(
                    "namespace a {\n  namespace b {\n    model X extends { }\n  }\n}\nnamespace a.b {\n  fn X();\n}\n",
                    &[spans(SYN, 3, 21, 1), spans(DUP, 7, 6, 1)],
                );
            },
        );
    t.case(
            "頭に誤りのある宣言の行のスコープ: 外の名前空間の、同じ名前の宣言とは、当たらない",
            || {
                assert_diagnostics(
                    "namespace a {\n  model X { id: string; }\n  namespace b {\n    model X extends { }\n  }\n}\n",
                    &[spans(SYN, 4, 21, 1)],
                );
            },
        );
    t.case(
        "頭に誤りのある宣言の行のスコープ: ファイルの直下の宣言は、グローバル",
        || {
            assert_diagnostics(
                "model X extends { }\nnamespace a {\n  model X { id: string; }\n}\nfn X();\n",
                &[spans(SYN, 1, 17, 1), spans(DUP, 5, 4, 1)],
            );
        },
    );
    t.case(
        "頭に誤りのある宣言の行のスコープ: ファイルが分かれた、同じ名前の名前空間",
        || {
            assert_files(
                &[
                    ("spec/a.hozo", "namespace a {\n  model X extends { }\n}\n"),
                    ("spec/b.hozo", "namespace a {\n  fn X();\n}\n"),
                ],
                &[
                    in_file(spans(SYN, 2, 19, 1), "spec/a.hozo"),
                    in_file(spans(DUP, 2, 6, 1), "spec/b.hozo"),
                ],
            );
        },
    );
    // 仕様の宣言と、語彙の宣言。同じスコープに書くには、仕様が、語彙の名前空間のブロックを書く
    // ので、そのブロックの名前に、RES_REQ8 も出る（`Requirement.ANALYZER_REQ18`）。
    let http = (HTTP, "namespace http {\n  decorator get for state;\n  model Request { path: string; }\n}\nmodel Global { id: string; }\n");
    t.case(
        "語彙の宣言と、同じスコープの、同じ名前の、仕様の宣言は、仕様の宣言の名前",
        || {
            assert_with(
                &[(
                    PATH,
                    "namespace http {\n  model Request { id: string; }\n}\n",
                )],
                &[http],
                &[spans(CLAIM, 1, 11, 4), spans(DUP, 2, 9, 7)],
            );
        },
    );
    t.case(
        "語彙の宣言と、宣言の種類が違っても、当たる",
        || {
            assert_with(
                &[(PATH, "namespace http {\n  fn get();\n}\n")],
                &[http],
                &[spans(CLAIM, 1, 11, 4), spans(DUP, 2, 6, 3)],
            );
        },
    );
    t.case(
        "語彙の、グローバルの宣言と、同じ名前の、グローバルの宣言",
        || {
            assert_with(
                &[(PATH, "state Global: int;\n")],
                &[http],
                &[spans(DUP, 1, 7, 6)],
            );
        },
    );
    t.case("語彙の宣言と、別のスコープの、同じ名前の宣言は、RES_REQ6 にならない", || {
            assert_with(
                &[(PATH, "model Request { id: string; }\nnamespace http.sub {\n  model Request { id: string; }\n}\nnamespace a {\n  model Global { id: string; }\n  fn get();\n}\n")],
                &[http],
                &[spans(CLAIM, 2, 11, 8)],
            );
        });
    t.case(
        "語彙の宣言と、名前の重ならない、同じスコープの宣言は、RES_REQ6 にならない",
        || {
            assert_with(
                &[(PATH, "namespace http {\n  model Mine { id: string; }\n}\n")],
                &[http],
                &[spans(CLAIM, 1, 11, 4)],
            );
        },
    );
    t.case(
        "語彙の宣言と、名前の重なる仕様の宣言が、二つあれば、どちらも",
        || {
            assert_with(
                &[(
                    PATH,
                    "namespace http {\n  model Request { id: string; }\n  fn Request();\n}\n",
                )],
                &[http],
                &[
                    spans(CLAIM, 1, 11, 4),
                    spans(DUP, 2, 9, 7),
                    spans(DUP, 3, 6, 7),
                ],
            );
        },
    );
    t.case(
        "語彙の宣言と、名前の重なる仕様の宣言が、二つのファイルにあれば、どちらも",
        || {
            assert_with(
                &[
                    (
                        "spec/a.hozo",
                        "namespace http {\n  model Request { id: string; }\n}\n",
                    ),
                    ("spec/b.hozo", "namespace http {\n  fn Request();\n}\n"),
                ],
                &[http],
                &[
                    in_file(spans(CLAIM, 1, 11, 4), "spec/a.hozo"),
                    in_file(spans(DUP, 2, 9, 7), "spec/a.hozo"),
                    in_file(spans(CLAIM, 1, 11, 4), "spec/b.hozo"),
                    in_file(spans(DUP, 2, 6, 7), "spec/b.hozo"),
                ],
            );
        },
    );
    t.case(
        "仕様の宣言どうしの重なりは、語彙のファイルを渡しても、後の宣言だけ",
        || {
            assert_with(
                &[(
                    PATH,
                    "namespace a {\n  model X { id: string; }\n  model X { id: string; }\n}\n",
                )],
                &[http],
                &[spans(DUP, 3, 9, 1)],
            );
        },
    );
    t.case(
        "頭に誤りのある語彙の宣言も、名前が読めれば、仕様の宣言と当たる",
        || {
            assert_with(
                &[(PATH, "namespace web {\n  model Page { id: string; }\n}\n")],
                &[(WEB, "namespace web {\n  model Page extends { }\n}\n")],
                &[
                    in_file(spans(SYN, 2, 22, 1), WEB),
                    spans(CLAIM, 1, 11, 3),
                    spans(DUP, 2, 9, 4),
                ],
            );
        },
    );
    t.case(
        "語彙のファイルが二つあれば、どちらの宣言とも、比べる",
        || {
            assert_with(
                &[(
                    PATH,
                    "namespace http {\n  fn get();\n}\nnamespace web {\n  fn Page();\n}\n",
                )],
                &[
                    http,
                    (WEB, "namespace web {\n  model Page { id: string; }\n}\n"),
                ],
                &[
                    spans(CLAIM, 1, 11, 4),
                    spans(DUP, 2, 6, 3),
                    spans(CLAIM, 4, 11, 3),
                    spans(DUP, 5, 6, 4),
                ],
            );
        },
    );
    t.case(
            "返す並びは、宣言の表の順: 渡したファイルの順、その中で、書いた順",
            || {
                let got = parse_with(
                    &[
                        (
                            "spec/z.hozo",
                            "namespace b {\n  model Y { id: string; }\n  model Y { id: string; }\n}\n",
                        ),
                        (
                            PATH,
                            "namespace b {\n  model Y { id: string; }\n}\nnamespace a {\n  model X { id: string; }\n}\n",
                        ),
                        (
                            "spec/b.hozo",
                            "namespace a {\n  model X { id: string; }\n}\n",
                        ),
                    ],
                    &[],
                );
                let got: Vec<(&str, Option<&str>, i64)> = got
                    .iter()
                    .map(|d| {
                        let line = d.range.as_ref().map_or(0, |range| range.start.line);
                        (d.code.as_str(), d.file.as_deref(), line)
                    })
                    .collect();
                assert_eq!(
                    got,
                    vec![
                        (DUP, Some("spec/z.hozo"), 3),
                        (DUP, Some(PATH), 2),
                        (DUP, Some("spec/b.hozo"), 2),
                    ]
                );
            },
        );
    t.case(
        "語彙の宣言と重なる宣言と、仕様の宣言どうしで重なる宣言を、宣言の表の順に返す",
        || {
            let got = parse_with(
                &[
                    (
                        "spec/z.hozo",
                        "namespace a {\n  model X { id: string; }\n}\n",
                    ),
                    ("spec/y.hozo", "namespace http {\n  fn get();\n}\n"),
                    (
                        "spec/x.hozo",
                        "namespace a {\n  model X { id: string; }\n}\n",
                    ),
                ],
                &[(HTTP, "namespace http {\n  decorator get for state;\n}\n")],
            );
            let got: Vec<(&str, Option<&str>)> = got
                .iter()
                .filter(|d| d.code == DUP)
                .map(|d| (d.code.as_str(), d.file.as_deref()))
                .collect();
            assert_eq!(
                got,
                vec![(DUP, Some("spec/y.hozo")), (DUP, Some("spec/x.hozo"))]
            );
        },
    );
    t.case(
        "診断は、重さが error で、ファイルは、後の宣言のファイル",
        || {
            let got = parse_with(&[(PATH, "model X { id: string; }\nfn X();\n")], &[]);
            assert_eq!(got.len(), 1, "{got:?}");
            assert_eq!(got[0].severity, Severity::Error);
            assert_eq!(got[0].code, DUP);
            assert_eq!(got[0].file.as_deref(), Some(PATH));
            assert!(!got[0].message.is_empty());
        },
    );
}

pub(super) fn analyzer_req6(t: &mut Suite) {
    for name in CORE_NAMES {
        t.case(&format!("model {name}"), || {
            let content = format!("namespace a {{\n  model {name} {{ x: int; }}\n}}\n");
            let len = i64::try_from(name.len()).unwrap();
            assert_diagnostics(&content, &[spans(CORE, 2, 9, len)]);
        });
    }
    t.case("型と分類の宣言の、五つの種類", || {
            assert_diagnostics(
                "namespace a {\n  model time { at: string; }\n  scalar date extends string;\n  union list { One: P; Two: Q; }\n  exception void;\n  classify nullable of U {\n    One: U as P;\n  }\n}\n",
                &[
                    spans(CORE, 2, 9, 4),
                    spans(CORE, 3, 10, 4),
                    spans(CORE, 4, 9, 4),
                    spans(MISSING, 4, 21, 1),
                    spans(MISSING, 4, 29, 1),
                    spans(CORE, 5, 13, 4),
                    spans(CORE, 6, 12, 8),
                    spans(MISSING, 6, 24, 1),
                    spans(MISSING, 7, 10, 1),
                    spans(MISSING, 7, 15, 1),
                ],
            );
        });
    t.case("ambient の scalar も、型の宣言", || {
        assert_diagnostics(
            "namespace a {\n  ambient scalar duration;\n  ambient unknown: int;\n}\n",
            &[spans(CORE, 2, 18, 8)],
        );
    });
    t.case("ほかの種類の宣言と、名前空間の名前に、診断はない", || {
            assert_diagnostics(
                "namespace a {\n  state items: int;\n  state single: int;\n  fn string(int: int): string;\n  fn void(): void;\n  read fn list(): int reads items;\n  decorator date for model;\n}\nnamespace a.time {\n}\n",
                &[],
            );
        });
    t.case(
        "核の型と形の名前でない名前に、診断はない",
        || {
            assert_diagnostics(
                "namespace a {\n  model String { x: int; }\n  model integer { x: int; }\n}\n",
                &[],
            );
        },
    );
    t.case("グローバルでも、同じ", || {
        assert_diagnostics("model string { text: int; }\n", &[spans(CORE, 1, 7, 6)]);
    });
    t.case(
        "ファイルごとに、そのファイルの診断",
        || {
            assert_files(
                &[
                    ("spec/a.hozo", "model string { text: int; }\n"),
                    (
                        "spec/b.hozo",
                        "namespace b {\n  scalar int extends float;\n}\n",
                    ),
                ],
                &[
                    in_file(spans(CORE, 1, 7, 6), "spec/a.hozo"),
                    in_file(spans(CORE, 2, 10, 3), "spec/b.hozo"),
                ],
            );
        },
    );
    t.case(
        "頭に構文の誤りのある宣言も、名前が読めれば、当たる",
        || {
            assert_diagnostics(
                "model time extends { }\n",
                &[spans(CORE, 1, 7, 4), spans(SYN, 1, 20, 1)],
            );
        },
    );
    t.case(
        "同じ名前の宣言にも当たれば、両方の診断",
        || {
            assert_diagnostics(
                "model int { x: string; }\nmodel int { y: string; }\n",
                &[
                    spans(CORE, 1, 7, 3),
                    spans(DUP, 2, 7, 3),
                    spans(CORE, 2, 7, 3),
                ],
            );
        },
    );
    t.case(
        "修飾に誤りのある宣言も、名前が読めれば、当たる",
        || {
            assert_diagnostics(
                "export export model int { x: string; }\n",
                &[spans(SYN, 1, 8, 6), spans(CORE, 1, 21, 3)],
            );
        },
    );
    t.case("本体に誤りのある宣言も、当たる", || {
        assert_diagnostics(
            "union list { B C: M; }\n",
            &[spans(CORE, 1, 7, 4), on_line(SYN, 1)],
        );
    });
    t.case(
        "名前の後ろに誤りのある classify も、当たる",
        || {
            assert_diagnostics(
                "classify time M { A; }\n",
                &[spans(CORE, 1, 10, 4), spans(SYN, 1, 15, 1)],
            );
        },
    );
    t.case("語彙の宣言にも、当たる。ファイルは、語彙のファイル", || {
            assert_with(
                &[],
                &[(HTTP, "namespace http {\n  model list { x: string; }\n  decorator string for model;\n}\n")],
                &[in_file(spans(CORE, 2, 9, 4), HTTP)],
            );
        });
    t.case(
        "仕様の宣言と、語彙の宣言の、どちらにも当たれば、両方",
        || {
            assert_with(
                &[(PATH, "scalar date extends string;\n")],
                &[(HTTP, "namespace http {\n  exception time;\n}\n")],
                &[in_file(spans(CORE, 2, 13, 4), HTTP), spans(CORE, 1, 8, 4)],
            );
        },
    );
    t.case(
        "ほかの種類の宣言に、診断はない: effect",
        || {
            assert_diagnostics(
                "state items: int;\neffect fn time(): effects items.post;\n",
                &[],
            );
        },
    );
    t.case(
        "診断は、重さが error で、ファイルは、宣言のファイル",
        || {
            let got = parse_with(&[(PATH, "model time { at: string; }\n")], &[]);
            assert_eq!(got.len(), 1, "{got:?}");
            assert_eq!(got[0].severity, Severity::Error);
            assert_eq!(got[0].code, CORE);
            assert_eq!(got[0].file.as_deref(), Some(PATH));
            assert!(!got[0].message.is_empty());
        },
    );
}
