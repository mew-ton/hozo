//! `Requirement.ANALYZER_REQ96` のケース。

use super::*;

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
