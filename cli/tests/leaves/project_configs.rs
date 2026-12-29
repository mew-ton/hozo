use super::*;

impl ProjectConfigsCases for Cases {
    fn ok(&self) -> ProjectConfigsCase {
        let (calls, program, reach, seen) = two_projects();
        let found = cli().declared_in(&program, &vec![]).unwrap();
        ProjectConfigsCase {
            calls: Box::new(calls),
            program,
            reach,
            declared: found.clone(),
            plugin_path: joined(&["/first"]),
            then: then(move |got| {
                let configs = [
                    ("lib".to_string(), vec![moved(1, "lib", "../lib")]),
                    ("lib.sub".to_string(), vec![moved(2, "lib.sub", "../lib")]),
                ];
                let want = vec![
                    Project {
                        dir: "bare".to_string(),
                        direct: false,
                        namespaces: NamespaceConfigs(Default::default()),
                    },
                    Project {
                        dir: "../lib".to_string(),
                        direct: true,
                        namespaces: NamespaceConfigs(configs.into()),
                    },
                ];
                assert_eq!(value(got), &want);
                let seen = seen.borrow();
                assert_eq!(seen.dirs, vec![strings(&["../lib/deps", "/first"])]);
                assert_eq!(seen.outputs.len(), 1);
                let (dirs, manifests, scoped, declared) = &seen.outputs[0];
                assert_eq!(dirs, &strings(&["../lib/deps"]));
                assert_eq!(manifests, &strings(&["../lib/deps/found/hozo-plugin.toml"]));
                let files: Vec<&[String]> = scoped.iter().map(|one| &one.files[..]).collect();
                let narrowed = strings(&["../lib/spec/m.hozo"]);
                let all = strings(&[
                    "../lib/spec/m.hozo",
                    "../lib/other/n.hozo",
                    "../shared/o.hozo",
                ]);
                assert_eq!(files, [&narrowed[..], &all[..]]);
                assert_eq!(declared, &found);
            }),
        }
    }
}

impl WithVocabularyCases for Cases {
    fn ok(&self) -> WithVocabularyCase {
        let scoped = |index, namespace: &str, files: &[&str]| Scoped {
            target: target(index, namespace),
            files: strings(files),
        };
        WithVocabularyCase {
            scoped: vec![scoped(1, "a", &["spec/a.hozo"]), scoped(2, "b", &[])],
            chosen: vec![vocabulary("http", "http.hozo"), vocabulary("db", "db.hozo")],
            then: then(move |got| {
                let vocabulary = ["hozo:plugin/http/http.hozo", "hozo:plugin/db/db.hozo"];
                let want = vec![
                    scoped(1, "a", &[&["spec/a.hozo"], &vocabulary[..]].concat()),
                    scoped(2, "b", &vocabulary),
                ];
                assert_eq!(value(got), &want);
            }),
        }
    }
}

pub(super) fn program(namespaces: &[&str]) -> Program {
    let namespace = |name: &&str| Namespace {
        name: name.to_string(),
        description: None,
        decls: vec![],
    };
    Program {
        version: "9.9".to_string(),
        namespaces: namespaces.iter().map(namespace).collect(),
        binds: vec![],
        projects: vec![],
        vocabulary_owners: vec![],
    }
}

/// 単位 `index` での、名前空間 `namespace` の設定。
pub(super) fn config(index: i64, namespace: &str) -> NamespaceConfig {
    NamespaceConfig {
        index,
        language: "go".to_string(),
        base: "go".to_string(),
        out: "gen".to_string(),
        dir: format!("gen/{index}/{namespace}"),
        transpilers: strings(&["go"]),
        options: TranspilerOptions(Default::default()),
        seams: Seams(Default::default()),
        language_options: TranspilerOptions(Default::default()),
    }
}

impl OutputsOfCases for Cases {
    fn ok(&self) -> OutputsOfCase {
        let configs = |namespace: &str, units: &[i64]| {
            let each = units.iter().map(|index| config(*index, namespace));
            (namespace.to_string(), each.collect::<Vec<_>>())
        };
        let scoped = |index, files: &[&str]| Scoped {
            target: target(index, "a"),
            files: strings(files),
        };
        let settled = [
            configs("a", &[1, 2]),
            configs("a.x", &[1]),
            configs("b", &[2]),
            configs("c", &[3]),
            configs("gone", &[1]),
        ];
        OutputsOfCase {
            program: program(&["b", "a", "a.x", "c", "bare"]),
            namespaces: NamespaceConfigs(settled.into_iter().collect()),
            scoped: vec![scoped(2, &["two.hozo"]), scoped(1, &["one.hozo"])],
            then: then(|got| {
                let output = |viewer: &str, index, file: &str| Output {
                    viewer: viewer.to_string(),
                    config: config(index, viewer),
                    files: strings(&[file]),
                };
                let want = vec![
                    output("b", 2, "two.hozo"),
                    output("a", 2, "two.hozo"),
                    output("a", 1, "one.hozo"),
                    output("a.x", 1, "one.hozo"),
                ];
                assert_eq!(value(got), &want);
            }),
        }
    }
}

