//! `Requirement.ANALYZER_REQ55` から `Requirement.ANALYZER_REQ58` までのケース。

use super::*;

pub(super) fn analyzer_req55(t: &mut Suite) {
    t.case(
            "`name`、`exported`、`span`（説明のコメントは、入らない）、`variant`、`members`。`arms` と `decorators` は、空で、`project` は、持たない",
            || {
                let union = "export union Errors { a.NotFound; /** 説明 */ a.Gone; }";
                let content = format!(
                    "namespace a {{\n  exception NotFound;\n  exception Gone;\n  /** 説明 */\n  {union}\n}}\n"
                );
                let got = ir(&content);
                assert_eq!(
                    unions(&got, "a"),
                    [&Union { uses: Vec::new(),
                        name: "a.Errors".to_string(),
                        description: Some(prose("説明", "説明")),
                        decorators: vec![],
                        span: span_of(PATH, &content, union),
                        project: None,
                        exported: true,
                        variant: UnionVariant::Set,
                        arms: vec![],
                        members: vec![
                            UnionMember {
                                target: "a.NotFound".to_string(),
                                description: None,
                                span: span_of(PATH, &content, "a.NotFound;"),
                            },
                            UnionMember {
                                target: "a.Gone".to_string(),
                                description: Some(prose("説明", "説明")),
                                span: span_of(PATH, &content, "a.Gone;"),
                            },
                        ],
                    }]
                );
            },
        );
    t.case("デコレータを付けた宣言の `span` は、最初のデコレータから。`export` を書かなければ、`exported` は、偽", || {
            let union = "@tag()\nunion Errors { }";
            let content = format!("decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\n{union}\n");
            let got = ir(&content);
            let found = unions(&got, "");
            assert_eq!(found[0].span, span_of(PATH, &content, union));
            assert!(!found[0].exported);
            assert_eq!(found[0].variant, UnionVariant::Set);
            assert!(found[0].members.is_empty());
        });
    t.case("効果を指すメンバーの `target` は、その効果の `name`", || {
            let got = ir("namespace a {\n  state rows: list<string>;\n  effect fn add(x: string): effects rows.post;\n  implicit effect fn log();\n  union Writes { add; log; }\n}\n");
            assert_eq!(member_targets(&got, "a.Writes"), ["a.add", "a.log"]);
        });
    t.case(
            "名前だけの union を指すメンバーは、その union のメンバーを、その位置に並べる。`span` は、この union に書いたメンバー",
            || {
                let content = "namespace b { exception Far; union Remote { Far; } }\nnamespace a {\n  exception E;\n  exception F;\n  exception G;\n  union Inner { F; b.Remote; }\n  union Outer { E; Inner; G; }\n}\n";
                let got = ir(content);
                assert_eq!(member_targets(&got, "a.Outer"), ["a.E", "a.F", "b.Far", "a.G"]);
                let outer = union_named(&got, "a.Outer");
                assert_eq!(outer.members[1].span, span_of(PATH, content, "Inner;"));
                assert_eq!(outer.members[2].span, span_of(PATH, content, "Inner;"));
            },
        );
    t.case(
            "同じ union は、一度だけ辿る: その union 自身と、すでに辿った union を指すメンバーは、何も並べない",
            || {
                let got = ir("exception E;\nexception F;\nunion Self { Self; E; }\nunion A { B; E; }\nunion B { A; F; }\nunion Twice { Leaf; Leaf; E; }\nunion Leaf { F; }\nunion Deep { Mid; Leaf; }\nunion Mid { Leaf; E; }\n");
                assert_eq!(member_targets(&got, "Self"), ["E"]);
                assert_eq!(member_targets(&got, "A"), ["F", "E"]);
                assert_eq!(member_targets(&got, "B"), ["E", "F"]);
                assert_eq!(member_targets(&got, "Twice"), ["F", "E"]);
                assert_eq!(member_targets(&got, "Deep"), ["F", "E"]);
            },
        );
    t.case(
            "例外でも、効果でも、名前だけの union でもない宣言を指す名前と、指す宣言の決まらない名前、名前空間を指す名前、宣言の先を辿る名前、頭に誤りのある宣言を指す名前は、代わり",
            || {
                let got = ir("model M { }\nunion Armed { A: M; B: M; }\nstate s: list<M>;\nexception Broken(;\nexception E;\nnamespace n { exception Z; }\nunion U { Nope; M; Armed; s; Broken; E; n.Nope; n; E.x; }\n");
                assert_eq!(
                    member_targets(&got, "U"),
                    [
                        MISSING_MEMBER,
                        MISSING_MEMBER,
                        MISSING_MEMBER,
                        MISSING_MEMBER,
                        MISSING_MEMBER,
                        "E",
                        MISSING_MEMBER,
                        MISSING_MEMBER,
                        MISSING_MEMBER,
                    ]
                );
            },
        );
    t.case(
        "名前だけの union を辿った先の、指す先の決まらないメンバーも、代わり",
        || {
            let got = ir("exception E;\nunion Inner { Nope; E; }\nunion Outer { Inner; }\n");
            assert_eq!(member_targets(&got, "Outer"), [MISSING_MEMBER, "E"]);
        },
    );
    t.case(
            "同じ名前の宣言が、いくつもあれば、メンバーが指すのは、種類を問わず、先頭に書いたもの",
            || {
                let got = ir("exception E;\nexception F;\nmodel G { }\nexception G;\nunion U { E; }\nunion U { F; }\nunion W { U; G; }\n");
                assert_eq!(member_targets(&got, "W"), ["E", MISSING_MEMBER]);
                let both: Vec<Vec<&str>> = unions(&got, "")
                    .iter()
                    .filter(|union| union.name == "U")
                    .map(|union| union.members.iter().map(|member| member.target.as_str()).collect())
                    .collect();
                assert_eq!(both, [["E"], ["F"]]);
            },
        );
    t.case(
        "同じ `target` が、二度並んでも、どちらも入る",
        || {
            let got = ir("exception E;\nunion Inner { E; }\nunion U { E; Inner; E; }\n");
            assert_eq!(member_targets(&got, "U"), ["E", "E", "E"]);
        },
    );
    t.case(
        "語彙のファイルの宣言も入る。頭に誤りのある宣言は、入らない",
        || {
            let got = analyzed(
                &[(PATH, "exception E;\nunion X E; }\nunion Y { E; }\n")],
                &[(HTTP, "union Z { E; }\n")],
            )
            .program;
            assert_eq!(decl_names(&got, ""), ["E", "Y", "Z"]);
            assert_eq!(member_targets(&got, "Z"), ["E"]);
        },
    );
}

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

