use super::*;

impl LoadCases for Cases {
    fn ok(&self) -> LoadCase {
        let content = "[hozo]\nsources = [\"spec/**/*.hozo\"]\nimports = [\"../shared/*.hozo\", \"types.hozo\"]\nprojects = [\"other\", \"../third\"]\nplugin_dirs = [\"plugins\", \"vendor\"]\nvocabularies = [\"http\"]\nmax_bindings = 8\nmax_nesting = 2\n[lint]\nunused-val = \"error\"\nnaming = \"off\"\n[options.go]\nmodule = \"m\"\n[[emit]]\nnamespace = \"a\"\ntranspilers = [\"go\", \"go-http-server\"]\nout = \"gen/a\"\nin = [\"spec/*.hozo\"]\n[emit.options.go-http-server]\nstrict = true\n[emit.options.go]\n";
        LoadCase {
            file: Some(source("conf/hozo.toml", content)),
            then: then(|got: &Got<Loaded>| {
                assert_eq!(
                    *value(got),
                    Loaded {
                        file: Some("conf/hozo.toml".to_string()),
                        sources: strings(&["spec/**/*.hozo"]),
                        imports: strings(&["../shared/*.hozo", "types.hozo"]),
                        projects: strings(&["other", "../third"]),
                        plugin_dirs: strings(&["plugins", "vendor"]),
                        vocabularies: strings(&["http"]),
                        units: vec![Unit {
                            index: 1,
                            namespace: "a".to_string(),
                            transpilers: strings(&["go", "go-http-server"]),
                            out: "gen/a".to_string(),
                            options: valued(&[
                                ("go", json!({})),
                                ("go-http-server", json!({"strict": true}))
                            ]),
                            scope: strings(&["spec/*.hozo"]),
                            rejected: vec![],
                        }],
                        options: valued(&[("go", json!({"module": "m"}))]),
                        limits: Limits {
                            max_bindings: 8,
                            max_nesting: 2,
                        },
                        settings: vec![
                            Setting {
                                key: "naming".to_string(),
                                level: Level::Off,
                            },
                            Setting {
                                key: "unused-val".to_string(),
                                level: Level::Error,
                            },
                        ],
                        diagnostics: vec![],
                    }
                );
            }),
        }
    }
}

impl NearestCases for Cases {
    fn ok(&self) -> NearestCase {
        NearestCase {
            dirs: strings(&["near", "far"]),
            manifests: vec![
                source("far/http/hozo-plugin.toml", "# far http"),
                source("near/http/hozo-plugin.toml", "# near http"),
                source("far/db/hozo-plugin.toml", "# far db"),
            ],
            then: then(|got: &Got<Vec<SourceFile>>| {
                assert_eq!(
                    paths(value(got)),
                    vec!["near/http/hozo-plugin.toml", "far/db/hozo-plugin.toml"]
                );
            }),
        }
    }
}

impl ManifestCases for Cases {
    fn ok(&self) -> ManifestCase {
        let content = "name = \"other\"\nwasm = \"bin/../plugin.wasm\"\nvocabulary = [\"spec/b.hozo\", \"spec/a.hozo\"]\n[[transpiler]]\nname = \"go-http-server\"\nlanguage = \"go\"\nrequires = [\"go\", \"http\"]\nseams = [\"http.get\", \"a.dec\"]\n[transpiler.language_options]\nfills = [\"a\", 1]\ndeep = { on = true }\n[[transpiler]]\nname = \"go-http-client\"\nlanguage = \"ts\"\nrequires = []\n[read]\nnamespaces = [\"http\", \"a\"]\n";
        ManifestCase {
            file: source("vendor/hozo/go-http-server/hozo-plugin.toml", content),
            then: then(|got: &Got<Option<Manifest>>| {
                assert_eq!(
                    *value(got),
                    Some(Manifest {
                        plugin: "go-http-server".to_string(),
                        name: "other".to_string(),
                        protocol: None,
                        dir: "vendor/hozo/go-http-server".to_string(),
                        vocabulary: strings(&["spec/b.hozo", "spec/a.hozo"]),
                        transpilers: vec![
                            Transpiler {
                                seams: strings(&["http.get", "a.dec"]),
                                language_options: Some(Options(
                                    [
                                        ("fills".to_string(), json!(["a", 1])),
                                        ("deep".to_string(), json!({"on": true})),
                                    ]
                                    .into(),
                                )),
                                ..transpiler("go-http-server", &["go", "http"])
                            },
                            speaking("go-http-client", "ts"),
                        ],
                        wasm: Some("bin/../plugin.wasm".to_string()),
                        reads: strings(&["http", "a"]),
                        contracts: vec![],
                        coverage: false,
                    })
                );
            }),
        }
    }
}

impl UnreadableMessageCases for Cases {
    fn ok(&self) -> UnreadableMessageCase {
        UnreadableMessageCase {
            file: source("plugins/broken/hozo-plugin.toml", "vocabulary = [\n"),
            then: not_empty(),
        }
    }
}

impl CommandedMessageCases for Cases {
    fn ok(&self) -> CommandedMessageCase {
        CommandedMessageCase {
            file: source("plugins/old/hozo-plugin.toml", "command = [\"old\"]\n"),
            then: then(|got: &Got<String>| {
                assert!(value(got).contains("plugins/old/hozo-plugin.toml"));
            }),
        }
    }
}

impl OutdatedMessageCases for Cases {
    fn ok(&self) -> OutdatedMessageCase {
        OutdatedMessageCase {
            file: source("plugins/old/hozo-plugin.toml", ""),
            then: then(|got: &Got<String>| {
                assert!(value(got).contains("plugins/old/hozo-plugin.toml"));
            }),
        }
    }
}

impl MisnamedMessageCases for Cases {
    fn ok(&self) -> MisnamedMessageCase {
        let mut misnamed = plugin("web", &[], vec![]);
        misnamed.name = "http".to_string();
        MisnamedMessageCase {
            plugin: misnamed,
            then: then(|got: &Got<String>| {
                assert!(value(got).contains("`http`") && value(got).contains("`web`"));
            }),
        }
    }
}

/// `protocol` が `protocol` のプラグイン `name`。
pub(super) fn versioned(name: &str, protocol: Option<&str>) -> Manifest {
    let mut spoken = plugin(name, &[], vec![]);
    spoken.protocol = protocol.map(str::to_string);
    spoken
}

impl MismatchedCases for Cases {
    fn ok(&self) -> MismatchedCase {
        MismatchedCase {
            plugins: vec![
                versioned("old", Some("0.6")),
                versioned("same", Some("0.7")),
                versioned("none", None),
            ],
            version: "0.7".to_string(),
            then: then(|got: &Got<Vec<Manifest>>| {
                assert_eq!(names(value(got)), vec!["old", "none"]);
            }),
        }
    }
}

impl MismatchedMessageCases for Cases {
    fn ok(&self) -> MismatchedMessageCase {
        MismatchedMessageCase {
            plugin: versioned("old", Some("0.6")),
            version: "0.7".to_string(),
            then: then(|got: &Got<String>| {
                assert!(value(got).contains("`0.6`") && value(got).contains("`0.7`"));
            }),
        }
    }
}
