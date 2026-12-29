//! `Requirement.ANALYZER_REQ74` から `Requirement.ANALYZER_REQ85` までのケース。

use super::*;

pub(super) fn analyzer_req74(t: &mut Suite) {
    t.case(
            "`extends` を辿った先が、代わりに写る model のレコードは、`fields` にない項目を、診断にしない。書いたフィールドの値は、確かめる",
            || {
                assert_eq!(marked("namespace a {\n  model D extends Lost { extra: int; }\n  model Deep extends D { more: int; }\n  fn t(d: Deep);\n  fn f() {\n    t({ extra: 1, more: 2, zip: 3 });\n    t({ extra: \"x\", more: 2 });\n  }\n}\n"), marks(&[("RES_REQ1", "Lost"), ("TYPE_REQ4", "\"x\"")]));
            },
        );
    t.case(
            "代わりに届く union は、二つ以上のアームに当てはまっても、診断にしない。どのアームにも当てはまらなければ、診断にする",
            || {
                assert_eq!(marked("namespace a {\n  model P { k: Lost; }\n  model Q { k: string; }\n  model R extends Lost { k: string; }\n  union Direct { One: P; Two: Lost; }\n  union Deep { One: P; Two: Q; }\n  union Open { One: Q; Two: R; }\n  fn direct(u: Direct);\n  fn deep(u: Deep);\n  fn open(u: Open);\n  fn f() {\n    direct({ k: \"x\" });\n    direct(3);\n    direct({ z: 1 });\n    deep({ k: \"x\" });\n    deep({ j: 4 });\n    open({ k: \"x\" });\n    open({ k: \"x\", zip: 1 });\n    open(5);\n  }\n}\n"), marks(&[("RES_REQ1", "Lost"), ("RES_REQ1", "Lost"), ("RES_REQ1", "Lost"), ("TYPE_REQ4", "{ j: 4 }"), ("TYPE_REQ4", "5")]));
            },
        );
    t.case(
            "アームの `as` の型が、代わりなら、その中の対象の値は、診断にしない",
            || {
                assert_eq!(marked("namespace a {\n  classify C of string? { Some: string? as Lost; Absent: string? as none; }\n  fn plain(x: string);\n  fn f(x: string?) {\n    match (x by C) {\n      Some => plain(x);\n      Absent => none;\n    }\n  }\n}\n"), marks(&[("RES_REQ1", "Lost")]));
            },
        );
    t.case(
            "引数の値が、受ける側の型に当てはまらない: 位置は、その値。scalar の位置の、リテラルと、核の型か、リテラルの型の値は TYPE_REQ1（省略できる scalar も）。ほかは TYPE_REQ4",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { id: string; n: int; }\n  model Dog { name: string; }\n  model Cat { name: string; }\n  model Box { m: M; ms: M[]; e: Email; o: M?; }\n  model ABox { a: M on K.A; }\n  scalar Email extends string;\n  union Shape { One: M; Two: N; }\n  union Pet { D: Dog; C: Cat; }\n  union Num { I: int; F: float; }\n  union Word { Any: string; Fixed: \"x\"; }\n  classify K of M { A; B; }\n  exception Busy(after: duration);\n  exception Wrong(m: M on K.A);\n  state rows: list<M>;\n  state cur: nullable<M>;\n  fn takeM(m: M): void;\n  fn takeA(m: M on K.A): void;\n  fn takeEmail(e: Email): void;\n  fn takeOptEmail(e: Email?): void;\n  fn takeInt(n: int): void;\n  fn takeBox(b: Box): void;\n  fn takeABox(b: ABox): void;\n  fn takeMs(ms: M[]): void;\n  fn takeShape(s: Shape): void;\n  fn takePet(p: Pet): void;\n  fn takeNum(n: Num): void;\n  fn takeWord(w: Word): void;\n  fn make(): M;\n  fn other(): N;\n  read fn first(): M? reads rows;\n  effect fn add(m: M): effects rows.post;\n  fn run(m: M, n: N, s: string, lit: \"x\", mo: M?): void {\n    takeM(n);\n    takeInt(\"x\");\n    takeEmail(\"a@b\");\n    takeEmail(s);\n    takeOptEmail(lit);\n    takeEmail(n);\n    takeEmail({ id: \"x\" });\n    takeM(none);\n    takeInt(mo ?? n);\n    add(n);\n    cur.put(n);\n    match (m by K) {\n      A => throw Busy(\"soon\");\n      B => none;\n    };\n  }\n}\n"), marks(&[("TYPE_REQ4", "n"), ("TYPE_REQ4", "\"x\""), ("TYPE_REQ1", "\"a@b\""), ("TYPE_REQ1", "s"), ("TYPE_REQ1", "lit"), ("TYPE_REQ4", "n"), ("TYPE_REQ4", "{ id: \"x\" }"), ("TYPE_REQ4", "none"), ("TYPE_REQ22", "n"), ("TYPE_REQ4", "mo ?? n"), ("TYPE_REQ4", "n"), ("TYPE_REQ4", "n"), ("TYPE_REQ4", "\"soon\"")]));
            },
        );
    t.case(
            "診断にしない: 当てはまる値、型を持たない値、代わりを含む型の値、受ける側の型を持たない位置、代わりを含む受ける側の型、指す先のない呼び出し、包む相手の呼び出し（引数を書いたことは、ANALYZER_REQ92 の DEC_REQ15）、list の state の `put` と `delete`",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { id: string; n: int; }\n  model Dog { name: string; }\n  model Cat { name: string; }\n  model Box { m: M; ms: M[]; e: Email; o: M?; }\n  model ABox { a: M on K.A; }\n  scalar Email extends string;\n  union Shape { One: M; Two: N; }\n  union Pet { D: Dog; C: Cat; }\n  union Num { I: int; F: float; }\n  union Word { Any: string; Fixed: \"x\"; }\n  classify K of M { A; B; }\n  exception Busy(after: duration);\n  exception Wrong(m: M on K.A);\n  state rows: list<M>;\n  state cur: nullable<M>;\n  fn takeM(m: M): void;\n  fn takeA(m: M on K.A): void;\n  fn takeEmail(e: Email): void;\n  fn takeOptEmail(e: Email?): void;\n  fn takeInt(n: int): void;\n  fn takeBox(b: Box): void;\n  fn takeABox(b: ABox): void;\n  fn takeMs(ms: M[]): void;\n  fn takeShape(s: Shape): void;\n  fn takePet(p: Pet): void;\n  fn takeNum(n: Num): void;\n  fn takeWord(w: Word): void;\n  fn make(): M;\n  fn other(): N;\n  read fn first(): M? reads rows;\n  effect fn add(m: M): effects rows.post;\n  fn takeNope(x: Nope): void;\n  fn run(m: M, n: N, x: Nope, e: Email, k: M on K.A): void {\n    takeM(m);\n    takeM(k);\n    takeA(k);\n    takeEmail(e);\n    takeOptEmail(none);\n    takeM(nope);\n    takeM(x);\n    takeNope(m);\n    takeNope({ id: 1 });\n    nope(m, m);\n    takeShape(n);\n    takeNum(1.5);\n    takeBox({ m: m, ms: [m, k], e: e, o: none });\n    takeBox({ m: nope });\n    rows.put(n);\n    rows.delete(m, m);\n    cur.put(m);\n    cur.delete();\n  }\n  decorator fn wrap(next: fn, m: M) {\n    next(m, m);\n  }\n}\n"), marks(&[("RES_REQ1", "Nope"), ("RES_REQ1", "Nope"), ("RES_REQ1", "nope"), ("RES_REQ1", "nope"), ("RES_REQ1", "nope"), ("BIND_REQ4", "takeBox({ m: nope })"), ("DEC_REQ15", "m")]));
            },
        );
    t.case(
            "`return` の式は TYPE_REQ3: 値も、呼び出しも（位置は、呼び出しの全体）、scalar の位置のリテラルも。`match` の式は、アームの本体を確かめる（TYPE_REQ8）。中の位置は、引数のコード",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { id: string; n: int; }\n  model Dog { name: string; }\n  model Cat { name: string; }\n  model Box { m: M; ms: M[]; e: Email; o: M?; }\n  model ABox { a: M on K.A; }\n  scalar Email extends string;\n  union Shape { One: M; Two: N; }\n  union Pet { D: Dog; C: Cat; }\n  union Num { I: int; F: float; }\n  union Word { Any: string; Fixed: \"x\"; }\n  classify K of M { A; B; }\n  exception Busy(after: duration);\n  exception Wrong(m: M on K.A);\n  state rows: list<M>;\n  state cur: nullable<M>;\n  fn takeM(m: M): void;\n  fn takeA(m: M on K.A): void;\n  fn takeEmail(e: Email): void;\n  fn takeOptEmail(e: Email?): void;\n  fn takeInt(n: int): void;\n  fn takeBox(b: Box): void;\n  fn takeABox(b: ABox): void;\n  fn takeMs(ms: M[]): void;\n  fn takeShape(s: Shape): void;\n  fn takePet(p: Pet): void;\n  fn takeNum(n: Num): void;\n  fn takeWord(w: Word): void;\n  fn make(): M;\n  fn other(): N;\n  read fn first(): M? reads rows;\n  effect fn add(m: M): effects rows.post;\n  fn a(n: N): M {\n    return n;\n  }\n  fn b(): M {\n    return other();\n  }\n  fn c(): Email {\n    return \"a@b\";\n  }\n  fn d(): M {\n    return none;\n  }\n  fn e(m: M, n: N): M {\n    return match (m by K) { A => n; B => m; };\n  }\n  fn f(): Box {\n    return { m: { id: 1 }, e: \"x\" };\n  }\n  fn g(): M {\n    return make();\n  }\n  fn h(): M {\n    return nope();\n  }\n  fn i(e: string): Box {\n    return { e };\n  }\n}\n"), marks(&[("TYPE_REQ3", "n"), ("TYPE_REQ3", "other()"), ("TYPE_REQ3", "\"a@b\""), ("TYPE_REQ3", "none"), ("TYPE_REQ8", "n"), ("TYPE_REQ4", "1"), ("TYPE_REQ1", "\"x\""), ("BIND_REQ4", "{ m: { id: 1 }, e: \"x\" }"), ("RES_REQ1", "nope"), ("TYPE_REQ1", "e"), ("BIND_REQ4", "{ e }")]));
            },
        );
    t.case(
            "union の二つ以上のアームに当てはまる値は TYPE_REQ19: レコード、整数のリテラル、リテラルの型の値、`return` の式。受ける側の型に当てはまる行より、先",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { id: string; n: int; }\n  model Dog { name: string; }\n  model Cat { name: string; }\n  model Box { m: M; ms: M[]; e: Email; o: M?; }\n  model ABox { a: M on K.A; }\n  scalar Email extends string;\n  union Shape { One: M; Two: N; }\n  union Pet { D: Dog; C: Cat; }\n  union Num { I: int; F: float; }\n  union Word { Any: string; Fixed: \"x\"; }\n  classify K of M { A; B; }\n  exception Busy(after: duration);\n  exception Wrong(m: M on K.A);\n  state rows: list<M>;\n  state cur: nullable<M>;\n  fn takeM(m: M): void;\n  fn takeA(m: M on K.A): void;\n  fn takeEmail(e: Email): void;\n  fn takeOptEmail(e: Email?): void;\n  fn takeInt(n: int): void;\n  fn takeBox(b: Box): void;\n  fn takeABox(b: ABox): void;\n  fn takeMs(ms: M[]): void;\n  fn takeShape(s: Shape): void;\n  fn takePet(p: Pet): void;\n  fn takeNum(n: Num): void;\n  fn takeWord(w: Word): void;\n  fn make(): M;\n  fn other(): N;\n  read fn first(): M? reads rows;\n  effect fn add(m: M): effects rows.post;\n  fn run(lit: \"x\", s: string): void {\n    takePet({ name: \"x\" });\n    takeNum(1);\n    takeWord(lit);\n    takeWord(\"x\");\n    takeWord(s);\n    takeNum(1.5);\n  }\n  fn back(): Pet {\n    return { name: \"x\" };\n  }\n}\n"), marks(&[("TYPE_REQ19", "{ name: \"x\" }"), ("TYPE_REQ19", "1"), ("TYPE_REQ19", "lit"), ("TYPE_REQ19", "\"x\""), ("TYPE_REQ19", "{ name: \"x\" }")]));
            },
        );
    t.case(
            "レコードの中: 前に同じ名前のある項目は TYPE_REQ6、model にない項目は TYPE_REQ5（位置は、項目の名前）。ほかは、項目の値を、その型に。値を書かない項目の位置は、その名前。当てはまらない要素を持つ並びは、並びが TYPE_REQ4。当てはまる並びは、要素の中を確かめる",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { id: string; n: int; }\n  model Dog { name: string; }\n  model Cat { name: string; }\n  model Box { m: M; ms: M[]; e: Email; o: M?; }\n  model ABox { a: M on K.A; }\n  scalar Email extends string;\n  union Shape { One: M; Two: N; }\n  union Pet { D: Dog; C: Cat; }\n  union Num { I: int; F: float; }\n  union Word { Any: string; Fixed: \"x\"; }\n  classify K of M { A; B; }\n  exception Busy(after: duration);\n  exception Wrong(m: M on K.A);\n  state rows: list<M>;\n  state cur: nullable<M>;\n  fn takeM(m: M): void;\n  fn takeA(m: M on K.A): void;\n  fn takeEmail(e: Email): void;\n  fn takeOptEmail(e: Email?): void;\n  fn takeInt(n: int): void;\n  fn takeBox(b: Box): void;\n  fn takeABox(b: ABox): void;\n  fn takeMs(ms: M[]): void;\n  fn takeShape(s: Shape): void;\n  fn takePet(p: Pet): void;\n  fn takeNum(n: Num): void;\n  fn takeWord(w: Word): void;\n  fn make(): M;\n  fn other(): N;\n  read fn first(): M? reads rows;\n  effect fn add(m: M): effects rows.post;\n  fn run(m: M, n: N, e: string): void {\n    takeBox({ m: { id: 1 }, ms: [m, n], e: \"x\", o: none, nope: 1, m: n });\n    takeBox({ m, e });\n    takeBox({ zz: 1, zz: 2 });\n    takeBox({ o: { id: 2 } });\n    takeMs([{ id: 3 }, { yy: 1 }]);\n    takeMs([{ id: \"a\", id: \"b\" }]);\n    takeM([m]);\n  }\n}\n"), marks(&[("TYPE_REQ4", "1"), ("TYPE_REQ4", "[m, n]"), ("TYPE_REQ1", "\"x\""), ("TYPE_REQ5", "nope"), ("TYPE_REQ6", "m"), ("TYPE_REQ1", "e"), ("BIND_REQ4", "takeBox({ m, e })"), ("TYPE_REQ5", "zz"), ("TYPE_REQ6", "zz"), ("BIND_REQ4", "takeBox({ zz: 1, zz: 2 })"), ("TYPE_REQ4", "2"), ("BIND_REQ4", "takeBox({ o: { id: 2 } })"), ("TYPE_REQ4", "[{ id: 3 }, { yy: 1 }]"), ("BIND_REQ4", "takeMs([{ id: 3 }, { yy: 1 }])"), ("TYPE_REQ6", "id"), ("TYPE_REQ4", "[m]")]));
            },
        );
    t.case(
            "union の位置のレコード: 一つのアームに入れば、そのアームの model で、中を確かめる。どのアームにも入らなければ、レコードが TYPE_REQ4",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { id: string; n: int; }\n  model Dog { name: string; }\n  model Cat { name: string; }\n  model Box { m: M; ms: M[]; e: Email; o: M?; }\n  model ABox { a: M on K.A; }\n  scalar Email extends string;\n  union Shape { One: M; Two: N; }\n  union Pet { D: Dog; C: Cat; }\n  union Num { I: int; F: float; }\n  union Word { Any: string; Fixed: \"x\"; }\n  classify K of M { A; B; }\n  exception Busy(after: duration);\n  exception Wrong(m: M on K.A);\n  state rows: list<M>;\n  state cur: nullable<M>;\n  fn takeM(m: M): void;\n  fn takeA(m: M on K.A): void;\n  fn takeEmail(e: Email): void;\n  fn takeOptEmail(e: Email?): void;\n  fn takeInt(n: int): void;\n  fn takeBox(b: Box): void;\n  fn takeABox(b: ABox): void;\n  fn takeMs(ms: M[]): void;\n  fn takeShape(s: Shape): void;\n  fn takePet(p: Pet): void;\n  fn takeNum(n: Num): void;\n  fn takeWord(w: Word): void;\n  fn make(): M;\n  fn other(): N;\n  read fn first(): M? reads rows;\n  effect fn add(m: M): effects rows.post;\n  fn run(): void {\n    takeShape({ id: \"x\", n: 1, n: 2 });\n    takeShape({ zz: 1 });\n    takeShape({ id: \"x\", n: \"y\" });\n  }\n}\n"), marks(&[("TYPE_REQ6", "n"), ("TYPE_REQ4", "{ zz: 1 }"), ("TYPE_REQ4", "{ id: \"x\", n: \"y\" }")]));
            },
        );
    t.case(
            "引数を確かめない `throw`: 指す例外のないものと、`catch` の名前を投げるもの（引数を書けば、`WIRE_REQ16`）",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { id: string; n: int; }\n  union Word { Any: string; Fixed: \"x\"; }\n  model WBox { w: Word; }\n  classify K of M { A; B; }\n  exception Busy(after: duration);\n  fn takeM(m: M): void;\n  fn takeB(m: M on K.B): M;\n  fn takeInt(n: int): void;\n  fn takeMs(ms: M[]): void;\n  fn takeWord(w: Word): void;\n  fn takeOptWord(w: Word?): void;\n  fn takeWBox(b: WBox): void;\n  fn make(): M;\n  fn run(m: M): void {\n    match (m by K) {\n      A => throw Nope(1, 2);\n      B => none;\n    };\n    try {\n      takeM(m);\n    } catch (e) {\n      match (m by K) {\n        A => throw e(1);\n        B => none;\n      };\n    }\n  }\n}\n"), marks(&[("RES_REQ1", "Nope"), ("WIRE_REQ16", "e")]));
            },
        );
    t.case(
            "値の `match` のアームの本体の引数も MATCH_REQ4: 診断は、アーム一つにつき、一つ",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { id: string; n: int; }\n  union Word { Any: string; Fixed: \"x\"; }\n  model WBox { w: Word; }\n  classify K of M { A; B; }\n  exception Busy(after: duration);\n  fn takeM(m: M): void;\n  fn takeB(m: M on K.B): M;\n  fn takeInt(n: int): void;\n  fn takeMs(ms: M[]): void;\n  fn takeWord(w: Word): void;\n  fn takeOptWord(w: Word?): void;\n  fn takeWBox(b: WBox): void;\n  fn make(): M;\n  fn run(m: M): void {\n    val r = match (m by K) {\n      A => takeB(m);\n      B => takeB(m);\n    };\n  }\n}\n"), marks(&[("MATCH_REQ4", "m")]));
            },
        );
    t.case(
            "受ける側が省略できる union の `match` のアームには、その省略できる union の値を置ける。省略できない union の位置と、省略できるアームの型の値は、TYPE_REQ8",
            || {
                assert_eq!(marked("namespace a {\n  model Dog { name: string; }\n  model Cat { lives: int; }\n  union Pet { D: Dog; C: Cat; }\n  classify Kind of string { A; B; }\n  fn find(id: string): Pet?;\n  fn findDog(id: string): Dog?;\n  fn ok(id: string, dog: Dog): Pet? {\n    val p: Pet? = match (id by Kind) { A => find(id); B => dog; };\n    return match (id by Kind) { A => p; B => none; };\n  }\n  fn bare(id: string, dog: Dog, pet: Pet?): Pet { return match (id by Kind) { A => pet; B => dog; }; }\n  fn arm(id: string, dog: Dog, maybe: Dog?): Pet? { return match (id by Kind) { A => maybe; B => dog; }; }\n}\n"), marks(&[("TYPE_REQ8", "pet"), ("TYPE_REQ8", "maybe")]));
            },
        );
    t.case(
            "TYPE_REQ19 は、`match` の対象と同じ値の位置、省略できる union の位置、レコードの項目の値にも",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { id: string; n: int; }\n  union Word { Any: string; Fixed: \"x\"; }\n  model WBox { w: Word; }\n  classify K of M { A; B; }\n  exception Busy(after: duration);\n  fn takeM(m: M): void;\n  fn takeB(m: M on K.B): M;\n  fn takeInt(n: int): void;\n  fn takeMs(ms: M[]): void;\n  fn takeWord(w: Word): void;\n  fn takeOptWord(w: Word?): void;\n  fn takeWBox(b: WBox): void;\n  fn make(): M;\n  fn run(o: \"x\"?, lit: \"x\"): void {\n    match (o by nullable) {\n      Some => takeWord(o);\n      else => none;\n    };\n    takeOptWord(lit);\n    takeWBox({ w: \"x\" });\n  }\n}\n"), marks(&[("TYPE_REQ19", "o"), ("TYPE_REQ19", "lit"), ("TYPE_REQ19", "\"x\"")]));
            },
        );
    t.case(
            "値の `match` のアームのブロックの中で、集める文から型を決めた `val` も、決めた文から、等しくない集める文の前まで、型を持つ",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { id: string; n: int; }\n  union Word { Any: string; Fixed: \"x\"; }\n  model WBox { w: Word; }\n  classify K of M { A; B; }\n  exception Busy(after: duration);\n  fn takeM(m: M): void;\n  fn takeB(m: M on K.B): M;\n  fn takeInt(n: int): void;\n  fn takeMs(ms: M[]): void;\n  fn takeWord(w: Word): void;\n  fn takeOptWord(w: Word?): void;\n  fn takeWBox(b: WBox): void;\n  fn make(): M;\n  fn run(m: M, n: N): void {\n    val xs;\n    val r = match (m by K) {\n      A => {\n        xs collect m;\n        takeInt(xs);\n        xs collect n;\n        takeInt(xs);\n        return make();\n      };\n      B => make();\n    };\n  }\n}\n"), marks(&[("TYPE_REQ4", "xs"), ("TYPE_REQ16", "n")]));
            },
        );
    t.case(
            "書いた引数が、相手の引数より多い: TYPE_REQ4 を、多い分の最初の引数に、一つ。op、read、効果、state の操作、`throw`。前の引数の型も、確かめる",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { id: string; n: int; }\n  model Dog { name: string; }\n  model Cat { name: string; }\n  model Box { m: M; ms: M[]; e: Email; o: M?; }\n  model ABox { a: M on K.A; }\n  scalar Email extends string;\n  union Shape { One: M; Two: N; }\n  union Pet { D: Dog; C: Cat; }\n  union Num { I: int; F: float; }\n  union Word { Any: string; Fixed: \"x\"; }\n  classify K of M { A; B; }\n  exception Busy(after: duration);\n  exception Wrong(m: M on K.A);\n  state rows: list<M>;\n  state cur: nullable<M>;\n  fn takeM(m: M): void;\n  fn takeA(m: M on K.A): void;\n  fn takeEmail(e: Email): void;\n  fn takeOptEmail(e: Email?): void;\n  fn takeInt(n: int): void;\n  fn takeBox(b: Box): void;\n  fn takeABox(b: ABox): void;\n  fn takeMs(ms: M[]): void;\n  fn takeShape(s: Shape): void;\n  fn takePet(p: Pet): void;\n  fn takeNum(n: Num): void;\n  fn takeWord(w: Word): void;\n  fn make(): M;\n  fn other(): N;\n  read fn first(): M? reads rows;\n  effect fn add(m: M): effects rows.post;\n  fn run(m: M, n: N, s: string, t: string): void {\n    takeM(m, n, s);\n    takeM(n, s);\n    first(m);\n    add(m, t);\n    rows.post(m, s);\n    cur.delete(t);\n    match (m by K) {\n      A => throw Busy(5m, 1, 2);\n      B => none;\n    };\n  }\n}\n"), marks(&[("TYPE_REQ4", "n"), ("TYPE_REQ4", "n"), ("TYPE_REQ4", "s"), ("TYPE_REQ4", "m"), ("TYPE_REQ4", "t"), ("TYPE_REQ4", "s"), ("TYPE_REQ4", "t"), ("TYPE_REQ4", "1")]));
            },
        );
    t.case(
            "アームの本体の呼び出しと `throw` の引数で、値が、`match` の対象と同じ値なら MATCH_REQ4。別の値、ブロックの中、値の中の位置、`match` の後ろは、引数のコード",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { id: string; n: int; }\n  model Dog { name: string; }\n  model Cat { name: string; }\n  model Box { m: M; ms: M[]; e: Email; o: M?; }\n  model ABox { a: M on K.A; }\n  scalar Email extends string;\n  union Shape { One: M; Two: N; }\n  union Pet { D: Dog; C: Cat; }\n  union Num { I: int; F: float; }\n  union Word { Any: string; Fixed: \"x\"; }\n  classify K of M { A; B; }\n  exception Busy(after: duration);\n  exception Wrong(m: M on K.A);\n  state rows: list<M>;\n  state cur: nullable<M>;\n  fn takeM(m: M): void;\n  fn takeA(m: M on K.A): void;\n  fn takeEmail(e: Email): void;\n  fn takeOptEmail(e: Email?): void;\n  fn takeInt(n: int): void;\n  fn takeBox(b: Box): void;\n  fn takeABox(b: ABox): void;\n  fn takeMs(ms: M[]): void;\n  fn takeShape(s: Shape): void;\n  fn takePet(p: Pet): void;\n  fn takeNum(n: Num): void;\n  fn takeWord(w: Word): void;\n  fn make(): M;\n  fn other(): N;\n  read fn first(): M? reads rows;\n  effect fn add(m: M): effects rows.post;\n  fn run(m: M, other: M, box: Box): void {\n    match (m by K) {\n      A => takeA(m);\n      B => takeA(m);\n    };\n    match (m by K) {\n      A => none;\n      else => throw Wrong(m);\n    };\n    match (m by K) {\n      A => takeA(other);\n      B => { takeA(m); };\n    };\n    match (box.m by K) {\n      A => takeA(box.m);\n      B => takeA(box.m);\n    };\n    match (box.m by K) {\n      A => takeA(box.o);\n      B => takeABox({ a: box.m });\n    };\n    takeA(box.m);\n  }\n}\n"), marks(&[("MATCH_REQ4", "m"), ("MATCH_REQ4", "m"), ("TYPE_REQ4", "other"), ("TYPE_REQ4", "m"), ("MATCH_REQ4", "box.m"), ("TYPE_REQ4", "box.o"), ("TYPE_REQ4", "box.m"), ("TYPE_REQ4", "box.m")]));
            },
        );
    t.case(
            "受ける側の型を持たない位置の、値の `match` は、アームを二度写しても、診断は、一つ",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { id: string; n: int; }\n  model Dog { name: string; }\n  model Cat { name: string; }\n  model Box { m: M; ms: M[]; e: Email; o: M?; }\n  model ABox { a: M on K.A; }\n  scalar Email extends string;\n  union Shape { One: M; Two: N; }\n  union Pet { D: Dog; C: Cat; }\n  union Num { I: int; F: float; }\n  union Word { Any: string; Fixed: \"x\"; }\n  classify K of M { A; B; }\n  exception Busy(after: duration);\n  exception Wrong(m: M on K.A);\n  state rows: list<M>;\n  state cur: nullable<M>;\n  fn takeM(m: M): void;\n  fn takeA(m: M on K.A): void;\n  fn takeEmail(e: Email): void;\n  fn takeOptEmail(e: Email?): void;\n  fn takeInt(n: int): void;\n  fn takeBox(b: Box): void;\n  fn takeABox(b: ABox): void;\n  fn takeMs(ms: M[]): void;\n  fn takeShape(s: Shape): void;\n  fn takePet(p: Pet): void;\n  fn takeNum(n: Num): void;\n  fn takeWord(w: Word): void;\n  fn make(): M;\n  fn other(): N;\n  read fn first(): M? reads rows;\n  effect fn add(m: M): effects rows.post;\n  fn run(m: M, n: N): void {\n    val v = match (m by K) {\n      A => { takeM(n); return m; };\n      B => m;\n    };\n  }\n}\n"), marks(&[("TYPE_REQ4", "n")]));
            },
        );
}

