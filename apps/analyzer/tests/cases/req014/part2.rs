use super::*;

pub(super) fn cases(t: &mut Suite) {
    body_cases(
        t,
        &[
            (
                "なくした書き方 const 名前 = 式 は、その文の頭の誤り",
                "const x = g(); k();",
                "{ k(); unread[const] }",
            ),
            (
                "const は、予約語ではない: 次の字句が「=」なら、Assign",
                "const = g();",
                "{ const = g(); }",
            ),
            (
                "レコードリテラルで終わる文は、「;」を省ける: ブロックの途中",
                "val x = { a } k();",
                "{ val x = rec{a}; k(); }",
            ),
            (
                "レコードリテラルで終わる文は、「;」を省ける: 続けて二つ",
                "x = { a } y = { b: 1 } return { x, y }",
                "{ x = rec{a}; y = rec{b: lit(1)}; return rec{x, y}; }",
            ),
            (
                "レコードリテラルで終わる文は、「;」を省ける: ブロックの最後",
                "k(); xs collect { a }",
                "{ k(); xs collect rec{a}; }",
            ),
            (
                "レコードリテラルで終わる文は、「;」を省ける: 入れ子のブロックの中",
                "for (val i of xs) { ys collect { i } g(i); }",
                "{ for (i of xs) { ys collect rec{i}; g(i); }; }",
            ),
            (
                "レコードリテラルで終わる文は、「;」を省ける: アームのブロックの中",
                "match (m by K) { A => { x = { a } g(); }; }",
                "{ match (m by K) { A => { x = rec{a}; g(); }; }; }",
            ),
            (
                "レコードリテラルで終わる文: 中のレコードリテラルを閉じた「}」では、終わらない",
                "val x = { a: { b } } k();",
                "{ val x = rec{a: rec{b}}; k(); }",
            ),
            (
                "レコードリテラルを閉じた「}」の次が「;」なら、その文の続き",
                "val x = { a }; k();",
                "{ val x = rec{a}; k(); }",
            ),
            (
                "レコードリテラルを閉じた「}」の次が「??」なら、その文の続き",
                "val x = { a } ?? b; val y = { a } ?? { b } k();",
                "{ val x = rec{a} ?? b; val y = rec{a} ?? rec{b}; k(); }",
            ),
            (
                "丸括弧の中の、レコードリテラルを閉じた「}」では、文は、終わらない",
                "g({ a }, b); k({ a });",
                "{ g(rec{a}, b); k(rec{a}); }",
            ),
            (
                "角括弧の中の、レコードリテラルを閉じた「}」では、文は、終わらない",
                "val x = [{ a }, { b }]; k();",
                "{ val x = [rec{a}, rec{b}]; k(); }",
            ),
            (
                "レコードリテラルの中の「;」では、文を、切らない",
                "val x = { a; b }; k();",
                "{ k(); unread[val] }",
            ),
            (
                "丸括弧で終わる文は、レコードリテラルを渡していても、「;」を省けない",
                "g({ a }) k();",
                "{ unread[g] }",
            ),
            (
                "名前で終わる文は、「;」を省けない",
                "val x = y k();",
                "{ unread[val] }",
            ),
            (
                "角括弧で終わる文は、「;」を省けない",
                "val x = [a] k();",
                "{ unread[val] }",
            ),
            (
                "アームの終わりの「;」は、省けない",
                "match (m by K) { A => g() B => h(); }",
                "{ match (m by K) { unread[A] }; }",
            ),
            (
                "Assign の名前は、修飾しない名前: 修飾した名前の後ろの「=」は、順序の違反",
                "a.b = g(); k();",
                "{ k(); unread[a.b] }",
            ),
            (
                "Collect の名前は、修飾しない名前: 修飾した名前の後ろの collect は、順序の違反",
                "a.b collect g(); k();",
                "{ k(); unread[a.b] }",
            ),
            (
                "ValName の名前は、修飾しない名前",
                "val a.b = g(); k();",
                "{ k(); unread[val] }",
            ),
            (
                "catch が受ける例外の名前は、修飾しない名前",
                "try { g(); } catch (a.b) { h(); } k();",
                "{ k(); unread[try] }",
            ),
            (
                "for の丸括弧の中は、val から",
                "for (x of xs) { g(); } k();",
                "{ k(); unread[for] }",
            ),
        ],
    );
    fault_cases(
        t,
        &[
            (
                "なくした書き方 const 名前 = 式 の診断は、const",
                "const x = g(); k();",
                &[("const", 0)],
                &[("k", 0)],
            ),
            (
                "レコードリテラルの中の「;」の診断は、その「;」一つ",
                "val x = { a; b }; k();",
                &[(";", 0)],
                &[("k", 0)],
            ),
            (
                "丸括弧で終わる文の後ろの、次の文の頭",
                "g({ a }) k();",
                &[("k", 0)],
                &[],
            ),
            (
                "名前で終わる文の後ろの、次の文の頭",
                "val x = y k();",
                &[("k", 0)],
                &[],
            ),
            (
                "角括弧で終わる文の後ろの、次の文の頭",
                "val x = [a] k();",
                &[("k", 0)],
                &[],
            ),
            (
                "アームの終わりの「;」がない所の診断は、次のアームの頭",
                "match (m by K) { A => g() B => h(); }",
                &[("B", 0)],
                &[("K", 0), ("m", 1)],
            ),
            (
                "修飾した名前の後ろの「=」",
                "a.b = g(); k();",
                &[("=", 0)],
                &[("k", 0)],
            ),
            (
                "修飾した名前の後ろの collect",
                "a.b collect g(); k();",
                &[("collect", 0)],
                &[("k", 0)],
            ),
            (
                "val の後ろの、修飾した名前",
                "val a.b = g(); k();",
                &[("a.b", 0)],
                &[("k", 0)],
            ),
            (
                "catch の丸括弧の中の、修飾した名前",
                "try { g(); } catch (a.b) { h(); } k();",
                &[("a.b", 0)],
                &[("k", 0)],
            ),
            (
                "for の丸括弧の中の、val でない字句",
                "for (x of xs) { g(); } k();",
                &[("x", 0)],
                &[("k", 0)],
            ),
        ],
    );
    t.case(
        "range: 「;」を省いた、レコードリテラルで終わる文は、その「}」まで",
        || {
            assert_ranges(
                "fn f() { val x = { a } k(); }\n",
                &[
                    "Block: { val x = { a } k(); }",
                    "Stmt: val x = { a }",
                    "Record: { a }",
                    "Stmt: k();",
                    "Call: k()",
                ],
            );
        },
    );
    t.case(
        "range: Try.catching は、文の終わりの「;」を含まない。アームの並びの catch も、「}」まで",
        || {
            assert_ranges(
                "fn f() { try { g(); } catch (e by K) { A => h(); }; }\n",
                &[
                    "Block: { try { g(); } catch (e by K) { A => h(); }; }",
                    "Stmt: try { g(); } catch (e by K) { A => h(); };",
                    "Block: { g(); }",
                    "Stmt: g();",
                    "Call: g()",
                    "Catching: catch (e by K) { A => h(); }",
                    "MatchArm: A => h();",
                    "Call: h()",
                ],
            );
        },
    );
    t.case(
        "range: Block.closing の Throw と、disjoint のブロックのアームは、後ろの「;」を含まない",
        || {
            assert_ranges(
                "fn f() { disjoint { { g(); }; h(); } try { g(); } catch (e) { throw e; } }\n",
                &[
                    "Block: { disjoint { { g(); }; h(); } try { g(); } catch (e) { throw e; } }",
                    "Stmt: disjoint { { g(); }; h(); }",
                    "Block: { g(); }",
                    "Stmt: g();",
                    "Call: g()",
                    "Stmt: h();",
                    "Call: h()",
                    "Stmt: try { g(); } catch (e) { throw e; }",
                    "Block: { g(); }",
                    "Stmt: g();",
                    "Call: g()",
                    "Catching: catch (e) { throw e; }",
                    "Block: { throw e; }",
                    "Throw: throw e",
                ],
            );
        },
    );
    t.case(
        "文の終わりの「;」が足りなければ、ブロックを閉じる「}」",
        || {
            assert_diagnostics("fn f() {\n  g()\n}\n", &[spans(SYN, 3, 1, 1)]);
        },
    );
    t.case(
        "文の終わりの「;」の後ろの「;」は、文でない",
        || {
            assert_diagnostics("fn f() {\n  g();;\n}\n", &[spans(SYN, 2, 7, 1)]);
        },
    );
}
