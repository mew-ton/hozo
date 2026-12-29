//! `Requirement.ANALYZER_REQ86` から `Requirement.ANALYZER_REQ98` までのケース。

use super::*;

pub(super) fn analyzer_req86(t: &mut Suite) {
    t.case(
            "付け先の種類に当たる宣言のない適用は、DEC_REQ1。位置は、適用の名前。宣言、フィールド、引数、ケースのどれに付けても。一つの宣言の中は、書いた順",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  state rows: list<M>;\n  decorator fn onlyOp();\n  decorator onlyModel for model;\n  decorator onlyField for field;\n  @onlyModel\n  fn f(@onlyOp x: string);\n  @onlyOp\n  model N { @onlyModel id: string; @onlyField ok: string; }\n  @onlyOp scalar S extends string;\n  @onlyOp union U { Ready: M; }\n  @onlyOp state other: list<M>;\n  @onlyOp exception E;\n  @onlyOp effect fn add(m: M): effects rows.post;\n  @onlyOp read fn all(): M[] reads rows;\n  @onlyOp classify K of M { @onlyOp A; B; }\n  @onlyOp decorator fn wrap();\n  @onlyOp @onlyModel\n  fn g();\n  @onlyModel\n  model O { id: string; }\n}\n"),
                    marks(&[("DEC_REQ1", "onlyModel"), ("DEC_REQ1", "onlyOp"), ("DEC_REQ1", "onlyOp"), ("DEC_REQ1", "onlyModel"), ("DEC_REQ1", "onlyOp"), ("DEC_REQ1", "onlyOp"), ("DEC_REQ1", "onlyOp"), ("DEC_REQ1", "onlyOp"), ("DEC_REQ1", "onlyOp"), ("DEC_REQ1", "onlyOp"), ("DEC_REQ1", "onlyOp"), ("DEC_REQ1", "onlyOp"), ("DEC_REQ1", "onlyOp"), ("DEC_REQ1", "onlyModel")]),
                );
            },
        );
    t.case(
            "同じ名前の宣言が、いくつもあれば、どの宣言も、付けた要素に当たらない適用だけを、DEC_REQ1 にする。修飾した名前の位置は、名前の全体",
            || {
                assert_eq!(
                    marked("namespace x {\n  decorator only for model;\n  decorator pair(a: string) for read;\n  decorator pair(b: string) for param;\n}\nnamespace a {\n  model M { id: string; }\n  state rows: list<M>;\n  @x.only\n  fn f();\n  @x.pair(\"v\")\n  fn g(@x.pair(\"v\") id: string);\n  @x.pair(\"v\")\n  read fn all(@x.pair(\"v\") id: string): M[] reads rows;\n}\n"),
                    marks(&[("DEC_REQ1", "x.only"), ("DEC_REQ1", "x.pair")]),
                );
            },
        );
    t.case(
            "classify のケースに付けた適用は、絞りが、その classify に当たらなければ、DEC_REQ1 にする: classify の名前、対象の型（省略可能な型と、状態の分類は、別）、`never`",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  model N { id: string; }\n  state rows: list<M>;\n  decorator anyCase for case;\n  decorator bySubject for case of never;\n  decorator byType for case of M;\n  decorator byName for case of Size;\n  decorator mixed for op, case of never, case of Size;\n  classify Size of M { @anyCase @byName @byType @mixed @bySubject Small; Large; }\n  classify Actor of never { @anyCase @bySubject @mixed @byName @byType Customer; }\n  classify Other of N { @byType A; B; }\n  classify Maybe of M? { @byType Here: M? as M; Gone: M? as else; }\n  classify Load of rows { @anyCase @byType @bySubject Idle; Busy; }\n}\n"),
                    marks(&[("DEC_REQ1", "bySubject"), ("DEC_REQ1", "byName"), ("DEC_REQ1", "byType"), ("DEC_REQ1", "byType"), ("DEC_REQ1", "byType"), ("DEC_REQ1", "byType"), ("DEC_REQ1", "bySubject")]),
                );
            },
        );
    t.case(
            "絞りの型か、classify の対象の型が、代わりを含めば、DEC_REQ1 にしない",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  decorator byLost for case of Nope;\n  decorator byType for case of M;\n  classify K of M { @byLost A; B; }\n  classify L of Gone { @byType A; @byLost B; }\n}\n"),
                    marks(&[("RES_REQ1", "Nope"), ("RES_REQ1", "Gone")]),
                );
            },
        );
    t.case(
            "名前付きデコレータは、元の、先頭の宣言が、付けた要素に当たらなければ、DEC_REQ1 にする。元が、名前付きデコレータか、ないときは、DEC_REQ1 にしない",
            || {
                assert_eq!(
                    marked("namespace a {\n  decorator tag(label: string) for state;\n  decorator short = tag(\"x\");\n  decorator many(first: string) for scalar;\n  decorator many(second: string) for model;\n  decorator first = many(\"z\");\n  decorator twice = short();\n  decorator lost = nope(\"x\");\n  @short @first @twice @lost\n  model M { }\n  @short\n  state s: single<int>;\n  @first\n  scalar S extends string;\n}\n"),
                    marks(&[("RES_REQ1", "nope"), ("DEC_REQ1", "short"), ("DEC_REQ1", "first"), ("DEC_REQ12", "short")]),
                );
            },
        );
    t.case(
            "名前付きデコレータの元が、ケースを絞っていれば、ケースの classify で決める",
            || {
                assert_eq!(
                    marked("namespace a {\n  classify K of int { @viaK Low; High; }\n  classify L of int { @viaK Small; Large; }\n  decorator c(n: int) for case of K;\n  decorator viaK = c(1);\n}\n"),
                    marks(&[("DEC_REQ1", "viaK")]),
                );
                let got = ir("namespace a {\n  classify K of int { @viaK Low; High; }\n  classify L of int { @viaK Small; Large; }\n  decorator c(n: int) for case of K;\n  decorator viaK = c(1);\n}\n");
                assert_eq!(bound(&classify_named(&got, "a.K").cases[0].decorators), ["a.c via a.viaK(n: 1)"]);
                assert_eq!(bound(&classify_named(&got, "a.L").cases[0].decorators), [format!("{MISSING_DECORATOR}()")]);
            },
        );
    t.case(
            "説明のコメントの、デコレータのタグも、見る。位置は、タグの名前",
            || {
                assert_eq!(
                    marked("namespace note {\n  @hint\n  decorator context(text: string) for case of never;\n}\nnamespace a {\n  /**\n   * 注文\n   * @note.context model には、付けられない\n   */\n  model Order { id: string; }\n  classify Actor of never {\n    /** @note.context 客 */\n    Customer;\n  }\n}\n"),
                    marks(&[("DEC_REQ1", "note.context")]),
                );
            },
        );
    t.case(
            "一つの要素では、説明のコメントのタグが先で、書いた適用が後ろ",
            || {
                assert_eq!(
                    marked("namespace a {\n  decorator fn onlyOp();\n  decorator onCase(text: string) for case;\n  /** @a.onCase 文章 */\n  @onlyOp\n  model M { }\n}\n"),
                    marks(&[("DEC_REQ1", "a.onCase"), ("DEC_REQ1", "onlyOp")]),
                );
            },
        );
    t.case(
        "名前が、デコレータの宣言を指さない適用は、DEC_REQ1 にしない",
        || {
            assert_eq!(
                marked("namespace a {\n  model M { id: string; }\n  @nope\n  @M\n  fn f();\n}\n"),
                marks(&[("RES_REQ1", "nope"), ("RES_REQ4", "M")]),
            );
        },
    );
    t.case(
            "診断の並びは、配線の本体の診断の後ろ、適用の引数の値の診断の前。語彙のファイルの適用も、見る",
            || {
                assert_eq!(
                    marked("namespace a {\n  decorator fn d(x: string);\n  decorator onModel for model;\n  fn g(n: int);\n  @d(1)\n  @onModel\n  fn f() { g(\"s\"); }\n}\n"),
                    marks(&[("TYPE_REQ4", "\"s\""), ("DEC_REQ1", "onModel"), ("TYPE_REQ4", "1")]),
                );
                let found = parse_with(
                    &[(PATH, "namespace a {\n  fn f();\n}\n")],
                    &[(HTTP, "namespace http {\n  decorator onModel for model;\n  @onModel\n  fn g();\n}\n")],
                );
                let got: Vec<(&str, Option<&str>)> = found.iter().map(|d| (d.code.as_str(), d.file.as_deref())).collect();
                assert_eq!(got, [("DEC_REQ1", Some(HTTP))]);
            },
        );
}

