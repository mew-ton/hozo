//! `Requirement.ANALYZER_REQ64` のケース。

mod part1;
mod part2;

use super::*;

const DECLS: &str = "model M { id: string; n: int?; }\n  state rows: list<M>;\n  state cur: nullable<M>;\n  ambient now: string;\n  union Status { NotFound: 404; Big: M; }\n  exception E(code: int, why: string);\n  exception F;\n  exception G;\n  classify C of M { A; B; D; }\n  classify X of any exception { Mine: any exception as E | F; Other: any exception as G; Rest: any exception as else; }\n  read fn byId(id: string): M? reads rows;\n  effect fn add(m: M): effects rows.post;\n  fn fail(): never throws E;\n  fn g(m: M, k: int): M;\n";

/// 名前空間 `a` の op `o(m: M, xs: M[]): M` の本体に、`body` を書いた仕様。
fn spec(body: &str) -> String {
    format!("namespace a {{\n  {DECLS}  fn o(m: M, xs: M[]): M {{\n{body}\n  }}\n}}\n")
}

/// `spec(body)` の op `a.o` の本体を、短い書き方にしたもの。
fn wired(body: &str) -> Vec<String> {
    said(&body_of(&ir(&spec(body)), "a.o"))
}

pub(super) fn analyzer_req64(t: &mut Suite) {
    part1::cases(t);
    part2::cases(t);
}
