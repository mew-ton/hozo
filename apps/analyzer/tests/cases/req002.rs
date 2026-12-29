//! `Requirement.ANALYZER_REQ2` のケース。

use super::*;

pub(super) fn analyzer_req2(t: &mut Suite) {
    // `$` と、ASCII でない英字は、どの字句にもならない（`plugins/language/spec/grammar.hozo`「識別子」「記号」）。
    t.case("宣言の名前の位置の、読めない文字", || {
        assert_diagnostics("model $ { }", &[at(SYN, "$")]);
    });
    t.case("フィールドの中の、読めない文字", || {
        assert_diagnostics("model A { x $ int; }", &[at(SYN, "$")]);
    });
    t.case("型の位置の、ASCII でない英字", || {
        assert_diagnostics("state s: 型;", &[at(SYN, "型")]);
    });
    t.case(
        "全角の空白（U+3000）は、読めない字句",
        || {
            assert_diagnostics("model A\u{3000}{ }", &[at(SYN, "\u{3000}")]);
        },
    );
    t.case(
        "フォームフィード（U+000C）は、読めない字句",
        || {
            assert_diagnostics("model A\u{000C}{ }", &[at(SYN, "\u{000C}")]);
        },
    );
    t.case("スペース、タブ、LF、CR は、空白", || {
        assert_diagnostics("model A\t{\r\n  x: int;\r\n}\r\n", &[]);
    });
    t.case("effect の名前の位置の、読めない文字", || {
        assert_diagnostics("effect fn $(): effects users.post;", &[at(SYN, "$")]);
    });
    t.case(
        "デコレータの宣言の名前の位置の、読めない文字: 表に入らない",
        || {
            assert_diagnostics(
                "decorator $ for model;\ndecorator $ for model;\n",
                &[spans(SYN, 1, 11, 1), spans(SYN, 2, 11, 1)],
            );
        },
    );
    t.case(
        "classify の名前の位置の、読めない文字",
        || {
            assert_diagnostics("classify $ of carts { }", &[at(SYN, "$")]);
        },
    );
    t.case(
        "classify のケースの名前の位置の、読めない文字",
        || {
            assert_diagnostics(
                "classify K of M {\n  $;\n}\n",
                &[spans(MISSING, 1, 15, 1), at(SYN, "$")],
            );
        },
    );
    t.case("配線の文の中の、読めない文字", || {
        assert_diagnostics("fn f() {\n  g($);\n}\n", &[at(SYN, "$")]);
    });
    let more: &[(&str, &str)] = &[
        ("型の、形の語の中の、読めない文字", "state s: list<$>;"),
        (
            "デコレータの適用の引数の、読めない文字",
            "@a.b($)\nmodel M { id: string; }\n",
        ),
        ("op の節の、読めない文字", "fn f(): User throws $;"),
        ("効果の宛先の、読めない文字", "effect fn add(): effects $;"),
        ("classify の対象の、読めない文字", "classify K of $ { }"),
        (
            "名前付きのデコレータの宣言の、読めない文字",
            "decorator alias = plain($);",
        ),
    ];
    for (name, content) in more {
        t.case(name, || assert_diagnostics(content, &[at(SYN, "$")]));
    }
    t.case(
        "classify のケースの型付けの、読めない文字",
        || {
            assert_diagnostics(
                "classify K of M {\n  A: $ as M;\n}\n",
                &[spans(MISSING, 1, 15, 1), at(SYN, "$")],
            );
        },
    );
    t.case(
        "配線の、アームの本体の、読めない文字",
        || {
            assert_diagnostics(
                &op_source("match (x by K) { A => $; C => g(); }"),
                &[
                    spans(MISSING, 1, 17, 1),
                    spans(MISSING, 1, 22, 1),
                    at(SYN, "$"),
                    spans(MISSING, 1, 40, 1),
                ],
            );
        },
    );
    t.case(
        "配線の、disjoint のアームの、読めない文字",
        || {
            assert_diagnostics(
                &op_source("disjoint { f($); g(); }"),
                &[at(SYN, "$"), spans(MISSING, 1, 27, 1)],
            );
        },
    );

    // 数のリテラル（`plugins/language/spec/grammar.hozo`「リテラル」の `Int` と `Duration`）。数字に続く英字が、単位でないとき、
    // `-` の付いた `Duration` は、字句として読めない。どこを指すかは、仕様が決めていないので、比べない。
    let numbers: &[(&str, &str)] = &[
        (
            "数字に、単位でない英字が続く並び",
            "@a.b(5x)\nmodel M { id: string; }\n",
        ),
        (
            "duration のリテラルに、「-」は付けられない",
            "@a.b(-5s)\nmodel M { id: string; }\n",
        ),
    ];
    for (name, content) in numbers {
        t.case(name, || assert_diagnostics(content, &[anywhere(SYN)]));
    }

    // 文字列のリテラルの、エスケープ（`plugins/language/spec/grammar.hozo`「リテラル」の `Escape`）。読めない文字列のどこを指すかは、
    // 仕様が決めていないので、比べない。
    t.case(
        "エスケープ: \\\"、\\\\、\\n、\\t、\\r は、文字列の中に書ける",
        || {
            assert_diagnostics("model M { s: \"a\\\"b\\\\c\\nd\\te\\rf\"; }\n", &[]);
        },
    );
    t.case(
        "エスケープ: \\u{16進数} は、文字列の中に書ける",
        || {
            assert_diagnostics("model M { s: \"ab\\u{1F600}c\\u{41}\"; }\n", &[]);
        },
    );
    let escapes: &[(&str, &str)] = &[
        (
            "エスケープ: \\ の後ろに、エスケープの文字でない文字",
            "model M { s: \"a\\xb\"; }\n",
        ),
        (
            "エスケープ: \\u{ } の中に、16進数がない",
            "model M { s: \"a\\u{}b\"; }\n",
        ),
        (
            "エスケープ: \\u の後ろに、「{」がない",
            "model M { s: \"a\\ux1}\"; }\n",
        ),
        (
            "エスケープ: \\u{ } の中に、16進数でない文字",
            "model M { s: \"a\\u{41x}\"; }\n",
        ),
    ];
    for (name, content) in escapes {
        t.case(name, || assert_diagnostics(content, &[anywhere(SYN)]));
    }

    // 複数行の文字列（`plugins/language/spec/grammar.hozo`「リテラル」の `TextBlock`）。読めない並びのどこを指すかは、仕様が決めて
    // いないので、比べない。
    let blocks: &[(&str, &str)] = &[
        (
            "TextBlock: 中身の行は、字下げで始まる。空白だけの行は、字下げより短くてよい",
            "model M {\n  s: \"\"\"\n    a\n      b\n  \n    \"\"\";\n}\n",
        ),
        (
            "TextBlock: 開きの後ろの空白と、タブの字下げと、空白だけの行のタブ",
            "model M {\n  s: \"\"\"  \n\t\ta\n\t\n\t\t\"\"\";\n}\n",
        ),
        (
            "TextBlock: 改行の \\r\\n と、空の行",
            "model M {\r\n  s: \"\"\"\r\n    a\r\n\r\n    \"\"\";\r\n}\r\n",
        ),
        (
            "TextBlock: 中身の行のない TextBlock",
            "model M {\n  s: \"\"\"\n    \"\"\";\n}\n",
        ),
        (
            "TextBlock: 中身の行の頭の、エスケープ",
            "model M {\n  s: \"\"\"\n  \\n\n  \"\"\";\n}\n",
        ),
        (
            "TextBlock: 中身の、エスケープと、\\\"\"\"",
            "model M {\n  s: \"\"\"\n    a\\n\\\"\"\"\n    \"\"\";\n}\n",
        ),
    ];
    for (name, content) in blocks {
        t.case(name, || assert_diagnostics(content, &[]));
    }
    let broken_blocks: &[(&str, &str)] = &[
        (
            "TextBlock: 開きの後ろに、空白のほかの文字",
            "model M {\n  s: \"\"\"x\n    a\n    \"\"\";\n}\n",
        ),
        (
            "TextBlock: 字下げで始まらない、空白だけでない行",
            "model M {\n  s: \"\"\"\n    a\n  b\n    \"\"\";\n}\n",
        ),
        (
            "TextBlock: 閉じの前に、空白のほかの文字",
            "model M {\n  s: \"\"\"\n    a\n    x\"\"\";\n}\n",
        ),
        (
            "TextBlock: 閉じの前に、空白のほかの文字（中身の行がない）",
            "model M {\n  s: \"\"\"\n    x\"\"\";\n}\n",
        ),
        (
            "TextBlock: 開きと同じ行の閉じ",
            "model M { s: \"\"\"a\"\"\"; }\n",
        ),
        (
            "TextBlock: エスケープでない \\",
            "model M {\n  s: \"\"\"\n    a\\x\n    \"\"\";\n}\n",
        ),
        (
            "TextBlock: 閉じないまま、ファイルが終わる",
            "state s: \"\"\"\n  a\n",
        ),
    ];
    for (name, content) in broken_blocks {
        t.case(name, || assert_diagnostics(content, &[anywhere(SYN)]));
    }
}
