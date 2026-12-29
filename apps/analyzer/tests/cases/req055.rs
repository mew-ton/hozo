//! `Requirement.ANALYZER_REQ55` のケース。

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
