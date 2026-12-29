//! `Requirement.ANALYZER_REQ30` から `Requirement.ANALYZER_REQ36` までのケース。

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

pub(super) fn analyzer_req31(t: &mut Suite) {
    t.case(
            "`extends` を二つ以上辿った先が、代わりに写る model も、`override` を診断にしない",
            || {
                assert_eq!(marked("namespace a {\n  model D extends Lost { extra: int; }\n  model Deep extends D { override id: string; }\n}\n"), marks(&[("RES_REQ1", "Lost")]));
            },
        );
    t.case(
            "`extends` を辿ると、自分に戻る model: 循環の中の model それぞれが、TYPE_REQ10。位置は、`extends` の先の名前",
            || {
                assert_diagnostics(
                    "namespace a {\n  model S extends T { }\n  model T extends a.S { }\n  model Self extends Self { }\n  model C1 extends C2 { }\n  model C2 extends C3 { }\n  model C3 extends C1 { }\n}\n",
                    &[
                        spans(INHERIT, 2, 19, 1),
                        spans(INHERIT, 3, 19, 3),
                        spans(INHERIT, 4, 22, 4),
                        spans(INHERIT, 5, 20, 2),
                        spans(INHERIT, 6, 20, 2),
                        spans(INHERIT, 7, 20, 2),
                    ],
                );
            },
        );
    t.case(
            "循環の中の model を元にした、循環の外の model は、誤りでない。循環の中の model の `override` は、診断にしない",
            || {
                assert_diagnostics(
                    "model S extends T { override id: never; }\nmodel T extends S { override id: never; }\nmodel Tail extends S { extra: string; }\nmodel Tail2 extends Tail { override extra: never; }\n",
                    &[spans(INHERIT, 1, 17, 1), spans(INHERIT, 2, 17, 1)],
                );
            },
        );
    t.case(
            "`extends` の先が、インデックスを書いた model: 位置は、`extends` の先の名前。その model の `override` は、診断にしない",
            || {
                assert_diagnostics(
                    "model Attrs { [name: string]: string; }\nmodel More extends Attrs { extra: string; override name: never; }\n",
                    &[spans(INHERIT, 2, 20, 5)],
                );
            },
        );
    t.case(
            "`extends` を書かない model の `override`: 位置は、`override` したフィールドの名前",
            || {
                assert_diagnostics(
                    "decorator mark for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\nmodel Plain {\n  id: string;\n  @mark() override id;\n  override nope: never;\n}\n",
                    &[spans(INHERIT, 4, 20, 2), spans(INHERIT, 5, 12, 4)],
                );
            },
        );
    t.case(
            "union のアームに、その場で書いた model の `override`",
            || {
                assert_diagnostics(
                    "union U {\n  Arm: {\n    x: string;\n    override x: never;\n  };\n  Other: { override y: string; };\n  Plain: string;\n}\n",
                    &[spans(INHERIT, 4, 14, 1), spans(INHERIT, 6, 21, 1)],
                );
            },
        );
    t.case(
            "元の model の `fields` にない名前の `override`: 元がなくしたフィールド、本体で足したフィールドを含む",
            || {
                assert_diagnostics(
                    "model User { id: string; hash: string; }\nmodel P extends User { override nope: never; }\nmodel Q extends User { override hash: never; }\nmodel R extends Q { override hash: never; }\nmodel S extends User {\n  extra: string;\n  override extra: never;\n}\n",
                    &[
                        spans(INHERIT, 2, 33, 4),
                        spans(INHERIT, 4, 30, 4),
                        spans(INHERIT, 7, 12, 5),
                    ],
                );
            },
        );
    t.case(
            "元の model の `fields` にある名前の `override` は、TYPE_REQ10 でない: 受け継いだフィールド、二度目の `override`（TYPE_REQ15）を含む",
            || {
                assert_diagnostics(
                    "model User { id: string; hash: string; }\nmodel Q extends User { override hash: never; extra: int; }\nmodel R extends Q { override id: never; override extra: never; override id: never; }\nmodel Admin extends User { }\n",
                    &[spans(SHAPE, 3, 73, 2)],
                );
            },
        );
    t.case(
            "`extends` の先が、代わりに写る model の `override` は、診断にしない",
            || {
                let got = parse_with(
                    &[(PATH, "scalar S extends string;\nmodel A extends Nope { override y: never; }\nmodel C extends S { override y: never; }\n")],
                    &[],
                );
                assert_eq!(codes(&got), [MISSING, REJECTED]);
            },
        );
    t.case(
            "語彙のファイルの model も、見る。診断の並びは、scalar の元の診断の後ろで、ファイルの順と、宣言の順",
            || {
                let got = parse_with(
                    &[
                        (PATH, "namespace a { model X { override x: never; } }\nmodel Y { override y: never; }\nmodel W { override w: never; }\nunion U { Arm: { override u: never; }; }\nscalar L extends string[];\n"),
                        ("spec/b.hozo", "model Z extends Z { }\n"),
                    ],
                    &[(HTTP, "namespace http { model V { override v: never; } }\n")],
                );
                let found: Vec<(&str, Option<&str>, i64)> = got
                    .iter()
                    .map(|d| (d.code.as_str(), d.file.as_deref(), d.range.as_ref().expect("a range").start.line))
                    .collect();
                assert_eq!(
                    found,
                    [
                        (BASE, Some(PATH), 5),
                        (INHERIT, Some(PATH), 2),
                        (INHERIT, Some(PATH), 3),
                        (INHERIT, Some(PATH), 4),
                        (INHERIT, Some(PATH), 1),
                        (INHERIT, Some("spec/b.hozo"), 1),
                        (INHERIT, Some(HTTP), 1),
                    ]
                );
            },
        );
    t.case(
        "診断は、重さが error で、メッセージを持つ",
        || {
            let got = parse_with(&[(PATH, "model M { override x: never; }\n")], &[]);
            assert_eq!(got.len(), 1, "{got:?}");
            assert_eq!(got[0].severity, Severity::Error);
            assert_eq!(got[0].code, INHERIT);
            assert!(!got[0].message.is_empty());
        },
    );
}

