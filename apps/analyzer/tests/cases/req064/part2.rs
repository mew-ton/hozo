use super::*;

pub(super) fn cases(t: &mut Suite) {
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
