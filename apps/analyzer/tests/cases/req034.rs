//! `Requirement.ANALYZER_REQ34` のケース。

use super::*;

pub(super) fn analyzer_req34(t: &mut Suite) {
    t.case(
            "アームを持つ union: `name`、`span`、`exported`、`variant`、`arms`。`members` は、空で、`project` は、持たない。その場で書いた model は、union のすぐ後ろ",
            || {
                let union = "@tag()\n  export union Page {\n    /** 説明 */\n    Ready: M;\n    Empty: { x: M; override y: never; };\n    Many: Nope[];\n  }";
                let content = format!("decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\nnamespace a {{\n  model M {{ id: string; }}\n  /** 説明 */\n  {union}\n}}\n");
                let got = ir(&content);
                let space = got.namespaces.iter().find(|space| space.name == "a").expect("namespace a");
                assert_eq!(
                    space.decls[1..],
                    [
                        Decl::Union(Union { uses: Vec::new(),
                            name: "a.Page".to_string(),
                            description: Some(prose("説明", "説明")),
                            decorators: vec![tagged("tag", &content, union)],
                            span: span_of(PATH, &content, union),
                            project: None,
                            exported: true,
                            variant: UnionVariant::Arms,
                            arms: vec![
                                UnionArm { description: Some(prose("説明", "説明")), ..arm("Ready", ref_type("a.M"), span_of(PATH, &content, "Ready: M;")) },
                                arm("Empty", ref_type("a.Page.Empty"), span_of(PATH, &content, "Empty: { x: M; override y: never; };")),
                                arm("Many", array_type(ref_type(MISSING_TYPE)), span_of(PATH, &content, "Many: Nope[];")),
                            ],
                            members: vec![],
                        }),
                        Decl::Model(Model { uses: Vec::new(),
                            name: "a.Page.Empty".to_string(),
                            description: None,
                            decorators: vec![],
                            span: span_of(PATH, &content, "{ x: M; override y: never; }"),
                            project: None,
                            exported: false,
                            fields: vec![field("x", ref_type("a.M"), span_of(PATH, &content, "x: M;"))],
                            index: None,
                            extends: None,
                            synthesized_from: Some("a.Page".to_string()),
                        }),
                    ]
                );
            },
        );
    t.case(
        "`span` は、`union` からも、`export` からも始まる。`exported` は、`export` を書いたか",
        || {
            let content = "/** 説明 */\nunion U { A: string; }\n";
            let got = ir(content);
            assert_eq!(
                unions(&got, "")[0].span,
                span_of(PATH, content, "union U { A: string; }")
            );
            assert!(!unions(&got, "")[0].exported);
            let content = "/** 説明 */\nexport union U { A: string; }\n";
            let got = ir(content);
            assert_eq!(
                unions(&got, "")[0].span,
                span_of(PATH, content, "export union U { A: string; }")
            );
            assert!(unions(&got, "")[0].exported);
        },
    );
    t.case("語彙のファイルの union は、入る", || {
        let got = analyzed(
            &[(PATH, "union U { A: string; }\n")],
            &[(HTTP, "namespace http { union V { A: string; } }\n")],
        );
        assert_eq!(got.diagnostics, []);
        assert_eq!(decl_names(&got.program, ""), ["U"]);
        assert_eq!(decl_names(&got.program, "http"), ["http.V"]);
    });
    t.case(
        "名前だけのメンバーが混ざった union: `arms` は、型を持つメンバーだけ。`members` は、空",
        || {
            let got = ir("exception E;\nunion Mixed { Ready: string; E; Other: int; }\n");
            let found = unions(&got, "")[0];
            let names: Vec<&str> = found.arms.iter().map(|arm| arm.name.as_str()).collect();
            assert_eq!(names, ["Ready", "Other"]);
            assert!(found.members.is_empty());
        },
    );
    t.case(
            "その場で書いた model は、union のすぐ後ろに、アームの順に入る。同じ名前のアームは、どちらも入る",
            || {
                let got = ir("union U { A: { a: int; }; B: string; C: { c: int; }; A: { again: int; }; }\nmodel Next { }\n");
                assert_eq!(decl_names(&got, ""), ["U", "U.A", "U.C", "U.A", "Next"]);
                let names: Vec<&str> = unions(&got, "")[0].arms.iter().map(|arm| arm.name.as_str()).collect();
                assert_eq!(names, ["A", "B", "C", "A"]);
                let found = models(&got, "");
                assert_eq!(field_names(found[0]), ["a"]);
                assert_eq!(field_names(found[2]), ["again"]);
            },
        );
}
