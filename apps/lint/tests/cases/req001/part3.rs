use super::*;

pub(super) fn cases(t: &mut Suite) {
    t.case(
            "REL_REQ1: 効果の `throws` の、二度目からの例外ごとに一つ。位置は、効果の宣言",
            || {
                assert_stated(
                    "namespace a {\n  model M { id: string; }\n  state rows: list<M>;\n  exception E;\n  exception F;\n  effect fn add(m: M): throws E, F, E, E effects rows.post;\n  effect fn fine(m: M): throws E, F effects rows.put;\n}\n",
                    &[],
                    &[
                        ("REL_REQ1", "effect fn add"),
                        ("REL_REQ1", "effect fn add"),
                    ],
                );
            },
        );
    t.case(
            "BIND_REQ6: `list` の状態の `bind`。位置は、`bind`。`single` と `nullable` の状態は、誤りにしない",
            || {
                assert_stated(
                    "namespace a {\n  state items: list<string>;\n  state one: single<string>;\n  state maybe: nullable<int>;\n  bind items to a.*;\n  bind one to a.*;\n  bind maybe to a.*;\n}\n",
                    &[],
                    &[
                        ("BIND_REQ6", "bind items"),
                    ],
                );
            },
        );
    t.case(
            "STATE_REQ2: 運ぶ効果ごとに一つ。名前だけの union は、メンバーごと。直に書いた効果の持ち主は、その状態の名前空間。前の適用が運んだ効果は、数えない。位置は、適用",
            || {
                assert_signed(
                    "namespace a {\n  state s: list<string>;\n  effect fn e(x: string): effects s.post;\n  effect fn f(x: string): effects s.post;\n  union Both { e; f; }\n  decorator fn doing(...targets: any effect): effects targets;\n  decorator fn posting(): effects s.post;\n  decorator fn again(): effects e;\n}\nnamespace b {\n  @a.doing(a.Both)\n  @a.again\n  @a.posting\n  fn carried(x: string, y: string);\n}\n",
                    &[],
                    &[
                        ("STATE_REQ2", "@a.doing(a.Both)"),
                        ("STATE_REQ2", "@a.doing(a.Both)"),
                        ("STATE_REQ2", "@a.posting"),
                    ],
                );
            },
        );
    t.case(
            "STATE_REQ2: `halts` の効果は、別の名前空間のものだけ。`recovers` と `ignores` の節は、見ない",
            || {
                assert_signed(
                    "namespace a {\n  state s: single<string>;\n  effect fn e(): effects s.put;\n  exception X;\n  decorator fn haltWith(h: any effect): catches X halts h;\n  decorator fn recover(): catches X recovers;\n  fn leaf(): throws X;\n  @haltWith(e)\n  fn own() {\n    leaf();\n  }\n}\nnamespace b {\n  exception Y;\n  decorator fn recover(): catches Y recovers;\n  fn leaf(): throws a.X, Y;\n  @a.haltWith(a.e)\n  @recover\n  fn far() {\n    leaf();\n  }\n}\n",
                    &[],
                    &[("STATE_REQ2", "@a.haltWith(a.e)")],
                );
            },
        );
    t.case(
            "READS_REQ1: 運ぶ状態と read ごとに一つ。前の適用が運んだものは、数えない。位置は、適用",
            || {
                assert_signed(
                    "namespace a {\n  state own: list<string>;\n  decorator fn from(...tables: any state): reads tables;\n  decorator fn fromUsers(): reads b.users;\n  decorator fn fromRead(): reads b.firstUser;\n  @from(own, b.users, b.token)\n  @fromUsers\n  @fromRead\n  fn k(): string[];\n}\nnamespace b {\n  state users: list<string>;\n  state token: nullable<string>;\n  read fn firstUser(): string? reads users;\n}\n",
                    &[],
                    &[
                        ("READS_REQ1", "@from(own, b.users, b.token)"),
                        ("READS_REQ1", "@from(own, b.users, b.token)"),
                        ("READS_REQ1", "@fromRead"),
                    ],
                );
            },
        );
    t.case(
            "STATE_REQ1: op の `effects` の節に、直に書いた、`single` の状態への、`put` でない操作ごとに一つ。位置は、op。`list` の状態と、宣言した効果は、誤りにしない",
            || {
                assert_signed(
                    "namespace a {\n  state title: single<string>;\n  state rows: list<string>;\n  effect fn retitle(t: string): effects title.put;\n  fn g(): effects title.put, title.post, rows.post, title.delete, retitle {\n    title.put(\"t\");\n    rows.post(\"r\");\n    retitle(\"u\");\n  }\n}\n",
                    &[],
                    &[
                        ("STATE_REQ1", "fn g"),
                        ("STATE_REQ1", "fn g"),
                        ("EFF_REQ2", "fn g"),
                        ("EFF_REQ2", "fn g"),
                    ],
                );
            },
        );
    t.case(
            "EFF_REQ2: 効果ごとに一つ（二度書いても、一つ）。`calls` の節の op も、見る。葉の op と、循環の op は、見ない",
            || {
                assert_signed(
                    "namespace a {\n  state s: list<string>;\n  effect fn e(x: string): effects s.post;\n  effect fn f(x: string): effects s.post;\n  fn doing(x: string): effects e {\n    e(x);\n  }\n  fn twice(x: string): effects f, e, f {\n    e(x);\n  }\n  fn called(x: string): effects e, f calls doing;\n  fn turn(x: string): effects f {\n    back(x);\n  }\n  fn back(x: string): effects f calls turn;\n  fn self1(x: string): effects f {\n    self1(x);\n  }\n}\n",
                    &[],
                    &[("EFF_REQ2", "fn twice"), ("EFF_REQ2", "fn called")],
                );
            },
        );
    t.case(
            "EFF_REQ2 と READS_REQ2: 循環は、付けた、本体を持つデコレータの本体の呼び出しも、辿る",
            || {
                assert_signed(
                    "namespace a {\n  state s: list<string>;\n  effect fn e(x: string): effects s.post;\n  fn note(x: string);\n  decorator fn around(next: fn) {\n    wrapped(\"x\");\n    next();\n  }\n  @around\n  fn wrapped(x: string): reads s effects e {\n    note(x);\n  }\n  fn plain(x: string): reads s effects e {\n    note(x);\n  }\n}\n",
                    &[],
                    &[("EFF_REQ2", "fn plain"), ("READS_REQ2", "fn plain")],
                );
            },
        );
    t.case(
            "READS_REQ2: 状態ごとに一つ（read の名前で書いても、その宛先の状態で数える）。宛先を持たない read は、数えない。葉の op と、循環の op は、見ない",
            || {
                assert_signed(
                    "namespace a {\n  state users: list<string>;\n  state token: nullable<string>;\n  read fn byId(id: string): string? reads users;\n  fn fallback(): string;\n  fn both(): string reads byId, users, token, byId {\n    return fallback();\n  }\n  fn some(id: string): string? reads users, token {\n    return byId(id);\n  }\n  fn self1(): string reads users {\n    return self1();\n  }\n}\n",
                    &[],
                    &[
                        ("READS_REQ2", "fn both"),
                        ("READS_REQ2", "fn both"),
                        ("READS_REQ2", "fn some"),
                    ],
                );
            },
        );
    t.case(
            "EFF_REQ2、READS_REQ2、REL_REQ2、DEC_REQ14: 本体が、代わりの名前を呼ぶ op と、節の、代わりの名前は、見ない",
            || {
                assert_signed(
                    "namespace a {\n  state s: list<string>;\n  effect fn e(x: string): effects s.post;\n  exception E;\n  decorator fn recoverE(): catches E recovers;\n  fn note();\n  @recoverE\n  fn f(): reads s effects e {\n    nope();\n  }\n  fn g(): throws E keeps effects {\n    nope();\n  }\n  fn h(): reads lost effects gone {\n    note();\n  }\n}\n",
                    &["RES_REQ1", "RES_REQ1", "RES_REQ1", "RES_REQ1"],
                    &[],
                );
            },
        );
    t.case(
            "REL_REQ1: op の `throws` の節を通して、二度目からの例外ごとに一つ。REL_REQ4: 両方を持つ節ごとに一つ。位置は、op",
            || {
                assert_signed(
                    "namespace a {\n  state s: list<string>;\n  effect fn e(): effects s.post;\n  exception E;\n  exception F;\n  decorator fn doing(...targets: any effect): effects targets;\n  @doing(e)\n  fn twice(): throws E, F, E throws E;\n  @doing(e)\n  fn mixed(): throws E prevents effects keeps effects throws F keeps effects prevents effects;\n  @doing(e)\n  fn fine(): throws E prevents effects throws F keeps effects;\n}\n",
                    &[],
                    &[
                        ("REL_REQ1", "@doing(e)\n  fn twice"),
                        ("REL_REQ1", "@doing(e)\n  fn twice"),
                        ("REL_REQ4", "@doing(e)\n  fn mixed"),
                        ("REL_REQ4", "@doing(e)\n  fn mixed"),
                    ],
                );
            },
        );
    t.case(
            "REL_REQ2: op ごとに一つ。効果を持つかは、デコレータを当てた後の型で決める。`prevents` も `keeps` も持たない `throws` は、誤りにしない",
            || {
                assert_signed(
                    "namespace a {\n  state s: list<string>;\n  effect fn e(): effects s.post;\n  exception E;\n  exception F;\n  decorator fn doing(...targets: any effect): effects targets;\n  fn bare(): throws E prevents effects throws F keeps effects;\n  fn plain(): throws E, F;\n  @doing(e)\n  fn carried(): throws E prevents effects;\n}\n",
                    &[],
                    &[("REL_REQ2", "fn bare")],
                );
            },
        );
    t.case(
            "DEC_REQ4: `ignores` を持つ適用ごとに一つ。`recovers` と `halts` の適用と、値を返さない op は、誤りにしない",
            || {
                assert_signed(
                    "namespace a {\n  state s: single<string>;\n  effect fn e(): effects s.put;\n  exception E;\n  exception F;\n  exception G;\n  decorator fn ignoreE(): catches E ignores;\n  decorator fn mixed(): catches F recovers catches G ignores;\n  decorator fn recoverF(): catches F recovers;\n  decorator fn haltG(): catches G halts e;\n  fn leaf(): string throws E, F, G;\n  fn quiet(): throws E, F, G;\n  @ignoreE\n  @recoverF\n  @haltG\n  fn valued(): string {\n    return leaf();\n  }\n  @mixed\n  fn valued2(): string {\n    return leaf();\n  }\n  @ignoreE\n  @mixed\n  fn silent() {\n    quiet();\n  }\n}\n",
                    &[],
                    &[("DEC_REQ4", "@ignoreE\n  @recoverF"), ("DEC_REQ4", "@mixed\n  fn valued2")],
                );
            },
        );
    t.case(
            "DEC_REQ5: 見るのは、デコレータを当てる前の型。状態が `unknown` の効果も、誤り。ほかのデコレータが運ぶ効果と、`ignores` と `halts` の節と、当てる前の型が投げない例外は、見ない",
            || {
                assert_signed(
                    "namespace a {\n  state s: list<string>;\n  effect fn e(): effects s.post;\n  effect fn f(): effects s.post;\n  exception E;\n  exception F;\n  decorator fn recoverE(): catches E recovers;\n  decorator fn recoverF(): catches F recovers;\n  decorator fn ignoreE(): catches E ignores;\n  decorator fn doing(...targets: any effect): effects targets;\n  fn fail(): throws E;\n  fn write(): effects e { e(); }\n  @doing(f)\n  fn unsure(): throws E;\n  @recoverE\n  @doing(e)\n  fn carried() {\n    fail();\n  }\n  @recoverE\n  fn unknown1() {\n    unsure();\n  }\n  @ignoreE\n  @recoverF\n  fn other() {\n    fail();\n    write();\n  }\n}\n",
                    &[],
                    &[("DEC_REQ5", "@recoverE\n  fn unknown1"),
                        ("DEC_REQ14", "@recoverF"),],
                );
            },
        );
    t.case(
            "DEC_REQ14: `throws` の節に書いた例外は、当てる前の型にある。引数で渡した例外は、渡した例外ごとに見る。本体を持つデコレータは、見ない",
            || {
                assert_signed(
                    "namespace a {\n  exception E;\n  exception F;\n  decorator fn catching(...caught: any exception): catches caught recovers;\n  decorator fn around(next: fn) {\n    next();\n  }\n  fn leaf();\n  @catching(E)\n  fn written(): throws E {\n    leaf();\n  }\n  @catching(E, F)\n  @around\n  fn passed(): throws F {\n    leaf();\n  }\n  @catching(E, F)\n  fn leafOp();\n}\n",
                    &[],
                    &[
                        ("DEC_REQ14", "@catching(E, F)\n  @around"),
                        ("DEC_REQ14", "@catching(E, F)\n  fn leafOp"),
                        ("DEC_REQ14", "@catching(E, F)\n  fn leafOp"),
                    ],
                );
            },
        );
    t.case(
            "DEC_REQ29: 一つのデコレータが、二つの節で、同じ例外を受けても、誤りにしない。受ける例外のうち、一つでも、前の適用が受けていれば、誤り",
            || {
                assert_signed(
                    "namespace a {\n  state s: single<string>;\n  effect fn e(): effects s.put;\n  exception E;\n  exception F;\n  exception G;\n  decorator fn both(): catches E, F recovers;\n  decorator fn haltF(): catches F, G halts e;\n  decorator fn onlyG(): catches G recovers;\n  fn leaf(): throws E, F, G;\n  @both\n  @haltF\n  @onlyG\n  fn all() {\n    leaf();\n  }\n  @onlyG\n  @both\n  fn apart() {\n    leaf();\n  }\n}\n",
                    &[],
                    &[("DEC_REQ29", "@haltF"), ("DEC_REQ29", "@onlyG\n  fn all")],
                );
            },
        );
    t.case(
            "DEC_REQ20: 適用ごとに一つ。`export` の op と、op の名前空間の `export` のない op は、呼べる。`for` の並び、`throw` の引数、`??` の両辺、並びの要素に書いた状態も、触れたもの",
            || {
                assert_signed(
                    "namespace a {\n  exception Bad(why: string);\n  state names: list<string>;\n  state current: nullable<string>;\n  export fn show(text: string);\n  export fn showAll(texts: string[]);\n  fn hidden();\n  decorator fn fine(next: fn) {\n    show(\"x\");\n    b.local();\n    next();\n  }\n  decorator fn loops(next: fn) {\n    for (val name of names) {\n      show(name);\n    }\n    next();\n  }\n  decorator fn falls(next: fn) {\n    show(current ?? \"none\");\n    next();\n  }\n  decorator fn lists(next: fn) {\n    showAll([\"x\", current ?? \"none\"]);\n    next();\n  }\n  decorator fn many(next: fn) {\n    hidden();\n    hidden();\n    next();\n  }\n}\nnamespace b {\n  fn local();\n  @a.fine\n  fn f();\n  @a.loops\n  fn g();\n  @a.falls\n  fn h();\n  @a.lists\n  fn i();\n  @a.many\n  fn j();\n}\n",
                    &[],
                    &[
                        ("DEC_REQ20", "@a.loops"),
                        ("DEC_REQ20", "@a.falls"),
                        ("DEC_REQ20", "@a.lists"),
                        ("DEC_REQ20", "@a.many"),
                    ],
                );
            },
        );
    t.case(
            "DEC_REQ21: アームのブロックの中の後ろと、`for` の中の後ろも、後ろ。`catch` のブロックの中は、見ない。包んだ関数の呼び出しが、最後なら、誤りにしない",
            || {
                assert_signed(
                    "namespace a {\n  exception Denied;\n  exception Shut;\n  model Ticket { ok: boolean; }\n  classify Gate of Ticket { Open; Closed; }\n  fn ticket(): Ticket;\n  fn record();\n  decorator fn inArm(next: fn) {\n    val now = ticket();\n    match (now by Gate) {\n      Open => {\n        next();\n        record();\n      };\n      Closed => throw Shut;\n    }\n  }\n  decorator fn lastInArm(next: fn) {\n    val now = ticket();\n    match (now by Gate) {\n      Open => {\n        record();\n        next();\n      };\n      Closed => throw Shut;\n    }\n  }\n  decorator fn afterArm(next: fn) {\n    val now = ticket();\n    match (now by Gate) {\n      Open => {\n        record();\n        next();\n      };\n      Closed => throw Shut;\n    }\n    record();\n  }\n  decorator fn before(next: fn) {\n    record();\n    record();\n    next();\n  }\n  @inArm\n  fn a1(): never throws Denied;\n  @lastInArm\n  fn a2(): never throws Denied;\n  @afterArm\n  fn a3(): never throws Denied;\n  @before\n  fn a4(): never throws Denied;\n  @inArm\n  fn a5(): string throws Denied;\n}\n",
                    &[],
                    &[("DEC_REQ21", "@inArm\n  fn a1"), ("DEC_REQ21", "@afterArm")],
                );
            },
        );
    t.case(
            "DEC_REQ23: 入れ子の `try` も、見る。包んだ関数の呼び出しで始まらない `try` と、`catch` のブロックが「返らない」の `try` は、誤りにしない",
            || {
                assert_signed(
                    "namespace a {\n  exception Failed;\n  model Ticket { ok: boolean; }\n  classify Gate of Ticket { Open; Closed; }\n  fn ticket(): Ticket;\n  fn note();\n  decorator fn nested(next: fn) {\n    val now = ticket();\n    match (now by Gate) {\n      Open => {\n        try {\n          next();\n        } catch (e) {\n          note();\n        }\n      };\n      Closed => throw Failed;\n    }\n  }\n  decorator fn noteFirst(next: fn) {\n    try {\n      note();\n    } catch (e) {\n      note();\n    }\n    next();\n  }\n  decorator fn rethrows(next: fn) {\n    try {\n      next();\n    } catch (e) {\n      throw e;\n    }\n  }\n  @nested\n  fn a1(): string throws Failed;\n  @noteFirst\n  fn a2(): string throws Failed;\n  @rethrows\n  fn a3(): string throws Failed;\n  @nested\n  fn a4(): throws Failed;\n}\n",
                    &[],
                    &[("DEC_REQ23", "@nested\n  fn a1")],
                );
            },
        );
    t.case(
            "EFF_REQ2: `calls` の節が、代わりの名前を呼ぶ op と、本体が、代わりの状態への操作を、直に呼ぶ op は、見ない",
            || {
                assert_signed(
                    "namespace a {\n  state s: list<string>;\n  effect fn e(x: string): effects s.post;\n  fn c(): effects e calls nope;\n  fn d(): effects e {\n    lost.post(\"x\");\n  }\n}\n",
                    &["RES_REQ1", "RES_REQ1"],
                    &[],
                );
            },
        );
    t.case(
            "DEC_REQ14: `catches` の、代わりの名前の例外は、見ない",
            || {
                assert_signed(
                    "namespace a {\n  decorator fn catching(): catches Nope recovers;\n  fn note();\n  @catching\n  fn f() {\n    note();\n  }\n}\n",
                    &["RES_REQ1"],
                    &[],
                );
            },
        );
    t.case(
            "DEC_REQ20: read だけ、効果だけに触れる本体も、誤り。`catch` のブロックの中、`throw` の引数、アームの値、アームの `throw` の引数、`??` の右辺も、見る",
            || {
                assert_signed(
                    "namespace a {\n  exception Bad(why: string);\n  model Ticket { ok: boolean; }\n  classify Gate of Ticket { Open; Closed; }\n  state log: list<string>;\n  state current: single<string>;\n  read fn entries(): string[] reads log;\n  effect fn add(text: string): effects log.post;\n  export fn ticket(): Ticket;\n  export fn find(): string?;\n  export fn show(text: string);\n  export fn showAll(lines: string[]);\n  fn hidden();\n  decorator fn reads1(next: fn) {\n    val all = entries();\n    showAll(all);\n    next();\n  }\n  decorator fn adds(next: fn) {\n    next();\n    add(\"done\");\n  }\n  decorator fn inCatch(next: fn) {\n    try {\n      next();\n    } catch (e) {\n      hidden();\n      throw e;\n    }\n  }\n  decorator fn throwsState(next: fn) {\n    try {\n      next();\n    } catch (e) {\n      throw Bad(current);\n    }\n  }\n  decorator fn blockValue(next: fn) {\n    val now = ticket();\n    val text = match (now by Gate) {\n      Open => {\n        show(\"open\");\n        return current;\n      };\n      Closed => \"closed\";\n    };\n    show(text);\n    next();\n  }\n  decorator fn armValue(next: fn) {\n    val now = ticket();\n    val text = match (now by Gate) {\n      Open => current;\n      Closed => \"closed\";\n    };\n    show(text);\n    next();\n  }\n  decorator fn armThrow(next: fn) {\n    val now = ticket();\n    match (now by Gate) {\n      Open => next();\n      Closed => throw Bad(current);\n    }\n  }\n  decorator fn fallsBack(next: fn) {\n    val found = find();\n    show(found ?? current);\n    next();\n  }\n}\nnamespace b {\n  @a.reads1\n  fn f1();\n  @a.adds\n  fn f2();\n  @a.inCatch\n  fn f3();\n  @a.throwsState\n  fn f4();\n  @a.armValue\n  fn f5();\n  @a.armThrow\n  fn f6();\n  @a.fallsBack\n  fn f7();\n  @a.blockValue\n  fn f8();\n}\n",
                    &[],
                    &[
                        ("DEC_REQ20", "@a.reads1"),
                        ("DEC_REQ20", "@a.adds"),
                        ("DEC_REQ20", "@a.inCatch"),
                        ("DEC_REQ20", "@a.throwsState"),
                        ("DEC_REQ20", "@a.armValue"),
                        ("DEC_REQ20", "@a.armThrow"),
                        ("DEC_REQ20", "@a.fallsBack"),
                        ("DEC_REQ20", "@a.blockValue"),
                    ],
                );
            },
        );
    t.case(
            "DEC_REQ21: `val` に入れる `match` の、アームのブロックの中の後ろも、後ろ",
            || {
                assert_signed(
                    "namespace a {\n  exception Denied;\n  model Ticket { ok: boolean; }\n  classify Gate of Ticket { Open; Closed; }\n  fn ticket(): Ticket;\n  fn show(text: string);\n  fn record();\n  decorator fn valued(next: fn) {\n    val now = ticket();\n    val text = match (now by Gate) {\n      Open => {\n        next();\n        record();\n        return \"a\";\n      };\n      Closed => throw Denied;\n    };\n  }\n  @valued\n  fn a1(): never throws Denied;\n}\n",
                    &[],
                    &[("DEC_REQ21", "@valued")],
                );
            },
        );
    t.case(
            "DEC_REQ4: 同じ名前のデコレータの宣言が、いくつもあれば、見るのは、op に付けられる宣言",
            || {
                assert_signed(
                    "namespace a {\n  exception E;\n  decorator quiet(name: string) for model;\n  decorator fn quiet(name: string): catches E ignores;\n  fn leaf(): string throws E;\n  @quiet(\"x\")\n  fn f(): string {\n    return leaf();\n  }\n}\n",
                    &[],
                    &[("DEC_REQ4", "@quiet")],
                );
            },
        );
}
