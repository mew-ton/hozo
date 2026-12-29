use super::*;

pub(super) fn cases(t: &mut Suite) {
    tree_cases(
            t,
            &[
                (
                    "捨てるコメント（// と /* */）は、木に入らない。説明のコメントは、宣言の修飾",
                    "// 行のコメント\nnamespace a.b {\n  /* 捨てる */\n  /** 説明 */\n  model M { x: string[]; }\n}\n",
                    &["Model: /** 説明 */ M { x: string[]; }"],
                ),
                (
                    "捨てるコメントは、宣言と宣言の間でも、木に入らない",
                    "state a: int; // b\n/* c */ state d: int; /** e */ state e: int;\n",
                    &["State: a: int", "State: d: int", "State: /** e */ e: int"],
                ),
                (
                    "対の「}」のない名前空間の中の宣言は、並びに入らない",
                    "model Top { x: int; }\nnamespace a {\n  fn f();\n  namespace inner { }\n",
                    &["Model: Top { x: int; }"],
                ),
            ],
        );
    t.case(
            "名前空間の中の宣言ごとに、木一つ: 修飾と本体を持つ宣言、本体のない宣言、名前の位置が予約語の宣言、try の文とレコードリテラルを持つ op",
            || {
                let source = "namespace a {\n  /** d */ @m.k export model M extends B { x: string; }\n  fn f();\n  model else { }\n  fn g() { try { h(); } catch (e) { k({ a: 1 }); }; }\n}\n";
                assert_trees(
                    source,
                    &["Model: /** d */ @m.k export M extends B { x: string; }", "Op: f()", "Op: g() { try { h(); } catch (e) { k(rec{a: lit(1)}); }; }"],
                );
                assert_diagnostics(
                    source,
                    &[
                        spans(MISSING, 2, 13, 3),
                        spans(MISSING, 2, 40, 1),
                        at(SYN, "else"),
                        spans(MISSING, 5, 18, 1),
                        spans(MISSING, 5, 37, 1),
                    ],
                );
            },
        );
    span_cases(
            t,
            &[
                (
                    "ValueTyping は、as の前の型の「?」と、as の後ろの型の「[]」も含む",
                    "classify K of User?, list<A> {\n  A: User? as none, list<A> as B[];\n}\n",
                    &[
                        "Classify: classify K of User?, list<A> {\n  A: User? as none, list<A> as B[];\n}",
                        "Type: User?",
                        "Type: list<A>",
                        "Type: A",
                        "ClassifyCase: A: User? as none, list<A> as B[];",
                        "ValueTyping: User? as none",
                        "Type: User?",
                        "ValueTyping: list<A> as B[]",
                        "Type: list<A>",
                        "Type: A",
                        "Type: B[]",
                    ],
                ),
                (
                    "「[]」と「?」が続く型の式は、最後の「]」まで",
                    "state s: Order[]?[];\n",
                    &["State: state s: Order[]?[];", "Type: Order[]?[]"],
                ),
                (
                    "後ろの印の後ろに、絞り込みのある型の式は、最後のケースまで",
                    "state s: Order[]? on Stage.Open;\n",
                    &[
                        "State: state s: Order[]? on Stage.Open;",
                        "Type: Order[]? on Stage.Open",
                    ],
                ),
                (
                    "形の語の中の絞り込み: 型の式ごとに、範囲一つ",
                    "state s: list<nullable<Order on Stage.Open>?>[];\n",
                    &[
                        "State: state s: list<nullable<Order on Stage.Open>?>[];",
                        "Type: list<nullable<Order on Stage.Open>?>[]",
                        "Type: nullable<Order on Stage.Open>?",
                        "Type: Order on Stage.Open",
                    ],
                ),
                (
                    "引数のない、修飾した名前のデコレータの適用は、名前まで",
                    "@a.b\nmodel M { id: string; }\n",
                    &[
                        "Model: @a.b\nmodel M { id: string; }",
                        "Decorator: @a.b",
                        "Field: id: string;",
                        "Type: string",
                    ],
                ),
                (
                    "AliasDecorator.target: 空の丸括弧と、角括弧を持つ引数も、名前から、) まで",
                    "decorator empty = plain();\ndecorator listed = plain([1, 2]);\n",
                    &[
                        "DecoratorAlias: decorator empty = plain();",
                        "Decorator: plain()",
                        "DecoratorAlias: decorator listed = plain([1, 2]);",
                        "Decorator: plain([1, 2])",
                    ],
                ),
            ],
        );
}
