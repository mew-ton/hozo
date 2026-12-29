use super::*;

impl UnreadCases for Cases {
    fn ok(&self) -> UnreadCase {
        UnreadCase {
            chosen: vec![supplied("db"), supplied("http"), supplied("valid")],
            files: vec![source(
                "hozo:plugin/http/spec/http.hozo",
                "namespace http {}\n",
            )],
            then: then(|got: &Got<Vec<VocabularyFile>>| {
                assert_eq!(*value(got), vec![supplied("db"), supplied("valid")]);
            }),
        }
    }
}

impl UnreadMessageCases for Cases {
    fn ok(&self) -> UnreadMessageCase {
        UnreadMessageCase {
            file: supplied("http"),
            then: not_empty(),
        }
    }
}

pub(super) fn imported(pattern: &str, paths: &[&str]) -> Imported {
    Imported {
        pattern: pattern.to_string(),
        files: paths.iter().map(|path| source(path, "")).collect(),
    }
}

impl UnmatchedCases for Cases {
    fn ok(&self) -> UnmatchedCase {
        UnmatchedCase {
            imported: vec![
                imported("none/*.hozo", &[]),
                imported("shared/*.hozo", &["shared/a.hozo"]),
                imported("gone.hozo", &[]),
            ],
            then: then(|got: &Got<Vec<String>>| {
                assert_eq!(*value(got), strings(&["none/*.hozo", "gone.hozo"]));
            }),
        }
    }
}

impl AbsentMessageCases for Cases {
    fn ok(&self) -> AbsentMessageCase {
        AbsentMessageCase {
            file: "hozo.toml".to_string(),
            then: not_empty(),
        }
    }
}

impl UnmatchedMessageCases for Cases {
    fn ok(&self) -> UnmatchedMessageCase {
        UnmatchedMessageCase {
            pattern: "shared/*.hozo".to_string(),
            then: not_empty(),
        }
    }
}

/// 読んだ設定。`mistaken` なら、診断が、一つある。
pub(super) fn settings(mistaken: bool) -> Loaded {
    let content = if mistaken {
        "[hozo]\nsources = 1\n"
    } else {
        ""
    };
    let loaded = Config.load(&Some(source("hozo.toml", content)));
    let loaded = value(&loaded).clone();
    assert_eq!(loaded.diagnostics.len(), usize::from(mistaken));
    loaded
}

/// たどって届いたプロジェクト `dir`: 設定があり、診断がなく、仕様のファイルは `<dir>/spec.hozo`。`projects` の先は `reads`。
pub(super) fn opened(dir: &str, reads: &[&str]) -> Opened {
    Opened {
        dir: dir.to_string(),
        loaded: Some(settings(false)),
        reads: strings(reads),
        files: vec![source(&format!("{dir}/spec.hozo"), "")],
        diagnostics: vec![],
    }
}

/// たどった先 `dir` に、`hozo.toml` がない。
pub(super) fn absent(dir: &str) -> Opened {
    Opened {
        dir: dir.to_string(),
        loaded: None,
        reads: vec![],
        files: vec![],
        diagnostics: vec![],
    }
}

/// たどった結果: 読む側のディレクトリは `.`。
pub(super) fn reach(direct: &[&str], projects: Vec<Opened>) -> Reach {
    Reach {
        own: ".".to_string(),
        direct: strings(direct),
        projects,
    }
}

pub(super) fn ring(dirs: &[&str]) -> Ring {
    Ring {
        dirs: strings(dirs),
    }
}

pub(super) fn blocked(dir: &str, at: &str) -> Blocked {
    Blocked {
        dir: dir.to_string(),
        at: at.to_string(),
    }
}

pub(super) fn other(dir: &str, direct: bool) -> Other {
    Other {
        dir: dir.to_string(),
        direct,
        files: vec![source(&format!("{dir}/spec.hozo"), "")],
    }
}

