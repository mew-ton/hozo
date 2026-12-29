//! `Requirement.CLI_REQ12` のケース。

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
