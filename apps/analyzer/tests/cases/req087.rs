//! `Requirement.ANALYZER_REQ87` のケース。

use super::*;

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
