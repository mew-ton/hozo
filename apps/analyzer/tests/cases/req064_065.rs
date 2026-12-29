//! `Requirement.ANALYZER_REQ64` から `Requirement.ANALYZER_REQ65` までのケース。

use super::*;

pub(super) fn analyzer_req64(t: &mut Suite) {
    const DECLS: &str = "model M { id: string; n: int?; }\n  state rows: list<M>;\n  state cur: nullable<M>;\n  ambient now: string;\n  union Status { NotFound: 404; Big: M; }\n  exception E(code: int, why: string);\n  exception F;\n  exception G;\n  classify C of M { A; B; D; }\n  classify X of any exception { Mine: any exception as E | F; Other: any exception as G; Rest: any exception as else; }\n  read fn byId(id: string): M? reads rows;\n  effect fn add(m: M): effects rows.post;\n  fn fail(): never throws E;\n  fn g(m: M, k: int): M;\n";
    // 名前空間 `a` の op `o(m: M, xs: M[]): M` の本体に、`body` を書いた仕様
    let spec = |body: &str| -> String {
        format!("namespace a {{\n  {DECLS}  fn o(m: M, xs: M[]): M {{\n{body}\n  }}\n}}\n")
    };
    let wired = move |body: &str| -> Vec<String> { said(&body_of(&ir(&spec(body)), "a.o")) };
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
    t.case(
            "`match` の文と、`by` を書いた `catch` のアームのブロックの、最後の `return` は、`statements` に入り、`value` は、持たない。最後の文が `throw` のブロックの `return` も、同じ",
            || {
                assert_eq!(
                    wired("match (m by C) { A => { return m; }; else => none; };\ntry { add(m); } catch (e by X) { Mine => { return m; }; else => none; }\nval k = match (m by C) { A => { return m; throw F; }; else => m; };"),
                    [
                        "match name m by a.C { A => block { return name m } | else B, D => none body }",
                        "try { effect a.add(m: name m) } catch e { match caught e by a.X { Mine => block { return name m } | else Other, Rest => none body } }",
                        "val k = match name m by a.C { A => block never { return name m; throw \"a.F\"() } | else B, D => name m }",
                    ]
                );
            },
        );
    t.case(
            "`throw` の表: 見えている `catch` の名前は、`exception` が空で、`caught` がその名前。例外は、その `name` で、`args` の相手は、その `params`。ほかは、代わり `$missing:exception`",
            || {
                assert_eq!(
                    wired("try { add(m); } catch (e by X) { Mine => throw E(1, \"x\", 2); Other => throw Nope(1); Rest => throw M(1); }\ntry { add(m); } catch (e by X) { Mine => throw e; Other => throw e(1); Rest => { val e = 1; throw e; }; }\nmatch (m by C) { A => throw e; B => throw a.F; else => none; };"),
                    [
                        concat!(
                            "try { effect a.add(m: name m) } catch e never { match caught e by a.X { ",
                            "Mine => throw \"a.E\"(code: 1, why: \"x\", $missing:param: 2) | ",
                            "Other => throw \"$missing:exception\"($missing:param: 1) | ",
                            "Rest => throw \"$missing:exception\"($missing:param: 1) } }",
                        ),
                        concat!(
                            "try { effect a.add(m: name m) } catch e never { match caught e by a.X { ",
                            "Mine => throw \"\" caught e() | ",
                            "Other => throw \"\" caught e($missing:param: 1) | ",
                            "Rest => block never { val e = 1; throw \"$missing:exception\"() } } }",
                        ),
                        "match name m by a.C { A => throw \"$missing:exception\"() | B => throw \"a.F\"() | else D => none body }",
                    ]
                );
            },
        );
    t.case(
            "`Catch.never` は、最後の文が、`ThrowStmt` か、返らない式の `CallStmt` か `MatchStmt` のとき、真。返らない式は、`returns` が `NeverType` の op の呼び出しと、どのアームの本体も返らない `match`",
            || {
                let never = |handler: &str| -> bool {
                    let body = format!("try {{ add(m); }} catch (e) {{ {handler} }}");
                    let got = body_of(&ir(&spec(&body)), "a.o");
                    let Statement::Try(found) = &got[0] else {
                        panic!("want a try: {got:?}")
                    };
                    found.catch.never
                };
                assert!(never("throw F;"));
                assert!(never("g(m, 1); fail();"));
                assert!(never("match (m by C) { A => throw F; B => fail(); else => { fail(); }; };"));
                assert!(never("match (m by C) { A => throw F; else => { add(m); throw F; }; };"));
                // 最後の文でない、返らない式
                assert!(!never("fail(); g(m, 1);"));
                // 返る op、read、効果、代わり
                assert!(!never("g(m, 1);"));
                assert!(!never("byId(m.id);"));
                assert!(!never("add(m);"));
                assert!(!never("nope();"));
                // 返らない式を持つ、ほかの種類の文
                assert!(!never("val x = fail();"));
                // 返るアームを持つ match
                assert!(!never("match (m by C) { A => throw F; B => none; else => fail(); };"));
                assert!(!never("match (m by C) { A => throw F; B => m; else => fail(); };"));
                assert!(!never("match (m by C) { A => throw F; B => g(m, 1); else => fail(); };"));
                assert!(!never("match (m by C) { A => throw F; else => { fail(); add(m); }; };"));
                assert!(!never(""));
                // アームが一つも木に入らなかった match
                assert!(!never("match (m by C) { A none; };"));
            },
        );
    t.case(
            "`by` を書いた `catch` の `never` は、その `match` が返らない式か。`value` を持つ `BlockBody` の `never` は、`value` が返らない式か",
            || {
                assert_eq!(
                    wired("try { add(m); } catch (e by X) { Mine => throw e; else => fail(); }\nval k = match (m by C) { A => { return fail(); }; B => { return match (m by C) { A => throw F; else => fail(); }; }; else => { fail(); return m; }; };"),
                    [
                        "try { effect a.add(m: name m) } catch e never { match caught e by a.X { Mine => throw \"\" caught e() | else Other, Rest => op a.fail() } }",
                        concat!(
                            "val k = match name m by a.C { ",
                            "A => block never {  } value op a.fail() | ",
                            "B => block never {  } value match name m by a.C { A => throw \"a.F\"() | else B, D => op a.fail() } | ",
                            "else D => block { op a.fail() } value name m }",
                        ),
                    ]
                );
            },
        );
    t.case(
            "例外と `decorator fn` の本体も、`body` に入る。引数（残りの引数も）は、見えている名前。包む相手を受ける引数の名前の呼び出しは、`ProceedCallee` で、その名前は、見えている名前に入らない",
            || {
                let content = "namespace a {\n  model M { id: string; }\n  state id: single<string>;\n  state label: single<string>;\n  state more: single<string>;\n  state next: single<string>;\n  fn g(one: string, two: string): void;\n  exception Gone(id: string): M { val copy = id; return { id: copy }; }\n  decorator fn wrap(next: fn, label: string, ...more: string) { next(); g(label, more); next(label); g(next, id); }\n  fn o(): void { next(); }\n}\n";
                let got = ir(content);
                let exception = exceptions(&got, "a")[0].body.as_ref().expect("a body");
                assert_eq!(
                    said(&exception.statements),
                    ["val copy = name id", "return {id: name copy}"]
                );
                let decorator = decorators(&got, "a")[0].body.as_ref().expect("a body");
                assert_eq!(
                    said(&decorator.statements),
                    [
                        "proceed()",
                        "op a.g(one: name label, two: name more)",
                        "proceed($missing:param: name label)",
                        "op a.g(one: state a.next [], two: state a.id [])",
                    ]
                );
                // `decorator fn` の本体でなければ、`next` は、ただの名前
                assert_eq!(said(&body_of(&got, "a.o")), ["op $missing:fn()"]);
            },
        );
    t.case(
            "本体を書かない宣言は、`body` を持たない。木から欠けた文は、IR にも、ない",
            || {
                let content = "namespace a {\n  model M { }\n  exception Plain;\n  decorator fn bare();\n  fn leaf(m: M): void;\n  fn o(m: M): void {\n    leaf(m);\n    val = 3;\n    match (m by list) { Empty => leaf(m); HasItems leaf(m); };\n  }\n}\n";
                let got = analyzed(&[(PATH, content)], &[]);
                assert_eq!(codes(&got.diagnostics), [SYN, SYN, "MATCH_REQ7"]);
                assert_eq!(exceptions(&got.program, "a")[0].body, None);
                assert_eq!(decorators(&got.program, "a")[0].body, None);
                assert_eq!(ops(&got.program, "a")[0].body, None);
                assert_eq!(
                    said(&body_of(&got.program, "a.o")),
                    [
                        "op a.leaf(m: name m)",
                        "match name m by list { Empty => op a.leaf(m: name m) }",
                    ]
                );
            },
        );
    t.case(
        "語彙のファイルの宣言の本体も、IR に入る",
        || {
            let got = analyzed(
                &[(PATH, "fn leaf(): void;\n")],
                &[(HTTP, "namespace http { fn top(): void { leaf(); } }\n")],
            );
            let found = ops(&got.program, "http")[0].body.as_ref().expect("a body");
            assert_eq!(said(&found.statements), ["op leaf()"]);
            let Statement::Call(call) = &found.statements[0] else {
                panic!("want a call")
            };
            assert_eq!(call.span.file, HTTP);
        },
    );
    t.case(
            "`span`: 文、`Arm`、`Call`、`Match`、`MatchArm`、`RecordAtom`、`ListAtom` は、木の位置。`ValStmt` は、名前ごとに、同じ範囲",
            || {
                let content = spec("val p, q: M?;\nq = g(m, 11);\nfor (val x of xs) { add(x); }\ndisjoint { g(m, 21); { rows.post(m); } }\nval r = match (m by C) { A => { id: \"x\", n: none }; else => m; };\nval l = [cur ?? m, now];\nreturn Status.NotFound;");
                let got = body_of(&ir(&content), "a.o");
                let at = |needle: &str| span_of(PATH, &content, needle);
                let head = |needle: &str, width: i64| head_span(&content, needle, width);
                let [Statement::Val(p), Statement::Val(q), Statement::Assign(assign), Statement::For(looped), Statement::Disjoint(disjoint), Statement::Val(r), Statement::Val(l), Statement::Return(returned)] =
                    got.as_slice()
                else {
                    panic!("{got:?}")
                };
                assert_eq!([&p.span, &q.span], [&at("val p, q: M?;"); 2]);
                assert_eq!(assign.span, at("q = g(m, 11);"));
                let Expr::Call(called) = &assign.expr else { panic!("want a call") };
                assert_eq!(called.call.span, at("g(m, 11)"));
                let [first, second] = called.call.args.as_slice() else { panic!("want two") };
                let (Atom::Name(first), Atom::Literal(second)) = (&first.value, &second.value) else {
                    panic!("want a name and a literal")
                };
                assert_eq!((&first.span, &second.span), (&head("m, 11)", 1), &at("11")));
                assert_eq!(looped.span, at("for (val x of xs) { add(x); }"));
                let Atom::Name(source) = &looped.of else { panic!("want a name") };
                assert_eq!(source.span, head("xs) {", 2));
                let [Statement::Call(inner)] = looped.body.as_slice() else { panic!("want a call") };
                assert_eq!((&inner.span, &inner.call.span), (&at("add(x);"), &at("add(x)")));
                assert_eq!(disjoint.span, at("disjoint { g(m, 21); { rows.post(m); } }"));
                let spans: Vec<&Span> = disjoint.arms.iter().map(|arm| &arm.span).collect();
                assert_eq!(spans, [&at("g(m, 21);"), &at("{ rows.post(m); }")]);
                let Some(Expr::Match(matched)) = &r.expr else { panic!("want a match") };
                let matched = &matched.match_;
                assert_eq!(matched.span, at("match (m by C) { A => { id: \"x\", n: none }; else => m; }"));
                let spans: Vec<&Span> = matched.arms.iter().map(|arm| &arm.span).collect();
                assert_eq!(spans, [&at("A => { id: \"x\", n: none };"), &at("else => m;")]);
                let ArmBody::Atom(record) = &matched.arms[0].body else { panic!("want a value") };
                let Atom::Record(record) = &record.atom else { panic!("want a record") };
                assert_eq!(record.span, at("{ id: \"x\", n: none }"));
                let Atom::None(none) = &record.fields[1].value else { panic!("want none") };
                assert_eq!(none.span, at("none"));
                let Some(Expr::Atom(list)) = &l.expr else { panic!("want a value") };
                let Atom::List(list) = &list.atom else { panic!("want a list") };
                assert_eq!(list.span, at("[cur ?? m, now]"));
                let (Atom::Coalesce(joined), Atom::Ambient(ambient)) = (&list.items[0].value, &list.items[1].value) else {
                    panic!("want a coalesce and an ambient")
                };
                assert_eq!((&joined.span, &ambient.span), (&at("cur ?? m"), &head("now]", 3)));
                let Atom::State(state) = &joined.value else { panic!("want a state") };
                assert_eq!(state.span, head("cur ?? m", 3));
                assert_eq!(returned.span, at("return Status.NotFound;"));
                let Expr::Atom(arm) = &returned.expr else { panic!("want a value") };
                let Atom::Literal(arm) = &arm.atom else { panic!("want a literal") };
                assert_eq!(arm.span, at("Status.NotFound"));
            },
        );
    t.case(
            "`span`: `ThrowStmt` と `ThrowBody` は、`throw` の位置。`Catch` と、`by` を書いた `catch` の `MatchStmt`、`Match` は、`catch` の部分。`CoalesceAtom` は、`value` の始まりから、`fallback` の終わりまで",
            || {
                let content = spec("try { add(m); } catch (e by X) { Mine => throw E(e.code, \"w\"); else => none; }\ntry { g(m, 31); } catch (err) { throw err; }\nval d = cur ?? { id: \"y\" } ?? m;");
                let got = body_of(&ir(&content), "a.o");
                let at = |needle: &str| span_of(PATH, &content, needle);
                let [Statement::Try(armed), Statement::Try(plain), Statement::Val(joined)] = got.as_slice() else {
                    panic!("{got:?}")
                };
                let catching = at("catch (e by X) { Mine => throw E(e.code, \"w\"); else => none; }");
                assert_eq!(armed.span, at("try { add(m); } catch (e by X) { Mine => throw E(e.code, \"w\"); else => none; }"));
                assert_eq!(armed.catch.span, catching);
                let [Statement::Match(matched)] = armed.catch.body.as_slice() else { panic!("want a match") };
                assert_eq!((&matched.span, &matched.match_.span), (&catching, &catching));
                let ArmBody::Throw(thrown) = &matched.match_.arms[0].body else { panic!("want a throw") };
                assert_eq!(thrown.span, at("throw E(e.code, \"w\")"));
                let Atom::Caught(caught) = &thrown.args[0].value else { panic!("want a caught value") };
                assert_eq!(caught.span, at("e.code"));
                assert_eq!(plain.catch.span, at("catch (err) { throw err; }"));
                let [Statement::Throw(thrown)] = plain.catch.body.as_slice() else { panic!("want a throw") };
                assert_eq!((&thrown.span, &thrown.throw.span), (&at("throw err"), &at("throw err")));
                let Some(Expr::Atom(joined)) = &joined.expr else { panic!("want a value") };
                let Atom::Coalesce(outer) = &joined.atom else { panic!("want a coalesce") };
                assert_eq!(outer.span, at("cur ?? { id: \"y\" } ?? m"));
                let Atom::Coalesce(inner) = &outer.fallback else { panic!("want a coalesce") };
                assert_eq!(inner.span, at("{ id: \"y\" } ?? m"));
            },
        );
}

