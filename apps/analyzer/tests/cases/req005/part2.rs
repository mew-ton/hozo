use super::*;

pub(super) fn cases(t: &mut Suite) {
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
}