pub(super) fn analyzer_req75(t: &mut Suite) {
    t.case(
            "型を書いた `val` と、引数に入れる式が、その型に当てはまらなければ TYPE_REQ16: scalar の位置のリテラルも、呼び出しも。中の位置は、引数のコード。union の二つ以上のアームに当てはまれば TYPE_REQ19。`match` の式は、アームの本体を確かめる（TYPE_REQ8）。代わりを含む型の `val` は、確かめない",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { n: int; }\n  model Box { m: M; e: Email; }\n  scalar Email extends string;\n  union Word { Any: string; Fixed: \"x\"; }\n  classify K of M { A; B; }\n  fn one(m: M): M;\n  fn other(m: M): N;\n  fn maybe(m: M): M?;\n  fn log(m: M): void;\n  fn text(m: M): string;\n  fn lit(m: M): \"a\";\n  fn use(m: M?): void;\n  fn note(s: string): void;\n  fn count(n: int): void;\n  fn run(m: M, s: string, p: M): void {\n    val a: M = maybe(m);\n    val b: N;\n    b = one(m);\n    val c: Email = \"x\";\n    val d: Box = { m: { id: 1 }, e: \"x\", zz: 1 };\n    val e: Nope = 1;\n    val f: M = match (m by K) { A => 1; B => 2; };\n    val g: Word = \"x\";\n    val h: M? = none;\n    p = other(m);\n    val i: M = one(m);\n  }\n}\n"), marks(&[(MISSING, "Nope"), ("TYPE_REQ16", "maybe(m)"), ("TYPE_REQ16", "one(m)"), ("TYPE_REQ16", "\"x\""), ("TYPE_REQ4", "1"), ("TYPE_REQ1", "\"x\""), ("TYPE_REQ5", "zz"), ("TYPE_REQ8", "1"), ("TYPE_REQ8", "2"), ("TYPE_REQ19", "\"x\""), ("TYPE_REQ16", "other(m)")]));
            },
        );
    t.case(
            "型を書かない `val` に入れる式: `none` は TYPE_REQ23。レコードと、型の決まらない並びと、レコードと並びと `none` だけの `match` は TYPE_REQ7。比べる型が、最初のものと等しくなければ TYPE_REQ16（リテラルは、リテラルの型で比べる）。型を持たない式は、比べない",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { n: int; }\n  model Box { m: M; e: Email; }\n  scalar Email extends string;\n  union Word { Any: string; Fixed: \"x\"; }\n  classify K of M { A; B; }\n  fn one(m: M): M;\n  fn other(m: M): N;\n  fn maybe(m: M): M?;\n  fn log(m: M): void;\n  fn text(m: M): string;\n  fn lit(m: M): \"a\";\n  fn use(m: M?): void;\n  fn note(s: string): void;\n  fn count(n: int): void;\n  exception Lost(m: M);\n  exception Stop;\n  fn fail(): never throws Stop;\n  fn bad(m: M): Nope;\n  fn run(m: M, ms: M[]): void {\n    val a = none;\n    val b = { id: \"x\" };\n    val c = [];\n    val d = [{ id: \"a\" }, none, [1, \"a\"]];\n    val e = [nope];\n    val f = match (m by K) { A => { id: \"a\" }; B => none; };\n    val g = match (m by K) { A => none; B => none; };\n    val h = match (m by K) { A => { id: \"a\" }; B => 1; };\n    val h2 = match (m by K) { A => { id: \"a\" }; B => log(m); };\n    val h3 = match (m by K) { A => { id: \"b\" }; B => fail(); };\n    val h4 = match (m by K) { A => { id: \"c\" }; B => { throw Lost(m); }; };\n    val h5 = match (m by K) { A => { return [none]; }; B => none; };\n    val z;\n    z = bad(m);\n    z = one(m);\n    val x;\n    x = none;\n    x = one(m);\n    x = { id: \"a\" };\n    x = maybe(m);\n    x = log(m);\n    x = one(m);\n    val y = \"a\";\n    y = \"b\";\n    y = text(m);\n    y = \"a\";\n  }\n}\n"), marks(&[("RES_REQ1", "Nope"), ("TYPE_REQ23", "none"), ("TYPE_REQ7", "{ id: \"x\" }"), ("TYPE_REQ7", "[]"), ("TYPE_REQ7", "[{ id: \"a\" }, none, [1, \"a\"]]"), ("RES_REQ1", "nope"), ("TYPE_REQ7", "match (m by K) { A => { id: \"a\" }; B => none; }"), ("TYPE_REQ8", "{ id: \"a\" }"), ("TYPE_REQ8", "match (m by K) { A => { id: \"a\" }; B => log(m); }"), ("TYPE_REQ7", "match (m by K) { A => { id: \"b\" }; B => fail(); }"), ("TYPE_REQ7", "match (m by K) { A => { id: \"c\" }; B => { throw Lost(m); }; }"), ("TYPE_REQ7", "match (m by K) { A => { return [none]; }; B => none; }"), ("TYPE_REQ23", "none"), ("TYPE_REQ7", "{ id: \"a\" }"), ("TYPE_REQ16", "maybe(m)"), ("WIRE_REQ2", "log(m)"), ("TYPE_REQ16", "\"b\""), ("TYPE_REQ16", "text(m)")]));
            },
        );
    t.case(
            "集める式: 並びでない型の先は TYPE_REQ16。並びの型の先は、中の型に当てはめる。型を書かない `val` は、`none` が TYPE_REQ23、レコードが TYPE_REQ7、比べる型（リテラルは、核の型の並び）が、最初のものと等しくなければ TYPE_REQ16（型を持たなくなった後ろも）",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { n: int; }\n  model Box { m: M; e: Email; }\n  scalar Email extends string;\n  union Word { Any: string; Fixed: \"x\"; }\n  classify K of M { A; B; }\n  fn one(m: M): M;\n  fn other(m: M): N;\n  fn maybe(m: M): M?;\n  fn log(m: M): void;\n  fn text(m: M): string;\n  fn lit(m: M): \"a\";\n  fn use(m: M?): void;\n  fn note(s: string): void;\n  fn count(n: int): void;\n  fn run(m: M, ms: M[], p: M[]): void {\n    val xs: M;\n    val ys: N[];\n    val zs;\n    val ws: Nope;\n    for (val i of ms) {\n      xs collect one(i);\n      xs collect { id: \"d\" };\n      ys collect one(i);\n      ys collect { n: \"x\" };\n      zs collect none;\n      zs collect { id: \"c\" };\n      zs collect \"a\";\n      zs collect lit(i);\n      zs collect \"b\";\n      zs collect one(i);\n      ws collect one(i);\n      p collect other(i);\n      p collect one(i);\n    }\n  }\n}\n"), marks(&[(MISSING, "Nope"), ("TYPE_REQ16", "one(i)"), ("TYPE_REQ16", "{ id: \"d\" }"), ("TYPE_REQ16", "one(i)"), ("TYPE_REQ4", "\"x\""), ("TYPE_REQ23", "none"), ("TYPE_REQ7", "{ id: \"c\" }"), ("TYPE_REQ16", "lit(i)"), ("TYPE_REQ16", "one(i)"), ("TYPE_REQ16", "other(i)")]));
            },
        );
    t.case(
            "`for` の `of`: 型の決まらない並びは TYPE_REQ7。並びでない型の値は TYPE_REQ16（省略できる並びも）。型を持たない値は、診断にしない",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { n: int; }\n  model Box { m: M; e: Email; }\n  scalar Email extends string;\n  union Word { Any: string; Fixed: \"x\"; }\n  classify K of M { A; B; }\n  fn one(m: M): M;\n  fn other(m: M): N;\n  fn maybe(m: M): M?;\n  fn log(m: M): void;\n  fn text(m: M): string;\n  fn lit(m: M): \"a\";\n  fn use(m: M?): void;\n  fn note(s: string): void;\n  fn count(n: int): void;\n  fn run(m: M, ms: M[], opt: M[]?): void {\n    for (val i of m) {\n      use(i);\n    }\n    for (val i of opt) {\n      use(m);\n    }\n    for (val i of []) {\n      use(m);\n    }\n    for (val i of nope) {\n      use(m);\n    }\n    for (val i of [m]) {\n      use(i);\n    }\n  }\n}\n"), marks(&[("TYPE_REQ16", "m"), ("TYPE_REQ16", "opt"), ("TYPE_REQ7", "[]"), ("RES_REQ1", "nope")]));
            },
        );
    t.case(
            "`??`: 左が、省略できる型でなければ TYPE_REQ22（位置は、左）。右が、左の中の型にも、その省略できる型にも当てはまらなければ TYPE_REQ22（位置は、右）。右の中も確かめる。左が型を持たなければ、診断にしない。並びは、外の左、中、外の右",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { n: int; }\n  model Box { m: M; e: Email; }\n  scalar Email extends string;\n  union Word { Any: string; Fixed: \"x\"; }\n  classify K of M { A; B; }\n  fn one(m: M): M;\n  fn other(m: M): N;\n  fn maybe(m: M): M?;\n  fn log(m: M): void;\n  fn text(m: M): string;\n  fn lit(m: M): \"a\";\n  fn use(m: M?): void;\n  fn note(s: string): void;\n  fn count(n: int): void;\n  fn run(s: string, o: string?, n: int?, m: M, om: M?, w: Word?): void {\n    note(s ?? \"x\");\n    count(n ?? \"x\");\n    val a = o ?? none;\n    val b = o ?? o ?? \"z\";\n    val c = s ?? n ?? \"x\";\n    val d = om ?? { id: 1 };\n    val e = nope ?? 1;\n    val f = w ?? \"x\";\n    val g = n ?? o ?? 1;\n  }\n}\n"), marks(&[("TYPE_REQ22", "s"), ("TYPE_REQ22", "\"x\""), ("TYPE_REQ22", "s"), ("TYPE_REQ22", "\"x\""), ("TYPE_REQ4", "1"), ("RES_REQ1", "nope"), ("TYPE_REQ19", "\"x\""), ("TYPE_REQ22", "1"), ("TYPE_REQ22", "o ?? 1")]));
            },
        );
    t.case(
            "分かれ道の、別々の道が入れる式も、書いた順に、最初のものと比べる。値の `match` のアームのブロックの中の診断は、一度だけ",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { n: int; }\n  model Box { m: M; e: Email; }\n  scalar Email extends string;\n  union Word { Any: string; Fixed: \"x\"; }\n  classify K of M { A; B; }\n  fn one(m: M): M;\n  fn other(m: M): N;\n  fn maybe(m: M): M?;\n  fn log(m: M): void;\n  fn text(m: M): string;\n  fn lit(m: M): \"a\";\n  fn use(m: M?): void;\n  fn note(s: string): void;\n  fn count(n: int): void;\n  fn run(m: M, a: M on K.A, b: M on K.B): void {\n    val x;\n    match (m by K) {\n      A => { x = a; };\n      B => { x = b; };\n    }\n    val y;\n    val r = match (m by K) {\n      A => { y = one(m); return one(m); };\n      B => { y = maybe(m); return one(m); };\n    };\n  }\n}\n"), marks(&[("TYPE_REQ16", "b"), ("TYPE_REQ16", "maybe(m)")]));
            },
        );
    t.case(
            "ほかの形: `throw` と、ブロックの `return` の本体を持つ `match`。値を入れる文と集める文の、型の決まらない並びと `match`。`for` の変数に入れる式。`match` の式の型と比べる。値を入れた後に集める。型を持たない名前に集める文と、代わりを含む型の `of` は、診断にしない。`for` の `of` と `return` の中の `??`",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { n: int; }\n  model Box { m: M; e: Email; }\n  scalar Email extends string;\n  union Word { Any: string; Fixed: \"x\"; }\n  classify K of M { A; B; }\n  fn one(m: M): M;\n  fn other(m: M): N;\n  fn maybe(m: M): M?;\n  fn log(m: M): void;\n  fn text(m: M): string;\n  fn lit(m: M): \"a\";\n  fn use(m: M?): void;\n  fn note(s: string): void;\n  fn count(n: int): void;\n  exception Lost(m: M);\n  classify G of string { Custom; Standard; }\n  fn run(m: M, ms: M[], o: M?, t: string on G.Custom, bad: Nope): M? {\n    val a = match (m by K) { A => { id: \"a\" }; B => throw Lost(m); };\n    val b = match (m by K) { A => { return { id: \"a\" }; }; B => { return none; }; };\n    val x;\n    x = [];\n    x = match (m by K) { A => { id: \"a\" }; B => none; };\n    val xs;\n    for (val i of ms) {\n      xs collect [];\n      i = other(m);\n    }\n    val y = match (m by K) { A => one(m); B => one(m); };\n    y = maybe(m);\n    val z = one(m);\n    z collect m;\n    try {\n      log(m);\n    } catch (e) {\n      e collect m;\n    }\n    for (val i of bad) {\n      log(m);\n    }\n    for (val i of [[]]) {\n      log(m);\n    }\n    val w = t ?? \"x\";\n    val v = bad ?? m;\n    for (val i of o ?? 1) {\n      log(m);\n    }\n    return o ?? 1;\n  }\n}\n"), marks(&[("RES_REQ1", "Nope"), ("TYPE_REQ7", "match (m by K) { A => { id: \"a\" }; B => throw Lost(m); }"), ("TYPE_REQ7", "match (m by K) { A => { return { id: \"a\" }; }; B => { return none; }; }"), ("TYPE_REQ7", "[]"), ("TYPE_REQ7", "match (m by K) { A => { id: \"a\" }; B => none; }"), ("TYPE_REQ7", "[]"), ("TYPE_REQ16", "other(m)"), ("TYPE_REQ16", "maybe(m)"), ("TYPE_REQ16", "m"), ("TYPE_REQ7", "[[]]"), ("TYPE_REQ22", "t"), ("TYPE_REQ22", "1"), ("TYPE_REQ16", "o ?? 1"), ("TYPE_REQ22", "1")]));
            },
        );
}