pub(super) fn analyzer_req87(t: &mut Suite) {
    t.case(
            "位置の引数が、宣言の引数より多ければ、多い値ごとに DEC_REQ11。位置は、その値。残りの引数を持つ宣言では、診断にしない",
            || {
                assert_eq!(
                    marked("namespace a {\n  decorator fn d(code: int, name: string?);\n  decorator fn r(first: int, ...more: string);\n  @d(1, \"x\", true, [2])\n  fn f();\n  @r(1, \"a\", \"b\")\n  fn g();\n  @d(1, \"x\")\n  fn h();\n}\n"),
                    marks(&[("DEC_REQ11", "true"), ("DEC_REQ11", "[2]")]),
                );
            },
        );
    t.case(
            "名前を書いた引数: 宣言にない名前と、残りの引数の名前は DEC_REQ11。位置は、書いた名前",
            || {
                assert_eq!(
                    marked("namespace a {\n  decorator fn d(code: int, name: string?);\n  decorator fn r(first: int, ...more: string);\n  @d(code: 1, nope: \"x\")\n  fn f();\n  @r(1, more: \"a\")\n  fn g();\n  @d(name: \"x\", code: 1)\n  fn h();\n}\n"),
                    marks(&[("DEC_REQ11", "nope"), ("DEC_REQ11", "more")]),
                );
            },
        );
    t.case(
            "同じ宣言の引数に、二度渡せば、後ろの、名前を書いた引数が DEC_REQ11。位置の引数の後ろでも、名前を書いた引数の後ろでも",
            || {
                assert_eq!(
                    marked("namespace a {\n  decorator fn d(code: int, name: string?);\n  decorator fn r(first: int, ...more: string);\n  @d(1, code: 2)\n  fn f();\n  @d(code: 1, name: \"a\", name: \"b\")\n  fn g();\n  @r(1, \"a\", first: 2)\n  fn h();\n}\n"),
                    marks(&[("DEC_REQ11", "code"), ("DEC_REQ11", "name"), ("DEC_REQ11", "first")]),
                );
            },
        );
    t.case(
            "省けない引数に、渡していなければ DEC_REQ11。位置は、適用の名前。いくつ欠けても、一つ。省ける引数と、残りの引数は、渡さなくてよい",
            || {
                assert_eq!(
                    marked("namespace a {\n  decorator fn d(code: int, name: string?);\n  decorator fn r(first: int, ...more: string);\n  decorator fn two(x: int, y: int);\n  @d\n  fn f();\n  @a.d(name: \"x\")\n  fn g();\n  @two\n  fn h();\n  @two(y: 1)\n  fn i();\n  @d(1) @r(1)\n  fn j();\n}\n"),
                    marks(&[("DEC_REQ11", "d"), ("DEC_REQ11", "a.d"), ("DEC_REQ11", "two"), ("DEC_REQ11", "two")]),
                );
            },
        );
    t.case(
            "一つの適用の中は、引数を書いた順で、渡していない引数の診断は、その後ろ。一つの宣言の中は、適用を書いた順",
            || {
                assert_eq!(
                    marked("namespace a {\n  decorator fn d(code: int, name: string?);\n  decorator fn r(first: int, ...more: string);\n  decorator fn two(x: int, y: int);\n  decorator p(x: int) for param;\n  @two(zzz: 1)\n  @r\n  fn f(@p(1, 2) id: string);\n}\n"),
                    marks(&[("DEC_REQ11", "zzz"), ("DEC_REQ11", "two"), ("DEC_REQ11", "r"), ("DEC_REQ11", "2")]),
                );
            },
        );
    t.case(
            "名前付きデコレータを指す適用は、引数を書けば DEC_REQ11 一つ。位置は、最初の引数から、最後の引数まで。`()` だけなら、診断にしない",
            || {
                assert_eq!(
                    marked("namespace a {\n  decorator fn d(code: int, name: string?);\n  decorator fn r(first: int, ...more: string);\n  decorator fixed = d(1);\n  @fixed(2, name: \"x\")\n  fn f();\n  @fixed(name: \"x\")\n  fn g();\n  @fixed @fixed()\n  fn h();\n}\n"),
                    marks(&[("DEC_REQ11", "2, name: \"x\""), ("DEC_REQ11", "name: \"x\"")]),
                );
            },
        );
    t.case(
            "名前付きデコレータの宣言の、`=` の後ろの引数は、同じ決まりで DEC_REQ12。元が、名前付きデコレータなら、`=` の後ろの名前が DEC_REQ12 で、引数は、見ない。元のない宣言は、見ない",
            || {
                assert_eq!(
                    marked("namespace a {\n  decorator fn d(code: int, name: string?);\n  decorator fn r(first: int, ...more: string);\n  decorator a1 = d(1);\n  decorator a2 = a1(9, 9);\n  decorator a3 = d();\n  decorator a4 = d(1, \"x\", 2);\n  decorator a5 = d(nope: 1, code: 1, code: 2);\n  decorator a6 = r(1, \"a\", \"b\");\n  decorator a7 = nope(1, 2);\n}\n"),
                    marks(&[("RES_REQ1", "nope"), ("DEC_REQ12", "a1"), ("DEC_REQ12", "d"), ("DEC_REQ12", "2"), ("DEC_REQ12", "nope"), ("DEC_REQ12", "code")]),
                );
            },
        );
    t.case(
            "付け先ごとに重ねた宣言は、付けた要素に当たる宣言の引数で数える。指す宣言のない適用と、説明のコメントのタグは、見ない",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  state rows: list<M>;\n  decorator t(x: int) for model;\n  decorator t for read;\n  @hint\n  decorator note for model;\n  /** @a.note 文章 */\n  @t\n  model T { }\n  @t(1)\n  read fn all(): M[] reads rows;\n  @t(1, 2)\n  fn f();\n  @nope(1)\n  fn g();\n}\n"),
                    marks(&[("RES_REQ1", "nope"), ("DEC_REQ1", "t"), ("DEC_REQ11", "t"), ("DEC_REQ11", "1"), ("DEC_REQ25", "a.note")]),
                );
            },
        );
    t.case(
            "ケースの絞りの違う、同じ名前の宣言（RES_REQ6）は、ケースの classify に当たる宣言の引数で数える",
            || {
                assert_eq!(
                    marked("namespace a {\n  classify K of int { @c @c(1) Low; High; }\n  classify L of int { @c @c(2) Small; Large; }\n  decorator c(n: int) for case of K;\n  decorator c for case of L;\n}\n"),
                    marks(&[("RES_REQ6", "c"), ("DEC_REQ11", "c"), ("DEC_REQ11", "2")]),
                );
            },
        );
    t.case(
            "診断の並びは、適用の付け先の診断の後ろ、適用の引数の値の診断の前",
            || {
                assert_eq!(
                    marked("namespace a {\n  decorator fn d(x: string);\n  decorator onModel for model;\n  @d(1, 2)\n  @onModel\n  fn f();\n}\n"),
                    marks(&[("DEC_REQ1", "onModel"), ("DEC_REQ11", "2"), ("TYPE_REQ4", "1")]),
                );
            },
        );
    t.case("語彙のファイルの適用も、見る", || {
            let found = parse_with(
                &[(PATH, "namespace a {\n  fn f();\n}\n")],
                &[(HTTP, "namespace http {\n  decorator fn d(x: string);\n  @d\n  fn g();\n  decorator fixed = d();\n}\n")],
            );
            let got: Vec<(&str, Option<&str>)> = found.iter().map(|d| (d.code.as_str(), d.file.as_deref())).collect();
            assert_eq!(got, [("DEC_REQ11", Some(HTTP)), ("DEC_REQ12", Some(HTTP))]);
        });
}

