//! `Requirement.ANALYZER_REQ27` のケース。

use super::*;

pub(super) fn analyzer_req27(t: &mut Suite) {
    t.case(
        "ファイルのない入力: 版と、宣言のないグローバルだけを持つ",
        || {
            let got = analyzed(&[], &[]).program;
            assert_eq!(
                got,
                Program {
                    version: "0.44".to_string(),
                    namespaces: vec![Namespace {
                        name: String::new(),
                        description: None,
                        decls: vec![],
                    }],
                    binds: vec![],
                    projects: vec![],
                    vocabulary_owners: vec![],
                }
            );
        },
    );
    t.case(
        "名前空間の並び: グローバルが先頭。後ろは、名前の、前からの要素の並びが、最初に現れた順",
        || {
            let got = ir(
                "namespace b { }\nnamespace a.c { }\nnamespace a { }\nscalar S extends string;\n",
            );
            assert_eq!(spaces(&got), ["", "b", "a", "a.c"]);
        },
    );
    t.case(
        "ブロックに書いていない名前は、入らない",
        || {
            let got = ir("namespace b { }\nnamespace a.c.d { }\nnamespace a.c { }\n");
            assert_eq!(spaces(&got), ["", "b", "a.c", "a.c.d"]);
        },
    );
    t.case("入れ子のブロック: 外側が先", || {
        let got = ir("namespace a {\n  namespace b { }\n  namespace c.d { }\n}\nnamespace z { }\n");
        assert_eq!(spaces(&got), ["", "a", "a.b", "a.c.d", "z"]);
    });
    t.case(
            "同じ名前のブロックは、一つの名前空間になる",
            || {
                let got =
                    ir("namespace a { scalar X extends string; }\nnamespace b { }\nnamespace a { scalar Y extends string; }\n");
                assert_eq!(spaces(&got), ["", "a", "b"]);
                let names: Vec<&str> = scalars(&got, "a").iter().map(|s| s.name.as_str()).collect();
                assert_eq!(names, ["a.X", "a.Y"]);
            },
        );
    t.case(
            "ファイルの順: 仕様のファイルが、渡した順に先。語彙のファイルが、その後ろ",
            || {
                let got = analyzed(
                    &[
                        (
                            PATH,
                            "namespace s1 { scalar A extends string; }\nnamespace both { scalar B extends string; }\n",
                        ),
                        (
                            "spec/b.hozo",
                            "namespace s2 { }\nnamespace both { scalar C extends string; }\nscalar G2 extends string;\n",
                        ),
                    ],
                    &[(
                        HTTP,
                        "namespace http { scalar V extends string; }\nscalar G3 extends string;\n",
                    )],
                );
                assert_eq!(got.diagnostics, []);
                let got = got.program;
                assert_eq!(spaces(&got), ["", "s1", "both", "s2", "http"]);
                let names = |namespace: &str| -> Vec<String> {
                    scalars(&got, namespace)
                        .iter()
                        .map(|s| s.name.clone())
                        .collect()
                };
                assert_eq!(names(""), ["G2", "G3"]);
                assert_eq!(names("both"), ["both.B", "both.C"]);
                assert_eq!(names("s2"), [] as [&str; 0]);
                assert_eq!(names("http"), ["http.V"]);
            },
        );
    t.case(
        "語彙のファイルだけにある名前空間も、入る",
        || {
            let got = analyzed(
                &[],
                &[(HTTP, "namespace http { scalar V extends string; }\n")],
            )
            .program;
            assert_eq!(spaces(&got), ["", "http"]);
            assert_eq!(scalars(&got, "http")[0].span.file, HTTP);
        },
    );
    t.case(
            "頭に誤りのある名前空間は、入らない",
            || {
                let got = analyzed(
                    &[(
                        PATH,
                        "namespace a. { scalar Z extends string; }\nnamespace b { scalar S extends string; }\n",
                    )],
                    &[],
                );
                assert_eq!(codes(&got.diagnostics), [SYN]);
                assert_eq!(spaces(&got.program), ["", "b"]);
                assert!(scalars(&got.program, "").is_empty());
            },
        );
    t.case(
            "`decls` は、scalar と model と state と exception と union と op の宣言（`bind` は、入らない）。並びは、書いた順。その場で書いた model は、union のすぐ後ろ",
            || {
                let got = ir("model A { }\nscalar S extends string;\nexception E;\nunion Names { E; }\nstate all: A[];\nunion U { X: { x: int; }; Y: { y: int; }; }\nfn f(): void;\nbind all to f.*;\nmodel B { }\n");
                assert_eq!(decl_names(&got, ""), ["A", "S", "E", "Names", "all", "U", "U.X", "U.Y", "f", "B"]);
            },
        );
    t.case(
        "同じ名前の scalar の宣言は、どちらも入る",
        || {
            let got = analyzed(
                &[(PATH, "scalar D extends string;\nscalar D extends int;\n")],
                &[],
            );
            assert_eq!(codes(&got.diagnostics), [DUP]);
            assert_eq!(
                bases("scalar D extends string;\nscalar D extends int;\n"),
                [
                    Some(core_type(CoreName::String)),
                    Some(core_type(CoreName::Int))
                ]
            );
        },
    );
    t.case(
        "`binds`、`projects`、`vocabularyOwners` は、空",
        || {
            let got = ir("namespace a {\n  scalar S extends string;\n}\n");
            assert!(got.binds.is_empty());
            assert!(got.projects.is_empty());
            assert!(got.vocabulary_owners.is_empty());
            assert_eq!(got.version, "0.44");
        },
    );
}
