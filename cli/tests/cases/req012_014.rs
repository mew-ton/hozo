//! `Requirement.CLI_REQ12` から `Requirement.CLI_REQ14` までのケース。

use super::*;

pub(super) fn cli_req12(t: &mut Suite) {
    use Severity::{Error, Warning};

    // 診断の並びと、終了コード
    let passed: &[(&str, Vec<Diagnostic>)] = &[
        ("診断がない", vec![]),
        ("warning だけ", vec![coded(Warning, "SYN_REQ3")]),
        (
            "コードが CFG_REQ で始まる warning だけ",
            vec![coded(Warning, "CFG_REQ3")],
        ),
        (
            "コードが MAN_REQ で始まる warning だけ",
            vec![coded(Warning, "MAN_REQ1"), coded(Warning, "MAN_REQ6")],
        ),
    ];
    let misconfigured: &[(&str, Vec<Diagnostic>)] = &[
        ("CFG_REQ3 の error", vec![coded(Error, "CFG_REQ3")]),
        ("MAN_REQ1 の error", vec![coded(Error, "MAN_REQ1")]),
        ("CFG_REQ10 の error", vec![coded(Error, "CFG_REQ10")]),
        ("CFG_REQ19 の error", vec![coded(Error, "CFG_REQ19")]),
        ("MAN_REQ6 の error", vec![coded(Error, "MAN_REQ6")]),
        (
            "ほかの error の後ろの CFG_REQ24 の error",
            vec![
                coded(Error, "SYN_REQ3"),
                coded(Warning, "RES_REQ1"),
                coded(Error, "CFG_REQ24"),
            ],
        ),
        (
            "MAN_REQ2 の error と、ほかの error",
            vec![coded(Error, "MAN_REQ2"), coded(Error, "TYPE_REQ1")],
        ),
    ];
    let failed: &[(&str, Vec<Diagnostic>)] = &[
        ("SYN_REQ3 の error", vec![coded(Error, "SYN_REQ3")]),
        (
            "CFG_REQ3 の warning と、ほかの error",
            vec![coded(Warning, "CFG_REQ3"), coded(Error, "SYN_REQ3")],
        ),
        (
            "MAN_REQ1 の warning と、ほかの error",
            vec![coded(Warning, "MAN_REQ1"), coded(Error, "RES_REQ1")],
        ),
        (
            "コードが CFG_REQ で始まらない error（GOCFG_REQ3）",
            vec![coded(Error, "GOCFG_REQ3")],
        ),
        (
            "コードが MAN_REQ で始まらない error（HUMAN_REQ1）",
            vec![coded(Error, "HUMAN_REQ1")],
        ),
        (
            "コードが CFG_REQ で始まらない error（CFG-7）",
            vec![coded(Error, "CFG-7")],
        ),
    ];
    for (name, diagnostics) in passed {
        t.case(&format!("Checked（成功、0）: {name}"), || {
            let got = Project::new().build(diagnostics.clone());
            assert_eq!(got.code, 0, "{got:?}");
            assert_eq!(got.stderr, "", "{got:?}");
            assert_ne!(got.stdout, "", "{got:?}");
        });
    }
    for (name, diagnostics) in misconfigured {
        t.case(
            &format!("Misconfigured（例外 ConfigInvalid、2）: {name}"),
            || {
                let got = Project::new().build(diagnostics.clone());
                assert_eq!(got.code, 2, "{got:?}");
                assert_eq!(got.stdout, "", "{got:?}");
                assert_ne!(got.stderr, "", "{got:?}");
            },
        );
    }
    for (name, diagnostics) in failed {
        t.case(
            &format!("Failed（例外 CheckFailed、1）: {name}"),
            || {
                let got = Project::new().build(diagnostics.clone());
                assert_eq!(got.code, 1, "{got:?}");
                assert_eq!(got.stdout, "", "{got:?}");
                assert_ne!(got.stderr, "", "{got:?}");
            },
        );
    }

    const ABSENT: &str = "hozo.toml: error[CFG_REQ3]: ";
    for args in [
        &["build"][..],
        &["build", "--dry-run"],
        &["build", "nowhere"],
    ] {
        t.case(
            &format!("Unconfigured（例外 ConfigInvalid、2）: hozo.toml がなく、{args:?}"),
            || {
                let p = Project::new();
                let got = p.run_linted(args, vec![coded(Warning, "SYN_REQ3")], vec![]);
                assert_eq!((got.code, got.stdout.as_str()), (2, ""), "{got:?}");
                assert!(got.stderr.contains(ABSENT), "{got:?}");
                assert!(got.stderr.ends_with("1 error, 1 warning\n"), "{got:?}");
            },
        );
    }
    t.case(
        "hozo.toml がなくても、--no-emit なら、Checked",
        || {
            let got = Project::new().build(vec![]);
            assert_eq!((got.code, got.stderr.as_str()), (0, ""), "{got:?}");
        },
    );
    t.case(
        "hozo.toml がなくても、error があれば、Failed で、CFG_REQ3 は、出ない",
        || {
            let got = Project::new().run_linted(&["build"], vec![coded(Error, "SYN_REQ3")], vec![]);
            assert_eq!(got.code, 1, "{got:?}");
            assert!(!got.stderr.contains("CFG_REQ3"), "{got:?}");
        },
    );
    t.case(
        "hozo.toml があれば、単位がなくても、Emitted",
        || {
            let p = Project::new();
            p.file("hozo.toml", "");
            let got = p.run_linted(&["build"], vec![], vec![]);
            assert_eq!((got.code, got.stderr.as_str()), (0, ""), "{got:?}");
        },
    );

    t.case(
        "Misconfigured: 設定のファイルが、TOML として読めない",
        || {
            let p = Project::new();
            p.file("hozo.toml", BROKEN_TOML);
            let got = p.build(vec![]);
            assert_eq!((got.code, got.stdout.as_str()), (2, ""), "{got:?}");
        },
    );

    t.case(
        "Misconfigured: 設定の sources が、文字列の配列でない",
        || {
            let p = Project::new();
            p.file("hozo.toml", "[hozo]\nsources = \"*.hozo\"\n");
            let got = p.build(vec![coded(Warning, "SYN_REQ3")]);
            assert_eq!((got.code, got.stdout.as_str()), (2, ""), "{got:?}");
        },
    );
}