pub(super) fn analyzer_req32(t: &mut Suite) {
    t.case(
            "キーの型が、`string` か、元を辿ると `string` に着く scalar なら、誤りでない",
            || {
                assert_diagnostics(
                    "scalar Key extends string;\nscalar Sub extends Key;\nnamespace n { scalar Far extends Sub; }\nmodel A { [k: string]: int; }\nmodel B { [k: Key]: int?; }\nmodel C { [k: n.Far]: int; }\n",
                    &[],
                );
            },
        );
    t.case(
            "`string` でない核の型、`string` に着かない scalar、scalar でない宣言、名前だけでない型の式は、TYPE_REQ11。位置は、キーの型の式の、最初の字句",
            || {
                assert_diagnostics(
                    "scalar Num extends int;\nscalar Sub extends Num;\nambient scalar Amb;\nmodel M { id: string; }\nmodel A { [k: int]: int; }\nmodel B { [k: Sub]: int; }\nmodel C { [k: Amb]: int; }\nmodel D { [k: M]: int; }\nmodel E { [k: string?]: int; }\nmodel F { [k: list<string>]: int; }\nmodel G { [k: \"a\"]: int; }\n",
                    &[
                        spans(KEY, 5, 15, 3),
                        spans(KEY, 6, 15, 3),
                        spans(KEY, 7, 15, 3),
                        spans(KEY, 8, 15, 1),
                        spans(KEY, 9, 15, 6),
                        spans(KEY, 10, 15, 4),
                        spans(KEY, 11, 15, 3),
                    ],
                );
            },
        );
    t.case(
            "辿った先が、循環か、名前だけでない型の式か、`ambient` の scalar なら、TYPE_REQ11",
            || {
                let got = parse_with(
                    &[(PATH, "scalar X1 extends X2;\nscalar X2 extends X1;\nscalar Y extends string[];\nscalar Y2 extends Y;\nambient scalar Amb extends string;\nmodel A { [k: X1]: int; }\nmodel B { [k: Y2]: int; }\nmodel C { [k: Amb]: int; }\n")],
                    &[],
                );
                assert_eq!(codes(&got), [BASE, BASE, BASE, KEY, KEY, KEY]);
            },
        );
    t.case(
            "キーの型か、辿った先が、代わりに写る名前なら、診断にしない",
            || {
                let got = parse_with(
                    &[(PATH, "scalar Z extends Nope;\nscalar Z2 extends Z;\nmodel A { [k: Gone]: int; }\nmodel B { [k: Z2]: int; }\n")],
                    &[],
                );
                assert_eq!(codes(&got), [MISSING, MISSING]);
            },
        );
    t.case(
        "語彙のファイルの model も、見る。診断の並びは、model の継承の診断の後ろ",
        || {
            let got = parse_with(
                &[(
                    PATH,
                    "model A { [k: int]: int; }\nmodel B { override x: never; }\n",
                )],
                &[(HTTP, "namespace http { model V { [k: int]: int; } }\n")],
            );
            let found: Vec<(&str, Option<&str>)> = got
                .iter()
                .map(|d| (d.code.as_str(), d.file.as_deref()))
                .collect();
            assert_eq!(
                found,
                [(INHERIT, Some(PATH)), (KEY, Some(PATH)), (KEY, Some(HTTP))]
            );
            assert_eq!(got[1].severity, Severity::Error);
            assert!(!got[1].message.is_empty());
        },
    );
}

