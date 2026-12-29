use super::*;

case!(
    ValidBindShapeCases,
    ValidBindShapeCase,
    concat!(
        "namespace a {\n",
        "  state items: list<string>;\n",
        "  bind items to a.*;\n",
        "}\n",
    ),
    &[("BIND_REQ6", "bind items")],
    |program| { unit: program.binds[0].clone(), program }
);

case!(
    ValidCarriedEffectsCases,
    ValidCarriedEffectsCase,
    concat!(
        "namespace a {\n",
        "  state s: single<string>;\n",
        "  effect fn e(): effects s.put;\n",
        "  decorator fn doing(...targets: any effect): effects targets;\n",
        "}\n",
        "namespace b {\n",
        "  @a.doing(a.e)\n",
        "  fn far();\n",
        "}\n",
    ),
    &[("STATE_REQ2", "@a.doing")],
    |program| { head: head_of(&program, "b.far") }
);

case!(
    ValidCarriedReadsCases,
    ValidCarriedReadsCase,
    concat!(
        "namespace a {\n",
        "  decorator fn from(...tables: any state): reads tables;\n",
        "  @from(b.users)\n",
        "  fn k(): string[];\n",
        "}\n",
        "namespace b {\n",
        "  state users: list<string>;\n",
        "}\n",
    ),
    &[("READS_REQ1", "@from")],
    |program| { head: head_of(&program, "a.k") }
);

case!(
    ValidEffectOperationsCases,
    ValidEffectOperationsCase,
    concat!(
        "namespace a {\n",
        "  state s: single<string>;\n",
        "  fn f(x: string): effects s.post {\n",
        "    s.put(x);\n",
        "  }\n",
        "}\n",
    ),
    &[("STATE_REQ1", "fn f")],
    |program| { head: head_of(&program, "a.f") }
);

case!(
    ValidDeclaredEffectsCases,
    ValidDeclaredEffectsCase,
    concat!(
        "namespace a {\n",
        "  state s: list<string>;\n",
        "  effect fn e(x: string): effects s.post;\n",
        "  effect fn f(x: string): effects s.post;\n",
        "  fn twice(x: string): effects e, f {\n",
        "    e(x);\n",
        "  }\n",
        "}\n",
    ),
    &[("EFF_REQ2", "fn twice")],
    |program| { head: head_of(&program, "a.twice") }
);

case!(
    ValidDeclaredReadsCases,
    ValidDeclaredReadsCase,
    concat!(
        "namespace a {\n",
        "  state users: list<string>;\n",
        "  state token: nullable<string>;\n",
        "  read fn byId(id: string): string? reads users;\n",
        "  fn some(id: string): string? reads users, token {\n",
        "    return byId(id);\n",
        "  }\n",
        "}\n",
    ),
    &[("READS_REQ2", "fn some")],
    |program| { head: head_of(&program, "a.some") }
);

case!(
    ValidThrowsOnceCases,
    ValidThrowsOnceCase,
    concat!(
        "namespace a {\n",
        "  exception E;\n",
        "  fn f(): throws E, E;\n",
        "}\n",
    ),
    &[("REL_REQ1", "fn f")],
    |program| { head: head_of(&program, "a.f") }
);

case!(
    ValidRelationHolderCases,
    ValidRelationHolderCase,
    concat!(
        "namespace a {\n",
        "  exception E;\n",
        "  fn bare(): throws E prevents effects;\n",
        "}\n",
    ),
    &[("REL_REQ2", "fn bare")],
    |program| { head: head_of(&program, "a.bare") }
);

case!(
    ValidRelationKindCases,
    ValidRelationKindCase,
    concat!(
        "namespace a {\n",
        "  exception E;\n",
        "  fn f(): throws E prevents effects keeps effects;\n",
        "}\n",
    ),
    &[("REL_REQ4", "fn f")],
    |program| { head: head_of(&program, "a.f") }
);

