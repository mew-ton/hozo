//! `Requirement.ANALYZER_REQ3` のケース。

use super::*;

pub(super) fn analyzer_req3(t: &mut Suite) {
    t.case("64 ビット符号付きの範囲の端と、ナノ秒で収まる duration に、リテラルの診断はない", || {
            assert_diagnostics(
                "@m.between(-9223372036854775808, 9223372036854775807)\n@m.wait(9223372036s)\n@m.wait(106751d)\nfn f();\n",
                &[spans(MISSING, 1, 2, 9), spans(MISSING, 2, 2, 6), spans(MISSING, 3, 2, 6)],
            );
        });
    let cases: &[(&str, &str, &'static str)] = &[
        (
            "effect の引数の型の、範囲を超える整数",
            "effect fn add(n: 9223372036854775808): effects users.post;\n",
            "9223372036854775808",
        ),
        (
            "classify の対象の、範囲を超える整数",
            "classify Stage of 9223372036854775808 { }\n",
            "9223372036854775808",
        ),
        (
            "デコレータの引数の、上の端を超える整数",
            "@m.limit(9223372036854775808)\nfn f();\n",
            "9223372036854775808",
        ),
        (
            "デコレータの引数の、下の端を超える整数",
            "@m.limit(-9223372036854775809)\nfn f();\n",
            "-9223372036854775809",
        ),
        (
            "ナノ秒で範囲を超える、秒の duration",
            "@m.wait(9223372037s)\nfn f();\n",
            "9223372037s",
        ),
        (
            "ナノ秒で範囲を超える、日の duration",
            "@m.wait(106752d)\nfn f();\n",
            "106752d",
        ),
        (
            "リテラルの型の、範囲を超える整数",
            "model M {\n  n: 9223372036854775808;\n}\n",
            "9223372036854775808",
        ),
        (
            "配線の呼び出しの引数の、範囲を超える整数",
            "fn f() {\n  g(9223372036854775808);\n}\n",
            "9223372036854775808",
        ),
    ];
    for (name, content, literal) in cases {
        t.case(name, || assert_diagnostics(content, &[at(LIT, literal)]));
    }
    t.case(
        "classify のケースの、範囲を超える整数",
        || {
            assert_diagnostics(
                "classify K of M {\n  Big: 9223372036854775808 as M;\n}\n",
                &[spans(MISSING, 1, 15, 1), at(LIT, "9223372036854775808")],
            );
        },
    );
    // 名前空間の頭にある、型の範囲を超えるリテラルは、順序の違反になる（決定 ANALYZER_ADR16 の段の表、`Mistakes.scopes`）。
    t.case("名前空間の頭にあれば、順序の違反", || {
        assert_diagnostics(
            "namespace 9223372036854775808 { }",
            &[at(SYN, "9223372036854775808")],
        );
    });
    let more: &[(&str, &str)] = &[
        (
            "op の戻り値の型の、範囲を超える整数",
            "fn f(): 9223372036854775808 throws Taken;\n",
        ),
        (
            "効果の戻り値の型の、範囲を超える整数",
            "effect fn add(): 9223372036854775808 effects users.post;\n",
        ),
        (
            "名前付きのデコレータの宣言の、範囲を超える整数",
            "decorator alias = plain(9223372036854775808);\n",
        ),
    ];
    for (name, content) in more {
        t.case(name, || {
            assert_diagnostics(content, &[at(LIT, "9223372036854775808")]);
        });
    }
    t.case("配線の、アームの本体の、範囲を超える整数", || {
            assert_diagnostics(
                "fn f() {\n  match (x by K) {\n    A => 9223372036854775808;\n    C => g();\n  };\n}\n",
                &[
                    spans(MISSING, 2, 10, 1),
                    spans(MISSING, 2, 15, 1),
                    at(LIT, "9223372036854775808"),
                    spans(MISSING, 4, 10, 1),
                ],
            );
        });
    t.case(
        "配線の、disjoint のアームの、範囲を超える整数",
        || {
            assert_diagnostics(
                "fn f() {\n  disjoint {\n    f(9223372036854775808);\n    g();\n  }\n}\n",
                &[at(LIT, "9223372036854775808"), spans(MISSING, 4, 5, 1)],
            );
        },
    );
    t.case(
        "範囲に収まる整数は、名前の位置にあれば、順序の違反",
        || {
            assert_diagnostics(
                "fn 9223372036854775807();\n",
                &[at(SYN, "9223372036854775807")],
            );
        },
    );
}
