//! `Requirement.ANALYZER_REQ99` から `Requirement.ANALYZER_REQ104` までのケース。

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

pub(super) fn analyzer_req100(t: &mut Suite) {
    let found = |content: &str| {
        let subjects = marked(content).into_iter();
        subjects
            .filter(|(code, _)| code == "MATCH_REQ6" || code == "MATCH_REQ7")
            .collect::<Vec<_>>()
    };
    t.case(
            "標準の分類の対象が、絞り込んだ型なら、絞り込む前の型で見る",
            || {
                assert_eq!(found("namespace a {\n  classify C of string? { P; Q; }\n  classify L of string[] { X; Y; }\n  fn f(x: string? on C.P, xs: string[] on L.X) {\n    match (x by nullable) { None => none; Some => none; }\n    match (xs by list) { Empty => none; HasItems => none; }\n    match (x by list) { Empty => none; HasItems => none; }\n    match (xs by nullable) { None => none; Some => none; }\n  }\n}\n"), marks(&[("MATCH_REQ7", "x"), ("MATCH_REQ7", "xs")]));
            },
        );
    t.case(
            "対象が、受けた例外なら、例外の分類でない分類（標準の分類も）は MATCH_REQ7。位置は、分類の名前。例外の分類は、当たらない",
            || {
                let content = "namespace b {\n  state far: nullable<string>;\n}\nnamespace a {\n  model M { id: string; }\n  model N { id: string; }\n  exception Failed;\n  state rows: list<M>;\n  state token: nullable<string>;\n  state title: single<string>;\n  classify Kind of M { A; B; }\n  classify Empty of never { A; }\n  classify Session of token { In; Out; }\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  fn find(): M?;\n  classify Found of find { Hit: find as M; Miss: find as else; }\n  fn send(): throws Failed;\n  fn note();\n  fn f() {\n    try {\n      send();\n    } catch (e) {\n      match (e by Kind) { A => note(); B => note(); }\n      match (e by list) { Empty => note(); HasItems => note(); }\n      match (e by Failure) { Soft => note(); Rest => note(); }\n    }\n    try {\n      send();\n    } catch (e by Session) {\n      In => note();\n      Out => note();\n    }\n  }\n}\n";
                let wants = marks(&[
                    ("MATCH_REQ7", "Kind"),
                    ("MATCH_REQ7", "list"),
                    ("MATCH_REQ7", "Session"),
                ]);
                assert_eq!(found(content), wants);
            },
        );
    t.case(
            "例外の分類は、対象が、受けた例外でない `match`（対象を書かないものも）なら MATCH_REQ7。位置は、分類の名前",
            || {
                let content = "namespace b {\n  state far: nullable<string>;\n}\nnamespace a {\n  model M { id: string; }\n  model N { id: string; }\n  exception Failed;\n  state rows: list<M>;\n  state token: nullable<string>;\n  state title: single<string>;\n  classify Kind of M { A; B; }\n  classify Empty of never { A; }\n  classify Session of token { In; Out; }\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  fn find(): M?;\n  classify Found of find { Hit: find as M; Miss: find as else; }\n  fn send(): throws Failed;\n  fn note();\n  fn f(m: M) {\n    match (m by Failure) { Soft => note(); Rest => note(); }\n    match (by Failure) { Soft => note(); Rest => note(); }\n  }\n}\n";
                let wants = marks(&[
                    ("MATCH_REQ7", "Failure"),
                    ("MATCH_REQ7", "Failure"),
                ]);
                assert_eq!(found(content), wants);
            },
        );
    t.case(
            "状態の分類に、対象を書いた `match` は MATCH_REQ7 で、位置は、対象。対象を書かなければ、当たらない",
            || {
                let content = "namespace b {\n  state far: nullable<string>;\n}\nnamespace a {\n  model M { id: string; }\n  model N { id: string; }\n  exception Failed;\n  state rows: list<M>;\n  state token: nullable<string>;\n  state title: single<string>;\n  classify Kind of M { A; B; }\n  classify Empty of never { A; }\n  classify Session of token { In; Out; }\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  fn find(): M?;\n  classify Found of find { Hit: find as M; Miss: find as else; }\n  fn send(): throws Failed;\n  fn note();\n  fn f(m: M) {\n    match (m by Session) { In => note(); Out => note(); }\n    match (token by Session) { In => note(); Out => note(); }\n    match (by Session) { In => note(); Out => note(); }\n  }\n}\n";
                let wants = marks(&[
                    ("MATCH_REQ7", "m"),
                    ("MATCH_REQ7", "token"),
                ]);
                assert_eq!(found(content), wants);
            },
        );
    t.case(
            "値の分類、op の分類、標準の分類に、対象を書かない `match` は MATCH_REQ7。位置は、分類の名前",
            || {
                let content = "namespace b {\n  state far: nullable<string>;\n}\nnamespace a {\n  model M { id: string; }\n  model N { id: string; }\n  exception Failed;\n  state rows: list<M>;\n  state token: nullable<string>;\n  state title: single<string>;\n  classify Kind of M { A; B; }\n  classify Empty of never { A; }\n  classify Session of token { In; Out; }\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  fn find(): M?;\n  classify Found of find { Hit: find as M; Miss: find as else; }\n  fn send(): throws Failed;\n  fn note();\n  fn f() {\n    match (by Kind) { A => note(); B => note(); }\n    match (by Found) { Hit => note(); Miss => note(); }\n    match (by list) { Empty => note(); HasItems => note(); }\n    match (by nullable) { None => note(); Some => note(); }\n  }\n}\n";
                let wants = marks(&[
                    ("MATCH_REQ7", "Kind"),
                    ("MATCH_REQ7", "Found"),
                    ("MATCH_REQ7", "list"),
                    ("MATCH_REQ7", "nullable"),
                ]);
                assert_eq!(found(content), wants);
            },
        );
    t.case(
            "標準の分類 `list` の対象の型が、並びでなければ MATCH_REQ7。`nullable` の対象の型が、省略できる型でなければ MATCH_REQ7。位置は、対象。状態、引数、値で、同じ。`none` は、省略できる型として扱う",
            || {
                let content = "namespace b {\n  state far: nullable<string>;\n}\nnamespace a {\n  model M { id: string; }\n  model N { id: string; }\n  exception Failed;\n  state rows: list<M>;\n  state token: nullable<string>;\n  state title: single<string>;\n  classify Kind of M { A; B; }\n  classify Empty of never { A; }\n  classify Session of token { In; Out; }\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  fn find(): M?;\n  classify Found of find { Hit: find as M; Miss: find as else; }\n  fn send(): throws Failed;\n  fn note();\n  fn f(m: M, ms: M[], maybe: M?) {\n    match (rows by list) { Empty => note(); HasItems => note(); }\n    match (ms by list) { Empty => note(); HasItems => note(); }\n    match (token by nullable) { None => note(); Some => note(); }\n    match (maybe by nullable) { None => note(); Some => note(); }\n    match (none by nullable) { None => note(); Some => note(); }\n    match (token by list) { Empty => note(); HasItems => note(); }\n    match (title by list) { Empty => note(); HasItems => note(); }\n    match (m by list) { Empty => note(); HasItems => note(); }\n    match (none by list) { Empty => note(); HasItems => note(); }\n    match (rows by nullable) { None => note(); Some => note(); }\n    match (title by nullable) { None => note(); Some => note(); }\n    match (1 by nullable) { None => note(); Some => note(); }\n    match (m.id by nullable) { None => note(); Some => note(); }\n  }\n}\n";
                let wants = marks(&[
                    ("MATCH_REQ7", "token"),
                    ("MATCH_REQ7", "title"),
                    ("MATCH_REQ7", "m"),
                    ("MATCH_REQ7", "none"),
                    ("MATCH_REQ7", "rows"),
                    ("MATCH_REQ7", "title"),
                    ("MATCH_REQ7", "1"),
                    ("MATCH_REQ7", "m.id"),
                ]);
                assert_eq!(found(content), wants);
            },
        );
    t.case(
            "値の分類と、op の分類の対象が、分類の対象の型に当てはまらなければ MATCH_REQ6。位置は、対象。当てはまる対象（絞り込んだ型も）は、当たらない",
            || {
                let content = "namespace b {\n  state far: nullable<string>;\n}\nnamespace a {\n  model M { id: string; }\n  model N { id: string; }\n  exception Failed;\n  state rows: list<M>;\n  state token: nullable<string>;\n  state title: single<string>;\n  classify Kind of M { A; B; }\n  classify Empty of never { A; }\n  classify Session of token { In; Out; }\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  fn find(): M?;\n  classify Found of find { Hit: find as M; Miss: find as else; }\n  fn send(): throws Failed;\n  fn note();\n  fn other(): N?;\n  fn f(m: M, n: N, s: string, narrowed: M on Kind.A) {\n    val got = find();\n    val missed = other();\n    match (m by Kind) { A => note(); B => note(); }\n    match (narrowed by Kind) { A => note(); B => note(); }\n    match (got by Found) { Hit => note(); Miss => note(); }\n    match (m by Found) { Hit => note(); Miss => note(); }\n    match (n by Kind) { A => note(); B => note(); }\n    match (s by Kind) { A => note(); B => note(); }\n    match (got by Kind) { A => note(); B => note(); }\n    match (missed by Found) { Hit => note(); Miss => note(); }\n    match (s by Found) { Hit => note(); Miss => note(); }\n  }\n}\n";
                let wants = marks(&[
                    ("MATCH_REQ6", "n"),
                    ("MATCH_REQ6", "s"),
                    ("MATCH_REQ6", "got"),
                    ("MATCH_REQ6", "missed"),
                    ("MATCH_REQ6", "s"),
                ]);
                assert_eq!(found(content), wants);
            },
        );
    t.case(
            "対象の型が `never` の分類は、どの `match` でも MATCH_REQ7。位置は、分類の名前",
            || {
                let content = "namespace b {\n  state far: nullable<string>;\n}\nnamespace a {\n  model M { id: string; }\n  model N { id: string; }\n  exception Failed;\n  state rows: list<M>;\n  state token: nullable<string>;\n  state title: single<string>;\n  classify Kind of M { A; B; }\n  classify Empty of never { A; }\n  classify Session of token { In; Out; }\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  fn find(): M?;\n  classify Found of find { Hit: find as M; Miss: find as else; }\n  fn send(): throws Failed;\n  fn note();\n  fn f(m: M) {\n    match (m by Empty) { A => note(); }\n    match (by Empty) { A => note(); }\n  }\n}\n";
                let wants = marks(&[
                    ("MATCH_REQ7", "Empty"),
                    ("MATCH_REQ7", "Empty"),
                ]);
                assert_eq!(found(content), wants);
            },
        );
    t.case(
            "代わりの名前の分類と、型の決まらない対象は、診断にしない",
            || {
                let content = "namespace b {\n  state far: nullable<string>;\n}\nnamespace a {\n  model M { id: string; }\n  model N { id: string; }\n  exception Failed;\n  state rows: list<M>;\n  state token: nullable<string>;\n  state title: single<string>;\n  classify Kind of M { A; B; }\n  classify Empty of never { A; }\n  classify Session of token { In; Out; }\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  fn find(): M?;\n  classify Found of find { Hit: find as M; Miss: find as else; }\n  fn send(): throws Failed;\n  fn note();\n  fn f(m: M) {\n    match (m by Nope) { A => note(); }\n    match (gone by Kind) { A => note(); B => note(); }\n    match (gone by list) { Empty => note(); HasItems => note(); }\n  }\n}\n";
                let wants = marks(&[
                ]);
                assert_eq!(found(content), wants);
            },
        );
}

