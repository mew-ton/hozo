//! `Requirement.ANALYZER_REQ56` のケース。

use super::*;

pub(super) fn analyzer_req56(t: &mut Suite) {
    t.case(
            "`name`、`span`（説明のコメントは、入らない）、`params`、`throws`、`target`、`writes`。`carried.calls` と `decorators` は、空で、`project`、`row` は、持たない",
            || {
                let effect = "effect fn add(key: string, @tag() row: M): throws Gone effects rows.post;";
                let content = format!(
                    "namespace a {{\n  decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\n  model M {{ id: string; }}\n  exception Gone;\n  state rows: list<M>;\n  /** 説明 */\n  {effect}\n}}\n"
                );
                let got = ir(&content);
                assert_eq!(
                    effects(&got, "a"),
                    [&Effect { uses: Vec::new(),
                        name: "a.add".to_string(),
                        description: Some(prose("説明", "説明")),
                        decorators: vec![],
                        span: span_of(PATH, &content, effect),
                        project: None,
                        implicit: false,
                        params: vec![
                            OpParam {
                                name: "key".to_string(),
                                type_: core_type(CoreName::String),
                                decorators: vec![],
                                span: span_of(PATH, &content, "key: string"),
                            },
                            OpParam {
                                name: "row".to_string(),
                                type_: ref_type("a.M"),
                                decorators: vec![tagged("a.tag", &content, "@tag() row: M")],
                                span: span_of(PATH, &content, "@tag() row: M"),
                            },
                        ],
                        throws: vec!["a.Gone".to_string()],
                        target: Some(EffectTarget::Builtin(BuiltinTarget {
                            state: "a.rows".to_string(),
                            operation: Operation::Post,
                        })),
                        writes: Some(vec!["a.rows".to_string()]),
                        row: None,
                        carried: CarriedCalls { calls: vec![] },
                    }]
                );
            },
        );
    t.case(
            "`implicit` を書いた効果は、`implicit` が真で、`target` と `writes` を持たない。`span` は、`implicit` から",
            || {
                let effect = "implicit effect fn log(): throws Gone;";
                let content = format!("exception Gone;\n/** 説明 */\n{effect}\n");
                let got = ir(&content);
                let found = effects(&got, "");
                assert!(found[0].implicit);
                assert_eq!(found[0].target, None);
                assert_eq!(found[0].writes, None);
                assert_eq!(found[0].throws, ["Gone"]);
                assert_eq!(found[0].span, span_of(PATH, &content, effect));
            },
        );
    t.case(
            "デコレータを付けた宣言の `span` は、最初のデコレータから",
            || {
                let effect = "@tag()\neffect fn add(): effects rows.post;";
                let content = format!("decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\nstate rows: list<string>;\n{effect}\n");
                let got = ir(&content);
                assert_eq!(effects(&got, "")[0].span, span_of(PATH, &content, effect));
            },
        );
    t.case(
            "`throws`: 書いた順に、例外の `name`。名前だけの union は、`members` の順に開く。例外でないものは、代わり。書かなければ、空",
            || {
                let got = ir("namespace a {\n  exception E;\n  exception F;\n  state rows: list<string>;\n  effect fn put(): effects rows.put;\n  union Both { F; put; Nope; E; }\n  model M { }\n  effect fn a(): throws E, Both, Nope, M, put effects rows.post;\n  effect fn b(): effects rows.post;\n}\n");
                let found = effects(&got, "a");
                assert_eq!(
                    found[1].throws,
                    [
                        "a.E",
                        "a.F",
                        MISSING_EXCEPTION,
                        MISSING_EXCEPTION,
                        "a.E",
                        MISSING_EXCEPTION,
                        MISSING_EXCEPTION,
                        MISSING_EXCEPTION,
                    ]
                );
                assert!(found[2].throws.is_empty());
            },
        );
    t.case(
            "組み込みの効果: `operation` は、最後の要素。`state` は、修飾した名前も引く。行の遷移の `as` を続けても、同じ",
            || {
                let got = ir("namespace b { state far: nullable<string>; }\nnamespace a {\n  model M { }\n  classify Stage of M { Draft; Sent; }\n  state rows: list<M>;\n  effect fn a(m: M): effects rows.put;\n  effect fn b(m: M): effects a.rows.delete;\n  effect fn c(): effects b.far.post;\n  effect fn d(m: M): effects rows.post as Stage.Draft;\n}\n");
                let found: Vec<(Option<EffectTarget>, Option<Vec<String>>)> = effects(&got, "a")
                    .iter()
                    .map(|effect| (effect.target.clone(), effect.writes.clone()))
                    .collect();
                assert_eq!(
                    found,
                    [
                        builtin("a.rows", Operation::Put),
                        builtin("a.rows", Operation::Delete),
                        builtin("b.far", Operation::Post),
                        builtin("a.rows", Operation::Post),
                    ]
                );
            },
        );
    t.case(
            "組み込みの効果の `S` が、state を指さなければ、`state` と `writes` は、代わり: 宣言のない名前、state でない宣言、頭に誤りのある state",
            || {
                let got = ir("model M { }\nstate broken list<M>;\neffect fn a(): effects nope.post;\neffect fn b(): effects M.put;\neffect fn c(): effects broken.delete;\n");
                let found: Vec<(Option<EffectTarget>, Option<Vec<String>>)> = effects(&got, "")
                    .iter()
                    .map(|effect| (effect.target.clone(), effect.writes.clone()))
                    .collect();
                assert_eq!(
                    found,
                    [
                        builtin(MISSING_STATE, Operation::Post),
                        builtin(MISSING_STATE, Operation::Put),
                        builtin(MISSING_STATE, Operation::Delete),
                    ]
                );
            },
        );
    t.case(
            "遷移: 状態の分類を指せば、`of` は、分類の `name` で、`writes` は、その `states`。state を指せば、`of` も `writes` も、その state",
            || {
                let got = ir("namespace a {\n  state carts: list<string>;\n  state orders: list<string>;\n  classify Checkout of carts, orders, Nope { Shopping; Ordered; }\n  effect fn a(): effects Checkout as Shopping -> Ordered;\n  effect fn b(): effects a.carts as Empty -> HasItems;\n}\nnamespace b {\n  effect fn c(): effects a.Checkout as any -> any;\n  effect fn d(): effects a.orders as any -> any;\n  state title: single<string>;\n  effect fn e(): effects title as any -> any;\n}\n");
                let found = effects(&got, "a");
                assert_eq!(
                    (found[0].target.clone(), found[0].writes.clone()),
                    (
                        Some(transition("a.Checkout", listed(&["Shopping"]), listed(&["Ordered"]))),
                        Some(vec!["a.carts".to_string(), "a.orders".to_string(), MISSING_STATE.to_string()]),
                    )
                );
                assert_eq!(
                    (found[1].target.clone(), found[1].writes.clone()),
                    (
                        Some(transition("a.carts", listed(&["Empty"]), listed(&["HasItems"]))),
                        Some(vec!["a.carts".to_string()]),
                    )
                );
                let far = effects(&got, "b");
                assert_eq!(
                    (far[0].target.clone(), far[0].writes.clone()),
                    (
                        Some(transition("a.Checkout", CaseSet::Any(AnyCases {}), CaseSet::Any(AnyCases {}))),
                        Some(vec!["a.carts".to_string(), "a.orders".to_string(), MISSING_STATE.to_string()]),
                    )
                );
                assert_eq!(
                    (far[1].target.clone(), far[1].writes.clone()),
                    (
                        Some(transition("a.orders", CaseSet::Any(AnyCases {}), CaseSet::Any(AnyCases {}))),
                        Some(vec!["a.orders".to_string()]),
                    )
                );
                assert_eq!(
                    (far[2].target.clone(), far[2].writes.clone()),
                    (
                        Some(transition("b.title", CaseSet::Any(AnyCases {}), CaseSet::Any(AnyCases {}))),
                        Some(vec!["b.title".to_string()]),
                    )
                );
            },
        );
    t.case(
            "遷移の `X` が、状態の分類も、state も指さなければ、`of` と `writes` は、代わり: 宣言のない名前、値の分類、model、頭に誤りのある分類",
            || {
                let got = ir("model M { }\nstate s: list<M>;\nclassify K of M { A; B; }\nclassify Broken of s A; B; }\neffect fn a(): effects Nope as A -> B;\neffect fn b(): effects K as A -> B;\neffect fn c(): effects M as A -> B;\neffect fn d(): effects Broken as A -> B;\n");
                for effect in effects(&got, "") {
                    assert_eq!(
                        (effect.target.clone(), effect.writes.clone()),
                        (
                            Some(transition(MISSING_CLASSIFY, listed(&["A"]), listed(&["B"]))),
                            Some(vec![MISSING_STATE.to_string()]),
                        ),
                        "{}",
                        effect.name
                    );
                }
                assert_eq!(effects(&got, "").len(), 4);
            },
        );
    t.case(
            "遷移の `from` と `to`: `any` は、`AnyCases`。ほかは、書いた名前を、書いた順に。同じ名前を二度書いても、どちらも入る",
            || {
                let got = ir("state carts: list<string>;\nclassify C of carts { A; B; }\neffect fn a(): effects C as any -> B, A, B;\neffect fn b(): effects C as B, Nope -> any;\n");
                let found = effects(&got, "");
                assert_eq!(
                    found[0].target,
                    Some(transition("C", CaseSet::Any(AnyCases {}), listed(&["B", "A", "B"])))
                );
                assert_eq!(
                    found[1].target,
                    Some(transition("C", listed(&["B", "Nope"]), CaseSet::Any(AnyCases {})))
                );
            },
        );
    t.case(
            "同じ名前の宣言が、いくつもあれば、名前の指す宣言は、種類を問わず、先頭に書いたもの",
            || {
                let got = ir("state s: list<string>;\nstate t: nullable<string>;\nmodel once { }\nstate once: list<string>;\nstate twice: list<string>;\nstate twice: nullable<string>;\nclassify C of s { A; }\nclassify C of t { B; }\neffect fn a(): effects once.post;\neffect fn b(): effects once as A -> B;\neffect fn c(): effects C as A -> A;\neffect fn d(): effects twice.post;\nmodel Twin { }\nclassify Twin of s { A; }\neffect fn e(): effects Twin as A -> A;\n");
                let found = effects(&got, "");
                assert_eq!(found[0].writes, Some(vec![MISSING_STATE.to_string()]));
                assert_eq!(found[1].writes, Some(vec![MISSING_STATE.to_string()]));
                assert_eq!(found[2].writes, Some(vec!["s".to_string()]));
                assert_eq!(found[3].writes, Some(vec!["twice".to_string()]));
                assert_eq!(found[4].writes, Some(vec![MISSING_STATE.to_string()]));
            },
        );
    t.case("IR の並びは、ほかの種類の宣言と合わせて、書いた順", || {
            let got = ir("state s: list<string>;\neffect fn e(): effects s.post;\nscalar S extends string;\nimplicit effect fn q();\n");
            assert_eq!(decl_names(&got, ""), ["s", "e", "S", "q"]);
        });
    t.case(
            "語彙のファイルの宣言も入る。頭に誤りのある宣言は、入らない",
            || {
                let got = analyzed(
                    &[(PATH, "state s: list<string>;\neffect fn x() effects s.post;\neffect fn y(): effects s.post;\n")],
                    &[(HTTP, "implicit effect fn z();\n")],
                )
                .program;
                assert_eq!(decl_names(&got, ""), ["s", "y", "z"]);
            },
        );
}
