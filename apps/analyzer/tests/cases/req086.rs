//! `Requirement.ANALYZER_REQ86` のケース。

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
            "`@entry` の印のない `decorator fn` は、read、効果、包んだ関数のどれでもない相手の呼び出しに当たる。名前の指すものが決まらない相手にも",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  state rows: list<M>;\n  decorator fn audited();\n  @entry decorator fn opened();\n  decorator traced for call;\n  read fn all(): M[] reads rows;\n  effect fn add(m: M): effects rows.post;\n  fn leaf(m: M): void;\n  fn ping(): void;\n  fn f(m: M): void {\n    @audited @traced leaf(m);\n    @audited add(m);\n    @audited rows.post(m);\n    val x = @audited all();\n    @opened leaf(m);\n    @audited nope();\n  }\n  decorator fn wrap(next: fn) { @audited next(); @audited ping(); }\n}\n"),
                    marks(&[("RES_REQ1", "nope"), ("DEC_REQ1", "audited"), ("DEC_REQ1", "audited"), ("DEC_REQ1", "audited"), ("DEC_REQ1", "opened"), ("DEC_REQ1", "audited")]),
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
