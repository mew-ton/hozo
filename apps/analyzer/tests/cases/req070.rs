//! `Requirement.ANALYZER_REQ70` のケース。

use super::*;

pub(super) fn analyzer_req70(t: &mut Suite) {
    const A: &str = "  model M { id: string; }\n  model Box { id: string; m: M[]; }\n  state s1: list<M>;\n  state s2: nullable<M>;\n  state s3: single<M>;\n  state s4: nullable<M>;\n  state s5: nullable<M>;\n  state s6: list<M>;\n  classify Cur of s4 { Has: s4 as M; Not; }\n  classify K of M { A; B; }\n  classify Fail of any exception { Soft: any exception as Gone; Hard: any exception as else; }\n  read fn byId(id: string): M? reads s1;\n  implicit read fn anyRead(): M?;\n  effect fn add(m: M): effects s6.post;\n  exception Gone(m: M?);\n  decorator fn readsDeco(extra: any state): reads s5, extra;\n  decorator fn bodied(next: fn) { val x = s5; next(); needs(s4); }\n  decorator plain = bodied();\n  decorator named = plain();\n  decorator fn carry(): implicit calls byId, anyRead, leafReads;\n  fn leaf(): void;\n  fn leafReads(): void reads s2, byId, nope, anyRead;\n  fn needs(m: M?): void;\n  fn box(b: Box): void;";
    // 名前空間 `a` に、宣言 `decls` を書いたときの、op `name` の読む state。
    let reads = |decls: &str, name: &str| {
        let content = format!("namespace a {{\n{A}\n{decls}\n}}\n");
        let mut found = reads_of(&ir(&content), "a", name);
        assert_eq!(found.len(), 1, "one op {name}");
        found.remove(0)
    };
    // 同じく、op `name` の `inferred.reads` と `own.reads`。
    let before = |decls: &str, name: &str| {
        let content = format!("namespace a {{\n{A}\n{decls}\n}}\n");
        let got = ir(&content);
        let mut inferred = inferred_of(&got, "a", name);
        let mut own = reads_of(&at_own(&got), "a", name);
        assert_eq!((inferred.len(), own.len()), (1, 1), "one op {name}");
        (inferred.remove(0).1.join(" "), own.remove(0).join(" "))
    };
    let both = |inferred: &str, own: &str| (inferred.to_string(), own.to_string());
    t.case(
            "`inferred.reads` は、本体の文か、`calls` の相手の読む state。`own.reads` は、それに、節の state を続けたもの。本体を持つデコレータの本体と、運ばれた state は、どちらにも、入らない。循環の op の `inferred.reads` は、空",
            || {
                let decls = "  @readsDeco(s4) @bodied fn w(): void reads s3 { needs(s2); }\n  @readsDeco(s4) fn c(): void calls leafReads reads s3;\n  fn loopA(): void reads s3 { loopB(); needs(s2); }\n  fn loopB(): void { loopA(); }";
                assert_eq!(before(decls, "a.w"), both("a.s2", "a.s2 a.s3"));
                assert_eq!(reads(decls, "a.w"), ["a.s2", "a.s5", "a.s4", "a.s3"]);
                assert_eq!(before(decls, "a.c"), both("a.s2 a.s1", "a.s2 a.s1 a.s3"));
                assert_eq!(before(decls, "a.loopA"), both("", "a.s3"));
                assert_eq!(before("", "a.leafReads"), both("", "a.s2 a.s1"));
            },
        );
    t.case(
            "本体も `calls` も持たない op: 節の state（read の名前は、その read の state。state を持たない read、代わりの state を持つ read、指す先のない名前は、入らない）、運ばれた reads の state、運ばれた呼び出しの相手の読む state。同じ名前は、最初の一つ",
            || {
                assert_eq!(reads("", "a.leaf"), [] as [&str; 0]);
                assert_eq!(reads("", "a.leafReads"), ["a.s2", "a.s1"]);
                assert_eq!(reads("  read fn lost(id: string): M? reads nope;\n  fn viaLost(): void reads lost, s1;", "a.viaLost"), ["a.s1"]);
                assert_eq!(reads("  @readsDeco(s2) fn deco(): void reads s3;", "a.deco"), ["a.s3", "a.s5", "a.s2"]);
                assert_eq!(reads("  @carry @readsDeco(s1) fn c(): void;", "a.c"), ["a.s5", "a.s1", "a.s2"]);
            },
        );
    t.case(
            "`calls` を持つ op: `calls` の順に、相手の読む state。その後ろに、節と、運ばれた state",
            || {
                assert_eq!(
                    reads("  @readsDeco(s4) fn via(): void calls leaf, leafReads, byId, add, nope reads s3;", "a.via"),
                    ["a.s2", "a.s1", "a.s3", "a.s5", "a.s4"]
                );
            },
        );
    t.case(
            "値の読む state: `StateAtom` の state。レコードの項目、並びの要素、`??` の両側の中も。書いた順",
            || {
                assert_eq!(
                    reads("  fn atoms(m: M): void {\n    val a = s2.id;\n    val b = [s2, s4];\n    box({ id: \"x\", m: [s1] });\n    val d = s5 ?? s3;\n    val e = m;\n  }", "a.atoms"),
                    ["a.s2", "a.s4", "a.s1", "a.s5", "a.s3"]
                );
            },
        );
    t.case(
            "呼び出しの読む state: 引数の値、`bound` の state、相手の読む state の順。相手が op なら、その op の読む state、read なら、その `state`。効果と、指す先のない相手は、読まない",
            || {
                assert_eq!(
                    reads("  bind s3 to a.*;\n  fn takes(a: M?, b: M): void { val x = s6; }\n  fn callsOp(m: M): void {\n    takes(s2);\n    val r = byId(\"x\");\n    add(m);\n    s6.post(m);\n    nope(s4);\n    anyRead();\n  }", "a.callsOp"),
                    ["a.s2", "a.s3", "a.s6", "a.s1", "a.s4"]
                );
            },
        );
    t.case(
            "文の読む state: `for` の並び、`match` の対象の値、対象を書かない `match` の classify の state、`throw` の引数。中のブロック（`for`、`disjoint`、`try` と `catch`、アームの本体）も、書いた順",
            || {
                assert_eq!(
                    reads("  fn stmts(m: M): void {\n    for (val each of s1) { needs(s2); }\n    match (by Cur) { Has => leaf(); Not => leaf(); };\n    match (by K) { A => leaf(); B => leaf(); };\n    val v = match (m by K) { A => { val z = s5; return s6; }; B => s3; };\n  }", "a.stmts"),
                    ["a.s1", "a.s2", "a.s4", "a.s5", "a.s6", "a.s3"]
                );
                assert_eq!(
                    reads("  fn more(m: M): void {\n    match (s2 by nullable) { Some => throw Gone(s4); None => { needs(s6); throw Gone(s5); }; };\n    disjoint { needs(s3); leaf(); }\n    try {\n      needs(s1);\n    } catch (e by Fail) {\n      Soft => needs(s1);\n      Hard => { val q; q = s3; };\n    }\n  }", "a.more"),
                    ["a.s2", "a.s4", "a.s6", "a.s5", "a.s3", "a.s1"]
                );
                assert_eq!(
                    reads("  fn inner(m: M): void {\n    match (m by K) { A => needs(s2); B => leaf(); };\n    val q;\n    q = s3;\n    try {\n      needs(s1);\n    } catch (e by Fail) {\n      Soft => needs(s4);\n      Hard => needs(s5);\n    }\n  }", "a.inner"),
                    ["a.s2", "a.s3", "a.s1", "a.s4", "a.s5"]
                );
                assert_eq!(
                    reads("  fn last(ms: M[]): M[] {\n    val all;\n    for (val each of ms) { all collect s2; }\n    return s1;\n  }", "a.last"),
                    ["a.s2", "a.s1"]
                );
            },
        );
    t.case(
            "本体を持つ op: 本体の文、`decorators` の順に、本体を持つデコレータ（適用の運ぶ宣言が、`body` を持つもの）の本体の文、節、運ばれた state の順",
            || {
                assert_eq!(
                    reads("  @readsDeco(s6) @plain @carry fn wrapped(): void reads s2 {\n    val a = s3;\n  }", "a.wrapped"),
                    ["a.s3", "a.s5", "a.s4", "a.s2", "a.s6", "a.s1"]
                );
                assert_eq!(reads("  @named fn far(): void {\n    val a = s3;\n  }", "a.far"), ["a.s3"]);
                assert_eq!(reads("  decorator loop = loop();\n  @loop @nope fn odd(): void {\n    val a = s3;\n  }", "a.odd"), ["a.s3"]);
            },
        );
    t.case(
            "循環の op: 呼び出しの辺（本体、本体を持つデコレータの本体、`calls`）を辿って、自分に戻る op は、節と、運ばれた state だけ。循環の op を呼ぶ op は、その state を読む",
            || {
                let decls = "  fn rec1(): void reads s2 { rec2(); val a = s1; }\n  fn rec2(): void { rec1(); val b = s5; }\n  fn own(): void reads s3 { own(); val c = s1; }\n  decorator fn back(next: fn) { next(); deco(); }\n  @back @readsDeco(s6) fn deco(): void { val d = s1; }\n  fn c1(): void calls c2 reads s4;\n  fn c2(): void calls c1, leafReads;\n  fn outside(): void { rec1(); rec2(); val e = s6; }\n  fn tail(): void { val f = s1; rec1(); }";
                assert_eq!(reads(decls, "a.rec1"), ["a.s2"]);
                assert_eq!(reads(decls, "a.rec2"), [] as [&str; 0]);
                assert_eq!(reads(decls, "a.own"), ["a.s3"]);
                assert_eq!(reads(decls, "a.deco"), ["a.s5", "a.s6"]);
                assert_eq!(reads(decls, "a.c1"), ["a.s4"]);
                assert_eq!(reads(decls, "a.c2"), [] as [&str; 0]);
                assert_eq!(reads(decls, "a.outside"), ["a.s2", "a.s6"]);
                assert_eq!(reads(decls, "a.tail"), ["a.s1", "a.s2"]);
            },
        );
    t.case(
            "本体を持たない op も、本体を持つデコレータの本体の文を読む。`calls` の相手の後ろ、節の前。本体を持つ op は、`calls` の相手を読まない",
            || {
                let decls = "  decorator fn wrap(next: fn) { val x = s4; next(); }\n  @wrap fn bare(): void;\n  @wrap fn listed(): void calls leafReads reads s3;";
                assert_eq!(reads(decls, "a.bare"), ["a.s4"]);
                assert_eq!(reads("  fn both(): void calls leafReads { val a = s3; }", "a.both"), ["a.s3"]);
                assert_eq!(reads(decls, "a.listed"), ["a.s2", "a.s1", "a.s4", "a.s3"]);
            },
        );
    t.case(
            "本体を持つデコレータの本体の呼び出しの、`bind` が埋める位置の state も、付けた op が読む",
            || {
                let decls = "  bind s3 to a.*;\n  fn needs(m: M): void;\n  decorator fn filled(next: fn) { needs(); next(); }\n  @filled fn worn(): void;";
                assert_eq!(reads(decls, "a.worn"), ["a.s3"]);
            },
        );
    t.case(
            "運ばれた呼び出しも、呼び出しの辺。循環の op は、運ばれた呼び出しのうち、相手が循環の op のものを、読まない。循環でない op は、読む",
            || {
                let decls = "  decorator fn toSelf(): implicit calls me;\n  @toSelf fn me(): void reads s1;\n  decorator fn toB(): implicit calls b2, leafReads;\n  @toB fn a2(): void reads s3;\n  fn b2(): void reads s4 { a2(); val x = s5; }\n  decorator fn again(next: fn) { next(); bodiless(); }\n  @again fn bodiless(): void calls leafReads;";
                assert_eq!(reads(decls, "a.me"), ["a.s1"]);
                assert_eq!(reads(decls, "a.a2"), ["a.s3", "a.s2", "a.s1"]);
                assert_eq!(reads(decls, "a.b2"), ["a.s4"]);
                assert_eq!(reads(decls, "a.bodiless"), [] as [&str; 0]);
                assert_eq!(reads(&format!("{decls}\n  @toB fn outer(): void;"), "a.outer"), ["a.s4", "a.s2", "a.s1"]);
            },
        );
    t.case(
            "同じ名前の op の、後ろの宣言は、循環の op でない",
            || {
                let content = format!("namespace a {{\n{A}\n  fn twin(): void {{ twin(); val a = s1; }}\n  fn twin(): void {{ twin(); val b = s2; }}\n}}\n");
                assert_eq!(reads_of(&ir(&content), "a", "a.twin"), [vec![], vec!["a.s2"]]);
            },
        );
    t.case(
        "指す先のない classify の、対象を書かない `match` は、アームの本体だけを読む",
        || {
            assert_eq!(
                reads(
                    "  fn lost(): void {\n    match (by Nope) { A => needs(s2); };\n  }",
                    "a.lost"
                ),
                ["a.s2"]
            );
        },
    );
    t.case(
            "同じ名前の op: 名前の指す先は、先頭の宣言。後ろの宣言の読む state は、その宣言の中身から",
            || {
                let content = format!("namespace a {{\n{A}\n  fn twin(): void {{ val a = s1; }}\n  fn twin(): void {{ val b = s2; }}\n  fn user(): void {{ twin(); }}\n}}\n");
                let got = ir(&content);
                assert_eq!(reads_of(&got, "a", "a.twin"), [["a.s1"], ["a.s2"]]);
                assert_eq!(reads_of(&got, "a", "a.user"), [["a.s1"]]);
            },
        );
}
