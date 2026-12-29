//! `Requirement.ANALYZER_REQ69` から `Requirement.ANALYZER_REQ73` までのケース。

use super::*;

pub(super) fn analyzer_req69(t: &mut Suite) {
    const A: &str = "  export model Tok { v: string; }\n  model Other { v: string; }\n  model In { token: Tok; name: string; }\n  model Wrap { in: In; opt: Tok?; }\n  model Loop { next: Loop?; t: Tok; }\n  model Arr { ts: Tok[]; o: Other; }\n  model Pair { left: In; right: In; }\n  model Outer { maybe: In?; }\n  union U { T: Tok; O: Other; }\n  classify K of Tok { Hot; Cold; }\n  state cur: single<Tok>;\n  state alt: nullable<Other>;\n  state lp: single<Loop>;\n  fn whole(l: Loop): void;\n  fn leaf(n: string, t: Tok): void;\n  fn deep(w: Wrap): void;\n  fn two(x: Tok, y: Tok?): void;\n  fn loop(l: Loop): void;\n  fn arr(r: Arr, o: Other?): void;\n  fn hot(t: Tok on K.Hot, ts: Tok[], u: U): void;\n  fn pair(p: Pair): void;\n  fn opt(o: Outer, i: In?): void;\n  fn mix(t: Tok, o: Other): void;\n  export fn pub(n: string, t: Tok): void;";
    // 名前空間 `a` に、`binds` と、op `run` の本体 `body` を書いたときの、`bind` が埋める位置。
    let run = |binds: &str, body: &str| {
        let content = format!("namespace a {{\n{A}\n{binds}\n  fn run(t: Tok, i: In, ts: Tok[]): void {{\n{body}\n  }}\n}}\n");
        bound_of(&ir(&content), "a", "a.run")
    };
    t.case(
        "当たる位置: 型が、state の要素の型か、その省略できる型の、引数。引数の順",
        || {
            assert_eq!(
                run("  bind cur to a.*;", "    leaf(\"x\");\n    two();"),
                ["t <- a.cur", "x <- a.cur, y <- a.cur"]
            );
        },
    );
    t.case(
            "model の引数は、フィールドを辿る: フィールドの順。省略できる model の中も。同じ model を、別のフィールドから、二度辿る。集めている途中の model と、位置になった model の中は、辿らない",
            || {
                assert_eq!(
                    run("  bind cur to a.*;\n  bind lp to a.*;", "    deep({ });\n    opt({ });\n    pair({ });\n    loop({ });\n    whole();"),
                    [
                        "w.in.token <- a.cur, w.opt <- a.cur",
                        "o.maybe.token <- a.cur, i.token <- a.cur",
                        "p.left.token <- a.cur, p.right.token <- a.cur",
                        "l.t <- a.cur",
                        "l.t <- a.cur, l <- a.lp",
                    ]
                );
            },
        );
    t.case(
            "辿らない型: 並びの中、絞り込んだ型、union、代わりを含む型（state の要素の型が、代わりでも、等しいとしない）",
            || {
                assert_eq!(
                    run("  bind cur to a.*;\n  bind alt to a.*;", "    arr({ ts: [] });\n    hot();"),
                    ["r.o <- a.alt, o <- a.alt", ""]
                );
                let got = ir("namespace a {\n  state cur: single<Nope>;\n  bind cur to a.*;\n  fn f(x: Gone, y: Nope, n: string): void;\n  fn run(): void {\n    f();\n  }\n}\n");
                assert_eq!(bound_of(&got, "a", "a.run"), [""]);
            },
        );
    t.case(
            "並び: `Program.binds` の順が、引数の順より先。呼び出しを書いた所（`val`、`match` のアーム、`for`、`try`、`disjoint` の中）によらない",
            || {
                assert_eq!(
                    run("  bind alt to a.*;\n  bind cur to a.*;", "    mix();\n    val x = pub(\"x\");\n    match (t by K) { Hot => leaf(\"x\"); Cold => { leaf(\"y\"); }; };\n    for (val each of ts) { leaf(\"x\"); }\n    try {\n      leaf(\"x\");\n    } catch (e) {\n      leaf(\"y\");\n    }\n    disjoint { leaf(\"x\"); leaf(\"y\"); }"),
                    [
                        "o <- a.alt, t <- a.cur",
                        "t <- a.cur",
                        "t <- a.cur",
                        "t <- a.cur",
                        "t <- a.cur",
                        "t <- a.cur",
                        "t <- a.cur",
                        "t <- a.cur",
                        "t <- a.cur",
                    ]
                );
            },
        );
    t.case(
            "明示した位置は、入らない: 位置の引数に、レコードでない値を書いたか、レコードの項目を、その位置まで書いた呼び出し。途中の項目に、レコードでない値を書いても、明示。同じ名前の項目が、いくつもあれば、先頭のもの",
            || {
                assert_eq!(
                    run("  bind cur to a.*;", "    leaf(\"x\", t);\n    deep({ in: { name: \"x\", token: t } });\n    deep({ in: i });\n    deep({ in: { name: \"x\" }, opt: t });\n    deep({ opt: none });\n    deep(nope);\n    two(t);\n    two(t, none);\n    loop({ next: { } });\n    loop({ t: { v: \"x\" } });\n    deep({ in: { name: \"x\" }, in: i });\n    two(t, t, t);"),
                    [
                        "",
                        "w.opt <- a.cur",
                        "w.opt <- a.cur",
                        "w.in.token <- a.cur",
                        "w.in.token <- a.cur",
                        "",
                        "y <- a.cur",
                        "",
                        "l.t <- a.cur",
                        "",
                        "w.in.token <- a.cur, w.opt <- a.cur",
                        "",
                    ]
                );
            },
        );
    t.case(
        "当たらない `bind`: `list` の state、指す先のない state",
        || {
            assert_eq!(
                run(
                    "  state many: list<Tok>;\n  bind many to a.*;\n  bind nope to a.*;",
                    "    leaf(\"x\");"
                ),
                [""]
            );
        },
    );
    t.case(
            "`decorator fn` の本体の呼び出しを埋めるのは、その `decorator fn` を宣言した名前空間の `bind`",
            || {
                let wrapped = |others: &str| {
                    let content = format!("namespace a {{\n{A}\n  bind cur to a.*;\n}}\nnamespace b {{\n{others}\n  decorator fn wrap(next: fn) {{\n    a.pub(\"x\");\n    next();\n  }}\n}}\n");
                    let got = ir(&content);
                    let decorator = decorators(&got, "b").into_iter().find(|decl| decl.name == "b.wrap");
                    let body = decorator.and_then(|decl| decl.body.clone()).expect("a body");
                    bounds_in(&body.statements)
                };
                assert_eq!(wrapped(""), ["", ""]);
                assert_eq!(wrapped("  state mine: single<a.Tok>;\n  bind mine to a.*;"), ["t <- b.mine", ""]);
            },
        );
    t.case(
            "持たない呼び出し: read、効果、指す先のない呼び出し。例外と `decorator fn` の本体の中の、op の呼び出しは、持つ",
            || {
                let content = format!("namespace a {{\n{A}\n  bind cur to a.*;\n  read fn get(t: Tok): Tok? reads cur;\n  effect fn set(t: Tok): effects cur.put;\n  fn run(t: Tok): void {{\n    leaf(\"x\");\n    get();\n    set();\n    cur.put();\n    nope(\"x\");\n  }}\n  exception Ex(t: Tok): In {{\n    val x = pub(\"x\");\n    return {{ token: t, name: \"x\" }};\n  }}\n  decorator fn wrap(next: fn) {{\n    pub(\"x\");\n    next();\n  }}\n}}\n");
                let got = ir(&content);
                assert_eq!(bound_of(&got, "a", "a.run"), ["t <- a.cur", "", "", "", ""]);
                let exception = exceptions(&got, "a").into_iter().find(|decl| decl.name == "a.Ex");
                let body = exception.and_then(|decl| decl.body.clone()).expect("a body");
                assert_eq!(bounds_in(&body.statements), ["t <- a.cur"]);
                let decorator = decorators(&got, "a").into_iter().find(|decl| decl.name == "a.wrap");
                let body = decorator.and_then(|decl| decl.body.clone()).expect("a body");
                assert_eq!(bounds_in(&body.statements), ["t <- a.cur", ""]);
            },
        );
    t.case(
            "ファイルの直下: 直下に書いた `bind` は、直下の op の本体の呼び出しを、埋める",
            || {
                let content = format!("state cur: single<a.Tok>;\nbind cur to a.*;\nfn run(): void {{\n  a.pub(\"x\");\n}}\nnamespace a {{\n{A}\n}}\n");
                assert_eq!(bound_of(&ir(&content), "", "run"), ["t <- cur"]);
            },
        );
    t.case(
            "`bind` の名前空間と、対象: 呼ぶ側の名前空間に書いた `bind` だけが、埋める。相手の名前空間が、対象（`.*` は、その名前空間、`.**` は、その下も）の外か、別の名前空間の、`export` のない op には、当たらない。同じ位置は、先の `bind`",
            || {
                let content = format!("namespace a {{\n{A}\n  bind cur to a.*;\n  fn run(): void {{\n    b.far(\"x\");\n    b.hidden(\"x\");\n    b.sub.below(\"x\");\n    pub(\"x\");\n  }}\n}}\nnamespace b {{\n  state mine: single<a.Tok>;\n  bind mine to a.*;\n  bind mine to b.*;\n  export fn far(n: string, t: a.Tok): void;\n  fn hidden(n: string, t: a.Tok): void;\n  fn inner(): void {{\n    hidden(\"x\");\n    far(\"x\");\n    a.pub(\"x\");\n    a.leaf(\"x\");\n    b.sub.below(\"x\");\n    bb.near(\"x\");\n  }}\n}}\nnamespace b.sub {{\n  export fn below(n: string, t: a.Tok): void;\n}}\nnamespace bb {{\n  export fn near(n: string, t: a.Tok): void;\n}}\nnamespace c {{\n  export fn other(n: string, t: a.Tok): void;\n}}\nnamespace d {{\n  state own: single<a.Tok>;\n  state second: nullable<a.Tok>;\n  bind own to b.**;\n  bind second to c.*;\n  bind own to c.*;\n  bind own to b.**;\n  fn go(): void {{\n    b.far(\"x\");\n    b.sub.below(\"x\");\n    bb.near(\"x\");\n    c.other(\"x\");\n    a.pub(\"x\");\n  }}\n}}\n");
                let got = ir(&content);
                assert_eq!(bound_of(&got, "a", "a.run"), ["", "", "", "t <- a.cur"]);
                assert_eq!(
                    bound_of(&got, "b", "b.inner"),
                    ["t <- b.mine", "t <- b.mine", "t <- b.mine", "", "", ""]
                );
                assert_eq!(
                    bound_of(&got, "d", "d.go"),
                    ["t <- d.own", "t <- d.own", "", "t <- d.second", ""]
                );
            },
        );
}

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

