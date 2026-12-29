use super::*;

pub(super) fn cases(t: &mut Suite) {
    t.case(
        "`val` は、名前ごとに、書いた順に、`ValStmt` 一つ。`expr` は、書いた式",
        || {
            assert_eq!(
                wired("val a = g(m, 1);\nval b: M?, c;\nval n: Nope = m;"),
                [
                    "val a = op a.g(m: name m, k: 1)".to_string(),
                    "val b".to_string(),
                    "val c".to_string(),
                    "val n = name m".to_string(),
                ]
            );
        },
    );
    t.case(
            "値を入れる文、呼び出しの文、`match` の文、`return` は、書いた順に、`AssignStmt`、`CallStmt`、`MatchStmt`、`ReturnStmt`",
            || {
                assert_eq!(
                    wired("val b: M?;\nb = byId(m.id);\nadd(m);\nmatch (m by C) { A => none; else => add(m); };\nreturn m;")[1..],
                    [
                        "b = read a.byId(id: name m.id)",
                        "effect a.add(m: name m)",
                        "match name m by a.C { A => none body | else B, D => effect a.add(m: name m) }",
                        "return name m",
                    ]
                );
            },
        );
    t.case(
            "`collected` は、式を持たず、その名前の見えている所に、その `val` を指す名前を左に書いた、集める文があるか",
            || {
                let got = wired(
                    "val out, kept, later, shadow, inner, viaArm, viaElse, viaTry, viaCatch, viaCatchArm, hidden, viaDisjoint, viaSingle, viaValue, viaAssign, viaCollect, viaReturn, viaVal;\nval full = m;\nval nested = match (m by C) { A => { val acc; return match (m by C) { A => { acc collect m; return m; }; else => m; }; }; else => m; };\nval later;\nfor (val x of xs) {\n  out collect x;\n  later collect x;\n  val shadow;\n  shadow collect x;\n  full collect x;\n  viaCollect collect match (m by C) { A => { viaValue collect x; return x; }; else => x; };\n}\nfor (val inner of xs) { inner collect inner; }\nmatch (m by C) { A => { viaArm collect m; }; else => { viaElse collect m; }; };\ntry { viaTry collect m; } catch (e) { viaCatch collect m; }\ntry { add(m); } catch (hidden) { hidden collect m; }\ntry { add(m); } catch (e by X) { Mine => { viaCatchArm collect m; }; else => none; }\ndisjoint { viaSingle collect m; { viaDisjoint collect m; } }\nkept = match (m by C) { A => { viaAssign collect m; return m; }; else => m; };\nval held = match (m by C) { A => { viaVal collect m; return m; }; else => m; };\nreturn match (m by C) { A => { viaReturn collect m; return m; }; else => m; };",
                );
                let collected = |name: &str| -> Vec<bool> {
                    let head = format!("val {name}");
                    let named = got.iter().filter(|line| {
                        let rest = line.strip_prefix(&head);
                        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
                    });
                    named.map(|line| line.ends_with(" collected")).collect()
                };
                for name in [
                    "out", "viaArm", "viaElse", "viaTry", "viaCatch", "viaCatchArm", "viaDisjoint",
                    "viaSingle", "viaValue", "viaAssign", "viaCollect", "viaReturn", "viaVal",
                ] {
                    assert_eq!(collected(name), [true], "{name}");
                }
                // 式を持つ val、集める文のない val、`for` の変数と `catch` の名前に隠れた val
                for name in ["full", "kept", "inner", "hidden"] {
                    assert_eq!(collected(name), [false], "{name}");
                }
                // 同じ名前を宣言し直した後ろの集める文は、後ろの val を指す
                // 値の `match` のアームのブロックの、最後の `return` の式の中の集める文
                let nested = got.iter().find(|line| line.starts_with("val nested "));
                assert!(nested.is_some_and(|line| line.contains("{ val acc collected }")));
                assert_eq!(collected("later"), [false, true]);
                assert_eq!(collected("shadow"), [false]);
                let looped = got.iter().find(|line| line.starts_with("for x "));
                assert!(looped.is_some_and(|line| line.contains("; val shadow collected; ")));
            },
        );
    t.case(
            "`disjoint` の `arms` は、アームごとに `Arm`: `block` は、ブロックのアームか。`for` は、`var`、`of`、`body`、前に `disjoint` を書いたか",
            || {
                assert_eq!(
                    wired("disjoint { add(m); { val q = 1; g(m, q); } }\nfor (val x of xs) { add(x); }\ndisjoint for (val y of rows) { add(y); }"),
                    [
                        "disjoint { effect a.add(m: name m) } | block { val q = 1; op a.g(m: name m, k: name q) }",
                        "for x of name xs { effect a.add(m: name x) }",
                        "disjoint for y of state a.rows [] { effect a.add(m: name y) }",
                    ]
                );
            },
        );
    t.case(
            "`try` は、`body` と `Catch`。ブロックの最後の `throw` は、最後の `ThrowStmt`。`by` を書いた `catch` の `body` は、対象が `CaughtSubject` の `MatchStmt` 一つ",
            || {
                assert_eq!(
                    wired("try { add(m); } catch (e) { g(m, 1); throw F; }\ntry { add(m); } catch (e by X) { Mine => none; else => throw e; }"),
                    [
                        "try { effect a.add(m: name m) } catch e never { op a.g(m: name m, k: 1); throw \"a.F\"() }",
                        "try { effect a.add(m: name m) } catch e { match caught e by a.X { Mine => none body | else Other, Rest => throw \"\" caught e() } }",
                    ]
                );
            },
        );
    t.case(
            "呼び出し先の表: op、read、効果、state の `post`、`put`、`delete`、ほかは、代わり `$missing:fn`。`param` は、相手の引数の、同じ番号の `name`。なければ、`$missing:param`",
            || {
                assert_eq!(
                    wired("g(m, 1, 2);\nbyId(m.id);\nadd(m);\nrows.post(m);\ncur.put(m, m);\ncur.delete(m);\na.rows.post(m);\na.g(m);\nnope(m);\nrows.patch(m);\nM(m);\nnext();"),
                    [
                        "op a.g(m: name m, k: 1, $missing:param: 2)",
                        "read a.byId(id: name m.id)",
                        "effect a.add(m: name m)",
                        "Post a.rows(value: name m)",
                        "Put a.cur(value: name m, $missing:param: name m)",
                        "Delete a.cur($missing:param: name m)",
                        "Post a.rows(value: name m)",
                        "op a.g(m: name m)",
                        "op $missing:fn($missing:param: name m)",
                        "op $missing:fn($missing:param: name m)",
                        "op $missing:fn($missing:param: name m)",
                        "op $missing:fn()",
                    ]
                );
            },
        );
    t.case(
            "先頭の要素が、見えている名前の呼び出しは、代わり `$missing:fn`。同じ名前の宣言が、いくつもあれば、相手は、先頭。頭に誤りのある宣言は、指さない",
            || {
                let content = "namespace a {\n  model M { }\n  state rows: list<M>;\n  fn g(m: M): void;\n  fn h(one: int): void;\n  fn h(two: int, three: int): never;\n  fn bad() void;\n  fn o(rows: M, g: M): void {\n    rows.post(rows);\n    g(g);\n    h(1, 2);\n    bad();\n  }\n}\n";
                assert_eq!(
                    said(&body_of(&ir(content), "a.o")),
                    [
                        "op $missing:fn($missing:param: name rows)",
                        "op $missing:fn($missing:param: name g)",
                        "op a.h(one: 1, $missing:param: 2)",
                        "op $missing:fn()",
                    ]
                );
            },
        );
    t.case(
            "値の表: `??` は、右へ結ぶ `CoalesceAtom`。リテラル、`none`、レコードリテラル（値を省いたフィールドは、名前の値）、並びのリテラル",
            || {
                assert_eq!(
                    wired("val b: M?;\nval d = b ?? cur ?? m;\nval r = { id: \"x\", n: none, m, rows };\nval l = [1, 2.5, true, 5m];\nval none0 = [];")[1..],
                    [
                        "val d = (name b ?? (state a.cur [] ?? name m))",
                        "val r = {id: \"x\", n: none, m: name m, rows: state a.rows []}",
                        "val l = [1, 2.5, true, 300000000000ns]",
                        "val none0 = []",
                    ]
                );
            },
        );
    t.case(
            "名前の表: 見えている名前、state、ambient、リテラルの型のアーム。ほかは、要素のままの `NameAtom`",
            || {
                assert_eq!(
                    wired("val v1 = m.id;\nval v2 = rows;\nval v3 = cur.id.x;\nval v4 = now;\nval v5 = now.len;\nval v6 = Status.NotFound;\nval v7 = Status.Big;\nval v8 = Status.NotFound.x;\nval v9 = Status.Nope;\nval v10 = M.id;\nval v11 = zzz.y;\nval v12 = g;"),
                    [
                        "val v1 = name m.id",
                        "val v2 = state a.rows []",
                        "val v3 = state a.cur [id.x]",
                        "val v4 = ambient a.now []",
                        "val v5 = ambient a.now [len]",
                        "val v6 = 404",
                        "val v7 = name Status.Big",
                        "val v8 = name Status.NotFound.x",
                        "val v9 = name Status.Nope",
                        "val v10 = name M.id",
                        "val v11 = name zzz.y",
                        "val v12 = name g",
                    ]
                );
            },
        );
    t.case(
            "宣言の部分は、宣言を指す、最も短い、先頭からの要素。要素が二つ以上で、先頭の要素が、名前空間の名前なら、先頭の要素一つは、宣言の部分にしない。頭に誤りのある宣言は、指さない",
            || {
                let content = "state top: single<int>;\nnamespace b {\n  model M { id: string; }\n  state own: single<M>;\n}\nnamespace first.sub {\n  state x: single<int>;\n}\nnamespace a {\n  state b: single<int>;\n  state first: single<int>;\n  state bad list<int>;\n  fn o(): void {\n    val v1 = top;\n    val v2 = b.own.id;\n    val v3 = b;\n    val v4 = b.id;\n    val v5 = a.b.x;\n    val v6 = bad;\n    val v7 = first.sub.x;\n  }\n}\n";
                assert_eq!(
                    said(&body_of(&ir(content), "a.o")),
                    [
                        "val v1 = state top []",
                        "val v2 = state b.own [id]",
                        "val v3 = state a.b []",
                        "val v4 = name b.id",
                        "val v5 = state a.b [x]",
                        "val v6 = name bad",
                        "val v7 = state a.first [sub.x]",
                    ]
                );
            },
        );
    t.case(
            "見えている名前: 引数は、本体のすべて。`val` は、次の文から、ブロックの終わりまで。`for` の変数は、その `for` のブロック。`catch` の名前は、その波括弧の中。同じ名前は、最も後ろに書いたもの",
            || {
                let content = "namespace a {\n  model M { id: string; }\n  classify C of M { A; B; }\n  state p: single<M>;\n  state s: single<M>;\n  state cur: single<M>;\n  state t: single<M>;\n  state e: single<M>;\n  fn g(m: M): void;\n  fn o(p: M, xs: M[]): void {\n    val viaParam = p;\n    val before = s;\n    val s = s;\n    val after = s;\n    for (val cur of xs) { val t = cur; val seen = t; }\n    for (val cur of cur) { g(cur); }\n    val outside = cur;\n    val gone = t;\n    match (p by C) { A => { val t = 1; val inArm = t; }; else => none; };\n    disjoint { g(p); { val t = 3; val inBlock = t; } }\n    val still = t;\n    try { val inTry = e; } catch (e) { val held = e.id; val alone = e; val e = 1; val late = e.id; }\n    val freed = e;\n  }\n}\n";
                assert_eq!(
                    said(&body_of(&ir(content), "a.o")),
                    [
                        "val viaParam = name p",
                        "val before = state a.s []",
                        "val s = state a.s []",
                        "val after = name s",
                        "for cur of name xs { val t = name cur; val seen = name t }",
                        "for cur of state a.cur [] { op a.g(m: name cur) }",
                        "val outside = state a.cur []",
                        "val gone = state a.t []",
                        "match name p by a.C { A => block { val t = 1; val inArm = name t } | else B => none body }",
                        "disjoint { op a.g(m: name p) } | block { val t = 3; val inBlock = name t }",
                        "val still = state a.t []",
                        "try { val inTry = state a.e [] } catch e { val held = caught e [id] of []; val alone = name e; val e = 1; val late = name e.id }",
                        "val freed = state a.e []",
                    ]
                );
            },
        );
    t.case(
            "受ける例外は、その `catch` の名前を対象にした `match` のアームのうち、最も内側のものの、`cases` のケースの `exceptions` を、分類の宣言の順につないだもの。アームの外は、空",
            || {
                assert_eq!(
                    wired("try { add(m); } catch (e by X) {\n  Mine => g(m, e.code);\n  Other, Mine => {\n    match (e by X) { Rest => g(m, e.code); else => g(m, e.code); };\n    match (m by C) { A => g(m, e.code); else => none; };\n    try { add(m); } catch (e) { g(m, e.code); }\n    try { add(m); } catch (f by X) { Other => g(m, e.code); else => g(m, f.code); }\n    match (e by list) { Empty => g(m, e.code); else => none; };\n  };\n  else => g(m, e.code);\n}\ntry { add(m); } catch (e) {\n  match (e by X) { Mine => g(m, e.code); else => none; };\n  g(m, e.code);\n}"),
                    [
                        concat!(
                            "try { effect a.add(m: name m) } catch e { match caught e by a.X { ",
                            "Mine => op a.g(m: name m, k: caught e [code] of [a.E, a.F]) | ",
                            "Other, Mine => block { ",
                            "match caught e by a.X { Rest => op a.g(m: name m, k: caught e [code] of []) | else Mine, Other => op a.g(m: name m, k: caught e [code] of [a.E, a.F, a.G]) }; ",
                            "match name m by a.C { A => op a.g(m: name m, k: caught e [code] of [a.E, a.F, a.G]) | else B, D => none body }; ",
                            "try { effect a.add(m: name m) } catch e { op a.g(m: name m, k: caught e [code] of []) }; ",
                            "try { effect a.add(m: name m) } catch f { match caught f by a.X { Other => op a.g(m: name m, k: caught e [code] of [a.E, a.F, a.G]) | else Mine, Rest => op a.g(m: name m, k: caught f [code] of [a.E, a.F]) } }; ",
                            "match caught e by list { Empty => op a.g(m: name m, k: caught e [code] of []) | else HasItems => none body } } | ",
                            "else Rest => op a.g(m: name m, k: caught e [code] of []) } }",
                        ),
                        concat!(
                            "try { effect a.add(m: name m) } catch e { ",
                            "match caught e by a.X { Mine => op a.g(m: name m, k: caught e [code] of [a.E, a.F]) | else Other, Rest => none body }; ",
                            "op a.g(m: name m, k: caught e [code] of []) }",
                        ),
                    ]
                );
            },
        );
    t.case(
            "`match` の表: `subject` は、対象を書かなければ `ClassifyOwnedSubject`、見えている `catch` の名前なら `CaughtSubject`、ほかは `ValueSubject`。`classify` は、`list`、`nullable`、classify の `name`、ほかは、代わり",
            || {
                let content = spec("match (m by C) { B, A => none; };\nmatch (xs by list) { HasItems => none; else => none; };\nmatch (by nullable) { Some => none; else => none; };\nmatch (cur by nullable) { None => none; else => none; };\nmatch (by Phase) { Idle => none; else => none; };\nmatch (m ?? m by Nope) { A => none; else => none; };\nmatch (m by M) { A => none; };\nmatch (e by X) { Mine => none; };\ntry { add(m); } catch (e) {\n  match (e by X) { Mine => none; };\n  match (e.code by C) { A => none; };\n  val e = 1;\n  match (e by X) { Mine => none; };\n}");
                let content = content.replace("  fn o(", "  classify Phase of rows { Idle; Busy; }\n  fn o(");
                assert_eq!(
                    said(&body_of(&ir(&content), "a.o")),
                    [
                        "match name m by a.C { B, A => none body }",
                        "match name xs by list { HasItems => none body | else Empty => none body }",
                        "match owned by nullable { Some => none body | else None => none body }",
                        "match state a.cur [] by nullable { None => none body | else Some => none body }",
                        "match owned by a.Phase { Idle => none body | else Busy => none body }",
                        "match (name m ?? name m) by $missing:classify { A => none body | else  => none body }",
                        "match name m by $missing:classify { A => none body }",
                        "match name e by a.X { Mine => none body }",
                        concat!(
                            "try { effect a.add(m: name m) } catch e { ",
                            "match caught e by a.X { Mine => none body }; ",
                            "match caught e [code] of [] by a.C { A => none body }; ",
                            "val e = 1; ",
                            "match name e by a.X { Mine => none body } }",
                        ),
                    ]
                );
            },
        );
    t.case(
            "`else` のアームの `cases` は、分類のケースのうち、ほかのアームに書いていないものを、分類の宣言の順に。`list` は、`Empty`、`HasItems`。`nullable` は、`None`、`Some`",
            || {
                assert_eq!(
                    wired("match (m by C) { D => none; else => none; };\nmatch (m by C) { B => none; Nope, A => none; else => none; };\nmatch (m by C) { A, B => none; D => none; else => none; };\nmatch (xs by list) { Nope => none; else => none; };\nmatch (cur by nullable) { Nope => none; else => none; };"),
                    [
                        "match name m by a.C { D => none body | else A, B => none body }",
                        "match name m by a.C { B => none body | Nope, A => none body | else D => none body }",
                        "match name m by a.C { A, B => none body | D => none body | else  => none body }",
                        "match name xs by list { Nope => none body | else Empty, HasItems => none body }",
                        "match state a.cur [] by nullable { Nope => none body | else None, Some => none body }",
                    ]
                );
            },
        );
    t.case(
            "本体の表: 呼び出し、`none` 一つだけの値、ほかの値、`throw`、ブロック。値の `match` のアームのブロックの、最後の `return` の式は、`value` で、`statements` に入らない",
            || {
                assert_eq!(
                    wired("val k = match (m by C) { A => g(m, 1); B => m; D => none; };\nval k2 = match (m by C) { A => throw F; B => none ?? m; else => { val t = 1; return g(m, t); }; };\nval b: M?;\nb = match (m by C) { A => { return m; }; else => { add(m); }; };\nfor (val x of xs) { b collect match (x by C) { A => { return x; }; else => x; }; }\nreturn match (m by C) { A => { return m; }; else => { throw F; }; };")
                    .iter()
                    .filter(|line| !line.starts_with("val b"))
                    .collect::<Vec<_>>(),
                    [
                        "val k = match name m by a.C { A => op a.g(m: name m, k: 1) | B => name m | D => none body }",
                        "val k2 = match name m by a.C { A => throw \"a.F\"() | B => (none ?? name m) | else D => block { val t = 1 } value op a.g(m: name m, k: name t) }",
                        "b = match name m by a.C { A => block {  } value name m | else B, D => block { effect a.add(m: name m) } }",
                        "for x of name xs { b collect match name x by a.C { A => block {  } value name x | else B, D => name x } }",
                        "return match name m by a.C { A => block {  } value name m | else B, D => block never { throw \"a.F\"() } }",
                    ]
                );
            },
        );
}
