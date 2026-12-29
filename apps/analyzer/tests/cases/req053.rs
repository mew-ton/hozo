//! `Requirement.ANALYZER_REQ53` のケース。

use super::*;

pub(super) fn analyzer_req53(t: &mut Suite) {
    t.case(
            "`name`、`span`（説明のコメントは、入らない）、`params`、`returns`、`state`。`carried.calls` と `decorators` は、空で、`project` は、持たない",
            || {
                let read = "read fn byId(key: string, @tag() row: M): M? reads rows;";
                let content = format!(
                    "namespace a {{\n  decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\n  model M {{ id: string; }}\n  state rows: list<M>;\n  /** 説明 */\n  {read}\n}}\n"
                );
                let got = ir(&content);
                assert_eq!(
                    reads(&got, "a"),
                    [&Read { uses: Vec::new(),
                        name: "a.byId".to_string(),
                        description: Some(prose("説明", "説明")),
                        decorators: vec![],
                        span: span_of(PATH, &content, read),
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
                        returns: optional_type(ref_type("a.M")),
                        state: Some("a.rows".to_string()),
                        carried: CarriedCalls { calls: vec![] },
                    }]
                );
            },
        );
    t.case(
            "`implicit` を書いた read は、`implicit` が真で、`state` を持たない。`span` は、`implicit` から",
            || {
                let read = "implicit read fn current(): string;";
                let content = format!("/** 説明 */\n{read}\n");
                let got = ir(&content);
                let found = reads(&got, "");
                assert!(found[0].implicit);
                assert_eq!(found[0].state, None);
                assert_eq!(found[0].span, span_of(PATH, &content, read));
            },
        );
    t.case(
            "デコレータを付けた宣言の `span` は、最初のデコレータから",
            || {
                let read = "@tag()\nread fn all(): string[] reads rows;";
                let content = format!("decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\nstate rows: list<string>;\n{read}\n");
                let got = ir(&content);
                assert_eq!(reads(&got, "")[0].span, span_of(PATH, &content, read));
            },
        );
    t.case(
            "戻り値を書かないか、`void` か `never` を書いた read の `returns` は、代わり。宣言のない名前の型も、代わり",
            || {
                let got = ir("state rows: list<string>;\nread fn a(): reads rows;\nread fn b(): void reads rows;\nread fn c(): never reads rows;\nimplicit read fn d(): void;\nread fn e(): Nope[] reads rows;\n");
                let returns: Vec<&Type> = reads(&got, "").iter().map(|read| &read.returns).collect();
                assert_eq!(
                    returns,
                    [
                        &ref_type(MISSING_TYPE),
                        &ref_type(MISSING_TYPE),
                        &ref_type(MISSING_TYPE),
                        &ref_type(MISSING_TYPE),
                        &array_type(ref_type(MISSING_TYPE)),
                    ]
                );
            },
        );
    t.case(
            "`reads` の先が、state を指さなければ、`state` は、代わり: 宣言のない名前、state でない宣言、宣言の先を辿る名前、頭に誤りのある state",
            || {
                let got = ir("model M { }\nstate rows: list<M>;\nstate broken list<M>;\nread fn a(): M reads nope;\nread fn b(): M reads M;\nread fn c(): M reads rows.put;\nread fn d(): M reads broken;\n");
                let found: Vec<Option<&str>> =
                    reads(&got, "").iter().map(|read| read.state.as_deref()).collect();
                assert_eq!(found, [Some(MISSING_STATE); 4]);
            },
        );
    t.case(
            "修飾した名前は、その名前空間の state。同じ名前の宣言が、いくつもあれば、先頭に書いたもの",
            || {
                let got = ir("namespace b { state rows: list<string>; }\nnamespace a {\n  model twice { }\n  state twice: list<string>;\n  state once: list<string>;\n  state once: nullable<string>;\n  read fn r(): string reads b.rows;\n  read fn s(): string reads twice;\n  read fn t(): string reads once;\n}\n");
                let found: Vec<Option<&str>> =
                    reads(&got, "a").iter().map(|read| read.state.as_deref()).collect();
                assert_eq!(found, [Some("b.rows"), Some(MISSING_STATE), Some("a.once")]);
            },
        );
    t.case("IR の並びは、ほかの種類の宣言と合わせて、書いた順", || {
            let got = ir("state s: list<string>;\nread fn r(): string[] reads s;\nscalar S extends string;\nimplicit read fn q(): S;\n");
            assert_eq!(decl_names(&got, ""), ["s", "r", "S", "q"]);
        });
    t.case(
            "語彙のファイルの宣言も入る。頭に誤りのある宣言は、入らない",
            || {
                let got = analyzed(
                    &[(PATH, "state s: list<string>;\nread fn x() string reads s;\nread fn y(): string reads s;\n")],
                    &[(HTTP, "implicit read fn z(): string;\n")],
                )
                .program;
                assert_eq!(decl_names(&got, ""), ["s", "y", "z"]);
            },
        );
}
