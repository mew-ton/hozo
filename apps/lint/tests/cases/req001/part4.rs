use super::*;

pub(super) fn cases(t: &mut Suite) {
    t.case(
            "EFF_REQ2: 循環は、デコレータが運ぶ呼び出しも、辿る",
            || {
                assert_signed(
                    "namespace a {\n  state s: list<string>;\n  effect fn e(x: string): effects s.post;\n  fn note();\n  decorator calling for op, read: implicit calls carried;\n  @calling\n  fn carried(): effects e {\n    note();\n  }\n}\n",
                    &[],
                    &[],
                );
            },
        );
    t.case(
            "`decorator fn` の本体にも、op の判定を当てる。当てないのは、`val` の数（WIRE_REQ6）、いちばん外の `return`（WIRE_REQ3）、`extern` の op の呼び出し（WIRE_REQ20）",
            || {
                assert_wired(
                    "namespace b {\n  state rows: list<string>;\n  read fn first(): string? reads rows;\n  effect fn add(x: string): effects rows.post;\n  fn hidden(): string;\n  exception X;\n  fn fail(): never throws X;\n}\nnamespace a {\n  model M { id: string; }\n  classify C of M { A; B; }\n  state own: list<string>;\n  state one: single<string>;\n  fn leaf(): string;\n  @extern(\"legacy.go:Find\")\n  fn legacy(): string;\n  decorator fn around(next: fn, label: string, m: M, xs: string[]) {\n    val label = leaf();\n    val unused = leaf();\n    val late: string;\n    val twice = legacy();\n    val all: string[];\n    twice = late;\n    all collect leaf();\n    for (val item of xs) {\n      return item;\n    }\n    val picked = match (m by C) {\n      A => { leaf(); };\n      B => twice;\n    };\n    b.fail();\n    b.hidden();\n    b.add(picked);\n    val got = b.first();\n    one.post(twice);\n    own.put(twice);\n    next();\n    disjoint {\n      leaf();\n      {\n        try {\n          leaf();\n        } catch (e) {\n          leaf();\n        }\n      }\n    }\n    return leaf();\n  }\n  decorator fn bodiless(label: string);\n}\n",
                    (2, 3),
                    &["TYPE_REQ8"],
                    &[
                        ("WIRE_REQ3", "A => {"),
                        ("WIRE_REQ4", "val lab"),
                        ("WIRE_REQ8", "val un"),
                        ("WIRE_REQ8", "val go"),
                        ("WIRE_REQ9", "b.fail"),
                        ("WIRE_REQ10", "late;"),
                        ("WIRE_REQ11", "twice = la"),
                        ("WIRE_REQ12", "val lat"),
                        ("WIRE_REQ12", "val al"),
                        ("WIRE_REQ13", "return i"),
                        ("WIRE_REQ14", "all co"),
                        ("WIRE_REQ18", "decorator fn a"),
                        ("NS_REQ4", "b.fail"),
                        ("NS_REQ4", "b.hidd"),
                        ("NS_REQ5", "b.add("),
                        ("NS_REQ5", "b.firs"),
                        ("STATE_REQ1", "one.po"),
                        ("STATE_REQ6", "own.pu"),
                    ],
                );
            },
        );
    t.case(
            "例外の本体: `return`、名前、`val` の判定と、WIRE_REQ17、WIRE_REQ21。`val` の数と、入れ子は、見ない。集める文、`disjoint`、`for`、`try`、`throw` の文は、誤り一つで、その中は、見ない",
            || {
                assert_wired(
                    "namespace a {\n  model Body { note: string; size: int; }\n  classify C of string { A; B; }\n  fn lookup(): string;\n  exception Plain(note: string);\n  exception NoReturn(note: string): Body {\n    val x = note;\n  }\n  exception Early(note: string): Body {\n    return { note: note, size: 1 };\n    val note = \"a\";\n    val unused = \"b\";\n    val late: string;\n    val seen = late;\n    val kept = seen;\n    val twice = \"c\";\n    twice = \"d\";\n  }\n  exception Forbidden(note: string, items: string[]): Body {\n    val text = match (note by C) { A => lookup(); B => \"x\"; };\n    val gathered = \"g\";\n    val all: string[];\n    all collect gathered;\n    for (val item of items) {\n      val item = lookup();\n      return { note: item, size: 1 };\n    }\n    disjoint {\n      lookup();\n      lookup();\n    }\n    try {\n      lookup();\n    } catch (e) {\n      lookup();\n    }\n    match (note by C) {\n      A => throw Plain(note);\n      B => { return { note: note, size: 2 }; };\n    }\n    match (note by C) {\n      A => { throw Plain(note); };\n      B => { lookup(); };\n    }\n    return { note: text, size: 3 };\n  }\n}\n",
                    (1, 1),
                    &["TYPE_REQ16"],
                    &[
                        ("WIRE_REQ3", "exception N"),
                        ("WIRE_REQ8", "val x "),
                        ("WIRE_REQ3", "return { note: note, size: 1"),
                        ("WIRE_REQ4", "val no"),
                        ("WIRE_REQ8", "val un"),
                        ("WIRE_REQ8", "val ke"),
                        ("WIRE_REQ8", "val tw"),
                        ("WIRE_REQ10", "late;"),
                        ("WIRE_REQ11", "twice = \"d"),
                        ("WIRE_REQ12", "val la"),
                        ("WIRE_REQ8", "val gathered"),
                        ("WIRE_REQ12", "val al"),
                        ("WIRE_REQ13", "return { note: note, size: 2"),
                        ("WIRE_REQ17", "lookup(); B"),
                        ("WIRE_REQ17", "all co"),
                        ("WIRE_REQ17", "for (v"),
                        ("WIRE_REQ17", "disjoi"),
                        ("WIRE_REQ17", "try {"),
                        ("WIRE_REQ17", "throw Plain(note);\n"),
                        ("WIRE_REQ17", "throw Plain(note); "),
                        ("WIRE_REQ17", "lookup(); }"),
                        ("WIRE_REQ21", "match (note by C) { A => lookup"),
                        ("WIRE_REQ21", "match (note by C) {\n      A => throw"),
                        ("WIRE_REQ21", "match (note by C) {\n      A => {"),
                    ],
                );
            },
        );
    t.case(
            "代わりの名前を指す呼び出しは、どの判定も、黙る。見えている名前を指さない、値を入れる文と、集める文も、黙るが、その式の読み出しは、数える",
            || {
                assert_wired(
                    "namespace a {\n  model Body { note: string; }\n  fn f(m: string, ms: string[]) {\n    val x = m;\n    val y = m;\n    gone = x;\n    for (val each of ms) {\n      lost collect y;\n    }\n    nowhere(m);\n    b.nowhere(m);\n  }\n  exception E(note: string): Body {\n    val z = nowhere();\n    return { note: z };\n  }\n}\n",
                    (5, 3),
                    &["RES_REQ1", "RES_REQ1", "RES_REQ1", "RES_REQ1", "RES_REQ1"],
                    &[
                    ],
                );
            },
        );
    t.case(
            "`calls` の節の要素にも、呼び出しの判定を当てる。位置は、op。`extern` の付いた op は、`extern` の op を呼べる",
            || {
                assert_wired(
                    "namespace b {\n  state rows: list<string>;\n  read fn first(): string? reads rows;\n  effect fn add(x: string): effects rows.post;\n  fn hidden(): string;\n  export fn open(): string;\n}\nnamespace a {\n  state own: list<string>;\n  state one: single<string>;\n  state maybe: nullable<string>;\n  read fn mine(): string? reads maybe;\n  effect fn keep(x: string): effects own.post;\n  fn near(): string;\n  @extern(\"legacy.go:Find\")\n  fn legacy(): string;\n  fn allowed(): calls b.open, near, mine, keep, own.post, one.put, maybe.post, maybe.put, maybe.delete;\n  fn viaHidden(): calls b.hidden;\n  fn viaRead(): calls b.first;\n  fn viaEffect(): calls b.add;\n  fn viaPost(): calls one.post;\n  fn viaDelete(): calls one.delete;\n  fn viaPut(): calls own.put;\n  fn viaListDelete(): calls own.delete;\n  fn viaExtern(): calls legacy;\n  @extern(\"legacy.go:Other\")\n  fn other(): calls legacy;\n}\n",
                    (5, 3),
                    &[],
                    &[
                        ("NS_REQ4", "fn viaH"),
                        ("NS_REQ5", "fn viaR"),
                        ("NS_REQ5", "fn viaEf"),
                        ("STATE_REQ1", "fn viaPo"),
                        ("STATE_REQ1", "fn viaD"),
                        ("STATE_REQ6", "fn viaPu"),
                        ("STATE_REQ6", "fn viaL"),
                        ("WIRE_REQ20", "fn viaEx"),
                    ],
                );
            },
        );
    t.case(
            "WIRE_REQ18 の点数: `for` は 1、`disjoint for`、`disjoint`、`try`、`match` は 2。受けた例外の `match` だけの `catch` は、`try` の一部。式の `match` と、アームの値の `match` も、数える",
            || {
                assert_wired(
                    "namespace a {\n  model M { id: string; }\n  classify C of M { A; B; }\n  exception Failed;\n  exception Broken;\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  fn leaf(): string;\n  fn take(x: string);\n  fn send(): throws Failed, Broken;\n  fn loops(xs: string[]) {\n    for (val x of xs) {\n      for (val y of xs) {\n        take(y);\n      }\n      take(x);\n    }\n  }\n  fn disjointFor(xs: string[]) {\n    disjoint for (val x of xs) {\n      for (val y of xs) {\n        take(y);\n      }\n    }\n  }\n  fn tried(xs: string[]) {\n    try {\n      for (val x of xs) {\n        take(x);\n      }\n      send();\n    } catch (e) {\n      take(\"a\");\n    }\n  }\n  fn caught(xs: string[]) {\n    try {\n      send();\n    } catch (e) {\n      for (val x of xs) {\n        take(x);\n      }\n    }\n  }\n  fn caughtMatch() {\n    try {\n      send();\n    } catch (e by Failure) {\n      Soft => { take(\"a\"); };\n      Rest => { take(\"b\"); };\n    }\n  }\n  fn caughtMatchDeep(xs: string[]) {\n    try {\n      send();\n    } catch (e by Failure) {\n      Soft => { take(\"a\"); };\n      Rest => {\n        for (val x of xs) {\n          take(x);\n        }\n      };\n    }\n  }\n  fn disjointed(xs: string[]) {\n    disjoint {\n      take(\"a\");\n      {\n        for (val x of xs) {\n          take(x);\n        }\n      }\n    }\n  }\n  fn matched(m: M, xs: string[]) {\n    match (m by C) {\n      A => {\n        for (val x of xs) {\n          take(x);\n        }\n      };\n      B => take(\"b\");\n    }\n  }\n  fn valMatch(m: M, xs: string[]) {\n    val v = match (m by C) {\n      A => {\n        for (val x of xs) {\n          take(x);\n        }\n        return \"x\";\n      };\n      B => \"y\";\n    };\n    take(v);\n  }\n  fn assignMatch(m: M, xs: string[]) {\n    val v: string;\n    v = match (m by C) {\n      A => {\n        for (val x of xs) {\n          take(x);\n        }\n        return \"x\";\n      };\n      B => \"y\";\n    };\n    take(v);\n  }\n  fn collectMatch(m: M, xs: string[]) {\n    val all: string[];\n    for (val x of xs) {\n      all collect match (m by C) {\n        A => { return x; };\n        B => \"y\";\n      };\n    }\n    take2(all);\n  }\n  fn take2(xs: string[]);\n  fn returnMatch(m: M): string {\n    return match (m by C) {\n      A => {\n        return match (m by C) { A => { return \"x\"; }; B => \"y\"; };\n      };\n      B => \"z\";\n    };\n  }\n  fn flat(m: M): string {\n    return match (m by C) { A => { return \"x\"; }; B => \"y\"; };\n  }\n}\n",
                    (9, 2),
                    &[],
                    &[
                        ("WIRE_REQ18", "fn disjointF"),
                        ("WIRE_REQ18", "fn tri"),
                        ("WIRE_REQ18", "fn caught("),
                        ("WIRE_REQ18", "fn caughtMatchD"),
                        ("WIRE_REQ18", "fn disjointe"),
                        ("WIRE_REQ18", "fn mat"),
                        ("WIRE_REQ18", "fn val"),
                        ("WIRE_REQ18", "fn ass"),
                        ("WIRE_REQ18", "fn col"),
                        ("WIRE_REQ18", "fn ret"),
                    ],
                );
            },
        );
    t.case(
            "WIRE_REQ6 が数えるのは、op の本体の `val` の文のすべて: 入れ子のブロックの中も、見えている名前と同じ名前の `val` も。上限と同じ数は、誤りにしない",
            || {
                assert_wired(
                    "namespace a {\n  model M { id: string; }\n  classify C of M { A; B; }\n  model Body { note: string; }\n  fn leaf(): string;\n  fn take(x: string);\n  fn two() {\n    val p = leaf();\n    val q = p;\n    take(q);\n  }\n  fn nested(m: M, xs: string[]) {\n    val p = leaf();\n    for (val item of xs) {\n      val q = item;\n      take(q);\n    }\n    match (m by C) {\n      A => {\n        val r = p;\n        take(r);\n      };\n      B => take(p);\n    }\n  }\n  fn shadowed(p: string) {\n    val q = p;\n    val q = leaf();\n    val p = q;\n  }\n  exception Many(note: string): Body {\n    val p = note;\n    val q = p;\n    val r = q;\n    return { note: r };\n  }\n}\n",
                    (2, 9),
                    &[],
                    &[
                        ("WIRE_REQ6", "fn nes"),
                        ("WIRE_REQ4", "val q = l"),
                        ("WIRE_REQ4", "val p = q"),
                        ("WIRE_REQ6", "fn sha"),
                    ],
                );
            },
        );
    t.case(
            "読み出しは、値の中の値（レコードのフィールド、並びの要素、`??` の両辺）、`for` の並び、`match` の対象、アームの値と呼び出しの引数、`throw` の引数でも、数える",
            || {
                assert_wired(
                    "namespace a {\n  model M { id: string; tags: string[]; }\n  classify C of string { A; B; }\n  exception X(id: string);\n  fn take(m: M);\n  fn tags(xs: string[]);\n  fn used(id: string?, xs: string[]): throws X {\n    val inRecord = \"a\";\n    val inList = \"b\";\n    val inCoalesce = id;\n    val inFallback = \"c\";\n    val inSeq = xs;\n    val inSubject = \"d\";\n    val inThrow = \"e\";\n    val inArmThrow = \"f\";\n    val inArmValue = \"g\";\n    val inArmCall = \"h\";\n    take({ id: inRecord, tags: [inList] });\n    val joined = inCoalesce ?? inFallback;\n    for (val each of inSeq) {\n      tags([each]);\n    }\n    val picked = match (inSubject by C) { A => inArmValue; B => throw X(inArmThrow); };\n    match (picked by C) { A => tags([inArmCall]); B => tags([joined]); };\n    match (picked by C) { A => { throw X(inThrow); }; B => tags(xs); };\n  }\n  fn early(xs: string[], maybe: string?): throws X {\n    val late: string;\n    val lateList: string[];\n    take({ id: late, tags: xs });\n    tags([late, \"a\"]);\n    val other = maybe ?? late;\n    for (val each of lateList) {\n      tags([each]);\n    }\n    val picked = match (late by C) { A => \"x\"; B => other; };\n    val armValue = match (picked by C) { A => late; B => \"y\"; };\n    match (armValue by C) { A => tags([late]); B => tags(xs); };\n    match (armValue by C) { A => throw X(late); B => tags(xs); };\n    match (armValue by C) { A => tags(xs); B => { throw X(late); }; };\n  }\n}\n",
                    (99, 9),
                    &[],
                    &[
                        ("WIRE_REQ10", "late, t"),
                        ("WIRE_REQ10", "late, \""),
                        ("WIRE_REQ10", "late;\n"),
                        ("WIRE_REQ10", "lateList)"),
                        ("WIRE_REQ10", "late b"),
                        ("WIRE_REQ10", "late; "),
                        ("WIRE_REQ10", "late])"),
                        ("WIRE_REQ10", "late); B"),
                        ("WIRE_REQ10", "late); }"),
                        ("WIRE_REQ12", "val late:"),
                        ("WIRE_REQ12", "val lateL"),
                    ],
                );
            },
        );
    t.case(
            "WIRE_REQ7: 循環ごとに一つで、位置は、循環の上の op のうち、宣言が最初のもの。循環の上の op を呼ぶだけの op は、循環の上にない",
            || {
                assert_wired(
                    "namespace a {\n  fn leaf();\n  fn outside() {\n    pairA();\n  }\n  fn pairA() {\n    pairB();\n  }\n  fn first() {\n    second();\n  }\n  fn pairB() {\n    pairA();\n    leaf();\n  }\n  fn second() {\n    third();\n  }\n  fn third() {\n    first();\n    second();\n  }\n  fn alone() {\n    alone();\n  }\n}\n",
                    (5, 3),
                    &[],
                    &[
                        ("WIRE_REQ7", "fn pairA"),
                        ("WIRE_REQ7", "fn fir"),
                        ("WIRE_REQ7", "fn alo"),
                    ],
                );
            },
        );
    t.case(
            "分かれ道の後の代入: `catch` だけが値を入れた `val` は、読めない。一部のアームだけが値を入れた `val` は、もう、値を入れられない。`catch` が受けた名前も、見えている名前と重ねない。返らない文で終わる、値を返すアームのブロックは、`return` が要らないが、op の本体は、要る。別の名前空間の状態の、じかの操作は、形を確かめない",
            || {
                assert_wired(
                    "namespace b {\n  state rows: list<string>;\n}\nnamespace a {\n  model M { id: string; }\n  classify C of M { A; B; }\n  exception X;\n  fn send(): throws X;\n  fn fail(): never throws X;\n  fn take(x: string);\n  fn caughtOnly(p: string) {\n    val x: string;\n    try {\n      send();\n    } catch (p) {\n      x = \"a\";\n    }\n    take(x);\n  }\n  fn oneArm(m: M) {\n    val y: string;\n    match (m by C) {\n      A => { y = \"a\"; };\n      B => take(\"b\");\n    }\n    y = \"c\";\n  }\n  fn neverArm(m: M): string {\n    val v = match (m by C) { A => { fail(); }; B => \"y\"; };\n    take(v);\n    fail();\n  }\n  fn far(q: string) {\n    b.rows.put(q);\n  }\n}\n",
                    (5, 3),
                    &["RES_REQ5"],
                    &[
                        ("WIRE_REQ4", "catch (p)"),
                        ("WIRE_REQ10", "x);"),
                        ("WIRE_REQ8", "val y: string;"),
                        ("WIRE_REQ11", "y = \"c\";"),
                        ("WIRE_REQ3", "fn neverArm"),
                    ],
                );
            },
        );
    t.case(
            "葉 `cycles`: 循環ごとに、その上の op（宣言の順）。循環の上にない op は、どの循環にも、入らない",
            || {
                let program = program_with(
                    "namespace a {\n  fn leaf();\n  fn outside() {\n    pairA();\n  }\n  fn pairA() {\n    pairB();\n  }\n  fn first() {\n    second();\n  }\n  fn pairB() {\n    pairA();\n    leaf();\n  }\n  fn second() {\n    first();\n  }\n  fn alone() {\n    alone();\n  }\n}\n",
                    None,
                    &[],
                );
                let found = Lint
                    .cycles(&program)
                    .unwrap_or_else(|err| panic!("cycles: want no error, got {err}"));
                let ops: Vec<Vec<String>> = found.into_iter().map(|cycle| cycle.ops).collect();
                assert_eq!(
                    ops,
                    [
                        vec!["a.pairA", "a.pairB"],
                        vec!["a.first", "a.second"],
                        vec!["a.alone"]
                    ]
                );
            },
        );
    t.case(
            "`disjoint` のアーム一つの中の、`match` のアームどうしと、`try` と `catch` の代入と、`match` のアームの集める文と、別のアームの代入は、`disjoint` の別のアームの書き込みではない。`calls` の節の `extern` の相手は、相手ごとに WIRE_REQ20",
            || {
                assert_wired(
                    "namespace a {\n  model M { id: string; }\n  classify C of M { A; B; }\n  exception X;\n  fn send(): string throws X;\n  fn take(x: string);\n  @extern(\"legacy.go:Find\")\n  fn legacy();\n  @extern(\"legacy.go:Count\")\n  fn legacyToo();\n  fn arms(m: M, xs: string[]) {\n    val x: string;\n    val y: string;\n    val all: string[];\n    disjoint {\n      {\n        match (m by C) {\n          A => { x = \"a\"; };\n          B => { x = \"b\"; };\n        }\n      }\n      {\n        try {\n          y = send();\n        } catch (e) {\n          y = \"c\";\n        }\n      }\n      {\n        match (m by C) {\n          A => {\n            for (val each of xs) {\n              all collect each;\n            }\n          };\n          B => { all = xs; };\n        }\n      }\n    }\n    take(x);\n    take(y);\n    for (val each of all) {\n      take(each);\n    }\n  }\n  fn viaTwo(): calls legacy, legacyToo;\n}\n",
                    (5, 5),
                    &[],
                    &[("WIRE_REQ20", "fn viaTwo"), ("WIRE_REQ20", "fn viaTwo")],
                );
            },
        );
    t.case(
            "MATCH_REQ9: `try` のブロックが投げうる例外は、呼んだ op の、関数の型の例外と、呼んだ効果の例外と、`throw` の例外。位置は、その `match`（アームの形の `catch` は、`catch`）",
            || {
                assert_branched(
                    "namespace a {\n  model Order { id: string; }\n  model Wrap { order: Order; other: Order; }\n  model Line { id: string; }\n  state orders: list<Order>;\n  state lines: list<Line>;\n  state counter: single<int>;\n  state current: single<Order>;\n  state spare: single<Order>;\n  state boxed: single<Wrap>;\n  scalar Token extends string;\n  state token: single<Token>;\n  bind token to a.*;\n  classify Stock of orders { Full; Bare; }\n  exception Failed;\n  exception Broken;\n  exception Lost;\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Hard: any exception as Broken;\n  }\n  classify Open of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  classify Life of Order { Draft; Placed; }\n  read fn all(): Order[] reads orders;\n  effect fn touch(order: Order): effects orders.put;\n  effect fn pair(one: Order, two: Order): effects orders.put;\n  effect fn risky(order: Order): throws Lost effects orders.put;\n  effect fn addLine(line: Line): effects lines.post;\n  effect fn bump(n: int): effects counter.put;\n  fn send(): throws Failed, Broken, Lost;\n  fn soft(): throws Failed;\n  fn save(order: Order) {\n    touch(order);\n  }\n  fn peek(): Order[] {\n    return all();\n  }\n  fn note();\n  fn fetch(): Order throws Lost;\n  fn needs(t: Token);\n  effect fn tag(label: string, order: Order): effects orders.put;\n  fn use(x: Order[]);\n  fn viaEffect(o: Order) {\n    try {\n      risky(o);\n    } catch (e1 by Failure) {\n      Soft => note();\n      Hard => note();\n    }\n  }\n  fn viaThrow(o: Order) {\n    try {\n      match (o by Life) {\n        Draft => throw Lost;\n        Placed => note();\n      }\n    } catch (e2) {\n      match (e2 by Failure) {\n        Soft => note();\n        Hard => note();\n      }\n    }\n  }\n  fn viaRead() {\n    try {\n      val got = all();\n      use(got);\n      soft();\n    } catch (e3 by Failure) {\n      Soft => note();\n      Hard => note();\n    }\n  }\n  fn viaOp() {\n    try {\n      send();\n    } catch (e4 by Failure) {\n      Soft => note();\n      Hard => note();\n    }\n  }\n}\n",
                    &[
                    ("MATCH_REQ9", "catch (e1"),
                    ("MATCH_REQ9", "match (e2"),
                        ("MATCH_REQ9", "catch (e4"),
                ],
                );
            },
        );
    t.case(
            "MATCH_REQ9: 中の `try` が受ける例外は、数えない。中の `catch` のブロックが出す例外は、数える。投げ直す例外は、そのアームのケースに当たるものだけ",
            || {
                assert_branched(
                    "namespace a {\n  model Order { id: string; }\n  model Wrap { order: Order; other: Order; }\n  model Line { id: string; }\n  state orders: list<Order>;\n  state lines: list<Line>;\n  state counter: single<int>;\n  state current: single<Order>;\n  state spare: single<Order>;\n  state boxed: single<Wrap>;\n  scalar Token extends string;\n  state token: single<Token>;\n  bind token to a.*;\n  classify Stock of orders { Full; Bare; }\n  exception Failed;\n  exception Broken;\n  exception Lost;\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Hard: any exception as Broken;\n  }\n  classify Open of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  classify Life of Order { Draft; Placed; }\n  read fn all(): Order[] reads orders;\n  effect fn touch(order: Order): effects orders.put;\n  effect fn pair(one: Order, two: Order): effects orders.put;\n  effect fn risky(order: Order): throws Lost effects orders.put;\n  effect fn addLine(line: Line): effects lines.post;\n  effect fn bump(n: int): effects counter.put;\n  fn send(): throws Failed, Broken, Lost;\n  fn soft(): throws Failed;\n  fn save(order: Order) {\n    touch(order);\n  }\n  fn peek(): Order[] {\n    return all();\n  }\n  fn note();\n  fn fetch(): Order throws Lost;\n  fn needs(t: Token);\n  effect fn tag(label: string, order: Order): effects orders.put;\n  fn use(x: Order[]);\n  fn inner() {\n    try {\n      try {\n        send();\n      } catch (x1) {\n        note();\n      }\n      soft();\n    } catch (e1 by Failure) {\n      Soft => note();\n      Hard => note();\n    }\n  }\n  fn fromCatch() {\n    try {\n      try {\n        soft();\n      } catch (x2) {\n        send();\n      }\n    } catch (e2 by Failure) {\n      Soft => note();\n      Hard => note();\n    }\n  }\n  fn rethrowRest() {\n    try {\n      try {\n        send();\n      } catch (x3 by Open) {\n        Soft => note();\n        Rest => throw x3;\n      }\n    } catch (e3 by Failure) {\n      Soft => note();\n      Hard => note();\n    }\n  }\n  fn rethrowSoft() {\n    try {\n      try {\n        send();\n      } catch (x4 by Open) {\n        Soft => throw x4;\n        Rest => note();\n      }\n    } catch (e4 by Failure) {\n      Soft => note();\n      Hard => note();\n    }\n  }\n  fn rethrowAll() {\n    try {\n      try {\n        send();\n      } catch (x5) {\n        throw x5;\n      }\n    } catch (e5 by Failure) {\n      Soft => note();\n      Hard => note();\n    }\n  }\n}\n",
                    &[
                    ("MATCH_REQ9", "catch (e2"),
                    ("MATCH_REQ9", "catch (e3"),
                    ("MATCH_REQ9", "catch (e5"),
                ],
                );
            },
        );
    t.case(
            "MATCH_REQ9: 同じ名前で受けた例外は、内側の `catch` のもの。`match` のアームの中の `try` も、見る",
            || {
                assert_branched(
                    "namespace a {\n  model Order { id: string; }\n  model Wrap { order: Order; other: Order; }\n  model Line { id: string; }\n  state orders: list<Order>;\n  state lines: list<Line>;\n  state counter: single<int>;\n  state current: single<Order>;\n  state spare: single<Order>;\n  state boxed: single<Wrap>;\n  scalar Token extends string;\n  state token: single<Token>;\n  bind token to a.*;\n  classify Stock of orders { Full; Bare; }\n  exception Failed;\n  exception Broken;\n  exception Lost;\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Hard: any exception as Broken;\n  }\n  classify Open of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  classify Life of Order { Draft; Placed; }\n  read fn all(): Order[] reads orders;\n  effect fn touch(order: Order): effects orders.put;\n  effect fn pair(one: Order, two: Order): effects orders.put;\n  effect fn risky(order: Order): throws Lost effects orders.put;\n  effect fn addLine(line: Line): effects lines.post;\n  effect fn bump(n: int): effects counter.put;\n  fn send(): throws Failed, Broken, Lost;\n  fn soft(): throws Failed;\n  fn save(order: Order) {\n    touch(order);\n  }\n  fn peek(): Order[] {\n    return all();\n  }\n  fn note();\n  fn fetch(): Order throws Lost;\n  fn needs(t: Token);\n  effect fn tag(label: string, order: Order): effects orders.put;\n  fn use(x: Order[]);\n  fn shadowed() {\n    try {\n      send();\n    } catch (e) {\n      try {\n        soft();\n      } catch (e) {\n        match (e by Failure) {\n          Soft => note();\n          Hard => note();\n        }\n      }\n    }\n  }\n  fn inArm(o: Order) {\n    match (o by Life) {\n      Draft => {\n        try {\n          send();\n        } catch (e1 by Failure) {\n          Soft => note();\n          Hard => note();\n        }\n      };\n      Placed => note();\n    }\n  }\n}\n",
                    &[
                    ("MATCH_REQ9", "catch (e1"),
                ],
                );
            },
        );
    t.case(
            "DISJ_REQ1: 例外を出しうるアームと、効果を持つ、別のアームの組ごと。効果は、呼んだ op の、関数の型の効果も。同じアームだけが、出して、効果を持つなら、当たらない",
            || {
                assert_branched(
                    "namespace a {\n  model Order { id: string; }\n  model Wrap { order: Order; other: Order; }\n  model Line { id: string; }\n  state orders: list<Order>;\n  state lines: list<Line>;\n  state counter: single<int>;\n  state current: single<Order>;\n  state spare: single<Order>;\n  state boxed: single<Wrap>;\n  scalar Token extends string;\n  state token: single<Token>;\n  bind token to a.*;\n  classify Stock of orders { Full; Bare; }\n  exception Failed;\n  exception Broken;\n  exception Lost;\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Hard: any exception as Broken;\n  }\n  classify Open of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  classify Life of Order { Draft; Placed; }\n  read fn all(): Order[] reads orders;\n  effect fn touch(order: Order): effects orders.put;\n  effect fn pair(one: Order, two: Order): effects orders.put;\n  effect fn risky(order: Order): throws Lost effects orders.put;\n  effect fn addLine(line: Line): effects lines.post;\n  effect fn bump(n: int): effects counter.put;\n  fn send(): throws Failed, Broken, Lost;\n  fn soft(): throws Failed;\n  fn save(order: Order) {\n    touch(order);\n  }\n  fn peek(): Order[] {\n    return all();\n  }\n  fn note();\n  fn fetch(): Order throws Lost;\n  fn needs(t: Token);\n  effect fn tag(label: string, order: Order): effects orders.put;\n  fn use(x: Order[]);\n  fn viaOp(a: Order) {\n    disjoint {\n      soft();\n      save(a);\n    }\n  }\n  fn both(a: Order, b: Order) {\n    disjoint {\n      risky(a);\n      risky(b);\n    }\n  }\n  fn alone(a: Order) {\n    disjoint {\n      risky(a);\n      note();\n    }\n  }\n  fn three(a: Order, l: Line) {\n    disjoint {\n      send();\n      touch(a);\n      addLine(l);\n    }\n  }\n}\n",
                    &[
                    ("DISJ_REQ1", "disjoint {\n      soft"),
                    ("DISJ_REQ1", "disjoint {\n      risky(a);\n      risky(b)"),
                    ("DISJ_REQ1", "disjoint {\n      risky(a);\n      risky(b)"),
                    ("DISJ_REQ1", "disjoint {\n      send"),
                    ("DISJ_REQ1", "disjoint {\n      send"),
                ],
                );
            },
        );
}