pub(super) fn analyzer_req76(t: &mut Suite) {
    t.case(
            "`match` の診断は TYPE_REQ8（位置は、`match` の式）: 型を持つ本体の型が、そろわない。値のない本体（`returns` を持たない op、効果、値を返さないブロック）と、ほかの本体が、混ざる（受ける側の型を持つ位置も）。リテラルの本体の型が、等しくない。値のない本体だけ、型を持たない本体、返らない本体、受ける側の型を持つ位置は、診断にしない",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { n: int; }\n  model Box { m: M; e: Email; }\n  scalar Email extends string;\n  union Word { Any: string; Fixed: \"x\"; }\n  classify K of M { A; B; }\n  fn one(m: M): M;\n  fn other(m: M): N;\n  fn maybe(m: M): M?;\n  fn log(m: M): void;\n  fn text(m: M): string;\n  fn lit(m: M): \"a\";\n  fn use(m: M?): void;\n  fn note(s: string): void;\n  fn count(n: int): void;\n  exception Stop;\n  fn fail(): never throws Stop;\n  fn bad(m: M): Nope;\n  classify K3 of M { P; Q; R; }\n  state rows: list<M>;\n  read fn first(): M? reads rows;\n  fn run(m: M): void {\n    val a = match (m by K) { A => one(m); B => other(m); };\n    val b = match (m by K) { A => one(m); B => log(m); };\n    val c = match (m by K) { A => 1; B => \"x\"; };\n    val d = match (m by K) { A => none; B => log(m); };\n    val e = match (m by K) { A => log(m); B => log(m); };\n    val f = match (m by K) { A => one(m); B => nope(m); };\n    val g = match (m by K) { A => one(m); B => { log(m); }; };\n    val h: M = match (m by K) { A => one(m); B => log(m); };\n    val i: M? = match (m by K) { A => one(m); B => maybe(m); };\n    val j = match (m by K) { A => one(m); B => fail(); };\n    val k = match (m by K) { A => 1; B => 1; };\n    val l: N = match (m by K) { A => other(m); B => other(m); };\n    val n = match (m by K3) { P => one(m); Q => other(m); R => nope(m); };\n    val o: M = match (m by K) { A => 1; B => log(m); };\n    val p = match (m by K) { A => one(m); B => bad(m); };\n    val q = match (m by K) { A => one(m); B => { return log(m); }; };\n    val r = match (m by K) { A => one(m); B => rows.post(m); };\n    val s = match (m by K) { A => first(); B => maybe(m); };\n    val t = match (m by K) { A => []; B => log(m); };\n    val u;\n    u = match (m by K) { A => one(m); B => log(m); };\n    val us;\n    us collect match (m by K) { A => one(m); B => log(m); };\n    val v = match (m by K) { A => { note(1); return one(m); }; B => log(m); };\n  }\n}\n"), marks(&[("RES_REQ1", "Nope"), ("TYPE_REQ8", "match (m by K) { A => one(m); B => other(m); }"), ("TYPE_REQ8", "match (m by K) { A => one(m); B => log(m); }"), ("TYPE_REQ8", "match (m by K) { A => 1; B => \"x\"; }"), ("TYPE_REQ8", "match (m by K) { A => none; B => log(m); }"), ("WIRE_REQ2", "match (m by K) { A => log(m); B => log(m); }"), ("RES_REQ1", "nope"), ("TYPE_REQ8", "match (m by K) { A => one(m); B => { log(m); }; }"), ("TYPE_REQ8", "match (m by K) { A => one(m); B => log(m); }"), ("RES_REQ1", "nope"), ("TYPE_REQ8", "match (m by K) { A => 1; B => log(m); }"), ("TYPE_REQ8", "1"), ("TYPE_REQ8", "match (m by K) { A => one(m); B => { return log(m); }; }"), ("WIRE_REQ2", "log(m)"), ("TYPE_REQ8", "match (m by K) { A => one(m); B => rows.post(m); }"), ("TYPE_REQ8", "match (m by K) { A => []; B => log(m); }"), ("TYPE_REQ8", "match (m by K) { A => one(m); B => log(m); }"), ("TYPE_REQ8", "match (m by K) { A => one(m); B => log(m); }"), ("TYPE_REQ8", "match (m by K) { A => { note(1); return one(m); }; B => log(m); }"), ("TYPE_REQ4", "1")]));
            },
        );
    t.case(
            "アームの本体は、受ける側の型（位置の型。なければ、式の型）に当てはめる: 外れれば TYPE_REQ8、scalar の位置の、リテラルは TYPE_REQ1。レコードは、中を確かめる。`none` の本体も、ブロックの `return` の式も、呼び出しも。中の `match` は、そのアームの本体を、外と同じ受ける側の型で確かめる",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; }\n  model N { n: int; }\n  model Box { m: M; e: Email; }\n  scalar Email extends string;\n  union Word { Any: string; Fixed: \"x\"; }\n  classify K of M { A; B; }\n  fn one(m: M): M;\n  fn other(m: M): N;\n  fn maybe(m: M): M?;\n  fn log(m: M): void;\n  fn text(m: M): string;\n  fn lit(m: M): \"a\";\n  fn use(m: M?): void;\n  fn note(s: string): void;\n  fn count(n: int): void;\n  fn run(m: M, e: Email): M {\n    val a = match (m by K) { A => one(m); B => 1; };\n    val b = match (m by K) { A => e; B => \"x\"; };\n    val c = match (m by K) { A => one(m); B => { zz: 1 }; };\n    val d = match (m by K) { A => { return [m]; }; B => { return [none]; }; };\n    val f: N = match (m by K) { A => one(m); B => { return other(m); }; };\n    val g: M? = match (m by K) { A => { id: 1 }; B => none; };\n    val h: M = match (m by K) { A => one(m); B => { return match (m by K) { A => 1; B => other(m); }; }; };\n    val i = match (m by K) { A => one(m); B => { return match (m by K) { A => 1; B => 2; }; }; };\n    val j: N = match (m by K) { A => other(m); B => { return one(m); }; };\n    val k = match (m by K) { A => text(m); B => { return match (m by K) { A => e; B => \"x\"; }; }; };\n    val l: Email = match (m by K) { A => e; B => text(m); };\n    val n: Email? = match (m by K) { A => e; B => \"x\"; };\n    val o: Word = match (m by K) { A => text(m); B => \"x\"; };\n    val p: M = match (m by K) { A => one(m); B => none; };\n    val q: M = match (m by K) { A => one(m); B => { return none; }; };\n    val r: M? = match (m by K) { A => one(m); B => none; };\n    return match (m by K) { A => other(m); B => { id: \"a\" }; };\n  }\n}\n"), marks(&[("TYPE_REQ8", "1"), ("TYPE_REQ1", "\"x\""), ("TYPE_REQ5", "zz"), ("BIND_REQ4", "{ zz: 1 }"), ("TYPE_REQ8", "[none]"), ("TYPE_REQ8", "one(m)"), ("TYPE_REQ4", "1"), ("TYPE_REQ8", "1"), ("TYPE_REQ8", "other(m)"), ("TYPE_REQ8", "match (m by K) { A => one(m); B => { return match (m by K) { A => 1; B => 2; }; }; }"), ("TYPE_REQ8", "one(m)"), ("TYPE_REQ1", "text(m)"), ("TYPE_REQ1", "\"x\""), ("TYPE_REQ19", "\"x\""), ("TYPE_REQ8", "none"), ("TYPE_REQ8", "none"), ("TYPE_REQ8", "other(m)")]));
            },
        );
}