pub(super) fn analyzer_req101(t: &mut Suite) {
    let found = |content: &str| {
        let arms = marked(content).into_iter();
        arms.filter(|(code, _)| code == "MATCH_REQ2" || code == "MATCH_REQ8")
            .collect::<Vec<_>>()
    };
    t.case(
            "名前で並べたケースに、分類のケースでないものか、二度目のものがあれば MATCH_REQ2。`match` 一つに、一つで、位置は、分類の名前。`else` があっても、当たる",
            || {
                let content = "namespace a {\n  model M { id: string; }\n  exception Failed;\n  exception Other;\n  classify Kind of M { A; B; C; }\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  fn send(): throws Failed, Other;\n  fn note();\n  fn f(m: M) {\n    match (m by Kind) { A => note(); B, C => note(); }\n    match (m by Kind) { A, X => note(); B, C => note(); }\n    match (m by Kind) { A => note(); A, B => note(); C => note(); }\n    match (m by Kind) { A, X => note(); A => note(); else => note(); }\n  }\n}\n";
                let wants = marks(&[
                    ("MATCH_REQ2", "Kind"),
                    ("MATCH_REQ2", "Kind"),
                    ("MATCH_REQ2", "Kind"),
                ]);
                assert_eq!(found(content), wants);
            },
        );
    t.case(
            "`else` のアームがなく、並べていないケースがあれば MATCH_REQ2。`else` があれば、当たらない。アームのない `match`（読めない）も、当たらない",
            || {
                let content = "namespace a {\n  model M { id: string; }\n  exception Failed;\n  exception Other;\n  classify Kind of M { A; B; C; }\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  fn send(): throws Failed, Other;\n  fn note();\n  fn f(m: M) {\n    match (m by Kind) { A => note(); B => note(); }\n    match (m by Kind) { A => note(); else => note(); }\n    match (m by Kind) { }\n  }\n}\n";
                let wants = marks(&[
                    ("MATCH_REQ2", "Kind"),
                ]);
                assert_eq!(found(content), wants);
            },
        );
    t.case(
            "読めなかったアームを持つ `match` は、足りないケースでは、当たらない。分類にないケースでは、当たる",
            || {
                let content = "namespace a {\n  model M { id: string; }\n  exception Failed;\n  exception Other;\n  classify Kind of M { A; B; C; }\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  fn send(): throws Failed, Other;\n  fn note();\n  fn f(m: M) {\n    match (m by Kind) { A => note(); default => note(); }\n    match (m by Kind) { X => note(); default => note(); }\n  }\n}\n";
                let wants = marks(&[
                    ("MATCH_REQ2", "Kind"),
                ]);
                assert_eq!(found(content), wants);
            },
        );
    t.case(
            "標準の分類のケースは、`list` が `Empty`、`HasItems`、`nullable` が `None`、`Some`",
            || {
                let content = "namespace a {\n  model M { id: string; }\n  exception Failed;\n  exception Other;\n  classify Kind of M { A; B; C; }\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  fn send(): throws Failed, Other;\n  fn note();\n  fn f(ms: M[], o: M?) {\n    match (ms by list) { Empty => note(); HasItems => note(); }\n    match (o by nullable) { None => note(); Some => note(); }\n    match (ms by list) { Empty => note(); }\n    match (o by nullable) { None => note(); HasItems => note(); }\n  }\n}\n";
                let wants = marks(&[
                    ("MATCH_REQ2", "list"),
                    ("MATCH_REQ2", "nullable"),
                ]);
                assert_eq!(found(content), wants);
            },
        );
    t.case(
            "受けた例外を分ける `catch` と `match` も、同じに確かめる",
            || {
                let content = "namespace a {\n  model M { id: string; }\n  exception Failed;\n  exception Other;\n  classify Kind of M { A; B; C; }\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  fn send(): throws Failed, Other;\n  fn note();\n  fn f() {\n    try {\n      send();\n    } catch (e by Failure) {\n      Soft => note();\n    }\n    try {\n      send();\n    } catch (e) {\n      match (e by Failure) { Soft => note(); Rest => note(); else => note(); }\n    }\n  }\n}\n";
                let wants = marks(&[
                    ("MATCH_REQ2", "Failure"),
                    ("MATCH_REQ8", "else => note();"),
                ]);
                assert_eq!(found(content), wants);
            },
        );
    t.case(
            "受けるケースのない `else` のアームは MATCH_REQ8 で、位置は、そのアーム。分類にないケースや、二度目のケースは、並べたうちに数えない",
            || {
                let content = "namespace a {\n  model M { id: string; }\n  exception Failed;\n  exception Other;\n  classify Kind of M { A; B; C; }\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  fn send(): throws Failed, Other;\n  fn note();\n  fn f(m: M) {\n    match (m by Kind) { A => note(); B, C => note(); else => note(); }\n    match (m by Kind) { A, B => note(); X, A => note(); else => note(); }\n  }\n}\n";
                let wants = marks(&[
                    ("MATCH_REQ8", "else => note();"),
                    ("MATCH_REQ2", "Kind"),
                ]);
                assert_eq!(found(content), wants);
            },
        );
    t.case(
            "代わりの名前の分類の `match` は、当たらない",
            || {
                let content = "namespace a {\n  model M { id: string; }\n  exception Failed;\n  exception Other;\n  classify Kind of M { A; B; C; }\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  fn send(): throws Failed, Other;\n  fn note();\n  fn f(m: M) {\n    match (m by Nowhere) { A => note(); else => note(); }\n    match (m by Nowhere) { A => note(); A => note(); }\n  }\n}\n";
                let wants = marks(&[
                ]);
                assert_eq!(found(content), wants);
            },
        );
}