pub(super) fn analyzer_req88(t: &mut Suite) {
    t.case(
            "`any effect on 状態.操作` の引数: 宛先が、その状態と操作でない効果は DEC_REQ7。位置は、その名前。遷移の効果も。`on` のない `any effect` は、どの効果も受ける。効果でない宣言を指す名前は、DEC_REQ7 にしない",
            || {
                assert_eq!(
                    marked("namespace a {\n  state s: single<string>;\n  state t: list<string>;\n  effect fn put(): effects s.put;\n  effect fn post(): effects t.post;\n  decorator fn onPut(e: any effect on s.put);\n  effect fn drain(): effects t as HasItems -> Empty;\n  decorator fn anyEffect(e: any effect);\n  exception X;\n  @onPut(put) @onPut(post) @onPut(drain) @onPut(e: post) @anyEffect(post) @onPut(X)\n  fn f();\n}\n"),
                    marks(&[("DEC_REQ7", "post"), ("DEC_REQ7", "drain"), ("DEC_REQ7", "post")]),
                );
            },
        );
    t.case(
            "`any effect on 状態.操作` の引数: 名前だけの union は、メンバーの効果のどれかが外れれば、その union の名前が DEC_REQ7。`|` でつないだ値は、項ごと。残りの引数は、値ごと",
            || {
                assert_eq!(
                    marked("namespace a {\n  state s: single<string>;\n  state t: list<string>;\n  effect fn put(): effects s.put;\n  effect fn post(): effects t.post;\n  decorator fn onPut(e: any effect on s.put);\n  union Puts { put; }\n  union Mixed { put; post; }\n  decorator fn posts(...es: any effect on t.post);\n  @onPut(Puts) @onPut(Mixed) @onPut(put | post | Mixed)\n  fn f();\n  @posts(post, put, post)\n  fn g();\n}\n"),
                    marks(&[("DEC_REQ7", "Mixed"), ("DEC_REQ7", "post"), ("DEC_REQ7", "Mixed"), ("DEC_REQ7", "put")]),
                );
            },
        );
    t.case(
            "名前だけの union の引数: メンバーでない宣言を指す名前は DEC_REQ7。`|` でつないだ値は、項ごと。名前だけの union を渡せば、そのメンバーで比べる",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  exception E;\n  exception F;\n  exception G;\n  exception H;\n  union Errors { E; F; }\n  decorator fn onError(error: Errors);\n  union All { Errors; H; }\n  decorator fn onAll(error: All);\n  @onError(E) @onError(G) @onError(E | G | F) @onError(Errors) @onError(All) @onError(M)\n  fn f();\n  @onAll(Errors) @onAll(H) @onAll(G)\n  fn g();\n}\n"),
                    marks(&[("DEC_REQ7", "G"), ("DEC_REQ7", "G"), ("DEC_REQ7", "All"), ("DEC_REQ7", "M"), ("DEC_REQ7", "G")]),
                );
            },
        );
    t.case(
            "`|` でつないだ型の引数: どれもが、名前だけの union なら、どれかのメンバーであればよい。名前だけの union でない型が混じれば、見ない",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  exception E;\n  exception F;\n  exception G;\n  exception H;\n  union Errors { E; F; }\n  decorator fn onError(error: Errors);\n  union Two { E; G; }\n  decorator fn either(error: Errors | Two);\n  decorator fn loose(error: Errors | string);\n  @either(F) @either(G) @either(H) @loose(H)\n  fn f();\n}\n"),
                    marks(&[("DEC_REQ7", "H")]),
                );
            },
        );
    t.case(
            "`any case of …` の引数: 絞りが、渡したケースの classify に当たらなければ DEC_REQ7。位置は、ケースの名前の全体。絞りのない `any case` は、どのケースも受ける",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  classify Actor of never { Customer; }\n  classify Role of never { Admin; }\n  classify Size of M { Small; Large; }\n  decorator fn anyCase(x: any case);\n  decorator fn subj(x: any case of never);\n  decorator fn typed(x: any case of M);\n  decorator fn named(x: any case of Actor);\n  @anyCase(Size.Small) @subj(Role.Admin) @subj(Size.Small) @typed(Size.Large) @typed(Actor.Customer)\n  fn f();\n  @named(Actor.Customer) @named(Role.Admin)\n  fn g();\n}\n"),
                    marks(&[("DEC_REQ7", "Size.Small"), ("DEC_REQ7", "Actor.Customer"), ("DEC_REQ7", "Role.Admin")]),
                );
            },
        );
    t.case(
            "DEC_REQ7 にしない名前: 付けた宣言の引数の名前（同じ名前の宣言があっても。型の誤りは TYPE_REQ4）、宣言を指さない名前、代わりのメンバーを持つ union に触れる名前、代わりを含む型の絞り、`[…]` の中",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  exception E;\n  exception F;\n  exception G;\n  exception H;\n  union Errors { E; F; }\n  decorator fn onError(error: Errors);\n  union Holed { E; Nope; }\n  classify Size of M { Small; Large; }\n  decorator fn onHoled(error: Holed);\n  decorator fn lost(x: any case of Nope2);\n  decorator fn listed(xs: Errors[]);\n  @onError(g) @onError(nope) @onHoled(G) @onError(Holed) @lost(Size.Small) @listed([G])\n  fn f(g: string);\n  @onError(G)\n  fn h(G: string);\n}\n"),
                    marks(&[("RES_REQ1", "Nope"), ("RES_REQ1", "Nope2"), ("TYPE_REQ4", "g"), ("TYPE_REQ4", "G")]),
                );
            },
        );
    t.case(
            "名前付きデコレータの宣言の、`=` の後ろの引数も、DEC_REQ7。名前付きデコレータを指す適用に書いた引数と、受ける宣言の引数のない値は、見ない",
            || {
                assert_eq!(
                    marked("namespace a {\n  state s: single<string>;\n  state t: list<string>;\n  effect fn put(): effects s.put;\n  effect fn post(): effects t.post;\n  decorator fn onPut(e: any effect on s.put);\n  decorator fixed = onPut(post);\n  decorator again = fixed(post);\n  @fixed(post)\n  @onPut(put, post, nope: post)\n  fn f();\n}\n"),
                    marks(&[("DEC_REQ12", "fixed"), ("DEC_REQ11", "post"), ("DEC_REQ11", "post"), ("DEC_REQ11", "nope"), ("DEC_REQ7", "post")]),
                );
            },
        );
    t.case(
            "付け先ごとに重ねた宣言は、付けた要素に当たる宣言の引数で見る。診断の並びは、適用の引数の値の型の診断の後ろ",
            || {
                assert_eq!(
                    marked("namespace a {\n  state s: single<string>;\n  state t: list<string>;\n  effect fn put(): effects s.put;\n  effect fn post(): effects t.post;\n  decorator fn onPut(e: any effect on s.put);\n  model M { id: string; }\n  decorator k(e: any effect on s.put) for model;\n  decorator k(e: any effect on t.post) for read;\n  decorator fn typed(x: int);\n  @k(post) @k(put)\n  model T { }\n  @k(post) @k(put)\n  read fn all(): string[] reads t;\n  @onPut(post) @typed(\"x\")\n  fn f();\n}\n"),
                    marks(&[("TYPE_REQ4", "\"x\""), ("DEC_REQ7", "post"), ("DEC_REQ7", "put"), ("DEC_REQ7", "post")]),
                );
            },
        );
    t.case(
            "`any effect on 状態.操作` の引数: 代わりのメンバーを持つ union と、`on` の状態が、代わりの引数は、DEC_REQ7 にしない",
            || {
                assert_eq!(
                    marked("namespace a {\n  state s: single<string>;\n  state t: list<string>;\n  effect fn post(): effects t.post;\n  union Holed { post; Nope; }\n  decorator fn onPut(e: any effect on s.put);\n  decorator fn lostOn(e: any effect on nope.put);\n  @onPut(Holed) @lostOn(post)\n  fn f();\n}\n"),
                    marks(&[("RES_REQ1", "Nope"), ("RES_REQ1", "nope.put")]),
                );
            },
        );
    t.case("語彙のファイルの適用も、見る", || {
            let found = parse_with(
                &[(PATH, "namespace a {\n  fn f();\n}\n")],
                &[(HTTP, "namespace http {\n  exception E;\n  exception G;\n  union Errors { E; }\n  decorator fn onError(error: Errors);\n  @onError(G)\n  fn g();\n}\n")],
            );
            let got: Vec<(&str, Option<&str>)> = found.iter().map(|d| (d.code.as_str(), d.file.as_deref())).collect();
            assert_eq!(got, [("DEC_REQ7", Some(HTTP))]);
        });
}