pub(super) fn analyzer_req71(t: &mut Suite) {
    const A: &str = "  model M { id: string; }\n  state s1: list<M>;\n  state s2: list<M>;\n  exception X1;\n  exception X2;\n  exception X3;\n  exception X4;\n  exception X5;\n  classify K of M { A; B; }\n  classify Fail of any exception { Soft: any exception as X1; Hard: any exception as else; }\n  effect fn add(m: M): effects s1.post;\n  effect fn risky(m: M): throws X3 effects s2.post;\n  effect fn log(m: M): effects s2.post;\n  read fn first(): M? reads s1;\n  fn leafA(): void throws X1, X2;\n  fn leafB(): void throws X2;\n  fn mixed(m: M): void { leafA(); add(m); }\n  fn make(m: M): M throws X5;\n  classify Twice of any exception { P: any exception as X1; Q: any exception as X1; R: any exception as else; }";
    // 名前空間 `a` に、宣言 `decls` を書き、名前空間 `b` に、`others` を書いたときの、op `name` の例外と効果。
    let signed = |decls: &str, others: &str, name: &str| {
        let content = format!("namespace a {{\n{A}\n{decls}\n}}\nnamespace b {{\n{others}\n}}\n");
        let space = name.split('.').next().unwrap_or_default();
        let mut found = signed_of(&ir(&content), space, name);
        assert_eq!(found.len(), 1, "one op {name}");
        let (exceptions, effects, _) = found.remove(0);
        (exceptions.join(" "), effects.join(" "))
    };
    let inside = |decls: &str, name: &str| signed(decls, "", name);
    let pair = |exceptions: &str, effects: &str| (exceptions.to_string(), effects.to_string());
    // 名前空間 `a` に、宣言 `decls` を書いたときの、op `name` の `own` の例外と効果。
    let before = |decls: &str, name: &str| {
        let content = format!("namespace a {{\n{A}\n{decls}\n}}\n");
        let mut found = signed_of(&at_own(&ir(&content)), "a", name);
        assert_eq!(found.len(), 1, "one op {name}");
        let (exceptions, effects, _) = found.remove(0);
        (exceptions.join(" "), effects.join(" "))
    };
    // 同じく、op `name` の `inferred.effects`。
    let inferred = |decls: &str, name: &str| {
        let content = format!("namespace a {{\n{A}\n{decls}\n}}\n");
        let mut found = inferred_of(&ir(&content), "a", name);
        assert_eq!(found.len(), 1, "one op {name}");
        found.remove(0).0.join(" ")
    };
    t.case(
            "本体を持たない op: `calls` の順に、相手の例外と効果。続けて、`throws` の節の例外と、`effects` の節の効果。同じものは、最初の一つ。代わりの名前は、入らない",
            || {
                assert_eq!(inside("", "a.leafA"), pair("a.X1 a.X2", ""));
                assert_eq!(
                    inside("  fn via(m: M): void throws X4, X1 effects log, add calls leafB, mixed, nope;", "a.via"),
                    pair("a.X2 a.X1 a.X4", "a.add a.log")
                );
                assert_eq!(inside("  fn bad(): void throws Nope, X1 effects nope, log, X1.post;", "a.bad"), pair("a.X1", "a.log"));
            },
        );
    t.case(
            "本体の文: 書いた順に、呼び出しの相手の例外と効果。op は、その op の例外と効果。effect は、その効果と、効果の宣言の `throws`。read と、指す先のない相手は、なし。続けて、`throws` の節の例外",
            || {
                assert_eq!(
                    inside("  fn wired(m: M): void throws X5, X2 {\n    val r = first();\n    risky(m);\n    leafA();\n    s2.post(m);\n    add(m);\n    nope();\n  }", "a.wired"),
                    pair("a.X3 a.X1 a.X2 a.X5", "a.risky a.s2.post a.add")
                );
            },
        );
    t.case(
            "`throw 例外` は、その例外。アームの本体も、ブロックの中の文も、書いた順",
            || {
                assert_eq!(
                    inside("  fn arms(m: M): void {\n    match (m by K) { A => throw X4; B => { leafB(); throw X5; }; };\n    val v = match (m by K) { A => { add(m); return m; }; B => mixed(m); };\n    for (val each of s1) { disjoint { risky(each); log(each); } }\n  }", "a.arms"),
                    pair("a.X4 a.X2 a.X5 a.X1 a.X3", "a.add a.risky a.log")
                );
            },
        );
    t.case(
            "値を持つ文（`val`、代入、`collect`、`return`）の呼び出しと、ブロックのアームの、最後の値の呼び出しも、見る",
            || {
                assert_eq!(inside("  fn held(m: M): void {\n    val x = make(m);\n  }", "a.held"), pair("a.X5", ""));
                assert_eq!(inside("  fn put(m: M): void {\n    val q;\n    q = make(m);\n  }", "a.put"), pair("a.X5", ""));
                assert_eq!(inside("  fn gathers(ms: M[]): M[] {\n    val all;\n    for (val each of ms) { all collect make(each); }\n    return all;\n  }", "a.gathers"), pair("a.X5", ""));
                assert_eq!(inside("  fn back(m: M): M {\n    return make(m);\n  }", "a.back"), pair("a.X5", ""));
                assert_eq!(inside("  fn last(m: M): void {\n    val v = match (m by K) { A => { return make(m); }; B => m; };\n  }", "a.last"), pair("a.X5", ""));
            },
        );
    t.case(
            "try のブロックの中の例外は、文の例外にならず、その try の受ける例外。効果は、残る。catch のブロックの例外は、文の例外",
            || {
                assert_eq!(inside("  fn all(m: M): void {\n    try { leafA(); add(m); } catch (e) { risky(m); }\n  }", "a.all"), pair("a.X3", "a.add a.risky"));
            },
        );
    t.case(
            "`throw e` は、その try の受ける例外。`match (e by C)` のアームの中（ブロックの中も。囲むアームのうち、最も内側のもの）では、当たるケース（例外を持つ、先頭のケース。なければ、残りのケース）を、そのアームが受ける例外だけ。指す先のない classify では、なし",
            || {
                assert_eq!(inside("  fn again(): void {\n    try { leafA(); } catch (e) { leafB(); throw e; }\n  }", "a.again"), pair("a.X2 a.X1", ""));
                assert_eq!(
                    inside("  fn soft(): void throws X3 {\n    try { leafA(); } catch (e by Fail) { Soft => throw e; Hard => leafB(); }\n  }", "a.soft"),
                    pair("a.X1 a.X2 a.X3", "")
                );
                assert_eq!(
                    inside("  fn twice(): void {\n    try { leafA(); } catch (e by Twice) { P => leafB(); Q => throw e; R => leafB(); }\n  }", "a.twice"),
                    pair("a.X2", "")
                );
                assert_eq!(
                    inside("  fn unknown(): void throws X3 {\n    try { leafA(); } catch (e by Nope) { A => throw e; }\n  }", "a.unknown"),
                    pair("a.X3", "")
                );
                assert_eq!(
                    inside("  fn narrow(): void {\n    try { leafA(); } catch (e by Fail) {\n      Hard => { match (e by Twice) { P => throw e; Q => leafB(); R => leafB(); }; };\n      Soft => leafB();\n    }\n  }", "a.narrow"),
                    pair("a.X1 a.X2", "")
                );
                assert_eq!(
                    inside("  fn hard(): void throws X3 {\n    try { leafA(); } catch (e by Fail) { Soft => { throw X4; }; Hard => { throw e; }; }\n  }", "a.hard"),
                    pair("a.X4 a.X2 a.X3", "")
                );
            },
        );
    t.case(
            "中の try の catch のブロックは、外の try のブロックの中: その例外は、外の try の受ける例外。受けた例外の名前は、いちばん内側の、囲む catch",
            || {
                assert_eq!(
                    inside("  fn nested(m: M): void {\n    try {\n      try { leafA(); } catch (e) { risky(m); throw e; }\n    } catch (f by Fail) {\n      Soft => throw f;\n      Hard => add(m);\n    }\n  }", "a.nested"),
                    pair("a.X1", "a.risky a.add")
                );
                assert_eq!(
                    inside("  fn after(m: M): void {\n    try { leafA(); } catch (e) {\n      try { risky(m); } catch (e) { leafB(); }\n      throw e;\n    }\n  }", "a.after"),
                    pair("a.X2 a.X1", "a.risky")
                );
                assert_eq!(
                    inside("  fn inner(m: M): void {\n    try { leafA(); } catch (e by Fail) {\n      Soft => leafB();\n      Hard => { try { risky(m); } catch (e by Fail) { Soft => throw e; Hard => leafB(); } };\n    }\n  }", "a.inner"),
                    pair("a.X2", "a.risky")
                );
                assert_eq!(
                    inside("  fn shadow(m: M): void {\n    try { leafA(); } catch (e by Fail) {\n      Soft => leafB();\n      Hard => { try { risky(m); } catch (e) { throw e; } };\n    }\n  }", "a.shadow"),
                    pair("a.X2 a.X3", "a.risky")
                );
            },
        );
    t.case(
            "運ばれた効果は、その効果と、効果の宣言の `throws`。運ばれた呼び出しは、相手の例外と効果。節の後ろ",
            || {
                let decls = "  decorator fn carries(): effects risky implicit calls mixed;\n  @carries fn c(): void throws X5 effects log;";
                assert_eq!(inside(decls, "a.c"), pair("a.X5 a.X3 a.X1 a.X2", "a.log a.risky a.add"));
            },
        );
    t.case(
            "本体を持たないデコレータの `catches`: 今の例外にある例外を、除く。`halts` は、除いたときだけ、その効果と、効果の宣言の `throws` を足す。足した例外も、後ろの節と、後ろの例外の対象",
            || {
                let decls = "  decorator fn swallow(): catches X1 ignores;\n  decorator fn mend(): catches X2, X5 recovers;\n  decorator fn stop(): catches X2 halts risky;\n  decorator fn chain(): catches X2 halts risky catches X3 ignores;\n  decorator fn again(): catches X2, X3 halts risky;\n  @chain fn ch(): void throws X2;\n  @again fn ag(): void throws X2, X3;\n  @swallow fn sw(): void { leafA(); }\n  @mend fn me(): void { leafA(); }\n  @stop fn st(): void { leafA(); }\n  @stop fn idle(): void throws X1;";
                assert_eq!(inside(decls, "a.sw"), pair("a.X2", ""));
                assert_eq!(inside(decls, "a.me"), pair("a.X1", ""));
                assert_eq!(inside(decls, "a.st"), pair("a.X1 a.X3", "a.risky"));
                assert_eq!(inside(decls, "a.idle"), pair("a.X1", ""));
                assert_eq!(inside(decls, "a.ch"), pair("", "a.risky"));
                assert_eq!(inside(decls, "a.ag"), pair("a.X3", "a.risky"));
            },
        );
    t.case(
            "`own` は、デコレータを当てる前の、例外と効果: 本体か `calls` の相手のものに、`throws` と `effects` の節を足したもの。`inferred.effects` は、節を足す前の効果。運ばれた効果と、デコレータの `catches` は、どちらにも、掛からない。循環の op は、節だけ",
            || {
                let decls = "  decorator fn swallow(): catches X1 ignores;\n  decorator fn carries(): effects log;\n  @swallow @carries fn w(m: M): void throws X4 effects risky { leafA(); add(m); }\n  @swallow fn l(m: M): void throws X1 effects add;\n  fn viaCalls(m: M): void effects log calls mixed;\n  fn loopA(m: M): void throws X4 { loopB(m); add(m); }\n  fn loopB(m: M): void { loopA(m); leafB(); }";
                assert_eq!(inferred(decls, "a.w"), "a.add");
                assert_eq!(before(decls, "a.w"), pair("a.X1 a.X2 a.X4", "a.add a.risky"));
                assert_eq!(inside(decls, "a.w"), pair("a.X2 a.X4", "a.add a.risky a.log"));
                assert_eq!(inferred(decls, "a.l"), "");
                assert_eq!(before(decls, "a.l"), pair("a.X1", "a.add"));
                assert_eq!(inside(decls, "a.l"), pair("", "a.add"));
                assert_eq!(inferred(decls, "a.viaCalls"), "a.add");
                assert_eq!(before(decls, "a.viaCalls"), pair("a.X1 a.X2", "a.add a.log"));
                assert_eq!(inferred(decls, "a.loopA"), "");
                assert_eq!(before(decls, "a.loopA"), pair("a.X4", ""));
            },
        );
    t.case(
            "デコレータは、どれも、元の例外と効果だけを見る: 書く順を入れ替えても、中身は同じ。ほかのデコレータが足した例外は、受けない。どれかが除いた例外は、ほかのデコレータが `throws` に書いても、除く。`catches` の後ろに、`throws` の節の例外を足す",
            || {
                let decls = "  decorator fn swallow(): catches X1 ignores;\n  decorator fn recover(): catches X1 recovers;\n  decorator fn adds(): throws X1;\n  decorator fn both(): throws X1 catches X1 ignores;\n  decorator fn halting(): catches X2 halts risky;\n  decorator fn swallow3(): catches X3 ignores;\n  @swallow @adds fn inner(): void throws X2;\n  @adds @swallow fn outer(): void throws X2;\n  @both fn same(): void throws X1, X2;\n  @nope @swallow fn lost(): void throws X1, X2;\n  @swallow3 @halting fn h(): void throws X2;\n  @halting @swallow3 fn h2(): void throws X2;\n  @swallow @recover fn two(): void throws X1, X2;\n  @swallow @adds fn gone(): void throws X1, X2;\n  @adds @swallow fn gone2(): void throws X1, X2;";
                assert_eq!(inside(decls, "a.inner"), pair("a.X2 a.X1", ""));
                assert_eq!(inside(decls, "a.outer"), pair("a.X2 a.X1", ""));
                assert_eq!(inside(decls, "a.same"), pair("a.X1 a.X2", ""));
                assert_eq!(inside(decls, "a.lost"), pair("a.X2", ""));
                assert_eq!(inside(decls, "a.h"), pair("a.X3", "a.risky"));
                assert_eq!(inside(decls, "a.h2"), pair("a.X3", "a.risky"));
                assert_eq!(inside(decls, "a.two"), pair("a.X2", ""));
                assert_eq!(inside(decls, "a.gone"), pair("a.X2", ""));
                assert_eq!(inside(decls, "a.gone2"), pair("a.X2", ""));
            },
        );
    t.case(
            "並びの順: 元の例外と効果のうち、残るものを、元の順に。続けて、運ぶもの、最後に書いた適用から前への順に、足したもの",
            || {
                let decls = "  decorator fn carries(): effects risky;\n  decorator fn adds4(): throws X4;\n  decorator fn adds5(): throws X5;\n  decorator fn swallow(): catches X1 ignores;\n  @adds5 @carries @swallow @adds4 fn ord(m: M): void throws X2, X1 effects add;";
                assert_eq!(inside(decls, "a.ord"), pair("a.X2 a.X3 a.X4 a.X5", "a.add a.risky"));
            },
        );
    t.case(
            "節の例外と、`halts` の名前の `$param:名前` は、適用の引数の値の名前",
            || {
                let decls = "  decorator fn turn(from: any exception, write: any effect, ...more: any exception):\n    throws more\n    catches from halts write;\n  @turn(X1, risky, X4, X5) fn p(): void throws X1, X2;\n  @turn(X3, add) fn q(): void throws X1;";
                assert_eq!(inside(decls, "a.p"), pair("a.X2 a.X3 a.X4 a.X5", "a.risky"));
                assert_eq!(inside(decls, "a.q"), pair("a.X1", ""));
            },
        );
    t.case(
            "`outer throws` の節の例外は、op の名前空間の外から見るときだけ、足す。`signature` は、op の名前空間から。op の中の相手は、その op の名前空間から見る",
            || {
                let decls = "  decorator fn gate(): outer throws X4;\n  decorator fn inside(next: fn): outer throws X5 { next(); }\n  @gate export fn open(): void throws X1;\n  @inside export fn held(): void throws X2;\n  export fn near(): void { open(); held(); }";
                let others = "  fn far(): void { a.open(); a.held(); }\n  fn listed(): void calls a.open;\n  fn through(): void { a.near(); }";
                assert_eq!(signed(decls, others, "a.open"), pair("a.X1", ""));
                assert_eq!(signed(decls, others, "a.near"), pair("a.X1 a.X2", ""));
                assert_eq!(signed(decls, others, "b.far"), pair("a.X1 a.X4 a.X2 a.X5", ""));
                assert_eq!(signed(decls, others, "b.listed"), pair("a.X1 a.X4", ""));
                assert_eq!(signed(decls, others, "b.through"), pair("a.X1 a.X2", ""));
            },
        );
    t.case(
            "本体を持つデコレータ: 結果は、その本体の文の例外と効果。包んだ関数の呼び出しは、元の例外と効果。続けて、`throws` の節の例外。`catches` は、見ない。二つ付けても、どちらも、元の例外と効果を包む。包んだ関数を呼ばない本体は、元の例外と効果を除く",
            || {
                let decls = "  decorator fn wrap(next: fn): throws X4 { leafB(); next(); }\n  decorator fn guard(next: fn) {\n    try { next(); } catch (e by Fail) { Soft => leafB(); Hard => throw e; }\n  }\n  decorator fn logs(next: fn, m: M) { next(); log(m); }\n  decorator fn keep(next: fn): catches X1 ignores { next(); }\n  decorator fn named(next: fn, x: any exception): throws x { next(); }\n  @logs(m) fn lg(m: M): void effects add;\n  @keep fn kp(): void throws X1;\n  @named(X5) fn nm(): void;\n  @wrap fn wr(m: M): void { leafA(); add(m); }\n  @guard fn g(): void throws X1, X3;\n  @guard @wrap fn gw(m: M): void throws X1 effects add;\n  @wrap @guard fn wg(m: M): void throws X1 effects add;\n  decorator fn skip(next: fn) { leafB(); }\n  @skip @wrap fn sk(m: M): void effects add;\n  @wrap fn bare(): void;";
                assert_eq!(inside(decls, "a.wr"), pair("a.X1 a.X2 a.X4", "a.add"));
                assert_eq!(inside(decls, "a.wg"), pair("a.X2 a.X4", "a.add"));
                assert_eq!(inside(decls, "a.sk"), pair("a.X2 a.X4", ""));
                assert_eq!(inside(decls, "a.g"), pair("a.X3 a.X2", ""));
                assert_eq!(inside(decls, "a.gw"), pair("a.X2 a.X4", "a.add"));
                assert_eq!(inside(decls, "a.bare"), pair("a.X2 a.X4", ""));
                assert_eq!(inside(decls, "a.lg"), pair("", "a.add a.log"));
                assert_eq!(inside(decls, "a.kp"), pair("a.X1", ""));
                assert_eq!(inside(decls, "a.nm"), pair("a.X5", ""));
            },
        );
    t.case(
            "デコレータの本体の中の相手も、付けた op の名前空間から見る",
            || {
                let decls = "  decorator fn gate(): outer throws X4;\n  @gate export fn open(): void throws X1;\n  export decorator fn opens(next: fn) { open(); next(); }\n  @opens fn here(): void;";
                let others = "  @a.opens fn there(): void;";
                assert_eq!(signed(decls, others, "a.here"), pair("a.X1", ""));
                assert_eq!(signed(decls, others, "b.there"), pair("a.X1 a.X4", ""));
            },
        );
    t.case(
            "循環の op: 中身と、本体を持つデコレータの置き換えを飛ばす（その `throws` の節は、足す）。運ばれた呼び出しのうち、相手が循環の op のものを、飛ばす",
            || {
                let decls = "  decorator fn back(next: fn): throws X4 { next(); selfy(); }\n  decorator fn swallow(): catches X1 ignores;\n  decorator fn toMe(): implicit calls me, leafB;\n  fn r1(m: M): void throws X1 effects log { r2(); leafB(); add(m); }\n  fn r2(): void { r1(); }\n  @swallow @back fn selfy(): void throws X1, X3;\n  @toMe fn me(): void throws X5;\n  fn uses(m: M): void { r1(m); }";
                assert_eq!(inside(decls, "a.r1"), pair("a.X1", "a.log"));
                assert_eq!(inside(decls, "a.r2"), pair("", ""));
                assert_eq!(inside(decls, "a.selfy"), pair("a.X3 a.X4", ""));
                assert_eq!(inside(decls, "a.me"), pair("a.X5 a.X2", ""));
                assert_eq!(inside(decls, "a.uses"), pair("a.X1", "a.log"));
            },
        );
    t.case(
            "同じ名前の op: 名前の指す先は、先頭の宣言。後ろの宣言は、循環の op でなく、その宣言の中身から",
            || {
                let content = format!("namespace a {{\n{A}\n  fn twin(): void throws X1 {{ twin(); leafB(); }}\n  fn twin(): void throws X3 {{ twin(); leafB(); }}\n  fn user(): void {{ twin(); }}\n}}\n");
                let got = ir(&content);
                let exceptions = |name: &str| -> Vec<String> {
                    signed_of(&got, "a", name).into_iter().map(|(exceptions, ..)| exceptions.join(" ")).collect()
                };
                assert_eq!(exceptions("a.twin"), ["a.X1", "a.X1 a.X2 a.X3"]);
                assert_eq!(exceptions("a.user"), ["a.X1"]);
            },
        );
}

