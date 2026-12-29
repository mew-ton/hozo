//! `Requirement.ANALYZER_REQ94` のケース。

use super::*;

pub(super) fn analyzer_req94(t: &mut Suite) {
    t.case(
            "`C` の指す classify が、型を対象にしない（op の分類、状態の分類、例外の分類）: 位置は、`C`",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  model Order { id: string; }\n  model Job { id: string; }\n  state orders: list<Order>;\n  state one: single<Order>;\n  fn find(): Order?;\n  exception Failed;\n  classify Stage of Order { Draft; Accepted; }\n  classify Life of Order? { Open: Order? as Order; Absent: Order? as none; }\n  classify Progress of Job { Queued; Done; }\n  classify Hit of find { Found: find as Order; Missing: find as else; }\n  classify Filled of orders { Some; None; }\n  classify Why of any exception { Soft: any exception as Failed; Rest: any exception as else; }\n  classify Lost of Nope { A; }\n  state bad: list<Nope>;\n  effect fn a(order: Order): effects orders.post as Hit.Found;\n  effect fn b(order: Order): effects orders.post as Filled.Some;\n  effect fn c(order: Order): effects orders.put as a.Why.Soft;\n}\n", "STATE_REQ7"),
                    marks(&[("STATE_REQ7", "Hit"), ("STATE_REQ7", "Filled"), ("STATE_REQ7", "a.Why")]),
                );
            },
        );
    t.case(
            "`C` の指す classify の対象が、`element` でも、その省略できる型でもない: 位置は、`C`。対象が、`element` か、その省略できる型なら、診断にしない（`single` の state も）",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  model Order { id: string; }\n  model Job { id: string; }\n  state orders: list<Order>;\n  state one: single<Order>;\n  fn find(): Order?;\n  exception Failed;\n  classify Stage of Order { Draft; Accepted; }\n  classify Life of Order? { Open: Order? as Order; Absent: Order? as none; }\n  classify Progress of Job { Queued; Done; }\n  classify Hit of find { Found: find as Order; Missing: find as else; }\n  classify Filled of orders { Some; None; }\n  classify Why of any exception { Soft: any exception as Failed; Rest: any exception as else; }\n  classify Lost of Nope { A; }\n  state bad: list<Nope>;\n  effect fn a(order: Order): effects orders.put as Progress.Done;\n  effect fn b(order: Order): effects one.put as a.Progress.Queued;\n  effect fn c(order: Order): effects orders.put as Stage.Draft;\n  effect fn d(order: Order): effects orders.put as Life.Open;\n  effect fn e(order: Order): effects one.put as Stage.Accepted;\n}\n", "STATE_REQ7"),
                    marks(&[("STATE_REQ7", "Progress"), ("STATE_REQ7", "a.Progress")]),
                );
            },
        );
    t.case(
            "`K` が、`C` の指す classify のケースでない: 位置は、`K`。一つの効果に、診断は、一つ（行の引数が、なくても）",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  model Order { id: string; }\n  model Job { id: string; }\n  state orders: list<Order>;\n  state one: single<Order>;\n  fn find(): Order?;\n  exception Failed;\n  classify Stage of Order { Draft; Accepted; }\n  classify Life of Order? { Open: Order? as Order; Absent: Order? as none; }\n  classify Progress of Job { Queued; Done; }\n  classify Hit of find { Found: find as Order; Missing: find as else; }\n  classify Filled of orders { Some; None; }\n  classify Why of any exception { Soft: any exception as Failed; Rest: any exception as else; }\n  classify Lost of Nope { A; }\n  state bad: list<Nope>;\n  effect fn a(order: Order): effects orders.put as Stage.Packed;\n  effect fn b(): effects orders.put as a.Stage.Packed;\n  effect fn c(): effects orders.put as Progress.Done;\n}\n", "STATE_REQ7"),
                    marks(&[("STATE_REQ7", "Packed"), ("STATE_REQ7", "Packed"), ("STATE_REQ7", "Progress")]),
                );
            },
        );
    t.case(
            "行の引数が、ちょうど一つでない（ない、二つ、並び、省略できる型）: 位置は、`as` の後ろの名前の全体（`else` も）。ちょうど一つ（絞り込んだ型も）と、`as` を書かない効果は、診断にしない",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  model Order { id: string; }\n  model Job { id: string; }\n  state orders: list<Order>;\n  state one: single<Order>;\n  fn find(): Order?;\n  exception Failed;\n  classify Stage of Order { Draft; Accepted; }\n  classify Life of Order? { Open: Order? as Order; Absent: Order? as none; }\n  classify Progress of Job { Queued; Done; }\n  classify Hit of find { Found: find as Order; Missing: find as else; }\n  classify Filled of orders { Some; None; }\n  classify Why of any exception { Soft: any exception as Failed; Rest: any exception as else; }\n  classify Lost of Nope { A; }\n  state bad: list<Nope>;\n  effect fn a(id: string): effects orders.put as Stage.Accepted;\n  effect fn b(before: Order, after: Order on Stage.Draft): effects orders.put as a.Stage.Accepted;\n  effect fn c(changed: Order[]): effects orders.put as else;\n  effect fn d(order: Order?): effects orders.post as Stage.Draft;\n  effect fn e(): effects orders.put as else;\n  effect fn f(order: Order on Stage.Draft): effects orders.put as Stage.Accepted;\n  effect fn g(order: Order): effects orders.put as else;\n  effect fn h(id: string): effects orders.delete;\n}\n", "STATE_REQ7"),
                    marks(&[("STATE_REQ7", "Stage.Accepted"), ("STATE_REQ7", "a.Stage.Accepted"), ("STATE_REQ7", "else"), ("STATE_REQ7", "Stage.Draft"), ("STATE_REQ7", "else")]),
                );
            },
        );
    t.case(
            "診断にしないもの: state が、代わり、`element` が、代わりを含む state、classify を指さない `C`（ない名前、model）、対象が、代わりを含む classify、型が、代わりを含む引数を持つ効果",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  model Order { id: string; }\n  model Job { id: string; }\n  state orders: list<Order>;\n  state one: single<Order>;\n  fn find(): Order?;\n  exception Failed;\n  classify Stage of Order { Draft; Accepted; }\n  classify Life of Order? { Open: Order? as Order; Absent: Order? as none; }\n  classify Progress of Job { Queued; Done; }\n  classify Hit of find { Found: find as Order; Missing: find as else; }\n  classify Filled of orders { Some; None; }\n  classify Why of any exception { Soft: any exception as Failed; Rest: any exception as else; }\n  classify Lost of Nope { A; }\n  state bad: list<Nope>;\n  effect fn a(): effects nope.put as Stage.Draft;\n  effect fn b(): effects bad.put as else;\n  effect fn c(): effects bad.put as Stage.Draft;\n  effect fn d(): effects orders.put as Nope.X;\n  effect fn e(): effects orders.put as Order.X;\n  effect fn f(): effects orders.put as Lost.A;\n  effect fn g(x: Nope): effects orders.put as else;\n  effect fn h(x: Nope): effects orders.put as Stage.Draft;\n}\n", "STATE_REQ7"),
                    marks(&[]),
                );
            },
        );
    t.case(
            "診断の並びは、効果の宛先の遷移の診断（STATE_REQ4）の後ろ",
            || {
                assert_eq!(
                    marked("state carts: list<string>;\nclassify C of carts { A; B; }\neffect fn late(): effects carts.put as else;\neffect fn early(): effects C as A -> Paid;\n"),
                    marks(&[("STATE_REQ4", "Paid"), ("STATE_REQ7", "else")]),
                );
            },
        );
}