pub(super) fn analyzer_req89(t: &mut Suite) {
    t.case(
            "`@param`: 名前が、コメントを付けた要素の引数になければ DOC_REQ1。位置は、タグの後ろの名前。引数を持つのは、op、exception、effect、read、デコレータの宣言だけ。名前空間のブロックのコメントが、先",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  /**\n   * @param m ある\n   * @param nope ない\n   */\n  fn f(m: M): M;\n  /** @param wait ある\n   * @param delay ない */\n  exception Busy(wait: duration);\n  /** @param s 状態 */\n  state rows: list<M>;\n  /** @param m ある\n   * @param row ない */\n  effect fn add(m: M): effects rows.post;\n  /** @param id ある\n   * @param key ない */\n  read fn byId(id: string): M? reads rows;\n  /** @param code ある\n   * @param other ない */\n  decorator fn d(code: int);\n  /** @param n ある\n   * @param o ない */\n  decorator weight(n: int) for model;\n  /** @param w 名前付き */\n  decorator heavy = weight(3);\n  /** @param x フィールド */\n  model N {\n    /** @param y フィールド */\n    x: string;\n  }\n  /** @param u union */\n  union U {\n    /** @param v アーム */\n    A: M;\n  }\n  /** @param e union */\n  union Es {\n    /** @param g メンバー */\n    Busy;\n  }\n  /** @param c classify */\n  classify K of M {\n    /** @param k ケース */\n    A;\n  }\n  /** @param q scalar */\n  scalar Id extends string;\n}\n/** @param ns 名前空間 */\nnamespace b { }\n"),
                    marks(&[("DOC_REQ1", "ns"), ("DOC_REQ1", "nope"), ("DOC_REQ1", "delay"), ("DOC_REQ1", "s"), ("DOC_REQ1", "row"), ("DOC_REQ1", "key"), ("DOC_REQ1", "other"), ("DOC_REQ1", "o"), ("DOC_REQ1", "w"), ("DOC_REQ1", "x"), ("DOC_REQ1", "y"), ("DOC_REQ1", "u"), ("DOC_REQ1", "v"), ("DOC_REQ1", "e"), ("DOC_REQ1", "g"), ("DOC_REQ1", "c"), ("DOC_REQ1", "k"), ("DOC_REQ1", "q")]),
                );
            },
        );
    t.case(
            "`@throws` と `@see`: 例外を指さない `@throws` の名前と、宣言を指さない `@see` の名前は DOC_REQ1。op と effect のほかの要素の `@throws` は、投げる例外にあるかを、見ない",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  exception E;\n  exception F;\n  union Errs { E; F; }\n  /**\n   * @throws E ある\n   * @throws Nope ない\n   * @throws M 例外でない\n   * @throws Errs union\n   * @see g\n   * @see M\n   * @see Nothing\n   * @see M.id\n   */\n  fn f(): throws E;\n  /**\n   * @throws F\n   * @throws Lost\n   */\n  model N { x: string; }\n  /** @throws E */\n  exception G(n: int);\n  /** @throws E */\n  decorator fn d(code: int);\n  state rows: list<M>;\n  /** @throws E */\n  read fn g(): M[] reads rows;\n}\n/** @throws a.E\n * @throws a.Gone\n * @see a.M */\nnamespace b { }\n"),
                    marks(&[("DOC_REQ1", "a.Gone"), ("DOC_REQ1", "Nope"), ("DOC_REQ1", "M"), ("DOC_REQ1", "Errs"), ("DOC_REQ1", "Nothing"), ("DOC_REQ1", "M.id"), ("DOC_REQ1", "Lost")]),
                );
            },
        );
    t.case(
            "二度書いた `@param` の名前と、同じ例外を指す `@throws` は、二つ目から DOC_REQ2。引数にない名前と、例外を指さない名前は、二度書いても DOC_REQ1。`@see` は、何度でも書ける",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  exception E;\n  /**\n   * @param m 一度目\n   * @param m 二度目\n   * @param m 三度目\n   * @param x 一度目\n   * @param x 二度目\n   * @throws E 一度目\n   * @throws a.E 二度目\n   * @throws Nope 一度目\n   * @throws Nope 二度目\n   * @see M\n   * @see M\n   */\n  fn f(m: M): M throws E;\n  /**\n   * @throws E\n   * @throws E\n   */\n  model N { x: string; }\n}\n"),
                    marks(&[("DOC_REQ2", "m"), ("DOC_REQ2", "m"), ("DOC_REQ1", "x"), ("DOC_REQ1", "x"), ("DOC_REQ2", "a.E"), ("DOC_REQ1", "Nope"), ("DOC_REQ1", "Nope"), ("DOC_REQ2", "E")]),
                );
            },
        );
    t.case(
            "op の `@throws`: ほかの名前空間から見た、その op の例外になければ DOC_REQ1。配線が伝える例外と、`outer throws` の例外は、書ける。effect の `@throws` は、その `throws` になければ DOC_REQ1",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  exception E;\n  exception F;\n  exception Net;\n  state rows: list<M>;\n  /**\n   * @throws E 投げる\n   * @throws F 投げない\n   */\n  fn leaf(m: M): M throws E;\n  /**\n   * @throws E 伝える\n   * @throws F 投げない\n   */\n  fn wiring(m: M): M {\n    return leaf(m);\n  }\n  decorator fn door(): outer throws Net;\n  /**\n   * @throws Net 外から見たときだけ\n   * @throws E 投げない\n   */\n  @door\n  fn fetch(m: M): M;\n  /**\n   * @throws E 投げる\n   * @throws F 投げない\n   */\n  effect fn add(m: M): throws E effects rows.post;\n  /** @throws E 投げない */\n  effect fn put(m: M): effects rows.put;\n}\n"),
                    marks(&[("DOC_REQ1", "F"), ("DOC_REQ1", "F"), ("DOC_REQ1", "E"), ("DOC_REQ1", "F"), ("DOC_REQ1", "E")]),
                );
            },
        );
    t.case(
            "op の `throws` の節か、effect の `throws` に、代わりの例外があれば、投げる例外は、見ない",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  exception E;\n  exception F;\n  state rows: list<M>;\n  /** @throws F */\n  fn f(): throws E, Nope;\n  /** @throws F */\n  effect fn add(m: M): throws Lost effects rows.post;\n}\n"),
                    marks(&[("RES_REQ1", "Nope"), ("RES_REQ1", "Lost")]),
                );
            },
        );
    t.case(
            "デコレータのタグ: 指す宣言が、`@hint` の付いた、`rest` でない `string` の引数一つの `decorator fn` か `decorator … for` でなければ DEC_REQ25。位置は、`@` の後ろの名前。省ける引数は、書ける。指す宣言のないタグは、見ない",
            || {
                assert_eq!(
                    marked("namespace note {\n  @hint\n  decorator context(text: string) for model, field, case, classify;\n  @hint\n  decorator opt(text: string?) for model;\n  @hint\n  decorator fn onOp(text: string);\n  decorator plain(text: string) for model;\n  @hint\n  decorator mark for model;\n  @hint\n  decorator weight(n: int) for model;\n  @hint\n  decorator owner(doc: string, heading: string) for model;\n  @hint\n  decorator words(...texts: string) for model;\n  @hint\n  decorator either(value: string | int) for model;\n  decorator fixed = context(\"決まった文章\");\n}\nnamespace a {\n  /**\n   * @note.context 書ける\n   * @note.opt 書ける\n   * @note.plain 印がない\n   * @note.mark 引数がない\n   * @note.weight 3\n   * @note.owner 二つ\n   * @note.words 残り\n   * @note.either 二つの型\n   * @note.fixed 名前付き\n   * @note.nope ない\n   * @note.onOp 付け先が違う\n   */\n  model M {\n    /** @note.context 書ける\n     * @note.plain 印がない */\n    id: string;\n  }\n  /** @note.context 書ける */\n  classify K of M {\n    /** @note.context 書ける\n     * @note.fixed 名前付き */\n    A;\n  }\n  /** @note.onOp 書ける */\n  fn f();\n}\n"),
                    marks(&[("RES_REQ1", "note.nope"), ("DEC_REQ1", "note.onOp"), ("DEC_REQ1", "note.plain"), ("DEC_REQ25", "note.plain"), ("DEC_REQ25", "note.mark"), ("DEC_REQ25", "note.weight"), ("DEC_REQ25", "note.owner"), ("DEC_REQ25", "note.words"), ("DEC_REQ25", "note.either"), ("DEC_REQ25", "note.fixed"), ("DEC_REQ25", "note.fixed")]),
                );
            },
        );
    t.case(
            "アームに、その場で書いた model のフィールドと、`ambient` の値のコメントも、見る。名前空間のブロックのコメントの名前は、ブロックを書いた所から探す。ケースのタグは、そのケースに当たる宣言で確かめる: 当たる宣言がなければ、DEC_REQ1 だけ",
            || {
                assert_eq!(
                    marked("/** @see inner */\nnamespace a {\n  model M { id: string; }\n  fn inner();\n  union U {\n    X: {\n      /** @param z フィールド */\n      f: string;\n    };\n  }\n  classify K of M {\n    /** @a.plainK 印がない */\n    A;\n  }\n  classify J of M {\n    /** @a.plainK 当たらない */\n    B;\n  }\n  decorator plainK(text: string) for case of K;\n  /** @param x ambient\n   * @see Nothing */\n  ambient bounds: M;\n}\n"),
                    marks(&[("DEC_REQ1", "a.plainK"), ("DOC_REQ1", "inner"), ("DOC_REQ1", "z"), ("DEC_REQ25", "a.plainK"), ("DOC_REQ1", "x"), ("DOC_REQ1", "Nothing")]),
                );
            },
        );
    t.case(
            "同じ名前の op の、後ろの宣言（RES_REQ6）の `@throws` は、その宣言の例外で確かめる",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  exception E;\n  exception Net;\n  decorator fn door(): outer throws Net;\n  fn fetch(m: M): M throws E;\n  /**\n   * @throws Net 外から見たときだけ\n   * @throws E 投げない\n   */\n  @door\n  fn fetch(m: M): M;\n}\n"),
                    marks(&[("RES_REQ6", "fetch"), ("DOC_REQ1", "E")]),
                );
            },
        );
    t.case("語彙のファイルのコメントも、見る。一つのコメントの中は、タグを書いた順", || {
            let found = parse_with(
                &[(PATH, "namespace a {\n  fn f();\n}\n")],
                &[(HTTP, "namespace http {\n  decorator plain(text: string) for model;\n  /**\n   * @http.plain 印がない\n   * @param nope ない\n   * @see Nothing\n   */\n  model G { }\n}\n")],
            );
            let got: Vec<(&str, Option<&str>)> = found.iter().map(|d| (d.code.as_str(), d.file.as_deref())).collect();
            assert_eq!(got, [("DEC_REQ25", Some(HTTP)), ("DOC_REQ1", Some(HTTP)), ("DOC_REQ1", Some(HTTP))]);
        });
}

