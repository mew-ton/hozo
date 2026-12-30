use super::*;

pub(super) fn cases(t: &mut Suite) {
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
                    "呼び出しの前のデコレータの適用は、修飾でない",
                    "@m @n(1) g(); val x = @m h(); k();",
                    "{ @m @n(1) g(); val x = @m h(); k(); }",
                ),
                (
                    "デコレータの適用を前に書けるのは、呼び出しだけ",
                    "@m val x = g(); k();",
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
}
