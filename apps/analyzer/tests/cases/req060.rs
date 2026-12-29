//! `Requirement.ANALYZER_REQ60` のケース。

use super::*;

pub(super) fn analyzer_req60(t: &mut Suite) {
    t.case(
            "`namespace`、`state`、`target`、`span`。`deep` は、`.**` を書いたか。`to` の後ろの名前は、書いたまま",
            || {
                let shallow = "bind orders to store.*;";
                let deep = "bind far to a.store.inner.**;";
                let content = format!(
                    "namespace a {{\n  state orders: list<string>;\n  state far: list<string>;\n  {shallow}\n  {deep}\n}}\n"
                );
                let got = ir(&content);
                assert_eq!(
                    got.binds,
                    [
                        Bind {
                            namespace: "a".to_string(),
                            state: "a.orders".to_string(),
                            target: BindTarget { namespace: "store".to_string(), deep: false },
                            span: span_of(PATH, &content, shallow),
                        },
                        Bind {
                            namespace: "a".to_string(),
                            state: "a.far".to_string(),
                            target: BindTarget { namespace: "a.store.inner".to_string(), deep: true },
                            span: span_of(PATH, &content, deep),
                        },
                    ]
                );
            },
        );
    t.case(
            "`state` が、state を指さなければ、代わり: 宣言のない名前、state でない宣言、頭に誤りのある state。ファイルの直下の `namespace` は、空",
            || {
                let got = ir("model M { }\nstate broken list<M>;\nbind nope to store.*;\nbind M to store.*;\nbind broken to store.*;\n");
                let found: Vec<(&str, &str)> =
                    got.binds.iter().map(|bind| (bind.namespace.as_str(), bind.state.as_str())).collect();
                assert_eq!(found, [("", MISSING_STATE); 3]);
            },
        );
    t.case(
            "並びは、仕様のファイル、語彙のファイルの順で、書いた順（名前空間の順では、ない）。頭に誤りのある `bind` は、入らない。`decls` には、入らない",
            || {
                let got = analyzed(
                    &[(PATH, "namespace a { state s: list<string>; }\nnamespace b { state t: list<string>; bind t to one.*; }\nnamespace a { bind s to two.*; bind s two.*; }\n")],
                    &[(HTTP, "namespace a { bind s to three.*; }\n")],
                )
                .program;
                let found: Vec<&str> = got.binds.iter().map(|bind| bind.target.namespace.as_str()).collect();
                assert_eq!(found, ["one", "two", "three"]);
                assert_eq!(decl_names(&got, "a"), ["a.s"]);
            },
        );
}