pub(super) fn analyzer_req90(t: &mut Suite) {
    t.case(
            "例外の分類: `any exception as …` を持たないケースと、二つ持つケースと、`X as …` を持つケースは CLS_REQ10。位置は、ケースの名前",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  exception Failed;\n  exception Broken;\n  model M { id: string; }\n  classify C of any exception {\n    None;\n    Twice: any exception as Failed, any exception as Broken;\n    Value: M as M;\n    Mixed: any exception as Failed, M as M;\n    Rest: any exception as else;\n  }\n}\n", "CLS_REQ10"),
                    marks(&[("CLS_REQ10", "None"), ("CLS_REQ10", "Twice"), ("CLS_REQ10", "Value"), ("CLS_REQ10", "Mixed")]),
                );
            },
        );
    t.case(
            "例外の分類: 前に書いた名前と、同じ例外を指す名前は CLS_REQ10。位置は、その名前。前のケースの名前も、同じケースの前の名前も数え、例外の union は、メンバーの例外に開く",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  exception Failed;\n  exception Broken;\n  exception Lost;\n  union Transport { Broken; Lost; }\n  classify C of any exception {\n    Soft: any exception as Failed | Failed;\n    Hard: any exception as Transport;\n    Late: any exception as Lost | Failed;\n    Other: any exception as else;\n  }\n}\n", "CLS_REQ10"),
                    marks(&[("CLS_REQ10", "Failed"), ("CLS_REQ10", "Lost"), ("CLS_REQ10", "Failed")]),
                );
            },
        );
    t.case(
            "例外の分類: 同じ例外は、別の classify の名前と比べない。union の名前が、前の名前と同じ例外を指せば、その union の名前が CLS_REQ10",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  exception Failed;\n  exception Broken;\n  union Transport { Broken; Failed; }\n  classify C of any exception {\n    Soft: any exception as Failed;\n  }\n  classify D of any exception {\n    Soft: any exception as Failed;\n    Hard: any exception as Transport;\n  }\n}\n", "CLS_REQ10"),
                    marks(&[("CLS_REQ10", "Transport")]),
                );
            },
        );
    t.case(
            "例外の分類: 指す例外が代わり `$missing:exception` の名前は、診断にせず、前に書いた名前にも数えない。数が合わないケースの名前は、前に書いた名前に数えない",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  exception Failed;\n  model M { id: string; }\n  union Odd { M; }\n  classify C of any exception {\n    Soft: any exception as Nope | Nope;\n    Hard: any exception as Odd | Odd;\n    Twice: any exception as Failed, any exception as Failed;\n    Once: any exception as Failed;\n  }\n}\n", "CLS_REQ10"),
                    marks(&[("CLS_REQ10", "Twice")]),
                );
            },
        );
    t.case(
            "例外の分類: union の指す例外の一部が代わり `$missing:exception` でも、残りの例外は、前に書いた名前と比べる",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  exception Failed;\n  model M { id: string; }\n  union Part { M; Failed; }\n  classify C of any exception {\n    Soft: any exception as Failed;\n    Hard: any exception as Part;\n  }\n}\n", "CLS_REQ10"),
                    marks(&[("CLS_REQ10", "Part")]),
                );
            },
        );
    t.case(
            "例外の分類でない classify の `any exception as …` は CLS_REQ10。位置は、その `any`。対象が `never` の classify も",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  exception Failed;\n  model M { id: string; }\n  classify C of M {\n    A: any exception as Failed, any exception as else;\n    B;\n  }\n  classify N of never {\n    A: any exception as Failed;\n  }\n}\n", "CLS_REQ10"),
                    marks(&[("CLS_REQ10", "any"), ("CLS_REQ10", "any"), ("CLS_REQ10", "any")]),
                );
            },
        );
    t.case(
            "診断の並び: CLS_REQ10 は、どの classify の `as else`（CLS_REQ7）と `as none`（CLS_REQ8）の診断よりも後ろで、classify を書いた順",
            || {
                assert_eq!(
                    marked("namespace a {\n  exception Failed;\n  model M { id: string; }\n  classify C of any exception {\n    A;\n  }\n  classify D of M {\n    A: M as else;\n  }\n  classify E of M {\n    A: any exception as Failed;\n  }\n}\n"),
                    marks(&[("CLS_REQ7", "else"), ("CLS_REQ10", "A"), ("CLS_REQ10", "any")]),
                );
            },
        );
}

pub(super) fn analyzer_req91(t: &mut Suite) {
    t.case(
            "包む相手を受ける引数の名前で始まる、値の位置の名前は DEC_REQ15。位置は、最初の要素。呼び出しの名前は、当たらない",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  fn note(label: string);\n  decorator fn d(next: fn) {\n    note(next);\n    note(next.label);\n    next();\n  }\n}\n", "DEC_REQ15"),
                    marks(&[("DEC_REQ15", "next"), ("DEC_REQ15", "next")]),
                );
            },
        );
    t.case(
            "型を持たない `decorator fn` の引数（`any …`、`|` でつないだ型、残りの引数）で始まる、値の位置と呼び出しの名前は DEC_REQ19。型を一つ書いた引数は、当たらない",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  state log: list<string>;\n  fn note(text: string);\n  decorator fn d(next: fn, target: any state, value: string | int, label: string, ...labels: string) {\n    note(target);\n    note(value);\n    note(label);\n    note(labels);\n    target.post(label);\n    next();\n  }\n}\n", "DEC_REQ19"),
                    marks(&[("DEC_REQ19", "target"), ("DEC_REQ19", "value"), ("DEC_REQ19", "labels"), ("DEC_REQ19", "target")]),
                );
            },
        );
    t.case(
            "診断の並び: ほかの、本体の名前の診断と合わせて、書いた順",
            || {
                assert_eq!(
                    marked("namespace a {\n  fn note(text: string);\n  decorator fn d(next: fn, ...labels: string) {\n    note(nope);\n    note(next);\n    note(labels);\n    next();\n  }\n}\n"),
                    marks(&[("RES_REQ1", "nope"), ("DEC_REQ15", "next"), ("DEC_REQ19", "labels")]),
                );
            },
        );
}

pub(super) fn analyzer_req92(t: &mut Suite) {
    t.case(
            "包む相手の呼び出しに書いた引数は DEC_REQ15。位置は、最初の引数",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  decorator fn d(next: fn) {\n    next(\"x\", \"y\");\n  }\n}\n", "DEC_REQ15"),
                    marks(&[("DEC_REQ15", "\"x\"")]),
                );
            },
        );
    t.case(
            "`for` の本体と、`disjoint` のアームの中の呼び出しは DEC_REQ15。位置は、呼び出し。`match` のアームの中は、当たらない",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  model T { ok: boolean; }\n  fn ticket(): T;\n  classify Gate of T { Open; Closed; }\n  fn ids(): string[];\n  fn note();\n  decorator fn d(next: fn) {\n    val all = ids();\n    for (val id of all) {\n      next();\n    }\n    disjoint {\n      note();\n      next();\n    }\n    val t = ticket();\n    match (t by Gate) {\n      Open => next();\n      Closed => note();\n    }\n  }\n}\n", "DEC_REQ15"),
                    marks(&[("DEC_REQ15", "next()"), ("DEC_REQ15", "next()")]),
                );
            },
        );
    t.case(
            "囲む `try` の、`catch` のブロックの中と、`try` のブロックの最初の文でない呼び出しは DEC_REQ15。外の `try` のブロックの最初の文が、中の `try` なら、中の呼び出しも、当たる",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  fn note();\n  decorator fn first(next: fn) {\n    try {\n      next();\n    } catch (e) {\n      throw e;\n    }\n  }\n  decorator fn late(next: fn) {\n    try {\n      note();\n      next();\n    } catch (e) {\n      next();\n    }\n  }\n  decorator fn nested(next: fn) {\n    try {\n      try {\n        next();\n      } catch (e) {\n        throw e;\n      }\n    } catch (e) {\n      throw e;\n    }\n  }\n}\n", "DEC_REQ15"),
                    marks(&[("DEC_REQ15", "next()"), ("DEC_REQ15", "next()"), ("DEC_REQ15", "next()")]),
                );
            },
        );
    t.case(
            "`try` の中の `for` の中の呼び出しは、`for` の行にだけ当たり、診断は一つ",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  fn ids(): string[];\n  decorator fn d(next: fn) {\n    try {\n      val all = ids();\n      for (val id of all) {\n        next();\n      }\n    } catch (e) {\n      throw e;\n    }\n  }\n}\n", "DEC_REQ15"),
                    marks(&[("DEC_REQ15", "next()")]),
                );
            },
        );
    t.case(
            "引数を書いた呼び出しが、`for` の中にもあれば、診断は二つで、引数の診断が、先",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  fn ids(): string[];\n  decorator fn d(next: fn) {\n    val all = ids();\n    for (val id of all) {\n      next(id);\n    }\n  }\n}\n", "DEC_REQ15"),
                    marks(&[("DEC_REQ15", "id"), ("DEC_REQ15", "next(id)")]),
                );
            },
        );
}

