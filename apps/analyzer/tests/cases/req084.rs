//! `Requirement.ANALYZER_REQ84` のケース。

use super::*;

pub(super) fn analyzer_req84(t: &mut Suite) {
    t.case(
            "呼び出し: 相手の引数のうち、書いていない、省略できないもの。位置は、呼び出しの全体。呼び出し一つに、一つ",
            || {
                assert_eq!(
                    marked("namespace a {\n  fn g(x: string, y: string, z: string?);\n  fn f() {\n    g(\"x\");\n    g(\"x\", \"y\");\n    g();\n  }\n}\n"),
                    marks(&[("BIND_REQ4", "g(\"x\")"), ("BIND_REQ4", "g()")]),
                );
            },
        );
    t.case(
            "引数のレコード: レコードの model の、書いていない、省略できないフィールド。入れ子のレコードと、並びの要素の中も",
            || {
                assert_eq!(
                    marked("namespace a {\n  model In { id: string; name: string; note: string?; }\n  model Wrap { in: In; tag: string?; }\n  fn take(in: In);\n  fn wrap(w: Wrap);\n  fn all(ins: In[]);\n  fn f() {\n    take({ id: \"x\" });\n    take({ id: \"x\", name: \"n\" });\n    wrap({ in: { name: \"n\" } });\n    wrap({ });\n    all([{ id: \"a\", name: \"n\" }, { id: \"b\" }]);\n  }\n}\n"),
                    marks(&[("BIND_REQ4", "take({ id: \"x\" })"), ("BIND_REQ4", "wrap({ in: { name: \"n\" } })"), ("BIND_REQ4", "wrap({ })"), ("BIND_REQ4", "all([{ id: \"a\", name: \"n\" }, { id: \"b\" }])")]),
                );
            },
        );
    t.case(
            "`bind` が埋める位置（`Call.bound`）は、欠けていない。`bind` の相手でない名前空間の op は、埋まらない",
            || {
                assert_eq!(
                    marked("namespace a {\n  export scalar Token extends string;\n  state token: single<Token>;\n  bind token to b.*;\n  model In { id: string; token: Token; }\n  fn take(in: In);\n  fn f(t: Token) {\n    b.take({ id: \"x\" });\n    b.take({ id: \"x\", token: t });\n    b.one();\n    b.take({ });\n    take({ id: \"x\" });\n  }\n}\nnamespace b {\n  export model In { id: string; token: a.Token; }\n  export fn take(in: In);\n  export fn one(t: a.Token);\n}\n"),
                    marks(&[("BIND_REQ4", "b.take({ })"), ("BIND_REQ4", "take({ id: \"x\" })")]),
                );
            },
        );
    t.case(
            "書いていない、省略できる引数と項目は、中を `bind` が埋めるなら、空のレコードとして見る。`none` を書けば、見ない",
            || {
                assert_eq!(
                    marked("namespace a {\n  export scalar Token extends string;\n  state token: single<Token>;\n  bind token to b.*;\n  fn f() {\n    b.take();\n    b.take(none);\n    b.wrap({ tag: \"t\" });\n    b.wrap({ tag: \"t\", in: none });\n    b.page();\n  }\n}\nnamespace b {\n  export model In { id: string; token: a.Token; }\n  export model Wrap { in: In?; tag: string; }\n  export model Page { token: a.Token; size: int?; }\n  export fn take(in: In?);\n  export fn wrap(wrap: Wrap);\n  export fn page(page: Page?);\n}\n"),
                    marks(&[("BIND_REQ4", "b.take()"), ("BIND_REQ4", "b.wrap({ tag: \"t\" })")]),
                );
            },
        );
    t.case(
            "read、効果、状態の操作を直に呼ぶ効果、`throw` も、見る。`bind` は、op でない相手の引数を、埋めない",
            || {
                assert_eq!(
                    marked("namespace a {\n  scalar Token extends string;\n  model M { id: string; note: string; }\n  exception Busy(wait: duration, note: string?);\n  state token: single<Token>;\n  state rows: list<M>;\n  bind token to a.*;\n  read fn byToken(t: Token, id: string?): M? reads rows;\n  effect fn add(m: M): effects rows.post;\n  classify K of M { A; B; }\n  fn viaOp(t: Token): M?;\n  fn f(m: M): M? throws Busy {\n    add();\n    add({ id: \"x\" });\n    rows.post();\n    val found = byToken();\n    val bound = viaOp();\n    return match (m by K) {\n      A => throw Busy;\n      B => byToken(token, m.id);\n    };\n  }\n}\n"),
                    marks(&[("BIND_REQ4", "add()"), ("BIND_REQ4", "add({ id: \"x\" })"), ("BIND_REQ4", "rows.post()"), ("BIND_REQ4", "byToken()"), ("BIND_REQ4", "throw Busy")]),
                );
            },
        );
    t.case(
            "呼び出しの引数の外の値の、最も外のレコード: `return`、`val`、値を入れる文、集める文、アームの本体、`??` の右。位置は、そのレコード。並びの要素は、要素ごと",
            || {
                assert_eq!(
                    marked("namespace a {\n  model U { id: string; name: string; note: string?; }\n  model W { u: U; tag: string; }\n  classify K of U { A; B; }\n  fn mk(): U {\n    return { id: \"x\" };\n  }\n  fn mkW(): W {\n    return { u: { name: \"n\" } };\n  }\n  fn ok(): U {\n    return { id: \"x\", name: \"n\" };\n  }\n  fn take(u: U);\n  fn f(us: U[], maybe: U?) {\n    val x: U = { name: \"n\" };\n    val y: U;\n    y = { id: \"y\" };\n    val zs: U[];\n    for (val u of us) {\n      zs collect { id: \"z\" };\n    }\n    val both: U[] = [{ id: \"a\", name: \"n\" }, { id: \"b\" }, { name: \"c\" }];\n    val z: U = maybe ?? { id: \"q\" };\n    take(maybe ?? { name: \"r\" });\n  }\n  fn g(u: U): U {\n    return match (u by K) {\n      A => { id: \"a\", name: \"a\" };\n      B => { id: \"b\" };\n    };\n  }\n}\n"),
                    marks(&[("BIND_REQ4", "{ id: \"x\" }"), ("BIND_REQ4", "{ u: { name: \"n\" } }"), ("BIND_REQ4", "{ name: \"n\" }"), ("BIND_REQ4", "{ id: \"y\" }"), ("BIND_REQ4", "{ id: \"z\" }"), ("BIND_REQ4", "{ id: \"b\" }"), ("BIND_REQ4", "{ name: \"c\" }"), ("BIND_REQ4", "{ id: \"q\" }"), ("BIND_REQ4", "{ name: \"r\" }"), ("BIND_REQ4", "{ id: \"b\" }")]),
                );
            },
        );
    t.case(
            "union のアームに入るレコードは、そのアームの型の model で、見る",
            || {
                assert_eq!(
                    marked("namespace a {\n  model Dog { name: string; owner: string; }\n  model Cat { lives: int; }\n  union Pet { D: Dog; C: Cat; }\n  model Home { pet: Pet; }\n  fn adopt(pet: Pet);\n  fn move(home: Home);\n  fn mk(): Pet {\n    return { name: \"pochi\" };\n  }\n  fn f() {\n    adopt({ name: \"pochi\" });\n    move({ home: 1 });\n    move({ pet: { name: \"pochi\" } });\n    adopt({ lives: 9 });\n  }\n}\n"),
                    marks(&[("BIND_REQ4", "{ name: \"pochi\" }"), ("BIND_REQ4", "adopt({ name: \"pochi\" })"), ("TYPE_REQ5", "home"), ("BIND_REQ4", "move({ home: 1 })"), ("BIND_REQ4", "move({ pet: { name: \"pochi\" } })")]),
                );
            },
        );
    t.case(
            "`decorator fn` と、例外の本体も、呼び出しと、呼び出しの引数の外の値を、見る",
            || {
                assert_eq!(
                    marked("namespace a {\n  model U { id: string; name: string; }\n  fn put(u: U, n: int);\n  decorator fn stamped(next: fn) {\n    val u: U = { id: \"d\" };\n    put(u);\n    put({ id: \"e\" }, 1);\n    next();\n  }\n  exception Bad(code: int): U {\n    put({ id: \"f\", name: \"n\" });\n    return { id: \"g\" };\n  }\n}\n"),
                    marks(&[("BIND_REQ4", "{ id: \"d\" }"), ("BIND_REQ4", "put(u)"), ("BIND_REQ4", "put({ id: \"e\" }, 1)"), ("BIND_REQ4", "put({ id: \"f\", name: \"n\" })"), ("BIND_REQ4", "{ id: \"g\" }")]),
                );
            },
        );
    t.case(
            "引数を確かめない呼び出しと、代わりを含む型の位置は、見ない。型の診断のある値でも、欠けは、見る: 診断は、その値の、型の診断の後ろ",
            || {
                assert_eq!(
                    marked("namespace a {\n  model U { id: string; name: string; }\n  state rows: list<U>;\n  fn typed(u: U, n: Nope, m: Nope2?);\n  fn two(a: string, u: U);\n  fn f() {\n    nope();\n    rows.put();\n    typed({ id: \"x\", name: \"n\" });\n    two(1, { id: 2 });\n  }\n}\n"),
                    marks(&[("RES_REQ1", "Nope"), ("RES_REQ1", "Nope2"), ("RES_REQ1", "nope"), ("TYPE_REQ4", "1"), ("TYPE_REQ4", "2"), ("BIND_REQ4", "two(1, { id: 2 })")]),
                );
            },
        );
    t.case(
            "代わりを含む型のフィールドと引数は、書いていなくても、欠けに数えない",
            || {
                assert_eq!(
                    marked("namespace a {\n  model U { id: string; x: Nope; }\n  fn take(u: U, n: Nope);\n  fn mk(): U {\n    return { id: \"a\" };\n  }\n  fn f() {\n    take({ id: \"b\" });\n    take({ });\n  }\n}\n"),
                    marks(&[("RES_REQ1", "Nope"), ("RES_REQ1", "Nope"), ("BIND_REQ4", "take({ })")]),
                );
            },
        );
    t.case(
            "同じ名前の項目（`TYPE_REQ6`）は、最初のものを見る",
            || {
                assert_eq!(
                    marked("namespace a {\n  model U { id: string; name: string; }\n  model W { u: U; }\n  fn wrap(w: W);\n  fn f() {\n    wrap({ u: { id: \"a\", name: \"n\" }, u: { id: \"b\" } });\n    wrap({ u: { id: \"c\" }, u: { id: \"d\", name: \"n\" } });\n  }\n}\n"),
                    marks(&[("TYPE_REQ6", "u"), ("TYPE_REQ6", "u"), ("BIND_REQ4", "wrap({ u: { id: \"c\" }, u: { id: \"d\", name: \"n\" } })")]),
                );
            },
        );
    t.case(
            "アームのブロックの `return` の値も、見る。`??` の右の値は、見ない呼び出しの引数の中でも、見る。`decorator fn` の本体の `throw` も、見る",
            || {
                assert_eq!(
                    marked("namespace a {\n  model U { id: string; name: string; }\n  classify K of U { A; B; }\n  exception Busy(wait: duration);\n  state rows: list<U>;\n  fn put(u: U, n: int);\n  fn g(u: U): U {\n    return match (u by K) {\n      A => u;\n      B => {\n        return { id: \"b\" };\n      };\n    };\n  }\n  fn f(maybe: U?) {\n    nope(maybe ?? { id: \"c\" });\n    rows.put(maybe ?? { id: \"d\" });\n  }\n  decorator fn stamped(next: fn, maybe: U?): throws Busy {\n    put(maybe ?? { id: \"e\" });\n    match (maybe by nullable) {\n      None => throw Busy;\n      Some => next();\n    };\n  }\n}\n"),
                    marks(&[("BIND_REQ4", "{ id: \"b\" }"), ("RES_REQ1", "nope"), ("BIND_REQ4", "{ id: \"c\" }"), ("BIND_REQ4", "{ id: \"d\" }"), ("BIND_REQ4", "{ id: \"e\" }"), ("BIND_REQ4", "put(maybe ?? { id: \"e\" })"), ("BIND_REQ4", "throw Busy")]),
                );
            },
        );
    t.case(
            "`decorator fn` と、例外の本体の呼び出しも、宣言した名前空間の `bind` が埋める",
            || {
                assert_eq!(
                    marked("namespace a {\n  scalar Token extends string;\n  state token: single<Token>;\n  bind token to a.*;\n  fn audit(label: string, t: Token);\n  exception Late(t: Token): Shape {\n    audit(\"y\");\n    audit();\n    return { t };\n  }\n  model Shape { t: Token; }\n  decorator fn audited(next: fn) {\n    audit(\"x\");\n    audit();\n    next();\n  }\n}\n"),
                    marks(&[("BIND_REQ4", "audit()"), ("BIND_REQ4", "audit()")]),
                );
            },
        );
    t.case("診断の文は、欠けている道を、`.` でつないで、並べる", || {
            let got = parse_with(
                &[(PATH, "model U { id: string; name: string; }\nmodel W { u: U; tag: string; us: U[]; }\nfn take(w: W, n: int);\nfn f() {\n  take({ u: { id: \"x\" }, us: [{ id: \"y\" }] });\n}\n")],
                &[],
            );
            assert_eq!(codes(&got), ["BIND_REQ4"]);
            assert!(got[0].message.contains("w.u.name、w.tag、w.us[0].name、n"), "{}", got[0].message);
        });
    t.case("語彙のファイルの本体も、見る", || {
        assert_with(
            &[],
            &[(
                HTTP,
                "namespace http {\n  fn g(x: string);\n  fn f() {\n    g();\n  }\n}\n",
            )],
            &[in_file(spans("BIND_REQ4", 4, 5, 3), HTTP)],
        );
    });
}