pub(super) fn analyzer_req102(t: &mut Suite) {
    const OTHER: &str = "namespace b {\n  export model Item { id: string; }\n  model Secret { id: string; }\n  export union Shape { Dot: { x: int; }; Named: Item; }\n  state items: list<Item>;\n  effect fn save(item: Item): effects items.post;\n  fn helper(item: Item): Item;\n  export fn keep(item: Item): Item {\n    save(item);\n    return helper(item);\n  }\n  state mark: single<boolean>;\n  bind mark to b.*;\n}\n";
    let other = |direct: bool| -> Vec<Other<'static>> {
        vec![("other", direct, &[("other/b.hozo", OTHER)])]
    };
    t.case(
            "direct のプロジェクトの、export の宣言は、名前で書ける: 診断も、読めないプロジェクトも、ない",
            || {
                let own = "namespace a {\n  fn f(item: b.Item): b.Item {\n    return b.keep(item);\n  }\n  model Box { shape: b.Shape; }\n}\n";
                let got = analyzed_across(&[(PATH, own)], &[], &other(true));
                assert_eq!(got.diagnostics, vec![]);
                assert_eq!(got.unreadable, Vec::<String>::new());
            },
        );
    t.case(
            "export でない宣言を指す名前は RES_REQ1: 宣言の木の名前も、配線の本体の、呼ぶ op の名前も。位置は、その名前",
            || {
                let own = "namespace a {\n  fn f(item: b.Item): b.Item {\n    return b.helper(item);\n  }\n  model Box { secret: b.Secret; item: b.Item; }\n}\n";
                let got = analyzed_across(&[(PATH, own)], &[], &other(true));
                assert_eq!(
                    spotted(PATH, own, &got.diagnostics),
                    marks(&[("RES_REQ1", "b.Secret"), ("RES_REQ1", "b.helper")])
                );
                assert_eq!(got.unreadable, Vec::<String>::new());
            },
        );
    t.case(
            "同じ名前空間に書いた、修飾しない名前でも、export でない宣言は RES_REQ1。export を書けない種類の宣言（状態、効果）も",
            || {
                let own = "namespace b {\n  model Box { secret: Secret; item: Item; }\n  read fn all(): Item[] reads items;\n  fn g(item: Item) {\n    save(item);\n    items.post(item);\n  }\n}\n";
                let got = analyzed_across(&[(PATH, own)], &[], &other(true));
                assert_eq!(
                    spotted(PATH, own, &got.diagnostics),
                    marks(&[
                        ("RES_REQ1", "Secret"),
                        ("RES_REQ1", "items"),
                        ("RES_REQ1", "save"),
                        ("RES_REQ1", "items.post"),
                    ])
                );
                let reader = op_named(&got.program, "b", "b.g");
                assert_eq!(reader.inferred.effects, vec![], "{reader:?}");
            },
        );
    t.case(
            "見えない宣言を指す名前は、RES_REQ1 だけ: 位置が受け付けない種類の宣言でも、その先を辿っても、ほかの診断にならない",
            || {
                let own = "namespace a {\n  model Box { wrong: b.helper; deep: b.Secret.x.y; }\n}\n";
                let got = analyzed_across(&[(PATH, own)], &[], &other(true));
                assert_eq!(
                    spotted(PATH, own, &got.diagnostics),
                    marks(&[("RES_REQ1", "b.helper"), ("RES_REQ1", "b.Secret.x.y")])
                );
            },
        );
    t.case(
            "デコレータの適用と、throws の節に書いた名前も、見えない宣言なら RES_REQ1",
            || {
                let marked: &[(&str, &str)] = &[(
                    "c/c.hozo",
                    "namespace c {\n  decorator fn hidden();\n  export decorator fn shown();\n  exception Quiet;\n  export exception Loud;\n}\n",
                )];
                let own = "namespace a {\n  @c.hidden\n  @c.shown\n  fn f(): throws c.Quiet, c.Loud;\n}\n";
                let got = analyzed_across(&[(PATH, own)], &[], &[("c", true, marked)]);
                assert_eq!(
                    spotted(PATH, own, &got.diagnostics),
                    marks(&[("RES_REQ1", "c.hidden"), ("RES_REQ1", "c.Quiet")])
                );
                assert_eq!(got.unreadable, Vec::<String>::new());
            },
        );
    t.case(
        "語彙のファイルに書いた名前も、見えない宣言を指せば RES_REQ1",
        || {
            const WORDS: &str = "hozo:plugin/v/v.hozo";
            let supplied = "namespace v {\n  model Word { item: b.Item; secret: b.Secret; }\n}\n";
            let got = analyzed_across(
                &[(PATH, "namespace a {}\n")],
                &[(WORDS, supplied)],
                &other(true),
            );
            assert_eq!(
                spotted(WORDS, supplied, &got.diagnostics),
                marks(&[("RES_REQ1", "b.Secret")])
            );
            assert_eq!(got.unreadable, Vec::<String>::new());
        },
    );
    t.case(
        "direct が偽のプロジェクトの宣言は、export でも RES_REQ1",
        || {
            let own = "namespace a {\n  model Box { item: b.Item; }\n}\n";
            let got = analyzed_across(&[(PATH, own)], &[], &other(false));
            assert_eq!(
                spotted(PATH, own, &got.diagnostics),
                marks(&[("RES_REQ1", "b.Item")])
            );
        },
    );
    t.case(
        "別のプロジェクトのファイルに書いた名前は、そのプロジェクトの、export でない宣言を指せる",
        || {
            let got = analyzed_across(&[(PATH, "namespace a {}\n")], &[], &other(true));
            assert_eq!(got.diagnostics, vec![]);
            assert_eq!(got.unreadable, Vec::<String>::new());
        },
    );
    t.case(
            "仕様の宣言が、別のプロジェクトの宣言と、同じスコープの、同じ名前なら RES_REQ6。export かによらない",
            || {
                let own = "namespace b {\n  model Item { id: string; }\n  model Secret { id: string; }\n  model Fresh { id: string; }\n}\nnamespace c {\n  model Item { id: string; }\n}\n";
                let got = analyzed_across(&[(PATH, own)], &[], &other(true));
                assert_eq!(
                    spotted(PATH, own, &got.diagnostics),
                    marks(&[("RES_REQ6", "Item"), ("RES_REQ6", "Secret")])
                );
                assert_eq!(got.unreadable, Vec::<String>::new());
            },
        );
    t.case(
        "仕様の宣言が、別のプロジェクトの宣言と、大文字と小文字と `_` だけが違う名前なら RES_REQ11",
        || {
            let own =
                "namespace b {\n  model item { id: string; }\n  model Sec_ret { id: string; }\n}\n";
            let got = analyzed_across(&[(PATH, own)], &[], &other(true));
            assert_eq!(
                spotted(PATH, own, &got.diagnostics),
                marks(&[("RES_REQ11", "item"), ("RES_REQ11", "Sec_ret")])
            );
            assert_eq!(got.unreadable, Vec::<String>::new());
        },
    );
    t.case(
            "別のプロジェクトの宣言の先を辿る名前も、宣言が見えるときだけ、書ける",
            || {
                let own = "namespace a {\n  model Box { m: c.M on c.K.A; }\n}\n";
                let cased: &[(&str, &str)] = &[(
                    "c/c.hozo",
                    "namespace c {\n  export model M { id: string; }\n  export classify K of M { A; B; }\n}\n",
                )];
                let got = analyzed_across(&[(PATH, own)], &[], &[("c", true, cased)]);
                assert_eq!(got.diagnostics, vec![]);
                let got = analyzed_across(&[(PATH, own)], &[], &[("c", false, cased)]);
                assert_eq!(
                    spotted(PATH, own, &got.diagnostics),
                    marks(&[("RES_REQ1", "c.M"), ("RES_REQ1", "c.K.A")])
                );
            },
        );
    t.case(
        "direct が偽のプロジェクトの op は、配線の本体から、呼べない: RES_REQ1",
        || {
            let own = "namespace a {\n  fn f(item: string) {\n    c.note(item);\n  }\n}\n";
            let noted: &[(&str, &str)] = &[(
                "c/c.hozo",
                "namespace c {\n  export fn note(item: string);\n}\n",
            )];
            let got = analyzed_across(&[(PATH, own)], &[], &[("c", true, noted)]);
            assert_eq!(got.diagnostics, vec![]);
            let got = analyzed_across(&[(PATH, own)], &[], &[("c", false, noted)]);
            assert_eq!(
                spotted(PATH, own, &got.diagnostics),
                marks(&[("RES_REQ1", "c.note")])
            );
        },
    );
    t.case(
            "別のプロジェクトの、核の型の名前の宣言、語彙の名前空間のブロック、似た名前の宣言（前のプロジェクトの宣言とも）は、そのプロジェクトを、読めないものにする",
            || {
                let core: &[(&str, &str)] = &[("p/p.hozo", "namespace p {\n  model string { id: int; }\n}\n")];
                let block: &[(&str, &str)] = &[("q/q.hozo", "namespace w {\n  model Mine { id: string; }\n}\n")];
                let alike: &[(&str, &str)] = &[("r/r.hozo", "namespace r {\n  model Item { id: string; }\n  model item { id: string; }\n}\n")];
                let fine: &[(&str, &str)] = &[("s/s.hozo", "namespace s {\n  model Item { id: string; }\n}\n")];
                let twin: &[(&str, &str)] = &[("t/t.hozo", "namespace s {\n  model it_em { id: string; }\n}\n")];
                let projects = [
                    ("p", true, core),
                    ("q", true, block),
                    ("r", true, alike),
                    ("s", true, fine),
                    ("t", true, twin),
                ];
                let vocabulary = [("hozo:plugin/w/w.hozo", "namespace w {\n  model Word { id: string; }\n}\n")];
                let got = analyzed_across(&[(PATH, "namespace a {}\n")], &vocabulary, &projects);
                assert_eq!(got.diagnostics, vec![]);
                assert_eq!(
                    got.unreadable,
                    vec!["p".to_string(), "q".to_string(), "r".to_string(), "t".to_string()]
                );
            },
        );
    t.case(
            "別のプロジェクトのファイルを指す診断は、返さず、そのプロジェクトを、読めないものにする。並びは、渡した順",
            || {
                let broken: &[(&str, &str)] = &[("z/z.hozo", "namespace z {\n  export model Z { id: Nowhere; }\n}\n")];
                let clean: &[(&str, &str)] = &[("m/m.hozo", "namespace m {\n  export model M { id: string; }\n}\n")];
                let unread: &[(&str, &str)] = &[("a/a.hozo", "namespace q {\n  export model {\n}\n")];
                let projects = [("z", true, broken), ("m", true, clean), ("a", false, unread)];
                let own = "namespace a {\n  model Box { m: m.M; }\n}\n";
                let got = analyzed_across(&[(PATH, own)], &[], &projects);
                assert_eq!(got.diagnostics, vec![]);
                assert_eq!(got.unreadable, vec!["z".to_string(), "a".to_string()]);
            },
        );
    t.case(
            "別のプロジェクトの宣言が、語彙か、前のプロジェクトの宣言と、同じ名前なら、そのプロジェクトは、読めない",
            || {
                let first: &[(&str, &str)] = &[("p/p.hozo", "namespace s {\n  model Same { id: string; }\n}\n")];
                let second: &[(&str, &str)] = &[("q/q.hozo", "namespace s {\n  model Same { id: string; }\n}\n")];
                let worded: &[(&str, &str)] = &[("r/r.hozo", "model Word { id: string; }\n")];
                let projects = [("p", true, first), ("q", true, second), ("r", true, worded)];
                let vocabulary = [("hozo:plugin/w/w.hozo", "model Word { id: string; }\n")];
                let got = analyzed_across(&[(PATH, "namespace a {}\n")], &vocabulary, &projects);
                assert_eq!(got.diagnostics, vec![]);
                assert_eq!(got.unreadable, vec!["q".to_string(), "r".to_string()]);
            },
        );
    t.case(
        "宣言の頭か、配線の本体が読めない、別のプロジェクトも、読めないものにする",
        || {
            let head: &[(&str, &str)] = &[("h/h.hozo", "namespace h {\n  scalar ;\n}\n")];
            let body: &[(&str, &str)] = &[(
                "w/w.hozo",
                "namespace w {\n  fn f() {\n    val = ;\n  }\n}\n",
            )];
            let fine: &[(&str, &str)] = &[("s/s.hozo", "namespace s {\n  fn f() {\n  }\n}\n")];
            let projects = [("h", true, head), ("s", true, fine), ("w", true, body)];
            let got = analyzed_across(&[(PATH, "namespace a {}\n")], &[], &projects);
            assert_eq!(got.diagnostics, vec![]);
            assert_eq!(got.unreadable, vec!["h".to_string(), "w".to_string()]);
        },
    );
    t.case(
        "読む側の誤りは、別のプロジェクトを、読めないものにしない",
        || {
            let own = "namespace a {\n  model Box { item: Nowhere; }\n}\n";
            let got = analyzed_across(&[(PATH, own)], &[], &other(true));
            assert_eq!(codes(&got.diagnostics), vec!["RES_REQ1"]);
            assert_eq!(got.unreadable, Vec::<String>::new());
        },
    );
    t.case(
            "IR の projects は、渡した並びで、namespaces は、空。別のプロジェクトの宣言は、export でないものも、IR に入り、project は、その添字。仕様と語彙の宣言は、持たない",
            || {
                let more: &[(&str, &str)] = &[(
                    "more/c.hozo",
                    "namespace c {\n  export model Extra { id: string; }\n  union Hidden { P: { x: int; }; Q: Extra; }\n}\n",
                )];
                let projects = [("more", false, more), ("other", true, &[("other/b.hozo", OTHER)][..])];
                let own = "namespace a {\n  model Box { item: b.Item; }\n}\nnamespace b {\n  model Mine { id: string; }\n}\n";
                let vocabulary = [("hozo:plugin/v/v.hozo", "namespace v {\n  model Word { id: string; }\n}\n")];
                let got = analyzed_across(&[(PATH, own)], &vocabulary, &projects);
                assert_eq!(got.diagnostics, vec![]);
                let listed: Vec<(&str, bool)> = got
                    .program
                    .projects
                    .iter()
                    .map(|project| (project.dir.as_str(), project.direct))
                    .collect();
                assert_eq!(listed, vec![("more", false), ("other", true)]);
                let configured = got.program.projects.iter();
                assert!(configured.clone().all(|project| project.namespaces.0.is_empty()));
                assert_eq!(decl_projects(&got.program, "a"), vec![("a.Box", None)]);
                assert_eq!(decl_projects(&got.program, "v"), vec![("v.Word", None)]);
                assert_eq!(
                    decl_projects(&got.program, "c"),
                    vec![
                        ("c.Extra", Some(0)),
                        ("c.Hidden", Some(0)),
                        ("c.Hidden.P", Some(0)),
                    ]
                );
                assert_eq!(
                    decl_projects(&got.program, "b"),
                    vec![
                        ("b.Mine", None),
                        ("b.Item", Some(1)),
                        ("b.Secret", Some(1)),
                        ("b.Shape", Some(1)),
                        ("b.Shape.Dot", Some(1)),
                        ("b.items", Some(1)),
                        ("b.save", Some(1)),
                        ("b.helper", Some(1)),
                        ("b.keep", Some(1)),
                        ("b.mark", Some(1)),
                    ]
                );
            },
        );
    t.case(
            "別のプロジェクトの op は、仕様の op と同じに、求めた署名と、配線の本体を持つ。bind は、IR に入れない",
            || {
                let own = "namespace a {\n  fn f(item: b.Item): b.Item {\n    return b.keep(item);\n  }\n}\n";
                let got = analyzed_across(&[(PATH, own)], &[], &other(true));
                let keep = op_named(&got.program, "b", "b.keep");
                assert!(keep.body.is_some(), "{keep:?}");
                assert!(keep.exported);
                let reader = op_named(&got.program, "a", "a.f");
                assert!(reader.body.is_some(), "{reader:?}");
                assert_eq!(reader.inferred.effects, keep.inferred.effects);
                assert!(!keep.inferred.effects.is_empty(), "{keep:?}");
                assert_eq!(got.program.binds, vec![]);
            },
        );
    t.case(
        "別のプロジェクトを渡さなければ、projects は、空で、どの宣言も、project を持たない",
        || {
            let own = "namespace a {\n  model Box { id: string; }\n}\n";
            let got = analyzed_across(&[(PATH, own)], &[], &[]);
            assert_eq!(got.program.projects.len(), 0);
            assert_eq!(decl_projects(&got.program, "a"), vec![("a.Box", None)]);
            assert_eq!(got.unreadable, Vec::<String>::new());
        },
    );
}

