//! `Requirement.ANALYZER_REQ81` のケース。

use super::*;

pub(super) fn analyzer_req81(t: &mut Suite) {
    t.case(
            "値を入れる文と、集める文の、左の名前が、見えている名前でなければ RES_REQ1（位置は、その名前）。見えている名前（引数、`val`、`for` の変数）は、診断にしない",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  fn leaf(): string;\n  fn f(p: string, xs: string[]) {\n    val seen: string;\n    val all: string[];\n    gone = leaf();\n    seen = leaf();\n    p = leaf();\n    for (val each of xs) {\n      lost collect each;\n      all collect each;\n      each = leaf();\n    }\n  }\n}\n", "RES_REQ1"),
                    marks(&[("RES_REQ1", "gone"), ("RES_REQ1", "lost")])
                );
            },
        );
    t.case(
            "値の位置の名前: 宣言の部分を持たない名前は RES_REQ1（名前の全体）。別の名前空間の state は RES_REQ5、ambient の値は RES_REQ10（宣言の部分）。辿れない要素は RES_REQ3。リテラルの型でないアームは RES_REQ9。ほかは RES_REQ4（名前の全体）。同じ名前空間の state と ambient、リテラルの型のアーム、見えている名前は、診断にしない。レコードの、名前だけの項目も見る。診断は、その名前を中に持つ値の診断の前",
            || {
                assert_eq!(marked("state shared: list<string>;\nnamespace b {\n  ambient label: string;\n  state far: list<string>;\n  model FarM { id: string; }\n}\nnamespace a {\n  model M { id: string; }\n  union Pet { D: M; Count: 1; }\n  exception E;\n  state s: list<string>;\n  ambient here: string;\n  classify K of M { A; B; }\n  fn take(x: unknown): void;\n  read fn rd(): string? reads s;\n  fn run(m: M, o: M?): void {\n    take(nope);\n    take(nope.x);\n    take(b.nope);\n    take(b);\n    take(M);\n    take(b.FarM);\n    take(take);\n    take(rd);\n    take(E);\n    take(K);\n    take(Pet);\n    take(K.A);\n    take(K.Zed);\n    take(K.A.x);\n    take(M.id);\n    take(E.x.y);\n    take(Pet.D);\n    take(Pet.Count);\n    take(Pet.Zed);\n    take(Pet.Count.x);\n    take(b.label);\n    take(b.far);\n    take(b.far.zz);\n    take(shared);\n    take(here);\n    take(s);\n    take(a.s);\n    take({ nope });\n    take(o ?? nope);\n    take(m);\n  }\n}\n"), marks(&[("RES_REQ1", "nope"), ("RES_REQ1", "nope.x"), ("RES_REQ1", "b.nope"), ("RES_REQ1", "b"), ("RES_REQ4", "M"), ("RES_REQ4", "b.FarM"), ("RES_REQ4", "take"), ("RES_REQ4", "rd"), ("RES_REQ4", "E"), ("RES_REQ4", "K"), ("RES_REQ4", "Pet"), ("RES_REQ4", "K.A"), ("RES_REQ3", "Zed"), ("RES_REQ3", "x"), ("RES_REQ3", "id"), ("RES_REQ3", "x"), ("RES_REQ9", "Pet.D"), ("RES_REQ3", "Zed"), ("RES_REQ3", "x"), ("RES_REQ10", "b.label"), ("RES_REQ5", "b.far"), ("RES_REQ5", "b.far"), ("RES_REQ3", "zz"), ("RES_REQ5", "shared"), ("RES_REQ1", "nope"), ("TYPE_REQ4", "{ nope }"), ("RES_REQ1", "nope")]));
            },
        );
    t.case(
            "呼び出しの名前: 見えている名前で始まるものは、辿れない要素が RES_REQ3、辿れた値が RES_REQ4（型を持たないか、代わりを含む型は、診断にしない）。宣言の部分を持たない名前は RES_REQ1。辿れない要素は RES_REQ3。`implicit` の op、read、効果と、呼べない宣言は RES_REQ4。別の名前空間の state の操作は RES_REQ5。op、read、効果、同じ名前空間の state の操作は、診断にしない",
            || {
                assert_eq!(marked("namespace b {\n  export fn pub(): string;\n  state far: list<string>;\n}\nnamespace a {\n  model M { id: string; n: N; bad: Nope; }\n  model N { v: int; }\n  union Pet { D: M; Count: 1; }\n  exception E;\n  state s: list<string>;\n  classify K of M { A; B; }\n  fn take(x: unknown): void;\n  implicit fn note(text: string);\n  implicit read fn pick(): M[];\n  implicit effect fn put(row: M);\n  read fn rd(): string? reads s;\n  effect fn ef(x: string): effects s.post;\n  fn run(m: M, x: Nope, rows: M[]): void {\n    nope(m);\n    b.nope();\n    m(m);\n    m.id(m);\n    m.zz(m);\n    m.n.zz(m);\n    rows.post(m);\n    x(m);\n    x.y(m);\n    m.bad.zz(m);\n    M(m);\n    s(m);\n    E(m);\n    K(m);\n    K.A();\n    Pet.D();\n    Pet.Count();\n    take.x(m);\n    b.pub.x();\n    s.zap(\"x\");\n    s.post.x(\"a\");\n    note(\"t\");\n    put(m);\n    pick();\n    b.far.post(\"x\");\n    take(m);\n    b.pub();\n    rd();\n    ef(\"x\");\n    s.post(\"x\");\n    a.s.delete();\n  }\n}\n"), marks(&[("RES_REQ1", "Nope"), ("RES_REQ1", "Nope"), ("RES_REQ1", "nope"), ("RES_REQ1", "b.nope"), ("RES_REQ4", "m"), ("RES_REQ4", "m.id"), ("RES_REQ3", "zz"), ("RES_REQ3", "zz"), ("RES_REQ3", "post"), ("RES_REQ4", "M"), ("RES_REQ4", "s"), ("RES_REQ4", "E"), ("RES_REQ4", "K"), ("RES_REQ4", "K.A"), ("RES_REQ4", "Pet.D"), ("RES_REQ4", "Pet.Count"), ("RES_REQ3", "x"), ("RES_REQ3", "x"), ("RES_REQ3", "zap"), ("RES_REQ3", "x"), ("RES_REQ4", "note"), ("RES_REQ4", "put"), ("RES_REQ4", "pick"), ("RES_REQ5", "b.far.post")]));
            },
        );
    t.case(
            "`throw` の名前と、`by` の後ろの名前: 宣言を指さなければ RES_REQ1（`catch` の名前でない、見えている名前も）。例外でない宣言の `throw` と、classify でない宣言の `by` は RES_REQ4。別の名前空間の状態の分類は RES_REQ5。`catch` の名前の `throw`、`list`、`nullable`、別の名前空間の値の分類は、診断にしない",
            || {
                assert_eq!(marked("namespace b {\n  exception FarE;\n  state far: list<string>;\n  classify FarS of far { Idle; Busy; }\n  model FarM { id: string; }\n  classify FarK of FarM { A; B; }\n}\nnamespace a {\n  model M { id: string; }\n  exception E;\n  union Names { E; }\n  state s: list<string>;\n  classify K of M { A; B; }\n  classify S of s { Idle; Busy; }\n  classify Why of any exception { L: any exception as E; Rest: any exception as else; }\n  fn take(x: unknown): void;\n  fn run(m: M, o: M?, f: b.FarM): void {\n    match (m by K) { A => throw Nope; B => throw M; };\n    match (m by K) { A => throw b.FarE; B => throw Names; };\n    match (m by K) { A => throw m; B => throw E; };\n    match (by b.FarS) { Idle => none; Busy => none; };\n    match (by S) { Idle => none; Busy => none; };\n    match (f by b.FarK) { A => none; B => none; };\n    match (m by Nope) { A => none; };\n    match (m by b.Nope) { A => none; };\n    match (m by M) { A => none; };\n    match (o by nullable) { Some => none; None => none; };\n    try { take(m); } catch (ex by Nope) { A => none; }\n    try { take(m); } catch (ex by E) { A => none; }\n    try { take(m); } catch (ex by Why) { L => throw ex; Rest => none; }\n    try { take(m); } catch (ex) { throw ex; }\n  }\n}\n"), marks(&[("RES_REQ1", "Nope"), ("RES_REQ4", "M"), ("RES_REQ4", "Names"), ("RES_REQ1", "m"), ("RES_REQ5", "b.FarS"), ("RES_REQ1", "Nope"), ("RES_REQ1", "b.Nope"), ("RES_REQ4", "M"), ("RES_REQ1", "Nope"), ("RES_REQ4", "E")]));
            },
        );
    t.case(
            "`decorator fn` の、包む相手を受ける引数の名前で始まる名前は、値の位置でも、呼び出しの名前でも、この表の診断にしない（値の位置の名前は、ANALYZER_REQ91 の DEC_REQ15）。ほかの名前は、`decorator fn` の本体でも、診断にする",
            || {
                assert_eq!(
                    marked("namespace a {\n  fn note(label: unknown): void;\n  decorator fn wrap(next: fn) {\n    note(next);\n    note(next.label);\n    next.run();\n    note(nope);\n    gone();\n    next();\n  }\n}\n"),
                    marks(&[("DEC_REQ15", "next"), ("DEC_REQ15", "next"), ("RES_REQ1", "nope"), ("RES_REQ1", "gone")])
                );
            },
        );
    t.case(
        "語彙のファイルの本体の名前も、診断にする",
        || {
            assert_with(
                &[],
                &[(
                    HTTP,
                    "namespace http {\n  fn run(): void {\n    gone();\n  }\n}\n",
                )],
                &[in_file(spans(MISSING, 3, 5, 4), HTTP)],
            );
        },
    );
    t.case(
            "`by` の後ろの `list` と `nullable` は、宣言がなくても、診断にしない",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  fn run(ms: M[], o: M?): void {\n    match (ms by list) {\n      Empty => none;\n      else => none;\n    };\n    match (o by nullable) {\n      Some => none;\n      else => none;\n    };\n  }\n}\n"),
                    marks(&[])
                );
            },
        );
    t.case(
            "`throw` の名前と、`by` の後ろの名前も、名前空間の名前でも、宣言の名前でもある所を通れば、診断にしない",
            || {
                assert_eq!(
                    marked("namespace b {\n  export model pub { id: string; }\n}\nnamespace b.pub {\n  export exception Lost;\n  export classify K of string { A; B; }\n}\nnamespace a {\n  fn run(s: string): void {\n    match (s by b.pub.K) {\n      A => throw b.pub.Lost;\n      else => none;\n    };\n  }\n}\n"),
                    marks(&[])
                );
            },
        );
    t.case(
            "修飾した名前の、最初の要素は、名前空間の名前として読む: 同じ名前の model の先を辿る RES_REQ3 に、ならない",
            || {
                assert_eq!(
                    marked("namespace c {\n  export fn go(): string;\n}\nnamespace a {\n  model c { id: string; }\n  fn take(x: unknown): void;\n  fn run(): void {\n    c.go();\n    take(c.go);\n  }\n}\n"),
                    marks(&[("RES_REQ4", "c.go")])
                );
            },
        );
    t.case(
            "先頭の要素が、名前空間の名前でも、宣言の名前でもある名前は、名前空間の名前から読む。名前空間の名前でも、宣言の名前でもある所を通る名前は、診断にしない",
            || {
                assert_eq!(
                    marked("namespace b {\n  export fn pub(): string;\n}\nnamespace b.pub {\n  fn deep(): string;\n}\nnamespace a {\n  model b { id: string; }\n  fn take(x: unknown): void;\n  fn run(): void {\n    b.pub();\n    b.pub.deep();\n    take(b.pub.deep);\n  }\n}\n"),
                    marks(&[])
                );
            },
        );
    t.case(
            "頭に誤りのある宣言を指す名前は、診断にしない",
            || {
                let found = marked("namespace a {\n  model M { id: string; }\n  classify Broken M { A; }\n  fn Odd(: void;\n  fn take(x: unknown): void;\n  fn run(m: M): void {\n    take(Odd);\n    Odd(m);\n    match (m by Broken) { A => none; };\n  }\n}\n");
                assert!(found.iter().all(|(code, _)| !code.starts_with("RES_")), "{found:?}");
            },
        );
}