pub(super) fn analyzer_req33(t: &mut Suite) {
    t.case(
            "元の model の `fields` にある名前のフィールド: 位置は、フィールドの名前。元が受け継いだフィールドも、元のフィールド",
            || {
                assert_diagnostics(
                    "model User { id: string; name: string; hash: string; }\nmodel P extends User {\n  hash: string;\n}\nmodel Q extends User {\n  name: int;\n  extra: string;\n}\nmodel R extends Q {\n  id: string;\n  extra: string;\n}\n",
                    &[
                        spans(ADDED, 3, 3, 4),
                        spans(ADDED, 6, 3, 4),
                        spans(ADDED, 10, 3, 2),
                        spans(ADDED, 11, 3, 5),
                    ],
                );
            },
        );
    t.case("同じ本体の `override` でなくした名前でも、誤り", || {
            assert_diagnostics(
                "model User { id: string; hash: string; }\nmodel S extends User {\n  override hash: never;\n  hash: int;\n}\n",
                &[spans(ADDED, 4, 3, 4)],
            );
        });
    t.case(
            "元の model がなくしたフィールドと同じ名前、元にない名前は、誤りでない",
            || {
                assert_diagnostics(
                    "model User { id: string; hash: string; }\nmodel Q extends User { override hash: never; }\nmodel Again extends Q { hash: int; other: int; }\n",
                    &[],
                );
            },
        );
    t.case(
            "受け継ぐフィールドと、畳んだ名前の同じフィールド: RES_REQ12。位置は、フィールドの名前。元が受け継いだフィールドと、元が足したフィールドも、受け継ぐ。フィールド一つに、一つ",
            || {
                assert_eq!(
                    marked("model Base { createdAt: string; id: string; }\nmodel D extends Base {\n  created_at: string;\n  ID: int;\n  other: int;\n}\nmodel Root { rootKey: int; }\nmodel Mid extends Root { }\nmodel Leaf extends Mid {\n  root_key: int;\n}\nmodel E extends D {\n  CREATEDAT: string;\n  Other: int;\n}\n"),
                    marks(&[("RES_REQ12", "created_at"), ("RES_REQ12", "ID"), ("RES_REQ12", "root_key"), ("RES_REQ12", "CREATEDAT"), ("RES_REQ12", "Other")]),
                );
            },
        );
    t.case(
            "同じ本体の `override … : never` でなくした名前とは、重ならない。型を変えた `override` の名前とは、重なる。元の model がなくした名前とも、重ならない",
            || {
                assert_eq!(
                    marked("model Base { createdAt: string; id: string; hash: string; tag: int; }\nmodel D extends Base {\n  override createdAt: never;\n  override tag: never;\n  created_at: string;\n  @x override id: string;\n  Id: int;\n}\nmodel E extends D { CreatedAt: int; HASH: int; TAG: int; }\ndecorator x() for field;\n"),
                    marks(&[("RES_REQ12", "Id"), ("RES_REQ12", "CreatedAt"), ("RES_REQ12", "HASH")]),
                );
            },
        );
    t.case(
            "元の model の `fields` にある名前は、TYPE_REQ13 だけ。同じ本体のフィールドどうしの重なり（ANALYZER_REQ20）とは、別に出る",
            || {
                assert_eq!(
                    marked("model Base { id: string; name: string; }\nmodel D extends Base {\n  id: int;\n  Name: int;\n  NAME: int;\n}\n"),
                    marks(&[("RES_REQ12", "NAME"), ("TYPE_REQ13", "id"), ("RES_REQ12", "Name"), ("RES_REQ12", "NAME")]),
                );
            },
        );
    t.case(
            "元のフィールドを受け継がない model のフィールドは、診断にしない",
            || {
                let got = parse_with(
                    &[(PATH, "model S extends T { id: int; }\nmodel T extends S { id: int; }\nmodel Attrs { [k: string]: int; }\nmodel More extends Attrs { k: int; }\nmodel A extends Nope { id: int; }\n")],
                    &[],
                );
                assert_eq!(codes(&got), [MISSING, INHERIT, INHERIT, INHERIT]);
            },
        );
    t.case(
            "語彙のファイルの model も、見る。診断の並びは、インデックスのキーの診断の後ろ",
            || {
                let got = parse_with(
                    &[(PATH, "model B { id: int; }\nmodel D extends B { id: int; }\nmodel K { [k: int]: int; }\n")],
                    &[(HTTP, "namespace http { model V { v: int; } model W extends V { v: int; } }\n")],
                );
                let found: Vec<(&str, Option<&str>)> =
                    got.iter().map(|d| (d.code.as_str(), d.file.as_deref())).collect();
                assert_eq!(found, [(KEY, Some(PATH)), (ADDED, Some(PATH)), (ADDED, Some(HTTP))]);
                assert_eq!(got[1].severity, Severity::Error);
                assert!(!got[1].message.is_empty());
            },
        );
}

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