impl OrderedCases for Cases {
    fn ok(&self) -> OrderedCase {
        let host = |name: &str| Plugin {
            name: name.to_string(),
            manifest: format!("plugins/{name}/hozo-plugin.toml"),
            wasm: format!("plugins/{name}/plugin.wasm"),
            namespaces: strings(&[name]),
        };
        let request = |protocol: &str| EmitRequest {
            protocol: protocol.to_string(),
            spec: Spec {
                version: "9.9".to_string(),
                namespaces: NamespaceConfigs(Default::default()),
                program: program(&[]),
            },
            outputs: vec![],
        };
        let asked = |plugin: &str, protocol: &str| Request {
            plugin: plugin.to_string(),
            request: request(protocol),
        };
        OrderedCase {
            requests: vec![asked("late", "1"), asked("gone", "3"), asked("early", "2")],
            hosts: vec![host("early"), host("idle"), host("late")],
            then: then(move |got| {
                let order = |plugin: &str, protocol: &str| Order {
                    plugin: host(plugin),
                    request: request(protocol),
                };
                assert_eq!(value(got), &vec![order("late", "1"), order("early", "2")]);
            }),
        }
    }
}

impl QueriesCases for Cases {
    fn ok(&self) -> QueriesCase {
        let host = |name: &str| Plugin {
            name: name.to_string(),
            manifest: format!("plugins/{name}/hozo-plugin.toml"),
            wasm: format!("plugins/{name}/plugin.wasm"),
            namespaces: strings(&[name]),
        };
        let request = |protocol: &str| CoverageRequest {
            protocol: protocol.to_string(),
            coverage: File {
                path: "/work/cover.out".to_string(),
                content: "mode: set\n".to_string(),
            },
            files: strings(&["gen/a_test.go"]),
            outputs: vec![],
        };
        let asked = |plugin: &str, protocol: &str| hozo_coverage::generated::Request {
            plugin: plugin.to_string(),
            request: request(protocol),
        };
        QueriesCase {
            requests: vec![asked("late", "1"), asked("gone", "3"), asked("early", "2")],
            hosts: vec![host("early"), host("idle"), host("late")],
            then: then(move |got| {
                let query = |plugin: &str, protocol: &str| Query {
                    plugin: host(plugin),
                    request: request(protocol),
                };
                assert_eq!(value(got), &vec![query("late", "1"), query("early", "2")]);
            }),
        }
    }
}

impl LeafCases for Cases {
    fn lsp(&self) -> &dyn LspCases {
        self
    }
    fn queries(&self) -> &dyn QueriesCases {
        self
    }
    fn project_homes(&self) -> &dyn ProjectHomesCases {
        self
    }
    fn outputs_of(&self) -> &dyn OutputsOfCases {
        self
    }
    fn owner_configs(&self) -> &dyn OwnerConfigsCases {
        self
    }
    fn project_configs(&self) -> &dyn ProjectConfigsCases {
        self
    }
    fn ordered(&self) -> &dyn OrderedCases {
        self
    }
    fn in_order(&self) -> &dyn InOrderCases {
        self
    }
    fn search_dirs(&self) -> &dyn SearchDirsCases {
        self
    }
    fn merged(&self) -> &dyn MergedCases {
        self
    }
    fn reached(&self) -> &dyn ReachedCases {
        self
    }
    fn scoped_paths(&self) -> &dyn ScopedPathsCases {
        self
    }
    fn aimed(&self) -> &dyn AimedCases {
        self
    }
    fn output_dirs(&self) -> &dyn OutputDirsCases {
        self
    }

    fn changes(&self) -> &dyn ChangesCases {
        self
    }

    fn declared_in(&self) -> &dyn DeclaredInCases {
        self
    }
    fn owners(&self) -> &dyn OwnersCases {
        self
    }
    fn with_vocabulary(&self) -> &dyn WithVocabularyCases {
        self
    }
}