pub(super) fn cli_req13(t: &mut Suite) {
    t.case(
        "成功で、診断がなければ、標準出力に、件数の行だけ",
        || {
            let p = Project::new();
            p.file("a.hozo", "");
            p.build(vec![]).assert_passed("0 errors, 0 warnings\n");
        },
    );

    t.case(
        "成功なら、標準出力に、warning を一行ずつと、件数の行",
        || {
            let got = Project::new().build(vec![
                warning("WIRE_REQ6", "束縛が多い", Some("spec/b.hozo"), at(12, 3)),
                warning(
                    "DOC_REQ1",
                    "説明がない",
                    Some("spec/a.hozo"),
                    span((42, 5), (44, 1)),
                ),
            ]);
            got.assert_passed(
                "spec/a.hozo:42:5: warning[DOC_REQ1]: 説明がない\n\
                 spec/b.hozo:12:3: warning[WIRE_REQ6]: 束縛が多い\n\
                 0 errors, 2 warnings\n",
            );
        },
    );

    t.case("成功で、warning が一つ", || {
        let got = Project::new().build(vec![warning(
            "DOC_REQ1",
            "説明がない",
            Some("a.hozo"),
            at(1, 1),
        )]);
        got.assert_passed("a.hozo:1:1: warning[DOC_REQ1]: 説明がない\n0 errors, 1 warning\n");
    });

    t.case("例外 CheckFailed なら、標準エラーに、warning も含めて、一行ずつと、件数の行", || {
            let got = Project::new().build(vec![
                error("DISJ_REQ3", "disjoint で、二つのアームが、同じ状態 store.orders に、効果を持つ", Some("examples/orders.hozo"), span((42, 5), (42, 13))),
                warning("DOC_REQ1", "説明がない", Some("examples/orders.hozo"), at(7, 1)),
            ]);
            got.assert_failed(
                1,
                "examples/orders.hozo:7:1: warning[DOC_REQ1]: 説明がない\n\
                 examples/orders.hozo:42:5: error[DISJ_REQ3]: disjoint で、二つのアームが、同じ状態 store.orders に、効果を持つ\n\
                 1 error, 1 warning\n",
            );
        });

    t.case("例外 ConfigInvalid なら、標準エラーに、一行ずつと、件数の行", || {
            let got = Project::new().build(vec![
                error("SYN_REQ3", "読めない", Some("a.hozo"), at(2, 4)),
                error("MAN_REQ1", "マニフェストが読めない", Some("plugins/x/hozo-plugin.toml"), None),
                warning("DOC_REQ1", "説明がない", Some("a.hozo"), at(1, 1)),
                error("CFG_REQ5", "2 番目の [[emit]]（namespace = \"server\"）に out がない", Some("hozo.toml"), None),
            ]);
            got.assert_failed(
                2,
                "a.hozo:1:1: warning[DOC_REQ1]: 説明がない\n\
                 a.hozo:2:4: error[SYN_REQ3]: 読めない\n\
                 hozo.toml: error[CFG_REQ5]: 2 番目の [[emit]]（namespace = \"server\"）に out がない\n\
                 plugins/x/hozo-plugin.toml: error[MAN_REQ1]: マニフェストが読めない\n\
                 3 errors, 1 warning\n",
            );
        });

    t.case(
        "位置がなければ「ファイル: 」、ファイルもなければ「hozoc: 」で始まる",
        || {
            let got = Project::new().build(vec![
                warning("DOC_REQ1", "位置がある", Some("a.hozo"), at(3, 14)),
                warning("DOC_REQ2", "位置がない", Some("a.hozo"), None),
                warning("IO_REQ1", "ファイルがない", None, None),
            ]);
            got.assert_passed(
                "hozoc: warning[IO_REQ1]: ファイルがない\n\
                 a.hozo: warning[DOC_REQ2]: 位置がない\n\
                 a.hozo:3:14: warning[DOC_REQ1]: 位置がある\n\
                 0 errors, 3 warnings\n",
            );
        },
    );

    t.case(
        "設定の診断は、標準エラーに、「hozo.toml: error[CFG_REQ3]: メッセージ」の一行",
        || {
            let p = Project::new();
            p.file("hozo.toml", BROKEN_TOML);
            let got = p.build(vec![]);
            assert_eq!((got.code, got.stdout.as_str()), (2, ""), "{got:?}");
            let lines: Vec<&str> = got.stderr.split('\n').collect();
            assert_eq!(lines.len(), 3, "{got:?}");
            assert!(
                lines[0].starts_with(CONFIG_LINE) && lines[0].len() > CONFIG_LINE.len(),
                "{got:?}"
            );
            assert_eq!(lines[1], "1 error, 0 warnings", "{got:?}");
            assert_eq!(lines[2], "", "{got:?}");
        },
    );
}