pub(super) fn analyzer_req93(t: &mut Suite) {
    t.case(
            "`decorator fn`: 本体と、包む相手を受ける引数の、どちらかだけを持てば DEC_REQ24。位置は、本体だけなら宣言の名前、引数だけなら、その引数の名前",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  fn note();\n  decorator fn bodied() {\n    note();\n  }\n  decorator fn bare(next: fn);\n  decorator fn both(next: fn) {\n    next();\n  }\n  decorator fn neither();\n}\n", "DEC_REQ24"),
                    marks(&[("DEC_REQ24", "bodied"), ("DEC_REQ24", "next")]),
                );
            },
        );
    t.case(
            "`decorator fn`: 本体を持ち、包む相手を受ける引数と同じ名前の引数（残りの引数も）を持てば DEC_REQ24。位置は、包む相手を受ける引数の名前",
            || {
                assert_eq!(
                    marked("namespace a {\n  decorator fn twice(next: fn, next: int) {\n    next();\n  }\n  decorator fn rest(go: fn, ...go: string) {\n    go();\n  }\n}\n")
                        .into_iter()
                        .filter(|(code, _)| code == "DEC_REQ24")
                        .collect::<Vec<_>>(),
                    marks(&[("DEC_REQ24", "next"), ("DEC_REQ24", "go")]),
                );
            },
        );
    t.case(
            "`decorator fn`: 本体の道のどれかで、包む相手を、一度も呼ばないか、二度以上呼べば DEC_REQ16。宣言ごとに一つ。位置は、宣言の名前",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  exception Denied;\n  model T { ok: boolean; }\n  fn ticket(): T;\n  fn label(): string;\n  classify Gate of T { Open; Closed; Held; }\n  fn note();\n  \
                     decorator fn none(next: fn) {\n    note();\n  }\n  \
                     decorator fn many(next: fn) {\n    next();\n    next();\n    next();\n  }\n  \
                     decorator fn half(next: fn) {\n    val t = ticket();\n    match (t by Gate) {\n      Open => next();\n      Closed => note();\n      Held => throw Denied;\n    }\n  }\n  \
                     decorator fn blocks(next: fn) {\n    val t = ticket();\n    match (t by Gate) {\n      Open => {\n        note();\n        next();\n      };\n      else => {\n        next();\n        next();\n      };\n    }\n  }\n  \
                     decorator fn valued(next: fn) {\n    val t = ticket();\n    val s = match (t by Gate) {\n      Open => {\n        next();\n        return label();\n      };\n      else => \"none\";\n    };\n    note();\n  }\n  \
                     decorator fn both(next: fn) {\n    val t = ticket();\n    match (t by Gate) {\n      Open => note();\n      Closed => next();\n      Held => {\n        next();\n        next();\n      };\n    }\n  }\n}\n", "DEC_REQ16"),
                    marks(&[("DEC_REQ16", "none"), ("DEC_REQ16", "many"), ("DEC_REQ16", "half"), ("DEC_REQ16", "blocks"), ("DEC_REQ16", "valued"), ("DEC_REQ16", "both")]),
                );
            },
        );
    t.case(
            "`decorator fn`: 例外を投げて終わる道（`throw` のアームと、`throw` で終わるアームのブロック）は数えず、`try` の文は、`try` のブロックの中で数える。包む相手を受ける引数のない宣言は、当たらない",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  exception Denied;\n  model T { ok: boolean; }\n  fn ticket(): T;\n  fn label(): string;\n  classify Gate of T { Open; Closed; }\n  fn note();\n  \
                     decorator fn guarded(next: fn) {\n    val t = ticket();\n    match (t by Gate) {\n      Open => next();\n      Closed => throw Denied;\n    }\n  }\n  \
                     decorator fn blocked(next: fn) {\n    val t = ticket();\n    match (t by Gate) {\n      Open => next();\n      Closed => {\n        note();\n        throw Denied;\n      };\n    }\n  }\n  \
                     decorator fn tried(next: fn) {\n    try {\n      next();\n      note();\n    } catch (e) {\n      note();\n    }\n  }\n  \
                     decorator fn valued(next: fn) {\n    val t = ticket();\n    val s = match (t by Gate) {\n      Open => {\n        next();\n        return label();\n      };\n      Closed => {\n        next();\n        return label();\n      };\n    };\n    note();\n  }\n  \
                     decorator fn assigned(next: fn) {\n    val t = ticket();\n    val s: string;\n    s = match (t by Gate) {\n      Open => {\n        next();\n        return label();\n      };\n      Closed => {\n        next();\n        return label();\n      };\n    };\n    note();\n  }\n  \
                     decorator fn bodied() {\n    note();\n  }\n}\n", "DEC_REQ16"),
                    marks(&[]),
                );
            },
        );
    t.case(
            "`implicit calls` の節: 本体を持つ `decorator fn` と、付け先に op、read、effect、param でないものを持つ `for` の形は DEC_REQ26。位置は、最初の節の `implicit`",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  implicit fn note();\n  implicit fn trace();\n  decorator fn wrapped(next: fn): implicit calls note {\n    next();\n  }\n  decorator fn plain(): implicit calls note;\n  decorator onModel for model: implicit calls note;\n  decorator mixed for op, state: implicit calls note;\n  decorator fine for op, read fn, effect fn, param: implicit calls note;\n  decorator twice for case:\n    implicit calls note\n    implicit calls trace;\n}\n", "DEC_REQ26"),
                    marks(&[("DEC_REQ26", "implicit"), ("DEC_REQ26", "implicit"), ("DEC_REQ26", "implicit"), ("DEC_REQ26", "implicit")]),
                );
            },
        );
    t.case(
            "`implicit calls` の相手: `implicit read fn` は、付け先が `read fn` だけ、`implicit effect fn` は `effect fn` だけでなければ DEC_REQ27。位置は、書いた名前ごと",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  model M { id: string; }\n  implicit read fn pick(): M[];\n  implicit effect fn put(row: M);\n  implicit fn note();\n  decorator fn onOp(): implicit calls pick, note;\n  decorator both for read fn, effect fn: implicit calls pick, put, pick;\n  decorator onRead for read fn: implicit calls pick, put;\n  decorator onEffect for effect fn: implicit calls put;\n}\n", "DEC_REQ27"),
                    marks(&[("DEC_REQ27", "pick"), ("DEC_REQ27", "pick"), ("DEC_REQ27", "put"), ("DEC_REQ27", "pick"), ("DEC_REQ27", "put")]),
                );
            },
        );
    t.case(
            "診断の並び: 説明のコメントのタグ（DOC_REQ1）の診断の後ろ。宣言を書いた順で、一つの宣言の中は、書いた順",
            || {
                let found = marked("namespace a {\n  implicit read fn pick(): string[];\n  fn note();\n  decorator fn early(next: fn): implicit calls pick;\n  decorator fn dup(go: fn, go: int) {\n    note();\n  }\n  /**\n   * @param nope ない\n   */\n  fn f();\n}\n");
                assert_eq!(found, marks(&[("DOC_REQ1", "nope"), ("DEC_REQ24", "next"), ("DEC_REQ27", "pick"), ("DEC_REQ16", "dup"), ("DEC_REQ24", "go")]));
            },
        );
}

pub(super) fn analyzer_req94(t: &mut Suite) {
    t.case(
            "`C` の指す classify が、型を対象にしない（op の分類、状態の分類、例外の分類）: 位置は、`C`",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  model Order { id: string; }\n  model Job { id: string; }\n  state orders: list<Order>;\n  state one: single<Order>;\n  fn find(): Order?;\n  exception Failed;\n  classify Stage of Order { Draft; Accepted; }\n  classify Life of Order? { Open: Order? as Order; Absent: Order? as none; }\n  classify Progress of Job { Queued; Done; }\n  classify Hit of find { Found: find as Order; Missing: find as else; }\n  classify Filled of orders { Some; None; }\n  classify Why of any exception { Soft: any exception as Failed; Rest: any exception as else; }\n  classify Lost of Nope { A; }\n  state bad: list<Nope>;\n  effect fn a(order: Order): effects orders.post as Hit.Found;\n  effect fn b(order: Order): effects orders.post as Filled.Some;\n  effect fn c(order: Order): effects orders.put as a.Why.Soft;\n}\n", "STATE_REQ7"),
                    marks(&[("STATE_REQ7", "Hit"), ("STATE_REQ7", "Filled"), ("STATE_REQ7", "a.Why")]),
                );
            },
        );
    t.case(
            "`C` の指す classify の対象が、`element` でも、その省略できる型でもない: 位置は、`C`。対象が、`element` か、その省略できる型なら、診断にしない（`single` の state も）",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  model Order { id: string; }\n  model Job { id: string; }\n  state orders: list<Order>;\n  state one: single<Order>;\n  fn find(): Order?;\n  exception Failed;\n  classify Stage of Order { Draft; Accepted; }\n  classify Life of Order? { Open: Order? as Order; Absent: Order? as none; }\n  classify Progress of Job { Queued; Done; }\n  classify Hit of find { Found: find as Order; Missing: find as else; }\n  classify Filled of orders { Some; None; }\n  classify Why of any exception { Soft: any exception as Failed; Rest: any exception as else; }\n  classify Lost of Nope { A; }\n  state bad: list<Nope>;\n  effect fn a(order: Order): effects orders.put as Progress.Done;\n  effect fn b(order: Order): effects one.put as a.Progress.Queued;\n  effect fn c(order: Order): effects orders.put as Stage.Draft;\n  effect fn d(order: Order): effects orders.put as Life.Open;\n  effect fn e(order: Order): effects one.put as Stage.Accepted;\n}\n", "STATE_REQ7"),
                    marks(&[("STATE_REQ7", "Progress"), ("STATE_REQ7", "a.Progress")]),
                );
            },
        );
    t.case(
            "`K` が、`C` の指す classify のケースでない: 位置は、`K`。一つの効果に、診断は、一つ（行の引数が、なくても）",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  model Order { id: string; }\n  model Job { id: string; }\n  state orders: list<Order>;\n  state one: single<Order>;\n  fn find(): Order?;\n  exception Failed;\n  classify Stage of Order { Draft; Accepted; }\n  classify Life of Order? { Open: Order? as Order; Absent: Order? as none; }\n  classify Progress of Job { Queued; Done; }\n  classify Hit of find { Found: find as Order; Missing: find as else; }\n  classify Filled of orders { Some; None; }\n  classify Why of any exception { Soft: any exception as Failed; Rest: any exception as else; }\n  classify Lost of Nope { A; }\n  state bad: list<Nope>;\n  effect fn a(order: Order): effects orders.put as Stage.Packed;\n  effect fn b(): effects orders.put as a.Stage.Packed;\n  effect fn c(): effects orders.put as Progress.Done;\n}\n", "STATE_REQ7"),
                    marks(&[("STATE_REQ7", "Packed"), ("STATE_REQ7", "Packed"), ("STATE_REQ7", "Progress")]),
                );
            },
        );
    t.case(
            "行の引数が、ちょうど一つでない（ない、二つ、並び、省略できる型）: 位置は、`as` の後ろの名前の全体（`else` も）。ちょうど一つ（絞り込んだ型も）と、`as` を書かない効果は、診断にしない",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  model Order { id: string; }\n  model Job { id: string; }\n  state orders: list<Order>;\n  state one: single<Order>;\n  fn find(): Order?;\n  exception Failed;\n  classify Stage of Order { Draft; Accepted; }\n  classify Life of Order? { Open: Order? as Order; Absent: Order? as none; }\n  classify Progress of Job { Queued; Done; }\n  classify Hit of find { Found: find as Order; Missing: find as else; }\n  classify Filled of orders { Some; None; }\n  classify Why of any exception { Soft: any exception as Failed; Rest: any exception as else; }\n  classify Lost of Nope { A; }\n  state bad: list<Nope>;\n  effect fn a(id: string): effects orders.put as Stage.Accepted;\n  effect fn b(before: Order, after: Order on Stage.Draft): effects orders.put as a.Stage.Accepted;\n  effect fn c(changed: Order[]): effects orders.put as else;\n  effect fn d(order: Order?): effects orders.post as Stage.Draft;\n  effect fn e(): effects orders.put as else;\n  effect fn f(order: Order on Stage.Draft): effects orders.put as Stage.Accepted;\n  effect fn g(order: Order): effects orders.put as else;\n  effect fn h(id: string): effects orders.delete;\n}\n", "STATE_REQ7"),
                    marks(&[("STATE_REQ7", "Stage.Accepted"), ("STATE_REQ7", "a.Stage.Accepted"), ("STATE_REQ7", "else"), ("STATE_REQ7", "Stage.Draft"), ("STATE_REQ7", "else")]),
                );
            },
        );
    t.case(
            "診断にしないもの: state が、代わり、`element` が、代わりを含む state、classify を指さない `C`（ない名前、model）、対象が、代わりを含む classify、型が、代わりを含む引数を持つ効果",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  model Order { id: string; }\n  model Job { id: string; }\n  state orders: list<Order>;\n  state one: single<Order>;\n  fn find(): Order?;\n  exception Failed;\n  classify Stage of Order { Draft; Accepted; }\n  classify Life of Order? { Open: Order? as Order; Absent: Order? as none; }\n  classify Progress of Job { Queued; Done; }\n  classify Hit of find { Found: find as Order; Missing: find as else; }\n  classify Filled of orders { Some; None; }\n  classify Why of any exception { Soft: any exception as Failed; Rest: any exception as else; }\n  classify Lost of Nope { A; }\n  state bad: list<Nope>;\n  effect fn a(): effects nope.put as Stage.Draft;\n  effect fn b(): effects bad.put as else;\n  effect fn c(): effects bad.put as Stage.Draft;\n  effect fn d(): effects orders.put as Nope.X;\n  effect fn e(): effects orders.put as Order.X;\n  effect fn f(): effects orders.put as Lost.A;\n  effect fn g(x: Nope): effects orders.put as else;\n  effect fn h(x: Nope): effects orders.put as Stage.Draft;\n}\n", "STATE_REQ7"),
                    marks(&[]),
                );
            },
        );
    t.case(
            "診断の並びは、効果の宛先の遷移の診断（STATE_REQ4）の後ろ",
            || {
                assert_eq!(
                    marked("state carts: list<string>;\nclassify C of carts { A; B; }\neffect fn late(): effects carts.put as else;\neffect fn early(): effects C as A -> Paid;\n"),
                    marks(&[("STATE_REQ4", "Paid"), ("STATE_REQ7", "else")]),
                );
            },
        );
}