pub(super) fn analyzer_req72(t: &mut Suite) {
    const A: &str = "  model M { id: string; }\n  state s1: list<M>;\n  exception X1;\n  decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\n  effect fn add(m: M): effects s1.post;\n  read fn first(): M? reads s1;\n  fn leaf(m: M): M throws X1;\n  @tag fn tagged(): void;\n  fn reading(): void reads s1;\n  fn writing(): void effects add;";
    let pure = |decls: &str, name: &str| {
        let content = format!("namespace a {{\n{A}\n{decls}\n}}\n");
        let found = signed_of(&ir(&content), "a", name);
        found
            .into_iter()
            .map(|(_, _, pure)| pure)
            .collect::<Vec<bool>>()
    };
    let own_pure = |decls: &str, name: &str| {
        let content = format!("namespace a {{\n{A}\n{decls}\n}}\n");
        let found = signed_of(&at_own(&ir(&content)), "a", name);
        found
            .into_iter()
            .map(|(_, _, pure)| pure)
            .collect::<Vec<bool>>()
    };
    t.case(
            "`own.pure` は、デコレータと、運ばれたものを、見ない: `own` の読む state と効果がなく、呼ぶ op が、どれも純粋なら、真",
            || {
                let decls = "  decorator fn rd(): reads s1;\n  @rd fn carried(): void;\n  fn viaTagged(): void { tagged(); }\n  fn viaLeaf(m: M): void { val x = leaf(m); }";
                assert_eq!((pure(decls, "a.tagged"), own_pure(decls, "a.tagged")), (vec![false], vec![true]));
                assert_eq!((pure(decls, "a.carried"), own_pure(decls, "a.carried")), (vec![false], vec![true]));
                assert_eq!(own_pure(decls, "a.reading"), [false]);
                assert_eq!(own_pure(decls, "a.writing"), [false]);
                assert_eq!(own_pure(decls, "a.viaTagged"), [false]);
                assert_eq!(own_pure(decls, "a.viaLeaf"), [true]);
            },
        );
    t.case(
        "デコレータを持たず、読む state も、効果もない op は、純粋。例外は、問わない",
        || {
            assert_eq!(pure("", "a.leaf"), [true]);
            assert_eq!(pure("", "a.tagged"), [false]);
            assert_eq!(pure("", "a.reading"), [false]);
            assert_eq!(pure("", "a.writing"), [false]);
        },
    );
    t.case(
            "本体の中の呼び出し（中のブロックも）と、`calls` の op が、どれも純粋なら、純粋。指す先のない相手は、問わない",
            || {
                let decls = "  fn clean(m: M): M { nope(); return leaf(m); }\n  fn deep(m: M): void { for (val each of [m]) { clean(each); } }\n  fn dirty(m: M): void { for (val each of [m]) { tagged(); } }\n  fn listed(): void calls leaf, nope;\n  fn stained(): void calls leaf, tagged;\n  fn far(m: M): void { deep(m); }\n  fn farDirty(m: M): void { dirty(m); }";
                assert_eq!(pure(decls, "a.clean"), [true]);
                assert_eq!(pure(decls, "a.deep"), [true]);
                assert_eq!(pure(decls, "a.dirty"), [false]);
                assert_eq!(pure(decls, "a.listed"), [true]);
                assert_eq!(pure(decls, "a.stained"), [false]);
                assert_eq!(pure(decls, "a.far"), [true]);
                assert_eq!(pure(decls, "a.farDirty"), [false]);
            },
        );
    t.case(
            "循環の op は、呼ぶ op を、問わない（デコレータ、読む state、効果は、問う）。同じ名前の、後ろの宣言は、循環の op でない",
            || {
                let decls = "  fn p1(): void { p2(); tagged(); }\n  fn p2(): void { p1(); }\n  fn twin(): void { twin(); tagged(); }\n  fn twin(): void { twin(); tagged(); }\n  fn q(): void reads s1 { q(); }";
                assert_eq!(pure(decls, "a.p1"), [true]);
                assert_eq!(pure(decls, "a.p2"), [true]);
                assert_eq!(pure(decls, "a.twin"), [true, false]);
                assert_eq!(pure(decls, "a.q"), [false]);
            },
        );
}

