//! `Requirement.ANALYZER_REQ14` から `Requirement.ANALYZER_REQ15` までのケース。

use super::*;

pub(super) fn analyzer_req14(t: &mut Suite) {
    body_cases(
            t,
            &[
                (
                    "ValDecl の一つ目の形: 名前を並べる",
                    "val a, b: T, c;",
                    "{ val a, b: T, c; }",
                ),
                (
                    "ValDecl の一つ目の形: 名前一つ",
                    "val held; val kept: list<Held>[];",
                    "{ val held; val kept: list<Held>[]; }",
                ),
                (
                    "ValDecl の二つ目の形: 値と一緒に宣言する",
                    "val x = g(y); val z: T = y;",
                    "{ val x = g(y); val z: T = y; }",
                ),
                (
                    "ValDecl: 「,」で名前を並べた後ろの「=」は、順序の違反",
                    "val a, b = g(); k();",
                    "{ k(); unread[val] }",
                ),
                ("Assign", "x = g(y); z = y;", "{ x = g(y); z = y; }"),
                (
                    "Collect",
                    "xs collect g(x); ys collect y;",
                    "{ xs collect g(x); ys collect y; }",
                ),
                ("Return: 呼び出し", "return g(x);", "{ return g(x); }"),
                ("Return: Atom", "return x ?? y;", "{ return x ?? y; }"),
                (
                    "Call の文: 修飾した名前は、Call",
                    "a.b.g(x); h();",
                    "{ a.b.g(x); h(); }",
                ),
                (
                    "修飾しない名前の、次の字句で分かれる: 「=」、collect、ほか",
                    "x = y; x collect y; x(y);",
                    "{ x = y; x collect y; x(y); }",
                ),
                (
                    "Match の文",
                    "match (m by K) { A => g(); }",
                    "{ match (m by K) { A => g(); }; }",
                ),
                (
                    "Disjoint: 文の一つのアーム（Arm.Single）",
                    "disjoint { a = f(x); b = g(x); }",
                    "{ disjoint { a = f(x); b = g(x); }; }",
                ),
                (
                    "Disjoint: ブロックのアーム（Arm.Block）",
                    "disjoint { { val t = f(); a = t; } g(); }",
                    "{ disjoint { { val t = f(); a = t; }; g(); }; }",
                ),
                (
                    "Arm.Single の形: Assign、Collect、Call、Match、Disjoint、For",
                    "disjoint { a = f(); xs collect f(); g(); match (m by K) { A => g(); } disjoint { g(); h(); } for (val x of xs) { g(x); } disjoint for (val y of ys) { h(y); } }",
                    "{ disjoint { a = f(); xs collect f(); g(); match (m by K) { A => g(); }; disjoint { g(); h(); }; for (x of xs) { g(x); }; disjoint for (y of ys) { h(y); }; }; }",
                ),
                (
                    "Arm.Single に書けない文: val、return、throw",
                    "disjoint { g(); val x = h(); return x; throw E; }",
                    "{ disjoint { g(); unread[val, return, throw] }; }",
                ),
                (
                    "Arm.Single に書けない文: try、catch",
                    "disjoint { g(); h(); try { k(); } catch (e) { k(); } }",
                    "{ disjoint { g(); h(); unread[try, catch] }; }",
                ),
                (
                    "For",
                    "for (val line of order.lines) { g(line); }",
                    "{ for (line of order.lines) { g(line); }; }",
                ),
                (
                    "For: 前の disjoint は、For.disjoint",
                    "disjoint for (val o of orders) { g(o); }",
                    "{ disjoint for (o of orders) { g(o); }; }",
                ),
                (
                    "Try: by を書かなければ、Handler.Block",
                    "try { send(n); } catch (e) { note(n); }",
                    "{ try { send(n); } catch (e) { note(n); }; }",
                ),
                (
                    "Try: by を書けば、Handler.Arms",
                    "try { send(n); } catch (e by Failure) { Refused => note(n); Other => throw e; }",
                    "{ try { send(n); } catch (e by Failure) { Refused => note(n); Other => throw e; }; }",
                ),
                (
                    "Try: by の後ろは、修飾した名前でもよい",
                    "try { send(n); } catch (e by a.Failure) { Refused => note(n); else => throw e; }",
                    "{ try { send(n); } catch (e by a.Failure) { Refused => note(n); else => throw e; }; }",
                ),
                (
                    "文は、修飾を持てない: デコレータの適用",
                    "@m g(); k();",
                    "{ k(); unread[@] }",
                ),
                (
                    "アームは、修飾を持てない",
                    "match (m by K) { /** d */ A => g(); B => h(); }",
                    "{ match (m by K) { B => h(); unread[/** d */] }; }",
                ),
                (
                    "文の終わりの「;」は、すぐ前の字句が「}」なら、省ける",
                    "match (m by K) { A => g(); } for (val x of xs) { g(x); } return { a }",
                    "{ match (m by K) { A => g(); }; for (x of xs) { g(x); }; return rec{a}; }",
                ),
                (
                    "文の終わりの「;」は、すぐ前の字句が「}」でなければ、省けない",
                    "g() k();",
                    "{ unread[g] }",
                ),
            ],
        );
    fault_cases(
        t,
        &[
            (
                "「,」で名前を並べた後ろの「=」の診断は、その「=」",
                "val a, b = g();",
                &[("=", 0)],
                &[],
            ),
            (
                "Arm.Single に書けない文の診断は、その頭の語: val、return、throw",
                "disjoint { g(); val x = h(); return x; throw E; }",
                &[("val", 0), ("return", 0), ("throw", 0)],
                &[("g", 0)],
            ),
            (
                "Arm.Single に書けない文の診断は、その頭の語: try、catch",
                "disjoint { g(); h(); try { k(); } catch (e) { k(); } }",
                &[("try", 0), ("catch", 0)],
                &[("g", 0), ("h", 0)],
            ),
            (
                "「;」を省いた文の診断は、次の文の、最初の字句",
                "g() k();",
                &[("k", 0)],
                &[],
            ),
        ],
    );
    t.case(
        "range: Try.catching は、catch から、その波括弧を閉じる「}」まで",
        || {
            assert_ranges(
                "fn f() { try { g(); } catch (e) { h(); } }\n",
                &[
                    "Block: { try { g(); } catch (e) { h(); } }",
                    "Stmt: try { g(); } catch (e) { h(); }",
                    "Block: { g(); }",
                    "Stmt: g();",
                    "Call: g()",
                    "Catching: catch (e) { h(); }",
                    "Block: { h(); }",
                    "Stmt: h();",
                    "Call: h()",
                ],
            );
        },
    );
    t.case(
        "range: Stmt は、文の最初の字句から。disjoint のアームの Stmt も",
        || {
            assert_ranges(
                "fn f() { val x: T = y; disjoint { a = y; { b = y; } } }\n",
                &[
                    "Block: { val x: T = y; disjoint { a = y; { b = y; } } }",
                    "Stmt: val x: T = y;",
                    "Stmt: disjoint { a = y; { b = y; } }",
                    "Stmt: a = y;",
                    "Block: { b = y; }",
                    "Stmt: b = y;",
                ],
            );
        },
    );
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