case!(
    ValidIgnoresCases,
    ValidIgnoresCase,
    concat!(
        "namespace a {\n",
        "  exception E;\n",
        "  decorator fn quiet(): catches E ignores;\n",
        "  fn leaf(): string throws E;\n",
        "  @quiet\n",
        "  fn f(): string {\n",
        "    return leaf();\n",
        "  }\n",
        "}\n",
    ),
    &[("DEC_REQ4", "@quiet")],
    |program| { head: head_of(&program, "a.f") }
);

case!(
    ValidRecoveryCases,
    ValidRecoveryCase,
    concat!(
        "namespace a {\n",
        "  state s: list<string>;\n",
        "  effect fn e(): effects s.post;\n",
        "  exception E;\n",
        "  decorator fn recoverE(): catches E recovers;\n",
        "  decorator fn doing(...targets: any effect): effects targets;\n",
        "  @doing(e)\n",
        "  fn unsure(): throws E;\n",
        "  @recoverE\n",
        "  fn f() {\n",
        "    unsure();\n",
        "  }\n",
        "}\n",
    ),
    &[("DEC_REQ5", "@recoverE")],
    |program| { head: head_of(&program, "a.f") }
);

case!(
    ValidCatchesCases,
    ValidCatchesCase,
    concat!(
        "namespace a {\n",
        "  exception E;\n",
        "  decorator fn catching(): catches E recovers;\n",
        "  fn note();\n",
        "  @catching\n",
        "  fn f() {\n",
        "    note();\n",
        "  }\n",
        "}\n",
    ),
    &[("DEC_REQ14", "@catching")],
    |program| { head: head_of(&program, "a.f") }
);

case!(
    ValidSingleCatchCases,
    ValidSingleCatchCase,
    concat!(
        "namespace a {\n",
        "  exception E;\n",
        "  decorator fn one(): catches E recovers;\n",
        "  decorator fn two(): catches E recovers;\n",
        "  fn leaf(): throws E;\n",
        "  @one\n",
        "  @two\n",
        "  fn f() {\n",
        "    leaf();\n",
        "  }\n",
        "}\n",
    ),
    &[("DEC_REQ29", "@two")],
    |program| { head: head_of(&program, "a.f") }
);

case!(
    ValidDecoratorReachCases,
    ValidDecoratorReachCase,
    concat!(
        "namespace a {\n",
        "  fn hidden();\n",
        "  decorator fn many(next: fn) {\n",
        "    hidden();\n",
        "    next();\n",
        "  }\n",
        "}\n",
        "namespace b {\n",
        "  @a.many\n",
        "  fn f();\n",
        "}\n",
    ),
    &[("DEC_REQ20", "@a.many")],
    |program| { head: head_of(&program, "b.f") }
);

case!(
    ValidNeverWrapCases,
    ValidNeverWrapCase,
    concat!(
        "namespace a {\n",
        "  exception Denied;\n",
        "  fn record();\n",
        "  decorator fn after(next: fn) {\n",
        "    next();\n",
        "    record();\n",
        "  }\n",
        "  @after\n",
        "  fn f(): never throws Denied;\n",
        "}\n",
    ),
    &[("DEC_REQ21", "@after")],
    |program| { head: head_of(&program, "a.f") }
);

case!(
    ValidValueWrapCases,
    ValidValueWrapCase,
    concat!(
        "namespace a {\n",
        "  exception Failed;\n",
        "  fn note();\n",
        "  decorator fn swallow(next: fn) {\n",
        "    try {\n",
        "      next();\n",
        "    } catch (e) {\n",
        "      note();\n",
        "    }\n",
        "  }\n",
        "  @swallow\n",
        "  fn f(): string throws Failed;\n",
        "}\n",
    ),
    &[("DEC_REQ23", "@swallow")],
    |program| { head: head_of(&program, "a.f") }
);

case!(
    ValidReturnsCases,
    ValidReturnsCase,
    concat!(
        "namespace a {\n",
        "  fn leaf(): string;\n",
        "  fn f() {\n",
        "    return leaf();\n",
        "  }\n",
        "}\n",
    ),
    &[("WIRE_REQ3", "return leaf")],
    |program| { body: body_of(&program, "a.f") }
);
