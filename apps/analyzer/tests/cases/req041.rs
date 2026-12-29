//! `Requirement.ANALYZER_REQ41` のケース。

use super::*;

pub(super) fn analyzer_req41(t: &mut Suite) {
    t.case(
            "exception: `name`、`span`、`exported`、`params`、`shape`。`project` は、持たない",
            || {
                let exception = "@tag()\n  export exception Gone(@tag() id: string, rest: Nope[]): M { return { id: id }; }";
                let content = format!("decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\nnamespace a {{\n  model M {{ id: string; }}\n  /** 説明 */\n  {exception}\n}}\n");
                let got = ir(&content);
                assert_eq!(
                    exceptions(&got, "a"),
                    [&Exception { uses: Vec::new(),
                        name: "a.Gone".to_string(),
                        description: Some(prose("説明", "説明")),
                        decorators: vec![tagged("tag", &content, exception)],
                        span: span_of(PATH, &content, exception),
                        project: None,
                        exported: true,
                        params: vec![
                            OpParam {
                                name: "id".to_string(),
                                type_: core_type(CoreName::String),
                                decorators: vec![tagged("tag", &content, "@tag() id: string")],
                                span: span_of(PATH, &content, "@tag() id: string"),
                            },
                            OpParam {
                                name: "rest".to_string(),
                                type_: array_type(ref_type(MISSING_TYPE)),
                                decorators: vec![],
                                span: span_of(PATH, &content, "rest: Nope[]"),
                            },
                        ],
                        shape: Some("a.M".to_string()),
                        body: exceptions(&got, "a")[0].body.clone(),
                    }]
                );
            },
        );
    t.case(
            "引数も形もない exception: `span` は、`exception` から `;` まで。`params` は、空で、`shape` は、持たない。`exported` は、偽",
            || {
                let content = "/** 説明 */\nexception Plain;\n";
                let got = ir(content);
                let found = exceptions(&got, "");
                assert_eq!(found.len(), 1, "{found:?}");
                assert_eq!(found[0].span, span_of(PATH, content, "exception Plain;"));
                assert!(found[0].params.is_empty());
                assert_eq!(found[0].shape, None);
                assert!(!found[0].exported);
            },
        );
    let shapes: [(&str, &str); 11] = [
        ("M", "M"),
        ("n.M", "n.M"),
        ("S", MISSING_MODEL),
        ("U", MISSING_MODEL),
        ("string", MISSING_MODEL),
        ("Nope", MISSING_MODEL),
        ("M?", MISSING_MODEL),
        ("single<M>", MISSING_MODEL),
        ("M[]", MISSING_MODEL),
        ("\"x\"", MISSING_MODEL),
        ("M on K.A", MISSING_MODEL),
    ];
    for (written, shape) in shapes {
        t.case(&format!("`shape`: exception X: {written}"), || {
                let got = ir(&format!("model M {{ }}\nclassify K of M {{ A; B; }}\nscalar S extends string;\nunion U {{ A: M; }}\nnamespace n {{ model M {{ }} }}\nexception X: {written} {{ return {{ }}; }}\n"));
                let found = exceptions(&got, "");
                assert_eq!(found.len(), 1, "{found:?}");
                assert_eq!(found[0].shape.as_deref(), Some(shape));
            });
    }
    t.case(
            "同じ名前の宣言が、いくつもあれば、形の名前の指す宣言は、先頭に書いたもの",
            || {
                let got = ir("union M { A: int; }\nmodel M { }\nexception X: M { return { }; }\nmodel N { }\nunion N { A: int; }\nexception Y: N { return { }; }\n");
                let found = exceptions(&got, "");
                assert_eq!(found[0].shape.as_deref(), Some(MISSING_MODEL));
                assert_eq!(found[1].shape.as_deref(), Some("N"));
            },
        );
    t.case(
        "語彙のファイルの exception も、IR に入る",
        || {
            let got = analyzed(
                &[(PATH, "exception Own;\n")],
                &[(HTTP, "namespace http { exception Refused(code: int); }\n")],
            );
            assert_eq!(got.diagnostics, []);
            assert_eq!(decl_names(&got.program, ""), ["Own"]);
            assert_eq!(decl_names(&got.program, "http"), ["http.Refused"]);
            assert_eq!(exceptions(&got.program, "http")[0].span.file, HTTP);
        },
    );
}
