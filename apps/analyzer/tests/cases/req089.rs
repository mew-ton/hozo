//! `Requirement.ANALYZER_REQ89` のケース。

use super::*;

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
