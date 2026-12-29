//! `Requirement.CLI_REQ23` のケース。

use super::*;

pub(super) fn cli_req23(t: &mut Suite) {
    const ANALYZE: [&str; 3] = ["coverage-analyze", "--coverage", "cover.out"];
    let found = |codes: &[&str]| -> Vec<Diagnostic> {
        let each = codes.iter();
        each.map(|code| error(code, "m", Some("a.hozo"), None))
            .collect()
    };
    let ended = |codes: &[&str]| {
        let p = Project::new();
        p.file("hozo.toml", "[hozo]\n");
        p.run_linted(&ANALYZE, found(codes), vec![])
    };
    let shown = |codes: &[&str]| -> String {
        let lines = codes
            .iter()
            .map(|code| format!("a.hozo: error[{code}]: m\n"));
        format!(
            "{}{}\n",
            lines.collect::<String>(),
            match codes.len() {
                1 => "1 error, 0 warnings".to_string(),
                n => format!("{n} errors, 0 warnings"),
            }
        )
    };
    t.case("ケースごとの終了コードと、出す先", || {
        for (codes, code) in [
            (&["CFG_REQ4", "RES_REQ1", "TESTS_REQ2"][..], 2),
            (&["RES_REQ1", "TESTS_REQ2"], 1),
            (&["TESTS_REQ1", "TESTS_REQ2"], 5),
            (&["TESTS_REQ1", "TESTS_REQ3"], 5),
            (&["TESTS_REQ1"], 4),
        ] {
            ended(codes).assert_failed(code, &shown(codes));
        }
    });
    t.case(
        "error がなければ、成功: warning と、件数の行",
        || {
            let p = Project::new();
            p.file("hozo.toml", "[hozo]\n");
            let warned = warning("TESTS_REQ1", "m", Some("a.hozo"), None);
            p.run_linted(&ANALYZE, vec![warned], vec![])
                .assert_passed("a.hozo: warning[TESTS_REQ1]: m\n0 errors, 1 warning\n");
        },
    );
    t.case(
        "フラグ --coverage がなければ、使い方の誤り",
        || {
            let p = Project::new();
            p.file("hozo.toml", "[hozo]\n");
            let got = p.run_linted(&["coverage-analyze"], vec![], vec![]);
            assert_eq!((got.code, got.stdout.as_str()), (64, ""));
        },
    );
}
