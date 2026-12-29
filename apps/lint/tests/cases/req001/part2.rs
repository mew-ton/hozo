use super::*;

pub(super) fn cases(t: &mut Suite) {
    t.case(
        "DEC_REQ13: 指す宣言のない適用は、見ない",
        || {
            assert_declared_with(
                "namespace a {\n  @nowhere\n  @nowhere\n  fn f();\n}\n",
                None,
                &["RES_REQ1", "RES_REQ1"],
                &[],
            );
        },
    );
    t.case("DEC_REQ28: `implicit` の効果と read のうち、誤りは、`read fn` に運んだ `implicit` の効果だけ", || {
            assert_declared_with(
                "namespace a {\n  model M { id: string; }\n  state rows: list<M>;\n  \
                 implicit effect fn stamp();\n  implicit read fn peek(): M?;\n  \
                 decorator stamped for read fn, effect fn: implicit calls stamp;\n  \
                 decorator peeked for read fn, effect fn: implicit calls peek;\n  \
                 @stamped /* read */\n  @peeked\n  read fn all(): M[] reads rows;\n  \
                 @stamped\n  @peeked /* effect */\n  effect fn add(m: M): effects rows.post;\n}\n",
                None,
                &["DEC_REQ27", "DEC_REQ27"],
                &[("DEC_REQ28", "@stamped /* read */")],
            );
        });
    t.case("DEC_REQ28: 名前を付けた効果は、どちらにも、運べない", || {
            assert_declared(
                "namespace a {\n  model M { id: string; }\n  exception Full;\n  state rows: list<M>;\n  \
                 state logs: list<M>;\n  effect fn log(): throws Full effects logs.post;\n  \
                 decorator logged for read fn, effect fn: implicit calls log;\n  \
                 @logged /* read */\n  read fn all(): M[] reads rows;\n  \
                 @logged /* effect */\n  effect fn add(m: M): effects rows.post;\n}\n",
                &[("DEC_REQ28", "@logged /* read */"), ("DEC_REQ28", "@logged /* effect */")],
            );
        });
    t.case("DEC_REQ28: 状態を読む op は、`effect fn` に運べない。引数の適用が運んだものの位置は、その引数の、その適用", || {
            assert_declared(
                "namespace a {\n  model M { id: string; }\n  exception Broken;\n  state rows: list<M>;\n  \
                 state logs: list<M>;\n  read fn latest(): M[] reads logs;\n  \
                 fn reading(): M[] {\n    return latest();\n  }\n  implicit fn check(): throws Broken;\n  \
                 implicit fn fine(text: string): string;\n  decorator tagged for param: implicit calls fine;\n  \
                 decorator checked for param: implicit calls check;\n  \
                 decorator viewing for read fn, effect fn: implicit calls reading;\n  \
                 @viewing /* effect */\n  effect fn add(m: M): effects rows.post;\n  \
                 @viewing\n  read fn all(): M[] reads rows;\n  \
                 read fn byId(a: string, @tagged @checked /* 二つ目 */ id: string): M? reads rows;\n}\n",
                &[("DEC_REQ28", "@viewing /* effect */"), ("DEC_REQ28", "@checked /* 二つ目 */")],
            );
        });
    t.case("DEC_REQ13: 効果、read、例外の引数に付けた適用も、見る", || {
            assert_declared(
                "namespace a {\n  model M { id: string; }\n  state rows: list<M>;\n  decorator once for param;\n  \
                 effect fn add(@once @once /* 効果 */ m: M): effects rows.post;\n  \
                 read fn all(@once @once /* read */ id: string): M[] reads rows;\n  \
                 exception Broken(@once @once /* 例外 */ note: string);\n}\n",
                &[
                    ("DEC_REQ13", "@once /* 効果 */"),
                    ("DEC_REQ13", "@once /* read */"),
                    ("DEC_REQ13", "@once /* 例外 */"),
                ],
            );
        });
    t.case(
            "CLS_REQ1: 重なるケース名の位置は、二つ目からのケース（付けたデコレータを含む）。二つ目からの `as else` と `as none` も。位置は、その `X as …`",
            || {
                assert_classified(
                    "namespace a {\n  model M { id: string; }\n  decorator d for case;\n  \
                     classify C of M { A; @d A; B; }\n  \
                     classify Rest of M? {\n    Has: M? as M;\n    Left: M? as else;\n    Again: M? as else;\n    Third: M? as else;\n  }\n  \
                     classify Life of M? {\n    Has: M? as M;\n    Gone: M? as none;\n    Lost: M? as none;\n  }\n}\n",
                    &[],
                    &[
                        ("CLS_REQ1", "@d A"),
                        ("CLS_REQ1", "M? as else;\n    Third"),
                        ("CLS_REQ1", "M? as else;\n  }"),
                        ("CLS_REQ1", "M? as none;\n  }"),
                    ],
                );
            },
        );
    t.case(
            "CLS_REQ1: 例外の分類の、二つ目からの `any exception as else` の位置は、そのケース",
            || {
                assert_classified(
                    "namespace a {\n  exception Failed;\n  classify Why of any exception {\n    \
                     Soft: any exception as Failed;\n    Left: any exception as else;\n    Again: any exception as else;\n  }\n}\n",
                    &[],
                    &[("CLS_REQ1", "Again")],
                );
            },
        );
    t.case(
            "CLS_REQ2: 位置は、分類の宣言（付けたデコレータを含む）。例外の分類と、状態の分類も",
            || {
                assert_classified(
                    "namespace a {\n  model M { id: string; }\n  state rows: list<M>;\n  decorator d for classify;\n  \
                     @d classify Empty of M { }\n  classify Why of any exception { }\n  classify Held of rows { }\n}\n",
                    &[],
                    &[
                        ("CLS_REQ2", "@d classify"),
                        ("CLS_REQ2", "classify Why"),
                        ("CLS_REQ2", "classify Held"),
                    ],
                );
            },
        );
    t.case(
            "CLS_REQ9: 対象のない分類の、`as` を持つケースごとに一つ。位置は、ケースの最初の `as`",
            || {
                assert_classified(
                    "namespace a {\n  model M { id: string; }\n  model N { id: string; }\n  \
                     classify Actor of never {\n    One: M as M, N as N;\n    Two: N as N;\n    Bare;\n  }\n}\n",
                    &[],
                    &[("CLS_REQ9", "M as M"), ("CLS_REQ9", "N as N;\n    Bare")],
                );
            },
        );
    t.case(
            "DEC_REQ6: 位置は、デコレータの宣言（付けた印を含む）。同じ例外がいくつあっても、宣言ごとに一つ",
            || {
                assert_decorated(
                    "namespace a {\n  exception E;\n  exception F;\n  \
                     @repeatable decorator fn both(): catches E, F recovers throws F, E;\n  \
                     decorator fn other(): catches E recovers throws F;\n}\n",
                    &[],
                    &[("DEC_REQ6", "@repeatable")],
                );
            },
        );
    t.case(
            "DEC_REQ17: `return` ごとに一つ。位置は、その文。`try` と `catch` のブロック、アームのブロック、`for` の本体、`disjoint` のアーム、値の `match` のアームのブロックの中の文も",
            || {
                assert_decorated(
                    "namespace a {\n  model T { ok: boolean; }\n  fn ticket(): T;\n  fn ids(): string[];\n  classify Gate of T { Open; Closed; }\n  fn label(): string;\n  fn note();\n  \
                     decorator fn d(next: fn) {\n    try {\n      next();\n      return label();\n    } catch (e) {\n      return \"caught\";\n    }\n    \
                     val t = ticket();\n    match (t by Gate) {\n      Open => {\n        return \"open\";\n      };\n      Closed => label();\n    }\n    \
                     val all = ids();\n    for (val id of all) {\n      return \"loop\";\n    }\n    \
                     disjoint {\n      note();\n      {\n        note();\n        return \"arm\";\n      }\n    }\n    \
                     val s = match (t by Gate) {\n      Open => {\n        match (t by Gate) {\n          Open => {\n            return \"inner\";\n          };\n          Closed => note();\n        }\n        return label();\n      };\n      Closed => label();\n    };\n  }\n}\n",
                    &[],
                    &[
                        ("DEC_REQ17", "return label();\n    }"),
                        ("DEC_REQ17", "return \"caught\""),
                        ("DEC_REQ17", "return \"open\""),
                        ("DEC_REQ17", "return \"loop\""),
                        ("DEC_REQ17", "return \"arm\""),
                        ("DEC_REQ17", "return \"inner\""),
                    ],
                );
            },
        );
    t.case(
            "DEC_REQ18: 位置は、デコレータの宣言。`catches` の節がいくつあっても、宣言ごとに一つ。本体のない宣言は、当たらない",
            || {
                assert_decorated(
                    "namespace a {\n  exception E;\n  exception F;\n  \
                     decorator fn bodied(next: fn): catches E recovers catches F ignores {\n    next();\n  }\n  \
                     decorator fn bare(): catches E recovers;\n}\n",
                    &[],
                    &[("DEC_REQ18", "decorator fn bodied")],
                );
            },
        );
    t.case(
            "DEC_REQ22: 位置は、デコレータの宣言（付けた印を含む）。節と本体と `@entry` のどれでも、宣言ごとに一つ",
            || {
                assert_decorated(
                    "namespace a {\n  exception E;\n  fn note();\n  \
                     @hint decorator fn thrower(): throws E;\n  \
                     @hint decorator fn many(next: fn): throws E outer throws E {\n    next();\n  }\n  \
                     @entry @hint decorator fn door();\n  \
                     decorator fn carrier(): implicit calls note;\n  \
                     @hint decorator fn carried(): implicit calls note;\n  \
                     @hint decorator fn plain(text: string);\n}\n",
                    &[],
                    &[
                        ("DEC_REQ22", "@hint decorator fn thrower"),
                        ("DEC_REQ22", "@hint decorator fn many"),
                        ("DEC_REQ22", "@entry @hint"),
                        ("DEC_REQ22", "@hint decorator fn carried"),
                    ],
                );
            },
        );
    t.case(
            "REL_REQ1: 二度目からの例外ごとに一つ。位置は、デコレータの宣言。`throws` と `outer throws` は、別に数える",
            || {
                assert_decorated(
                    "namespace a {\n  exception E;\n  exception F;\n  \
                     decorator fn d(): throws E, F throws E, E outer throws F, F;\n  \
                     decorator fn split(): throws E outer throws E;\n}\n",
                    &[],
                    &[
                        ("REL_REQ1", "decorator fn d"),
                        ("REL_REQ1", "decorator fn d"),
                        ("REL_REQ1", "decorator fn d"),
                    ],
                );
            },
        );
    t.case(
            "REL_REQ4: `prevents` と `keeps` を両方持つ節（`outer throws` も）ごとに一つ。位置は、デコレータの宣言",
            || {
                assert_decorated(
                    "namespace a {\n  exception E;\n  exception F;\n  \
                     decorator fn d(): throws E keeps effects prevents effects throws F prevents effects keeps effects;\n  \
                     decorator fn outside(): outer throws E keeps effects prevents effects;\n  \
                     decorator fn split(): throws E prevents effects throws F keeps effects;\n}\n",
                    &[],
                    &[("REL_REQ4", "decorator fn d"), ("REL_REQ4", "decorator fn d"), ("REL_REQ4", "decorator fn outside")],
                );
            },
        );
    t.case(
            "STATE_REQ3: 要素が、省略できる型の、`list` の状態（`T?[]`、`list<nullable<T>>`、`single<list<T?>>` も）。位置は、状態の宣言。`single` と `nullable` の状態と、要素の中の、省略できる型は、誤りにしない",
            || {
                assert_stated(
                    "namespace a {\n  model M { id: string; }\n  state many: M?[];\n  state nested: list<nullable<M>>;\n  state wrapped: single<list<M?>>;\n  state fine: list<M>;\n  state maybe: nullable<M>;\n  state inner: list<M?[]>;\n  state one: single<M?>;\n}\n",
                    &[],
                    &[
                        ("STATE_REQ3", "state many"),
                        ("STATE_REQ3", "state nested"),
                        ("STATE_REQ3", "state wrapped"),
                    ],
                );
            },
        );
    t.case(
            "STATE_REQ1: `single` の状態への `post` と `delete`。位置は、効果の宣言。`single` への `put` と、`list` と `nullable` の状態への操作は、誤りにしない",
            || {
                assert_stated(
                    "namespace a {\n  state s: single<string>;\n  state l: list<string>;\n  state n: nullable<string>;\n  effect fn put(): effects s.put;\n  effect fn post(): effects s.post;\n  effect fn del(): effects s.delete;\n  effect fn lpost(): effects l.post;\n  effect fn ldel(): effects l.delete;\n  effect fn npost(): effects n.post;\n  effect fn ndel(): effects n.delete;\n}\n",
                    &[],
                    &[
                        ("STATE_REQ1", "effect fn post"),
                        ("STATE_REQ1", "effect fn del"),
                    ],
                );
            },
        );
    t.case(
            "STATE_REQ8: 操作に合わない行の遷移（ない側のケースは、`as none` のケースも、値がないことだけに当たる `as else` のケースも）。`post` は、`as else` と、ない側のケース。`put` は、ない側のケース。`delete` は、`as else` と、ない側でないケース（ない側のケースを持たない分類も）。位置は、効果の宣言",
            || {
                assert_stated(
                    "namespace a {\n  model Order { id: string; }\n  model Job { id: string; }\n  state orders: list<Order>;\n  classify Stage of Order { Draft; Shipped; }\n  classify Life of Order? { Open: Order? as Order; Absent: Order? as none; }\n  classify Work of Job? { Queued: Job? as Job; Gone: Job? as none; }\n  effect fn p1(order: Order): effects orders.post as Life.Absent;\n  effect fn p2(order: Order): effects orders.post as else;\n  effect fn p3(order: Order): effects orders.post as Life.Open;\n  effect fn p4(order: Order): effects orders.post;\n  effect fn u1(order: Order): effects orders.put as Life.Absent;\n  effect fn u2(order: Order): effects orders.put as else;\n  effect fn u3(order: Order): effects orders.put as Stage.Shipped;\n  effect fn d1(order: Order): effects orders.delete as Stage.Shipped;\n  effect fn d2(order: Order): effects orders.delete as Life.Open;\n  effect fn d3(order: Order): effects orders.delete as else;\n  effect fn d4(order: Order): effects orders.delete as Life.Absent;\n  effect fn d5(order: Order): effects orders.delete;\n  classify Known of Order? { Found: Order? as Order; Missing: Order? as else; }\n  effect fn k1(order: Order): effects orders.post as Known.Missing;\n  effect fn k2(order: Order): effects orders.delete as Known.Missing;\n}\n",
                    &[],
                    &[
                        ("STATE_REQ8", "effect fn p1"),
                        ("STATE_REQ8", "effect fn p2"),
                        ("STATE_REQ8", "effect fn u1"),
                        ("STATE_REQ8", "effect fn d1"),
                        ("STATE_REQ8", "effect fn d2"),
                        ("STATE_REQ8", "effect fn d3"),
                        ("STATE_REQ8", "effect fn k1"),
                    ],
                );
            },
        );
    t.case(
            "STATE_REQ8: `put` と `delete` の行の引数を、ない側のケースに絞り込んだ型（`as` を書かない効果も）。位置は、その引数で、効果ごとに一つ。`post` の行の引数、ない側のケースを含まない型、行の引数でない引数、二つある行の引数は、誤りにしない",
            || {
                assert_stated(
                    "namespace a {\n  model Order { id: string; }\n  model Job { id: string; }\n  state orders: list<Order>;\n  classify Stage of Order { Draft; Shipped; }\n  classify Life of Order? { Open: Order? as Order; Absent: Order? as none; }\n  classify Work of Job? { Queued: Job? as Job; Gone: Job? as none; }\n  effect fn u1(first: Order on Life.Absent): effects orders.put as Life.Open;\n  effect fn u2(second: Order on Life.Open | Life.Absent): effects orders.put;\n  effect fn d1(third: Order on Life.Absent): effects orders.delete as Life.Absent;\n  effect fn d2(fourth: Order on Life.Absent): effects orders.delete as else;\n  effect fn p1(fifth: Order on Life.Absent): effects orders.post;\n  effect fn ok1(order: Order on Life.Open): effects orders.put;\n  effect fn ok2(order: Order on Stage.Draft): effects orders.delete;\n  effect fn ok3(order: Order, job: Job on Work.Gone): effects orders.put;\n  effect fn ok4(job: Job on Work.Gone): effects orders.put;\n  effect fn two(left: Order on Life.Absent, right: Order): effects orders.put;\n}\n",
                    &[],
                    &[
                        ("STATE_REQ8", "first: Order"),
                        ("STATE_REQ8", "second: Order"),
                        ("STATE_REQ8", "third: Order"),
                        ("STATE_REQ8", "fourth: Order"),
                    ],
                );
            },
        );
    t.case(
            "STATE_REQ8: IR 生成が、STATE_REQ7 にした行の遷移（`classify` か `param` が、代わり）の形は、見ない。行の引数の型は、見る。要素の型が、代わりを含む状態は、行の引数を持たない",
            || {
                assert_stated(
                    "namespace a {\n  model Order { id: string; }\n  model Job { id: string; }\n  state orders: list<Order>;\n  classify Stage of Order { Draft; Shipped; }\n  classify Life of Order? { Open: Order? as Order; Absent: Order? as none; }\n  classify Work of Job? { Queued: Job? as Job; Gone: Job? as none; }\n  effect fn a(order: Order): effects orders.delete as Stage.Packed;\n  effect fn b(): effects orders.post as else;\n  effect fn c(row: Order on Life.Absent): effects orders.put as Stage.Packed;\n  state bad: list<Nope>;\n  classify Lost of Nope? { Here: Nope? as Nope; Gone: Nope? as none; }\n  effect fn d(x: Nope on Lost.Gone): effects bad.put;\n}\n",
                    &[
"RES_REQ1","RES_REQ1","RES_REQ1","RES_REQ1","RES_REQ1","RES_REQ1","STATE_REQ7","STATE_REQ7","STATE_REQ7"],
                    &[
                        ("STATE_REQ8", "row: Order"),
                    ],
                );
            },
        );
}
