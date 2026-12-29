use super::*;

impl ChangesCases for Cases {
    fn ok(&self) -> ChangesCase {
        let file = |path: &str, dir: &str| Written {
            path: path.to_string(),
            content: format!("{path} の中身"),
            dir: dir.to_string(),
        };
        let record = |dir: &str, paths: &[&str]| Record {
            dir: dir.to_string(),
            paths: strings(paths),
        };
        ChangesCase {
            dirs: strings(&["gen/b", "gen/a", ".", "gen/none"]),
            files: vec![
                file("gen/b/z.go", "gen/b"),
                file("gen/a/x.go", "gen/a"),
                file("gen/b/in/y.go", "gen/b"),
                file("top.go", "."),
            ],
            previous: vec![
                record(
                    "gen/b",
                    &[
                        "gen/b/z.go",
                        "gen/b/old.go",
                        "gen/a/x.go",
                        "gen/bb/x.go",
                        "gen/b",
                        "../gen/b/out.go",
                        "/gen/b/abs.go",
                        "gen/b/old.go",
                    ],
                ),
                record("gen/a", &["gen/b/old.go", "gen/a/in/old.go"]),
                record(".", &["was.go", "../out.go", "/abs.go", ".."]),
                record("gen/none", &[]),
            ],
            then: then(|got: &Got<Changes>| {
                let got = value(got);
                let stale: Vec<(&str, &str)> = got
                    .stale
                    .iter()
                    .map(|one| (one.path.as_str(), one.dir.as_str()))
                    .collect();
                assert_eq!(
                    stale,
                    [
                        ("gen/b/old.go", "gen/b"),
                        ("gen/a/in/old.go", "gen/a"),
                        ("was.go", "."),
                        ("gen/none/.hozoc-outputs.json", "gen/none"),
                    ]
                );
                assert_eq!(got.removed, ["gen/b/old.go", "gen/a/in/old.go", "was.go"]);
                assert_eq!(
                    got.written,
                    ["gen/a/x.go", "gen/b/in/y.go", "gen/b/z.go", "top.go"]
                );
                let files: Vec<(&str, &str)> = got
                    .files
                    .iter()
                    .map(|one| (one.path.as_str(), one.content.as_str()))
                    .collect();
                assert_eq!(
                    files,
                    [
                        ("gen/a/x.go", "gen/a/x.go の中身"),
                        ("gen/b/in/y.go", "gen/b/in/y.go の中身"),
                        ("gen/b/z.go", "gen/b/z.go の中身"),
                        ("top.go", "top.go の中身"),
                        (
                            "gen/b/.hozoc-outputs.json",
                            "[\n  \"gen/b/in/y.go\",\n  \"gen/b/z.go\"\n]\n"
                        ),
                        ("gen/a/.hozoc-outputs.json", "[\n  \"gen/a/x.go\"\n]\n"),
                        (".hozoc-outputs.json", "[\n  \"top.go\"\n]\n"),
                    ]
                );
            }),
        }
    }
}

/// 葉と、分類の述語の実装。葉 `lsp` は、動かない。
pub(super) fn cli() -> Cli {
    Cli::default()
}

#[test]
fn leaves() {
    run_leaves(&lsp::serving(), &Cases);
}

pub(super) struct Examples;

pub(super) fn ended(diagnostics: Vec<Diagnostic>, no_emit: bool) -> Ended {
    Ended {
        diagnostics,
        config: Some(SourceFile {
            path: "hozo.toml".to_string(),
            content: String::new(),
        }),
        unknown: vec![],
        no_emit,
        dry_run: false,
    }
}

impl VerdictExamples for Examples {
    fn misconfigured(&self) -> Ended {
        let found = vec![
            error("RES_REQ1", Some("a.hozo"), Some((1, 1))),
            error("CFG_REQ4", Some("hozo.toml"), None),
        ];
        ended(found, false)
    }

    fn failed(&self) -> Ended {
        let found = vec![
            warning("WIRE_REQ18"),
            error("RES_REQ1", Some("a.hozo"), Some((1, 1))),
        ];
        ended(found, false)
    }

    fn unconfigured(&self) -> Ended {
        Ended {
            config: None,
            unknown: strings(&["x"]),
            ..ended(vec![warning("WIRE_REQ18")], false)
        }
    }

    fn unknown(&self) -> Ended {
        Ended {
            unknown: strings(&["x"]),
            dry_run: true,
            ..ended(vec![warning("WIRE_REQ18")], true)
        }
    }

    fn checked(&self) -> Ended {
        Ended {
            dry_run: true,
            ..ended(vec![warning("WIRE_REQ18")], true)
        }
    }