pub(super) fn cli_req14(t: &mut Suite) {
    const OWN: &str = "[hozo]\nsources = [\"a.hozo\"]\n";
    let own = |projects: &str| format!("{OWN}projects = {projects}\n");
    t.case(
        "projects を書かなければ、解析に、別のプロジェクトを渡さない",
        || {
            let p = Project::new();
            p.file("hozo.toml", OWN)
                .file("a.hozo", "")
                .file("other/hozo.toml", "")
                .file("other/b.hozo", "");
            let got = p.build(vec![]);
            got.assert_projects(&[]);
            got.assert_passed("0 errors, 0 warnings\n");
        },
    );
    t.case(
            "直接の相手の hozo.toml を読み、その sources に合うファイルを、解析に渡す。パスは、作業ディレクトリからの相対パス",
            || {
                let p = Project::new();
                p.file("hozo.toml", &own("[\"other\"]"))
                    .file("a.hozo", "")
                    .file("other/hozo.toml", "[hozo]\nsources = [\"b.hozo\", \"sub/*.hozo\"]\n")
                    .file("other/b.hozo", "namespace b {}\n")
                    .file("other/sub/c.hozo", "")
                    .file("other/skip.hozo", "")
                    .file("b.hozo", "");
                let got = p.build(vec![]);
                got.assert_parsed_paths(&["a.hozo"]);
                got.assert_projects(&[("other", true, &["other/b.hozo", "other/sub/c.hozo"])]);
                assert_eq!(got.projects[0][0].files[0].content, "namespace b {}\n");
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );
    t.case(
        "相手の設定の projects も、その相手のディレクトリから、たどる。その先は、直接の相手でない",
        || {
            let p = Project::new();
            p.file("hozo.toml", &own("[\"other\"]"))
                .file("a.hozo", "")
                .file("other/hozo.toml", "[hozo]\nprojects = [\"../third\"]\n")
                .file("other/b.hozo", "")
                .file("third/hozo.toml", "")
                .file("third/c.hozo", "")
                .file("other/third/no.hozo", "");
            let got = p.build(vec![]);
            got.assert_projects(&[
                ("other", true, &["other/b.hozo", "other/third/no.hozo"]),
                ("third", false, &["third/c.hozo"]),
            ]);
            got.assert_passed("0 errors, 0 warnings\n");
        },
    );
    t.case(
        "作業ディレクトリの外の相手も、読む。ディレクトリと、ファイルのパスは、../ で始まる",
        || {
            let p = Project::new();
            p.file("hozo.toml", &own("[\"../out\"]"))
                .file("a.hozo", "")
                .file(
                    "../out/hozo.toml",
                    "[hozo]\nprojects = [\"inner\", \"../root/in\"]\n",
                )
                .file("../out/x.hozo", "")
                .file("../out/inner/hozo.toml", "[hozo]\nsources = [\"y.hozo\"]\n")
                .file("../out/inner/y.hozo", "")
                .file("in/hozo.toml", "[hozo]\nsources = [\"z.hozo\"]\n")
                .file("in/z.hozo", "");
            let got = p.build(vec![]);
            got.assert_projects(&[
                ("../out", true, &["../out/inner/y.hozo", "../out/x.hozo"]),
                ("../out/inner", false, &["../out/inner/y.hozo"]),
                ("in", false, &["in/z.hozo"]),
            ]);
            got.assert_passed("0 errors, 0 warnings\n");
        },
    );
    t.case(
            "相手の仕様のファイルは、相手の imports に合うファイルを足し、相手の plugin_dirs の下を除く",
            || {
                let p = Project::new();
                p.file("hozo.toml", &own("[\"other\"]"))
                    .file("a.hozo", "")
                    .file(
                        "other/hozo.toml",
                        "[hozo]\nimports = [\"../shared/*.hozo\", \"b.hozo\"]\nplugin_dirs = [\"plugins\"]\n",
                    )
                    .file("other/b.hozo", "")
                    .file("other/plugins/p/v.hozo", "")
                    .file("shared/s.hozo", "")
                    .file("plugins/q/w.hozo", "");
                let got = p.build(vec![]);
                got.assert_projects(&[("other", true, &["other/b.hozo", "shared/s.hozo"])]);
                got.assert_parsed_paths(&["a.hozo"]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );
    t.case(
            "並びは、直接の相手が、設定に書いた順で、その後ろは、読む側に近い順。同じ近さなら、たどった順",
            || {
                let p = Project::new();
                p.file("hozo.toml", &own("[\"b\", \"a\"]"))
                    .file("a.hozo", "")
                    .file("b/hozo.toml", "[hozo]\nsources = []\nprojects = [\"../t\"]\n")
                    .file("a/hozo.toml", "[hozo]\nsources = []\nprojects = [\"../u\", \"../b\"]\n")
                    .file("t/hozo.toml", "[hozo]\nsources = []\nprojects = [\"../v\"]\n")
                    .file("u/hozo.toml", "[hozo]\nsources = []\n")
                    .file("v/hozo.toml", "[hozo]\nsources = []\n");
                let got = p.build(vec![]);
                got.assert_projects(&[
                    ("b", true, &[]),
                    ("a", true, &[]),
                    ("t", false, &[]),
                    ("u", false, &[]),
                    ("v", false, &[]),
                ]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );
    t.case(
            "同じディレクトリは、綴りが違っても、二つの道で届いても、一度だけ読む",
            || {
                let p = Project::new();
                p.file(
                    "hozo.toml",
                    &own("[\"other\", \"./other\", \"other/\", \"more/../other\", \"../root/other\", \"more\"]"),
                )
                .file("a.hozo", "")
                .file("other/hozo.toml", "[hozo]\nsources = []\nprojects = [\"../third\"]\n")
                .file("more/hozo.toml", "[hozo]\nsources = []\nprojects = [\"../third\", \"../other\"]\n")
                .file("third/hozo.toml", "[hozo]\nsources = []\n");
                let got = p.build(vec![]);
                got.assert_projects(&[
                    ("other", true, &[]),
                    ("more", true, &[]),
                    ("third", false, &[]),
                ]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );
    t.case(
        "同じディレクトリを、二度書いても、診断は、一つ",
        || {
            let p = Project::new();
            p.file(
                "hozo.toml",
                &own("[\"gone\", \"./gone\", \".\", \"gone/..\"]"),
            )
            .file("a.hozo", "");
            let got = p.build(vec![]);
            got.assert_misconfigured(
                &[
                    "hozo.toml: error[CFG_REQ22]: ",
                    "hozo.toml: error[CFG_REQ23]: ",
                ],
                "2 errors, 0 warnings",
            );
        },
    );
    t.case(
        "hozo.toml のない相手は、CFG_REQ22 一つで、解析に渡さない。解析と、リンターは、呼ぶ",
        || {
            let p = Project::new();
            p.file("hozo.toml", &own("[\"gone\", \"other\"]"))
                .file("a.hozo", "")
                .file("gone/b.hozo", "")
                .file("other/hozo.toml", "[hozo]\nsources = []\n");
            let got = p.build(vec![]);
            got.assert_parsed_paths(&["a.hozo"]);
            got.assert_projects(&[("other", true, &[])]);
            got.assert_linted(DEFAULT_LIMITS, &[]);
            got.assert_misconfigured(&["hozo.toml: error[CFG_REQ22]: "], "1 error, 0 warnings");
            assert!(got.stderr.contains("gone"), "{got:?}");
        },
    );
    t.case("ドライブで始まる projects は、相対パスとして読まず、どのディレクトリも指さない: CFG_REQ22 一つ", || {
            let p = Project::new();
            p.file("hozo.toml", &own("[\"C:/abs\"]")).file("a.hozo", "");
            // Windows でないなら、作業ディレクトリの下の `C:/abs` は、ふつうのディレクトリ。
            if !cfg!(windows) {
                p.file("C:/abs/hozo.toml", "[hozo]\nsources = []\n");
            }
            let got = p.build(vec![]);
            got.assert_projects(&[]);
            got.assert_misconfigured(&["hozo.toml: error[CFG_REQ22]: "], "1 error, 0 warnings");
        });
    t.case(
        "/ で始まる projects は、どのディレクトリも指さない: CFG_REQ22 一つ",
        || {
            let p = Project::new();
            let outside = p.outside("abs");
            p.file("hozo.toml", &own(&format!("[\"{outside}\"]")))
                .file("a.hozo", "")
                .file("../abs/hozo.toml", "[hozo]\nsources = []\n");
            if let Some(inside) = outside.strip_prefix('/') {
                p.file(&format!("{inside}/hozo.toml"), "[hozo]\nsources = []\n");
            }
            let got = p.build(vec![]);
            got.assert_projects(&[]);
            got.assert_misconfigured(&["hozo.toml: error[CFG_REQ22]: "], "1 error, 0 warnings");
        },
    );
    t.case(
            "相手の hozo.toml は、普通のファイルだけ: ディレクトリと、シンボリックリンクは、ないものとする",
            || {
                    let p = Project::new();
                p.file("hozo.toml", &own("[\"asdir\", \"linked\"]"))
                    .file("a.hozo", "")
                    .dir("asdir/hozo.toml")
                    .dir("linked")
                    .file("real.toml", "[hozo]\nsources = []\n");
                symlink(p.root.join("real.toml"), p.root.join("linked/hozo.toml")).unwrap();
                let got = p.build(vec![]);
                got.assert_projects(&[]);
                got.assert_misconfigured(
                    &["hozo.toml: error[CFG_REQ22]: ", "hozo.toml: error[CFG_REQ22]: "],
                    "2 errors, 0 warnings",
                );
            },
        );
    t.case(
            "設定に誤りのある相手と、imports の glob が、どのファイルにも合わない相手は、CFG_REQ22 一つずつ。相手の診断は、出さない",
            || {
                let p = Project::new();
                p.file("hozo.toml", &own("[\"broken\", \"barren\", \"fine\"]"))
                    .file("a.hozo", "")
                    .file("broken/hozo.toml", BROKEN_TOML)
                    .file("barren/hozo.toml", "[hozo]\nsources = []\nimports = [\"none.hozo\"]\n")
                    .file("fine/hozo.toml", "[hozo]\nsources = []\nimports = [\"../a.hozo\"]\n");
                let got = p.build(vec![]);
                got.assert_projects(&[("fine", true, &["a.hozo"])]);
                got.assert_misconfigured(
                    &["hozo.toml: error[CFG_REQ22]: ", "hozo.toml: error[CFG_REQ22]: "],
                    "2 errors, 0 warnings",
                );
            },
        );
    t.case(
            "相手の先のプロジェクトを読めなければ、直接の相手が、CFG_REQ22 一つ。どちらも、解析に渡さない",
            || {
                let p = Project::new();
                p.file("hozo.toml", &own("[\"other\"]"))
                    .file("a.hozo", "")
                    .file("other/hozo.toml", "[hozo]\nsources = []\nprojects = [\"../third\"]\n")
                    .file("third/hozo.toml", "[hozo]\nsources = []\nprojects = [\"nowhere\"]\n");
                let got = p.build(vec![]);
                got.assert_projects(&[]);
                got.assert_misconfigured(&["hozo.toml: error[CFG_REQ22]: "], "1 error, 0 warnings");
                assert!(got.stderr.contains("third/nowhere"), "{got:?}");
            },
        );
    for (name, written) in [
        ("自分のディレクトリ", "[\".\"]"),
        ("空の文字列", "[\"\"]"),
        ("作業ディレクトリの外から、戻る綴り", "[\"../root\"]"),
        ("下のディレクトリから、戻る綴り", "[\"other/..\"]"),
    ] {
        t.case(
            &format!("自分を読む設定は、CFG_REQ23 一つ: {name}"),
            || {
                let p = Project::new();
                p.file("hozo.toml", &own(written))
                    .file("a.hozo", "")
                    .dir("other");
                let got = p.build(vec![]);
                got.assert_parsed_paths(&["a.hozo"]);
                got.assert_projects(&[]);
                got.assert_misconfigured(&["hozo.toml: error[CFG_REQ23]: "], "1 error, 0 warnings");
            },
        );
    }
    t.case(
        "相手を、たどると、読む側に戻る設定は、CFG_REQ23 一つ。輪があっても、終わる",
        || {
            let p = Project::new();
            p.file("hozo.toml", &own("[\"other\", \"fine\"]"))
                .file("a.hozo", "")
                .file(
                    "other/hozo.toml",
                    "[hozo]\nsources = []\nprojects = [\"../third\"]\n",
                )
                .file(
                    "third/hozo.toml",
                    "[hozo]\nsources = []\nprojects = [\"..\", \"../other\"]\n",
                )
                .file("fine/hozo.toml", "[hozo]\nsources = []\n");
            let got = p.build(vec![]);
            got.assert_projects(&[("fine", true, &[])]);
            got.assert_misconfigured(&["hozo.toml: error[CFG_REQ23]: "], "1 error, 0 warnings");
            assert!(got.stderr.contains("other"), "{got:?}");
            assert!(got.stderr.contains("third"), "{got:?}");
        },
    );
    t.case(
        "読む側を通らない輪の上の相手は、CFG_REQ22",
        || {
            let p = Project::new();
            p.file("hozo.toml", &own("[\"other\"]"))
                .file("a.hozo", "")
                .file(
                    "other/hozo.toml",
                    "[hozo]\nsources = []\nprojects = [\"../third\"]\n",
                )
                .file(
                    "third/hozo.toml",
                    "[hozo]\nsources = []\nprojects = [\"../other\"]\n",
                );
            let got = p.build(vec![]);
            got.assert_projects(&[]);
            got.assert_misconfigured(&["hozo.toml: error[CFG_REQ22]: "], "1 error, 0 warnings");
        },
    );
    t.case(
        "解析が、読めないと返したプロジェクトか、そこに届く、直接の相手は、CFG_REQ22 一つ",
        || {
            let p = Project::new();
            p.file("hozo.toml", &own("[\"other\", \"more\"]"))
                .file("a.hozo", "")
                .file(
                    "other/hozo.toml",
                    "[hozo]\nsources = []\nprojects = [\"../third\"]\n",
                )
                .file("more/hozo.toml", "[hozo]\nsources = []\n")
                .file("third/hozo.toml", "[hozo]\nsources = []\n");
            let got = p.build_unreadable(&["third"]);
            got.assert_projects(&[
                ("other", true, &[]),
                ("more", true, &[]),
                ("third", false, &[]),
            ]);
            got.assert_linted(DEFAULT_LIMITS, &[]);
            got.assert_misconfigured(&["hozo.toml: error[CFG_REQ22]: "], "1 error, 0 warnings");
            assert!(got.stderr.contains("other"), "{got:?}");
            assert!(got.stderr.contains("third"), "{got:?}");
            let got = p.build_unreadable(&["more", "other"]);
            got.assert_misconfigured(
                &[
                    "hozo.toml: error[CFG_REQ22]: ",
                    "hozo.toml: error[CFG_REQ22]: ",
                ],
                "2 errors, 0 warnings",
            );
        },
    );
    t.case(
        "読めない相手に、解析が、読めないと返したプロジェクトが届いても、その相手の診断は、一つ",
        || {
            let p = Project::new();
            p.file("hozo.toml", &own("[\"early\", \"late\"]"))
                .file("a.hozo", "")
                .file(
                    "early/hozo.toml",
                    "[hozo]\nsources = []\nprojects = [\"gone\", \"../third\"]\n",
                )
                .file(
                    "late/hozo.toml",
                    "[hozo]\nsources = []\nprojects = [\"../third\"]\n",
                )
                .file("third/hozo.toml", "[hozo]\nsources = []\n");
            let got = p.build_unreadable(&["third"]);
            got.assert_projects(&[("late", true, &[]), ("third", false, &[])]);
            got.assert_misconfigured(
                &[
                    "hozo.toml: error[CFG_REQ22]: ",
                    "hozo.toml: error[CFG_REQ22]: ",
                ],
                "2 errors, 0 warnings",
            );
            assert!(got.stderr.contains("early/gone"), "{got:?}");
            assert!(got.stderr.contains("late"), "{got:?}");
        },
    );
    t.case(
            "ディレクトリのシンボリックリンクは、たどらない: リンクの先に `hozo.toml` があっても、CFG_REQ22",
            || {
                    let p = Project::new();
                p.file("hozo.toml", &own("[\"linked\", \"linked/inner\"]"))
                    .file("a.hozo", "")
                    .file("real/hozo.toml", "[hozo]\nsources = []\n")
                    .file("real/inner/hozo.toml", "[hozo]\nsources = []\n");
                symlink(p.root.join("real"), p.root.join("linked")).unwrap();
                let got = p.build(vec![]);
                got.assert_projects(&[]);
                got.assert_misconfigured(
                    &["hozo.toml: error[CFG_REQ22]: ", "hozo.toml: error[CFG_REQ22]: "],
                    "2 errors, 0 warnings",
                );
            },
        );
    t.case(
            "相手の設定のうち、語彙と、リンターの設定は、使わない",
            || {
                let p = Project::new();
                p.file("hozo.toml", &format!("{}max_bindings = 7\nplugin_dirs = [\"plugins\"]\nvocabularies = [\"v\"]\n[lint]\nnaming = \"off\"\n", own("[\"other\"]")))
                    .file("a.hozo", "")
                    .manifest("plugins/v/hozo-plugin.toml", SUPPLYING)
                    .file("plugins/v/spec/v.hozo", "own")
                    .file(
                        "other/hozo.toml",
                        "[hozo]\nsources = []\nmax_bindings = 1\nmax_nesting = 1\nplugin_dirs = [\"plugins\"]\nvocabularies = [\"w\", \"nowhere\"]\n[lint]\nunused-val = \"error\"\n",
                    )
                    .manifest("other/plugins/w/hozo-plugin.toml", SUPPLYING)
                    .file("other/plugins/w/spec/v.hozo", "other");
                let got = p.build(vec![]);
                got.assert_projects(&[("other", true, &[])]);
                got.assert_vocabulary(&[("hozo:plugin/v/spec/v.hozo", "own")]);
                got.assert_linted(
                    Limits {
                        max_bindings: 7,
                        max_nesting: 3,
                    },
                    &[setting("naming", Level::Off)],
                );
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );
    t.case(
        "別のプロジェクトの診断も、ほかの診断と合わせて、順序の鍵で並べる",
        || {
            let p = Project::new();
            p.file("hozo.toml", &own("[\"gone\", \".\"]"))
                .file("a.hozo", "");
            let got = p.build(vec![error(
                "SYN_REQ3",
                "読めない",
                Some("a.hozo"),
                at(1, 1),
            )]);
            assert_eq!(got.code, 2, "{got:?}");
            let lines: Vec<&str> = got.stderr.lines().collect();
            assert_eq!(lines.len(), 4, "{got:?}");
            assert_eq!(lines[0], "a.hozo:1:1: error[SYN_REQ3]: 読めない", "{got:?}");
            assert!(
                lines[1].starts_with("hozo.toml: error[CFG_REQ22]: "),
                "{got:?}"
            );
            assert!(
                lines[2].starts_with("hozo.toml: error[CFG_REQ23]: "),
                "{got:?}"
            );
            assert_eq!(lines[3], "3 errors, 0 warnings", "{got:?}");
        },
    );
}
