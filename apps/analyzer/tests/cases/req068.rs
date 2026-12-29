//! `Requirement.ANALYZER_REQ68` のケース。

use super::*;

pub(super) fn analyzer_req68(t: &mut Suite) {
    const DECLS: &str = "  model M { id: string; }\n  model N { id: string; n: int; }\n  model Box { s: Shape; }\n  scalar Id extends string;\n  union Shape { One: M; Two: N; }\n  classify K of M { A; B; C; }\n  exception Gone;\n  fn nothing(m: M): void;\n  fn same(m: M): M;\n  fn maybe(m: M): M?;\n  fn box(): Box;\n  fn pick(s: Shape): Shape;\n  fn bad(): Nope;\n  state rows: list<M>;\n  read fn first(): M? reads rows;\n  fn fail(): never throws Gone;";
    const PARAMS: &str = "m: M, n: N, mo: M?, k: M on K.B, id: Id, ms: M[], s: Shape, x: Nope";
    // `val` に入れた、値の `match` の、式の型。
    let vals = |body: &str| -> Vec<String> {
        let mut found = typed_run(DECLS, PARAMS, body);
        found.retain(|said| said.starts_with("val "));
        found
    };
    t.case(
            "リテラルかレコードの本体か、そろえた型に当てはまらない並びの本体があれば、型を持つ本体からそろえた型の絞り込みを、外す（並びの中も。省略できる型の中は、外さない）。なければ、絞り込んだまま",
            || {
                assert_eq!({ let mut found = typed_run(DECLS, "m: M, k: M on K.B, ks: list<M on K.B>, ko: nullable<M on K.B>", "    val a = match (m by K) { A => k; else => { id: \"x\" }; };\n    val b = match (m by K) { A => k; else => k; };\n    val c = match (m by K) { A => ks; else => { id: \"x\" }; };\n    val d = match (m by K) { A => ko; else => { id: \"x\" }; };\n    val e = match (m by K) { A => k; else => \"x\"; };\n    val f = match (m by K) { A => k; B => none; C => { id: \"x\" }; };\n    val g = match (m by K) { A => ks; else => []; };\n    val h = match (m by K) { A => ks; else => [{ id: \"x\" }]; };"); found.retain(|said| said.starts_with("val ")); found }, ["val a: a.M", "val b: (a.M on a.K[B])", "val c: a.M[]", "val d: (a.M on a.K[B])?", "val e: a.M", "val f: a.M?", "val g: (a.M on a.K[B])[]", "val h: a.M[]"]);
            },
        );
    t.case(
            "型を持つ本体がなければ、リテラルの核の型が、どれも等しいときだけ。レコードだけなら、持たない",
            || {
                assert_eq!(vals("    val a = match (m by K) { A => 1; else => \"x\"; };\n    val b = match (m by K) { A => 1; B => { id: \"x\" }; C => 2; };\n    val c = match (m by K) { A => { id: \"x\" }; else => none; };"), ["val a", "val b: int", "val c"]);
            },
        );
    t.case(
            "式の型: 型を持つ本体の型をそろえた型。絞り込みは、どれかが残りを含まなければ、外してそろえる。型を持つ本体がなければ、リテラルの核の型（どれも等しいとき）。`none` の本体があれば、省略できる型。決まらなければ、持たない",
            || {
                assert_eq!(
                    vals("    val a = match (m by K) { A => m; else => m; };\n    val b = match (m by K) { A => k; else => same(m); };\n    val c = match (m by K) { A => none; else => same(m); };\n    val d = match (m by K) { A => mo; B => none; C => same(m); };\n    val f = match (m by K) { A => \"a\"; else => \"b\"; };\n    val g = match (m by K) { A => 1; else => 2; };\n    val i = match (m by K) { A => id; else => \"x\"; };\n    val r = match (m by K) { A => \"a\"; else => none; };\n    val s2 = match (m by K) { A => k; B => k; C => k; };\n    val t = match (m by K) { A => 5s; else => 1s; };\n    val u = match (m by K) { A => same(m); else => n; };\n    val w = match (m by K) { A => 1; else => 1.5; };\n    val p = match (m by K) { A => ms; else => ms; };\n    val z = match (m by K) { A => none; else => none; };"),
                    [
                        "val a: a.M",
                        "val b: a.M",
                        "val c: a.M?",
                        "val d: a.M?",
                        "val f: string",
                        "val g: int",
                        "val i: a.Id",
                        "val r: string?",
                        "val s2: (a.M on a.K[B])",
                        "val t: duration",
                        "val u",
                        "val w",
                        "val p: a.M[]",
                        "val z",
                    ]
                );
            },
        );
    t.case(
            "数えない本体: `throw`、`never` の op の呼び出し、`never` のブロック（返らない `match` を返すもの、`throw` で終わるものも）、レコード。数える本体が残らなければ、持たない",
            || {
                assert_eq!(
                    vals("    val a = match (m by K) { A => throw Gone; B => fail(); C => same(m); };\n    val b = match (m by K) { A => { fail(); }; else => same(m); };\n    val c = match (m by K) { A => { id: \"x\" }; else => same(m); };\n    val d = match (m by K) { A => throw Gone; else => fail(); };\n    val e = match (m by K) { A => { id: \"x\" }; else => { id: \"y\" }; };\n    val f = match (m by K) { A => { return fail(); }; else => maybe(m); };\n    val g = match (m by K) { A => { return match (m by K) { A => throw Gone; else => fail(); }; }; else => same(m); };\n    val h = match (m by K) { A => { nothing(m); throw Gone; }; else => same(m); };"),
                    [
                        "val a: a.M",
                        "val b: a.M",
                        "val c: a.M",
                        "val d",
                        "val e",
                        "val f: a.M?",
                        "val g: a.M",
                        "val h: a.M",
                    ]
                );
            },
        );
    t.case(
            "決まらない本体か、値のない本体があれば、そろわない: 決まらない本体は、指す先のない呼び出し、代わりを含む型の値と呼び出し、型を持たない `match` を返すブロック。値のない本体は、`returns` を持たない op の呼び出し、効果の呼び出し、値を持たないブロック。read の呼び出しは、その `returns`。型の決まらない並びは、並びの本体で、型を持つ本体の型にそろえる",
            || {
                assert_eq!(
                    vals("    val a = match (m by K) { A => nothing(m); else => nothing(m); };\n    val b = match (m by K) { A => nothing(m); else => same(m); };\n    val c = match (m by K) { A => nope(m); else => same(m); };\n    val d = match (m by K) { A => x; else => same(m); };\n    val e = match (m by K) { A => { nothing(m); }; else => same(m); };\n    val f = match (m by K) { A => nope; else => same(m); };\n    val g = match (m by K) { A => rows.post(m); else => same(m); };\n    val h = match (m by K) { A => bad(); else => same(m); };\n    val q = match (m by K) { A => []; else => ms; };\n    val q2 = match (m by K) { A => [{ id: \"x\" }]; else => ms; };\n    val v = match (m by K) { A => { return match (m by K) { A => { id: \"x\" }; else => { id: \"y\" }; }; }; else => same(m); };\n    val r = match (m by K) { A => first(); else => first(); };"),
                    [
                        "val a", "val b", "val c", "val d", "val e", "val f", "val g", "val h", "val q: a.M[]", "val q2: a.M[]",
                        "val v", "val r: a.M?",
                    ]
                );
            },
        );
    t.case(
            "ブロックの本体: 最後の `return` の式を、値、呼び出しの本体と同じに数える。式が `match` なら、その式の型（省略できる型の中の絞り込みは、外さないので、そろわないことがある）。本体の値の型は、そのアームの中の型",
            || {
                assert_eq!(
                    vals("    val a = match (m by K) { A => { nothing(m); return same(m); }; else => maybe(m); };\n    val b = match (m by K) { A => { return \"a\"; }; else => \"b\"; };\n    val c = match (m by K) { A => { return none; }; else => same(m); };\n    val d = match (m by K) { A => { return { id: \"x\" }; }; else => same(m); };\n    val e = match (m by K) { A => { return match (m by K) { A => same(m); else => none; }; }; else => same(m); };\n    val f = match (m by K) { A => { return match (m by K) { A => m; else => none; }; }; else => same(m); };\n    val g = match (m by K) { A => { return [m]; }; else => ms; };\n    val h = match (m by K) { A => { val l = n; return l; }; else => n; };\n    val j = match (m by K) { B => m; else => k; };"),
                    [
                        "val a: a.M?",
                        "val b: string",
                        "val c: a.M?",
                        "val d: a.M",
                        "val e: a.M?",
                        "val f",
                        "val g: a.M[]",
                        "val h: a.N",
                        "val l: a.N",
                        "val j: (a.M on a.K[B])",
                    ]
                );
            },
        );
    t.case(
            "受ける側の型を持たない位置の、値の `match`: アームの本体の受ける側の型は、その式の型。レコードは、その model に当てはめ、union の式の型には、本体が入り、並びは、その並びの型になる。式の型を持たなければ、持たない。文の `match` のアームの本体は、受ける側の型を持たない",
            || {
                assert_eq!(
                    placed_run(DECLS, PARAMS, "void", "    val a = match (m by K) { A => { s: m }; else => box(); };\n    val b = match (m by K) { A => s; B => m; C => n; };\n    val c = match (m by K) { A => { val l = n; return l; }; else => s; };\n    val d = match (m by K) { A => { s: m }; else => { s: n }; };\n    val e;\n    e = match (m by K) { A => s; else => { return match (m by K) { A => m; else => { id: \"x\", n: 1 }; }; }; };\n    val f = match (m by K) { A => m; else => n; };\n    val g = match (m by K) { A => { return [m]; }; else => ms; };\n    val h = match (m by K) { A => none; else => s; };\n    match (m by K) { A => pick(s); else => same(m); };"),
                    [
                        "field s -> a.Shape.One",
                        "B => -> a.Shape.One",
                        "C => -> a.Shape.Two",
                        "A => -> a.Shape.Two",
                        "A => -> a.Shape.One",
                        "B,C => -> a.Shape.Two",
                        "[] a.M[]",
                    ]
                );
            },
        );
    t.case(
            "写し直し: アームの中で決めた、外の `val` の型は、決める文より前の値と、前に書いたアームの値には、見えない",
            || {
                assert_eq!(
                    vals("    val x;\n    val y = match (m by K) { A => { val z = x; x = n; return m; }; else => m; };\n    val x2;\n    val y2 = match (m by K) { A => { val z2 = x2; return m; }; B => { x2 = n; return m; }; C => m; };"),
                    ["val x: a.N", "val y: a.M", "val z", "val x2: a.N", "val y2: a.M", "val z2"]
                );
                assert_eq!(
                    placed_run(DECLS, PARAMS, "void", "    val xs;\n    val y = match (m by K) {\n      A => {\n        for (val each of ms) { xs collect { id: \"x\", n: 1 }; xs collect s; }\n        return m;\n      };\n      else => m;\n    };"),
                    [] as [&str; 0]
                );
            },
        );
}
