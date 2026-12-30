use super::*;

pub(super) fn cases(t: &mut Suite) {
    fault_cases(
            t,
            &[
                (
                    "catch のない try の診断は、try のブロックを閉じる「}」の、すぐ後ろの字句: 次の要素の、最初の字句",
                    "try { g(); } k();",
                    &[("k", 0)], &[("k", 0)],
                ),
                (
                    "catch のない try の診断: 次の要素がなければ、囲むブロックを閉じる「}」",
                    "try { g(); }",
                    &[("}", 1)], &[],
                ),
                (
                    "catch のない try の診断: 入れ子のブロックでは、そのブロックを閉じる「}」",
                    "for (val x of xs) { try { g(x); } }",
                    &[("}", 1)], &[("xs", 0)],
                ),
                (
                    "呼び出しでない文の前に書いたデコレータの適用の、頭の誤りの位置は、適用の後ろの字句",
                    "@m val x = g(); k();",
                    &[("val", 0)], &[("k", 0)],
                ),
                (
                    "修飾を持つ文の、頭の誤りの位置は、修飾の最初の字句: 説明のコメント",
                    "k(); /** d */ g();",
                    &[("/** d */", 0)], &[("k", 0)],
                ),
                (
                    "修飾を持つ try の文の、頭の誤りの位置は、修飾の最初の字句",
                    "/** d */ try { g(); } catch (e) { h(); }",
                    &[("/** d */", 0)], &[],
                ),
                (
                    "修飾を持つアームの、頭の誤りの位置は、修飾の最初の字句",
                    "match (m by K) { /** d */ A => g(); B => h(); }",
                    &[("/** d */", 0)], &[("K", 0), ("m", 1), ("h", 1)],
                ),
                (
                    "誤りのある要素の中のブロック: 頭が catch で、by があれば、アームの並び",
                    "try { g(); } catch (e by K extra) { A => h(); else => k(); }",
                    &[("extra", 0)], &[],
                ),
                (
                    "誤りのある要素の中のブロック: by のある catch の、アームの並びの誤り",
                    "try { g(); } catch (e by K extra) { A => h(); else => k(); B => g(); }",
                    &[("extra", 0), ("B", 0)], &[],
                ),
                (
                    "誤りのある要素の中のブロック: 頭が catch なら、最後に throw の文を書ける",
                    "try { g(); } catch (e extra) { h(); throw e; }",
                    &[("extra", 0)], &[],
                ),
                (
                    "誤りのある要素の中のブロック: 頭が catch でも、最後でない throw の文は、並びの誤り",
                    "try { g(); } catch (e extra) { throw e; h(); }",
                    &[("extra", 0), ("throw", 0)], &[],
                ),
                (
                    "誤りのある要素の中のブロック: 先端に match があれば、アームの並び",
                    "val = match (m by K) { A => g(); B => h(); }",
                    &[("=", 0)], &[],
                ),
                (
                    "誤りのある要素の中のブロック: 先端に match があれば、アームの数も、数える",
                    "val = match (m by K) { }",
                    &[("=", 0), ("}", 0)], &[],
                ),
                (
                    "誤りのある要素の中のブロック: 引数に書いた match の波括弧も、アームの並び",
                    "g(match (m by K) { A => 1; B => 2; }); k();",
                    &[("match", 0)], &[("k", 0)],
                ),
                (
                    "誤りのある要素の中のブロック: アームの本体に書いた match の波括弧も、アームの並び",
                    "match (m by K) { A => match (n by L) { B => g(); else => h(); }; C => h(); }",
                    &[("match", 1)], &[("K", 0), ("m", 1), ("h", 3)],
                ),
                (
                    "誤りのある要素の中のブロック: 頭が disjoint で、次が「{」なら、disjoint のアームの並び",
                    "/** d */ disjoint { g(); return x; }",
                    &[("/** d */", 0), ("return", 0)], &[],
                ),
                (
                    "誤りのある要素の中のブロック: disjoint のアームの数も、数える",
                    "/** d */ disjoint { g(); }",
                    &[("/** d */", 0), ("}", 0)], &[],
                ),
                (
                    "誤りのある要素の中のブロック: 先端に「=>」があれば、最後に throw の文を書ける",
                    "match (m by K) { A | B => { g(); throw E; }; C => h(); }",
                    &[("|", 0)], &[("K", 0), ("m", 1), ("h", 2)],
                ),
                (
                    "誤りのある要素の中のブロック: 先端に「=>」があっても、最後でない throw の文は、並びの誤り",
                    "match (m by K) { A | B => { throw E; g(); }; C => h(); }",
                    &[("|", 0), ("throw", 0)], &[("K", 0), ("m", 1), ("h", 2)],
                ),
                (
                    "誤りのある要素の中のブロック: ほかは、文の並び（for）",
                    "for (val of xs) { g(); throw E; }",
                    &[("of", 0), ("throw", 0)], &[],
                ),
                (
                    "誤りのある要素の中のブロック: ほかは、文の並び（try）",
                    "try now { g(); throw E; } catch (e) { h(); }",
                    &[("now", 0), ("throw", 0)], &[],
                ),
            ],
        );
    t.case(
        "並びの誤りの字句が、読めない字句なら、並びの誤りの診断は、出ない: アーム",
        || {
            assert_diagnostics(
                &op_source("match (m by K) { A => g(); else => h(); $ => k(); }"),
                &[
                    spans(MISSING, 1, 17, 1),
                    spans(MISSING, 1, 22, 1),
                    spans(MISSING, 1, 32, 1),
                    spans(MISSING, 1, 45, 1),
                    at(SYN, "$"),
                ],
            );
        },
    );
    t.case(
        "並びの誤りの字句が、範囲を超えるリテラルなら、並びの誤りの診断は、出ない: アーム",
        || {
            assert_diagnostics(
                &op_source("match (m by K) { A => g(); else => h(); 9223372036854775808 => k(); }"),
                &[
                    spans(MISSING, 1, 17, 1),
                    spans(MISSING, 1, 22, 1),
                    spans(MISSING, 1, 32, 1),
                    spans(MISSING, 1, 45, 1),
                    at(LIT, "9223372036854775808"),
                ],
            );
        },
    );
    t.case("並びの誤りの字句が、読めない字句なら、並びの誤りの診断は、出ない: catch のない try の、次の要素", || {
            assert_diagnostics(&op_source("try { g(); } $ k();"), &[at(SYN, "$")]);
        });
    t.case("並びの誤りの字句が、範囲を超えるリテラルなら、並びの誤りの診断は、出ない: catch のない try の、次の要素", || {
            assert_diagnostics(
                &op_source("try { g(); } 9223372036854775808 k();"),
                &[at(LIT, "9223372036854775808")],
            );
        });
    tree_cases(
        t,
        &[
            (
                "exception の本体も、文の並び: throw の文は、並びを外した要素",
                "exception Gone: HttpError { throw E; }\n",
                &["Exception: Gone(): HttpError { unread[throw] }"],
            ),
            (
                "decorator fn の本体も、文の並び: 最後の throw の文も、並びを外した要素",
                "decorator fn audited(next: fn) { next(); throw E; }\n",
                &["DecoratorFn: marks=[] audited(next: fn) { next(); unread[throw] }"],
            ),
        ],
    );
    t.case(
            "exception と decorator fn の本体の、並びを外した throw の文は、SYN_REQ3",
            || {
                assert_diagnostics(
                    "exception Gone: HttpError {\n  throw E;\n}\ndecorator fn audited(next: fn) {\n  next();\n  throw E;\n}\n",
                    &[
                        spans(MISSING, 1, 17, 9),
                        spans(SYN, 2, 3, 5),
                        spans(SYN, 6, 3, 5),
                    ],
                );
            },
        );
    body_cases(
        t,
        &[
            (
                "並びを外した要素: throw の文だけの Block",
                "throw E;",
                "{ unread[throw] }",
            ),
            (
                "並びを外した要素: for のブロックの throw の文",
                "for (val i of xs) { throw E; }",
                "{ for (i of xs) { unread[throw] }; }",
            ),
            (
                "並びを外した要素: try のブロックの throw の文",
                "try { throw E; } catch (e) { g(); }",
                "{ try { unread[throw] } catch (e) { g(); }; }",
            ),
            (
                "並びを外した要素: disjoint の、ブロックのアームの throw の文",
                "disjoint { { throw E; } g(); }",
                "{ disjoint { { unread[throw] }; g(); }; }",
            ),
            (
                "並びを外した要素: catch のない try だけのブロック",
                "try { g(); }",
                "{ unread[try] }",
            ),
            (
                "読めない字句のある文は、木に入らない",
                "val x = g($);",
                "{ unread[val] }",
            ),
            (
                "範囲を超えるリテラルのある文は、木に入らない",
                "val x = g(9223372036854775808);",
                "{ unread[val] }",
            ),
            (
                "読めない字句のあるアームは、木に入らない",
                "match (x by K) { A => $; C => g(); }",
                "{ match (x by K) { C => g(); unread[A] }; }",
            ),
            (
                "範囲を超えるリテラルのあるアームは、木に入らない",
                "match (x by K) { A => 9223372036854775808; C => g(); }",
                "{ match (x by K) { C => g(); unread[A] }; }",
            ),
            (
                "読めない字句のある、disjoint のアームは、木に入らない",
                "disjoint { f($); g(); }",
                "{ disjoint { g(); unread[f] }; }",
            ),
            (
                "範囲を超えるリテラルのある、disjoint のアームは、木に入らない",
                "disjoint { f(9223372036854775808); g(); }",
                "{ disjoint { g(); unread[f] }; }",
            ),
            (
                "catch のない try の次の、範囲を超えるリテラルも、unread に入る",
                "try { g(); } 9223372036854775808 h();",
                "{ unread[try, 9223372036854775808] }",
            ),
            (
                "外のブロックと、中のブロックの、頭に誤りのある文は、それぞれのブロックの unread",
                "val = g(); for (val i of xs) { val = h(); k(i); }",
                "{ for (i of xs) { k(i); unread[val] }; unread[val] }",
            ),
        ],
    );
}
