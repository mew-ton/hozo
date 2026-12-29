use super::*;

pub(super) fn cases(t: &mut Suite) {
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
}
