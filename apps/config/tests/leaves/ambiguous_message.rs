use super::*;

impl AmbiguousMessageCases for Cases {
    fn ok(&self) -> AmbiguousMessageCase {
        AmbiguousMessageCase {
            found: needing("go-x"),
            name: "go-x".to_string(),
            then: containing(&["7", "go-x"]),
        }
    }
}

impl UninstalledMessageCases for Cases {
    fn ok(&self) -> UninstalledMessageCase {
        UninstalledMessageCase {
            found: needing("absent"),
            name: "absent".to_string(),
            then: containing(&["7", "absent"]),
        }
    }
}

impl BasesMessageCases for Cases {
    fn ok(&self) -> BasesMessageCase {
        BasesMessageCase {
            found: Resolved {
                bases: strings(&["go", "go-b"]),
                ..material(unit(7, &["go", "go-b"]), vec![])
            },
            then: containing(&["7", "go", "go-b"]),
        }
    }
}

impl SharedSeamMessageCases for Cases {
    fn ok(&self) -> SharedSeamMessageCase {
        SharedSeamMessageCase {
            found: needing("go-x"),
            seam: "a.dec".to_string(),
            then: containing(&["7", "a.dec"]),
        }
    }
}

impl UnsupportedByCases for Cases {
    fn ok(&self) -> UnsupportedByCase {
        let certain = vec![
            declaring("one", &["a.seam"], &["a.read"], &["a.old", "a.gone"]),
            declaring("two", &[], &[], &["a.gone", "a.worn"]),
        ];
        UnsupportedByCase {
            found: material(unit(1, &["one", "two"]), certain),
            then: then(|got: &Got<Vec<String>>| {
                assert_eq!(*value(got), strings(&["a.old", "a.gone", "a.worn"]));
            }),
        }
    }
}

impl InterpretedByCases for Cases {
    fn ok(&self) -> InterpretedByCase {
        let first = vec![
            declaring("one", &["a.seam"], &["a.read", "a.both"], &["a.old"]),
            declaring("two", &["a.both"], &["a.more"], &[]),
        ];
        let second = vec![declaring("three", &["a.last", "a.seam"], &["a.read"], &[])];
        InterpretedByCase {
            each: vec![
                material(unit(1, &["one", "two"]), first),
                material(unit(2, &["three"]), second),
            ],
            then: then(|got: &Got<Vec<String>>| {
                assert_eq!(
                    *value(got),
                    strings(&["a.read", "a.both", "a.seam", "a.more", "a.last"])
                );
            }),
        }
    }
}

impl UnmatchedScopeMessageCases for Cases {
    fn ok(&self) -> UnmatchedScopeMessageCase {
        UnmatchedScopeMessageCase {
            found: scoped(scoping("a", &["api/**/*.hozo", "more/*.hozo"]), &[]),
            then: containing(&["7", "api/**/*.hozo", "more/*.hozo"]),
        }
    }
}

impl AbsentNamespacesCases for Cases {
    fn ok(&self) -> AbsentNamespacesCase {
        AbsentNamespacesCase {
            scoped: vec![
                scoped(scoping("lost", &[]), &["a.hozo"]),
                scoped(scoping("a", &[]), &["a.hozo"]),
                scoped(scoping("gone.deep", &[]), &["a.hozo"]),
                scoped(scoping("lost", &[]), &[]),
            ],
            namespaces: strings(&["", "a", "gone"]),
            then: then(|got: &Got<Vec<String>>| {
                assert_eq!(*value(got), strings(&["lost", "gone.deep"]));
            }),
        }
    }
}

impl AbsentNamespaceMessageCases for Cases {
    fn ok(&self) -> AbsentNamespaceMessageCase {
        AbsentNamespaceMessageCase {
            name: "lost.deep".to_string(),
            then: containing(&["lost.deep"]),
        }
    }
}

/// 単位（`namespace` が `namespace`、ベースが `base`）と、対象のファイル `files`。
pub(super) fn housing(namespace: &str, base: &str, files: &[&str]) -> Scoped {
    let mut found = scoped(scoping(namespace, &[]), files);
    found.target.base = Some(base.to_string());
    found
}

/// ファイル `file` の、名前空間 `namespace` の宣言（op でない）。使う宣言は、`uses`（FQN と、名前空間）。
pub(super) fn declared(namespace: &str, file: &str, uses: &[(&str, &str)]) -> Declared {
    let uses = uses.iter().map(|(decl, space)| Used {
        decl: decl.to_string(),
        namespace: space.to_string(),
        project: None,
    });
    Declared {
        namespace: namespace.to_string(),
        file: file.to_string(),
        op: false,
        uses: uses.collect(),
    }
}