/// 読む側から、`other`、`third` と届き、`third` から、読む側に戻る。`gone` には、`hozo.toml` がない。
pub(super) fn travelled() -> Reach {
    reach(
        &["other", "gone", "fine"],
        vec![
            opened("other", &["third"]),
            absent("gone"),
            opened("fine", &["deep"]),
            opened("third", &["."]),
            opened("deep", &[]),
        ],
    )
}

impl RingsCases for Cases {
    fn ok(&self) -> RingsCase {
        RingsCase {
            reach: travelled(),
            then: then(|got: &Got<Vec<Ring>>| {
                assert_eq!(*value(got), vec![ring(&[".", "other", "third", "."])]);
            }),
        }
    }
}

impl FaultyCases for Cases {
    fn ok(&self) -> FaultyCase {
        FaultyCase {
            reach: travelled(),
            then: then(|got: &Got<Vec<String>>| {
                assert_eq!(*value(got), strings(&["gone"]));
            }),
        }
    }
}

impl BlockedCases for Cases {
    fn ok(&self) -> BlockedCase {
        BlockedCase {
            reach: travelled(),
            faults: strings(&["gone", "deep", "third"]),
            then: then(|got: &Got<Vec<Blocked>>| {
                assert_eq!(
                    *value(got),
                    vec![blocked("gone", "gone"), blocked("fine", "deep")]
                );
            }),
        }
    }
}

impl NewlyBlockedCases for Cases {
    fn ok(&self) -> NewlyBlockedCase {
        NewlyBlockedCase {
            reach: travelled(),
            faults: strings(&["gone", "deep"]),
            then: then(|got: &Got<Vec<Blocked>>| {
                assert_eq!(*value(got), vec![blocked("fine", "deep")]);
            }),
        }
    }
}

impl ReadableCases for Cases {
    fn ok(&self) -> ReadableCase {
        ReadableCase {
            reach: travelled(),
            faults: strings(&["gone"]),
            then: then(|got: &Got<Vec<Other>>| {
                assert_eq!(*value(got), vec![other("fine", true), other("deep", false)]);
            }),
        }
    }
}

impl RingMessageCases for Cases {
    fn ok(&self) -> RingMessageCase {
        RingMessageCase {
            ring: ring(&[".", "other", "."]),
            then: not_empty(),
        }
    }
}

impl BlockedMessageCases for Cases {
    fn ok(&self) -> BlockedMessageCase {
        BlockedMessageCase {
            found: blocked("fine", "deep"),
            reach: travelled(),
            then: not_empty(),
        }
    }
}

impl OnceCases for Cases {
    fn ok(&self) -> OnceCase {
        OnceCase {
            plugins: vec![go(), http(), go(), valid(), http()],
            then: then(|got: &Got<Vec<Manifest>>| {
                assert_eq!(*value(got), vec![go(), http(), valid()]);
            }),
        }
    }
}

impl FilesOfCases for Cases {
    fn ok(&self) -> FilesOfCase {
        FilesOfCase {
            plugin: Manifest {
                plugin: "design".to_string(),
                name: "design".to_string(),
                protocol: None,
                dir: "vendor/hozo/design".to_string(),
                vocabulary: strings(&["spec/prd.hozo", "spec/adr.hozo"]),
                transpilers: vec![],
                wasm: None,
                reads: vec![],
                contracts: vec![],
                coverage: false,
            },
            then: then(|got: &Got<Vec<VocabularyFile>>| {
                assert_eq!(
                    *value(got),
                    vec![
                        vocabulary_file(
                            "vendor/hozo/design/spec/prd.hozo",
                            "hozo:plugin/design/spec/prd.hozo",
                            "vendor/hozo/design/hozo-plugin.toml"
                        ),
                        vocabulary_file(
                            "vendor/hozo/design/spec/adr.hozo",
                            "hozo:plugin/design/spec/adr.hozo",
                            "vendor/hozo/design/hozo-plugin.toml"
                        ),
                    ]
                );
            }),
        }
    }
}