pub(super) fn analyzer_req103(t: &mut Suite) {
    const TYPES: &str = "namespace b {\n  export model M { id: string; }\n  export model N { id: string; }\n  export exception E(m: N);\n  export exception Gone;\n}\n";
    t.case(
            "型の宣言は、型が指す、別の名前空間の宣言を数える: 例外は、例外ペイロードの model も。並びと、ない値の型は、中を辿る。最初に出た順で、一度だけ。同じ名前空間の宣言は、数えない",
            || {
                let own = "namespace a {\n  model Own { id: string; }\n  model Box { n: b.N[]; own: Own; m: b.M?; again: b.N; text: string; }\n  model Table { [key: string]: b.M; }\n  union Either { Left: b.M; Right: Own; }\n  exception Failed(m: b.M, n: b.N);\n  exception Shaped(n: b.N): b.M {\n    return { id: \"x\" };\n  }\n  exception Local(id: string): Own {\n    return { id: id };\n  }\n  exception Twice(m: b.M): b.M {\n    return { id: \"x\" };\n  }\n  state items: list<b.N>;\n  read fn all(m: b.M): b.N[] reads items;\n  classify Sized of b.M { Small; Large; }\n}\n";
                let program = clean_ir(&format!("{own}{TYPES}"));
                let both = used(&[("b.N", "b"), ("b.M", "b")]);
                assert_eq!(uses_of(&program, "a.Box"), both);
                assert_eq!(uses_of(&program, "a.Table"), used(&[("b.M", "b")]));
                assert_eq!(uses_of(&program, "a.Either"), used(&[("b.M", "b")]));
                assert_eq!(uses_of(&program, "a.Failed"), used(&[("b.M", "b"), ("b.N", "b")]));
                assert_eq!(uses_of(&program, "a.Shaped"), used(&[("b.N", "b"), ("b.M", "b")]));
                assert_eq!(uses_of(&program, "a.Local"), used(&[]));
                assert_eq!(uses_of(&program, "a.Twice"), used(&[("b.M", "b")]));
                assert_eq!(uses_of(&program, "a.items"), used(&[("b.N", "b")]));
                assert_eq!(uses_of(&program, "a.all"), used(&[("b.M", "b"), ("b.N", "b")]));
                assert_eq!(uses_of(&program, "a.Sized"), used(&[("b.M", "b")]));
                assert_eq!(uses_of(&program, "a.Own"), used(&[]));
                assert_eq!(uses_of(&program, "b.E"), used(&[]));
            },
        );
    t.case(
            "指した宣言の中は、辿らない。子の名前空間も、別の名前空間。グローバルの名前空間の宣言の名前空間は、空",
            || {
                let own = "model Top { id: string; }\nnamespace a {\n  model Outer { inner: a.deep.Inner; top: Top; }\n}\nnamespace a.deep {\n  export model Inner { m: b.M; }\n}\n";
                let program = clean_ir(&format!("{own}{TYPES}"));
                assert_eq!(
                    uses_of(&program, "a.Outer"),
                    used(&[("a.deep.Inner", "a.deep"), ("Top", "")])
                );
                assert_eq!(uses_of(&program, "a.deep.Inner"), used(&[("b.M", "b")]));
            },
        );
    t.case(
            "scalar は、元の型。分類は、ケースの as の型も。effect は、引数の型と、投げる例外",
            || {
                let own = "namespace a {\n  scalar Id extends c.Code;\n  classify Which of c.Shape {\n    IsDot: c.Shape as b.M;\n    Rest: c.Shape as else;\n  }\n  state rows: list<b.N>;\n  effect fn add(n: b.N): throws b.Gone effects rows.post;\n}\nnamespace c {\n  export scalar Code extends string;\n  export union Shape { Dot: b.M; Line: b.N; }\n}\n";
                let program = clean_ir(&format!("{own}{TYPES}"));
                assert_eq!(uses_of(&program, "a.Id"), used(&[("c.Code", "c")]));
                assert_eq!(
                    uses_of(&program, "a.Which"),
                    used(&[("c.Shape", "c"), ("b.M", "b"), ("b.N", "b")])
                );
                assert_eq!(
                    uses_of(&program, "a.add"),
                    used(&[("b.N", "b"), ("b.Gone", "b")])
                );
            },
        );
    t.case(
            "op は、引数の型、戻り値の型、デコレータを合わせた後の例外。配線は、呼ぶ op の引数の型と戻り値の型、match に使う、述語で決まる分類も",
            || {
                let own = "namespace a {\n  fn leaf(m: b.M): b.N throws b.Gone;\n  fn f(x: string): string {\n    return match (x by c.Kind) {\n      A => c.g(x);\n      else => c.plain();\n    };\n  }\n  fn h(x: string) {\n    c.take(x);\n  }\n}\nnamespace c {\n  export classify Kind of string { A; Other; }\n  export fn g(x: string): string throws b.E;\n  export fn plain(): string;\n  export fn take(x: string, n: b.N?);\n}\n";
                let program = clean_ir(&format!("{own}{TYPES}"));
                assert_eq!(
                    uses_of(&program, "a.leaf"),
                    used(&[("b.M", "b"), ("b.N", "b"), ("b.Gone", "b")])
                );
                assert_eq!(uses_of(&program, "a.f"), used(&[("b.E", "b"), ("c.Kind", "c"), ("b.N", "b")]));
                assert_eq!(uses_of(&program, "a.h"), used(&[("b.N", "b")]));
            },
        );
    t.case(
            "配線は、最後に、指した型と例外の中の型を、その先まで辿って数える。同じ名前空間の型の中も。本体のない op は、辿らない",
            || {
                let own = "namespace a {\n  model Own { ms: d.In[]; }\n  model Two { table: d.Table; pick: d.Pick?; }\n  fn leaf(own: Own);\n  fn wired(own: Own) {\n    leaf(own);\n  }\n  fn both(two: Two) {\n    d.risky();\n  }\n}\nnamespace d {\n  export model In { m: b.M; more: In?; }\n  export model Table { [key: string]: b.N; }\n  export union Pick { Id: Code; Whole: b.M; }\n  export scalar Code extends Root;\n  export scalar Root extends string;\n  export model Shape { note: string; }\n  export exception Broken(note: string): Shape {\n    return { note: note };\n  }\n  export fn risky(): throws Broken;\n}\n";
                let program = clean_ir(&format!("{own}{TYPES}"));
                assert_eq!(uses_of(&program, "a.leaf"), used(&[]));
                assert_eq!(uses_of(&program, "a.wired"), used(&[("d.In", "d"), ("b.M", "b")]));
                assert_eq!(
                    uses_of(&program, "a.both"),
                    used(&[
                        ("d.Broken", "d"),
                        ("d.Table", "d"),
                        ("d.Pick", "d"),
                        ("d.Shape", "d"),
                        ("b.N", "b"),
                        ("d.Code", "d"),
                        ("b.M", "b"),
                        ("d.Root", "d"),
                    ])
                );
            },
        );
    t.case(
            "配線は、val の型、throw が名指す例外と、その引数の型、例外の分類で分ける match の、アームが受けるケースの例外も、数える",
            || {
                let own = "namespace a {\n  exception Local;\n  classify Kind of string { Bad; Fine; }\n  classify Failure of any exception {\n    Known: any exception as b.Gone;\n    Typed: any exception as b.E;\n    Mine: any exception as Local;\n    Other: any exception as else;\n  }\n  fn keep(x: string);\n  fn thrown(x: string) {\n    try {\n      match (x by Kind) {\n        Bad => throw c.Refused(x);\n        else => none;\n      };\n      c.risky(x);\n    } catch (e) {\n      match (e by Failure) {\n        Typed, Known => none;\n        else => none;\n      };\n    }\n    match (x by c.Size) {\n      Small => none;\n      else => none;\n    }\n  }\n  fn last(x: string) {\n    try {\n      c.risky(x);\n    } catch (e) {\n      throw c.Refused(x);\n    }\n  }\n  fn again(x: string) {\n    try {\n      c.risky(x);\n    } catch (e) {\n      throw e;\n    }\n  }\n  fn caught(x: string) {\n    try {\n      c.risky(x);\n    } catch (e) {\n      match (e by Failure) {\n        Typed => none;\n        Mine => none;\n        else => none;\n      };\n    }\n  }\n  fn typed(x: string) {\n    val m: b.M = { id: x };\n    keep(m.id);\n  }\n}\nnamespace c {\n  export classify Size of string { Small; Large; }\n  export exception Refused(id: string, m: b.M?);\n  export fn risky(x: string, n: b.N?): throws b.Gone;\n}\n";
                let program = clean_ir(&format!("{own}{TYPES}"));
                let found = |op: &str| uses_of(&program, op);
                // 本体の文から（throw、呼ぶ op）、その後に、match から（一つのアームの中は、分類の宣言の順）
                assert_eq!(
                    found("a.thrown"),
                    used(&[("c.Refused", "c"), ("b.M", "b"), ("b.N", "b"), ("b.Gone", "b"), ("b.E", "b"), ("c.Size", "c")])
                );
                assert_eq!(found("a.last"), used(&[("c.Refused", "c"), ("b.N", "b"), ("b.M", "b")]));
                // 受けた例外の投げ直しは、例外を名指さない
                assert_eq!(found("a.again"), used(&[("b.Gone", "b"), ("b.N", "b")]));
                // アームを書いた順。else のアームは、残りのケースを受ける
                assert_eq!(found("a.caught"), used(&[("b.N", "b"), ("b.E", "b"), ("b.Gone", "b")]));
                assert_eq!(found("a.typed"), used(&[("b.M", "b")]));
            },
        );
    t.case(
            "for、try、catch の中の呼び出しと、値を返す match のブロックのアームの中の match も、数える",
            || {
                let own = "namespace a {\n  fn f(xs: string[], x: string): string {\n    for (val each of xs) {\n      c.take(each);\n    }\n    try {\n      c.risky();\n    } catch (e) {\n      c.log(x);\n    }\n    return match (x by c.Kind) {\n      A => {\n        val y = match (x by c.Size) {\n          Small => c.small();\n          else => x;\n        };\n        return y;\n      };\n      else => x;\n    };\n  }\n}\nnamespace c {\n  export classify Kind of string { A; Other; }\n  export classify Size of string { Small; Large; }\n  export fn take(x: string): b.M?;\n  export fn risky(): throws b.Gone;\n  export fn log(x: string, n: b.N?);\n  export fn small(): string;\n}\n";
                let program = clean_ir(&format!("{own}{TYPES}"));
                assert_eq!(
                    uses_of(&program, "a.f"),
                    used(&[("b.M", "b"), ("b.N", "b"), ("c.Kind", "c"), ("c.Size", "c")])
                );
            },
        );
    t.case(
            "数えないもの: デコレータの適用と、その引数。別の名前空間の op そのもの。型で決まる分類。宣言のない名前",
            || {
                let own = "namespace a {\n  @c.mark(b.Gone)\n  fn f() {\n    c.g();\n  }\n  fn h(x: string?): string {\n    return match (x by c.Present) {\n      Some => keep(x);\n      else => keep(\"none\");\n    };\n  }\n  fn keep(x: string): string;\n  model Lost { m: b.Nothing; }\n}\nnamespace c {\n  decorator fn mark(e: any exception);\n  export fn g();\n  export classify Present of string? {\n    Some: string? as string;\n    Other: string? as else;\n  }\n}\n";
                let program = ir(&format!("{own}{TYPES}"));
                assert_eq!(uses_of(&program, "a.f"), used(&[]));
                assert_eq!(uses_of(&program, "a.h"), used(&[]));
                assert_eq!(uses_of(&program, "a.Lost"), used(&[]));
            },
        );
    t.case(
            "絞り込み型の、述語で決まる分類は、effect の引数の型と、葉の op の戻り値の型にあれば、数える。状態を対象にする分類と、配線の op の戻り値の型は、数えない",
            || {
                let own = "namespace a {\n  model Order { id: string; }\n  state orders: list<Order>;\n  effect fn keep(order: Order on c.Paid.Yes): effects orders.post;\n  fn pick(id: string): Order on c.Paid.Yes;\n  fn wired(id: string): Order on c.Paid.Yes {\n    return pick(id);\n  }\n  fn plain(order: Order on c.Paid.Yes);\n}\nnamespace c {\n  export classify Paid of a.Order { Yes; No; }\n}\n";
                let program = clean_ir(own);
                assert_eq!(uses_of(&program, "a.keep"), used(&[("c.Paid", "c")]));
                assert_eq!(uses_of(&program, "a.pick"), used(&[("c.Paid", "c")]));
                assert_eq!(uses_of(&program, "a.wired"), used(&[]));
                assert_eq!(uses_of(&program, "a.plain"), used(&[]));
            },
        );
    t.case(
            "match のアームが、じかに呼ぶ op、ブロックのアームの中の文と、返す式、try の本体、disjoint のアームの、呼ぶ op の型も、数える",
            || {
                let own = "namespace a {\n  fn direct(x: string): string {\n    return match (x by Kind) {\n      A => c.one(x);\n      else => x;\n    };\n  }\n  fn block(x: string) {\n    match (x by Kind) {\n      A => { c.two(x); c.three(x); };\n      else => none;\n    }\n  }\n  fn tried(x: string) {\n    try {\n      c.two(x);\n    } catch (e) {\n      keep(x);\n    }\n  }\n  fn apart(x: string) {\n    disjoint {\n      c.two(x);\n      {\n        c.three(x);\n      }\n    }\n  }\n  fn valued(x: string): string {\n    val y = match (x by Kind) {\n      A => { keep(x); return c.one(x); };\n      else => x;\n    };\n    return y;\n  }\n  fn keep(x: string);\n  classify Kind of string { A; Other; }\n}\nnamespace c {\n  export fn one(x: string, m: b.M?): string;\n  export fn two(x: string, n: b.N?): throws b.Gone;\n  export fn three(x: string, e: c.Extra?);\n  export model Extra { id: string; }\n}\n";
                let program = clean_ir(&format!("{own}{TYPES}"));
                assert_eq!(uses_of(&program, "a.direct"), used(&[("b.M", "b")]));
                assert_eq!(
                    uses_of(&program, "a.block"),
                    used(&[("b.Gone", "b"), ("b.N", "b"), ("c.Extra", "c")])
                );
                assert_eq!(uses_of(&program, "a.tried"), used(&[("b.N", "b")]));
                assert_eq!(uses_of(&program, "a.valued"), used(&[("b.M", "b")]));
                assert_eq!(
                    uses_of(&program, "a.apart"),
                    used(&[("b.Gone", "b"), ("b.N", "b"), ("c.Extra", "c")])
                );
            },
        );
    t.case(
            "絞り込み型は、中の型も数える。状態を対象にする分類は、絞り込み型にあっても、数えない",
            || {
                let own = "namespace a {\n  classify Paid of c.Order { Yes; No; }\n  fn pick(id: string): c.Order on Paid.Yes;\n  fn held(id: string): c.Order on c.Checkout.Ordered;\n}\nnamespace c {\n  export model Order { id: string; }\n  state orders: list<Order>;\n  export classify Checkout of orders { Shopping; Ordered; }\n}\n";
                let program = ir(own);
                assert_eq!(uses_of(&program, "a.pick"), used(&[("c.Order", "c")]));
                assert_eq!(uses_of(&program, "a.held"), used(&[("c.Order", "c")]));
            },
        );
    t.case(
            "match に使う分類も、状態を対象にするものは、数えない",
            || {
                let own = "namespace a {\n  fn g();\n  fn f() {\n    match (by c.Phase) { Idle => g(); Busy => none; };\n  }\n}\nnamespace c {\n  state s: list<string>;\n  classify Phase of s { Idle; Busy; }\n}\n";
                assert_eq!(uses_of(&ir(own), "a.f"), used(&[]));
            },
        );
    t.case(
            "並び: 引数、戻り値、例外、本体の文から数える分、match から数える分の順。呼ぶ op は、本体に書いた順で、ブロックのアームは、中の文の順。同じ宣言は、一度だけ",
            || {
                let own = "namespace a {\n  fn f(n: b.N, x: string): string {\n    val kept = c.keep(x);\n    val all;\n    all = c.wide(kept);\n    match (x by c.Kind) {\n      A => { c.two(x); };\n      else => c.one(x);\n    }\n    return x;\n  }\n  fn gather(xs: string[]): string[] {\n    val out;\n    for (val each of xs) {\n      out collect c.wide(each);\n    }\n    return out;\n  }\n}\nnamespace c {\n  export classify Kind of string { A; Other; }\n  export model Extra { id: string; }\n  export model Wide { id: string; }\n  export fn keep(x: string, e: Extra?): string;\n  export fn one(x: string, m: b.M?);\n  export fn two(x: string, n: b.N?, m: b.M?): throws b.Gone;\n  export fn wide(x: string, w: Wide?): string;\n}\n";
                let program = clean_ir(&format!("{own}{TYPES}"));
                assert_eq!(
                    uses_of(&program, "a.f"),
                    used(&[("b.N", "b"), ("b.Gone", "b"), ("c.Extra", "c"), ("c.Wide", "c"), ("b.M", "b"), ("c.Kind", "c")])
                );
                assert_eq!(uses_of(&program, "a.gather"), used(&[("c.Wide", "c")]));
            },
        );
    t.case(
            "文の match、for、try、catch、disjoint の中の match の分類も、数える",
            || {
                let own = "namespace a {\n  fn f(xs: string[], x: string) {\n    match (x by c.K1) {\n      A => keep(x);\n      else => none;\n    }\n    for (val each of xs) {\n      match (each by c.K2) {\n        A => keep(each);\n        else => none;\n      }\n    }\n    try {\n      match (x by c.K3) {\n        A => risky(x);\n        else => none;\n      }\n    } catch (e) {\n      match (x by c.K4) {\n        A => keep(x);\n        else => none;\n      }\n    }\n    disjoint {\n      keep(x);\n      {\n        match (x by c.K5) {\n          A => other(x);\n          else => none;\n        }\n      }\n    }\n  }\n  fn keep(x: string);\n  fn other(x: string);\n  fn risky(x: string): throws b.Gone;\n}\nnamespace c {\n  export classify K1 of string { A; Other; }\n  export classify K2 of string { A; Other; }\n  export classify K3 of string { A; Other; }\n  export classify K4 of string { A; Other; }\n  export classify K5 of string { A; Other; }\n}\n";
                let program = clean_ir(&format!("{own}{TYPES}"));
                assert_eq!(
                    uses_of(&program, "a.f"),
                    used(&[("c.K1", "c"), ("c.K2", "c"), ("c.K3", "c"), ("c.K4", "c"), ("c.K5", "c")])
                );
            },
        );
    t.case(
            "インデックスのキーの型、op を対象にする分類の、ケースの as の型も、数える。配線が呼ぶ、別の名前空間の read と effect の型と、絞り込み型の、型で決まる分類は、数えない",
            || {
                let own = "namespace a {\n  model Table { [key: c.Key]: string; }\n  fn find(id: string): c.Whole?;\n  classify Hit of find { Found: find as c.Whole; Missing: find as else; }\n  fn wired(x: string) {\n    c.all(x);\n    c.add(x);\n  }\n  fn typed(id: string): string? on c.Present.Some;\n}\nnamespace c {\n  export scalar Key extends string;\n  export model Whole { id: string; }\n  state rows: list<b.N>;\n  read fn all(x: string, m: b.M?): b.N[] reads rows;\n  effect fn add(x: string, n: b.N?): effects rows.post;\n  export classify Present of string? {\n    Some: string? as string;\n    Other: string? as else;\n  }\n}\n";
                let program = clean_ir(&format!("{own}{TYPES}"));
                assert_eq!(uses_of(&program, "a.Table"), used(&[("c.Key", "c")]));
                assert_eq!(uses_of(&program, "a.Hit"), used(&[("c.Whole", "c")]));
                assert_eq!(uses_of(&program, "a.wired"), used(&[]));
                assert_eq!(uses_of(&program, "a.typed"), used(&[]));
            },
        );
    t.case(
            "別のプロジェクトの宣言は、名前空間が同じでも数え、Program.projects の添字を持つ。別のプロジェクトの宣言の uses は、空",
            || {
                const OTHER: &str = "namespace a {\n  export model Shared { item: b.Item; }\n}\nnamespace b {\n  export model Item { id: string; }\n}\n";
                let own = "namespace a {\n  model Box { shared: Shared; item: b.Item; }\n}\n";
                let others: Vec<Other<'static>> = vec![("other", true, &[("other/x.hozo", OTHER)])];
                let got = analyzed_across(&[(PATH, own)], &[], &others);
                assert_eq!(got.diagnostics, vec![]);
                assert_eq!(
                    uses_of(&got.program, "a.Box"),
                    vec![
                        ("a.Shared".to_string(), "a".to_string(), Some(0)),
                        ("b.Item".to_string(), "b".to_string(), Some(0)),
                    ]
                );
                assert_eq!(uses_of(&got.program, "a.Shared"), used(&[]));
            },
        );
}

