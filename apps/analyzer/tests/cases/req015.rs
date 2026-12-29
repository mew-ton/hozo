//! `Requirement.ANALYZER_REQ15` のケース。

use super::*;

pub(super) fn analyzer_req15(t: &mut Suite) {
    body_cases(
            t,
            &[
                (
                    "Call: 引数を書いていなければ、空。名前は、修飾した名前の字句一つ",
                    "g(); a.b.g(x, y);",
                    "{ g(); a.b.g(x, y); }",
                ),
                (
                    "Atom.terms: 「??」で区切った項の並び",
                    "val x = a ?? b ?? c; val y = a;",
                    "{ val x = a ?? b ?? c; val y = a; }",
                ),
                (
                    "Primary: Path、Literal、None",
                    "g(\"s\", 1, -1, 1.5, true, false, none, a.b, res.op);",
                    "{ g(lit(\"s\"), lit(1), lit(-1), lit(1.5), lit(true), lit(false), kw(none), a.b, res.op); }",
                ),
                (
                    "RecordLit と RecordField: 空、値を持つ形、値を省いた形、最後の「,」",
                    "g({ }, { a: 1, op: x, b }, { a, }, { a: x ?? y });",
                    "{ g(rec{}, rec{a: lit(1), op: x, b}, rec{a}, rec{a: x ?? y}); }",
                ),
                (
                    "ListLit: 空、最後の「,」、入れ子",
                    "g([], [a, b,], [[a], { b }]);",
                    "{ g([], [a, b], [[a], rec{b}]); }",
                ),
                (
                    "Match: 対象と、分類の名前。list と nullable も、その字句",
                    "match (in.token by nullable) { Some => g(); else => h(); } match (carts by list) { Empty => g(); else => h(); } match (user by store.Registration) { New => g(); else => h(); }",
                    "{ match (in.token by nullable) { Some => g(); else => h(); }; match (carts by list) { Empty => g(); else => h(); }; match (user by store.Registration) { New => g(); else => h(); }; }",
                ),
                (
                    "Match: 丸括弧のすぐ後ろが by なら、対象は、ない",
                    "match (by Checkout) { Open => g(); else => h(); }",
                    "{ match (by Checkout) { Open => g(); else => h(); }; }",
                ),
                (
                    "Match: 対象は、Atom",
                    "match (a ?? b by K) { A => g(); }",
                    "{ match (a ?? b by K) { A => g(); }; }",
                ),
                (
                    "MatchArm.cases: ケースの名前の並び",
                    "match (m by K) { A, B, C => g(); D => h(); }",
                    "{ match (m by K) { A, B, C => g(); D => h(); }; }",
                ),
                (
                    "ArmBody: Call、Atom、Throw、Block",
                    "match (m by K) { A => g(x); B => x ?? y; C => throw Gone(x); D => { g(); }; }",
                    "{ match (m by K) { A => g(x); B => x ?? y; C => throw Gone(x); D => { g(); }; }; }",
                ),
                (
                    "ElseArm: else のアームは、arms に入らず、rest",
                    "match (m by K) { A => g(); else => { g(); throw E; }; }",
                    "{ match (m by K) { A => g(); else => { g(); throw E; }; }; }",
                ),
                (
                    "アームの「=>」の次の「{」: レコードリテラル",
                    "match (m by K) { A => { }; B => { a: 1 }; C => { a, b }; D => { a }; E => { op: x }; }",
                    "{ match (m by K) { A => rec{}; B => rec{a: lit(1)}; C => rec{a, b}; D => rec{a}; E => rec{op: x}; }; }",
                ),
                (
                    "アームの「=>」の次の「{」: ArmBlock",
                    "match (m by K) { A => { g(); }; B => { a = g(); }; C => { val a; }; }",
                    "{ match (m by K) { A => { g(); }; B => { a = g(); }; C => { val a; }; }; }",
                ),
                (
                    "Throw: 丸括弧を書いていなければ、引数は、空。名前は、修飾した名前でもよい",
                    "match (m by K) { A => throw e; B => throw Gone(x, y); C => throw a.Gone(x); }",
                    "{ match (m by K) { A => throw e; B => throw Gone(x, y); C => throw a.Gone(x); }; }",
                ),
                (
                    "値の位置の match: ValDecl、Assign、Collect、return",
                    "val a = match (m by K) { A => 1; else => 2; }; b = match (m by K) { A => 1; else => 2; }; cs collect match (m by K) { A => 1; else => 2; }; return match (m by K) { A => 1; else => 2; };",
                    "{ val a = match (m by K) { A => lit(1); else => lit(2); }; b = match (m by K) { A => lit(1); else => lit(2); }; cs collect match (m by K) { A => lit(1); else => lit(2); }; return match (m by K) { A => lit(1); else => lit(2); }; }",
                ),
                (
                    "throw の後ろの、空の丸括弧は、順序の違反",
                    "match (m by K) { A => throw X(); B => g(); }",
                    "{ match (m by K) { B => g(); unread[A] }; }",
                ),
                (
                    "Call の名前の、二つ目から後ろの要素に、予約語は、書けない",
                    "a.op(x); k();",
                    "{ k(); unread[a.op] }",
                ),
                (
                    "Throw の名前の、二つ目から後ろの要素に、予約語は、書けない",
                    "match (m by K) { A => throw a.op; B => g(); }",
                    "{ match (m by K) { B => g(); unread[A] }; }",
                ),
                (
                    "Call の引数に、match は、書けない",
                    "g(match (m by K) { A => 1; }); k();",
                    "{ k(); unread[g] }",
                ),
                (
                    "Call の引数に、呼び出しは、書けない",
                    "g(h(x)); k();",
                    "{ k(); unread[g] }",
                ),
                (
                    "アームの本体に、match は、書けない",
                    "match (m by K) { A => match (n by L) { B => g(); }; C => h(); }",
                    "{ match (m by K) { C => h(); unread[A] }; }",
                ),
                (
                    "値を省いた RecordField の名前に、予約語は、書けない",
                    "g({ op }); k();",
                    "{ k(); unread[g] }",
                ),
                (
                    "間を空けた二つの「?」は、「??」ではない",
                    "val x = a ? ? b; k();",
                    "{ k(); unread[val] }",
                ),
            ],
        );
    fault_cases(
        t,
        &[
            (
                "throw の後ろの、空の丸括弧の診断は、その「)」",
                "match (m by K) { A => throw X(); B => g(); }",
                &[(")", 2)],
                &[("K", 0), ("m", 1), ("g", 0)],
            ),
            (
                "Call の名前の、予約語の要素の診断は、その名前の字句",
                "a.op(x); k();",
                &[("a.op", 0)],
                &[("k", 0)],
            ),
            (
                "Throw の名前の、予約語の要素の診断は、その名前の字句",
                "match (m by K) { A => throw a.op; B => g(); }",
                &[("a.op", 0)],
                &[("K", 0), ("m", 1), ("g", 0)],
            ),
            (
                "Call の引数の呼び出しの診断は、名前の後ろの「(」",
                "g(h(x)); k();",
                &[("(", 2)],
                &[("k", 0)],
            ),
            (
                "値を省いた RecordField の、予約語の名前の診断は、その名前",
                "g({ op }); k();",
                &[("op", 0)],
                &[("k", 0)],
            ),
            (
                "間を空けた二つの「?」の診断は、一つ目の「?」",
                "val x = a ? ? b; k();",
                &[("?", 0)],
                &[("k", 0)],
            ),
        ],
    );
    t.case("range: Match、MatchArm、ElseArm、Throw", || {
        assert_ranges(
            "fn f() { match (m by K) { A => g(); else => throw Gone(m); }; }\n",
            &[
                "Block: { match (m by K) { A => g(); else => throw Gone(m); }; }",
                "Stmt: match (m by K) { A => g(); else => throw Gone(m); };",
                "Match: match (m by K) { A => g(); else => throw Gone(m); }",
                "MatchArm: A => g();",
                "Call: g()",
                "ElseArm: else => throw Gone(m);",
                "Throw: throw Gone(m)",
            ],
        );
    });
    t.case(
        "range: 丸括弧のない Throw は、名前まで。「;」を省いた match の文は、「}」まで",
        || {
            assert_ranges(
                "fn f() { match (m by K) { A, B => { throw Lost; }; } }\n",
                &[
                    "Block: { match (m by K) { A, B => { throw Lost; }; } }",
                    "Stmt: match (m by K) { A, B => { throw Lost; }; }",
                    "Match: match (m by K) { A, B => { throw Lost; }; }",
                    "MatchArm: A, B => { throw Lost; };",
                    "Block: { throw Lost; }",
                    "Throw: throw Lost",
                ],
            );
        },
    );
    t.case(
        "range: RecordLit と ListLit は、括弧から、括弧まで",
        || {
            assert_ranges(
                "fn f() { return { a: [x, y], b }; }\n",
                &[
                    "Block: { return { a: [x, y], b }; }",
                    "Stmt: return { a: [x, y], b };",
                    "Record: { a: [x, y], b }",
                    "List: [x, y]",
                ],
            );
        },
    );
    t.case(
        "range: 値を返す match の Match は、match から",
        || {
            assert_ranges(
                "fn f() { val w = match (m by K) { A => 1; }; }\n",
                &[
                    "Block: { val w = match (m by K) { A => 1; }; }",
                    "Stmt: val w = match (m by K) { A => 1; };",
                    "Match: match (m by K) { A => 1; }",
                    "MatchArm: A => 1;",
                ],
            );
        },
    );
    body_cases(
            t,
            &[
                (
                    "Match.classifier: single も、その字句で、木に入る",
                    "match (x by single) { A => g(); else => h(); }",
                    "{ match (x by single) { A => g(); else => h(); }; }",
                ),
                (
                    "CatchArms.classifier: list、single、nullable も、その字句で、木に入る",
                    "try { g(); } catch (e by list) { A => h(); } try { g(); } catch (e by single) { A => h(); } try { g(); } catch (e by nullable) { A => h(); }",
                    "{ try { g(); } catch (e by list) { A => h(); }; try { g(); } catch (e by single) { A => h(); }; try { g(); } catch (e by nullable) { A => h(); }; }",
                ),
                (
                    "match の by の後ろの、リテラルは、順序の違反",
                    "match (m by 1) { A => g(); } k();",
                    "{ k(); unread[match] }",
                ),
                (
                    "match の by の後ろの、予約語は、順序の違反",
                    "match (m by else) { A => g(); } k();",
                    "{ k(); unread[match] }",
                ),
                (
                    "catch の by の後ろの、リテラルは、順序の違反",
                    "try { g(); } catch (e by 1) { A => h(); } k();",
                    "{ k(); unread[try] }",
                ),
                (
                    "catch の by の後ろの、予約語は、順序の違反",
                    "try { g(); } catch (e by else) { A => h(); } k();",
                    "{ k(); unread[try] }",
                ),
                (
                    "MatchArm.cases の名前は、修飾しない名前",
                    "match (m by K) { a.b => g(); C => h(); }",
                    "{ match (m by K) { C => h(); unread[a.b] }; }",
                ),
                (
                    "Call の引数の、最後の「,」は、書けない",
                    "g(a,); k();",
                    "{ k(); unread[g] }",
                ),
            ],
        );
    fault_cases(
        t,
        &[
            (
                "match の by の後ろの、リテラル",
                "match (m by 1) { A => g(); } k();",
                &[("1", 0)],
                &[("k", 0)],
            ),
            (
                "match の by の後ろの、予約語",
                "match (m by else) { A => g(); } k();",
                &[("else", 0)],
                &[("k", 0)],
            ),
            (
                "catch の by の後ろの、リテラル",
                "try { g(); } catch (e by 1) { A => h(); } k();",
                &[("1", 0)],
                &[("k", 0)],
            ),
            (
                "catch の by の後ろの、予約語",
                "try { g(); } catch (e by else) { A => h(); } k();",
                &[("else", 0)],
                &[("k", 0)],
            ),
            (
                "アームのケースの位置の、修飾した名前",
                "match (m by K) { a.b => g(); C => h(); }",
                &[("a.b", 0)],
                &[("K", 0), ("m", 1), ("h", 1)],
            ),
            (
                "Call の引数の、最後の「,」の後ろの「)」",
                "g(a,); k();",
                &[(")", 1)],
                &[("k", 0)],
            ),
        ],
    );
    t.case(
        "アームの終わりの「;」が足りなければ、アームの並びを閉じる「}」",
        || {
            assert_diagnostics(
                "fn f() {\n  match (x by K) { A => g() }\n}\n",
                &[
                    spans(MISSING, 2, 10, 1),
                    spans(MISSING, 2, 15, 1),
                    spans(SYN, 2, 29, 1),
                ],
            );
        },
    );
    t.case("リテラルの後ろに、「(」は書けない", || {
        assert_diagnostics("fn f() {\n  val x = 1(2);\n}\n", &[spans(SYN, 2, 12, 1)]);
    });
}
