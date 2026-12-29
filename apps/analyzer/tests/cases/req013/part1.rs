use super::*;

pub(super) fn cases(t: &mut Suite) {
    tree_cases(
            t,
            &[
                (
                    "OpDecl.body: 本体",
                    "fn f(): User { val x = g(); return x; }\n",
                    &["Op: f() : User { val x = g(); return x; }"],
                ),
                ("OpDecl.body: 「;」で終われば、ない", "fn f(): User;\n", &["Op: f() : User"]),
                (
                    "ExceptionDecl: shape と body は、二つとも、ある",
                    "exception NotFound(message: string?): HttpError { return { status: Status.NotFound, message }; }\n",
                    &["Exception: NotFound(message: string?): HttpError { return rec{status: Status.NotFound, message}; }"],
                ),
                (
                    "ExceptionDecl: shape と body は、二つとも、ない",
                    "exception Gone;\nexception Taken(name: string);\n",
                    &["Exception: Gone()", "Exception: Taken(name: string)"],
                ),
                (
                    "FnDecorator.body: 本体",
                    "decorator fn audited(next: fn) { note(); next(); }\n",
                    &["DecoratorFn: marks=[] audited(next: fn) { note(); next(); }"],
                ),
                (
                    "FnDecorator.body: 「;」で終われば、ない",
                    "decorator fn limited(): throws LimitExceeded;\n",
                    &["DecoratorFn: marks=[] limited(): throws LimitExceeded"],
                ),
                (
                    "誤りのある本体を持つ宣言も、木になる",
                    "exception Gone: HttpError { val = g(); return { status: 410 }; }\ndecorator fn audited(next: fn) { throw E; next(); }\n",
                    &[
                        "Exception: Gone(): HttpError { return rec{status: lit(410)}; unread[val] }",
                        "DecoratorFn: marks=[] audited(next: fn) { next(); unread[throw] }",
                    ],
                ),
            ],
        );
    body_cases(
            t,
            &[
                ("Block: 文の並び", "val x = g(); return x;", "{ val x = g(); return x; }"),
                ("Block: 文のないブロック", "", "{ }"),
                (
                    "ArmBlock の最後の throw の文は、Block.closing",
                    "match (m by K) { A => { g(); throw Gone(m); }; else => { throw Lost; }; }",
                    "{ match (m by K) { A => { g(); throw Gone(m); }; else => { throw Lost; }; }; }",
                ),
                (
                    "CatchBlock の最後の throw の文は、Block.closing",
                    "try { g(); } catch (e) { note(); throw e; }",
                    "{ try { g(); } catch (e) { note(); throw e; }; }",
                ),
                (
                    "頭に誤りのある文は、木に入らず、その最初の字句が、unread に入る",
                    "g(); val = h(); k();",
                    "{ g(); k(); unread[val] }",
                ),
                (
                    "修飾を持つ文の unread は、修飾の最初の字句",
                    "/** d */ g(); k();",
                    "{ k(); unread[/** d */] }",
                ),
                (
                    "頭に誤りのある文の中のブロックも、木にならない",
                    "for (val of xs) { g(); } k();",
                    "{ k(); unread[for] }",
                ),
                (
                    "頭に誤りのあるアームは、木に入らず、ほかのアームは、入る",
                    "match (m by K) { A => g(); B | C => h(); else => none; }",
                    "{ match (m by K) { A => g(); else => kw(none); unread[B] }; }",
                ),
                (
                    "try の文は、catch の頭に誤りがあれば、木に入らない",
                    "try { g(); } catch (e extra) { h(); } k();",
                    "{ k(); unread[try] }",
                ),
                (
                    "try の文は、try の頭に誤りがあれば、木に入らない",
                    "try now { g(); } catch (e) { h(); } k();",
                    "{ k(); unread[try] }",
                ),
                (
                    "並びを外した要素: Block の中の throw の文",
                    "g(); throw E; k();",
                    "{ g(); k(); unread[throw] }",
                ),
                (
                    "並びを外した要素: Block の、最後の throw の文も",
                    "g(); throw E;",
                    "{ g(); unread[throw] }",
                ),
                (
                    "並びを外した要素: ArmBlock の、最後でない throw の文",
                    "match (m by K) { A => { throw E; g(); }; }",
                    "{ match (m by K) { A => { g(); unread[throw] }; }; }",
                ),
                (
                    "並びを外した要素: 二つの throw の文は、最後のものだけが、closing",
                    "match (m by K) { A => { throw E; throw F; }; }",
                    "{ match (m by K) { A => { throw F; unread[throw] }; }; }",
                ),
                (
                    "並びを外した要素: すぐ後ろが catch でない try",
                    "try { g(); } k();",
                    "{ k(); unread[try] }",
                ),
                (
                    "並びを外した要素: すぐ前が try でない catch",
                    "g(); catch (e) { h(); }",
                    "{ g(); unread[catch] }",
                ),
                (
                    "並びを外した要素: else のアームの後ろのアーム",
                    "match (m by K) { A => g(); else => none; B => h(); }",
                    "{ match (m by K) { A => g(); else => kw(none); unread[B] }; }",
                ),
                (
                    "並びを外した要素: 二つ目の else のアーム",
                    "match (m by K) { A => g(); else => none; else => h(); }",
                    "{ match (m by K) { A => g(); else => kw(none); unread[else] }; }",
                ),
                (
                    "並びを外した要素: 前に、else でないアームのない、else のアーム",
                    "match (m by K) { else => g(); }",
                    "{ match (m by K) { unread[else] }; }",
                ),
                (
                    "要素の数: アームのない match の文",
                    "match (m by K) { } k();",
                    "{ k(); unread[match] }",
                ),
                (
                    "要素の数: アームのない match を値に持つ val",
                    "val x = match (m by K) { }; k();",
                    "{ k(); unread[val] }",
                ),
                (
                    "要素の数: アームのない match を値に持つ、値を入れる文",
                    "x = match (m by K) { }; k();",
                    "{ k(); unread[x] }",
                ),
                (
                    "要素の数: アームのない match を値に持つ、集める文",
                    "xs collect match (m by K) { }; k();",
                    "{ k(); unread[xs] }",
                ),
                (
                    "要素の数: アームのない match を値に持つ return",
                    "k(); return match (m by K) { };",
                    "{ k(); unread[return] }",
                ),
                (
                    "要素の数: アームのない CatchArms を持つ try の文",
                    "try { g(); } catch (e by K) { } k();",
                    "{ k(); unread[try] }",
                ),
                (
                    "要素の数: アームが一つの disjoint",
                    "disjoint { g(); } k();",
                    "{ k(); unread[disjoint] }",
                ),
                (
                    "要素の数: アームのない disjoint",
                    "disjoint { } k();",
                    "{ k(); unread[disjoint] }",
                ),
                (
                    "要素の数: 頭に誤りのある、disjoint のアームも、数える",
                    "disjoint { g(); return x; }",
                    "{ disjoint { g(); unread[return] }; }",
                ),
                (
                    "要素の数: 頭に誤りのある、match のアームも、数える",
                    "match (m by K) { A | B => g(); }",
                    "{ match (m by K) { unread[A] }; }",
                ),
                (
                    "中のブロックに誤りのある文は、木に入る",
                    "for (val x of xs) { val = g(); h(); }",
                    "{ for (x of xs) { h(); unread[val] }; }",
                ),
                (
                    "アームの一つに誤りのある match を値に持つ val は、木に入る",
                    "val w = match (m by K) { A => 1; B | C => 2; };",
                    "{ val w = match (m by K) { A => lit(1); unread[B] }; }",
                ),
                (
                    "unread は、書いた順",
                    "val = g(); k(); throw E; h(); catch (e) { }",
                    "{ k(); h(); unread[val, throw, catch] }",
                ),
                (
                    "入れ子: ブロックの中のブロック",
                    "for (val x of xs) { for (val y of x.ys) { g(y); } }",
                    "{ for (x of xs) { for (y of x.ys) { g(y); }; }; }",
                ),
                (
                    "入れ子: match の中の match",
                    "match (m by K) { A => { match (n by L) { B => g(); else => { h(); }; } }; else => none; }",
                    "{ match (m by K) { A => { match (n by L) { B => g(); else => { h(); }; }; }; else => kw(none); }; }",
                ),
                (
                    "入れ子: 深い所の誤りは、その文だけが、欠ける",
                    "for (val x of xs) { match (x by K) { A => { val = g(); h(); }; } }",
                    "{ for (x of xs) { match (x by K) { A => { h(); unread[val] }; }; }; }",
                ),
            ],
        );
    fault_cases(
            t,
            &[
                (
                    "並びの誤りの診断は、ブロック一つにつき、一つ: 最初の、並びを外した要素の、最初の字句",
                    "throw A; g(); throw B;",
                    &[("throw", 0)], &[("g", 0)],
                ),
                (
                    "要素の数が足りない match の診断は、ブロックを閉じる「}」",
                    "match (m by K) { }",
                    &[("}", 0)], &[],
                ),
                (
                    "要素の数が足りない disjoint の診断は、ブロックを閉じる「}」",
                    "disjoint { g(); }",
                    &[("}", 0)], &[],
                ),
                (
                    "要素の数が足りない CatchArms の診断は、ブロックを閉じる「}」",
                    "try { g(); } catch (e by K) { }",
                    &[("}", 1)], &[],
                ),
                (
                    "頭に誤りのある文の中のブロックの誤りは、診断になる",
                    "for (val of xs) { val = g(); }",
                    &[("of", 0), ("=", 0)], &[],
                ),
                (
                    "頭に誤りのあるアームを数えるので、アームの数の診断は、出ない",
                    "match (m by K) { A | B => g(); }",
                    &[("|", 0)], &[("K", 0), ("m", 1)],
                ),
            ],
        );
    t.case(
        "range: Block は「{」から「}」、Stmt は「;」まで、Call は「)」まで",
        || {
            assert_ranges(
                "fn f() { g(x); }\n",
                &["Block: { g(x); }", "Stmt: g(x);", "Call: g(x)"],
            );
        },
    );
    t.case(
        "range: 「;」を省いた文は、最後の「}」まで。入れ子のブロック",
        || {
            assert_ranges(
                "fn f() { for (val x of xs) { g(x); } }\n",
                &[
                    "Block: { for (val x of xs) { g(x); } }",
                    "Stmt: for (val x of xs) { g(x); }",
                    "Block: { g(x); }",
                    "Stmt: g(x);",
                    "Call: g(x)",
                ],
            );
        },
    );
    body_cases(
        t,
        &[
            (
                "並びの誤りの字句が、読めない字句でも、その要素は、unread に入る",
                "match (m by K) { A => g(); else => h(); $ => k(); }",
                "{ match (m by K) { A => g(); else => h(); unread[$] }; }",
            ),
            (
                "修飾を持つ try の文の unread は、修飾の最初の字句、一つ",
                "/** d */ try { g(); } catch (e) { h(); } k();",
                "{ k(); unread[/** d */] }",
            ),
            (
                "修飾を持つアームの unread は、修飾の最初の字句",
                "match (m by K) { @m A => g(); B => h(); }",
                "{ match (m by K) { B => h(); unread[@] }; }",
            ),
        ],
    );
}
