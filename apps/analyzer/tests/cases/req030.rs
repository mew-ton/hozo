//! `Requirement.ANALYZER_REQ30` のケース。

use super::*;

pub(super) fn analyzer_req30(t: &mut Suite) {
    t.case(
            "`override` に付けたデコレータの適用は、元のフィールドの `decorators` の後ろに足す。`override` しないフィールドの `decorators` は、元のまま",
            || {
                let content = "namespace a {\n  decorator one(n: int) for field;\n  @hint\n  decorator two(n: string) for field;\n  model M {\n    @one(1) f: string;\n    @one(2) g: string;\n  }\n  model N extends M {\n    /** @a.two 3 */\n    @two(\"4\") override g: string;\n  }\n}\n";
                let got = clean_ir(content);
                let fields: Vec<(&str, Vec<String>)> = models(&got, "a")[1]
                    .fields
                    .iter()
                    .map(|field| (field.name.as_str(), bound(&field.decorators)))
                    .collect();
                assert_eq!(
                    fields,
                    [
                        ("f", vec!["a.one(n: 1)".to_string()]),
                        (
                            "g",
                            vec![
                                "a.one(n: 2)".to_string(),
                                "a.two(n: \"3\")".to_string(),
                                "a.two(n: \"4\")".to_string(),
                            ]
                        ),
                    ]
                );
                assert_eq!(
                    models(&got, "a")[1].fields[1].decorators[2].span,
                    span_of(PATH, content, "@two(\"4\")")
                );
            },
        );
    t.case(
            "フィールドだけの model: `name`、`span`、`exported`、`fields`。`index`、`extends`、`project`、`synthesizedFrom` は、持たない",
            || {
                let content = "decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\nnamespace a {\n  /** 説明 */\n  @tag()\n  export model M {\n    /** 説明 */\n    @tag() id: string;\n    name: Nope?;\n  }\n}\n";
                let got = ir(content);
                assert_eq!(
                    models(&got, "a"),
                    [&Model { uses: Vec::new(),
                        name: "a.M".to_string(),
                        description: Some(prose("説明", "説明")),
                        decorators: vec![tagged("tag", content, "@tag()\n  export model M")],
                        span: span_of(PATH, content, "@tag()\n  export model M {\n    /** 説明 */\n    @tag() id: string;\n    name: Nope?;\n  }"),
                        project: None,
                        exported: true,
                        fields: vec![
                            Field { description: Some(prose("説明", "説明")), decorators: vec![tagged("tag", content, "@tag() id: string;")], ..field("id", core_type(CoreName::String), span_of(PATH, content, "@tag() id: string;")) },
                            field("name", optional_type(ref_type(MISSING_TYPE)), span_of(PATH, content, "name: Nope?;")),
                        ],
                        index: None,
                        extends: None,
                        synthesized_from: None,
                    }]
                );
            },
        );
    t.case(
        "`span` は、`model` からも、`export` からも始まる。`exported` は、`export` を書いたか",
        || {
            let content = "/** 説明 */\nmodel M { }\n";
            let got = ir(content);
            assert_eq!(
                models(&got, "")[0].span,
                span_of(PATH, content, "model M { }")
            );
            assert!(!models(&got, "")[0].exported);
            let content = "/** 説明 */\nexport model N { }\n";
            let got = ir(content);
            assert_eq!(
                models(&got, "")[0].span,
                span_of(PATH, content, "export model N { }")
            );
            assert!(models(&got, "")[0].exported);
        },
    );
    t.case(
        "インデックスを書いた model: `index` を持ち、`fields` は、空。`span` は、`[` から `;` まで",
        || {
            let content = "scalar Key extends string;\nmodel M {\n  [name: Key]: Nope[];\n}\n";
            let got = ir(content);
            let found = models(&got, "")[0];
            assert!(found.fields.is_empty());
            assert_eq!(
                found.index,
                Some(ModelIndex {
                    name: "name".to_string(),
                    key: ref_type("Key"),
                    value: array_type(ref_type(MISSING_TYPE)),
                    span: span_of(PATH, content, "[name: Key]: Nope[];"),
                })
            );
        },
    );
    t.case(
            "継承した model: 元の `fields` を写し、本体のフィールドを、後ろに足す。`extends.base` は、元の model の `name`",
            || {
                let content = "namespace a {\n  model B { id: string; name: int; }\n}\nmodel D extends a.B { extra: boolean; }\nmodel E extends D { more: float; }\n";
                let got = ir(content);
                let found = models(&got, "");
                assert_eq!(
                    found[0].fields,
                    [
                        field("id", core_type(CoreName::String), span_of(PATH, content, "id: string;")),
                        field("name", core_type(CoreName::Int), span_of(PATH, content, "name: int;")),
                        field("extra", core_type(CoreName::Boolean), span_of(PATH, content, "extra: boolean;")),
                    ]
                );
                assert_eq!(found[0].extends, Some(extends("a.B", &[], &[])));
                assert_eq!(field_names(found[1]), ["id", "name", "extra", "more"]);
                assert_eq!(found[1].extends, Some(extends("D", &[], &[])));
            },
        );
    t.case(
        "元の model が、後ろに書いてあっても、別のファイルでも、語彙でも、受け継ぐ",
        || {
            let got = analyzed(
                &[
                    (
                        PATH,
                        "model D extends B { d: int; }\nmodel B extends other.C { b: int; }\n",
                    ),
                    (
                        "spec/b.hozo",
                        "namespace other { model C extends http.V { c: int; } }\n",
                    ),
                ],
                &[(HTTP, "namespace http { model V { v: int; } }\n")],
            );
            assert_eq!(got.diagnostics, []);
            assert_eq!(
                field_names(models(&got.program, "")[0]),
                ["v", "c", "b", "d"]
            );
        },
    );
    t.case(
            "`override f: never` は、`f` を除き、`removed` に入れる",
            || {
                let got = ir("model B { id: string; hash: string; salt: string; }\nmodel D extends B { override salt: never; x: int; override id: never; }\n");
                let found = models(&got, "")[1];
                assert_eq!(field_names(found), ["hash", "x"]);
                assert_eq!(found.extends, Some(extends("B", &["salt", "id"], &[])));
            },
        );
    t.case(
            "ほかの `override` は、`span` を替え、型を書いていれば、`type` も、説明のコメントを付けていれば、`description` も替え、`overridden` に入れる。並びの場所は、元のまま",
            || {
                let content = "decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\nscalar Email extends string;\nmodel B { id: string; email: string; name: string; }\nmodel D extends B {\n  /** 説明 */\n  override name: Email;\n  @tag() override id;\n}\n";
                let got = ir(content);
                let found = models(&got, "")[1];
                assert_eq!(
                    found.fields,
                    [
                        Field { decorators: vec![tagged("tag", content, "@tag() override id;")], ..field("id", core_type(CoreName::String), span_of(PATH, content, "@tag() override id;")) },
                        field("email", core_type(CoreName::String), span_of(PATH, content, "email: string;")),
                        Field { description: Some(prose("説明", "説明")), ..field("name", ref_type("Email"), span_of(PATH, content, "override name: Email;")) },
                    ]
                );
                assert_eq!(found.extends, Some(extends("B", &[], &["name", "id"])));
            },
        );
    t.case(
            "元の model がなくしたフィールドは、受け継がない。同じ名前のフィールドを、足せる",
            || {
                let got = analyzed(
                    &[(PATH, "model B { id: string; hash: string; }\nmodel Q extends B { override hash: never; }\nmodel R extends Q { hash: int; }\n")],
                    &[],
                );
                assert_eq!(got.diagnostics, []);
                let found = models(&got.program, "")[2];
                assert_eq!(
                    found.fields.iter().map(|f| (f.name.as_str(), &f.type_)).collect::<Vec<_>>(),
                    [("id", &core_type(CoreName::String)), ("hash", &core_type(CoreName::Int))]
                );
            },
        );
    t.case(
            "並びにない名前の `override` と、同じ名前への二度目からの `override` は、当てない",
            || {
                let got = ir("model B { id: string; hash: string; }\nmodel D extends B {\n  x: int;\n  override nope: never;\n  override x: never;\n  override id: int;\n  override id: never;\n  override hash: never;\n  override hash: int;\n}\n");
                let found = models(&got, "")[1];
                assert_eq!(
                    found.fields.iter().map(|f| (f.name.as_str(), &f.type_)).collect::<Vec<_>>(),
                    [("id", &core_type(CoreName::Int)), ("x", &core_type(CoreName::Int))]
                );
                assert_eq!(found.extends, Some(extends("B", &["hash"], &["id"])));
            },
        );
    t.case(
            "元の model の `fields` にある名前のフィールドは、足さない。同じ本体でなくした名前でも、足さない",
            || {
                let got = ir("model B { id: string; hash: string; }\nmodel D extends B { id: int; override hash: never; hash: int; x: int; }\n");
                let found = models(&got, "")[1];
                assert_eq!(
                    found.fields.iter().map(|f| (f.name.as_str(), &f.type_)).collect::<Vec<_>>(),
                    [("id", &core_type(CoreName::String)), ("x", &core_type(CoreName::Int))]
                );
            },
        );
    t.case(
            "`extends` の先が、model を一つ指さない名前: `base` は `$missing:model`。本体のフィールドだけを並べ、`override` は、関わらない",
            || {
                let content = "scalar S extends string;\nexception B(;\nnamespace n { }\nmodel A extends Nope { a: int; override y: never; }\nmodel C extends S { c: int; }\nmodel D extends B { d: int; }\nmodel E extends n { e: int; }\n";
                let got = analyzed(&[(PATH, content)], &[]);
                assert_eq!(codes(&got.diagnostics), [SYN, MISSING, REJECTED]);
                for (found, name) in models(&got.program, "").into_iter().zip(["a", "c", "d", "e"]) {
                    assert_eq!(found.extends, Some(extends("$missing:model", &[], &[])));
                    assert_eq!(field_names(found), [name]);
                }
            },
        );
    t.case(
            "継承が循環する model と、インデックスを書いた model を元にした model: `base` は、元の `name`。本体のフィールドだけを並べ、`override` は、関わらない。`extends` を書かない model も、同じ",
            || {
                let got = ir("model S extends T { s: int; override t: never; }\nmodel T extends S { t: int; }\nmodel Tail extends S { tail: int; }\nmodel Attrs { [k: string]: int; }\nmodel More extends Attrs { more: int; override k: never; }\nmodel Plain { id: string; override id: never; }\n");
                let found = models(&got, "");
                assert_eq!(field_names(found[0]), ["s"]);
                assert_eq!(found[0].extends, Some(extends("T", &[], &[])));
                assert_eq!(field_names(found[1]), ["t"]);
                assert_eq!(field_names(found[2]), ["s", "tail"]);
                assert_eq!(field_names(found[4]), ["more"]);
                assert_eq!(found[4].extends, Some(extends("Attrs", &[], &[])));
                assert_eq!(field_names(found[5]), ["id"]);
                assert_eq!(found[5].extends, None);
            },
        );
    t.case(
            "同じ名前の model の、後ろのものは、名前の指す先にならない",
            || {
                let got = ir("model B { first: int; }\nmodel B { second: int; }\nmodel D extends B { d: int; }\n");
                assert_eq!(field_names(models(&got, "")[2]), ["first", "d"]);
            },
        );
}