pub(super) fn analyzer_req35(t: &mut Suite) {
    t.case(
            "同じ名前のアームが、前にあるアーム: 位置は、そのアームの名前。後ろのアームそれぞれが、診断",
            || {
                assert_diagnostics(
                    "union Dup {\n  Ready: string;\n  Ready: int;\n  Other: int;\n  Ready: { x: int; };\n}\n",
                    &[spans(MEMBER, 3, 3, 5), spans(MEMBER, 5, 3, 5)],
                );
            },
        );
    t.case(
            "アームと、名前だけのメンバーが、混ざる union: 位置は、union の名前。名前だけのメンバーが、自分を指しても、循環にしない",
            || {
                assert_diagnostics(
                    "exception E;\nunion Mixed {\n  Ready: string;\n  E;\n  Mixed;\n}\n",
                    &[spans(MEMBER, 2, 7, 5)],
                );
            },
        );
    t.case(
            "名前だけの union の、メンバーを辿った先に、例外と効果の、両方がある: 位置は、union の名前",
            || {
                assert_diagnostics(
                    "model M { id: string; }\nexception E;\nstate s: list<M>;\neffect fn e(): effects s.post;\nunion Mix { E; e; }\nunion ExcOnly { E; }\nunion Deep { ExcOnly; e; }\nunion Fine { ExcOnly; E; }\nunion Effs { e; e; }\nunion Empty { }\n",
                    &[spans(MEMBER, 5, 7, 3), spans(MEMBER, 7, 7, 4)],
                );
            },
        );
    t.case(
            "メンバーを辿ると、自分に戻るメンバー: 循環の中の union それぞれが、診断。位置は、そのメンバーの名前。循環の外の union は、誤りでない",
            || {
                assert_diagnostics(
                    "exception E;\nunion A { B; E; }\nunion B { A; }\nunion Self { Self; }\nunion Out { A; }\nnamespace n {\n  union C1 { C2; }\n  union C2 { n.C3; }\n  union C3 { C1; E; }\n}\n",
                    &[
                        spans(MEMBER, 2, 11, 1),
                        spans(MEMBER, 3, 11, 1),
                        spans(MEMBER, 4, 14, 4),
                        spans(MEMBER, 7, 14, 2),
                        spans(MEMBER, 8, 14, 4),
                        spans(MEMBER, 9, 14, 2),
                    ],
                );
            },
        );
    t.case(
            "循環を辿っても、例外と効果は、数える",
            || {
                assert_diagnostics(
                    "model M { id: string; }\nexception E;\nstate s: list<M>;\neffect fn e(): effects s.post;\nunion A { B; E; }\nunion B { A; e; }\nunion Out { A; }\n",
                    &[
                        spans(MEMBER, 5, 7, 1),
                        spans(MEMBER, 5, 11, 1),
                        spans(MEMBER, 6, 7, 1),
                        spans(MEMBER, 6, 11, 1),
                        spans(MEMBER, 7, 7, 3),
                    ],
                );
            },
        );
    t.case(
            "一つの union の中は、アームの名前、union の名前、メンバーの名前の順",
            || {
                let got = parse_with(
                    &[(PATH, "model M { id: string; }\nexception E;\nstate s: list<M>;\neffect fn e(): effects s.post;\nunion U { A: string; E; A: int; }\nunion\n  Loop { Loop; E; e; }\n")],
                    &[],
                );
                let found: Vec<(i64, i64)> = got
                    .iter()
                    .map(|d| {
                        let start = &d.range.as_ref().expect("a range").start;
                        (start.line, start.col)
                    })
                    .collect();
                assert_eq!(codes(&got), [MEMBER, MEMBER, MEMBER, MEMBER]);
                assert_eq!(found, [(5, 25), (5, 7), (7, 3), (7, 10)]);
            },
        );
    t.case(
            "同じ名前の宣言が、いくつもあれば、メンバーが指すのは、先頭に書いたもの",
            || {
                let got = parse_with(
                    &[(PATH, "model M { id: string; }\nexception E;\nstate s: list<M>;\neffect fn e(): effects s.post;\nunion U { E; }\nunion U { e; }\nunion V { U; e; }\nunion W { U; E; }\n")],
                    &[],
                );
                assert_eq!(codes(&got), [DUP, MEMBER]);
                assert_eq!(got[1].range.as_ref().expect("a range").start.line, 7);
            },
        );
    t.case(
            "指す宣言が決まらないメンバーと、例外でも、効果でも、名前だけの union でもない宣言を指すメンバーは、辿らず、例外にも、効果にも、数えない",
            || {
                let got = parse_with(
                    &[(PATH, "model M { id: string; }\nexception E;\nstate s: list<M>;\neffect fn e(): effects s.post;\nunion Arms { A: string; }\nunion Gone { Nope; e; }\nunion Rejected { Arms; M; E; }\nunion Both { Nope; E; e; }\nunion Armed { A: string; Back; }\nunion Back { Armed; }\n")],
                    &[],
                );
                assert_eq!(codes(&got), [MISSING, MISSING, REJECTED, REJECTED, REJECTED, MEMBER, MEMBER]);
                let members: Vec<i64> = got
                    .iter()
                    .filter(|d| d.code == MEMBER)
                    .map(|d| d.range.as_ref().expect("a range").start.line)
                    .collect();
                assert_eq!(members, [8, 9]);
            },
        );
    t.case(
            "語彙のファイルの union も、見る。診断の並びは、足したフィールドの診断の後ろで、ファイルの順と、宣言の順",
            || {
                let got = parse_with(
                    &[
                        (PATH, "namespace a { union X { A: string; A: int; } }\nmodel B { id: int; }\nmodel D extends B { id: int; }\nunion U { A: string; A: int; }\nunion L { X: 1; Y: 1; }\n"),
                        ("spec/b.hozo", "union W { A: string; A: int; }\n"),
                    ],
                    &[(HTTP, "namespace http { union V { A: string; A: int; } union K { X: 1; Y: 1; } }\n")],
                );
                let found: Vec<(&str, Option<&str>, i64)> = got
                    .iter()
                    .map(|d| (d.code.as_str(), d.file.as_deref(), d.range.as_ref().expect("a range").start.line))
                    .collect();
                assert_eq!(
                    found,
                    [
                        (ADDED, Some(PATH), 3),
                        (MEMBER, Some(PATH), 4),
                        (MEMBER, Some(PATH), 1),
                        (MEMBER, Some("spec/b.hozo"), 1),
                        (MEMBER, Some(HTTP), 1),
                        (LITERAL, Some(PATH), 5),
                        (LITERAL, Some(HTTP), 1),
                    ]
                );
            },
        );
    t.case(
        "診断は、重さが error で、メッセージを持つ",
        || {
            let got = parse_with(&[(PATH, "union U { A: string; A: int; }\n")], &[]);
            assert_eq!(got.len(), 1, "{got:?}");
            assert_eq!(got[0].severity, Severity::Error);
            assert_eq!(got[0].code, MEMBER);
            assert!(!got[0].message.is_empty());
        },
    );
}