pub(super) fn home(namespace: &str, base: &str) -> Home {
    Home {
        namespace: namespace.to_string(),
        base: base.to_string(),
    }
}

impl SoleBaseCases for Cases {
    fn ok(&self) -> SoleBaseCase {
        let mut found = material(unit(1, &["go", "go-x"]), vec![]);
        found.bases = strings(&["go"]);
        SoleBaseCase {
            found,
            then: then(|got: &Got<Option<String>>| {
                assert_eq!(value(got).as_deref(), Some("go"));
            }),
        }
    }
}

impl HomesCases for Cases {
    fn ok(&self) -> HomesCase {
        HomesCase {
            scoped: vec![
                housing("a", "go", &["a.hozo"]),
                scoped(scoping("b", &[]), &["a.hozo"]),
            ],
            declared: vec![
                declared("a.sub", "a.hozo", &[]),
                declared("b", "a.hozo", &[]),
                declared("a", "other.hozo", &[]),
            ],
            then: then(|got: &Got<Vec<Home>>| {
                assert_eq!(*value(got), vec![home("a.sub", "go")]);
            }),
        }
    }
}

impl SettledCases for Cases {
    fn ok(&self) -> SettledCase {
        let unit = Unit {
            namespace: "a".to_string(),
            ..unit(2, &["go"])
        };
        let found = Resolved {
            bases: strings(&["go"]),
            ..material(unit.clone(), vec![transpiler("go", &[])])
        };
        let mut output = scoped(unit, &["a.hozo"]);
        output.target.base = Some("go".to_string());
        SettledCase {
            loaded: settings(false),
            each: vec![found],
            scoped: vec![output],
            declared: vec![declared("a.sub", "a.hozo", &[])],
            then: then(|got: &Got<NamespaceConfigs>| {
                let want = NamespaceConfig {
                    index: 2,
                    language: "go".to_string(),
                    base: "go".to_string(),
                    out: "gen/2".to_string(),
                    dir: "gen/2/sub".to_string(),
                    transpilers: strings(&["go"]),
                    options: tables(&[]),
                    seams: Seams(Default::default()),
                    language_options: tables(&[]),
                };
                let want = NamespaceConfigs([("a.sub".to_string(), vec![want])].into());
                assert_eq!(*value(got), want);
            }),
        }
    }
}

impl LaunchableCases for Cases {
    fn ok(&self) -> LaunchableCase {
        let running = Manifest {
            name: "other".to_string(),
            dir: "/abs/go-http-server".to_string(),
            wasm: Some("./bin/plugin.wasm".to_string()),
            reads: strings(&["http"]),
            coverage: true,
            ..go_http_server()
        };
        LaunchableCase {
            plugins: vec![http(), running],
            then: then(|got: &Got<Vec<Launchable>>| {
                let want = Launchable {
                    name: "go-http-server".to_string(),
                    manifest: "/abs/go-http-server/hozo-plugin.toml".to_string(),
                    wasm: "/abs/go-http-server/bin/plugin.wasm".to_string(),
                    namespaces: strings(&["http"]),
                    transpilers: strings(&["go-http-server"]),
                    coverage: true,
                };
                assert_eq!(*value(got), vec![want]);
            }),
        }
    }
}

impl HomelessCases for Cases {
    fn ok(&self) -> HomelessCase {
        HomelessCase {
            scoped: vec![housing("a", "go", &["a.hozo"])],
            declared: vec![declared(
                "a",
                "a.hozo",
                &[("b.M", "b"), ("c.N", "c"), ("b.O", "b")],
            )],
            own: vec![home("a", "go"), home("c", "go")],
            abroad: vec![],
            then: then(|got: &Got<Vec<Homeless>>| {
                let found = value(got);
                assert_eq!(found.len(), 1, "{found:?}");
                assert_eq!(found[0].unit, scoping("a", &[]));
                assert_eq!(found[0].base, "go");
                assert_eq!(found[0].used.decl, "b.M");
                assert_eq!(found[0].dir, None);
            }),
        }
    }
}

impl HomelessMessageCases for Cases {
    fn ok(&self) -> HomelessMessageCase {
        HomelessMessageCase {
            found: Homeless {
                unit: scoping("a", &[]),
                base: "go".to_string(),
                used: Used {
                    decl: "b.M".to_string(),
                    namespace: "b".to_string(),
                    project: Some(0),
                },
                dir: Some("../other".to_string()),
            },
            then: containing(&["7 番目", "\"a\"", "b.M", "\"b\"", "go", "../other"]),
        }
    }
}
