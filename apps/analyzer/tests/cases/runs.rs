//! ケースの並びを走らせる補助と、生成規則のとおりに書いたファイル。

use super::*;

/// 本体が `inner` の op `f` の、一行のソース。
pub(super) fn op_source(inner: &str) -> String {
    format!("fn f() {{ {inner} }}\n")
}

/// `cases`（ケースの名前、op `f` の本体の中身、期待する本体の木）を、ケースにして走らせる。
pub(super) fn body_cases(t: &mut Suite, cases: &[(&str, &str, &str)]) {
    for (name, inner, want) in cases {
        t.case(name, || {
            assert_trees(&op_source(inner), &[&format!("Op: f() {want}")]);
        });
    }
}

/// 一行の `source` の中の、`nth` 番目（0 から）の `needle` を指す、コード `code` の診断。
pub(super) fn at_nth(code: &'static str, source: &str, needle: &str, nth: usize) -> Want {
    let (offset, _) = source
        .match_indices(needle)
        .nth(nth)
        .unwrap_or_else(|| panic!("{source:?} has no {needle:?} #{nth}"));
    let col = source[..offset].chars().count() + 1;
    spans(
        code,
        1,
        i64::try_from(col).unwrap(),
        i64::try_from(needle.chars().count()).unwrap(),
    )
}

/// 診断のケース一つ: ケースの名前、op `f` の本体の中身、SYN_REQ3 の診断が指す字句、RES_REQ1 の診断が指す名前。字句と
/// 名前は、それが、ソースの中で何番目か（0 から）を添える。
pub(super) type FaultCase<'a> = (
    &'a str,
    &'a str,
    &'a [(&'a str, usize)],
    &'a [(&'a str, usize)],
);

/// `cases` を、ケースにして走らせる。期待する診断は、二つの並びを合わせて、位置、コードの順。
pub(super) fn fault_cases(t: &mut Suite, cases: &[FaultCase]) {
    for (name, inner, faults, missing) in cases {
        t.case(name, || {
            let source = op_source(inner);
            let mut wants: Vec<Want> = faults
                .iter()
                .map(|(needle, nth)| at_nth(SYN, &source, needle, *nth))
                .chain(
                    missing
                        .iter()
                        .map(|(needle, nth)| at_nth(MISSING, &source, needle, *nth)),
                )
                .collect();
            wants.sort_by_key(|want| match want.at {
                At::Span(_, col, _) => (col, want.code),
                _ => unreachable!("at_nth は、At::Span を返す"),
            });
            assert_diagnostics(&source, &wants);
        });
    }
}

/// どの種類の宣言も、`plugins/language/spec/grammar.hozo` の生成規則のとおりに書いたファイル。
pub(super) const WELL_FORMED: &str = r#"/** 注文の名前空間 */
namespace shop.orders {
  /** 注文 */
  @db.table("orders")
  export model Order extends Base {
    /** 番号 */
    id: string;
    @db.key override created;
    override hash: never;
    note: string?;
    tags: list<string>[];
    state: "open";
  }
  model Attrs { [name: string]: string[]; }
  export scalar Email extends string;
  union Result {
    /** 用意できた */
    Ready: { count: int; };
    Failed: Broken;
    shop.Offline;
  }
  state orders: list<Order>;
  ambient label: string;
  export ambient scalar Element;
  ambient scalar Anchor extends Element;
  export exception Broken(reason: string);
  exception Gone;
  read fn all(): Order[] reads orders;
  effect fn add(order: Order): effects orders.post;
  classify Size of Order { Small; Large; }
  @repeatable export decorator mark(name: string) for model, state;
  fn find(id: string): Order?;
  fn ping();
  export fn place(order: Order): Order throws Broken, Gone reads all effects add {
    val size = find(order.id);
    match (order by Size) {
      Small => add(order);
      else => throw Gone;
    };
    return order;
  }
  namespace inner {
    fn leaf();
  }
  bind orders to store.*;
}
fn global();
"#;

/// 名前 `name` の宣言の `uses`: 使う宣言の FQN、名前空間、プロジェクト。
pub(super) fn uses_of(program: &Program, name: &str) -> Vec<(String, String, Option<i64>)> {
    let decls = program.namespaces.iter().flat_map(|space| &space.decls);
    let uses = decls
        .filter_map(|decl| match decl {
            Decl::Model(d) => Some((&d.name, &d.uses)),
            Decl::Scalar(d) => Some((&d.name, &d.uses)),
            Decl::Union(d) => Some((&d.name, &d.uses)),
            Decl::State(d) => Some((&d.name, &d.uses)),
            Decl::Exception(d) => Some((&d.name, &d.uses)),
            Decl::Effect(d) => Some((&d.name, &d.uses)),
            Decl::Read(d) => Some((&d.name, &d.uses)),
            Decl::Classify(d) => Some((&d.name, &d.uses)),
            Decl::Op(d) => Some((&d.name, &d.uses)),
            Decl::Decorator(_) | Decl::Ambient(_) => None,
        })
        .find(|(found, _)| *found == name)
        .unwrap_or_else(|| panic!("no declaration {name}"))
        .1;
    uses.iter()
        .map(|used| (used.decl.clone(), used.namespace.clone(), used.project))
        .collect()
}

/// 読む側の宣言の `uses` の期待: 使う宣言の FQN と、名前空間。
pub(super) fn used(pairs: &[(&str, &str)]) -> Vec<(String, String, Option<i64>)> {
    pairs
        .iter()
        .map(|(decl, namespace)| (decl.to_string(), namespace.to_string(), None))
        .collect()
}
