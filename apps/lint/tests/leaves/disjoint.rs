use super::*;

/// 例外を出しうるアームと、効果を持つアームの `disjoint` を持つ仕様。
pub(super) const DISJOINT: &str = concat!(
    "namespace a {\n",
    "  model Order { id: string; }\n",
    "  state orders: list<Order>;\n",
    "  effect fn touch(order: Order): effects orders.put;\n",
    "  exception Failed;\n",
    "  fn soft(): throws Failed;\n",
    "  fn f(a: Order) {\n",
    "    disjoint {\n",
    "      soft();\n",
    "      touch(a);\n",
    "    }\n",
    "  }\n",
    "}\n",
);

// ---- 判定の葉 ----

case!(
    ValidNamingCases,
    ValidNamingCase,
    concat!(
        "namespace a {\n",
        "  model low { id: string; }\n",
        "}\n",
    ),
    &[("NAME_REQ1", "model low")],
    |program| { unit: decl(&program, "a.low"), program }
);

case!(
    ValidExportedCases,
    ValidExportedCase,
    concat!(
        "namespace a {\n",
        "  model Hidden { id: string; }\n",
        "  export fn f(): Hidden;\n",
        "}\n",
    ),
    &[("NS_REQ6", "model Hidden")],
    |program| { unit: decl(&program, "a.f"), program }
);

case!(
    ValidExportedArgumentsCases,
    ValidExportedArgumentsCase,
    concat!(
        "namespace a {\n",
        "  decorator fn fallback(target: any op);\n",
        "  @fallback(b.hidden)\n",
        "  fn f();\n",
        "}\n",
        "namespace b {\n",
        "  fn hidden();\n",
        "}\n",
    ),
    &[("NS_REQ4", "@fallback")],
    |program| { unit: decl(&program, "a.f"), program }
);

case!(
    ValidRepeatsCases,
    ValidRepeatsCase,
    concat!(
        "namespace a {\n",
        "  decorator fn once();\n",
        "  @once @once /* 二つ目 */\n",
        "  fn f();\n",
        "}\n",
    ),
    &[("DEC_REQ13", "@once /* 二つ目 */")],
    |program| { unit: decl(&program, "a.f"), program }
);

case!(
    ValidDeprecatedCases,
    ValidDeprecatedCase,
    concat!(
        "namespace a {\n",
        "  @deprecated(\"新しい形へ\") decorator fn old();\n",
        "  @old\n",
        "  fn f();\n",
        "}\n",
    ),
    &[("DEC_REQ30", "@old")],
    |program| { unit: decl(&program, "a.f"), program }
);

case!(
    ValidCarriedCallsCases,
    ValidCarriedCallsCase,
    concat!(
        "namespace a {\n",
        "  model M { id: string; }\n",
        "  exception Full;\n",
        "  state rows: list<M>;\n",
        "  state logs: list<M>;\n",
        "  effect fn log(): throws Full effects logs.post;\n",
        "  decorator logged for read fn, effect fn: implicit calls log;\n",
        "  @logged\n",
        "  read fn all(): M[] reads rows;\n",
        "}\n",
    ),
    &[("DEC_REQ28", "@logged")],
    |program| { unit: decl(&program, "a.all"), program }
);

case!(
    ValidCaseNamesCases,
    ValidCaseNamesCase,
    concat!(
        "namespace a {\n",
        "  exception Failed;\n",
        "  classify Why of any exception {\n",
        "    Soft: any exception as Failed;\n",
        "    Left: any exception as else;\n",
        "    Again: any exception as else;\n",
        "  }\n",
        "}\n",
    ),
    &[("CLS_REQ1", "Again")],
    |program| { unit: classify(&program, "a.Why") }
);

case!(
    ValidCaseCountCases,
    ValidCaseCountCase,
    concat!(
        "namespace a {\n",
        "  model M { id: string; }\n",
        "  classify Empty of M { }\n",
        "}\n",
    ),
    &[("CLS_REQ2", "classify Empty")],
    |program| { unit: classify(&program, "a.Empty") }
);

