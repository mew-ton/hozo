use super::*;

case!(
    ValidOperationsCases,
    ValidOperationsCase,
    concat!(
        "namespace a {\n",
        "  state one: single<string>;\n",
        "  fn f(x: string) {\n",
        "    one.post(x);\n",
        "  }\n",
        "}\n",
    ),
    &[("STATE_REQ1", "one.post")],
    |program| { body: body_of(&program, "a.f") }
);

case!(
    ValidListWritesCases,
    ValidListWritesCase,
    concat!(
        "namespace a {\n",
        "  state own: list<string>;\n",
        "  fn f(x: string) {\n",
        "    own.put(x);\n",
        "  }\n",
        "}\n",
    ),
    &[("STATE_REQ6", "own.put")],
    |program| { body: body_of(&program, "a.f") }
);

case!(
    ValidCaughtCasesCases,
    ValidCaughtCasesCase,
    CAUGHT,
    &[("MATCH_REQ9", "catch (e")],
    |program| { found: Lint.caught_matches(&program, &op(&program, "a.f")).expect("caughtMatches") }
);

case!(
    ValidDisjointThrowsCases,
    ValidDisjointThrowsCase,
    DISJOINT,
    &[("DISJ_REQ1", "disjoint {")],
    |program| { found: Lint.disjoints(&program, &op(&program, "a.f")).expect("disjoints") }
);

case!(
    ValidDisjointReadsCases,
    ValidDisjointReadsCase,
    concat!(
        "namespace a {\n",
        "  model Order { id: string; }\n",
        "  state orders: list<Order>;\n",
        "  effect fn touch(order: Order): effects orders.put;\n",
        "  read fn all(): Order[] reads orders;\n",
        "  fn takeAll(xs: Order[]);\n",
        "  fn f(a: Order) {\n",
        "    disjoint {\n",
        "      touch(a);\n",
        "      {\n",
        "        val xs = all();\n",
        "        takeAll(xs);\n",
        "      }\n",
        "    }\n",
        "  }\n",
        "}\n",
    ),
    &[("DISJ_REQ2", "disjoint {")],
    |program| { found: Lint.disjoints(&program, &op(&program, "a.f")).expect("disjoints") }
);

case!(
    ValidDisjointRowsCases,
    ValidDisjointRowsCase,
    concat!(
        "namespace a {\n",
        "  model Order { id: string; }\n",
        "  state orders: list<Order>;\n",
        "  effect fn touch(order: Order): effects orders.put;\n",
        "  fn f(a: Order) {\n",
        "    disjoint {\n",
        "      touch(a);\n",
        "      touch(a);\n",
        "    }\n",
        "  }\n",
        "}\n",
    ),
    &[("DISJ_REQ3", "disjoint {")],
    |program| { found: Lint.disjoints(&program, &op(&program, "a.f")).expect("disjoints") }
);

// ---- 材料を求める葉 ----
