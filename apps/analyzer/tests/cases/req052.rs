//! `Requirement.ANALYZER_REQ52` のケース。

use super::*;

pub(super) fn analyzer_req52(t: &mut Suite) {
    t.case(
            "`name`、`span`（説明のコメントは、入らない）、`type`。`decorators` は、空で、`project` は、持たない",
            || {
                let ambient = "ambient limit: M?;";
                let content = format!(
                    "namespace a {{\n  model M {{ id: string; }}\n  /** 説明 */\n  {ambient}\n}}\n"
                );
                let got = ir(&content);
                assert_eq!(
                    ambients(&got, "a"),
                    [&Ambient {
                        name: "a.limit".to_string(),
                        description: Some(prose("説明", "説明")),
                        decorators: vec![],
                        span: span_of(PATH, &content, ambient),
                        project: None,
                        exported: false,
                        type_: optional_type(ref_type("a.M")),
                    }]
                );
            },
        );
    t.case(
        "`export ambient` は `exported` が真になり、`span` は `export` から始まる",
        || {
            let ambient = "export ambient SubmitButton: Element;";
            let content = format!(
                "namespace components {{\n  export ambient scalar Element;\n  {ambient}\n}}\n"
            );
            let got = ir(&content);
            let found = ambients(&got, "components");
            assert_eq!(found.len(), 1);
            assert!(found[0].exported);
            assert_eq!(found[0].span, span_of(PATH, &content, ambient));
        },
    );
    t.case(
        "デコレータを付けた宣言の `span` は、最初のデコレータから。`decorators` に適用が入る",
        || {
            let ambient = "@tag()\nambient label: string;";
            let content = format!("decorator tag for ambient;\n/** 説明 */\n{ambient}\n");
            let got = ir(&content);
            let found = ambients(&got, "");
            assert_eq!(found[0].span, span_of(PATH, &content, ambient));
            assert!(!found[0].exported);
            assert_eq!(found[0].decorators.len(), 1);
            assert_eq!(found[0].decorators[0].decorator, "tag");
        },
    );
    t.case("宣言のない名前の型は、代わり", || {
        let got = ir("ambient label: Nope[];\n");
        assert_eq!(
            ambients(&got, "")[0].type_,
            array_type(ref_type(MISSING_TYPE))
        );
    });
    t.case("IR の並びは、ほかの種類の宣言と合わせて、書いた順。`ambient` の scalar は、scalar", || {
            let got = ir("state s: single<string>;\nambient x: string;\nscalar S extends string;\nambient scalar E;\nambient y: E;\n");
            assert_eq!(decl_names(&got, ""), ["s", "x", "S", "E", "y"]);
            assert_eq!(ambients(&got, "").len(), 2);
        });
    t.case(
        "語彙のファイルの宣言も入る。頭に誤りのある宣言は、入らない",
        || {
            let got = analyzed(
                &[(PATH, "ambient x string;\nambient y: string;\n")],
                &[(HTTP, "ambient z: string;\n")],
            )
            .program;
            assert_eq!(decl_names(&got, ""), ["y", "z"]);
        },
    );
}