case!(
    ValidBareCasesCases,
    ValidBareCasesCase,
    concat!(
        "namespace a {\n",
        "  model M { id: string; }\n",
        "  classify Actor of never {\n",
        "    One: M as M;\n",
        "    Bare;\n",
        "  }\n",
        "}\n",
    ),
    &[("CLS_REQ9", "M as M")],
    |program| { unit: classify(&program, "a.Actor") }
);

case!(
    ValidNetThrowsCases,
    ValidNetThrowsCase,
    concat!(
        "namespace a {\n",
        "  exception E;\n",
        "  decorator fn both(): catches E recovers throws E;\n",
        "}\n",
    ),
    &[("DEC_REQ6", "decorator fn both")],
    |program| { unit: decorator(&program, "a.both") }
);

case!(
    ValidNoReturnCases,
    ValidNoReturnCase,
    concat!(
        "namespace a {\n",
        "  fn label(): string;\n",
        "  decorator fn d(next: fn) {\n",
        "    next();\n",
        "    return label();\n",
        "  }\n",
        "}\n",
    ),
    &[("DEC_REQ17", "return label")],
    |program| { unit: decorator(&program, "a.d") }
);

case!(
    ValidBodyClausesCases,
    ValidBodyClausesCase,
    concat!(
        "namespace a {\n",
        "  exception E;\n",
        "  decorator fn bodied(next: fn): catches E recovers {\n",
        "    next();\n",
        "  }\n",
        "}\n",
    ),
    &[("DEC_REQ18", "decorator fn bodied")],
    |program| { unit: decorator(&program, "a.bodied") }
);

case!(
    ValidHintCases,
    ValidHintCase,
    concat!(
        "namespace a {\n",
        "  exception E;\n",
        "  @hint decorator fn thrower(): throws E;\n",
        "}\n",
    ),
    &[("DEC_REQ22", "@hint")],
    |program| { unit: decorator(&program, "a.thrower") }
);

case!(
    ValidDecoratorThrowsOnceCases,
    ValidDecoratorThrowsOnceCase,
    concat!(
        "namespace a {\n",
        "  exception E;\n",
        "  decorator fn d(): throws E, E;\n",
        "}\n",
    ),
    &[("REL_REQ1", "decorator fn d")],
    |program| { unit: decorator(&program, "a.d") }
);

case!(
    ValidDecoratorRelationKindCases,
    ValidDecoratorRelationKindCase,
    concat!(
        "namespace a {\n",
        "  exception E;\n",
        "  decorator fn d(): throws E keeps effects prevents effects;\n",
        "}\n",
    ),
    &[("REL_REQ4", "decorator fn d")],
    |program| { unit: decorator(&program, "a.d") }
);

case!(
    ValidElementCases,
    ValidElementCase,
    concat!(
        "namespace a {\n",
        "  model M { id: string; }\n",
        "  state many: M?[];\n",
        "}\n",
    ),
    &[("STATE_REQ3", "state many")],
    |program| { unit: state(&program, "a.many") }
);

case!(
    ValidTargetOperationCases,
    ValidTargetOperationCase,
    concat!(
        "namespace a {\n",
        "  state s: single<string>;\n",
        "  effect fn post(): effects s.post;\n",
        "}\n",
    ),
    &[("STATE_REQ1", "effect fn post")],
    |program| { unit: effect(&program, "a.post"), program }
);

case!(
    ValidRowFormCases,
    ValidRowFormCase,
    concat!(
        "namespace a {\n",
        "  model Order { id: string; }\n",
        "  state orders: list<Order>;\n",
        "  classify Life of Order? { Open: Order? as Order; Absent: Order? as none; }\n",
        "  effect fn c(row: Order on Life.Absent): effects orders.put;\n",
        "}\n",
    ),
    &[("STATE_REQ8", "row: Order")],
    |program| { unit: effect(&program, "a.c"), program }
);

case!(
    ValidEffectThrowsOnceCases,
    ValidEffectThrowsOnceCase,
    concat!(
        "namespace a {\n",
        "  state rows: list<string>;\n",
        "  exception E;\n",
        "  effect fn add(x: string): throws E, E effects rows.post;\n",
        "}\n",
    ),
    &[("REL_REQ1", "effect fn add")],
    |program| { unit: effect(&program, "a.add") }
);