pub(super) fn analyzer_req65(t: &mut Suite) {
    /// 診断の、コードと、始まりの行と列と、長さ（一行の中）。
    fn found(content: &str) -> Vec<(String, i64, i64, i64)> {
        parse_with(&[(PATH, content)], &[])
            .iter()
            .map(|d| {
                let range = d.range.as_ref().expect("a range");
                (
                    d.code.clone(),
                    range.start.line,
                    range.start.col,
                    range.end.col - range.start.col,
                )
            })
            .collect()
    }
    let at = |line, col, len| (NARROWING.to_string(), line, col, len);
    const DECLS: &str = "namespace a {\n  model M { id: string; }\n  model N { id: string; }\n  scalar Id extends string;\n  classify K of M { A; B; }\n  classify L of M { A; X; }\n  classify S of string { P; Q; }\n  fn find(): M?;\n  classify F of find { Hit; Miss; }\n  state rows: list<M>;\n  classify Rows of rows { Empty; Full; }\n  exception Gone;\n  classify Failure of any exception { Soft: any exception as Gone; }\n";
    t.case(
            "`on` の前の型が、classify の対象の型の、部分集合でない: 位置は、その型の式の、最初の字句。op の分類の対象の型は、その op の戻り値の型",
            || {
                let content = format!("{DECLS}  fn f1(a: N on K.A, b: M[] on K.A, c: M? on K.A | K.B);\n  fn f2(a: M[] on F.Hit, b: a.N on F.Hit | F.Miss);\n  fn f3(a: string on S.P, b: list<N on K.A>);\n}}\n");
                assert_eq!(
                    found(&content),
                    [
                        at(14, 12, 1),
                        at(14, 25, 1),
                        at(14, 40, 1),
                        at(15, 12, 1),
                        at(15, 29, 3),
                        at(16, 35, 1),
                    ]
                );
            },
        );
    t.case(
            "部分集合になる型: 等しい型、scalar、リテラルの型、省略できる対象の型の、中の型、`of` が部分集合になる `CaseType`",
            || {
                let content = format!("{DECLS}  fn f(a: M on K.A | K.B, b: Id on S.P, c: \"x\" on S.Q, d: M? on F.Hit, e: M on F.Miss);\n  classify Deep of M {{ X; }}\n  fn g(a: single<M on K.A> on Deep.X);\n}}\n");
                assert_eq!(found(&content), []);
            },
        );
    t.case(
            "最初のケースと、別の classify のケース: 位置は、そのケース。ケースごとに、一つ（前に書いたケースと、同じでも）。`on` の前の型は、見ない",
            || {
                let content = format!("{DECLS}  fn f(a: M on K.A | L.X, b: N on L.A | K.B | a.L.X | F.Hit);\n  fn g(a: M on K.A | L.A | L.A);\n}}\n");
                assert_eq!(
                    found(&content),
                    [at(14, 22, 3), at(14, 41, 3), at(14, 55, 5), at(15, 22, 3), at(15, 28, 3)]
                );
            },
        );
    t.case(
            "前に書いたケースと、classify も、名前も、同じケース: 位置は、そのケース。修飾の書き方が違っても、同じケース。別の classify の、同じ名前のケースは、別の classify の誤り",
            || {
                let content = format!("{DECLS}  fn f(a: M on K.A | K.A, b: N on K.B | K.A | a.K.B | K.B, c: M on K.A | L.A | K.A, d: M on K.B | L.A | K.A);\n}}\n");
                assert_eq!(
                    found(&content),
                    [
                        at(14, 22, 3),
                        at(14, 47, 5),
                        at(14, 55, 3),
                        at(14, 74, 3),
                        at(14, 80, 3),
                        at(14, 99, 3)
                    ]
                );
            },
        );
    t.case(
            "絞り込みの診断にしない型の式（診断は、名前の診断だけ）: ケースのどれかの classify が、代わりになる（何も指さない名前、状態の分類、例外の分類）。ケースのどれかが、その classify にない名前",
            || {
                let content = format!("{DECLS}  fn f(a: N on Nope.A, b: N on K.A | Nope.B | K.A, c: N on Rows.Full, d: N on K.A | Failure.Soft, e: N on K.Zed, g: N on K.A | K.A | L.Zed);\n}}\n");
                let named = |code: &str, col, len| (code.to_string(), 14, col, len);
                assert_eq!(
                    found(&content),
                    [
                        named(MISSING, 16, 6),
                        named(MISSING, 38, 6),
                        named(REJECTED, 60, 9),
                        named(REJECTED, 85, 12),
                        named(REACH, 109, 3),
                        named(REACH, 136, 3),
                    ]
                );
            },
        );
    t.case(
        "中の型の式は、外の型の式と、別に見る: 外が、診断にしない型の式でも、誤りのある型の式でも",
        || {
            let content = format!(
                "{DECLS}  fn f(a: list<N on K.A> on Nope.a, b: list<N on K.A> on K.A | K.A);\n}}\n"
            );
            assert_eq!(
                found(&content),
                [
                    (MISSING.to_string(), 14, 29, 6),
                    at(14, 16, 1),
                    at(14, 45, 1),
                    at(14, 64, 3)
                ]
            );
        },
    );
    t.case(
            "`on` の前の型は、書いた位置の型として写す: デコレータの引数の型では、名前だけの union は、その union",
            || {
                let content = format!("{DECLS}  union Names {{ Gone; }}\n  decorator fn wrap(next: fn, limit: list<Names on K.A>);\n  fn f(a: list<Names on K.A>);\n}}\n");
                let narrowing: Vec<_> =
                    found(&content).into_iter().filter(|(code, ..)| code == NARROWING).collect();
                assert_eq!(narrowing, [at(15, 43, 5)]);
            },
        );
    t.case(
            "対象の型が、代わりを含む classify のケースは、`on` の前の型を、見ない（重なったケースは、診断にする）。`of never` の classify の対象の型は、`never`",
            || {
                assert_eq!(
                    found("model M { }\nclassify D of never { A; }\nstate s: M on C.A;\nstate t: M on D.A;\nstate u: M on C.A | C.A;\nclassify C of Nope { A; }\n"),
                    [
                        ("RES_REQ1".to_string(), 6, 15, 4),
                        at(4, 10, 1),
                        at(5, 21, 3)
                    ]
                );
            },
        );
    t.case(
            "見る型の式: 宣言の木の型の式と、その中の型の式",
            || {
                let content = format!("{DECLS}  decorator fn wrap(next: fn, limit: list<N on K.A>, ...rest: list<N on K.A>);\n  decorator mark(limit: list<N on K.A>) for model;\n  model W {{ f: N on K.A; }}\n  model Ix {{ [key: N on K.A]: nullable<N on K.A>; }}\n  model V extends W {{ override f: N on K.A; }}\n  scalar Sc extends N on K.A;\n  union U {{ One: N on K.A; Two: {{ g: N on K.A; }}; }}\n  state st: N on K.A;\n  ambient amb: N on K.A;\n  fn run(p: N on K.A): N on K.A;\n  read fn rd(p: N on K.A): N on K.A reads st;\n  effect fn ef(p: N on K.A): N on K.A effects st.put;\n  exception Ex(p: N on K.A): N on K.A {{ return p; }}\n  classify Sub of N on K.A {{ Hit: N on K.A as N on K.A; }}\n}}\n");
                let lines: Vec<i64> = found(&content)
                    .iter()
                    .filter(|(code, ..)| code == NARROWING)
                    .map(|(_, line, ..)| *line)
                    .collect();
                assert_eq!(
                    lines,
                    [
                        14, 14, 15, 16, 17, 17, 18, 19, 20, 20, 21, 22, 23, 23, 24, 24, 25, 25, 26, 26, 27,
                        27
                    ]
                );
            },
        );
    t.case(
            "見ない型の式: classify のケースの `as` の前と、デコレータの `any case of` と、付ける先の `case of` の後ろ",
            || {
                let content = format!("{DECLS}  decorator fn wrap(next: fn, c: any case of N on K.A);\n  decorator mark for case of N on K.A;\n  classify Sub of M {{ Hit: N on K.A as M; }}\n}}\n");
                let narrowing = found(&content).into_iter().filter(|(code, ..)| code == NARROWING);
                assert_eq!(narrowing.count(), 0);
            },
        );
    t.case(
            "配線の本体の `val` の型: 入れ子の文の中も（集める文の値と、`disjoint` の文のアームも）。op、例外、`decorator fn` の本体",
            || {
                let content = format!("{DECLS}  fn one(m: M): M;\n  fn run(m: M, ms: M[]): M throws Gone {{\n    val a: N on K.A = one(m);\n    val b: N on K.A, c: N on K.B;\n    for (val each of ms) {{\n      val d: N on K.A = one(each);\n    }}\n    disjoint {{\n      {{ val e: N on K.A = one(m); }}\n      one(m);\n    }}\n    try {{\n      val g: N on K.A = one(m);\n    }} catch (e) {{\n      val h: N on K.A = one(m);\n    }}\n    try {{\n      one(m);\n    }} catch (e by Failure) {{\n      Soft => {{ val i: N on K.A = one(m); }};\n    }}\n    match (m by K) {{\n      A => {{ val j: N on K.A = one(m); }};\n      else => {{ val k: N on K.A = one(m); }};\n    }}\n    val l = match (m by K) {{\n      A => {{ val n: N on K.A = one(m); return n; }};\n      B => m;\n    }};\n    b = match (m by K) {{ A => {{ val o: N on K.A = one(m); return o; }}; B => m; }};\n    val acc: M[];\n    for (val each of ms) {{\n      acc collect match (each by K) {{ A => {{ val s: N on K.A = one(each); return s; }}; B => each; }};\n    }}\n    disjoint {{\n      match (m by K) {{ A => {{ val t: N on K.A = one(m); }}; else => {{ one(m); }}; }}\n      one(m);\n    }}\n    return match (m by K) {{ A => {{ val p: N on K.A = one(m); return p; }}; B => m; }};\n  }}\n  exception Ex(m: M): M {{\n    val q: N on K.A = m;\n    return q;\n  }}\n  decorator fn wrap(next: fn, m: M) {{\n    val r: N on K.A = m;\n    next();\n  }}\n}}\n");
                let lines: Vec<i64> = found(&content)
                    .iter()
                    .filter(|(code, ..)| code == NARROWING)
                    .map(|(_, line, ..)| *line)
                    .collect();
                assert_eq!(lines, [16, 17, 17, 19, 22, 26, 28, 33, 36, 37, 40, 43, 46, 49, 52, 55, 59]);
            },
        );
    t.case(
            "語彙のファイルの型の式も、見る。診断の並びは、classify のケースの診断の後ろで、read と効果の戻り値の診断の前。ファイルの順と、宣言の順。一つの宣言の中は、位置の順",
            || {
                let got = parse_with(
                    &[(PATH, "model M { }\nmodel N { }\nclassify K of M { A; B; }\nread fn r(): void reads s;\nstate s: list<N on K.A | K.A> on K.B | K.B;\nfn f(a: N on K.A): N on K.B;\nclassify Bad of M? { Rest: M? as else; }\n")],
                    &[(HTTP, "namespace http { model P { } model Q { } classify C of P { A; } state t: Q on C.A; }\n")],
                );
                let found: Vec<(&str, Option<&str>, i64, i64)> = got
                    .iter()
                    .map(|d| {
                        let start = &d.range.as_ref().expect("a range").start;
                        (d.code.as_str(), d.file.as_deref(), start.line, start.col)
                    })
                    .collect();
                assert_eq!(
                    found,
                    [
                        ("CLS_REQ7", Some(PATH), 7, 34),
                        (NARROWING, Some(PATH), 5, 26),
                        (NARROWING, Some(PATH), 5, 40),
                        (NARROWING, Some(PATH), 6, 9),
                        (NARROWING, Some(PATH), 6, 20),
                        (NARROWING, Some(HTTP), 1, 74),
                        (RESULT, Some(PATH), 4, 14),
                    ]
                );
            },
        );
}