pub(super) fn analyzer_req77(t: &mut Suite) {
    t.case(
            "`unknown` を書けない位置は TYPE_REQ20（位置は、型の式の最初の字句）: `ambient` でない scalar の元、型の式一つの classify の対象、union のアームの型。`?` と `nullable`、`single` の付いたものも。並びと、その場で書いた model の中と、ほかの位置は、診断にしない。`ambient` の scalar の元と、名前だけでない元は TYPE_REQ9。対象を二つ以上書いた classify は、見ない",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; x: unknown; y: unknown?; }\n  scalar R1 extends unknown;\n  scalar R2 extends string;\n  ambient scalar R3 extends unknown;\n  scalar R5 extends unknown?;\n  classify C1 of unknown { A; B; }\n  classify C2 of unknown? { A; B; }\n  classify C3 of nullable<unknown> { A; B; }\n  classify C4 of single<unknown> { A; B; }\n  classify C5 of unknown[] { A; B; }\n  classify C6 of unknown, s { A; B; }\n  union U1 { T: string; O: unknown; P: unknown?; }\n  union U2 { T: string; O: unknown[]; P: { x: unknown; }; }\n  state s: nullable<unknown>;\n  exception E(x: unknown);\n  fn f(x: unknown): unknown;\n}\nnamespace b {\n  union V { T: string; O: unknown; }\n}\n"), marks(&[("TYPE_REQ9", "unknown"), ("TYPE_REQ9", "unknown"), ("TYPE_REQ20", "unknown"), ("TYPE_REQ20", "unknown"), ("TYPE_REQ20", "unknown"), ("TYPE_REQ20", "nullable"), ("TYPE_REQ20", "single"), ("TYPE_REQ20", "unknown"), ("TYPE_REQ20", "unknown"), ("TYPE_REQ20", "unknown"), ("CLS_REQ3", "unknown")]));
            },
        );
}

pub(super) fn analyzer_req78(t: &mut Suite) {
    t.case(
            "ambient の型を書けない位置は TYPE_REQ24（位置は、型の式の最初の字句）: model のフィールド、`override`、インデックスの値、その場で書いた model のフィールド、state、union のアーム、例外の引数、型の式一つの classify の対象。`?`、`[]`、`list`、`on` の中も。op の引数と戻り値、ambient の値、デコレータの引数、op を対象にした classify、代わりを含む型、同じ名前の、前の宣言が `ambient` の scalar でない名前は、診断にしない",
            || {
                assert_eq!(marked("namespace a {\n  ambient scalar Tree;\n  ambient scalar Leaf extends Tree;\n  scalar S extends string;\n  model M { id: string; t: Tree; o: Tree?; l: list<Tree?>; s: S; n: Nope; }\n  model I { [k: string]: Leaf; }\n  model D extends M { override t: Leaf; }\n  model C { c: Tree on KT.A; }\n  classify KT of Tree { A; B; }\n  classify KL of Tree[] { A; B; }\n  fn g(): Tree;\n  classify KG of g { A; B; }\n  state s1: list<Tree>;\n  state s2: Tree?;\n  state s3: list<M>;\n  union U { A: Tree; B: { t: Tree[]; }; C: M; }\n  exception E(t: Tree, m: M);\n  fn h(t: Tree, ts: Tree[]): Tree?;\n  ambient root: Tree;\n  decorator fn d(t: Tree);\n  scalar Dup extends string;\n  ambient scalar Dup;\n  model X { d: Dup; }\n  model Dup2 { id: string; }\n  ambient scalar Dup2;\n  model Y { d: Dup2; }\n}\n"), marks(&[("RES_REQ6", "Dup"), ("RES_REQ6", "Dup2"), ("RES_REQ1", "Nope"), ("TYPE_REQ24", "Tree"), ("TYPE_REQ24", "Tree"), ("TYPE_REQ24", "list"), ("TYPE_REQ24", "Leaf"), ("TYPE_REQ24", "Leaf"), ("TYPE_REQ24", "Tree"), ("TYPE_REQ24", "Tree"), ("TYPE_REQ24", "Tree"), ("TYPE_REQ24", "list"), ("TYPE_REQ24", "Tree"), ("TYPE_REQ24", "Tree"), ("TYPE_REQ24", "Tree"), ("TYPE_REQ24", "Tree")]));
            },
        );
}

