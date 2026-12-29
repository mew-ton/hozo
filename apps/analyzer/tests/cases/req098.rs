//! `Requirement.ANALYZER_REQ98` のケース。

use super::*;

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
