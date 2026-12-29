use super::*;

case!(
    ValidValNamesCases,
    ValidValNamesCase,
    concat!(
        "namespace a {\n",
        "  fn leaf(): string;\n",
        "  fn take(x: string);\n",
        "  fn f(p: string) {\n",
        "    val p = leaf();\n",
        "    take(p);\n",
        "  }\n",
        "}\n",
    ),
    &[("WIRE_REQ4", "val p")],
    |program| { body: body_of(&program, "a.f") }
);

case!(
    ValidValCountCases,
    ValidValCountCase,
    concat!(
        "namespace a {\n",
        "  fn leaf(): string;\n",
        "  fn take(x: string);\n",
        "  fn f() {\n",
        "    val one = leaf();\n",
        "    val two = leaf();\n",
        "    take(one);\n",
        "    take(two);\n",
        "  }\n",
        "}\n",
    ),
    &[("WIRE_REQ6", "fn f")],
    |program| { body: body_of(&program, "a.f"), limits: Limits { max_bindings: 1, max_nesting: 9 } }
);

case!(
    ValidAcyclicCases,
    ValidAcyclicCase,
    concat!(
        "namespace a {\n",
        "  fn alone() {\n",
        "    alone();\n",
        "  }\n",
        "}\n",
    ),
    &[("WIRE_REQ7", "fn alone")],
    |program| { found: Lint.cycles(&program).expect("cycles"), unit: op(&program, "a.alone") }
);

case!(
    ValidValsReadCases,
    ValidValsReadCase,
    concat!(
        "namespace a {\n",
        "  fn leaf(): string;\n",
        "  fn f() {\n",
        "    val unused = leaf();\n",
        "  }\n",
        "}\n",
    ),
    &[("WIRE_REQ8", "val unused")],
    |program| { body: body_of(&program, "a.f") }
);

case!(
    ValidNeverPlaceCases,
    ValidNeverPlaceCase,
    concat!(
        "namespace a {\n",
        "  fn take(x: string);\n",
        "  exception X;\n",
        "  fn fail(): never throws X;\n",
        "  fn f(): throws X {\n",
        "    fail();\n",
        "    take(\"a\");\n",
        "  }\n",
        "}\n",
    ),
    &[("WIRE_REQ9", "fail();")],
    |program| { body: body_of(&program, "a.f") }
);

case!(
    ValidAssignedReadsCases,
    ValidAssignedReadsCase,
    concat!(
        "namespace a {\n",
        "  fn leaf(): string;\n",
        "  fn take(x: string);\n",
        "  fn f() {\n",
        "    val late: string;\n",
        "    take(late);\n",
        "    late = leaf();\n",
        "  }\n",
        "}\n",
    ),
    &[("WIRE_REQ10", "late);")],
    |program| { body: body_of(&program, "a.f") }
);

case!(
    ValidAssignTargetsCases,
    ValidAssignTargetsCase,
    concat!(
        "namespace a {\n",
        "  fn leaf(): string;\n",
        "  fn take(x: string);\n",
        "  fn f() {\n",
        "    val twice = leaf();\n",
        "    twice = leaf();\n",
        "    take(twice);\n",
        "  }\n",
        "}\n",
    ),
    &[("WIRE_REQ11", "twice = leaf();\n    take")],
    |program| { body: body_of(&program, "a.f") }
);

case!(
    ValidEmptyValsCases,
    ValidEmptyValsCase,
    concat!(
        "namespace a {\n",
        "  fn f() {\n",
        "    val late: string;\n",
        "  }\n",
        "}\n",
    ),
    &[("WIRE_REQ12", "val late")],
    |program| { body: body_of(&program, "a.f") }
);

case!(
    ValidReturnBlocksCases,
    ValidReturnBlocksCase,
    concat!(
        "namespace a {\n",
        "  fn leaf(): string;\n",
        "  fn f(xs: string[]): string {\n",
        "    for (val item of xs) {\n",
        "      return item;\n",
        "    }\n",
        "    return leaf();\n",
        "  }\n",
        "}\n",
    ),
    &[("WIRE_REQ13", "return item")],
    |program| { body: body_of(&program, "a.f") }
);

