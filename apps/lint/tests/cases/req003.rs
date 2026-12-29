//! `Requirement.LINT_REQ3` のケース。

use super::*;

pub(super) fn lint_req3(t: &mut Suite) {
    t.case("段 `declared`: 名前空間の順、宣言の順。一つの宣言の中は、判定の順", || {
            assert_declared(
                "namespace b {\n  fn hidden();\n  model low { id: string; }\n}\n\
                 namespace a {\n  model M { id: string; }\n  exception Broken;\n  state rows: list<M>;\n  \
                 implicit fn check(): throws Broken;\n  \
                 decorator fallback(target: any op) for read fn;\n  \
                 decorator checked for read fn: implicit calls check;\n  \
                 @fallback(b.hidden)\n  @fallback(check) // 二度目\n  @checked\n  read fn All(): M[] reads rows;\n  \
                 export decorator Named = fallback(b.hidden);\n}\n",
                &[
                    ("NAME_REQ1", "model low"),
                    ("NAME_REQ1", "@fallback(b.hidden)\n"),
                    ("NS_REQ4", "@fallback(b.hidden)\n"),
                    ("DEC_REQ13", "@fallback(check) // 二度目"),
                    ("DEC_REQ28", "@checked\n"),
                    ("NAME_REQ1", "export decorator Named"),
                    ("NS_REQ6", "decorator fallback"),
                    ("NS_REQ4", "export decorator Named"),
                ],
            );
        });
    t.case(
        "段 `classified`: 名前空間の順、宣言の順。一つの分類の中は、判定の順",
        || {
            assert_classified(
                "namespace b {\n  classify Late of never { }\n}\n\
                 namespace a {\n  model M { id: string; }\n  \
                 classify Actor of never {\n    Customer: M as M;\n    Customer;\n  }\n  \
                 classify First of never { }\n}\n",
                &[],
                &[
                    ("CLS_REQ2", "classify Late"),
                    ("CLS_REQ1", "Customer;"),
                    ("CLS_REQ9", "M as M"),
                    ("CLS_REQ2", "classify First"),
                ],
            );
        },
    );
    t.case(
            "段 `decorated`: 名前空間の順、宣言の順。一つの宣言の中は、判定の順",
            || {
                assert_decorated(
                    "namespace b {\n  exception Late;\n  decorator fn late(): catches Late recovers throws Late;\n}\n\
                 namespace a {\n  exception E;\n  \
                 @hint decorator fn all(next: fn): catches E recovers throws E, E keeps effects prevents effects {\n    next();\n    return \"x\";\n  }\n}\n",
                    &[],
                    &[
                        ("DEC_REQ6", "decorator fn late"),
                        ("DEC_REQ6", "@hint"),
                        ("DEC_REQ17", "return"),
                        ("DEC_REQ18", "@hint"),
                        ("DEC_REQ22", "@hint"),
                        ("REL_REQ1", "@hint"),
                        ("REL_REQ4", "@hint"),
                    ],
                );
            },
        );
    t.case(
            "段 `stated`: 名前空間の順、宣言の順で、`bind` は、どの宣言よりも後ろ。一つの宣言の中は、判定の順",
            || {
                assert_stated(
                    "namespace b {\n  state items: list<string?>;\n  bind items to b.*;\n}\nnamespace a {\n  exception E;\n  state one: single<string>;\n  classify Life of string? { Here: string? as string; Gone: string? as none; }\n  effect fn all(row: string on Life.Gone): throws E, E effects one.delete;\n  state late: list<string?>;\n}\n",
                    &[],
                    &[
                        ("STATE_REQ3", "state items"),
                        ("STATE_REQ1", "effect fn all"),
                        ("STATE_REQ8", "row: string"),
                        ("REL_REQ1", "effect fn all"),
                        ("STATE_REQ3", "state late"),
                        ("BIND_REQ6", "bind items"),
                    ],
                );
            },
        );
    t.case(
            "段 `signed`: 名前空間の順、宣言の順。一つの op の中は、判定の順",
            || {
                assert_signed(
                    "namespace b {\n  state far: list<string>;\n  effect fn put(x: string): effects far.post;\n  exception X;\n  fn hidden();\n  decorator fn carrying(): reads far effects put;\n  decorator fn swallow(): catches X ignores;\n  decorator fn recover(): catches X recovers;\n  decorator fn wrap(next: fn) {\n    try {\n      next();\n    } catch (e) {\n      hidden();\n    }\n    hidden();\n  }\n  @wrap\n  fn late(): throws X;\n}\nnamespace a {\n  state one: single<string>;\n  exception E;\n  fn leaf(): string;\n  @b.carrying\n  @b.swallow\n  @b.recover\n  fn first(x: string): string reads one effects one.post throws E, E throws E prevents effects keeps effects {\n    return leaf();\n  }\n  @b.wrap\n  fn second(): never throws E keeps effects;\n}\n",
                    &[],
                    &[
                        ("STATE_REQ2", "@b.carrying"),
                        ("READS_REQ1", "@b.carrying"),
                        ("STATE_REQ1", "@b.carrying"),
                        ("EFF_REQ2", "@b.carrying"),
                        ("READS_REQ2", "@b.carrying"),
                        ("REL_REQ1", "@b.carrying"),
                        ("REL_REQ1", "@b.carrying"),
                        ("REL_REQ4", "@b.carrying"),
                        ("DEC_REQ4", "@b.swallow"),
                        ("DEC_REQ14", "@b.swallow"),
                        ("DEC_REQ14", "@b.recover"),
                        ("DEC_REQ29", "@b.recover"),
                        ("REL_REQ2", "@b.wrap\n  fn second"),
                        ("DEC_REQ20", "@b.wrap\n  fn second"),
                        ("DEC_REQ21", "@b.wrap\n  fn second"),
                        ("DEC_REQ23", "@b.wrap\n  fn second"),
                    ],
                );
            },
        );
    t.case(
            "段 `wired`: 名前空間の順、宣言の順（op、例外、`decorator fn` を、通して）。一つの単位の中は、判定の順",
            || {
                assert_wired(
                    "namespace b {\n  state rows: list<string>;\n  read fn first(): string? reads rows;\n  fn hidden(): string;\n  exception X;\n  fn fail(): never throws X;\n  decorator fn late(next: fn) {\n    val unused = hidden();\n    next();\n  }\n  fn last() {\n    val unusedToo = hidden();\n  }\n}\nnamespace a {\n  model Body { note: string; }\n  state own: list<string>;\n  state one: single<string>;\n  @extern(\"legacy.go:Find\")\n  fn legacy(): string;\n  exception Odd(note: string): Body {\n    val note = \"a\";\n    b.hidden();\n  }\n  fn all(p: string, xs: string[]) {\n    own.put(p);\n    one.post(p);\n    val got = b.first();\n    b.fail();\n    val bare: string[];\n    val idle: string;\n    for (val item of xs) {\n      for (val p of xs) {\n        bare collect item;\n        got collect item;\n        return p;\n      }\n    }\n    val lateOne: string;\n    val early = lateOne;\n    lateOne = legacy();\n    p = b.hidden();\n    all(early, xs);\n    return got;\n  }\n}\n",
                    (1, 1),
                    &["TYPE_REQ16"],
                    &[
                        ("WIRE_REQ8", "val unused "),
                        ("WIRE_REQ8", "val unusedT"),
                        ("WIRE_REQ3", "exception O"),
                        ("WIRE_REQ4", "val no"),
                        ("WIRE_REQ17", "b.hidden();\n  }"),
                        ("WIRE_REQ3", "return g"),
                        ("WIRE_REQ4", "for (val p"),
                        ("WIRE_REQ6", "fn all"),
                        ("WIRE_REQ7", "fn all"),
                        ("WIRE_REQ8", "val ba"),
                        ("WIRE_REQ9", "b.fail"),
                        ("WIRE_REQ10", "lateOne;"),
                        ("WIRE_REQ11", "p = b."),
                        ("WIRE_REQ12", "val id"),
                        ("WIRE_REQ13", "return p"),
                        ("WIRE_REQ14", "got co"),
                        ("WIRE_REQ18", "fn all"),
                        ("WIRE_REQ20", "legacy();"),
                        ("NS_REQ4", "b.fail"),
                        ("NS_REQ4", "b.hidden();\n   "),
                        ("NS_REQ5", "b.firs"),
                        ("STATE_REQ1", "one.po"),
                        ("STATE_REQ6", "own.pu"),
                    ],
                );
            },
        );
    t.case(
            "段 `branched`: 名前空間の順、宣言の順。一つの op の中は、判定の順",
            || {
                assert_branched(
                    "namespace b {\n  model Order { id: string; }\n  state orders: list<Order>;\n  effect fn touch(order: Order): effects orders.put;\n  fn last(z: Order) {\n    disjoint {\n      touch(z);\n      touch(z);\n    }\n  }\n}\nnamespace a {\n  exception Failed;\n  exception Lost;\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n  }\n  state own: list<b.Order>;\n  effect fn risky(order: b.Order): throws Lost effects own.put;\n  fn use(x: b.Order[]);\n  fn note();\n  fn all(a: b.Order) {\n    disjoint {\n      {\n        risky(a);\n        use(own);\n      }\n      risky(a);\n    }\n    try {\n      risky(a);\n    } catch (e by Failure) {\n      Soft => note();\n    }\n  }\n  fn next(y: b.Order) {\n    disjoint {\n      b.touch(y);\n      b.touch(y);\n    }\n  }\n}\n",
                    &[
                        ("DISJ_REQ3", "disjoint {\n      touch(z)"),
                        ("MATCH_REQ9", "catch (e by"),
                        ("DISJ_REQ1", "disjoint {\n      {"),
                        ("DISJ_REQ1", "disjoint {\n      {"),
                        ("DISJ_REQ2", "disjoint {\n      {"),
                        ("DISJ_REQ3", "disjoint {\n      {"),
                        ("DISJ_REQ3", "disjoint {\n      b.touch"),
                    ],
                );
            },
        );
}