pub(super) fn analyzer_req95(t: &mut Suite) {
    t.case(
            "`bind` が、一つの op の二つ以上の位置（引数、model のフィールドを辿った位置）に当たれば BIND_REQ1。位置は、`bind` の状態の名前で、op ごとに、一つ。位置が、一つか、ない op は、診断にしない",
            || {
                assert_eq!(
                    bind_marks("namespace a {\n  scalar Token extends string;\n  state token: single<Token>;\n  bind token to a.*;\n  model In { token: Token; id: string; }\n  fn two(x: Token, y: Token);\n  fn deep(in: In, extra: Token);\n  fn one(in: In);\n  fn none(id: string);\n}\n"),
                    marks(&[("BIND_REQ1", "token"), ("BIND_REQ1", "token")]),
                );
            },
        );
    t.case(
            "`nullable` の state の `bind` が、省略できない、ただ一つの位置（引数、model のフィールド）に当たれば BIND_REQ2。省略できる位置と、`single` の state は、診断にしない。位置が、二つ以上なら、BIND_REQ1 だけ",
            || {
                assert_eq!(
                    bind_marks("namespace a {\n  scalar Token extends string;\n  scalar Key extends string;\n  state token: nullable<Token>;\n  state key: single<Key>;\n  bind token to a.*;\n  bind key to a.*;\n  model In { token: Token; }\n  model Soft { token: Token?; }\n  fn g(t: Token);\n  fn h(in: In);\n  fn soft(t: Token?);\n  fn softer(in: Soft);\n  fn both(x: Token, y: Token?);\n  fn fixed(key: Key);\n}\n"),
                    marks(&[("BIND_REQ2", "token"), ("BIND_REQ2", "token"), ("BIND_REQ1", "token")]),
                );
            },
        );
    t.case(
            "同じ名前空間の、前の `bind` と、同じ op の、同じ位置に当たる `bind` は BIND_REQ5。位置は、後ろの `bind` の状態の名前で、前の `bind` ごとに、一つ。別の名前空間の `bind` とは、比べない",
            || {
                assert_eq!(
                    bind_marks("namespace a {\n  export scalar Token extends string;\n  state t1: single<Token>;\n  state t2: single<Token>;\n  state t3: single<Token>;\n  bind t1 to a.*;\n  bind t2 to a.*;\n  bind t3 to a.*;\n  export fn g(t: Token);\n}\nnamespace b {\n  state other: single<a.Token>;\n  bind other to a.*;\n}\n"),
                    marks(&[("BIND_REQ5", "t2"), ("BIND_REQ5", "t3"), ("BIND_REQ5", "t3")]),
                );
            },
        );
    t.case(
            "同じ位置が、いくつあっても、前の `bind` と op の組ごとに、BIND_REQ5 は、一つ。BIND_REQ1 とは、別に出る",
            || {
                assert_eq!(
                    bind_marks("namespace a {\n  scalar Token extends string;\n  state t1: single<Token>;\n  state t2: single<Token>;\n  bind t1 to a.*;\n  bind t2 to a.*;\n  fn two(x: Token, y: Token);\n}\n"),
                    marks(&[("BIND_REQ1", "t1"), ("BIND_REQ1", "t2"), ("BIND_REQ5", "t2")]),
                );
            },
        );
    t.case(
            "位置を持たない `bind` は、診断にしない: `list` の state、代わりの state、相手の名前空間でない op、`*` の、下の名前空間の op、別の名前空間の、`export` のない op。`**` は、下の名前空間の op にも当たる。同じ名前の op は、先頭だけを見る",
            || {
                assert_eq!(
                    bind_marks("namespace a {\n  export scalar Token extends string;\n  state many: list<Token>;\n  state token: single<Token>;\n  bind many to a.*;\n  bind nope to a.*;\n  bind token to b.*;\n  bind token to c.**;\n  fn local(x: Token, y: Token);\n}\nnamespace b {\n  fn hidden(x: a.Token, y: a.Token);\n  export fn open(x: a.Token, y: a.Token);\n  export fn open(z: a.Token);\n}\nnamespace b.sub {\n  export fn far(x: a.Token, y: a.Token);\n}\nnamespace c.sub {\n  export fn deep(x: a.Token, y: a.Token);\n}\n"),
                    marks(&[("BIND_REQ1", "token"), ("BIND_REQ1", "token")]),
                );
            },
        );
    t.case(
            "診断の並びは、デコレータの宣言の診断の後ろで、`bind` を、書いた順、その中は、op を、書いた順",
            || {
                assert_eq!(
                    marked("namespace a {\n  scalar K1 extends string;\n  scalar K2 extends string;\n  state t1: single<K1>;\n  state t2: single<K2>;\n  bind t1 to a.*;\n  bind t2 to a.*;\n  fn p(x: K2, y: K2);\n  fn q(x: K1, y: K1);\n  fn r(x: K1, y: K1, z: K2, w: K2);\n  fn note();\n  decorator fn bodied() {\n    note();\n  }\n}\n"),
                    marks(&[("DEC_REQ24", "bodied"), ("BIND_REQ1", "t1"), ("BIND_REQ1", "t1"), ("BIND_REQ1", "t2"), ("BIND_REQ1", "t2")]),
                );
            },
        );
}

pub(super) fn analyzer_req96(t: &mut Suite) {
    const A: &str = "  model M { id: string; }\n  state rows: list<M>;\n  read fn byId(id: string): M? reads rows;\n  effect fn add(m: M): effects rows.post;\n  fn price(n: int): int;";
    let clause_marks = |decls: &str| {
        let content = format!("namespace a {{\n{A}\n{decls}\n}}\n");
        let found = marked(&content).into_iter();
        found
            .filter(|(code, _)| code == "WIRE_REQ19" || code == "STATE_REQ5")
            .collect::<Vec<_>>()
    };
    t.case(
            "本体を持つ op の `calls` の節は WIRE_REQ19。位置は、最初の `calls` の節の、最初の名前で、op ごとに、一つ。`calls` の節だけの op と、本体だけの op は、診断にしない",
            || {
                assert_eq!(
                    clause_marks("  fn total(n: int): int\n    calls price\n  {\n    return price(n);\n  }\n  fn save(m: M):\n    calls add, byId\n    calls rows.post\n  {\n    add(m);\n  }\n  fn only(n: int): int calls price;\n  fn wired(n: int): int {\n    return price(n);\n  }"),
                    marks(&[("WIRE_REQ19", "price"), ("WIRE_REQ19", "add")]),
                );
            },
        );
    t.case(
            "葉の op（本体も、`calls` の節も、`@extern` も持たない op）の `reads` と `effects` の節は STATE_REQ5。位置は、その節の、最初の名前で、節ごとに、一つ。一つの op の中は、節を書いた順。同じ名前の op の宣言も、どれも見る",
            || {
                assert_eq!(
                    clause_marks("  fn find(id: string): M? reads rows, byId;\n  fn upsert(m: M):\n    effects add, rows.post\n    reads byId\n    reads rows;\n  fn find(m: M): effects add;"),
                    marks(&[("STATE_REQ5", "rows"), ("STATE_REQ5", "add"), ("STATE_REQ5", "byId"), ("STATE_REQ5", "rows"), ("STATE_REQ5", "add")]),
                );
            },
        );
    t.case(
            "診断にしないもの: `calls` の節を持つ op、`@extern` の op、本体を持つ op の `reads` と `effects` の節。葉の op の `throws` の節。本体を持つ op は、`calls` の節があっても、STATE_REQ5 にしない",
            || {
                assert_eq!(
                    clause_marks("  exception X;\n  fn save(m: M): reads rows effects add calls add, byId;\n  @extern(\"legacy/orders.go:Save\")\n  fn legacy(m: M): reads rows effects add;\n  fn wired(m: M): reads rows effects add {\n    add(m);\n  }\n  fn leaf(): void throws X;\n  fn mixed(m: M): reads rows calls add {\n    add(m);\n  }"),
                    marks(&[("WIRE_REQ19", "add")]),
                );
            },
        );
    t.case(
            "診断の並びは、`bind` の診断（BIND_REQ1）の後ろ",
            || {
                let codes: Vec<String> = marked("namespace a {\n  scalar Token extends string;\n  state token: single<Token>;\n  fn late(): Token reads token;\n  bind token to a.*;\n  fn two(x: Token, y: Token);\n}\n")
                    .into_iter()
                    .map(|(code, _)| code)
                    .collect();
                assert_eq!(codes, ["BIND_REQ1", "STATE_REQ5"]);
            },
        );
}