    fn previewed(&self) -> Ended {
        Ended {
            dry_run: true,
            ..ended(vec![warning("WIRE_REQ18")], false)
        }
    }

    fn emitted(&self) -> Ended {
        ended(vec![warning("WIRE_REQ18")], false)
    }
}

impl ChecksExamples for Examples {
    fn broken(&self) -> Vec<Diagnostic> {
        vec![
            warning("WIRE_REQ18"),
            error("RES_REQ1", Some("a.hozo"), Some((1, 1))),
        ]
    }

    fn sound(&self) -> Vec<Diagnostic> {
        vec![warning("WIRE_REQ18")]
    }
}

#[test]
fn checks() {
    run_checks(&cli(), &Examples);
}

impl AnalysisExamples for Examples {
    fn misconfigured(&self) -> Vec<Diagnostic> {
        vec![
            error("TESTS_REQ2", Some("gen/a_test.go"), None),
            error("RES_REQ1", Some("a.hozo"), Some((1, 1))),
            error("MAN_REQ3", Some("plugins/go/hozo-plugin.toml"), None),
        ]
    }

    fn failed(&self) -> Vec<Diagnostic> {
        vec![
            error("TESTS_REQ3", Some("cover.out"), None),
            warning("CFG_REQ1"),
            error("RES_REQ1", Some("a.hozo"), Some((1, 1))),
        ]
    }

    fn unusable(&self) -> Vec<Diagnostic> {
        vec![
            error("TESTS_REQ1", Some("gen/a_test.go"), Some((3, 1))),
            error("TESTS_REQ2", Some("gen/a_test.go"), None),
        ]
    }

    fn not_run(&self) -> Vec<Diagnostic> {
        vec![
            warning("TESTS_REQ3"),
            error("TESTS_REQ1", Some("gen/a_test.go"), Some((3, 1))),
        ]
    }

    fn ran(&self) -> Vec<Diagnostic> {
        vec![warning("TESTS_REQ1"), warning("RES_REQ1")]
    }
}

#[test]
fn analysis() {
    run_analysis(&cli(), &Examples);
}

/// `TESTS_REQ3` の error も、突き合わせられない終わり方。
#[test]
fn analysis_counts_unreadable_coverage_as_unusable() {
    let found = vec![
        error("TESTS_REQ1", Some("gen/a_test.go"), Some((3, 1))),
        error("TESTS_REQ3", Some("cover.out"), None),
    ];
    assert!(matches!(
        classify_analysis(&cli(), &found).unwrap(),
        Analysis::Unusable
    ));
}

/// error のある終わり方は、`--no-emit` に依らない。
#[test]
fn verdict_of_errors_ignores_no_emit() {
    let examples: [fn(&Examples) -> Ended; 2] =
        [VerdictExamples::misconfigured, VerdictExamples::failed];
    for example in examples {
        let found = example(&Examples).diagnostics;
        let with = classify_verdict(&cli(), &ended(found.clone(), true)).unwrap();
        let without = classify_verdict(&cli(), &ended(found, false)).unwrap();
        assert_eq!(format!("{with:?}"), format!("{without:?}"));
    }
}

#[test]
fn verdict() {
    run_verdict(&cli(), &Examples);
}

pub(super) fn judged(found: &[Diagnostic]) -> Verdict {
    classify_verdict(&cli(), &ended(found.to_vec(), true)).unwrap()
}

/// 述語 `unknown` は、error の診断があれば、当たらない。
#[test]
fn verdict_unknown_needs_no_errors() {
    let spec = error("RES_REQ1", Some("a.hozo"), Some((1, 1)));
    let found = Ended {
        unknown: strings(&["x"]),
        ..ended(vec![spec], false)
    };
    assert!(!hozoc::generated::VerdictCases::unknown(&cli(), &found).unwrap());
}

/// warning の診断は、コードが `CFG_REQ` でも、誤りに数えない。
#[test]
fn verdict_ignores_warnings() {
    assert!(matches!(judged(&[]), Verdict::Checked));
    assert!(matches!(judged(&[warning("CFG_REQ6")]), Verdict::Checked));
    let spec = error("RES_REQ1", Some("a.hozo"), Some((1, 1)));
    assert!(matches!(
        judged(&[warning("CFG_REQ6"), spec]),
        Verdict::Failed
    ));
}

/// コードが `MAN_REQ` で始まる error も、`CFG_REQ9` の error も、設定の誤り。
#[test]
fn verdict_counts_manifest_errors_as_misconfigured() {
    for code in ["MAN_REQ3", "CFG_REQ9"] {
        let found = error(code, Some("plugins/http/hozo-plugin.toml"), None);
        assert!(matches!(judged(&[found]), Verdict::Misconfigured), "{code}");
    }
}