pub(super) fn analyzer_req79(t: &mut Suite) {
    t.case(
            "`extends` を辿った先が、代わりに写る model は、どの名前の要素も辿れる。書いたフィールドの先は、診断にする",
            || {
                assert_eq!(marked("namespace a {\n  model D extends Lost { extra: int; }\n  model Deep extends D { more: int; }\n  fn plain(x: string);\n  fn f(d: Deep?) {\n    plain(d.zip.zap);\n    plain(d.extra.y);\n  }\n}\n"), marks(&[("RES_REQ1", "Lost"), ("RES_REQ3", "y")]));
            },
        );
    t.case(
            "辿れない要素は RES_REQ3（位置は、辿れない最初の要素。値一つにつき、一つ）: model にないフィールド、model でない型（核の型、並び、scalar、union、インデックスの model、`unknown`、ambient の型）の先。省略できる model と、絞り込んだ型は、中の model から辿る。state と ambient の値、型を決めた `val` も",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; sub: N; opt: N?; subs: N[]; bad: Nope; }\n  model N { n: int; }\n  model Idx { [k: string]: N; }\n  scalar Email extends string;\n  ambient scalar Tree;\n  union U { One: M; Two: N; }\n  classify K of M { A; B; }\n  classify W of U { IsM: U as M; IsN: U as N; }\n  exception Lost(m: M);\n  exception Gone(m: M);\n  exception Odd(m: N);\n  exception Away(m: M);\n  classify Why of any exception { L: any exception as Lost | Gone; O: any exception as Away | Odd; Rest: any exception as else; }\n  state rows: list<M>;\n  state cur: nullable<M>;\n  ambient root: M;\n  fn one(m: M): M;\n  fn bad(): Nope;\n  fn raw(): unknown;\n  fn tree(): Tree;\n  fn take(x: unknown): void;\n  fn takeO(x: unknown?): void;\n  fn three(a: unknown, s: string, b: unknown): void;\n  fn run(m: M, mo: M?, ms: M[], e: Email, u: U, i: Idx, ka: M on K.A): void {\n    take(m.sub.n);\n    takeO(mo.sub.n);\n    takeO(m.opt.n);\n    take(m.zz);\n    take(m.sub.zz);\n    take(m.id.zz);\n    take(m.zz.yy);\n    take(mo.zz);\n    take(ms.id);\n    take(e.zz);\n    take(u.id);\n    take(i.k);\n    take(ka.zz);\n    take(m.subs.n);\n    take(m.opt.zz);\n    takeO(cur.id);\n    take(cur.zz);\n    take(rows.zz);\n    take(a.rows.zz);\n    take(root.sub.n);\n    take(root.sub.zz);\n    val w = one(m);\n    take(w.zz);\n    val r = raw();\n    take(r.name);\n    val t = tree();\n    take(t.id);\n  }\n}\n"), marks(&[("RES_REQ1", "Nope"), ("RES_REQ1", "Nope"), ("RES_REQ3", "zz"), ("RES_REQ3", "zz"), ("RES_REQ3", "zz"), ("RES_REQ3", "zz"), ("RES_REQ3", "zz"), ("RES_REQ3", "id"), ("RES_REQ3", "zz"), ("RES_REQ3", "id"), ("RES_REQ3", "k"), ("RES_REQ3", "zz"), ("RES_REQ3", "n"), ("RES_REQ3", "zz"), ("RES_REQ3", "zz"), ("RES_REQ3", "zz"), ("RES_REQ3", "zz"), ("RES_REQ3", "zz"), ("RES_REQ3", "zz"), ("RES_REQ3", "name"), ("RES_REQ3", "id")]));
            },
        );
    t.case(
            "どの位置の値も見る: レコードの項目、並びの要素、`??` の左と右、`val`、`for` の `of`、`match` の対象、`return`。アームの中は、絞り込んだ型から辿る。受けた例外は、形の型から辿る。辿れない要素の診断は、その値を中に持つ値と式の診断の前（`match` の対象も）。`for` の変数と、対象より長い要素の絞り込みも。診断にしない: 型を持たない名前、代わりを含む型の先。受けた例外の、型の決まらない値は、`WIRE_REQ16`",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; sub: N; opt: N?; subs: N[]; bad: Nope; }\n  model N { n: int; }\n  model Idx { [k: string]: N; }\n  scalar Email extends string;\n  ambient scalar Tree;\n  union U { One: M; Two: N; }\n  classify K of M { A; B; }\n  classify W of U { IsM: U as M; IsN: U as N; }\n  exception Lost(m: M);\n  exception Gone(m: M);\n  exception Odd(m: N);\n  exception Away(m: M);\n  classify Why of any exception { L: any exception as Lost | Gone; O: any exception as Away | Odd; Rest: any exception as else; }\n  state rows: list<M>;\n  state cur: nullable<M>;\n  ambient root: M;\n  fn one(m: M): M;\n  fn bad(): Nope;\n  fn raw(): unknown;\n  fn tree(): Tree;\n  fn take(x: unknown): void;\n  fn takeO(x: unknown?): void;\n  fn three(a: unknown, s: string, b: unknown): void;\n  fn run(m: M, u: U, x: Nope): int {\n    take({ a: m.zz });\n    take([m.zz]);\n    take(m.zz ?? m.yy);\n    val y = m.zz;\n    for (val q of m.zz) {\n      take(q);\n    }\n    match (m.zz by K) {\n      A => none;\n      B => none;\n    };\n    match (u by W) {\n      IsM => take(u.id);\n      IsN => take(u.id);\n    };\n    take(x.zz);\n    take(m.bad.zz);\n    val v = bad();\n    take(v.zz);\n    take(y.zz);\n    try {\n      take(m);\n    } catch (ex by Why) {\n      L => take(ex.m.zz);\n      O => take(ex.m.zz);\n      Rest => take(ex.m.zz);\n    }\n    try {\n      take(m);\n    } catch (ex) {\n      match (ex by Why) {\n        L => take(ex.nope.zz);\n        O => none;\n        Rest => none;\n      };\n      take(ex.m.zz);\n    }\n    three(m.zz, 1, m.yy);\n    val k = match (m.zz by K) { A => 1; B => \"s\"; };\n    match (m.opt by nullable) {\n      Some => take(m.opt.zz);\n      None => take(m.opt.zz);\n    };\n    for (val each of m.subs) {\n      take(each.zz);\n    }\n    return m.zz;\n  }\n}\n"), marks(&[("RES_REQ1", "Nope"), ("RES_REQ1", "Nope"), ("RES_REQ1", "Nope"), ("RES_REQ3", "zz"), ("TYPE_REQ4", "{ a: m.zz }"), ("RES_REQ3", "zz"), ("TYPE_REQ4", "[m.zz]"), ("RES_REQ3", "zz"), ("RES_REQ3", "yy"), ("RES_REQ3", "zz"), ("RES_REQ3", "zz"), ("RES_REQ3", "zz"), ("RES_REQ3", "id"), ("RES_REQ3", "zz"), ("WIRE_REQ16", "ex.m.zz"), ("WIRE_REQ16", "ex.m.zz"), ("WIRE_REQ16", "ex.nope.zz"), ("WIRE_REQ16", "ex.m.zz"), ("RES_REQ3", "zz"), ("TYPE_REQ4", "1"), ("RES_REQ3", "yy"), ("RES_REQ3", "zz"), ("TYPE_REQ8", "match (m.zz by K) { A => 1; B => \"s\"; }"), ("RES_REQ3", "zz"), ("RES_REQ3", "zz"), ("RES_REQ3", "zz"), ("RES_REQ3", "zz")]));
            },
        );
}

pub(super) fn analyzer_req80(t: &mut Suite) {
    t.case(
            "`as` を書かなければ、`row` を持たない。`as else` は、`classify` と `to` を持たない。`as C.K` の `to` は、最後の要素。`classify` は、`C` が、行の分類（対象が、`element` か、その省略できる型の classify。別の名前空間、名前空間から書いた名前も）を指し、`K` が、そのケースなら、その classify。ほかは、代わり: ケースでない `K`、別の型の分類、op の分類、状態の分類、例外の分類、classify を指さない `C`（ない名前、名前空間、model、先頭でない同じ名前の classify、頭に誤りのある classify）、対象が、代わりの分類、state が、代わりのとき",
            || {
                let got = ir("namespace a {\n  model Order { id: string; }\n  model Job { id: string; }\n  state orders: list<Order>;\n  state draft: nullable<Order>;\n  fn find(): Order?;\n  classify Stage of Order { Draft; Accepted; }\n  classify Life of Order? { Open: Order? as Order; Absent: Order? as none; }\n  classify Progress of Job { Queued; Done; }\n  classify Hit of find { Found: find as Order; Missing: find as else; }\n  classify Fill of orders { Some; None; }\n  exception Failed;\n  classify Why of any exception { Soft: any exception as Failed; Rest: any exception as else; }\n  classify Twice of Order { A; }\n  model Twice { id: string; }\n  model First { id: string; }\n  classify First of Order { A; }\n  classify Lost of Nope { A; }\n  effect fn plain(order: Order): effects orders.put;\n  effect fn other(order: Order): effects orders.put as else;\n  effect fn into(order: Order): effects orders.post as Stage.Accepted;\n  effect fn far(order: Order): effects draft.post as b.Kind.Fresh;\n  effect fn full(order: Order): effects orders.delete as a.Stage.Draft;\n  effect fn alive(order: Order): effects orders.put as Life.Open;\n  effect fn twice(order: Order): effects orders.put as Twice.A;\n  effect fn stray(order: Order): effects orders.put as Stage.Nope;\n  effect fn wrong(order: Order): effects orders.put as Progress.Done;\n  effect fn hit(order: Order): effects orders.put as Hit.Found;\n  effect fn filled(order: Order): effects orders.put as Fill.Some;\n  effect fn raised(order: Order): effects orders.put as Why.Soft;\n  effect fn lost(order: Order): effects orders.put as Nope.X;\n  effect fn shaped(order: Order): effects orders.put as Order.X;\n  effect fn first(order: Order): effects orders.put as First.A;\n  effect fn space(order: Order): effects orders.put as a.X;\n  effect fn holed(order: Order): effects orders.put as Lost.A;\n  effect fn nowhere(order: Order): effects nope.put as Stage.Draft;\n  classify Broken Order { A; }\n  effect fn broken(order: Order): effects orders.put as Broken.A;\n}\nnamespace b {\n  classify Kind of a.Order { Fresh; Old; }\n}\n");
                let missing = |to| Some(row("order", Some(("$missing:classify", to))));
                assert_eq!(
                    rows(&got, "a"),
                    [
                        ("a.plain", None),
                        ("a.other", Some(row("order", None))),
                        ("a.into", Some(row("order", Some(("a.Stage", "Accepted"))))),
                        ("a.far", Some(row("order", Some(("b.Kind", "Fresh"))))),
                        ("a.full", Some(row("order", Some(("a.Stage", "Draft"))))),
                        ("a.alive", Some(row("order", Some(("a.Life", "Open"))))),
                        ("a.twice", Some(row("order", Some(("a.Twice", "A"))))),
                        ("a.stray", missing("Nope")),
                        ("a.wrong", missing("Done")),
                        ("a.hit", missing("Found")),
                        ("a.filled", missing("Some")),
                        ("a.raised", missing("Soft")),
                        ("a.lost", missing("X")),
                        ("a.shaped", missing("X")),
                        ("a.first", missing("A")),
                        ("a.space", missing("X")),
                        ("a.holed", missing("A")),
                        (
                            "a.nowhere",
                            Some(row("$missing:param", Some(("$missing:classify", "Draft"))))
                        ),
                        ("a.broken", missing("A")),
                    ]
                );
            },
        );
    t.case(
            "`param` は、型が、state の `element` か、それを絞り込んだ型の、ただ一つの引数（model でない `element`、`single` の state、絞り込んだ型の `element`、先頭の同じ名前の state も）。そういう引数が、ないか、二つ以上なら、代わり: 並び、省略できる型、別の型、代わりの型の引数（`element` も、代わりの型のときも）、別のケースに絞り込んだ型の引数は、数えない。state が、代わりのときも",
            || {
                let got = ir("namespace a {\n  model Order { id: string; }\n  model Job { id: string; }\n  state orders: list<Order>;\n  state one: single<Order>;\n  state tags: list<string>;\n  state both: list<Order>;\n  state both: list<Job>;\n  classify Stage of Order { Draft; Accepted; }\n  classify Life of Order? { Open: Order? as Order; Absent: Order? as none; }\n  effect fn narrowed(reason: string, order: Order on Stage.Draft | Stage.Accepted): effects orders.put as Stage.Accepted;\n  effect fn alive(order: Order on Life.Open): effects orders.put as else;\n  effect fn zero(id: string): effects orders.put as else;\n  effect fn two(before: Order, after: Order on Stage.Draft): effects orders.put as else;\n  effect fn many(changed: Order[]): effects orders.put as else;\n  effect fn maybe(order: Order?): effects orders.put as else;\n  effect fn wrong(job: Job): effects orders.put as else;\n  effect fn text(n: int, tag: string): effects tags.put as else;\n  effect fn lone(order: Order): effects one.put as else;\n  effect fn nowhere(order: Order): effects nope.put as else;\n  effect fn untyped(order: Nope): effects orders.put as else;\n  effect fn leading(job: Job, order: Order): effects both.put as else;\n  state bad: list<Nope>;\n  effect fn unknown2(x: Nope): effects bad.put as else;\n  effect fn unknown3(x: Nope on Stage.Draft): effects bad.put as else;\n  state drafts: list<Order on Stage.Draft>;\n  effect fn kept(order: Order, draft: Order on Stage.Draft): effects drafts.put as else;\n  effect fn off(order: Order on Stage.Accepted): effects drafts.put as else;\n}\n");
                let params: Vec<(&str, String)> = rows(&got, "a")
                    .into_iter()
                    .map(|(name, row)| (name, row.expect("row").param))
                    .collect();
                assert_eq!(
                    params,
                    [
                        ("a.narrowed", "order"),
                        ("a.alive", "order"),
                        ("a.zero", "$missing:param"),
                        ("a.two", "$missing:param"),
                        ("a.many", "$missing:param"),
                        ("a.maybe", "$missing:param"),
                        ("a.wrong", "$missing:param"),
                        ("a.text", "tag"),
                        ("a.lone", "order"),
                        ("a.nowhere", "$missing:param"),
                        ("a.untyped", "$missing:param"),
                        ("a.leading", "order"),
                        ("a.unknown2", "$missing:param"),
                        ("a.unknown3", "$missing:param"),
                        ("a.kept", "draft"),
                        ("a.off", "$missing:param"),
                    ]
                    .map(|(name, param)| (name, param.to_string()))
                );
            },
        );
}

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

