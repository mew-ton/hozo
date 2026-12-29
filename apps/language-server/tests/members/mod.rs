//! フィールドとケースの定義への移動のテスト。

use hozo_runtime::testing::Suite;

use crate::hover::Spec;

#[test]
fn members() {
    let mut t = Suite::new();
    let spec = Spec::new(
        "model Line { price: int; }\nmodel Order {\n  id: string;\n  @d(\"line\") line: Line?;\n}\ndecorator d(s: string) for field;\nstate current: single<Order>;\nclassify K of Order {\n  One;\n  Two: Order as Order;\n}\nfn f(o: Order) {\n  val x = o.line.price;\n  val y = current.id;\n  match (o by K) { One => f(o); Two => f(o); };\n}\n",
    );
    let uri = || "file:///w/a.hozo".to_string();
    t.case(
        "つないだ名前の、二つ目からの要素は、型をたどったフィールド。名前の字句は、後ろに : が続く所",
        || {
            assert_eq!(spec.definition(12, 12), Some((uri(), (3, 13), (3, 17))));
            assert_eq!(spec.definition(12, 17), Some((uri(), (0, 13), (0, 18))));
        },
    );
    t.case(
        "一つ目の要素が状態なら、その要素の型から",
        || {
            assert_eq!(spec.definition(13, 18), Some((uri(), (2, 2), (2, 4))));
        },
    );
    t.case(
        "match のアームのケースの名前は、分類のケース",
        || {
            assert_eq!(spec.definition(14, 19), Some((uri(), (8, 2), (8, 5))));
            assert_eq!(spec.definition(14, 32), Some((uri(), (9, 2), (9, 5))));
        },
    );
    t.case(
        "名前でない所と、たどれない名前は、ない",
        || {
            assert_eq!(spec.definition(14, 23), None);
            assert_eq!(spec.definition(12, 4), None);
            let unknown = Spec::new("model M { a: int; }\nfn f(m: M) { val x = m.b; }\n");
            assert_eq!(unknown.definition(1, 23), None);
        },
    );
    t.finish();
}
