//! `Requirement.ANALYZER_REQ80` のケース。

use super::*;

pub(super) fn analyzer_req80(t: &mut Suite) {
    t.case(
            "`as` を書かなければ、`row` を持たない。`as else` は、`classify` と `to` を持たない。`as C.K` の `to` は、最後の要素。`classify` は、`C` が、行の分類（対象が、`element` か、その省略できる型の classify。別の名前空間、名前空間から書いた名前も）を指し、`K` が、そのケースなら、その classify。ほかは、代わり: ケースでない `K`、別の型の分類、op の分類、状態の分類、例外の分類、classify を指さない `C`（ない名前、名前空間、model、先頭でない同じ名前の classify、頭に誤りのある classify）、対象が、代わりの分類、state が、代わりのとき",
            || {
                let got = ir("namespace a {\n  model Order { id: string; }\n  model Job { id: string; }\n  state orders: list<Order>;\n  state draft: nullable<Order>;\n  fn find(): Order?;\n  classify Stage of Order { Draft; Accepted; }\n  classify Life of Order? { Open: Order? as Order; Absent: Order? as none; }\n  classify Progress of Job { Queued; Done; }\n  classify Hit of find { Found: find as Order; Missing: find as else; }\n  classify Fill of orders { Some; None; }\n  exception Failed;\n  classify Why of any exception { Soft: any exception as Failed; Rest: any exception as else; }\n  classify Twice of Order { A; }\n  model Twice { id: string; }\n  model First { id: string; }\n  classify First of Order { A; }\n  classify Lost of Nope { A; }\n  effect fn plain(order: Order): effects orders.put;\n  effect fn other(order: Order): effects orders.put as else;\n  effect fn into(order: Order): effects orders.post as Stage.Accepted;\n  effect fn far(order: Order): effects draft.post as b.Kind.Fresh;\n  effect fn full(order: Order): effects orders.delete as a.Stage.Draft;\n  effect fn alive(order: Order): effects orders.put as Life.Open;\n  effect fn twice(order: Order): effects orders.put as Twice.A;\n  effect fn stray(order: Order): effects orders.put as Stage.Nope;\n  effect fn wrong(order: Order): effects orders.put as Progress.Done;\n  effect fn hit(order: Order): effects orders.put as Hit.Found;\n  effect fn filled(order: Order): effects orders.put as Fill.Some;\n  effect fn raised(order: Order): effects orders.put as Why.Soft;\n  effect fn lost(order: Order): effects orders.put as Nope.X;\n  effect fn shaped(order: Order): effects orders.put as Order.X;\n  effect fn first(order: Order): effects orders.put as First.A;\n  effect fn space(order: Order): effects orders.put as a.X;\n  effect fn holed(order: Order): effects orders.put as Lost.A;\n  effect fn nowhere(order: Order): effects nope.put as Stage.Draft;\n  classify Broken Order { A; }\n  effect fn broken(order: Order): effects orders.put as Broken.A;\n}\nnamespace b {\n  classify Kind of a.Order { Fresh; Old; }\n}\n");
                let missing = |to| Some(row("order", Some(("$missing:classify", to))));
                assert_eq!(
                    rows(&got, "a"),
                    [
                        ("a.plain", None),
                        ("a.other", Some(row("order", None))),
                        ("a.into", Some(row("order", Some(("a.Stage", "Accepted"))))),
                        ("a.far", Some(row("order", Some(("b.Kind", "Fresh"))))),
                        ("a.full", Some(row("order", Some(("a.Stage", "Draft"))))),
                        ("a.alive", Some(row("order", Some(("a.Life", "Open"))))),
                        ("a.twice", Some(row("order", Some(("a.Twice", "A"))))),
                        ("a.stray", missing("Nope")),
                        ("a.wrong", missing("Done")),
                        ("a.hit", missing("Found")),
                        ("a.filled", missing("Some")),
                        ("a.raised", missing("Soft")),
                        ("a.lost", missing("X")),
                        ("a.shaped", missing("X")),
                        ("a.first", missing("A")),
                        ("a.space", missing("X")),
                        ("a.holed", missing("A")),
                        (
                            "a.nowhere",
                            Some(row("$missing:param", Some(("$missing:classify", "Draft"))))
                        ),
                        ("a.broken", missing("A")),
                    ]
                );
            },
        );
    t.case(
            "`param` は、型が、state の `element` か、それを絞り込んだ型の、ただ一つの引数（model でない `element`、`single` の state、絞り込んだ型の `element`、先頭の同じ名前の state も）。そういう引数が、ないか、二つ以上なら、代わり: 並び、省略できる型、別の型、代わりの型の引数（`element` も、代わりの型のときも）、別のケースに絞り込んだ型の引数は、数えない。state が、代わりのときも",
            || {
                let got = ir("namespace a {\n  model Order { id: string; }\n  model Job { id: string; }\n  state orders: list<Order>;\n  state one: single<Order>;\n  state tags: list<string>;\n  state both: list<Order>;\n  state both: list<Job>;\n  classify Stage of Order { Draft; Accepted; }\n  classify Life of Order? { Open: Order? as Order; Absent: Order? as none; }\n  effect fn narrowed(reason: string, order: Order on Stage.Draft | Stage.Accepted): effects orders.put as Stage.Accepted;\n  effect fn alive(order: Order on Life.Open): effects orders.put as else;\n  effect fn zero(id: string): effects orders.put as else;\n  effect fn two(before: Order, after: Order on Stage.Draft): effects orders.put as else;\n  effect fn many(changed: Order[]): effects orders.put as else;\n  effect fn maybe(order: Order?): effects orders.put as else;\n  effect fn wrong(job: Job): effects orders.put as else;\n  effect fn text(n: int, tag: string): effects tags.put as else;\n  effect fn lone(order: Order): effects one.put as else;\n  effect fn nowhere(order: Order): effects nope.put as else;\n  effect fn untyped(order: Nope): effects orders.put as else;\n  effect fn leading(job: Job, order: Order): effects both.put as else;\n  state bad: list<Nope>;\n  effect fn unknown2(x: Nope): effects bad.put as else;\n  effect fn unknown3(x: Nope on Stage.Draft): effects bad.put as else;\n  state drafts: list<Order on Stage.Draft>;\n  effect fn kept(order: Order, draft: Order on Stage.Draft): effects drafts.put as else;\n  effect fn off(order: Order on Stage.Accepted): effects drafts.put as else;\n}\n");
                let params: Vec<(&str, String)> = rows(&got, "a")
                    .into_iter()
                    .map(|(name, row)| (name, row.expect("row").param))
                    .collect();
                assert_eq!(
                    params,
                    [
                        ("a.narrowed", "order"),
                        ("a.alive", "order"),
                        ("a.zero", "$missing:param"),
                        ("a.two", "$missing:param"),
                        ("a.many", "$missing:param"),
                        ("a.maybe", "$missing:param"),
                        ("a.wrong", "$missing:param"),
                        ("a.text", "tag"),
                        ("a.lone", "order"),
                        ("a.nowhere", "$missing:param"),
                        ("a.untyped", "$missing:param"),
                        ("a.leading", "order"),
                        ("a.unknown2", "$missing:param"),
                        ("a.unknown3", "$missing:param"),
                        ("a.kept", "draft"),
                        ("a.off", "$missing:param"),
                    ]
                    .map(|(name, param)| (name, param.to_string()))
                );
            },
        );
}