pub(super) fn analyzer_req82(t: &mut Suite) {
    t.case(
            "配線の本体の `val` の型の式の、宣言の先を辿る名前と、`on` の後ろのケースも、同じ",
            || {
                assert_diagnostics(
                    "model M { id: string; }\nclassify K of M { A; B; }\nunion U { X: M; Y: string; }\nfn f() {\n  val q: M.id;\n  val r: M on K.Q;\n  val t: U.X;\n  val v: M on K.A;\n}\n",
                    &[spans(REACH, 5, 12, 2), spans(REACH, 6, 17, 1), at(REJECTED, "U.X")],
                );
            },
        );
    t.case(
            "型の式、節、`extends` の先、名前だけの union のメンバー、デコレータの適用: 辿れない要素は RES_REQ3（位置は、辿れない、最初の要素。二つ目から後ろの要素は、辿れない）。辿れる要素一つは RES_REQ4（位置は、名前の全体）",
            || {
                assert_eq!(
                    marked("namespace o {\n  model P { id: string; }\n  state os: list<P>;\n  classify OPhase of os { Idle; Busy; }\n  fn og(): void;\n}\nnamespace a {\n  model M { x: string; }\n  scalar S extends string;\n  exception E;\n  union V { Ready: M; }\n  state s: list<M>;\n  classify C of M { A; B; }\n  classify Stock of s { None; Some; }\n  classify Failure of any exception { Soft: any exception as E; Rest: any exception as else; }\n  fn plain(): void;\n  fn t1(): S.foo;\n  fn t2(): M.x;\n  fn t3(): V.Ready;\n  fn t4(): E.x;\n  fn t5(): s.post;\n  fn t6(): C.A;\n  fn t7(): o.P.id;\n  fn t8(): M.x.y;\n  fn t9(): V.Ready.x;\n  fn t10(): V.Nope;\n  fn k1(): void reads M.x { }\n  fn k2(): void reads s.post { }\n  fn k3(): void throws E.x;\n  model X extends M.x { }\n  union W { E.x; }\n  @M.x\n  fn k4(): void;\n}\n"),
                    marks(&[("RES_REQ3", "foo"), ("RES_REQ3", "x"), ("RES_REQ4", "V.Ready"), ("RES_REQ3", "x"), ("RES_REQ4", "s.post"), ("RES_REQ4", "C.A"), ("RES_REQ3", "id"), ("RES_REQ3", "x"), ("RES_REQ3", "x"), ("RES_REQ3", "Nope"), ("RES_REQ3", "x"), ("RES_REQ4", "s.post"), ("RES_REQ3", "x"), ("RES_REQ3", "x"), ("RES_REQ3", "x"), ("RES_REQ3", "x")])
                );
            },
        );
    t.case(
            "`on` の後ろのケース: 値か op を対象にした classify のケースは、診断にしない。classify にないケースと、ケースの先は RES_REQ3。状態の分類、例外の分類、union のアームは RES_REQ4",
            || {
                assert_eq!(
                    marked("namespace o {\n  model P { id: string; }\n  state os: list<P>;\n  classify OPhase of os { Idle; Busy; }\n  fn og(): void;\n}\nnamespace a {\n  model M { x: string; }\n  scalar S extends string;\n  exception E;\n  union V { Ready: M; }\n  state s: list<M>;\n  classify C of M { A; B; }\n  classify Stock of s { None; Some; }\n  classify Failure of any exception { Soft: any exception as E; Rest: any exception as else; }\n  fn plain(): void;\n  fn n0(m: M on C.A | C.B): void;\n  fn n1(m: M on C.Z): void;\n  fn n2(m: M on V.Ready): void;\n  fn n3(m: M on Stock.Some): void;\n  fn n4(m: M on Failure.Soft): void;\n  fn n5(m: M on M.x): void;\n  fn n6(m: M on C.A.B): void;\n  fn n7(m: M on Stock.Zzz): void;\n  fn n8(m: M on C.A | C.Z): void;\n}\n"),
                    marks(&[("RES_REQ3", "Z"), ("RES_REQ4", "V.Ready"), ("RES_REQ4", "Stock.Some"), ("RES_REQ4", "Failure.Soft"), ("RES_REQ3", "x"), ("RES_REQ3", "B"), ("RES_REQ3", "Zzz"), ("RES_REQ3", "Z")])
                );
            },
        );
    t.case(
            "効果の宛先 `effects S.op`: 別の名前空間の state は RES_REQ5（位置は、宣言の部分）。同じ名前空間の state は、診断にしない。state でない宣言の先は RES_REQ3。op の `effects` の節の state は、別の名前空間でも、診断にしない",
            || {
                assert_eq!(
                    marked("namespace o {\n  model P { id: string; }\n  state os: list<P>;\n  classify OPhase of os { Idle; Busy; }\n  fn og(): void;\n}\nnamespace a {\n  model M { x: string; }\n  scalar S extends string;\n  exception E;\n  union V { Ready: M; }\n  state s: list<M>;\n  classify C of M { A; B; }\n  classify Stock of s { None; Some; }\n  classify Failure of any exception { Soft: any exception as E; Rest: any exception as else; }\n  fn plain(): void;\n  effect fn e0(): effects s.post;\n  effect fn e1(): effects o.os.post;\n  effect fn e2(): effects M.put;\n  effect fn e3(): effects plain.post;\n  fn k1(): void effects s.post { e0(); }\n  fn k2(): void effects o.os.post { e0(); }\n  fn k3(): void effects M.put { e0(); }\n}\n"),
                    marks(&[("RES_REQ5", "o.os"), ("RES_REQ3", "put"), ("RES_REQ3", "post"), ("RES_REQ3", "put")])
                );
            },
        );
    t.case(
            "遷移の宛先 `effects X as A -> B`: 別の名前空間の state と、状態の分類は RES_REQ5（位置は、その名前）。同じ名前空間のものは、診断にしない。state の先は RES_REQ3",
            || {
                assert_eq!(
                    marked("namespace o {\n  model P { id: string; }\n  state os: list<P>;\n  classify OPhase of os { Idle; Busy; }\n  fn og(): void;\n}\nnamespace a {\n  model M { x: string; }\n  scalar S extends string;\n  exception E;\n  union V { Ready: M; }\n  state s: list<M>;\n  classify C of M { A; B; }\n  classify Stock of s { None; Some; }\n  classify Failure of any exception { Soft: any exception as E; Rest: any exception as else; }\n  fn plain(): void;\n  effect fn r0(): effects Stock as None -> Some;\n  effect fn r1(): effects s as Empty -> HasItems;\n  effect fn r2(): effects o.os as Empty -> HasItems;\n  effect fn r3(): effects o.OPhase as Idle -> Busy;\n  effect fn r4(): effects s.x as A -> B;\n}\n"),
                    marks(&[("RES_REQ5", "o.os"), ("RES_REQ5", "o.OPhase"), ("RES_REQ3", "x")])
                );
            },
        );
    t.case(
            "op の `calls` の節: 同じ名前空間の state の操作は、診断にしない。別の名前空間の state の操作は RES_REQ5（位置は、名前の全体）。辿れない要素は RES_REQ3。ケースとアームは RES_REQ4。`implicit calls` の節の state の操作は RES_REQ4",
            || {
                assert_eq!(
                    marked("namespace o {\n  model P { id: string; }\n  state os: list<P>;\n  classify OPhase of os { Idle; Busy; }\n  fn og(): void;\n}\nnamespace a {\n  model M { x: string; }\n  scalar S extends string;\n  exception E;\n  union V { Ready: M; }\n  state s: list<M>;\n  classify C of M { A; B; }\n  classify Stock of s { None; Some; }\n  classify Failure of any exception { Soft: any exception as E; Rest: any exception as else; }\n  fn plain(): void;\n  fn c0(): calls s.post, o.og;\n  fn c1(): calls o.os.post;\n  fn c2(): calls s.patch;\n  fn c3(): calls plain.x;\n  fn c4(): calls C.A, V.Ready;\n  decorator fn d1(): implicit calls s.post;\n}\n"),
                    marks(&[("RES_REQ5", "o.os.post"), ("RES_REQ3", "patch"), ("RES_REQ3", "x"), ("RES_REQ4", "C.A"), ("RES_REQ4", "V.Ready"), ("RES_REQ4", "s.post")])
                );
            },
        );
    t.case(
            "行の遷移の `as` の後ろの名前: classify の先の要素一つは、対象を問わず、その classify のケースでなくても、RES_REQ3 にも RES_REQ4 にもしない（STATE_REQ7 は、行の分類とケースの診断）。残りが、二つ以上なら RES_REQ3（位置は、辿れない、最初の要素: `C.A.B` の `B`、`C.Z.B` の `Z`）。classify でない宣言の、辿れない要素は RES_REQ3、辿れる要素は RES_REQ4",
            || {
                assert_eq!(
                    marked("namespace o {\n  model P { id: string; }\n  state os: list<P>;\n  classify OPhase of os { Idle; Busy; }\n  fn og(): void;\n}\nnamespace a {\n  model M { x: string; }\n  scalar S extends string;\n  exception E;\n  union V { Ready: M; }\n  state s: list<M>;\n  classify C of M { A; B; }\n  classify Stock of s { None; Some; }\n  classify Failure of any exception { Soft: any exception as E; Rest: any exception as else; }\n  fn plain(): void;\n  effect fn w1(m: M): effects s.post as C.A;\n  effect fn w2(m: M): effects s.post as Stock.Some;\n  effect fn w3(m: M): effects s.post as Failure.Soft;\n  effect fn w4(m: M): effects s.post as else;\n  effect fn w5(m: M): effects s.post as C.Z;\n  effect fn w9(m: M): effects s.post as C.Z.B;\n  effect fn w6(m: M): effects s.post as M.x;\n  effect fn w7(m: M): effects s.post as V.Ready;\n  effect fn w8(m: M): effects s.post as C.A.B;\n}\n"),
                    marks(&[("RES_REQ3", "Z"), ("RES_REQ3", "x"), ("RES_REQ4", "V.Ready"), ("RES_REQ3", "B"), ("STATE_REQ7", "Stock"), ("STATE_REQ7", "Failure"), ("STATE_REQ7", "Z")])
                );
            },
        );
    t.case(
            "宣言の部分が、頭に誤りのある宣言を指す名前は、診断にしない",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  classify Broken M { A; }\n  fn Odd(: void;\n  fn f(m: M on Broken.A): Broken.A;\n  fn g(): calls Odd.x;\n  effect fn e(): effects Odd.post;\n}\n")
                        .into_iter()
                        .filter(|(code, _)| code.starts_with("RES_"))
                        .collect::<Vec<_>>(),
                    marks(&[])
                );
            },
        );
    t.case(
            "名前空間の名前でもある、先頭の要素一つは、宣言の部分に、しない: 同じ名前の model の先を辿る RES_REQ3 に、ならない",
            || {
                assert_eq!(
                    marked("namespace c {\n  model T { id: string; }\n}\nnamespace a {\n  model c { id: string; }\n  fn f(): c.T;\n  fn g(): c.T.id;\n  fn h(): c.id;\n}\n"),
                    marks(&[("RES_REQ1", "c.id"), ("RES_REQ3", "id")])
                );
            },
        );
    t.case(
        "語彙のファイルに書いた名前も、診断にする",
        || {
            assert_with(
                &[],
                &[(
                    HTTP,
                    "namespace http {\n  model M { id: string; }\n  fn f(): M.id;\n}\n",
                )],
                &[in_file(spans(REACH, 3, 13, 2), HTTP)],
            );
        },
    );
    t.case(
            "見ない位置の名前は、診断にしない: `any effect on` の後ろ、デコレータの宣言の引数の型。その位置の型の式の、`on` の後ろのケースは、見る",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  state s: list<M>;\n  classify C of M { A; B; }\n  decorator fn d1(e: any effect on s.put);\n  decorator fn d2(m: M.id);\n  decorator fn d3(m: M on C.Z);\n}\n"),
                    marks(&[("RES_REQ3", "Z")])
                );
            },
        );
    t.case(
            "辿れる要素は、宣言の部分が指す宣言（同じ名前の宣言のうち、先頭に書いたもの）の、アームと、ケース: 名前だけのメンバーと、後ろに書いた宣言のものは、辿れない",
            || {
                let found = marked("namespace a {\n  model M { id: string; }\n  exception E;\n  union V { Ready: M; E; }\n  union V { Late: M; }\n  classify C of M { A; }\n  classify C of M { Z; }\n  fn f(a: V.E, b: V.Late, c: M on C.Z, d: M on C.A): void;\n}\n");
                let reached: Vec<_> = found
                    .into_iter()
                    .filter(|(code, _)| code == REACH)
                    .collect();
                assert_eq!(
                    reached,
                    marks(&[("RES_REQ3", "E"), ("RES_REQ3", "Late"), ("RES_REQ3", "Z")])
                );
            },
        );
    t.case(
        "仕様と語彙に、同じ名前の宣言があれば、辿れる要素は、仕様の宣言のもの",
        || {
            let found = parse_with(
                &[(
                    PATH,
                    "classify C of M { A; }\nmodel M { id: string; }\nfn f(m: M on C.Z): void;\n",
                )],
                &[(HTTP, "classify C of M { Z; }\n")],
            );
            let reached: Vec<_> = found.into_iter().filter(|d| d.code == REACH).collect();
            assert_matches("", reached, &[spans(REACH, 3, 16, 1)]);
        },
    );
    t.case(
            "ファイルの直下の state は、名前空間の中から見て、別の名前空間のもの",
            || {
                assert_eq!(
                    marked("state rows: list<string>;\neffect fn top(): effects rows.post;\nnamespace b {\n  effect fn e(): effects rows.post;\n  fn c(): calls rows.post;\n}\n"),
                    marks(&[("RES_REQ5", "rows"), ("RES_REQ5", "rows.post")])
                );
            },
        );
    t.case(
            "診断にしない名前: 効果の戻り値、型の式を二つ以上書いた classify の対象、ケースの `as` の前、scalar の `extends` の先の、形の中、アームと混ざった union の、名前だけのメンバー",
            || {
                let found = marked("namespace a {\n  model M { id: string; }\n  exception E;\n  state s: list<M>;\n  effect fn e(): M.id effects s.post;\n  classify K of M.id, s { A; }\n  classify L of M { A: M.id as M; }\n  scalar S extends M.id[];\n  union W { Ready: M; E.x; }\n}\n");
                let named: Vec<_> = found
                    .into_iter()
                    .filter(|(code, _)| code.starts_with("RES_"))
                    .collect();
                assert_eq!(named, marks(&[]));
            },
        );
}