pub(super) fn analyzer_req57(t: &mut Suite) {
    t.case(
            "状態の分類のケースでない名前: 位置は、その名前。`any` は、見ない",
            || {
                assert_diagnostics(
                    "state carts: list<string>;\nstate orders: list<string>;\nclassify Checkout of carts, orders { Shopping; Ordered; }\neffect fn a(): effects Checkout as Browsing, Shopping -> Ordered;\neffect fn b(): effects Checkout as Shopping -> Ordered, Paid;\neffect fn c(): effects Checkout as Empty -> any;\neffect fn fine(): effects Checkout as any -> Shopping, Ordered;\n",
                    &[
                        spans(TRANSITION, 4, 36, 8),
                        spans(TRANSITION, 5, 57, 4),
                        spans(TRANSITION, 6, 36, 5),
                    ],
                );
            },
        );
    t.case(
            "state のケースは、形で決まる: `list` は `Empty` と `HasItems`、`nullable` は `None` と `Some`。状態の分類のケースは、state の遷移に書けない",
            || {
                assert_diagnostics(
                    "state carts: list<string>;\nstate token: nullable<string>;\nclassify Session of token { Anonymous; LoggedIn; }\neffect fn a(): effects carts as None -> Empty;\neffect fn b(): effects token as Empty -> HasItems;\neffect fn c(): effects token as Anonymous -> Some;\neffect fn fine(): effects carts as Empty -> HasItems;\neffect fn fine2(): effects token as None, Some -> None;\n",
                    &[
                        spans(TRANSITION, 4, 33, 4),
                        spans(TRANSITION, 5, 33, 5),
                        spans(TRANSITION, 5, 42, 8),
                        spans(TRANSITION, 6, 33, 9),
                    ],
                );
            },
        );
    t.case(
            "`single` の state: 位置は、`X`。`A` と `B` は、見ない",
            || {
                assert_diagnostics(
                    "namespace a {\n  state title: single<string>;\n  effect fn x(): effects title as any -> any;\n  effect fn y(): effects a.title as Nope, Nope -> Nope;\n}\n",
                    &[spans(TRANSITION, 3, 26, 5), spans(TRANSITION, 4, 26, 7)],
                );
            },
        );
    t.case(
            "前に書いた名前を、もう一度書いた: 後ろに書いた名前ごとに。前と後に同じ名前は、誤りでない。ケースでない名前を二度書けば、どちらも、ケースでない誤り",
            || {
                let got = parse_with(
                    &[(PATH, "state carts: list<string>;\nclassify C of carts { A; B; }\neffect fn a(): effects C as A, A, A -> B;\neffect fn b(): effects carts as any -> Empty, HasItems, Empty;\neffect fn c(): effects C as Nope, Nope -> A;\neffect fn fine(): effects C as A, B -> B, A;\n")],
                    &[],
                );
                let found: Vec<(&str, i64, i64)> = got
                    .iter()
                    .map(|d| {
                        let range = d.range.as_ref().expect("a range");
                        (d.code.as_str(), range.start.line, range.start.col)
                    })
                    .collect();
                assert_eq!(
                    found,
                    [
                        (TRANSITION, 3, 32),
                        (TRANSITION, 3, 35),
                        (TRANSITION, 4, 57),
                        (TRANSITION, 5, 29),
                        (TRANSITION, 5, 35),
                    ]
                );
            },
        );
    t.case(
            "`of` が、代わりの宛先と、型が、代わりの state を指す宛先と、組み込みの効果は、見ない",
            || {
                let got = parse_with(
                    &[(PATH, "model M { }\nstate s: list<M>;\nclassify K of M { A; B; }\neffect fn a(): effects K as Nope -> Nope;\neffect fn b(): effects Gone as Nope -> Nope;\neffect fn c(m: M): effects s.post;\nstate lost: Nope;\neffect fn d(): effects lost as Nope -> any;\n")],
                    &[],
                );
                assert!(got.iter().all(|d| d.code != TRANSITION));
            },
        );
    t.case(
            "同じ名前の分類か state が、いくつもあれば、ケースは、先頭に書いたもの",
            || {
                let got = parse_with(
                    &[(PATH, "state s: list<string>;\nclassify C of s { A; }\nclassify C of s { B; }\neffect fn a(): effects C as A -> B;\nstate s: nullable<string>;\neffect fn b(): effects s as Empty -> None;\n")],
                    &[],
                );
                let found: Vec<i64> = got
                    .iter()
                    .filter(|d| d.code == TRANSITION)
                    .map(|d| d.range.as_ref().expect("a range").start.col)
                    .collect();
                assert_eq!(found, [34, 38]);
            },
        );
    t.case(
            "並びは、仕様のファイル、語彙のファイルの順で、`ANALYZER_REQ54` の診断の後ろ。一つの効果の中は、`A` の名前、`B` の名前の順",
            || {
                let got = parse_with(
                    &[(PATH, "state s: list<string>;\neffect fn a(): effects s as X -> Y;\nread fn r(): void reads s;\neffect fn b(): effects s as Z -> Empty;\n")],
                    &[(HTTP, "state t: single<string>;\neffect fn z(): effects t as any -> any;\n")],
                );
                let found: Vec<(&str, &str, i64, i64)> = got
                    .iter()
                    .map(|d| {
                        let range = d.range.as_ref().expect("a range");
                        (
                            d.code.as_str(),
                            d.file.as_deref().unwrap_or(""),
                            range.start.line,
                            range.start.col,
                        )
                    })
                    .collect();
                assert_eq!(
                    found,
                    [
                        (RESULT, PATH, 3, 14),
                        (TRANSITION, PATH, 2, 29),
                        (TRANSITION, PATH, 2, 34),
                        (TRANSITION, PATH, 4, 29),
                        (TRANSITION, HTTP, 2, 24),
                    ]
                );
            },
        );
}

