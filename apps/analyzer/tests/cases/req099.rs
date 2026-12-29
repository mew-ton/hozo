//! `Requirement.ANALYZER_REQ99` のケース。

use super::*;

pub(super) fn analyzer_req99(t: &mut Suite) {
    const A: &str = "  model M { id: string; }\n  exception E;\n  classify C of M { A; B; }\n  state rows: list<M>;\n  read fn byId(id: string): M? reads rows;\n  effect fn add(m: M): effects rows.post;\n  fn value(): M;\n  fn noValue(): void;\n  fn fail(): never throws E;";
    let found =
        |decls: &str| coded_marks(&format!("namespace a {{\n{A}\n{decls}\n}}\n"), "WIRE_REQ2");
    let texts = |wants: &[&str]| {
        marks(
            &wants
                .iter()
                .map(|text| ("WIRE_REQ2", *text))
                .collect::<Vec<_>>(),
        )
    };
    let lines = |decls: &str| lines_of(&format!("namespace a {{\n{A}\n{decls}\n}}\n"), "WIRE_REQ2");
    t.case(
            "`val x = 式`、`x = 式`、`xs collect 式` の、値のない式（値を返さない op の呼び出し、効果の呼び出し）は WIRE_REQ2。位置は、その式",
            || {
                assert_eq!(
                    found("  fn f(m: M, ms: M[]) {\n    val a = noValue();\n    val b = add(m);\n    val c = rows.post(m);\n    val d;\n    d = noValue();\n    val all;\n    for (val each of ms) {\n      all collect add(each);\n    }\n  }"),
                    texts(&["noValue()", "add(m)", "rows.post(m)", "noValue()", "add(each)"])
                );
            },
        );
    t.case(
            "同じ位置の、返らない式（`never` を返す op の呼び出し、どのアームも返らない `match`）も WIRE_REQ2",
            || {
                assert_eq!(
                    found("  fn f(m: M, ms: M[]): void throws E {\n    val a = fail();\n    val b = match (m by C) { A => throw E; B => fail(); };\n    val d;\n    d = fail();\n    val all;\n    for (val each of ms) {\n      all collect fail();\n    }\n  }"),
                    texts(&["fail()", "match (m by C) { A => throw E; B => fail(); }", "fail()", "fail()"])
                );
            },
        );
    t.case(
            "`return 式` の、値のない式は WIRE_REQ2。返らない式は、診断にしない。アームのブロックの `return` も、同じ",
            || {
                assert_eq!(
                    lines("  fn f(m: M): M? {\n    return add(m);\n  }\n  fn g(): M throws E {\n    return fail();\n  }\n  fn h(m: M): M throws E {\n    val x = match (m by C) {\n      A => {\n        return noValue();\n      };\n      B => {\n        return fail();\n      };\n    };\n    return value();\n  }"),
                    vec![12, 20]
                );
            },
        );
    t.case(
            "`match` は、どのアームの本体も、値のない呼び出しか、返らない本体で、値のない呼び出しを一つは持てば、値のない式。値（`none` も）か、返るブロックを、アームの本体に持てば、当たらない",
            || {
                assert_eq!(
                    lines("  fn f(m: M): void throws E {\n    val a = match (m by C) { A => noValue(); B => add(m); };\n    val b = match (m by C) { A => noValue(); B => throw E; };\n    val c = match (m by C) {\n      A => {\n        noValue();\n      };\n      B => fail();\n    };\n    val d = match (m by C) { A => m; B => none; };\n    val e = match (m by C) { A => value(); B => fail(); };\n    val g = match (m by C) {\n      A => {\n        return m;\n      };\n      B => fail();\n    };\n    val h = match (m by C) { A => none; B => fail(); };\n  }"),
                    vec![12, 13]
                );
            },
        );
    t.case(
            "返らない本体は、`throw`、返らない呼び出し、返らない文で終わるブロック、返らない式の `return` で終わるブロック。どのアームも返らない `match` は、`val` に入れると WIRE_REQ2 で、`return` の式では、診断にしない。値のない呼び出しを一つ持てば、`return` の式でも WIRE_REQ2。アームのない `match` は、診断にしない",
            || {
                assert_eq!(
                    lines("  fn f(m: M): void throws E {\n    val a = match (m by C) {\n      A => {\n        fail();\n      };\n      B => {\n        fail();\n      };\n    };\n    val b = match (m by C) {\n      A => {\n        return fail();\n      };\n      B => throw E;\n    };\n    val c = match (m by C) { };\n  }\n  fn g(m: M): M throws E {\n    return match (m by C) { A => noValue(); B => throw E; };\n  }\n  fn h(m: M): M throws E {\n    return match (m by C) { A => fail(); B => throw E; };\n  }"),
                    vec![12, 20, 29]
                );
            },
        );
    t.case(
            "値のある式（値を返す op、read、値）と、文として書いた、値のない式と、返らない式は、診断にしない",
            || {
                assert_eq!(
                    lines("  fn f(m: M): M? throws E {\n    noValue();\n    add(m);\n    val a = value();\n    val b = byId(m.id);\n    val c = m;\n    match (m by C) { A => none; B => noValue(); };\n    return b;\n  }\n  fn g(): void throws E {\n    fail();\n  }"),
                    Vec::<i64>::new()
                );
            },
        );
    t.case(
            "代わりの名前の呼び出しと、包む相手の呼び出しと、それをアームの本体に持つ `match` は、診断にしない",
            || {
                assert_eq!(
                    lines("  fn f(m: M): void throws E {\n    val a = nope();\n    val b = match (m by C) { A => nope(); B => noValue(); };\n  }\n  decorator fn around(next: fn) {\n    val got = next();\n  }"),
                    Vec::<i64>::new()
                );
            },
        );
}