case!(
    ValidCollectTargetsCases,
    ValidCollectTargetsCase,
    concat!(
        "namespace a {\n",
        "  fn leaf(): string;\n",
        "  fn takeAll(xs: string[]);\n",
        "  fn f() {\n",
        "    val all: string[];\n",
        "    all collect leaf();\n",
        "    takeAll(all);\n",
        "  }\n",
        "}\n",
    ),
    &[("WIRE_REQ14", "all collect")],
    |program| { body: body_of(&program, "a.f") }
);

case!(
    ValidExceptionBodyCases,
    ValidExceptionBodyCase,
    concat!(
        "namespace a {\n",
        "  model Body { note: string; }\n",
        "  fn take(x: string);\n",
        "  exception Forbidden(note: string, items: string[]): Body {\n",
        "    for (val item of items) {\n",
        "      take(item);\n",
        "    }\n",
        "    return { note: note };\n",
        "  }\n",
        "}\n",
    ),
    &[("WIRE_REQ17", "for (val item")],
    |program| { body: Lint.exception_body(&program, &exception(&program, "a.Forbidden")).expect("exceptionBody") }
);

case!(
    ValidExceptionMatchesCases,
    ValidExceptionMatchesCase,
    concat!(
        "namespace a {\n",
        "  model Body { size: int; }\n",
        "  classify Kind of string { A; Other; }\n",
        "  exception Judged(note: string, items: string[]): Body {\n",
        "    val many = match (items by list) { Empty => 0; HasItems => 1; };\n",
        "    val size = match (note by Kind) { A => many; else => 1; };\n",
        "    match (items by list) {\n",
        "      Empty => { val inner = match (note by Kind) { A => 2; else => 3; }; };\n",
        "      HasItems => { for (val item of items) { val deep = match (item by Kind) { A => 4; else => 5; }; } };\n",
        "    }\n",
        "    return { size: size };\n",
        "  }\n",
        "}\n",
    ),
    &[
        ("WIRE_REQ21", "match (note by Kind) { A => many"),
        ("WIRE_REQ21", "match (note by Kind) { A => 2"),
    ],
    |program| { body: Lint.exception_body(&program, &exception(&program, "a.Judged")).expect("exceptionBody") }
);

case!(
    ValidNestingCases,
    ValidNestingCase,
    concat!(
        "namespace a {\n",
        "  fn take(x: string);\n",
        "  fn f(xs: string[]) {\n",
        "    for (val x of xs) {\n",
        "      for (val y of xs) {\n",
        "        take(y);\n",
        "      }\n",
        "      take(x);\n",
        "    }\n",
        "  }\n",
        "}\n",
    ),
    &[("WIRE_REQ18", "fn f")],
    |program| { body: body_of(&program, "a.f"), limits: Limits { max_bindings: 9, max_nesting: 1 } }
);

case!(
    ValidExternCallsCases,
    ValidExternCallsCase,
    concat!(
        "namespace a {\n",
        "  @extern(\"legacy.go:Find\")\n",
        "  fn legacy();\n",
        "  fn f() {\n",
        "    legacy();\n",
        "  }\n",
        "}\n",
    ),
    &[("WIRE_REQ20", "legacy();\n  }")],
    |program| { body: body_of(&program, "a.f") }
);

case!(
    ValidExportedCallsCases,
    ValidExportedCallsCase,
    concat!(
        "namespace a {\n",
        "  fn f() {\n",
        "    b.hidden();\n",
        "  }\n",
        "}\n",
        "namespace b {\n",
        "  fn hidden();\n",
        "}\n",
    ),
    &[("NS_REQ4", "b.hidden")],
    |program| { body: body_of(&program, "a.f") }
);

case!(
    ValidOwnCallsCases,
    ValidOwnCallsCase,
    concat!(
        "namespace a {\n",
        "  fn f(x: string) {\n",
        "    b.add(x);\n",
        "  }\n",
        "}\n",
        "namespace b {\n",
        "  state rows: list<string>;\n",
        "  effect fn add(x: string): effects rows.post;\n",
        "}\n",
    ),
    &[("NS_REQ5", "b.add")],
    |program| { body: body_of(&program, "a.f") }
);