pub(super) fn analyzer_req58(t: &mut Suite) {
    t.case(
            "`name`、`span`（説明のコメントは、入らない）、`params`、`returns`、節の並び。`carried` と `decorators` は、空で、`project`、`body` は、持たない。`signature` の `relations` と `successEffects` は、空",
            || {
                let op = "fn find(key: string, @tag() row: M): M throws Gone reads rows effects add calls leaf;";
                let content = format!(
                    "namespace a {{\n  decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\n  model M {{ id: string; }}\n  exception Gone;\n  state rows: list<M>;\n  effect fn add(m: M): effects rows.post;\n  fn leaf(): void;\n  /** 説明 */\n  {op}\n}}\n"
                );
                let signed = Signature {
                    exceptions: vec!["a.Gone".to_string()],
                    effects: vec![named_effect("a.add")],
                    relations: vec![SignatureRelation {
                        exception: "a.Gone".to_string(),
                        effect: named_effect("a.add"),
                        state: EffectState::Unknown,
                    }],
                    success_effects: vec![SuccessEffect { effect: named_effect("a.add"), state: EffectState::Kept }],
                    reads: vec!["a.rows".to_string()],
                    pure: false,
                };
                let got = ir(&content);
                assert_eq!(
                    ops(&got, "a")[1],
                    &Op { uses: Vec::new(),
                        name: "a.find".to_string(),
                        description: Some(prose("説明", "説明")),
                        decorators: vec![],
                        span: span_of(PATH, &content, op),
                        project: None,
                        exported: false,
                        implicit: false,
                        extern_: None,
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
                        returns: Some(ref_type("a.M")),
                        effects: vec![named_effect("a.add")],
                        reads: vec![ReadRef::Direct(DirectRead { state: "a.rows".to_string() })],
                        calls: vec![Callee::Op(OpCallee { op: "a.leaf".to_string() })],
                        carried: Carried { reads: vec![], effects: vec![], calls: vec![] },
                        throws: vec![ThrowsClause { exceptions: vec!["a.Gone".to_string()], relations: vec![] }],
                        body: None,
                        inferred: Inferred { effects: vec![], reads: vec![] },
                        own: signed.clone(),
                        signature: signed,
                    }
                );
            },
        );
    t.case(
            "`span` は、最初のデコレータ、`@extern`、`export`、`implicit`、`fn` のうち、最初の字句から。`exported`、`implicit`、`extern` は、書いたとおり",
            || {
                let decorated = "@tag()\n@extern(\"lib/x.rs\") export fn a(): void;";
                let located = "@extern(\"lib/y.rs\") fn b(): void;";
                let exported = "export fn c(): void;";
                let implicit = "implicit fn d(): void;";
                let content = format!(
                    "decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\n/** 説明 */\n{decorated}\n/** 説明 */\n{located}\n/** 説明 */\n{exported}\n/** 説明 */\n{implicit}\n"
                );
                let got = ir(&content);
                let found: Vec<(Span, bool, bool, Option<&str>)> = ops(&got, "")
                    .iter()
                    .map(|op| (op.span.clone(), op.exported, op.implicit, op.extern_.as_deref()))
                    .collect();
                assert_eq!(
                    found,
                    [
                        (span_of(PATH, &content, decorated), true, false, Some("lib/x.rs")),
                        (span_of(PATH, &content, located), false, false, Some("lib/y.rs")),
                        (span_of(PATH, &content, exported), true, false, None),
                        (span_of(PATH, &content, implicit), false, true, None),
                    ]
                );
            },
        );
    t.case(
        "本体を書いた op の `span` は、本体の `}` まで",
        || {
            let op = "fn top(): void {\n  leaf();\n}";
            let content = format!("fn leaf(): void;\n{op}\n");
            let got = ir(&content);
            let found = ops(&got, "");
            assert_eq!(found[1].span, span_of(PATH, &content, op));
        },
    );
    t.case(
            "`returns`: 型の式は、その型。`never` は、`NeverType`。`void` と、書かないものは、持たない。指す先のない型は、代わり",
            || {
                let got = ir("namespace a {\n  model M { }\n  fn a(): M?;\n  fn b(): never;\n  fn c(): void;\n  fn d();\n  fn e(): Nope;\n}\n");
                let found: Vec<Option<Type>> = ops(&got, "a").iter().map(|op| op.returns.clone()).collect();
                assert_eq!(
                    found,
                    [
                        Some(optional_type(ref_type("a.M"))),
                        Some(Type::Never(NeverType {})),
                        None,
                        None,
                        Some(ref_type(MISSING_TYPE)),
                    ]
                );
            },
        );
    t.case(
            "`reads`: read は `NamedRead`、state は `DirectRead`、ほかは、代わり。節の順、書いた順で、中身の同じ要素は、最初の一つだけ",
            || {
                let got = ir("namespace b { state far: list<string>; }\nnamespace a {\n  model M { }\n  state rows: list<M>;\n  read fn byId(id: string): M? reads rows;\n  fn x(): void\n    reads byId, rows, Nope, M, b.far\n    reads a.rows, Gone, a.byId;\n  fn bare(): void;\n}\n");
                let found = ops(&got, "a");
                assert_eq!(
                    found[0].reads,
                    [
                        named_read("a.byId"),
                        ReadRef::Direct(DirectRead { state: "a.rows".to_string() }),
                        named_read(MISSING_READ),
                        ReadRef::Direct(DirectRead { state: "b.far".to_string() }),
                    ]
                );
                assert!(found[1].reads.is_empty());
            },
        );
    t.case(
            "`effects`: 効果は `NamedEffect`、名前だけの union は、メンバーの順に開き、効果でないメンバーは、代わり。`状態.操作` は `DirectEffect`。ほかは、代わり。中身の同じ要素も、寄せない",
            || {
                let got = ir("namespace b { state far: nullable<string>; }\nnamespace a {\n  model M { }\n  exception Gone;\n  state rows: list<M>;\n  effect fn add(m: M): effects rows.post;\n  effect fn drop(m: M): effects rows.delete;\n  union Writes { drop; Gone; Nope; add; }\n  fn x(): void\n    effects add, Writes, rows.put, add\n    effects b.far.post, a.rows.delete, rows.put;\n  fn y(): void effects Nope, M, rows, nope.post, M.put, rows.patch;\n  fn bare(): void;\n}\n");
                let found = ops(&got, "a");
                assert_eq!(
                    found[0].effects,
                    [
                        named_effect("a.add"),
                        named_effect("a.drop"),
                        named_effect(MISSING_EFFECT),
                        named_effect(MISSING_EFFECT),
                        named_effect("a.add"),
                        direct_effect("a.rows", Operation::Put),
                        named_effect("a.add"),
                        direct_effect("b.far", Operation::Post),
                        direct_effect("a.rows", Operation::Delete),
                        direct_effect("a.rows", Operation::Put),
                    ]
                );
                assert_eq!(found[1].effects, vec![named_effect(MISSING_EFFECT); 6]);
                assert!(found[2].effects.is_empty());
            },
        );
    t.case(
            "`effects`: 効果の名前の最後の要素が、操作の語でも、効果を指せば、`NamedEffect`",
            || {
                let got = ir("namespace a {\n  state rows: list<string>;\n  effect fn post(m: string): effects rows.post;\n  fn x(): void effects a.post;\n}\n");
                assert_eq!(ops(&got, "a")[0].effects, [named_effect("a.post")]);
            },
        );
    t.case(
            "`calls`: op は `OpCallee`、read は `ReadCallee`、効果は `EffectCallee`、ほかは、代わり。節の順、書いた順で、中身の同じ要素は、最初の一つだけ",
            || {
                let got = ir("namespace b { fn far(): void; }\nnamespace a {\n  model M { }\n  state rows: list<M>;\n  read fn byId(id: string): M? reads rows;\n  effect fn add(m: M): effects rows.post;\n  fn leaf(): void;\n  fn x(): void\n    calls leaf, byId, add, Nope, rows, b.far\n    calls a.leaf, M, a.add;\n  fn bare(): void;\n}\n");
                let found = ops(&got, "a");
                assert_eq!(
                    found[1].calls,
                    [
                        Callee::Op(OpCallee { op: "a.leaf".to_string() }),
                        Callee::Read(ReadCallee { read: "a.byId".to_string() }),
                        Callee::Effect(EffectCallee { effect: named_effect("a.add") }),
                        Callee::Op(OpCallee { op: MISSING_FN.to_string() }),
                        Callee::Op(OpCallee { op: "b.far".to_string() }),
                    ]
                );
                assert!(found[2].calls.is_empty());
            },
        );
    t.case(
            "`throws`: 節ごとに、一つ。`exceptions` は、名前だけの union を開き、例外でないものは、代わり。`relations` は、書いた語",
            || {
                let got = ir("namespace a {\n  exception E;\n  exception F;\n  union Both { F; Nope; E; }\n  model M { }\n  state rows: list<string>;\n  effect fn add(m: string): effects rows.post;\n  fn x(): void\n    throws E, Both prevents effects\n    throws M, Nope keeps effects\n    throws F\n    throws E keeps effects prevents effects\n    effects add;\n  fn bare(): void;\n  implicit fn hook(): void throws F;\n}\n");
                let found = ops(&got, "a");
                let clause = |exceptions: &[&str], relations: &[RelationKind]| ThrowsClause {
                    exceptions: exceptions.iter().map(|name| name.to_string()).collect(),
                    relations: relations.iter().map(|kind| Relation { kind: kind.clone() }).collect(),
                };
                assert_eq!(
                    found[0].throws,
                    [
                        clause(&["a.E", "a.F", MISSING_EXCEPTION, "a.E"], &[RelationKind::Prevents]),
                        clause(&[MISSING_EXCEPTION, MISSING_EXCEPTION], &[RelationKind::Keeps]),
                        clause(&["a.F"], &[]),
                        clause(&["a.E"], &[RelationKind::Keeps, RelationKind::Prevents]),
                    ]
                );
                assert!(found[1].throws.is_empty());
                assert_eq!(found[2].throws, [clause(&["a.F"], &[])]);
                assert!(found[2].reads.is_empty() && found[2].effects.is_empty());
                assert!(found[2].calls.is_empty());
            },
        );
    t.case(
            "同じ名前の宣言が、いくつもあれば、名前の指す宣言は、種類を問わず、先頭に書いたもの。頭に誤りのある宣言は、指さない",
            || {
                let got = ir("state rows: list<string>;\nmodel twin { }\nfn twin(): void;\nfn leaf(): void;\nread fn leaf(): string reads rows;\nfn broken() void;\nfn x(): void calls twin, leaf;\nfn y(): void calls broken;\nmodel late { }\nstate late: list<string>;\neffect fn late(): effects rows.post;\nexception late;\nstate early: list<string>;\nmodel early { }\neffect fn gone() effects rows.post;\nfn z(): void throws late reads late, early effects late, late.post, early.post, gone;\n");
                let found = ops(&got, "");
                assert_eq!(
                    found[2].calls,
                    [
                        Callee::Op(OpCallee { op: MISSING_FN.to_string() }),
                        Callee::Op(OpCallee { op: "leaf".to_string() }),
                    ]
                );
                assert_eq!(found[3].calls, [Callee::Op(OpCallee { op: MISSING_FN.to_string() })]);
                let z = found[4];
                assert_eq!(z.throws[0].exceptions, [MISSING_EXCEPTION]);
                assert_eq!(
                    z.reads,
                    [
                        named_read(MISSING_READ),
                        ReadRef::Direct(DirectRead { state: "early".to_string() }),
                    ]
                );
                assert_eq!(
                    z.effects,
                    [
                        named_effect(MISSING_EFFECT),
                        named_effect(MISSING_EFFECT),
                        direct_effect("early", Operation::Post),
                        named_effect(MISSING_EFFECT),
                    ]
                );
            },
        );
    t.case(
        "IR の並びは、ほかの種類の宣言と合わせて、書いた順",
        || {
            let got = ir(
                "fn a(): void;\nscalar S extends string;\nimplicit fn b(): void;\nmodel M { }\n",
            );
            assert_eq!(decl_names(&got, ""), ["a", "S", "b", "M"]);
        },
    );
    t.case(
        "語彙のファイルの宣言も入る。頭に誤りのある宣言は、入らない",
        || {
            let got = analyzed(
                &[(PATH, "fn x() void;\nfn y(): void;\n")],
                &[(HTTP, "implicit fn z(): void;\n")],
            )
            .program;
            assert_eq!(decl_names(&got, ""), ["y", "z"]);
        },
    );
    t.case(
            "`calls` に書いた、state の操作は、`DirectEffect` の `EffectCallee`。state でない宣言の先は、`$missing:fn`",
            || {
                let got = ir("namespace a {\n  model M { id: string; }\n  state rows: list<M>;\n  fn f(): calls rows.post, rows.delete, M.put;\n}\n");
                let direct = |operation| {
                    Callee::Effect(EffectCallee {
                        effect: direct_effect("a.rows", operation),
                    })
                };
                assert_eq!(
                    ops(&got, "a")[0].calls,
                    [
                        direct(Operation::Post),
                        direct(Operation::Delete),
                        Callee::Op(OpCallee {
                            op: "$missing:fn".to_string()
                        }),
                    ]
                );
            },
        );
}
