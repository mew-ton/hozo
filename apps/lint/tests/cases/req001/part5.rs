use super::*;

pub(super) fn cases(t: &mut Suite) {
    t.case(
            "DISJ_REQ2: 読む状態は、呼んだ op の、関数の型の読む状態、値に書いた状態、`for` の並びの状態も。同じアームが、書いて、読むなら、当たらない。`disjoint for` は、ブロックが、書いて、読む",
            || {
                assert_branched(
                    "namespace a {\n  model Order { id: string; }\n  model Wrap { order: Order; other: Order; }\n  model Line { id: string; }\n  state orders: list<Order>;\n  state lines: list<Line>;\n  state counter: single<int>;\n  state current: single<Order>;\n  state spare: single<Order>;\n  state boxed: single<Wrap>;\n  scalar Token extends string;\n  state token: single<Token>;\n  bind token to a.*;\n  classify Stock of orders { Full; Bare; }\n  exception Failed;\n  exception Broken;\n  exception Lost;\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Hard: any exception as Broken;\n  }\n  classify Open of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  classify Life of Order { Draft; Placed; }\n  read fn all(): Order[] reads orders;\n  effect fn touch(order: Order): effects orders.put;\n  effect fn pair(one: Order, two: Order): effects orders.put;\n  effect fn risky(order: Order): throws Lost effects orders.put;\n  effect fn addLine(line: Line): effects lines.post;\n  effect fn bump(n: int): effects counter.put;\n  fn send(): throws Failed, Broken, Lost;\n  fn soft(): throws Failed;\n  fn save(order: Order) {\n    touch(order);\n  }\n  fn peek(): Order[] {\n    return all();\n  }\n  fn note();\n  fn fetch(): Order throws Lost;\n  fn needs(t: Token);\n  effect fn tag(label: string, order: Order): effects orders.put;\n  fn use(x: Order[]);\n  fn viaOp(a: Order) {\n    disjoint {\n      touch(a);\n      {\n        val got = peek();\n        use(got);\n      }\n    }\n  }\n  fn viaValue(b: Order) {\n    disjoint {\n      touch(b);\n      use(orders);\n    }\n  }\n  fn viaFor(c: Order) {\n    disjoint {\n      save(c);\n      {\n        for (val each of orders) {\n          note();\n        }\n      }\n    }\n  }\n  fn same(d: Order, l: Line) {\n    disjoint {\n      {\n        touch(d);\n        use(orders);\n      }\n      addLine(l);\n    }\n  }\n  fn looped(items: Order[], ls: Line[]) {\n    disjoint for (val l of ls) {\n      use(orders);\n      addLine(l);\n    }\n    disjoint for (val p of items) {\n      use(orders);\n      touch(p);\n    }\n  }\n}\n",
                    &[
                    ("DISJ_REQ2", "disjoint {\n      touch(a)"),
                    ("DISJ_REQ2", "disjoint {\n      touch(b)"),
                    ("DISJ_REQ2", "disjoint {\n      save(c)"),
                    ("DISJ_REQ2", "disjoint for (val p"),
                ],
                );
            },
        );
    t.case(
            "DISJ_REQ3: 行を受け取る引数が、ちょうど一つの呼び出しどうしで、渡した値が違えば、当たらない: 効果、直に呼んだ操作、op。同じ値は、アームの組ごとに、一つ",
            || {
                assert_branched(
                    "namespace a {\n  model Order { id: string; }\n  model Wrap { order: Order; other: Order; }\n  model Line { id: string; }\n  state orders: list<Order>;\n  state lines: list<Line>;\n  state counter: single<int>;\n  state current: single<Order>;\n  state spare: single<Order>;\n  state boxed: single<Wrap>;\n  scalar Token extends string;\n  state token: single<Token>;\n  bind token to a.*;\n  classify Stock of orders { Full; Bare; }\n  exception Failed;\n  exception Broken;\n  exception Lost;\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Hard: any exception as Broken;\n  }\n  classify Open of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  classify Life of Order { Draft; Placed; }\n  read fn all(): Order[] reads orders;\n  effect fn touch(order: Order): effects orders.put;\n  effect fn pair(one: Order, two: Order): effects orders.put;\n  effect fn risky(order: Order): throws Lost effects orders.put;\n  effect fn addLine(line: Line): effects lines.post;\n  effect fn bump(n: int): effects counter.put;\n  fn send(): throws Failed, Broken, Lost;\n  fn soft(): throws Failed;\n  fn save(order: Order) {\n    touch(order);\n  }\n  fn peek(): Order[] {\n    return all();\n  }\n  fn note();\n  fn fetch(): Order throws Lost;\n  fn needs(t: Token);\n  effect fn tag(label: string, order: Order): effects orders.put;\n  fn use(x: Order[]);\n  fn fine(a: Order, b: Order, l: Line) {\n    disjoint {\n      orders.put(a);\n      orders.put(b);\n    }\n    disjoint {\n      save(a);\n      save(b);\n      addLine(l);\n    }\n  }\n  fn direct(c: Order) {\n    disjoint {\n      orders.put(c);\n      orders.put(c);\n    }\n  }\n  fn viaOp(d: Order) {\n    disjoint {\n      save(d);\n      touch(d);\n    }\n  }\n  fn two(e: Order, f: Order, g: Order) {\n    disjoint {\n      pair(e, f);\n      touch(g);\n    }\n  }\n  fn three(h: Order, i: Order) {\n    disjoint {\n      touch(h);\n      touch(i);\n      {\n        touch(h);\n        touch(h);\n      }\n    }\n  }\n  fn deep(w: Wrap, x: Wrap) {\n    disjoint {\n      touch(w.order);\n      touch(x.order);\n    }\n    disjoint {\n      touch(x.order);\n      save(x.order);\n    }\n  }\n}\n",
                    &[
                    ("DISJ_REQ3", "disjoint {\n      orders.put(c)"),
                    ("DISJ_REQ3", "disjoint {\n      save(d)"),
                    ("DISJ_REQ3", "disjoint {\n      pair"),
                    ("DISJ_REQ3", "disjoint {\n      touch(h)"),
                    ("DISJ_REQ3", "disjoint {\n      touch(x.order);\n      save"),
                ],
                );
            },
        );
    t.case(
            "DISJ_REQ3: `disjoint for` は、どの行の値も、回の変数から始まれば、当たらない。外の `disjoint` を、中の `disjoint` より先に並べる",
            || {
                assert_branched(
                    "namespace a {\n  model Order { id: string; }\n  model Wrap { order: Order; other: Order; }\n  model Line { id: string; }\n  state orders: list<Order>;\n  state lines: list<Line>;\n  state counter: single<int>;\n  state current: single<Order>;\n  state spare: single<Order>;\n  state boxed: single<Wrap>;\n  scalar Token extends string;\n  state token: single<Token>;\n  bind token to a.*;\n  classify Stock of orders { Full; Bare; }\n  exception Failed;\n  exception Broken;\n  exception Lost;\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Hard: any exception as Broken;\n  }\n  classify Open of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  classify Life of Order { Draft; Placed; }\n  read fn all(): Order[] reads orders;\n  effect fn touch(order: Order): effects orders.put;\n  effect fn pair(one: Order, two: Order): effects orders.put;\n  effect fn risky(order: Order): throws Lost effects orders.put;\n  effect fn addLine(line: Line): effects lines.post;\n  effect fn bump(n: int): effects counter.put;\n  fn send(): throws Failed, Broken, Lost;\n  fn soft(): throws Failed;\n  fn save(order: Order) {\n    touch(order);\n  }\n  fn peek(): Order[] {\n    return all();\n  }\n  fn note();\n  fn fetch(): Order throws Lost;\n  fn needs(t: Token);\n  effect fn tag(label: string, order: Order): effects orders.put;\n  fn use(x: Order[]);\n  fn looped(items: Wrap[], a: Order) {\n    disjoint for (val w of items) {\n      touch(w.order);\n      save(w.order);\n    }\n    disjoint for (val v of items) {\n      touch(v.order);\n      touch(a);\n    }\n    disjoint for (val u of items) {\n      bump(1);\n    }\n  }\n  fn nested(b: Order) {\n    disjoint {\n      {\n        disjoint {\n          touch(b);\n          save(b);\n        }\n      }\n      touch(b);\n    }\n  }\n}\n",
                    &[
                    ("DISJ_REQ3", "disjoint for (val v"),
                    ("DISJ_REQ3", "disjoint for (val u"),
                    ("DISJ_REQ3", "disjoint {\n      {\n        disjoint"),
                    ("DISJ_REQ3", "disjoint {\n          touch(b)"),
                ],
                );
            },
        );
    t.case(
            "MATCH_REQ9: `val` の値、入れる値、集める値、`return` の値、`for` の中、値の `match` のアーム（呼び出し、ブロックの文、ブロックの値）の例外も、数える",
            || {
                assert_branched(
                    "namespace a {\n  model Order { id: string; }\n  model Wrap { order: Order; other: Order; }\n  model Line { id: string; }\n  state orders: list<Order>;\n  state lines: list<Line>;\n  state counter: single<int>;\n  state current: single<Order>;\n  state spare: single<Order>;\n  state boxed: single<Wrap>;\n  scalar Token extends string;\n  state token: single<Token>;\n  bind token to a.*;\n  classify Stock of orders { Full; Bare; }\n  exception Failed;\n  exception Broken;\n  exception Lost;\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Hard: any exception as Broken;\n  }\n  classify Open of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  classify Life of Order { Draft; Placed; }\n  read fn all(): Order[] reads orders;\n  effect fn touch(order: Order): effects orders.put;\n  effect fn pair(one: Order, two: Order): effects orders.put;\n  effect fn risky(order: Order): throws Lost effects orders.put;\n  effect fn addLine(line: Line): effects lines.post;\n  effect fn bump(n: int): effects counter.put;\n  fn send(): throws Failed, Broken, Lost;\n  fn soft(): throws Failed;\n  fn save(order: Order) {\n    touch(order);\n  }\n  fn peek(): Order[] {\n    return all();\n  }\n  fn note();\n  fn fetch(): Order throws Lost;\n  fn needs(t: Token);\n  effect fn tag(label: string, order: Order): effects orders.put;\n  fn use(x: Order[]);\n  fn viaVal() {\n    try {\n      val x = fetch();\n      save(x);\n    } catch (e1 by Failure) {\n      Soft => note();\n      Hard => note();\n    }\n  }\n  fn viaAssign() {\n    val x: Order;\n    try {\n      x = fetch();\n    } catch (e2 by Failure) {\n      Soft => note();\n      Hard => note();\n    }\n  }\n  fn viaCollect(xs: Order[]): Order[] {\n    val all: Order[];\n    try {\n      for (val each of xs) {\n        all collect fetch();\n      }\n    } catch (e3 by Failure) {\n      Soft => note();\n      Hard => note();\n    }\n    return all;\n  }\n  fn viaReturn(): Order {\n    try {\n      return fetch();\n    } catch (e4 by Failure) {\n      Soft => throw e4;\n      Hard => throw e4;\n    }\n  }\n  fn viaArmCall(o: Order) {\n    try {\n      val x = match (o by Life) { Draft => fetch(); Placed => o; };\n      save(x);\n    } catch (e5 by Failure) {\n      Soft => note();\n      Hard => note();\n    }\n  }\n  fn viaArmBlock(o: Order) {\n    try {\n      match (o by Life) {\n        Draft => { send(); };\n        Placed => note();\n      }\n    } catch (e6 by Failure) {\n      Soft => note();\n      Hard => note();\n    }\n  }\n  fn viaArmValue(o: Order) {\n    try {\n      val x = match (o by Life) {\n        Draft => { note(); return fetch(); };\n        Placed => o;\n      };\n      save(x);\n    } catch (e7 by Failure) {\n      Soft => note();\n      Hard => note();\n    }\n  }\n}\n",
                    &[
                    ("MATCH_REQ9", "catch (e1"),
                    ("MATCH_REQ9", "catch (e2"),
                    ("MATCH_REQ9", "catch (e3"),
                    ("MATCH_REQ9", "catch (e4"),
                    ("MATCH_REQ9", "catch (e5"),
                    ("MATCH_REQ9", "catch (e6"),
                    ("MATCH_REQ9", "catch (e7"),
                ],
                );
            },
        );
    t.case(
            "MATCH_REQ9: 受けた例外は、名前で探す。`catch` と、`match` のアームを出たら、その外の受けた例外に戻る",
            || {
                assert_branched(
                    "namespace a {\n  model Order { id: string; }\n  model Wrap { order: Order; other: Order; }\n  model Line { id: string; }\n  state orders: list<Order>;\n  state lines: list<Line>;\n  state counter: single<int>;\n  state current: single<Order>;\n  state spare: single<Order>;\n  state boxed: single<Wrap>;\n  scalar Token extends string;\n  state token: single<Token>;\n  bind token to a.*;\n  classify Stock of orders { Full; Bare; }\n  exception Failed;\n  exception Broken;\n  exception Lost;\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Hard: any exception as Broken;\n  }\n  classify Open of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  classify Life of Order { Draft; Placed; }\n  read fn all(): Order[] reads orders;\n  effect fn touch(order: Order): effects orders.put;\n  effect fn pair(one: Order, two: Order): effects orders.put;\n  effect fn risky(order: Order): throws Lost effects orders.put;\n  effect fn addLine(line: Line): effects lines.post;\n  effect fn bump(n: int): effects counter.put;\n  fn send(): throws Failed, Broken, Lost;\n  fn soft(): throws Failed;\n  fn save(order: Order) {\n    touch(order);\n  }\n  fn peek(): Order[] {\n    return all();\n  }\n  fn note();\n  fn fetch(): Order throws Lost;\n  fn needs(t: Token);\n  effect fn tag(label: string, order: Order): effects orders.put;\n  fn use(x: Order[]);\n  fn outer() {\n    try {\n      send();\n    } catch (e) {\n      try {\n        soft();\n      } catch (x) {\n        match (e by Failure) {\n          Soft => note();\n          Hard => note();\n        }\n      }\n    }\n  }\n  fn afterTry() {\n    try {\n      try {\n        send();\n      } catch (e) {\n        try {\n          soft();\n        } catch (e) {\n          note();\n        }\n        throw e;\n      }\n    } catch (e1 by Failure) {\n      Soft => note();\n      Hard => note();\n    }\n  }\n  fn afterMatch() {\n    try {\n      try {\n        send();\n      } catch (e) {\n        match (e by Open) {\n          Rest => note();\n          Soft => note();\n        }\n        throw e;\n      }\n    } catch (e2 by Failure) {\n      Soft => note();\n      Hard => note();\n    }\n  }\n}\n",
                    &[
                    ("MATCH_REQ9", "match (e by Failure"),
                    ("MATCH_REQ9", "catch (e1"),
                    ("MATCH_REQ9", "catch (e2"),
                ],
                );
            },
        );
    t.case(
            "DISJ_REQ2: `bind` で埋まる引数の状態と、対象を書かない `match` の、状態の分類の状態も、読む状態",
            || {
                assert_branched(
                    "namespace a {\n  model Order { id: string; }\n  model Wrap { order: Order; other: Order; }\n  model Line { id: string; }\n  state orders: list<Order>;\n  state lines: list<Line>;\n  state counter: single<int>;\n  state current: single<Order>;\n  state spare: single<Order>;\n  state boxed: single<Wrap>;\n  scalar Token extends string;\n  state token: single<Token>;\n  bind token to a.*;\n  classify Stock of orders { Full; Bare; }\n  exception Failed;\n  exception Broken;\n  exception Lost;\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Hard: any exception as Broken;\n  }\n  classify Open of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  classify Life of Order { Draft; Placed; }\n  read fn all(): Order[] reads orders;\n  effect fn touch(order: Order): effects orders.put;\n  effect fn pair(one: Order, two: Order): effects orders.put;\n  effect fn risky(order: Order): throws Lost effects orders.put;\n  effect fn addLine(line: Line): effects lines.post;\n  effect fn bump(n: int): effects counter.put;\n  fn send(): throws Failed, Broken, Lost;\n  fn soft(): throws Failed;\n  fn save(order: Order) {\n    touch(order);\n  }\n  fn peek(): Order[] {\n    return all();\n  }\n  fn note();\n  fn fetch(): Order throws Lost;\n  fn needs(t: Token);\n  effect fn tag(label: string, order: Order): effects orders.put;\n  fn use(x: Order[]);\n  fn viaBind(t: Token) {\n    disjoint {\n      token.put(t);\n      needs();\n    }\n  }\n  fn viaClassify(a: Order) {\n    disjoint {\n      touch(a);\n      {\n        match (by Stock) {\n          Full => note();\n          Bare => note();\n        }\n      }\n    }\n  }\n}\n",
                    &[
                    ("DISJ_REQ2", "disjoint {\n      token"),
                    ("DISJ_REQ2", "disjoint {\n      touch(a)"),
                ],
                );
            },
        );
    t.case(
            "DISJ_REQ3: 同じ値は、要素まで同じ名前か、要素まで同じ状態。行の値は、行を受け取る引数に渡したもの。比べるのは、同じ状態の書き込みどうし。`disjoint for` は、名前でない行の値も、当たる",
            || {
                assert_branched(
                    "namespace a {\n  model Order { id: string; }\n  model Wrap { order: Order; other: Order; }\n  model Line { id: string; }\n  state orders: list<Order>;\n  state lines: list<Line>;\n  state counter: single<int>;\n  state current: single<Order>;\n  state spare: single<Order>;\n  state boxed: single<Wrap>;\n  scalar Token extends string;\n  state token: single<Token>;\n  bind token to a.*;\n  classify Stock of orders { Full; Bare; }\n  exception Failed;\n  exception Broken;\n  exception Lost;\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Hard: any exception as Broken;\n  }\n  classify Open of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  classify Life of Order { Draft; Placed; }\n  read fn all(): Order[] reads orders;\n  effect fn touch(order: Order): effects orders.put;\n  effect fn pair(one: Order, two: Order): effects orders.put;\n  effect fn risky(order: Order): throws Lost effects orders.put;\n  effect fn addLine(line: Line): effects lines.post;\n  effect fn bump(n: int): effects counter.put;\n  fn send(): throws Failed, Broken, Lost;\n  fn soft(): throws Failed;\n  fn save(order: Order) {\n    touch(order);\n  }\n  fn peek(): Order[] {\n    return all();\n  }\n  fn note();\n  fn fetch(): Order throws Lost;\n  fn needs(t: Token);\n  effect fn tag(label: string, order: Order): effects orders.put;\n  fn use(x: Order[]);\n  fn paths(w: Wrap) {\n    disjoint {\n      touch(w.order);\n      touch(w.other);\n    }\n    disjoint {\n      touch(current);\n      touch(spare);\n    }\n    disjoint {\n      touch(boxed.order);\n      touch(boxed.other);\n    }\n  }\n  fn sameState() {\n    disjoint {\n      touch(spare);\n      touch(spare);\n    }\n  }\n  fn labels(n: string, a: Order, b: Order) {\n    disjoint {\n      tag(n, a);\n      tag(n, b);\n    }\n  }\n  fn second(c: Order, l: Line) {\n    disjoint {\n      touch(c);\n      {\n        addLine(l);\n        touch(c);\n      }\n    }\n  }\n  fn looped(items: Order[]) {\n    disjoint for (val o of items) {\n      touch(current);\n    }\n  }\n}\n",
                    &[
                    ("DISJ_REQ3", "disjoint {\n      touch(spare);\n      touch(spare)"),
                    ("DISJ_REQ3", "disjoint {\n      touch(c)"),
                    ("DISJ_REQ3", "disjoint for (val o"),
                ],
                );
            },
        );
    t.case(
            "MATCH_REQ9: 代わりの名前の例外の `throw` は、数えない。材料は、同じ例外を、一度だけ持つ",
            || {
                let content = "namespace a {\n  model Order { id: string; }\n  exception Failed;\n  exception Lost;\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n  }\n  classify Life of Order { Draft; Placed; }\n  fn send(): throws Failed, Lost;\n  fn note();\n  fn unknown(o: Order) {\n    try {\n      match (o by Life) {\n        Draft => throw Nowhere;\n        Placed => note();\n      }\n    } catch (e by Failure) {\n      Soft => note();\n    }\n  }\n  fn twice() {\n    try {\n      send();\n      send();\n    } catch (e by Failure) {\n      Soft => note();\n    }\n  }\n}\n";
                let program = program_with(content, None, &["RES_REQ1"]);
                let caught: Vec<Vec<String>> = program
                    .namespaces
                    .iter()
                    .flat_map(|each| &each.decls)
                    .filter_map(|decl| match decl {
                        Decl::Op(unit) => Some(unit),
                        _ => None,
                    })
                    .flat_map(|unit| Lint.caught_matches(&program, unit).unwrap())
                    .map(|found| found.unclassified)
                    .collect();
                assert_eq!(caught, vec![vec![], vec!["a.Lost".to_string()]]);
            },
        );
}
