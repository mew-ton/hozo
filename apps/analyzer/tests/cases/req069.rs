//! `Requirement.ANALYZER_REQ69` のケース。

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