pub(super) fn analyzer_req73(t: &mut Suite) {
    const A: &str = "  model M { id: string; }\n  state s1: list<M>;\n  state s2: list<M>;\n  exception X1;\n  exception X2;\n  exception X3;\n  exception X4;\n  exception X5;\n  classify K of M { A; B; }\n  classify Fail of any exception { Soft: any exception as X1; Hard: any exception as else; }\n  effect fn add(m: M): effects s1.post;\n  effect fn log(m: M): effects s2.post;\n  effect fn mark(): effects s2.post;\n  effect fn note(): throws X3 effects s2.post;\n  fn leafA(): void throws X1, X2;\n  fn leafB(): void throws X2;\n  fn halt(): never throws X4;\n  fn make(m: M): M throws X5;\n  fn both(): void { mark(); leafB(); }
  fn failThenAdd(m: M): void { leafB(); add(m); }
  fn maybe(m: M): void { match (m by K) { A => mark(); B => log(m); }; }";
    // 名前空間 `a` に、宣言 `decls` を書き、名前空間 `b` に、`others` を書いたときの、op `name` の `relations` と `successEffects`。
    let states = |decls: &str, others: &str, name: &str| {
        let content = format!("namespace a {{\n{A}\n{decls}\n}}\nnamespace b {{\n{others}\n}}\n");
        let space = name.split('.').next().unwrap_or_default();
        let mut found = states_of(&ir(&content), space, name);
        assert_eq!(found.len(), 1, "one op {name}");
        found.remove(0)
    };
    let pair = |relations: &str, success: &str| (relations.to_string(), success.to_string());
    // 名前空間 `a` に、宣言 `decls` を書いたときの、op `name` の `own` の `relations` と `successEffects`。
    let before = |decls: &str, name: &str| {
        let content = format!("namespace a {{\n{A}\n{decls}\n}}\n");
        let mut found = states_of(&at_own(&ir(&content)), "a", name);
        assert_eq!(found.len(), 1, "one op {name}");
        found.remove(0)
    };
    t.case(
            "`own` の状態は、デコレータを当てる前の、元の状態。op の状態は、元の状態に、出どころごとの結果を合わせたもの: 組の状態を決めた出どころ（結果の状態が、元の状態と違うか、元に、その組がない）が、どれも同じなら、その状態、違えば、`unknown`。決めた出どころがなければ、元の状態。どの出どころの結果にもない組は、`unknown`（デコレータが運ぶ効果と、同じデコレータの `throws` の節の例外との組も）",
            || {
                let decls = "  decorator fn recover(): catches X2 recovers;\n  decorator fn after(next: fn) { next(); mark(); }\n  decorator fn guard(next: fn): throws X5 prevents effects { next(); }\n  decorator fn guard2(next: fn): throws X5 prevents effects { next(); }\n  decorator fn keeps5(): throws X5 keeps effects;\n  @recover fn order(m: M): void { leafB(); add(m); }\n  @guard @keeps5 fn differ(m: M): void { add(m); }\n  @guard @guard2 fn agree(m: M): void { add(m); }\n  @recover @after fn one(m: M): void { leafB(); add(m); }\n  @after @recover fn one2(m: M): void { leafB(); add(m); }\n  @keeps5 @after fn apart(m: M): void { add(m); }\n  decorator fn before(next: fn) { mark(); next(); }\n  @before fn changed(): void { leafB(); mark(); }\n  decorator fn halting(): catches X2 halts mark;\n  @halting @after fn added(): void { leafB(); }\n  decorator fn carr(): throws X5 prevents effects effects mark;\n  @carr fn cp(m: M): void { add(m); }";
                let others = "";
                assert_eq!(before(decls, "a.order"), pair("a.X2/a.add=prevented", "a.add=kept"), "own of a.order");
                assert_eq!(states(decls, others, "a.order"), pair("", "a.add=unknown"), "a.order");
                assert_eq!(states(decls, others, "a.differ"), pair("a.X5/a.add=unknown", "a.add=kept"), "a.differ");
                assert_eq!(states(decls, others, "a.agree"), pair("a.X5/a.add=prevented", "a.add=kept"), "a.agree");
                assert_eq!(states(decls, others, "a.one"), pair("", "a.add=unknown a.mark=kept"), "a.one");
                assert_eq!(states(decls, others, "a.one2"), pair("", "a.add=unknown a.mark=kept"), "a.one2");
                assert_eq!(states(decls, others, "a.apart"), pair("a.X5/a.add=kept a.X5/a.mark=unknown", "a.add=kept a.mark=kept"), "a.apart");
                assert_eq!(before(decls, "a.changed"), pair("a.X2/a.mark=prevented", "a.mark=kept"), "own of a.changed");
                assert_eq!(states(decls, others, "a.changed"), pair("a.X2/a.mark=kept", "a.mark=kept"), "a.changed");
                assert_eq!(states(decls, others, "a.added"), pair("", "a.mark=unknown"), "a.added");
                assert_eq!(states(decls, others, "a.cp"), pair("a.X5/a.add=prevented a.X5/a.mark=unknown", "a.add=kept a.mark=kept"), "a.cp");
            },
        );
    t.case(
            "本体を持たない op: `calls` の相手の例外と効果の組と、その効果の成功の状態は、`unknown`。`throws` の節で足した例外と、`effects` の節で足した効果は、節の状態（`prevents` だけなら `prevented`、`keeps` だけなら `kept`、ほかは `unknown`）。足した効果の成功の状態は、`kept`。本体から出た例外は、`throws` の節に書いても、本体の文の状態のまま",
            || {
                let decls = "  fn decl(): void throws X1 prevents effects throws X2 keeps effects throws X4 effects mark, note;\n  fn mixedly(): void throws X1 keeps effects prevents effects throws X2 keeps effects throws X2 prevents effects throws X4 keeps effects throws X4, X5 keeps effects effects mark;\n  fn via(): void throws X5 prevents effects effects note calls both;\n  fn written(m: M): void throws X2 prevents effects { add(m); leafB(); }";
                let others = "";
                assert_eq!(states(decls, others, "a.decl"), pair("a.X1/a.mark=prevented a.X1/a.note=prevented a.X2/a.mark=kept a.X2/a.note=kept a.X4/a.mark=unknown a.X4/a.note=unknown", "a.mark=kept a.note=kept"), "a.decl");
                assert_eq!(states(decls, others, "a.mixedly"), pair("a.X1/a.mark=unknown a.X2/a.mark=unknown a.X4/a.mark=kept a.X5/a.mark=kept", "a.mark=kept"), "a.mixedly");
                assert_eq!(states(decls, others, "a.via"), pair("a.X2/a.mark=unknown a.X2/a.note=unknown a.X5/a.mark=prevented a.X5/a.note=prevented", "a.mark=unknown a.note=kept"), "a.via");
                assert_eq!(states(decls, others, "a.written"), pair("a.X2/a.add=kept", "a.add=kept"), "a.written");
            },
        );
    t.case(
            "本体の文: 書いた順に辿る。例外の出どころは、そのときの状態。同じ例外の出どころが、いくつもあれば、合流。成功の状態は、終わりまで進んだときの状態",
            || {
                let decls = "  fn seq(m: M): void { leafA(); add(m); leafB(); log(m); }";
                let others = "";
                assert_eq!(states(decls, others, "a.seq"), pair("a.X1/a.add=prevented a.X1/a.log=prevented a.X2/a.add=unknown a.X2/a.log=prevented", "a.add=kept a.log=kept"), "a.seq");
            },
        );
    t.case(
            "相手の状態: effect は、成功の状態が `kept`、効果の投げる例外との組が `prevented`。op は、その op の状態を、今の状態に続ける。相手の効果でない効果は、今の状態のまま",
            || {
                let decls = "  fn seq(m: M): void { leafA(); add(m); leafB(); log(m); }\n  fn eff(m: M): void { add(m); note(); s2.post(m); leafB(); }\n  fn outerly(m: M): void { log(m); both(); seq(m); }\n  fn mixes(m: M): void { match (m by K) { A => add(m); B => mark(); }; failThenAdd(m); }\n  fn stays(m: M): void { mark(); maybe(m); leafB(); }";
                let others = "";
                assert_eq!(states(decls, others, "a.eff"), pair("a.X3/a.add=kept a.X3/a.note=prevented a.X3/a.s2.post=prevented a.X2/a.add=kept a.X2/a.note=kept a.X2/a.s2.post=kept", "a.add=kept a.note=kept a.s2.post=kept"), "a.eff");
                assert_eq!(states(decls, others, "a.outerly"), pair("a.X2/a.log=kept a.X2/a.mark=kept a.X2/a.add=unknown a.X1/a.log=kept a.X1/a.mark=kept a.X1/a.add=prevented", "a.log=kept a.mark=kept a.add=kept"), "a.outerly");
                assert_eq!(states(decls, others, "a.mixes"), pair("a.X2/a.add=unknown a.X2/a.mark=unknown", "a.add=kept a.mark=unknown"), "a.mixes");
                assert_eq!(states(decls, others, "a.stays"), pair("a.X2/a.mark=kept a.X2/a.log=unknown", "a.mark=kept a.log=unknown"), "a.stays");
            },
        );
    t.case(
            "`throw 例外` は、今の状態で、その例外の出どころになり、進まない。`match` は、アームごとに、今の状態から辿り、進んだアームの状態を、合流。値を持つ文と、ブロックのアームの、最後の値も、辿る",
            || {
                let decls = "  fn arms(m: M): void { match (m by K) { A => add(m); B => throw X4; }; log(m); leafB(); }\n  fn joined(m: M): void { match (m by K) { A => add(m); B => { mark(); log(m); }; }; leafB(); }\n  fn valued(m: M): void {\n    val v = match (m by K) { A => { mark(); return make(m); }; B => m; };\n  }\n  fn held(m: M): void {\n    mark();\n    val x = make(m);\n  }\n  fn put(m: M): void {\n    mark();\n    val q;\n    q = make(m);\n  }\n  fn gathers(ms: M[]): M[] {\n    val all;\n    for (val each of ms) { mark(); all collect make(each); }\n    return all;\n  }\n  fn back(m: M): M {\n    mark();\n    return make(m);\n  }";
                let others = "";
                assert_eq!(states(decls, others, "a.arms"), pair("a.X4/a.add=prevented a.X4/a.log=prevented a.X2/a.add=kept a.X2/a.log=kept", "a.add=kept a.log=kept"), "a.arms");
                assert_eq!(states(decls, others, "a.joined"), pair("a.X2/a.add=unknown a.X2/a.mark=unknown a.X2/a.log=unknown", "a.add=unknown a.mark=unknown a.log=unknown"), "a.joined");
                assert_eq!(states(decls, others, "a.valued"), pair("a.X5/a.mark=kept", "a.mark=unknown"), "a.valued");
                assert_eq!(states(decls, others, "a.held"), pair("a.X5/a.mark=kept", "a.mark=kept"), "a.held");
                assert_eq!(states(decls, others, "a.put"), pair("a.X5/a.mark=kept", "a.mark=kept"), "a.put");
                assert_eq!(states(decls, others, "a.gathers"), pair("a.X5/a.mark=kept", "a.mark=unknown"), "a.gathers");
                assert_eq!(states(decls, others, "a.back"), pair("a.X5/a.mark=kept", "a.mark=kept"), "a.back");
            },
        );
    t.case(
            "進まない本体の、成功の状態は、`prevented`。進むアームのない `match` と、`returns` が `never` の op の呼び出しは、進まない。その後ろに書いた例外の組は、`unknown`",
            || {
                let decls = "  fn always(m: M): void { add(m); match (m by K) { A => throw X4; B => throw X5; }; log(m); }\n  fn dead(m: M): void { add(m); halt(); leafB(); }\n  fn spins(ms: M[]): void { mark(); for (val each of ms) { add(each); halt(); } leafB(); }";
                let others = "";
                assert_eq!(states(decls, others, "a.always"), pair("a.X4/a.add=kept a.X4/a.log=prevented a.X5/a.add=kept a.X5/a.log=prevented", "a.add=prevented a.log=prevented"), "a.always");
                assert_eq!(states(decls, others, "a.dead"), pair("a.X4/a.add=kept a.X2/a.add=unknown", "a.add=prevented"), "a.dead");
                assert_eq!(states(decls, others, "a.spins"), pair("a.X4/a.mark=kept a.X4/a.add=kept a.X2/a.mark=kept a.X2/a.add=prevented", "a.mark=kept a.add=prevented"), "a.spins");
            },
        );
    t.case(
            "`for` の回の初めの状態は、`for` の前の状態と、`body` を進んだ状態の、合流。`for` の後ろも、その状態。`disjoint` は、書いた順",
            || {
                let decls = "  fn early(ms: M[]): void { for (val each of ms) { leafB(); add(each); } }\n  fn late(ms: M[], m: M): void { for (val each of ms) { add(each); leafB(); } val w = make(m); }\n  fn kept(ms: M[]): void { mark(); for (val each of ms) { mark(); leafB(); } }\n  fn apart(m: M): void { disjoint { add(m); leafB(); } }";
                let others = "";
                assert_eq!(states(decls, others, "a.early"), pair("a.X2/a.add=unknown", "a.add=unknown"), "a.early");
                assert_eq!(states(decls, others, "a.late"), pair("a.X2/a.add=kept a.X5/a.add=unknown", "a.add=unknown"), "a.late");
                assert_eq!(states(decls, others, "a.kept"), pair("a.X2/a.mark=kept", "a.mark=kept"), "a.kept");
                assert_eq!(states(decls, others, "a.apart"), pair("a.X2/a.add=kept", "a.add=kept"), "a.apart");
            },
        );
    t.case(
            "try: `body` の中の出どころは、その try の受ける例外の出どころ。受ける例外ごとに、その出どころの状態の合流から、`catch.body` を辿る。先へ進む状態は、`body` を進んだ状態と、`catch.body` を進んだ状態の、合流。受ける例外がなければ、`catch.body` を辿らない。代わりの名前の例外は、出どころにならない",
            || {
                let decls = "  fn tried(m: M): void { try { add(m); leafA(); log(m); } catch (e) { leafB(); } }\n  fn again(m: M): void { try { leafA(); add(m); leafB(); } catch (e) { throw e; } }\n  fn quiet(m: M): void { try { mark(); } catch (e) { add(m); leafB(); } }\n  fn ends(m: M): void { try { add(m); halt(); } catch (e) { throw e; } mark(); }\n  fn lost(m: M): void { try { match (m by K) { A => throw Nope; B => add(m); }; } catch (e) { leafB(); } }";
                let others = "";
                assert_eq!(states(decls, others, "a.tried"), pair("a.X2/a.add=kept a.X2/a.log=prevented", "a.add=kept a.log=unknown"), "a.tried");
                assert_eq!(states(decls, others, "a.again"), pair("a.X1/a.add=prevented a.X2/a.add=unknown", "a.add=kept"), "a.again");
                assert_eq!(states(decls, others, "a.quiet"), pair("a.X2/a.mark=unknown a.X2/a.add=unknown", "a.mark=kept a.add=prevented"), "a.quiet");
                assert_eq!(states(decls, others, "a.ends"), pair("a.X4/a.add=kept a.X4/a.mark=prevented", "a.add=prevented a.mark=prevented"), "a.ends");
                assert_eq!(states(decls, others, "a.lost"), pair("a.X2/a.add=unknown", "a.add=kept"), "a.lost");
            },
        );
    t.case(
            "`catch.body` の中の、受けた例外を対象にする `match` は、その例外の当たるケースを持つアームだけを、辿る。受けた例外の名前は、いちばん内側の、囲む catch",
            || {
                let decls = "  fn only(m: M): void { try { leafB(); } catch (e by Fail) { Soft => add(m); Hard => throw e; } }\n  fn nested(m: M): void {\n    try {\n      try { leafA(); } catch (e) { add(m); throw e; }\n    } catch (f by Fail) {\n      Soft => throw f;\n      Hard => log(m);\n    }\n  }\n  fn shadow(): void {\n    try { leafA(); } catch (e) {\n      try { note(); } catch (e) { throw e; }\n    }\n  }\n  fn shadowed(m: M): void {\n    try { leafA(); } catch (e) {\n      try { note(); } catch (e by Fail) { Soft => add(m); Hard => throw e; }\n    }\n  }";
                let others = "";
                assert_eq!(states(decls, others, "a.only"), pair("a.X2/a.add=prevented", "a.add=prevented"), "a.only");
                assert_eq!(states(decls, others, "a.nested"), pair("a.X1/a.add=kept a.X1/a.log=prevented", "a.add=unknown a.log=unknown"), "a.nested");
                assert_eq!(states(decls, others, "a.shadow"), pair("a.X3/a.note=prevented", "a.note=unknown"), "a.shadow");
                assert_eq!(states(decls, others, "a.shadowed"), pair("a.X3/a.note=prevented a.X3/a.add=prevented", "a.note=unknown a.add=prevented"), "a.shadowed");
            },
        );
    t.case(
            "運ばれた効果: 足した効果は、節の状態と、成功の `kept`。前からある効果は、節の状態と違う組と、`kept` でない成功の状態が、`unknown`。続けて、効果の投げる例外: 自分の効果との組は、`prevented`（前からあり、`prevented` でなければ、`unknown`）、ほかの効果との組は、`unknown`",
            || {
                let decls = "  decorator fn carries(): effects note;\n  @carries fn fresh(): void throws X5 prevents effects effects mark;\n  @carries fn had(): void throws X5 prevents effects { note(); leafB(); }\n  @carries fn gone(): void { note(); halt(); }\n  @carries fn same(): void throws X3 prevents effects;\n  @carries fn clash(): void throws X2 prevents effects { note(); leafB(); }";
                let others = "";
                assert_eq!(states(decls, others, "a.fresh"), pair("a.X5/a.mark=prevented a.X5/a.note=prevented a.X3/a.mark=unknown a.X3/a.note=prevented", "a.mark=kept a.note=kept"), "a.fresh");
                assert_eq!(states(decls, others, "a.had"), pair("a.X3/a.note=unknown a.X2/a.note=unknown a.X5/a.note=prevented", "a.note=kept"), "a.had");
                assert_eq!(states(decls, others, "a.gone"), pair("a.X3/a.note=unknown a.X4/a.note=unknown", "a.note=unknown"), "a.gone");
                assert_eq!(states(decls, others, "a.same"), pair("a.X3/a.note=prevented", "a.note=kept"), "a.same");
                assert_eq!(states(decls, others, "a.clash"), pair("a.X3/a.note=unknown a.X2/a.note=unknown", "a.note=kept"), "a.clash");
            },
        );
    t.case(
            "運ばれた呼び出し: 相手の例外と、今の効果の組、相手の効果と、今の例外の組、相手の効果の成功の状態は、`unknown`",
            || {
                let decls = "  decorator fn calling(): implicit calls both;\n  @calling fn cc(): void { note(); }\n  @calling fn thrown(m: M): void { add(m); leafB(); }\n  @calling fn caused(m: M): void { mark(); val x = make(m); }";
                let others = "";
                assert_eq!(states(decls, others, "a.cc"), pair("a.X3/a.note=prevented a.X3/a.mark=unknown a.X2/a.note=unknown a.X2/a.mark=unknown", "a.note=kept a.mark=unknown"), "a.cc");
                assert_eq!(states(decls, others, "a.thrown"), pair("a.X2/a.add=unknown a.X2/a.mark=unknown", "a.add=kept a.mark=unknown"), "a.thrown");
                assert_eq!(states(decls, others, "a.caused"), pair("a.X5/a.mark=unknown a.X2/a.mark=unknown", "a.mark=unknown"), "a.caused");
            },
        );
    t.case(
            "本体を持つデコレータ: 結果の状態は、その本体の文の状態。包んだ関数の呼び出しの状態は、元の状態。`throws` の節の例外のうち、ここで足したものだけが、節の状態",
            || {
                let decls = "  decorator fn before(next: fn) { mark(); next(); }\n  decorator fn after(next: fn) { next(); mark(); }\n  decorator fn guard(next: fn): throws X5 prevents effects { next(); }\n  @before fn b(): void { leafB(); }\n  @after fn c(m: M): void { add(m); leafB(); }\n  @guard fn g(m: M): void { add(m); leafB(); }\n  @guard fn own(): void throws X5 keeps effects effects mark;\n  decorator fn split(next: fn): throws X4 prevents effects throws X5 keeps effects { next(); }\n  @split fn s(m: M): void { add(m); }";
                let others = "";
                assert_eq!(states(decls, others, "a.b"), pair("a.X2/a.mark=kept", "a.mark=kept"), "a.b");
                assert_eq!(states(decls, others, "a.c"), pair("a.X2/a.add=kept a.X2/a.mark=prevented", "a.add=kept a.mark=kept"), "a.c");
                assert_eq!(states(decls, others, "a.g"), pair("a.X2/a.add=kept a.X5/a.add=prevented", "a.add=kept"), "a.g");
                assert_eq!(states(decls, others, "a.own"), pair("a.X5/a.mark=kept", "a.mark=kept"), "a.own");
                assert_eq!(states(decls, others, "a.s"), pair("a.X4/a.add=prevented a.X5/a.add=kept", "a.add=kept"), "a.s");
            },
        );
    t.case(
            "本体を持たないデコレータの `catches`: `recovers` と `ignores` は、除く例外との組が `kept` でない効果の、成功の状態を、`unknown`。`halts` は、足した効果の組と、成功の状態が、`prevented`。続けて、効果の投げる例外（効果を、ここで足さなければ、どの効果も、ほかの効果）",
            || {
                let decls = "  decorator fn recover(): catches X2 recovers;\n  decorator fn ignore(): catches X2 ignores;\n  decorator fn halting(): catches X2 halts note;\n  @recover fn r(m: M): void { add(m); leafB(); log(m); }\n  @ignore fn i(m: M): void { add(m); leafB(); log(m); }\n  @halting fn h(m: M): void { add(m); leafB(); }\n  @halting fn h2(): void { note(); leafB(); }\n  @halting fn h3(m: M): void throws X1 { add(m); leafB(); }\n  @halting fn h4(m: M): void { leafB(); add(m); }\n  @recover fn ru(m: M): void { leafB(); add(m); leafB(); }";
                let others = "";
                assert_eq!(states(decls, others, "a.r"), pair("", "a.add=kept a.log=unknown"), "a.r");
                assert_eq!(states(decls, others, "a.i"), pair("", "a.add=kept a.log=unknown"), "a.i");
                assert_eq!(states(decls, others, "a.h"), pair("a.X3/a.add=unknown a.X3/a.note=prevented", "a.add=kept a.note=prevented"), "a.h");
                assert_eq!(states(decls, others, "a.h2"), pair("a.X3/a.note=unknown", "a.note=kept"), "a.h2");
                assert_eq!(states(decls, others, "a.h3"), pair("a.X1/a.add=unknown a.X1/a.note=prevented a.X3/a.add=unknown a.X3/a.note=prevented", "a.add=kept a.note=prevented"), "a.h3");
                assert_eq!(states(decls, others, "a.h4"), pair("a.X3/a.add=unknown a.X3/a.note=prevented", "a.add=kept a.note=prevented"), "a.h4");
                assert_eq!(states(decls, others, "a.ru"), pair("", "a.add=unknown"), "a.ru");
            },
        );
    t.case(
            "節を足す（本体を持たないデコレータの `throws` と、外から見るときの `outer throws`）: 節の例外と、今の効果の組を、その節一つの、節の状態にする。前からある例外は、状態が違えば、`unknown`。`$param:名前` は、適用の引数の値の名前",
            || {
                let decls = "  decorator fn limited(): throws X5 prevents effects;\n  decorator fn twice(): throws X5 prevents effects throws X5 keeps effects;\n  decorator fn turn(x: any exception): throws x keeps effects;\n  decorator fn parted(): throws X4 prevents effects throws X5 keeps effects;\n  @parted fn pt(m: M): void { add(m); }\n  decorator fn gate(): outer throws X4 prevents effects;\n  decorator fn inside(next: fn): outer throws X4 keeps effects { next(); }\n  @limited fn l(m: M): void { add(m); leafB(); }\n  @limited fn differs(m: M): void throws X5 keeps effects { add(m); }\n  @limited fn agrees(m: M): void throws X5 prevents effects { add(m); }\n  @twice fn t(m: M): void { add(m); }\n  @turn(X1) fn p(m: M): void { add(m); }\n  @gate export fn open(): void { mark(); leafB(); }\n  @inside export fn held(): void { mark(); leafB(); }\n  fn near(): void { open(); held(); }";
                let others = "  fn far(): void { a.open(); }\n  fn farther(): void { a.held(); }";
                assert_eq!(states(decls, others, "a.l"), pair("a.X2/a.add=kept a.X5/a.add=prevented", "a.add=kept"), "a.l");
                assert_eq!(states(decls, others, "a.differs"), pair("a.X5/a.add=unknown", "a.add=kept"), "a.differs");
                assert_eq!(states(decls, others, "a.agrees"), pair("a.X5/a.add=prevented", "a.add=kept"), "a.agrees");
                assert_eq!(states(decls, others, "a.t"), pair("a.X5/a.add=unknown", "a.add=kept"), "a.t");
                assert_eq!(states(decls, others, "a.p"), pair("a.X1/a.add=kept", "a.add=kept"), "a.p");
                assert_eq!(states(decls, others, "a.pt"), pair("a.X4/a.add=prevented a.X5/a.add=kept", "a.add=kept"), "a.pt");
                assert_eq!(states(decls, others, "a.open"), pair("a.X2/a.mark=kept", "a.mark=kept"), "a.open");
                assert_eq!(states(decls, others, "a.near"), pair("a.X2/a.mark=kept", "a.mark=kept"), "a.near");
                assert_eq!(states(decls, others, "b.far"), pair("a.X2/a.mark=kept a.X4/a.mark=prevented", "a.mark=kept"), "b.far");
                assert_eq!(states(decls, others, "b.farther"), pair("a.X2/a.mark=kept a.X4/a.mark=kept", "a.mark=kept"), "b.farther");
            },
        );
    t.case(
            "循環の op: 中身と、本体を持つデコレータの置き換えを飛ばす。節の状態と、デコレータの `throws` の節の状態は、決まる。運ばれた呼び出しのうち、相手が循環の op のものを、飛ばす",
            || {
                let decls = "  decorator fn guard(next: fn): throws X5 prevents effects { next(); mark(); }\n  @guard fn ping(): void throws X1 keeps effects effects note calls pong;\n  fn pong(): void { ping(); }\n  decorator fn toMe(): implicit calls me, both;\n  @toMe fn me(): void throws X5 keeps effects effects note;";
                let others = "";
                assert_eq!(states(decls, others, "a.ping"), pair("a.X1/a.note=kept a.X5/a.note=prevented", "a.note=kept"), "a.ping");
                assert_eq!(states(decls, others, "a.me"), pair("a.X5/a.note=kept a.X5/a.mark=unknown a.X2/a.note=unknown a.X2/a.mark=unknown", "a.note=kept a.mark=unknown"), "a.me");
            },
        );
    t.case(
            "同じ名前の op: 後ろの宣言は、その宣言の中身から",
            || {
                let content = format!("namespace a {{\n{A}\n  fn twin(m: M): void {{ add(m); leafB(); }}\n  fn twin(m: M): void {{ leafB(); add(m); }}\n}}\n");
                let pairs = [pair("a.X2/a.add=kept", "a.add=kept"), pair("a.X2/a.add=prevented", "a.add=kept")];
                assert_eq!(states_of(&ir(&content), "a", "a.twin"), pairs);
            },
        );
}