pub(super) fn analyzer_req83(t: &mut Suite) {
    t.case(
            "型を一つ書いた引数に、リテラル: 当てはまらなければ TYPE_REQ4、scalar の引数は TYPE_REQ1、union の二つ以上のアームに当てはまれば TYPE_REQ19。省略できる引数は、省略できる型に当てはめる",
            || {
                assert_eq!(
                    marked("namespace a {\n  scalar Email extends string;\n  union Word { Any: string; Fixed: \"x\"; }\n  model M { id: string; }\n  decorator fn s(x: string);\n  decorator fn f(x: float);\n  decorator fn d(x: duration);\n  decorator fn e(x: Email);\n  decorator fn o(x: string?);\n  decorator fn w(x: Word);\n  decorator fn m(x: M);\n  @s(\"a\") @s(1) @f(1) @f(\"b\") @d(5s) @d(2) @e(\"c\") @o(\"e\") @o(3) @w(\"y\") @w(\"x\") @w(4) @m(\"g\")\n  fn t(): void;\n}\n"),
                    marks(&[("TYPE_REQ4", "1"), ("TYPE_REQ4", "\"b\""), ("TYPE_REQ4", "2"), ("TYPE_REQ1", "\"c\""), ("TYPE_REQ4", "3"), ("TYPE_REQ19", "\"x\""), ("TYPE_REQ4", "4"), ("TYPE_REQ4", "\"g\"")]),
                );
            },
        );
    t.case(
            "`[…]` の値: 並びの型に当てはまらなければ、`[` から `]` までが TYPE_REQ4。当てはまる並びは、中を確かめる（union のアームに入る並びも）",
            || {
                assert_eq!(
                    marked("namespace a {\n  union Word { Any: string; Fixed: \"x\"; }\n  decorator fn s(x: string);\n  decorator fn l(x: string[]);\n  decorator fn ws(x: Word[]);\n  union Mixed { Count: int; Items: Word[]; }\n  decorator fn mx(x: Mixed);\n  @l([\"a\"]) @l([]) @l(\"b\") @l([\"c\", 1]) @s([\"d\"]) @s([]) @ws([\"y\", \"x\"]) @mx([\"x\", \"z\"]) @mx(1)\n  fn t(): void;\n}\n"),
                    marks(&[("TYPE_REQ4", "\"b\""), ("TYPE_REQ4", "[\"c\", 1]"), ("TYPE_REQ4", "[\"d\"]"), ("TYPE_REQ4", "[]"), ("TYPE_REQ19", "\"x\""), ("TYPE_REQ19", "\"x\"")]),
                );
            },
        );
    t.case(
            "型を二つ以上書いた引数: 値が、どの型にも当てはまらなければ TYPE_REQ4。代わりを含む型があれば、診断にしない。省略できる引数は、どの型も、省略できる型にする",
            || {
                assert_eq!(
                    marked("namespace a {\n  decorator fn u(x: int | float);\n  decorator fn ul(x: int | string[]);\n  decorator fn uo(x: int | float?);\n  decorator fn bad(x: Nope | int);\n  @u(1) @u(1.5) @u(\"x\") @ul([\"a\"]) @ul([2]) @ul(3) @bad(\"z\") @uo(q) @uo(r)\n  fn t(q: int?, r: string): void;\n}\n"),
                    marks(&[(MISSING, "Nope"), ("TYPE_REQ4", "\"x\""), ("TYPE_REQ4", "[2]"), ("TYPE_REQ4", "r")]),
                );
            },
        );
    t.case(
            "`|` でつないだ値: 型の引数は TYPE_REQ4（位置は、最初の項から、最後の項まで）。名前だけの union を指す型があれば、受ける。並びの中では、型を持たない値",
            || {
                assert_eq!(
                    marked("namespace a {\n  exception E;\n  exception F;\n  union Errors { E; F; }\n  union Word { Any: string; Fixed: \"x\"; }\n  decorator fn s(x: string);\n  decorator fn w(x: Word);\n  decorator fn er(x: Errors);\n  decorator fn ser(x: string | Errors);\n  decorator fn oer(x: Errors?);\n  decorator fn l(x: string[]);\n  @s(E | F) @w(E | F | E) @er(E | F) @ser(F | E) @oer(E | F) @er(\"x\") @l([E | F])\n  fn t(): void;\n}\n"),
                    marks(&[("TYPE_REQ4", "E | F"), ("TYPE_REQ4", "E | F | E"), ("TYPE_REQ4", "\"x\"")]),
                );
            },
        );
    t.case(
            "`any` の引数: リテラルと `[…]` は TYPE_REQ4。`|` でつないだ値は、`exception` と `effect` のほかが TYPE_REQ4。名前は、診断にしない。残りの引数は、値ごとに受ける",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  exception E;\n  exception F;\n  state rows: M[];\n  effect fn add(): effects rows.post;\n  decorator fn ae(x: any exception);\n  decorator fn aef(x: any effect);\n  decorator fn ast(x: any state);\n  decorator fn am(x: any model);\n  decorator fn ra(...more: any exception);\n  @ae(\"x\") @ae([\"y\"]) @ae(5s) @ae(true) @ae(E | F) @ae(E) @ae(nope) @aef(add | add) @ast(rows | rows) @am(M | M) @ra(E, \"z\", [E], E | F)\n  fn t(): void;\n}\n"),
                    marks(&[("TYPE_REQ4", "\"x\""), ("TYPE_REQ4", "[\"y\"]"), ("TYPE_REQ4", "5s"), ("TYPE_REQ4", "true"), ("TYPE_REQ4", "rows | rows"), ("TYPE_REQ4", "M | M"), ("TYPE_REQ4", "\"z\""), ("TYPE_REQ4", "[E]")]),
                );
            },
        );
    t.case(
            "値に書いた、宣言の引数の名前は、その引数の型を持つ値: 引数に付けた適用でも。ほかの名前と、型が代わりを含む引数の名前は、型を持たない値",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  scalar Email extends string;\n  classify K of M { A; B; }\n  exception E;\n  decorator fn s(x: string);\n  decorator fn e(x: Email);\n  decorator fn o(x: string?);\n  decorator fn l(x: string[]);\n  decorator p(x: string) for param;\n  decorator tm(x: string) for model;\n  @s(p) @s(q) @e(q) @o(r) @s(r) @s(E) @s(nope) @s(K.A) @s(z) @l([q, p])\n  fn t(p: int, q: string, r: string?, z: Nope, @p(p) @p(q) last: string): void;\n  @tm(p) model M2 { }\n}\n"),
                    marks(&[(MISSING, "Nope"), ("TYPE_REQ4", "p"), ("TYPE_REQ1", "q"), ("TYPE_REQ4", "r"), ("TYPE_REQ4", "[q, p]"), ("TYPE_REQ4", "p")]),
                );
            },
        );
    t.case(
            "値を受ける宣言の引数: 名前を書いた引数は、同じ名前の引数。位置の引数は、同じ位置の引数か、残りの引数。受ける引数のない値（宣言にない名前、残りの引数の名前、多い位置の引数）の型は、見ない",
            || {
                assert_eq!(
                    marked("namespace a {\n  decorator fn two(x: string, y: int);\n  decorator fn r(x: string, ...more: int);\n  @two(y: \"a\", x: 1) @two(zz: 2, x: \"ok\") @two(\"b\", 3, 4) @r(\"c\", 5, \"d\", [6]) @r(more: \"s\", x: 8) @two(9)\n  fn t(): void;\n}\n"),
                    marks(&[("DEC_REQ11", "zz"), ("DEC_REQ11", "two"), ("DEC_REQ11", "4"), ("DEC_REQ11", "more"), ("DEC_REQ11", "two"), ("TYPE_REQ4", "\"a\""), ("TYPE_REQ4", "1"), ("TYPE_REQ4", "\"d\""), ("TYPE_REQ4", "[6]"), ("TYPE_REQ4", "8"), ("TYPE_REQ4", "9")]),
                );
            },
        );
    t.case(
            "適用を書ける、どの要素の前の適用も、見る: 宣言、フィールド、`override`、アームに、その場で書いた model のフィールド、ケース、引数。説明のコメントのタグは、見ない。並びは、宣言を書いた順で、宣言の中は、書いた順",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  decorator t(x: int) for model, field, case, classify, scalar, union, state, exception, effect, read, decorator;\n  decorator p(x: string) for param;\n  @t(\"c\") classify C2 of M { @t(\"d\") A; B; }\n  @t(\"u\") union U2 { X: { @t(\"in\") f: string; }; Y: M; }\n  @t(\"sc\") scalar S2 extends string;\n  @t(\"st\") state st2: M[];\n  @t(\"ex\") exception X2(@p(1) a: string);\n  @t(\"ef\") effect fn ef2(@p(2) a: string): effects st2.post;\n  @t(\"rd\") read fn rd2(@p(3) a: string): M[] reads st2;\n  @t(\"de\") decorator fn d2();\n  @t(\"m\") model D2 extends M { @t(\"fl\") extra: string; @t(\"ov\") override id: string; }\n  /** @a.t 文章 */\n  model Tagged { }\n}\n"),
                    marks(&[("TYPE_REQ4", "\"c\""), ("TYPE_REQ4", "\"d\""), ("TYPE_REQ4", "\"u\""), ("TYPE_REQ4", "\"in\""), ("TYPE_REQ4", "\"sc\""), ("TYPE_REQ4", "\"st\""), ("TYPE_REQ4", "\"ex\""), ("TYPE_REQ4", "1"), ("TYPE_REQ4", "\"ef\""), ("TYPE_REQ4", "2"), ("TYPE_REQ4", "\"rd\""), ("TYPE_REQ4", "3"), ("TYPE_REQ4", "\"de\""), ("TYPE_REQ4", "\"m\""), ("TYPE_REQ4", "\"fl\""), ("TYPE_REQ4", "\"ov\""), ("DEC_REQ25", "a.t")]),
                );
            },
        );
    t.case(
            "名前付きデコレータ: 宣言の `=` の後ろの適用の引数は、元の、先頭の宣言の引数に当てる。元が、名前付きデコレータなら、受ける宣言の引数がないので、型は、見ない。名前付きデコレータを指す適用に書いた引数の型も、見ない（同じ名前の `decorator fn` が後ろにあっても）",
            || {
                assert_eq!(
                    marked("namespace a {\n  decorator fn s(x: string);\n  decorator a1 = s(1);\n  decorator a2 = a1(2);\n  decorator a3 = s(\"ok\");\n  decorator a4 = nope(4);\n  decorator a5 = s(\"ok\");\n  decorator fn a5(x: int);\n  @a1(3) @a3 @a2 @a5(\"n\")\n  fn t(): void;\n}\n"),
                    marks(&[("RES_REQ6", "a5"), (MISSING, "nope"), ("DEC_REQ12", "a1"), ("DEC_REQ11", "3"), ("DEC_REQ11", "\"n\""), ("TYPE_REQ4", "1")]),
                );
            },
        );
    t.case(
            "ケースの絞りの違う、同じ名前の宣言（RES_REQ6）は、ケースの classify に当たる宣言の引数に当てる",
            || {
                assert_eq!(
                    marked("namespace a {\n  classify K of int { @c(\"x\") @c(1) Low; High; }\n  classify L of int { @c(\"y\") @c(2) Small; Large; }\n  decorator c(n: int) for case of K;\n  decorator c(s: string) for case of L;\n}\n"),
                    marks(&[("RES_REQ6", "c"), ("TYPE_REQ4", "\"x\""), ("TYPE_REQ4", "2")]),
                );
            },
        );
    t.case(
            "付け先ごとに重ねた宣言は、付けた要素の種類に当たる宣言の引数に当てる。指す宣言のない適用と、付け先の種類に当たらない適用は、見ない。修飾した名前の適用も、見る",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  state rows: M[];\n  decorator fn s(x: string);\n  decorator t(x: int) for model;\n  decorator t(x: string) for read;\n  @t(\"x\") @t(1) model T1 { id: string; }\n  @t(2) @t(\"y\") read fn rd(): M[] reads rows;\n  @nope(3) @a.s(4) fn f(): void;\n  @s(5) model T2 { }\n}\n"),
                    marks(&[(MISSING, "nope"), ("DEC_REQ1", "s"), ("TYPE_REQ4", "\"x\""), ("TYPE_REQ4", "2"), ("TYPE_REQ4", "4")]),
                );
            },
        );
    t.case(
            "診断は、配線の本体の診断の後ろ",
            || {
                assert_eq!(
                    marked("namespace a {\n  decorator fn s(x: string);\n  fn take(n: int): void;\n  @s(7) fn f(): void {\n    take(\"b\");\n  }\n}\n"),
                    marks(&[("TYPE_REQ4", "\"b\""), ("TYPE_REQ4", "7")]),
                );
            },
        );
    t.case("語彙のファイルの適用も、見る", || {
        assert_with(
            &[],
            &[(HTTP, "decorator fn vs(x: string);\n@vs(1) fn vf(): void;\n")],
            &[in_file(spans("TYPE_REQ4", 2, 5, 1), HTTP)],
        );
    });
}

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

