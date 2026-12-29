use super::*;

pub(super) fn cases(t: &mut Suite) {
    t.case(
        "タグ: 名前空間の説明のコメントにも、言語のタグは書ける",
        || {
            assert_diagnostics(
                "/**\n * 説明\n * @see a.b\n */\nnamespace a {\n  fn b();\n}\n",
                &[],
            );
        },
    );
    // 字句の読み（`plugins/language/spec/grammar.hozo`「リテラル」「識別子」）と、本体の要素と宣言の、終わりの字句。
    t.case(
        "小数のリテラルは、「.」の後ろに数字が要る: 「1.」は、整数と「.」",
        || {
            assert_diagnostics("model M { n: 1.; }\n", &[at(SYN, ".")]);
        },
    );
    t.case(
        "model: フィールドの名前に、export を書ける",
        || {
            assert_diagnostics("model M { export: int; }\n", &[]);
        },
    );
    t.case(
        "union: 名前だけのメンバーの、二つ目から後ろの要素に、予約語は書けない",
        || {
            assert_diagnostics("union U { a.else; }\n", &[at(SYN, "a.else")]);
        },
    );
    t.case("op: 引数の型に、丸括弧は書けない", || {
        assert_diagnostics("fn f(a: (int));\n", &[spans(SYN, 1, 9, 1)]);
    });
    t.case(
        "model: フィールドの終わりの「;」が足りなければ、本体を閉じる「}」",
        || {
            assert_diagnostics("model M { x: int }\n", &[at(SYN, "}")]);
        },
    );
    t.case(
        "model: 本体を閉じないまま、ファイルが終わる",
        || {
            assert_diagnostics("model M {\n", &[at_end(SYN)]);
        },
    );
    t.case(
        "model: 本体の、最後のフィールドの後ろで、ファイルが終わる",
        || {
            assert_diagnostics("model M { x: int;\n", &[at_end(SYN)]);
        },
    );
    t.case("ファイルの頭の、対のない「}」", || {
        assert_diagnostics("}\nfn g();\n", &[spans(SYN, 1, 1, 1)]);
    });
    t.case("名前空間の後ろの、対のない「}」", || {
        assert_diagnostics("namespace a {\n}\n}\nfn g();\n", &[spans(SYN, 3, 1, 1)]);
    });
    t.case("宣言の後ろの、対のない「}」", || {
        assert_diagnostics("fn f();\n}\nfn g();\n", &[spans(SYN, 2, 1, 1)]);
    });
    // 本体のない宣言の終端は `;`（`plugins/language/spec/grammar.hozo`「関数の宣言」「exception / effect / read」）。
    let unclosed_ends: &[(&str, &str, i64)] = &[
        ("op: 本体のない宣言の後ろの「}」", "fn f() }\n", 8),
        (
            "exception: 本体のない宣言の後ろの「}」",
            "exception E }\n",
            13,
        ),
    ];
    for (name, content, col) in unclosed_ends {
        t.case(name, || {
            assert_diagnostics(content, &[spans(SYN, 1, *col, 1)]);
        });
    }
    t.case(
        "デコレータの適用: 閉じない引数の並びの後ろの「;」",
        || {
            assert_diagnostics("@a.b(1;\nfn f();\n", &[spans(SYN, 1, 7, 1)]);
        },
    );
    t.case(
        "デコレータの適用: 閉じない引数の並びの後ろの、宣言の頭",
        || {
            assert_diagnostics("@a.b(1\nfn f(x: int);\n", &[spans(SYN, 2, 1, 2)]);
        },
    );
    t.case("タグ: 名前のない @throws", || {
        assert_diagnostics("/**\n * @throws\n */\nfn f();\n", &[starts(SYN, "@throws")]);
    });
}
