//! `Requirement.ANALYZER_REQ83` のケース。

use super::*;

pub(super) fn analyzer_req83(t: &mut Suite) {
    t.case(
            "型を一つ書いた引数に、リテラル: 当てはまらなければ TYPE_REQ4、scalar の引数は TYPE_REQ1、union の二つ以上のアームに当てはまれば TYPE_REQ19。省略できる引数は、省略できる型に当てはめる",
            || {
                assert_eq!(
                    marked("namespace a {\n  scalar Email extends string;\n  union Word { Any: string; Fixed: \"x\"; }\n  model M { id: string; }\n  decorator fn s(x: string);\n  decorator fn f(x: float);\n  decorator fn d(x: duration);\n  decorator fn e(x: Email);\n  decorator fn o(x: string?);\n  decorator fn w(x: Word);\n  decorator fn m(x: M);\n  @s(\"a\") @s(1) @f(1) @f(\"b\") @d(5s) @d(2) @e(\"c\") @o(\"e\") @o(3) @w(\"y\") @w(\"x\") @w(4) @m(\"g\")\n  fn t(): void;\n}\n"),
                    marks(&[("TYPE_REQ4", "1"), ("TYPE_REQ4", "\"b\""), ("TYPE_REQ4", "2"), ("TYPE_REQ1", "\"c\""), ("TYPE_REQ4", "3"), ("TYPE_REQ19", "\"x\""), ("TYPE_REQ4", "4"), ("TYPE_REQ4", "\"g\"")]),
                );
            },
        );
    t.case(
            "`[…]` の値: 並びの型に当てはまらなければ、`[` から `]` までが TYPE_REQ4。当てはまる並びは、中を確かめる（union のアームに入る並びも）",
            || {
                assert_eq!(
                    marked("namespace a {\n  union Word { Any: string; Fixed: \"x\"; }\n  decorator fn s(x: string);\n  decorator fn l(x: string[]);\n  decorator fn ws(x: Word[]);\n  union Mixed { Count: int; Items: Word[]; }\n  decorator fn mx(x: Mixed);\n  @l([\"a\"]) @l([]) @l(\"b\") @l([\"c\", 1]) @s([\"d\"]) @s([]) @ws([\"y\", \"x\"]) @mx([\"x\", \"z\"]) @mx(1)\n  fn t(): void;\n}\n"),
                    marks(&[("TYPE_REQ4", "\"b\""), ("TYPE_REQ4", "[\"c\", 1]"), ("TYPE_REQ4", "[\"d\"]"), ("TYPE_REQ4", "[]"), ("TYPE_REQ19", "\"x\""), ("TYPE_REQ19", "\"x\"")]),
                );
            },
        );
    t.case(
            "型を二つ以上書いた引数: 値が、どの型にも当てはまらなければ TYPE_REQ4。代わりを含む型があれば、診断にしない。省略できる引数は、どの型も、省略できる型にする",
            || {
                assert_eq!(
                    marked("namespace a {\n  decorator fn u(x: int | float);\n  decorator fn ul(x: int | string[]);\n  decorator fn uo(x: int | float?);\n  decorator fn bad(x: Nope | int);\n  @u(1) @u(1.5) @u(\"x\") @ul([\"a\"]) @ul([2]) @ul(3) @bad(\"z\") @uo(q) @uo(r)\n  fn t(q: int?, r: string): void;\n}\n"),
                    marks(&[(MISSING, "Nope"), ("TYPE_REQ4", "\"x\""), ("TYPE_REQ4", "[2]"), ("TYPE_REQ4", "r")]),
                );
            },
        );
    t.case(
            "`{…}` の値: model の引数は、項目を、その model に当てはめる（二度書いた項目は TYPE_REQ6、model にない項目は TYPE_REQ5、項目の値は、外れたときのコード）。必須の項目が欠けた、最も外のレコード（並びの要素は、要素ごと）は、型の診断の後ろに BIND_REQ4。model でない型と、`any` の引数は TYPE_REQ4",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; note: string?; }\n  model N { m: M; }\n  decorator fn m(x: M);\n  decorator fn n(x: N);\n  decorator fn ms(x: M[]);\n  decorator fn s(x: string);\n  decorator fn ae(x: any exception);\n  @m({ id: \"a\" }) @m({ id: \"b\", id: \"c\" }) @m({ id: 1 }) @m({ id: \"d\", zz: 2 }) @m({ note: \"e\", note: 3 }) @n({ m: { note: \"f\" } }) @ms([{ id: \"g\" }, {}]) @s({ id: \"h\" }) @ae({})\n  fn t(): void;\n}\n"),
                    marks(&[("TYPE_REQ6", "id"), ("TYPE_REQ4", "1"), ("TYPE_REQ5", "zz"), ("TYPE_REQ6", "note"), ("BIND_REQ4", "{ note: \"e\", note: 3 }"), ("BIND_REQ4", "{ m: { note: \"f\" } }"), ("BIND_REQ4", "{}"), ("TYPE_REQ4", "{ id: \"h\" }"), ("TYPE_REQ4", "{}")]),
                );
            },
        );
    t.case(
            "`{…}` の値: `unknown` の引数（省略できるものも）は、項目の名前だけを見る。中の `{…}` と `[…]` の中も、二度書いた項目は TYPE_REQ6。項目の値の名前は、何を指しても、診断にしない",
            || {
                assert_eq!(
                    marked("namespace a {\n  ambient baseUrl: string;\n  decorator fn u(x: unknown);\n  decorator fn uo(x: unknown?);\n  @u({ a: 1, b: baseUrl, c: { d: [true, baseUrl] } }) @u({ a: 1, a: 2 }) @uo({ c: { d: 1, d: 2 }, e: [{ f: 1, f: 2 }] }) @u({}) @u(\"x\")\n  fn t(): void;\n}\n"),
                    marks(&[("TYPE_REQ6", "a"), ("TYPE_REQ6", "d"), ("TYPE_REQ6", "f")]),
                );
            },
        );
    t.case(
            "`|` でつないだ値: 型の引数は TYPE_REQ4（位置は、最初の項から、最後の項まで）。名前だけの union を指す型があれば、受ける。並びの中では、型を持たない値",
            || {
                assert_eq!(
                    marked("namespace a {\n  exception E;\n  exception F;\n  union Errors { E; F; }\n  union Word { Any: string; Fixed: \"x\"; }\n  decorator fn s(x: string);\n  decorator fn w(x: Word);\n  decorator fn er(x: Errors);\n  decorator fn ser(x: string | Errors);\n  decorator fn oer(x: Errors?);\n  decorator fn l(x: string[]);\n  @s(E | F) @w(E | F | E) @er(E | F) @ser(F | E) @oer(E | F) @er(\"x\") @l([E | F])\n  fn t(): void;\n}\n"),
                    marks(&[("TYPE_REQ4", "E | F"), ("TYPE_REQ4", "E | F | E"), ("TYPE_REQ4", "\"x\"")]),
                );
            },
        );
    t.case(
            "`any` の引数: リテラルと `[…]` は TYPE_REQ4。`|` でつないだ値は、`exception` と `effect` のほかが TYPE_REQ4。名前は、診断にしない。残りの引数は、値ごとに受ける",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  exception E;\n  exception F;\n  state rows: M[];\n  effect fn add(): effects rows.post;\n  decorator fn ae(x: any exception);\n  decorator fn aef(x: any effect);\n  decorator fn ast(x: any state);\n  decorator fn am(x: any model);\n  decorator fn ra(...more: any exception);\n  @ae(\"x\") @ae([\"y\"]) @ae(5s) @ae(true) @ae(E | F) @ae(E) @ae(nope) @aef(add | add) @ast(rows | rows) @am(M | M) @ra(E, \"z\", [E], E | F)\n  fn t(): void;\n}\n"),
                    marks(&[("TYPE_REQ4", "\"x\""), ("TYPE_REQ4", "[\"y\"]"), ("TYPE_REQ4", "5s"), ("TYPE_REQ4", "true"), ("TYPE_REQ4", "rows | rows"), ("TYPE_REQ4", "M | M"), ("TYPE_REQ4", "\"z\""), ("TYPE_REQ4", "[E]")]),
                );
            },
        );
    t.case(
            "値に書いた、宣言の引数の名前は、その引数の型を持つ値: 引数に付けた適用でも。ほかの名前と、型が代わりを含む引数の名前は、型を持たない値",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  scalar Email extends string;\n  classify K of M { A; B; }\n  exception E;\n  decorator fn s(x: string);\n  decorator fn e(x: Email);\n  decorator fn o(x: string?);\n  decorator fn l(x: string[]);\n  decorator p(x: string) for param;\n  decorator tm(x: string) for model;\n  @s(p) @s(q) @e(q) @o(r) @s(r) @s(E) @s(nope) @s(K.A) @s(z) @l([q, p])\n  fn t(p: int, q: string, r: string?, z: Nope, @p(p) @p(q) last: string): void;\n  @tm(p) model M2 { }\n}\n"),
                    marks(&[(MISSING, "Nope"), ("TYPE_REQ4", "p"), ("TYPE_REQ1", "q"), ("TYPE_REQ4", "r"), ("TYPE_REQ4", "[q, p]"), ("TYPE_REQ4", "p")]),
                );
            },
        );
    t.case(
            "値を受ける宣言の引数: 名前を書いた引数は、同じ名前の引数。位置の引数は、同じ位置の引数か、残りの引数。受ける引数のない値（宣言にない名前、残りの引数の名前、多い位置の引数）の型は、見ない",
            || {
                assert_eq!(
                    marked("namespace a {\n  decorator fn two(x: string, y: int);\n  decorator fn r(x: string, ...more: int);\n  @two(y: \"a\", x: 1) @two(zz: 2, x: \"ok\") @two(\"b\", 3, 4) @r(\"c\", 5, \"d\", [6]) @r(more: \"s\", x: 8) @two(9)\n  fn t(): void;\n}\n"),
                    marks(&[("DEC_REQ11", "zz"), ("DEC_REQ11", "two"), ("DEC_REQ11", "4"), ("DEC_REQ11", "more"), ("DEC_REQ11", "two"), ("TYPE_REQ4", "\"a\""), ("TYPE_REQ4", "1"), ("TYPE_REQ4", "\"d\""), ("TYPE_REQ4", "[6]"), ("TYPE_REQ4", "8"), ("TYPE_REQ4", "9")]),
                );
            },
        );
    t.case(
            "適用を書ける、どの要素の前の適用も、見る: 宣言、フィールド、`override`、アームに、その場で書いた model のフィールド、ケース、引数。説明のコメントのタグは、見ない。並びは、宣言を書いた順で、宣言の中は、書いた順",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  decorator t(x: int) for model, field, case, classify, scalar, union, state, exception, effect, read, decorator;\n  decorator p(x: string) for param;\n  @t(\"c\") classify C2 of M { @t(\"d\") A; B; }\n  @t(\"u\") union U2 { X: { @t(\"in\") f: string; }; Y: M; }\n  @t(\"sc\") scalar S2 extends string;\n  @t(\"st\") state st2: M[];\n  @t(\"ex\") exception X2(@p(1) a: string);\n  @t(\"ef\") effect fn ef2(@p(2) a: string): effects st2.post;\n  @t(\"rd\") read fn rd2(@p(3) a: string): M[] reads st2;\n  @t(\"de\") decorator fn d2();\n  @t(\"m\") model D2 extends M { @t(\"fl\") extra: string; @t(\"ov\") override id: string; }\n  /** @a.t 文章 */\n  model Tagged { }\n}\n"),
                    marks(&[("TYPE_REQ4", "\"c\""), ("TYPE_REQ4", "\"d\""), ("TYPE_REQ4", "\"u\""), ("TYPE_REQ4", "\"in\""), ("TYPE_REQ4", "\"sc\""), ("TYPE_REQ4", "\"st\""), ("TYPE_REQ4", "\"ex\""), ("TYPE_REQ4", "1"), ("TYPE_REQ4", "\"ef\""), ("TYPE_REQ4", "2"), ("TYPE_REQ4", "\"rd\""), ("TYPE_REQ4", "3"), ("TYPE_REQ4", "\"de\""), ("TYPE_REQ4", "\"m\""), ("TYPE_REQ4", "\"fl\""), ("TYPE_REQ4", "\"ov\""), ("DEC_REQ25", "a.t")]),
                );
            },
        );
    t.case(
            "名前付きデコレータ: 宣言の `=` の後ろの適用の引数は、元の、先頭の宣言の引数に当てる。元が、名前付きデコレータなら、受ける宣言の引数がないので、型は、見ない。名前付きデコレータを指す適用に書いた引数の型も、見ない（同じ名前の `decorator fn` が後ろにあっても）",
            || {
                assert_eq!(
                    marked("namespace a {\n  decorator fn s(x: string);\n  decorator a1 = s(1);\n  decorator a2 = a1(2);\n  decorator a3 = s(\"ok\");\n  decorator a4 = nope(4);\n  decorator a5 = s(\"ok\");\n  decorator fn a5(x: int);\n  @a1(3) @a3 @a2 @a5(\"n\")\n  fn t(): void;\n}\n"),
                    marks(&[("RES_REQ6", "a5"), (MISSING, "nope"), ("DEC_REQ12", "a1"), ("DEC_REQ11", "3"), ("DEC_REQ11", "\"n\""), ("TYPE_REQ4", "1")]),
                );
            },
        );
    t.case(
            "ケースの絞りの違う、同じ名前の宣言（RES_REQ6）は、ケースの classify に当たる宣言の引数に当てる",
            || {
                assert_eq!(
                    marked("namespace a {\n  classify K of int { @c(\"x\") @c(1) Low; High; }\n  classify L of int { @c(\"y\") @c(2) Small; Large; }\n  decorator c(n: int) for case of K;\n  decorator c(s: string) for case of L;\n}\n"),
                    marks(&[("RES_REQ6", "c"), ("TYPE_REQ4", "\"x\""), ("TYPE_REQ4", "2")]),
                );
            },
        );
    t.case(
            "付け先ごとに重ねた宣言は、付けた要素の種類に当たる宣言の引数に当てる。指す宣言のない適用と、付け先の種類に当たらない適用は、見ない。修飾した名前の適用も、見る",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  state rows: M[];\n  decorator fn s(x: string);\n  decorator t(x: int) for model;\n  decorator t(x: string) for read;\n  @t(\"x\") @t(1) model T1 { id: string; }\n  @t(2) @t(\"y\") read fn rd(): M[] reads rows;\n  @nope(3) @a.s(4) fn f(): void;\n  @s(5) model T2 { }\n}\n"),
                    marks(&[(MISSING, "nope"), ("DEC_REQ1", "s"), ("TYPE_REQ4", "\"x\""), ("TYPE_REQ4", "2"), ("TYPE_REQ4", "4")]),
                );
            },
        );
    t.case(
            "診断は、配線の本体の診断の後ろ",
            || {
                assert_eq!(
                    marked("namespace a {\n  decorator fn s(x: string);\n  fn take(n: int): void;\n  @s(7) fn f(): void {\n    take(\"b\");\n  }\n}\n"),
                    marks(&[("TYPE_REQ4", "\"b\""), ("TYPE_REQ4", "7")]),
                );
            },
        );
    t.case("語彙のファイルの適用も、見る", || {
        assert_with(
            &[],
            &[(HTTP, "decorator fn vs(x: string);\n@vs(1) fn vf(): void;\n")],
            &[in_file(spans("TYPE_REQ4", 2, 5, 1), HTTP)],
        );
    });
}