pub(super) fn analyzer_req36(t: &mut Suite) {
    t.case(
            "前のアームと、種類も値も等しいリテラルの型: 位置は、後ろのアームの、型の式の最初の字句。後ろのアームそれぞれが、診断",
            || {
                assert_diagnostics(
                    "union Severity {\n  Error: \"error\";\n  Fatal: \"error\";\n}\nunion Count { Zero: 0; None: 0; Also: 0; }\nunion Flag { On: true; Yes: true; }\nunion Ratio { Half: 0.5; Same: 0.50; }\nunion Gap { A: 1; B: 2; C: 1; }\n",
                    &[
                        spans(LITERAL, 3, 10, 7),
                        spans(LITERAL, 5, 30, 1),
                        spans(LITERAL, 5, 39, 1),
                        spans(LITERAL, 6, 29, 4),
                        spans(LITERAL, 7, 32, 4),
                        spans(LITERAL, 8, 28, 1),
                    ],
                );
            },
        );
    t.case(
            "値か、種類が違えば、誤りでない: 整数の `1` と、小数の `1.0` は、種類が違う。リテラルでない型は、比べない",
            || {
                assert_diagnostics(
                    "model M { id: string; }\nunion Mixed { One: 1; OneAndZero: 1.0; Text: \"1\"; Yes: true; No: false; }\nunion Page { Ready: M; Stale: M; Raw: string; Text: string; }\n",
                    &[],
                );
            },
        );
    t.case(
            "`?` や `[]`、`on` の付いた型の式は、比べない",
            || {
                assert_diagnostics(
                    "classify C of string { X; Y; }\nunion L { A: \"x\"; B: \"x\"?; C: \"x\"?; D: \"x\"[]; E: \"x\"[]; F: \"x\" on C.X; G: \"x\" on C.X; }\n",
                    &[],
                );
            },
        );
    t.case(
        "比べるのは、読んだ値: 書き方が違っても、値が等しければ、誤り",
        || {
            assert_diagnostics(
                "union E {\n  A: \"a\";\n  B: \"\\u{61}\";\n}\n",
                &[spans(LITERAL, 3, 6, 8)],
            );
        },
    );
    t.case(
        "名前だけのメンバーが混ざった union のアームも、比べる。別の union のアームとは、比べない",
        || {
            let got = parse_with(
                &[(
                    PATH,
                    "exception E;\nunion Mixed { A: 1; E; B: 1; }\nunion Other { C: 1; }\n",
                )],
                &[],
            );
            assert_eq!(codes(&got), [MEMBER, LITERAL]);
        },
    );
    t.case(
        "診断は、重さが error で、メッセージを持つ",
        || {
            let got = parse_with(&[(PATH, "union L { X: 1; Y: 1; }\n")], &[]);
            assert_eq!(got.len(), 1, "{got:?}");
            assert_eq!(got[0].severity, Severity::Error);
            assert_eq!(got[0].code, LITERAL);
            assert!(!got[0].message.is_empty());
        },
    );
}
