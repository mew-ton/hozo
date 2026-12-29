//! `Requirement.ANALYZER_REQ85` のケース。

use super::*;

pub(super) fn analyzer_req85(t: &mut Suite) {
    t.case(
            "`catch` の名前だけの値は、どの値の位置でも、当たる（値を省いたレコードの項目も）。位置は、その名前。`match` の対象、`throw` の名前、呼び出しの名前は、当たらない",
            || {
                assert_eq!(
                    marked("namespace a {\n  model Body { status: int; note: string; }\n  model Other { status: string; }\n  model Deep { body: Body; }\n  exception Missing(status: int);\n  exception Gone: Body { return { status: 410, note: \"gone\" }; }\n  exception Shaped(code: int): Body { return { status: code, note: \"n\" }; }\n  exception Wrong: Other { return { status: \"x\" }; }\n  exception Nested(body: Body);\n  exception Plain;\n  classify Lost of any exception { Found: any exception as Missing | Gone; Rest: any exception as else; }\n  classify Mixed of any exception { Found: any exception as Missing | Wrong; Rest: any exception as else; }\n  classify Bare of any exception { Found: any exception as Plain | Gone; Rest: any exception as else; }\n  classify Form of any exception { Found: any exception as Shaped; Deep: any exception as Nested; Rest: any exception as else; }\n  classify Kind of Body { A; B; }\n  fn send(): throws Missing, Gone, Shaped, Wrong, Nested, Plain;\n  fn use(code: int);\n  fn note(text: string);\n  fn two(text: string, code: int);\n  fn f(maybe: int?): int {\n    try {\n      send();\n    } catch (e) {\n      use(e);\n      val x = e;\n      val xs: int[] = [1, e];\n      val b: Body = { status: e, note: \"n\" };\n      for (val each of e) {\n        note(\"n\");\n      }\n      use(e ?? 1);\n      use(maybe ?? e);\n      val w: Held = { e };\n      e(1);\n      e.status(1);\n      match (e by Lost) {\n        Found => note(\"f\");\n        Rest => throw e;\n      };\n    }\n    return 1;\n  }\n  model Held { e: int; }\n}\n"),
                    marks(&[("WIRE_REQ16", "e"), ("WIRE_REQ16", "e"), ("WIRE_REQ16", "e"), ("WIRE_REQ16", "e"), ("WIRE_REQ16", "e"), ("WIRE_REQ16", "e"), ("WIRE_REQ16", "e"), ("WIRE_REQ16", "e")]),
                );
            },
        );
    t.case(
            "`throw` に引数を書いた、受けた例外は、当たる。位置は、`throw` の名前。引数の中の診断は、その後ろ",
            || {
                assert_eq!(
                    marked("namespace a {\n  model Body { status: int; note: string; }\n  model Other { status: string; }\n  model Deep { body: Body; }\n  exception Missing(status: int);\n  exception Gone: Body { return { status: 410, note: \"gone\" }; }\n  exception Shaped(code: int): Body { return { status: code, note: \"n\" }; }\n  exception Wrong: Other { return { status: \"x\" }; }\n  exception Nested(body: Body);\n  exception Plain;\n  classify Lost of any exception { Found: any exception as Missing | Gone; Rest: any exception as else; }\n  classify Mixed of any exception { Found: any exception as Missing | Wrong; Rest: any exception as else; }\n  classify Bare of any exception { Found: any exception as Plain | Gone; Rest: any exception as else; }\n  classify Form of any exception { Found: any exception as Shaped; Deep: any exception as Nested; Rest: any exception as else; }\n  classify Kind of Body { A; B; }\n  fn send(): throws Missing, Gone, Shaped, Wrong, Nested, Plain;\n  fn use(code: int);\n  fn note(text: string);\n  fn two(text: string, code: int);\n  fn f() {\n    try {\n      send();\n    } catch (e) {\n      throw e(1, nope);\n    }\n    try {\n      send();\n    } catch (e) {\n      throw e;\n    }\n  }\n}\n"),
                    marks(&[("WIRE_REQ16", "e"), ("RES_REQ1", "nope")]),
                );
            },
        );
    t.case(
            "受けた例外の値: `by` のない `catch`、残りのケースのアーム、形に持たない例外、型の等しくない例外は、当たる。位置は、名前の全体",
            || {
                assert_eq!(
                    marked("namespace a {\n  model Body { status: int; note: string; }\n  model Other { status: string; }\n  model Deep { body: Body; }\n  exception Missing(status: int);\n  exception Gone: Body { return { status: 410, note: \"gone\" }; }\n  exception Shaped(code: int): Body { return { status: code, note: \"n\" }; }\n  exception Wrong: Other { return { status: \"x\" }; }\n  exception Nested(body: Body);\n  exception Plain;\n  classify Lost of any exception { Found: any exception as Missing | Gone; Rest: any exception as else; }\n  classify Mixed of any exception { Found: any exception as Missing | Wrong; Rest: any exception as else; }\n  classify Bare of any exception { Found: any exception as Plain | Gone; Rest: any exception as else; }\n  classify Form of any exception { Found: any exception as Shaped; Deep: any exception as Nested; Rest: any exception as else; }\n  classify Kind of Body { A; B; }\n  fn send(): throws Missing, Gone, Shaped, Wrong, Nested, Plain;\n  fn use(code: int);\n  fn note(text: string);\n  fn two(text: string, code: int);\n  fn f() {\n    try {\n      send();\n    } catch (e) {\n      use(e.status);\n      throw e;\n    }\n    try {\n      send();\n    } catch (e by Lost) {\n      Found => { use(e.status); note(e.note); };\n      Rest => use(e.status);\n    }\n    try {\n      send();\n    } catch (e by Mixed) {\n      Found => use(e.status);\n      Rest => throw e;\n    }\n    try {\n      send();\n    } catch (e by Bare) {\n      Found => use(e.status);\n      Rest => throw e;\n    }\n  }\n}\n"),
                    marks(&[("WIRE_REQ16", "e.status"), ("WIRE_REQ16", "e.note"), ("WIRE_REQ16", "e.status"), ("WIRE_REQ16", "e.status"), ("WIRE_REQ16", "e.status")]),
                );
            },
        );
    t.case(
            "例外の形は、形を書いた例外では、その model のフィールド。受ける例外は、最も内側のアームが決める。先の要素が辿れないだけなら、当たらない",
            || {
                assert_eq!(
                    marked("namespace a {\n  model Body { status: int; note: string; }\n  model Other { status: string; }\n  model Deep { body: Body; }\n  exception Missing(status: int);\n  exception Gone: Body { return { status: 410, note: \"gone\" }; }\n  exception Shaped(code: int): Body { return { status: code, note: \"n\" }; }\n  exception Wrong: Other { return { status: \"x\" }; }\n  exception Nested(body: Body);\n  exception Plain;\n  classify Lost of any exception { Found: any exception as Missing | Gone; Rest: any exception as else; }\n  classify Mixed of any exception { Found: any exception as Missing | Wrong; Rest: any exception as else; }\n  classify Bare of any exception { Found: any exception as Plain | Gone; Rest: any exception as else; }\n  classify Form of any exception { Found: any exception as Shaped; Deep: any exception as Nested; Rest: any exception as else; }\n  classify Kind of Body { A; B; }\n  fn send(): throws Missing, Gone, Shaped, Wrong, Nested, Plain;\n  fn use(code: int);\n  fn note(text: string);\n  fn two(text: string, code: int);\n  fn f() {\n    try {\n      send();\n    } catch (e by Form) {\n      Found => { use(e.status); use(e.code); };\n      Deep => { use(e.body.status); use(e.body.zz); use(e.zz.status); };\n      Rest => {\n        match (e by Form) {\n          Found => use(e.status);\n          Deep, Rest => use(e.status);\n        };\n      };\n    }\n  }\n}\n"),
                    marks(&[("WIRE_REQ16", "e.code"), ("RES_REQ3", "zz"), ("WIRE_REQ16", "e.zz.status"), ("WIRE_REQ16", "e.status")]),
                );
            },
        );
    t.case(
            "見つからない分類、分類にないケースのアーム、代わりの例外か、形が model を指さない例外を受けるアームの中は、当たらない。例外の分類でない分類のアームの中は、当たる",
            || {
                assert_eq!(
                    marked("namespace a {\n  model Body { status: int; note: string; }\n  model Other { status: string; }\n  model Deep { body: Body; }\n  exception Missing(status: int);\n  exception Gone: Body { return { status: 410, note: \"gone\" }; }\n  exception Shaped(code: int): Body { return { status: code, note: \"n\" }; }\n  exception Wrong: Other { return { status: \"x\" }; }\n  exception Nested(body: Body);\n  exception Plain;\n  classify Lost of any exception { Found: any exception as Missing | Gone; Rest: any exception as else; }\n  classify Mixed of any exception { Found: any exception as Missing | Wrong; Rest: any exception as else; }\n  classify Bare of any exception { Found: any exception as Plain | Gone; Rest: any exception as else; }\n  classify Form of any exception { Found: any exception as Shaped; Deep: any exception as Nested; Rest: any exception as else; }\n  classify Kind of Body { A; B; }\n  fn send(): throws Missing, Gone, Shaped, Wrong, Nested, Plain;\n  fn use(code: int);\n  fn note(text: string);\n  fn two(text: string, code: int);\n  exception Odd: Nobody { return { status: 1 }; }\n  classify Loose of any exception { Found: any exception as Missing | Nope; Odd: any exception as Shaped | Odd; Rest: any exception as else; }\n  fn f() {\n    try {\n      send();\n    } catch (e) {\n      match (e by Nowhere) {\n        Found => use(e.status);\n        Rest => throw e;\n      };\n      match (e by Lost) {\n        Found => use(e.status);\n        Zzz => use(e.status);\n        Rest => throw e;\n      };\n      match (e by Loose) {\n        Found => use(e.status);\n        Odd => use(e.status);\n        Rest => throw e;\n      };\n      match (e by Kind) {\n        A => use(e.status);\n        B => throw e;\n      };\n    }\n  }\n}\n"),
                    marks(&[("RES_REQ1", "Nobody"), ("RES_REQ1", "Nope"), ("RES_REQ1", "Nowhere"), ("MATCH_REQ2", "Lost"), ("MATCH_REQ7", "Kind"), ("WIRE_REQ16", "e.status")]),
                );
            },
        );
    t.case(
            "診断の並びは、型の診断と合わせて、書いた順",
            || {
                assert_eq!(
                    marked("namespace a {\n  model Body { status: int; note: string; }\n  model Other { status: string; }\n  model Deep { body: Body; }\n  exception Missing(status: int);\n  exception Gone: Body { return { status: 410, note: \"gone\" }; }\n  exception Shaped(code: int): Body { return { status: code, note: \"n\" }; }\n  exception Wrong: Other { return { status: \"x\" }; }\n  exception Nested(body: Body);\n  exception Plain;\n  classify Lost of any exception { Found: any exception as Missing | Gone; Rest: any exception as else; }\n  classify Mixed of any exception { Found: any exception as Missing | Wrong; Rest: any exception as else; }\n  classify Bare of any exception { Found: any exception as Plain | Gone; Rest: any exception as else; }\n  classify Form of any exception { Found: any exception as Shaped; Deep: any exception as Nested; Rest: any exception as else; }\n  classify Kind of Body { A; B; }\n  fn send(): throws Missing, Gone, Shaped, Wrong, Nested, Plain;\n  fn use(code: int);\n  fn note(text: string);\n  fn two(text: string, code: int);\n  fn f() {\n    try {\n      send();\n    } catch (e by Lost) {\n      Found => two(e.status, e.note);\n      Rest => two(e.note, 1);\n    }\n  }\n}\n"),
                    marks(&[("TYPE_REQ4", "e.status"), ("WIRE_REQ16", "e.note"), ("WIRE_REQ16", "e.note")]),
                );
            },
        );
    t.case(
            "入れ子の `catch`: 名前の指す `catch` は、いちばん内側のもの。ほかの名前の `catch` と、値の `match` のアームは、受ける例外を変えない",
            || {
                assert_eq!(
                    marked("namespace a {\n  model Body { status: int; note: string; }\n  model Other { status: string; }\n  model Deep { body: Body; }\n  exception Missing(status: int);\n  exception Gone: Body { return { status: 410, note: \"gone\" }; }\n  exception Shaped(code: int): Body { return { status: code, note: \"n\" }; }\n  exception Wrong: Other { return { status: \"x\" }; }\n  exception Nested(body: Body);\n  exception Plain;\n  classify Lost of any exception { Found: any exception as Missing | Gone; Rest: any exception as else; }\n  classify Mixed of any exception { Found: any exception as Missing | Wrong; Rest: any exception as else; }\n  classify Bare of any exception { Found: any exception as Plain | Gone; Rest: any exception as else; }\n  classify Form of any exception { Found: any exception as Shaped; Deep: any exception as Nested; Rest: any exception as else; }\n  classify Kind of Body { A; B; }\n  fn send(): throws Missing, Gone, Shaped, Wrong, Nested, Plain;\n  fn use(code: int);\n  fn note(text: string);\n  fn two(text: string, code: int);\n  fn f(b: Body) {\n    try {\n      send();\n    } catch (e by Lost) {\n      Found => {\n        try {\n          send();\n        } catch (e) {\n          use(e.status);\n        }\n        try {\n          send();\n        } catch (g) {\n          use(e.status);\n          use(g.status);\n        }\n        match (b by Kind) {\n          A => use(e.status);\n          B => note(e.zz);\n        };\n      };\n      Rest => throw e;\n    }\n    try {\n      send();\n    } catch (e) {\n      match (b by Kind) {\n        A => use(e.status);\n        B => send();\n      };\n    }\n  }\n}\n"),
                    marks(&[("WIRE_REQ16", "e.status"), ("WIRE_REQ16", "g.status"), ("WIRE_REQ16", "e.zz"), ("WIRE_REQ16", "e.status")]),
                );
            },
        );
    t.case(
            "`else` のアーム: 受けるケースに、残りのケースがあれば、当たる。見つからない分類では、当たらない",
            || {
                assert_eq!(
                    marked("namespace a {\n  model Body { status: int; note: string; }\n  model Other { status: string; }\n  model Deep { body: Body; }\n  exception Missing(status: int);\n  exception Gone: Body { return { status: 410, note: \"gone\" }; }\n  exception Shaped(code: int): Body { return { status: code, note: \"n\" }; }\n  exception Wrong: Other { return { status: \"x\" }; }\n  exception Nested(body: Body);\n  exception Plain;\n  classify Lost of any exception { Found: any exception as Missing | Gone; Rest: any exception as else; }\n  classify Mixed of any exception { Found: any exception as Missing | Wrong; Rest: any exception as else; }\n  classify Bare of any exception { Found: any exception as Plain | Gone; Rest: any exception as else; }\n  classify Form of any exception { Found: any exception as Shaped; Deep: any exception as Nested; Rest: any exception as else; }\n  classify Kind of Body { A; B; }\n  fn send(): throws Missing, Gone, Shaped, Wrong, Nested, Plain;\n  fn use(code: int);\n  fn note(text: string);\n  fn two(text: string, code: int);\n  fn f() {\n    try {\n      send();\n    } catch (e) {\n      match (e by Lost) {\n        Found => use(e.status);\n        else => use(e.status);\n      };\n      match (e by Nowhere) {\n        Found => use(e.status);\n        else => use(e.status);\n      };\n    }\n  }\n}\n"),
                    marks(&[("WIRE_REQ16", "e.status"), ("RES_REQ1", "Nowhere")]),
                );
            },
        );
    t.case("語彙のファイルの本体も、見る", || {
            assert_with(
                &[],
                &[(
                    HTTP,
                    "namespace http {\n  exception Down;\n  fn send(): throws Down;\n  fn use(code: int);\n  fn f() {\n    try {\n      send();\n    } catch (e) {\n      use(e);\n      use(e.code);\n      throw e(1);\n    }\n  }\n}\n",
                )],
                &[in_file(spans("WIRE_REQ16", 9, 11, 1), HTTP), in_file(spans("WIRE_REQ16", 10, 11, 6), HTTP), in_file(spans("WIRE_REQ16", 11, 13, 1), HTTP)],
            );
        });
}