pub(super) fn analyzer_req104(t: &mut Suite) {
    t.case(
            "絞り込んだ型から、自分に戻る宣言: フィールド、インデックスの値、アームの型。`?` と `[]` を通っても、同じ。位置は、宣言の名前",
            || {
                assert_diagnostics(
                    "classify K of A { X; Y; }\nmodel A { a: nullable<A on K.X>; b: list<A on K.X>; }\nclassify L of I { X; Y; }\nmodel I { [name: string]: I on L.X; }\nclassify N of U { X; Y; }\nunion U { One: U on N.X; Two: string; }\n",
                    &[
                        spans(NARROWED_CYCLE, 2, 7, 1),
                        spans(NARROWED_CYCLE, 4, 7, 1),
                        spans(NARROWED_CYCLE, 6, 7, 1),
                    ],
                );
            },
        );
    t.case(
            "いくつの宣言を経て戻っても、診断は、絞り込んだ型を持つ宣言に出る。輪に入らない宣言と、絞り込んだ型のない輪は、診断にしない",
            || {
                assert_diagnostics(
                    "classify K of A { X; Y; }\nmodel A { b: B?; }\nmodel B { c: C[]; }\nmodel C { a: A on K.X; }\nmodel Out { a: A on K.X; next: Out?; }\nmodel Self2 { me: Self2?; out: Out; }\n",
                    &[spans(NARROWED_CYCLE, 4, 7, 1)],
                );
            },
        );
    t.case(
            "その場で書いた model は、それを書いた union に出る。union のアームからも戻っても、一つ",
            || {
                assert_diagnostics(
                    "classify K of U { X; Y; }\nunion U { One: { back: U on K.X; }; Two: U on K.Y; Three: string; }\n",
                    &[spans(NARROWED_CYCLE, 2, 7, 1)],
                );
            },
        );
    t.case(
            "受け継いだフィールドから戻る model にも出る。代わりを含む型は、どの宣言も指さない",
            || {
                let got = parse_with(
                    &[(PATH, "classify K of D { X; Y; }\nmodel B { next: nullable<D on K.X>; }\nmodel D extends B { }\nmodel Gone { me: nullable<Gone on Nope.X>; }\n")],
                    &[],
                );
                let found: Vec<i64> = got
                    .iter()
                    .filter(|d| d.code == NARROWED_CYCLE)
                    .map(|d| d.range.as_ref().expect("a range").start.line)
                    .collect();
                assert_eq!(found, [3]);
            },
        );
    t.case(
            "語彙のファイルの宣言も見る。並びは、宣言の順で、`TYPE_REQ18` の後ろ。重さは error",
            || {
                let got = parse_with(
                    &[(PATH, "namespace a {\n  classify K of A { X; Y; }\n  model A { a: nullable<A on K.X>; }\n}\nclassify L of T { X; Y; }\nmodel T { t: T on L.X; }\n")],
                    &[(HTTP, "namespace http { classify K of V { X; Y; } model V { v: nullable<V on K.X>; } }\n")],
                );
                let found: Vec<(&str, Option<&str>, i64)> = got
                    .iter()
                    .map(|d| (d.code.as_str(), d.file.as_deref(), d.range.as_ref().expect("a range").start.line))
                    .collect();
                assert_eq!(
                    found,
                    [
                        (FINITE, Some(PATH), 6),
                        (NARROWED_CYCLE, Some(PATH), 6),
                        (NARROWED_CYCLE, Some(PATH), 3),
                        (NARROWED_CYCLE, Some(HTTP), 1),
                    ]
                );
                assert!(got.iter().all(|d| d.severity == Severity::Error && !d.message.is_empty()));
            },
        );
}
