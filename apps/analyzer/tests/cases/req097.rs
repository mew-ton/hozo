//! `Requirement.ANALYZER_REQ97` のケース。

use super::*;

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