pub(super) fn analyzer_req97(t: &mut Suite) {
    const A: &str = "  state s: list<string>;\n  state t: list<string>;\n  effect fn e(): effects s.post;\n  effect fn e2(): effects t.post;\n  exception E;\n  exception F;\n  decorator fn doing(...targets: any effect): effects targets;\n  fn fail(): throws E;\n  fn failF(): throws F;";
    // 名前空間 `a` に、宣言 `decls`（8 行目から）を書いたときの、REL_REQ3 の診断の、行と、列の幅。
    let found = |decls: &str| lined(&format!("namespace a {{\n{A}\n{decls}\n}}\n"), "REL_REQ3");
    t.case(
            "本体の文の状態が `kept` の組に `prevents`、`prevented` の組に `keeps` を書いた op は REL_REQ3。位置は、op の宣言の始まり（デコレータを付ければ、その行）で、長さは、ない",
            || {
                assert_eq!(
                    found("  fn kept(): throws E prevents effects {\n    e();\n    fail();\n  }\n  @doing(e2)\n  fn prevented(): throws E keeps effects {\n    fail();\n    e();\n  }"),
                    [(11, 0), (15, 0)]
                );
            },
        );
    t.case(
            "op ごとに、一つまで: 合わない組が、いくつあっても",
            || {
                assert_eq!(
                    found("  fn many(): throws E prevents effects throws F prevents effects {\n    e();\n    e2();\n    fail();\n    failF();\n  }"),
                    [(11, 0)]
                );
            },
        );
    t.case(
            "呼ぶ先が言った状態も、本体の文の状態: 呼ぶ先の `prevents` を、呼び元が `keeps` と書けば、REL_REQ3。同じ向きでも、呼び元が先に起こした効果があれば、REL_REQ3",
            || {
                assert_eq!(
                    found("  fn lower(): throws E prevents effects {\n    fail();\n    e();\n  }\n  fn turned(): throws E keeps effects {\n    lower();\n  }\n  fn widened(): throws E prevents effects {\n    e2();\n    lower();\n  }\n  fn same(): throws E prevents effects {\n    lower();\n    e2();\n  }"),
                    [(15, 0), (18, 0)]
                );
            },
        );
    t.case(
            "診断にしないもの: 合っている組、本体の文が投げない例外の節、本体の文が起こさない `effects` の節の効果、デコレータが運ぶ効果、`prevents` と `keeps` を両方書いた例外、節の状態が分かれる例外、関係を書かない節、本体を持たない op",
            || {
                assert_eq!(
                    found("  fn right(): throws E keeps effects {\n    e();\n    fail();\n  }\n  fn extra(): throws F prevents effects {\n    e();\n    fail();\n  }\n  fn written(): throws E prevents effects effects e2 {\n    fail();\n  }\n  @doing(e2)\n  fn carried(): throws E prevents effects {\n    fail();\n    e();\n  }\n  fn both(): throws E prevents effects keeps effects {\n    e();\n    fail();\n  }\n  fn twice(): throws E prevents effects throws E keeps effects {\n    e();\n    fail();\n  }\n  fn plain(): throws E {\n    e();\n    fail();\n  }\n  fn leaf(): void throws E prevents effects;\n  fn called(): void throws E prevents effects calls e, fail;"),
                    [] as [(i64, i64); 0]
                );
            },
        );
    t.case(
            "診断の並びは、op の節の診断（STATE_REQ5）の後ろ",
            || {
                let content = format!("namespace a {{\n{A}\n  fn bad(): throws E prevents effects {{\n    e();\n    fail();\n  }}\n  fn leaf(): void effects e;\n}}\n");
                let codes: Vec<String> = parse_with(&[(PATH, content.as_str())], &[])
                    .into_iter()
                    .map(|d| d.code)
                    .collect();
                assert_eq!(codes, ["STATE_REQ5", "REL_REQ3"]);
            },
        );
}

pub(super) fn analyzer_req98(t: &mut Suite) {
    const A: &str = "  model Detail { reason: string; }\n  exception E;\n  exception F;\n  exception WithValue(value: Detail);\n  union Both { E; F; }\n  state s: list<string>;\n  effect fn add(x: string): effects s.post;\n  decorator fn swallow(): catches E recovers;\n  decorator fn mark();\n  decorator fn reading(table: any state): reads table;\n  decorator fn writing(...targets: any effect): effects targets;";
    let never_marks = |decls: &str| {
        coded_marks(
            &format!("namespace a {{\n{A}\n{decls}\n}}\n"),
            "THROWS_REQ1",
        )
    };
    let texts = |wants: &[&str]| {
        marks(
            &wants
                .iter()
                .map(|text| ("THROWS_REQ1", *text))
                .collect::<Vec<_>>(),
        )
    };
    t.case(
            "本体を持つ、`never` を返す op は THROWS_REQ1。位置は、op の名前",
            || {
                assert_eq!(never_marks("  fn leaf(): never throws E;\n  fn body(): never throws E {\n    return leaf();\n  }"), texts(&["body"]));
            },
        );
    t.case(
            "`throws` の例外（ユニオンは、展開したもの。同じ名前は、一つ）が、ちょうど一つでなければ THROWS_REQ1。位置は、最初の `throws` の節の、最初の例外の名前。節がなければ、op の名前",
            || {
                assert_eq!(
                    never_marks("  fn none1(): never;\n  fn two(): never throws E, F;\n  fn viaUnion(): never throws Both;\n  fn twoClauses(): never\n    throws F\n    throws E;\n  fn same(): never throws E throws E;"),
                    texts(&["none1", "E", "Both", "F"])
                );
            },
        );
    t.case(
            "引数を持つ exception を投げれば THROWS_REQ1（位置は、同じ）。op が引数を持てば THROWS_REQ1（位置は、最初の引数の名前）",
            || {
                assert_eq!(
                    never_marks("  fn carries(): never throws WithValue;\n  fn params(x: string, y: int): never throws E;"),
                    texts(&["WithValue", "x"])
                );
            },
        );
    t.case(
            "`reads` か `effects` を、一つ以上運ぶ適用があれば THROWS_REQ1。運ぶ宣言が `catches` を持つ適用があれば THROWS_REQ1。位置は、どちらも、その最初の適用。何も運ばない適用（残りの引数に、何も渡さない）と、節を持たないデコレータは、診断にしない",
            || {
                assert_eq!(
                    never_marks("  decorator fn ignoring(): catches E ignores;\n  @mark\n  @swallow\n  @ignoring\n  fn caught(): never throws E;\n  @mark\n  @reading(s)\n  @writing(add)\n  fn carriesRead(): never throws E;\n  @writing(add)\n  fn carriesEffect(): never throws E;\n  @writing\n  @mark\n  fn carriesNothing(): never throws E;"),
                    texts(&["@swallow", "@reading(s)", "@writing(add)"])
                );
            },
        );
    t.case(
            "一つの op に、当たる行ごとに、一つ。並びは、本体、例外の数、例外の引数、op の引数、運ぶ適用、`catches` の適用の順。`never` を返さない op は、見ない",
            || {
                assert_eq!(
                    never_marks("  @swallow\n  @writing(add)\n  fn all(x: string): never throws WithValue, E {\n    return all(x);\n  }\n  @swallow\n  @writing(add)\n  fn other(x: string): string throws WithValue, E;"),
                    texts(&["all", "WithValue", "WithValue", "x", "@writing(add)", "@swallow"])
                );
            },
        );
    t.case(
            "診断の並びは、書いた関係の診断（REL_REQ3）の後ろ",
            || {
                let content = "namespace a {\n  state s: list<string>;\n  effect fn e(): effects s.post;\n  exception E;\n  fn fail(x: string): never throws E;\n  fn bad(): throws E prevents effects {\n    e();\n    fail(\"x\");\n  }\n}\n";
                let codes: Vec<String> = parse_with(&[(PATH, content)], &[])
                    .into_iter()
                    .map(|d| d.code)
                    .collect();
                assert_eq!(codes, ["REL_REQ3", "THROWS_REQ1"]);
            },
        );
}
