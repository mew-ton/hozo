//! `Requirement.ANALYZER_REQ67` のケース。

use super::*;

pub(super) fn analyzer_req67(t: &mut Suite) {
    const DECLS: &str = "  model M { id: string; }\n  model N { id: string; n: int; }\n  model P { id: int; }\n  model Box { s: Shape; so: Shape?; ss: Shape[]; c: Color; t: Txt; inner: M; }\n  scalar Id extends string;\n  union Shape { One: M; Two: N; }\n  union MP { One: M; Two: P; }\n  union Color { Red: \"red\"; Blue: \"blue\"; }\n  union Txt { Short: Id; Long: string; Num: int; }\n  union Deep { One: Box; Two: M; }\n  union Wide { Any: Shape; Other: P; }\n  model Q { id: string; opt: int?; }\n  union MQ { One: M; Two: Q; }\n  union Solo { Only: M; }\n  union Ids { Many: Shape[]; One: M; }\n  union Num { I: int; F: float; }\n  model Hold { ids: Ids; }\n  union HU { A: Hold; B: P; }\n  union Maybe { Has: M?; Not: P; }\n  classify Opt of M? { Present: M? as M; Absent: M? as none; }\n  classify K of M { A; B; }\n  state rows: list<Shape>;\n  state cur: nullable<Shape>;\n  exception Gone(s: Shape, ms: M[]);\n  fn take(s: Shape, so: Shape?, ss: Shape[]): void;\n  fn same(m: M): M;\n  fn nothing(m: M): void;\n  read fn find(s: Shape): M? reads rows;\n  effect fn put(s: Shape): effects rows.post;";
    t.case(
            "アームの型が union なら、等しい型の値だけが、入る: 絞り込んだ型は、絞り込む前の型で比べ、省略できるアームの型は、中の型とも比べる。部分集合の型の値は、入らない",
            || {
                assert_eq!(placed_run(&format!("{DECLS}
  classify KS of Shape {{ X; Y; }}
  union WideO {{ Any: Shape?; Other: P; }}"), "s: Shape, sk: Shape on KS.X, so: Shape?, m: M", "void", "    val a: Wide = sk;\n    val b: WideO = s;\n    val c: WideO = so;\n    val d: WideO = m;\n    val e: Wide = so;\n    val f: Wide = m;"), ["val a -> a.Wide.Any", "val b -> a.WideO.Any", "val c -> a.WideO.Any"]);
            },
        );
    t.case(
            "入るアーム: 受ける側の型（省略できる型なら、中の型）が、アームを持つ union で、値か式の型が、ちょうど一つのアームの型の部分集合なら、そのアーム。どのアームにも入らない値、二つのアームに入る値、型を持たない値、代わりを含む型の値、union の中の union のアームの型の値、`none`、union でない位置は、持たない",
            || {
                assert_eq!(
                    placed_run(DECLS, "m: M, n: N, k: M on K.A, mo: M?, ms: M[], id: Id, s: Shape, x: Nope", "Shape", "    val a: Shape = m;\n    val b: Shape? = n;\n    val c: Shape? = mo;\n    val d: Shape[] = ms;\n    val e: Shape = k;\n    val f: Shape = s;\n    val g: Shape = same(m);\n    val h: Shape? = none;\n    val t1: Txt = \"x\";\n    val t2: Txt = 1;\n    val t3: Txt = id;\n    val c1: Color = \"red\";\n    val c2: Color = Color.Blue;\n    val c3: Color = \"green\";\n    val u: Shape = nope;\n    val v: Shape = nope(m);\n    val w: M = m;\n    val x: Nope = m;\n    val w3: Wide = m;\n    val w4: Wide = s;\n    val s1: Solo = nope;\n    val s2: Solo = nope(m);\n    val s3: Maybe? = none;\n    val s4: Solo = m;\n    val n1: Num = 1;\n    val n2: Num = 1.5;\n    val k1: Solo = x;\n    val k2: Shape = mo ?? m;\n    return m;"),
                    [
                        "val a -> a.Shape.One",
                        "val b -> a.Shape.Two",
                        "val e -> a.Shape.One",
                        "val g -> a.Shape.One",
                        "val t1 -> a.Txt.Long",
                        "val t2 -> a.Txt.Num",
                        "val c1 -> a.Color.Red",
                        "val c2 -> a.Color.Blue",
                        "val w4 -> a.Wide.Any",
                        "val s4 -> a.Solo.Only",
                        "val n2 -> a.Num.F",
                        "val k2 -> a.Shape.One",
                        "return -> a.Shape.One",
                    ]
                );
            },
        );
    t.case(
            "受ける側の型: 値を入れる文は、左の名前の型（型を書いた `val`、引数）。集める文は、左の名前の並びの型の、中の型。型を書かない `val` と、型を持たない名前は、持たない",
            || {
                assert_eq!(
                    placed_run(DECLS, "m: M, n: N, ms: M[], s: Shape", "void", "    val l: Shape;\n    l = n;\n    val j: Shape[];\n    val z;\n    val y;\n    z = m;\n    z = s;\n    for (val each of ms) {\n      j collect each;\n      y collect s;\n      y collect m;\n      l collect m;\n    }\n    val q;\n    q = s;\n    q = m;\n    s = n;\n    nope = m;"),
                    [
                        "l = -> a.Shape.Two",
                        "j collect -> a.Shape.One",
                        "s = -> a.Shape.Two",
                    ]
                );
            },
        );
    t.case(
            "受ける側の型: 呼び出しの引数は、相手（op、read、効果、組み込みの効果、例外）の、同じ名前の引数の型。組み込みの効果は、state の要素の型。相手のない呼び出しと、余った引数は、持たない",
            || {
                assert_eq!(
                    placed_run(DECLS, "m: M, n: N, s: Shape", "void", "    take(m, n, [m, n]);\n    take(s, none, []);\n    find(n);\n    put(m);\n    rows.post(n);\n    cur.put(m);\n    nope(m);\n    take(s, s, [], m);\n    match (m by K) { A => throw Gone(n, [m]); B => take(n, m, []); };"),
                    [
                        "arg s -> a.Shape.One",
                        "arg so -> a.Shape.Two",
                        "[] a.Shape[]",
                        "item -> a.Shape.One",
                        "item -> a.Shape.Two",
                        "[] a.Shape[]",
                        "arg s -> a.Shape.Two",
                        "arg s -> a.Shape.One",
                        "arg value -> a.Shape.Two",
                        "arg value -> a.Shape.One",
                        "[] a.Shape[]",
                        "arg s -> a.Shape.Two",
                        "[] a.M[]",
                        "arg s -> a.Shape.Two",
                        "arg so -> a.Shape.One",
                        "[] a.Shape[]",
                    ]
                );
            },
        );
    t.case(
            "レコード: 入るアームは、項目の名前と値が、ちょうど一つのアームの model に当てはまるもの。項目の受ける側の型は、レコードの model（入るアームがあれば、そのアームの model）の、同じ名前の項目の型。アームの型そのものが union なら、レコードは、入らない。項目と要素は、union に入る",
            || {
                assert_eq!(
                    placed_run(DECLS, "m: M, n: N, id: Id", "void", "    val g: Shape = { id: \"x\" };\n    val h: Shape = { id: \"x\", n: 1 };\n    val a: MP = { id: \"x\" };\n    val b: MP = { id: 1 };\n    val c: MP = { id: nope };\n    val bx: Box = { s: m, so: n, ss: [m, n], c: \"red\", t: id, inner: { id: \"y\" } };\n    val e: Deep = { s: { id: \"x\", n: 1 }, t: \"x\" };\n    val e2: Deep = { s: m, nope: m };\n    val f: Deep = { s: { id: 1 } };\n    val o: Box? = { s: n, nope: m };\n    val r: M? = { id: \"x\" };\n    val w: Wide = { id: 1 };\n    val w2: Wide = { id: \"x\", n: 1 };\n    val x = { s: m, ss: [m] };\n    val y: Shape = { id: \"x\", n: none };\n    val y2: Shape = { id: nope, n: 1 };\n    val y3: MQ = { id: \"x\", opt: none };\n    val y4: Deep = { ss: [{ id: \"x\", n: 1 }] };\n    val y5: Deep = { ss: [{ id: 1 }] };\n    val y6: Shape = { id: [\"x\"], n: 1 };\n    val mb: Maybe = { id: \"x\" };\n    val hu: HU = { ids: [m] };"),
                    [
                        "val h -> a.Shape.Two",
                        "val a -> a.MP.One",
                        "val b -> a.MP.Two",
                        "field s -> a.Shape.One",
                        "field so -> a.Shape.Two",
                        "[] a.Shape[]",
                        "item -> a.Shape.One",
                        "item -> a.Shape.Two",
                        "field c -> a.Color.Red",
                        "val e -> a.Deep.One",
                        "field s -> a.Shape.Two",
                        "field t -> a.Txt.Long",
                        "field s -> a.Shape.Two",
                        "val w -> a.Wide.Other",
                        "[] a.M[]",
                        "val y2 -> a.Shape.Two",
                        "val y3 -> a.MQ.Two",
                        "val y4 -> a.Deep.One",
                        "[] a.Shape[]",
                        "item -> a.Shape.Two",
                        format!("[] {MISSING_TYPE}").as_str(),
                        "[] string[]",
                        "val mb -> a.Maybe.Has",
                        "val hu -> a.HU.A",
                        "field ids -> a.Ids.Many",
                        "[] a.Shape[]",
                        "item -> a.Shape.One",
                    ]
                );
            },
        );
    t.case(
            "`ListAtom.type`: 当てはめる先（入るアームがあれば、そのアームの型）が、並びの型（省略できる型の中も）なら、その型。ほかは、要素の型をそろえた型の並び: 最初の、ほかのどの要素の型も、その部分集合になる型。なければ、絞り込みを外して探す。リテラルは、核の型。`none` があれば、省略できる型。型を持たない要素か、代わりを含む型の要素があれば、そろわない。そろわなければ、代わり",
            || {
                assert_eq!(
                    placed_run(DECLS, "m: M, n: N, k: M on K.A, k2: M on K.B, mo: M?, ms: M[], id: Id, s: Shape, ho: M? on Opt.Present, x: Nope", "void", "    val i1: Ids = [m, n];\n    val i3 = [x, m];\n    val i4 = [m, x];\n    val i5 = [5s, 1s];\n    val a = [m, m];\n    val b = [k, m];\n    val c = [k, k];\n    val c2 = [k, k2];\n    val d = [\"a\", \"b\"];\n    val e = [1, 1.5];\n    val f = [mo, m];\n    val g = [m, none];\n    val h = [mo, none];\n    val i = [[k], [m]];\n    val i2 = [[k], [k2]];\n    val j = [];\n    val l = [none];\n    val o = [{ id: \"x\" }];\n    val o2 = [{ id: \"x\" }, m];\n    val p = [m, n];\n    val p2 = [nope];\n    val q: M[]? = [m];\n    val r: M = [m];\n    val t: unknown = [m];\n    val u: Nope = [m];\n    val v: Shape[] = [s, m, { id: \"x\", n: 1 }];\n    val w: M[][] = [[k], []];\n    val y = [id, \"a\"];\n    val z = [ms, [m]];\n    val z2 = [m, nope];\n    val z3: Shape[]? = [m];\n    val z4 = [ho, none];\n    for (val each of [m, m]) {\n      match ([each] by list) { Empty => nothing(m); HasItems => nothing(m); };\n    }"),
                    [
                        "val i1 -> a.Ids.Many",
                        "[] a.Shape[]",
                        "item -> a.Shape.One",
                        "item -> a.Shape.Two",
                        format!("[] {MISSING_TYPE}").as_str(),
                        format!("[] {MISSING_TYPE}").as_str(),
                        "[] duration[]",
                        "[] a.M[]",
                        "[] a.M[]",
                        "[] (a.M on a.K[A])[]",
                        "[] a.M[]",
                        "[] string[]",
                        format!("[] {MISSING_TYPE}").as_str(),
                        "[] a.M?[]",
                        "[] a.M?[]",
                        "[] a.M?[]",
                        "[] a.M[][]",
                        "[] (a.M on a.K[A])[]",
                        "[] a.M[]",
                        "[] a.M[][]",
                        "[] (a.M on a.K[A])[]",
                        "[] (a.M on a.K[B])[]",
                        format!("[] {MISSING_TYPE}").as_str(),
                        format!("[] {MISSING_TYPE}").as_str(),
                        format!("[] {MISSING_TYPE}").as_str(),
                        format!("[] {MISSING_TYPE}").as_str(),
                        format!("[] {MISSING_TYPE}").as_str(),
                        format!("[] {MISSING_TYPE}").as_str(),
                        "[] a.M[]",
                        "[] a.M[]",
                        "[] a.M[]",
                        "[] a.M[]",
                        "[] a.Shape[]",
                        "item -> a.Shape.One",
                        "item -> a.Shape.Two",
                        "[] a.M[][]",
                        "[] a.M[]",
                        "[] a.M[]",
                        "[] string[]",
                        "[] a.M[][]",
                        "[] a.M[]",
                        format!("[] {MISSING_TYPE}").as_str(),
                        "[] a.Shape[]",
                        "item -> a.Shape.One",
                        "[] a.M?[]",
                        "[] a.M[]",
                        "[] a.M[]",
                    ]
                );
            },
        );
    t.case(
            "`CoalesceAtom.arm`: 右の受ける側の型は、左の、省略できる型の、中の型。左が、省略できる型でなければ、持たない",
            || {
                assert_eq!(
                    placed_run(DECLS, "m: M, n: N, so: Shape?, mlo: M[]?, bo: Box?, s: Shape", "void", "    val f = so ?? m;\n    take(so ?? n, none, []);\n    val l = mlo ?? [m];\n    val t = bo ?? { s: m, inner: m };\n    val u = s ?? m;\n    val v = so ?? s;\n    val w = so ?? none;\n    val x = [m] ?? ms;\n    val c = so ?? so ?? m;"),
                    [
                        "?? -> a.Shape.One",
                        "?? -> a.Shape.Two",
                        "[] a.Shape[]",
                        "[] a.M[]",
                        "field s -> a.Shape.One",
                        "[] a.M[]",
                        "?? -> a.Shape.One",
                    ]
                );
            },
        );
    t.case(
            "`MatchArm.arm`: 値の `match` のアームの本体（値、呼び出し、ブロックの最後の `return` の式）の受ける側の型は、その `match` を書いた位置の型。中の `match` にも、伝わる。`match` の式を書いた文、文の `match`、`none` の本体は、持たない",
            || {
                assert_eq!(
                    placed_run(DECLS, "m: M, n: N", "Shape", "    val q: Shape = match (m by K) { A => m; B => n; };\n    val r: Shape = match (m by K) { A => { nothing(m); return m; }; B => same(m); };\n    val r2: Shape = match (m by K) { A => { return same(m); }; B => n; };\n    val w: Shape? = match (m by K) { A => none; B => n; };\n    val z;\n    z = match (m by K) { A => m; B => m; };\n    val l: Shape;\n    l = match (m by K) { A => n; else => m; };\n    match (m by K) { A => take(m, none, []); B => nothing(m); };\n    return match (m by K) {\n      A => { return match (m by K) { A => m; else => n; }; };\n      B => { id: \"x\", n: 1 };\n    };"),
                    [
                        "A => -> a.Shape.One",
                        "B => -> a.Shape.Two",
                        "A => -> a.Shape.One",
                        "B => -> a.Shape.One",
                        "A => -> a.Shape.One",
                        "B => -> a.Shape.Two",
                        "B => -> a.Shape.Two",
                        "A => -> a.Shape.Two",
                        "B => -> a.Shape.One",
                        "arg s -> a.Shape.One",
                        "[] a.Shape[]",
                        "A => -> a.Shape.One",
                        "B => -> a.Shape.Two",
                        "B => -> a.Shape.Two",
                    ]
                );
            },
        );
    t.case(
            "受ける側の型: `return` は、例外の本体では、その形の model。`decorator fn` の本体では、持たない（`val` と、呼び出しの引数は、持つ。包む相手の呼び出しの引数は、持たない）",
            || {
                let got = ir(&format!("namespace a {{\n{DECLS}\n  exception Ex(m: M): Box {{\n    return {{ s: m }};\n  }}\n  decorator fn wrap(next: fn, m: M) {{\n    val a: Shape = m;\n    take(m, none, []);\n    next(m);\n    return m;\n  }}\n}}\n"));
                let exception = exceptions(&got, "a").into_iter().find(|decl| decl.name == "a.Ex");
                let body = exception.and_then(|decl| decl.body.clone()).expect("a body");
                assert_eq!(placings_in(&body.statements), ["field s -> a.Shape.One"]);
                let decorator = decorators(&got, "a").into_iter().find(|decl| decl.name == "a.wrap");
                let body = decorator.and_then(|decl| decl.body.clone()).expect("a body");
                assert_eq!(
                    placings_in(&body.statements),
                    ["val a -> a.Shape.One", "arg s -> a.Shape.One", "[] a.Shape[]"]
                );
            },
        );
}