pub(super) fn analyzer_req85(t: &mut Suite) {
    t.case(
            "`catch` の名前だけの値は、どの値の位置でも、当たる（値を省いたレコードの項目も）。位置は、その名前。`match` の対象、`throw` の名前、呼び出しの名前は、当たらない",
            || {
                assert_eq!(
                    marked("namespace a {\n  model Body { status: int; note: string; }\n  model Other { status: string; }\n  model Deep { body: Body; }\n  exception Missing(status: int);\n  exception Gone: Body { return { status: 410, note: \"gone\" }; }\n  exception Shaped(code: int): Body { return { status: code, note: \"n\" }; }\n  exception Wrong: Other { return { status: \"x\" }; }\n  exception Nested(body: Body);\n  exception Plain;\n  classify Lost of any exception { Found: any exception as Missing | Gone; Rest: any exception as else; }\n  classify Mixed of any exception { Found: any exception as Missing | Wrong; Rest: any exception as else; }\n  classify Bare of any exception { Found: any exception as Plain | Gone; Rest: any exception as else; }\n  classify Form of any exception { Found: any exception as Shaped; Deep: any exception as Nested; Rest: any exception as else; }\n  classify Kind of Body { A; B; }\n  fn send(): throws Missing, Gone, Shaped, Wrong, Nested, Plain;\n  fn use(code: int);\n  fn note(text: string);\n  fn two(text: string, code: int);\n  fn f(maybe: int?): int {\n    try {\n      send();\n    } catch (e) {\n      use(e);\n      val x = e;\n      val xs: int[] = [1, e];\n      val b: Body = { status: e, note: \"n\" };\n      for (val each of e) {\n        note(\"n\");\n      }\n      use(e ?? 1);\n      use(maybe ?? e);\n      val w: Held = { e };\n      e(1);\n      e.status(1);\n      match (e by Lost) {\n        Found => note(\"f\");\n        Rest => throw e;\n      };\n    }\n    return 1;\n  }\n  model Held { e: int; }\n}\n"),
                    marks(&[("WIRE_REQ16", "e"), ("WIRE_REQ16", "e"), ("WIRE_REQ16", "e"), ("WIRE_REQ16", "e"), ("WIRE_REQ16", "e"), ("WIRE_REQ16", "e"), ("WIRE_REQ16", "e"), ("WIRE_REQ16", "e")]),
                );
            },
        );
    t.case(
            "`throw` に引数を書いた、受けた例外は、当たる。位置は、`throw` の名前。引数の中の診断は、その後ろ",
            || {
                assert_eq!(
                    marked("namespace a {\n  model Body { status: int; note: string; }\n  model Other { status: string; }\n  model Deep { body: Body; }\n  exception Missing(status: int);\n  exception Gone: Body { return { status: 410, note: \"gone\" }; }\n  exception Shaped(code: int): Body { return { status: code, note: \"n\" }; }\n  exception Wrong: Other { return { status: \"x\" }; }\n  exception Nested(body: Body);\n  exception Plain;\n  classify Lost of any exception { Found: any exception as Missing | Gone; Rest: any exception as else; }\n  classify Mixed of any exception { Found: any exception as Missing | Wrong; Rest: any exception as else; }\n  classify Bare of any exception { Found: any exception as Plain | Gone; Rest: any exception as else; }\n  classify Form of any exception { Found: any exception as Shaped; Deep: any exception as Nested; Rest: any exception as else; }\n  classify Kind of Body { A; B; }\n  fn send(): throws Missing, Gone, Shaped, Wrong, Nested, Plain;\n  fn use(code: int);\n  fn note(text: string);\n  fn two(text: string, code: int);\n  fn f() {\n    try {\n      send();\n    } catch (e) {\n      throw e(1, nope);\n    }\n    try {\n      send();\n    } catch (e) {\n      throw e;\n    }\n  }\n}\n"),
                    marks(&[("WIRE_REQ16", "e"), ("RES_REQ1", "nope")]),
                );
            },
        );
    t.case(
            "受けた例外の値: `by` のない `catch`、残りのケースのアーム、形に持たない例外、型の等しくない例外は、当たる。位置は、名前の全体",
            || {
                assert_eq!(
                    marked("namespace a {\n  model Body { status: int; note: string; }\n  model Other { status: string; }\n  model Deep { body: Body; }\n  exception Missing(status: int);\n  exception Gone: Body { return { status: 410, note: \"gone\" }; }\n  exception Shaped(code: int): Body { return { status: code, note: \"n\" }; }\n  exception Wrong: Other { return { status: \"x\" }; }\n  exception Nested(body: Body);\n  exception Plain;\n  classify Lost of any exception { Found: any exception as Missing | Gone; Rest: any exception as else; }\n  classify Mixed of any exception { Found: any exception as Missing | Wrong; Rest: any exception as else; }\n  classify Bare of any exception { Found: any exception as Plain | Gone; Rest: any exception as else; }\n  classify Form of any exception { Found: any exception as Shaped; Deep: any exception as Nested; Rest: any exception as else; }\n  classify Kind of Body { A; B; }\n  fn send(): throws Missing, Gone, Shaped, Wrong, Nested, Plain;\n  fn use(code: int);\n  fn note(text: string);\n  fn two(text: string, code: int);\n  fn f() {\n    try {\n      send();\n    } catch (e) {\n      use(e.status);\n      throw e;\n    }\n    try {\n      send();\n    } catch (e by Lost) {\n      Found => { use(e.status); note(e.note); };\n      Rest => use(e.status);\n    }\n    try {\n      send();\n    } catch (e by Mixed) {\n      Found => use(e.status);\n      Rest => throw e;\n    }\n    try {\n      send();\n    } catch (e by Bare) {\n      Found => use(e.status);\n      Rest => throw e;\n    }\n  }\n}\n"),
                    marks(&[("WIRE_REQ16", "e.status"), ("WIRE_REQ16", "e.note"), ("WIRE_REQ16", "e.status"), ("WIRE_REQ16", "e.status"), ("WIRE_REQ16", "e.status")]),
                );
            },
        );
    t.case(
            "例外の形は、形を書いた例外では、その model のフィールド。受ける例外は、最も内側のアームが決める。先の要素が辿れないだけなら、当たらない",
            || {
                assert_eq!(
                    marked("namespace a {\n  model Body { status: int; note: string; }\n  model Other { status: string; }\n  model Deep { body: Body; }\n  exception Missing(status: int);\n  exception Gone: Body { return { status: 410, note: \"gone\" }; }\n  exception Shaped(code: int): Body { return { status: code, note: \"n\" }; }\n  exception Wrong: Other { return { status: \"x\" }; }\n  exception Nested(body: Body);\n  exception Plain;\n  classify Lost of any exception { Found: any exception as Missing | Gone; Rest: any exception as else; }\n  classify Mixed of any exception { Found: any exception as Missing | Wrong; Rest: any exception as else; }\n  classify Bare of any exception { Found: any exception as Plain | Gone; Rest: any exception as else; }\n  classify Form of any exception { Found: any exception as Shaped; Deep: any exception as Nested; Rest: any exception as else; }\n  classify Kind of Body { A; B; }\n  fn send(): throws Missing, Gone, Shaped, Wrong, Nested, Plain;\n  fn use(code: int);\n  fn note(text: string);\n  fn two(text: string, code: int);\n  fn f() {\n    try {\n      send();\n    } catch (e by Form) {\n      Found => { use(e.status); use(e.code); };\n      Deep => { use(e.body.status); use(e.body.zz); use(e.zz.status); };\n      Rest => {\n        match (e by Form) {\n          Found => use(e.status);\n          Deep, Rest => use(e.status);\n        };\n      };\n    }\n  }\n}\n"),
                    marks(&[("WIRE_REQ16", "e.code"), ("RES_REQ3", "zz"), ("WIRE_REQ16", "e.zz.status"), ("WIRE_REQ16", "e.status")]),
                );
            },
        );
    t.case(
            "見つからない分類、分類にないケースのアーム、代わりの例外か、形が model を指さない例外を受けるアームの中は、当たらない。例外の分類でない分類のアームの中は、当たる",
            || {
                assert_eq!(
                    marked("namespace a {\n  model Body { status: int; note: string; }\n  model Other { status: string; }\n  model Deep { body: Body; }\n  exception Missing(status: int);\n  exception Gone: Body { return { status: 410, note: \"gone\" }; }\n  exception Shaped(code: int): Body { return { status: code, note: \"n\" }; }\n  exception Wrong: Other { return { status: \"x\" }; }\n  exception Nested(body: Body);\n  exception Plain;\n  classify Lost of any exception { Found: any exception as Missing | Gone; Rest: any exception as else; }\n  classify Mixed of any exception { Found: any exception as Missing | Wrong; Rest: any exception as else; }\n  classify Bare of any exception { Found: any exception as Plain | Gone; Rest: any exception as else; }\n  classify Form of any exception { Found: any exception as Shaped; Deep: any exception as Nested; Rest: any exception as else; }\n  classify Kind of Body { A; B; }\n  fn send(): throws Missing, Gone, Shaped, Wrong, Nested, Plain;\n  fn use(code: int);\n  fn note(text: string);\n  fn two(text: string, code: int);\n  exception Odd: Nobody { return { status: 1 }; }\n  classify Loose of any exception { Found: any exception as Missing | Nope; Odd: any exception as Shaped | Odd; Rest: any exception as else; }\n  fn f() {\n    try {\n      send();\n    } catch (e) {\n      match (e by Nowhere) {\n        Found => use(e.status);\n        Rest => throw e;\n      };\n      match (e by Lost) {\n        Found => use(e.status);\n        Zzz => use(e.status);\n        Rest => throw e;\n      };\n      match (e by Loose) {\n        Found => use(e.status);\n        Odd => use(e.status);\n        Rest => throw e;\n      };\n      match (e by Kind) {\n        A => use(e.status);\n        B => throw e;\n      };\n    }\n  }\n}\n"),
                    marks(&[("RES_REQ1", "Nobody"), ("RES_REQ1", "Nope"), ("RES_REQ1", "Nowhere"), ("MATCH_REQ2", "Lost"), ("MATCH_REQ7", "Kind"), ("WIRE_REQ16", "e.status")]),
                );
            },
        );
    t.case(
            "診断の並びは、型の診断と合わせて、書いた順",
            || {
                assert_eq!(
                    marked("namespace a {\n  model Body { status: int; note: string; }\n  model Other { status: string; }\n  model Deep { body: Body; }\n  exception Missing(status: int);\n  exception Gone: Body { return { status: 410, note: \"gone\" }; }\n  exception Shaped(code: int): Body { return { status: code, note: \"n\" }; }\n  exception Wrong: Other { return { status: \"x\" }; }\n  exception Nested(body: Body);\n  exception Plain;\n  classify Lost of any exception { Found: any exception as Missing | Gone; Rest: any exception as else; }\n  classify Mixed of any exception { Found: any exception as Missing | Wrong; Rest: any exception as else; }\n  classify Bare of any exception { Found: any exception as Plain | Gone; Rest: any exception as else; }\n  classify Form of any exception { Found: any exception as Shaped; Deep: any exception as Nested; Rest: any exception as else; }\n  classify Kind of Body { A; B; }\n  fn send(): throws Missing, Gone, Shaped, Wrong, Nested, Plain;\n  fn use(code: int);\n  fn note(text: string);\n  fn two(text: string, code: int);\n  fn f() {\n    try {\n      send();\n    } catch (e by Lost) {\n      Found => two(e.status, e.note);\n      Rest => two(e.note, 1);\n    }\n  }\n}\n"),
                    marks(&[("TYPE_REQ4", "e.status"), ("WIRE_REQ16", "e.note"), ("WIRE_REQ16", "e.note")]),
                );
            },
        );
    t.case(
            "入れ子の `catch`: 名前の指す `catch` は、いちばん内側のもの。ほかの名前の `catch` と、値の `match` のアームは、受ける例外を変えない",
            || {
                assert_eq!(
                    marked("namespace a {\n  model Body { status: int; note: string; }\n  model Other { status: string; }\n  model Deep { body: Body; }\n  exception Missing(status: int);\n  exception Gone: Body { return { status: 410, note: \"gone\" }; }\n  exception Shaped(code: int): Body { return { status: code, note: \"n\" }; }\n  exception Wrong: Other { return { status: \"x\" }; }\n  exception Nested(body: Body);\n  exception Plain;\n  classify Lost of any exception { Found: any exception as Missing | Gone; Rest: any exception as else; }\n  classify Mixed of any exception { Found: any exception as Missing | Wrong; Rest: any exception as else; }\n  classify Bare of any exception { Found: any exception as Plain | Gone; Rest: any exception as else; }\n  classify Form of any exception { Found: any exception as Shaped; Deep: any exception as Nested; Rest: any exception as else; }\n  classify Kind of Body { A; B; }\n  fn send(): throws Missing, Gone, Shaped, Wrong, Nested, Plain;\n  fn use(code: int);\n  fn note(text: string);\n  fn two(text: string, code: int);\n  fn f(b: Body) {\n    try {\n      send();\n    } catch (e by Lost) {\n      Found => {\n        try {\n          send();\n        } catch (e) {\n          use(e.status);\n        }\n        try {\n          send();\n        } catch (g) {\n          use(e.status);\n          use(g.status);\n        }\n        match (b by Kind) {\n          A => use(e.status);\n          B => note(e.zz);\n        };\n      };\n      Rest => throw e;\n    }\n    try {\n      send();\n    } catch (e) {\n      match (b by Kind) {\n        A => use(e.status);\n        B => send();\n      };\n    }\n  }\n}\n"),
                    marks(&[("WIRE_REQ16", "e.status"), ("WIRE_REQ16", "g.status"), ("WIRE_REQ16", "e.zz"), ("WIRE_REQ16", "e.status")]),
                );
            },
        );
    t.case(
            "`else` のアーム: 受けるケースに、残りのケースがあれば、当たる。見つからない分類では、当たらない",
            || {
                assert_eq!(
                    marked("namespace a {\n  model Body { status: int; note: string; }\n  model Other { status: string; }\n  model Deep { body: Body; }\n  exception Missing(status: int);\n  exception Gone: Body { return { status: 410, note: \"gone\" }; }\n  exception Shaped(code: int): Body { return { status: code, note: \"n\" }; }\n  exception Wrong: Other { return { status: \"x\" }; }\n  exception Nested(body: Body);\n  exception Plain;\n  classify Lost of any exception { Found: any exception as Missing | Gone; Rest: any exception as else; }\n  classify Mixed of any exception { Found: any exception as Missing | Wrong; Rest: any exception as else; }\n  classify Bare of any exception { Found: any exception as Plain | Gone; Rest: any exception as else; }\n  classify Form of any exception { Found: any exception as Shaped; Deep: any exception as Nested; Rest: any exception as else; }\n  classify Kind of Body { A; B; }\n  fn send(): throws Missing, Gone, Shaped, Wrong, Nested, Plain;\n  fn use(code: int);\n  fn note(text: string);\n  fn two(text: string, code: int);\n  fn f() {\n    try {\n      send();\n    } catch (e) {\n      match (e by Lost) {\n        Found => use(e.status);\n        else => use(e.status);\n      };\n      match (e by Nowhere) {\n        Found => use(e.status);\n        else => use(e.status);\n      };\n    }\n  }\n}\n"),
                    marks(&[("WIRE_REQ16", "e.status"), ("RES_REQ1", "Nowhere")]),
                );
            },
        );
    t.case("語彙のファイルの本体も、見る", || {
            assert_with(
                &[],
                &[(
                    HTTP,
                    "namespace http {\n  exception Down;\n  fn send(): throws Down;\n  fn use(code: int);\n  fn f() {\n    try {\n      send();\n    } catch (e) {\n      use(e);\n      use(e.code);\n      throw e(1);\n    }\n  }\n}\n",
                )],
                &[in_file(spans("WIRE_REQ16", 9, 11, 1), HTTP), in_file(spans("WIRE_REQ16", 10, 11, 6), HTTP), in_file(spans("WIRE_REQ16", 11, 13, 1), HTTP)],
            );
        });
}
