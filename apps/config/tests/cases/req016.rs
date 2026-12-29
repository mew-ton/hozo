//! `Requirement.CONFIG_REQ16` のケース。

use super::*;

pub(super) fn config_req16(t: &mut Suite) {
    let reading = || loaded(&[], &[]);
    let dirs = |got: &Others| -> Vec<(String, bool)> {
        let each = got.projects.iter();
        each.map(|other| (other.dir.clone(), other.direct))
            .collect()
    };
    let passed = |want: &[(&str, bool)]| -> Vec<(String, bool)> {
        want.iter()
            .map(|(dir, direct)| (dir.to_string(), *direct))
            .collect()
    };
    t.case(
        "直接の相手も、その先も読めれば、診断はなく、どれも、解析に渡す",
        || {
            let reach = reach(
                &["other"],
                vec![opened("other", &["../third"]), opened("../third", &[])],
            );
            let got = others(&reading(), &reach);
            assert_eq!(got.diagnostics, vec![]);
            assert_eq!(
                got.projects,
                vec![
                    Other {
                        dir: "other".to_string(),
                        direct: true,
                        files: vec![read("other/spec.hozo")],
                    },
                    Other {
                        dir: "../third".to_string(),
                        direct: false,
                        files: vec![read("../third/spec.hozo")],
                    },
                ]
            );
        },
    );
    t.case(
        "projects がなければ、診断も、渡すプロジェクトも、ない",
        || {
            let got = others(&reading(), &reach(&[], vec![]));
            assert_eq!(got.diagnostics, vec![]);
            assert_eq!(got.projects, vec![]);
        },
    );
    t.case(
        "自分を読む設定は、CFG_REQ23 一つ。ファイルは、設定のファイル",
        || {
            let got = others(&reading(), &reach(&["."], vec![]));
            assert_diagnostics(&got.diagnostics, &[("CFG_REQ23", PATH)]);
            assert_eq!(got.projects, vec![]);
        },
    );
    t.case(
        "相手が、読む側を読む設定は、CFG_REQ23 一つ。その相手は、解析に渡さない",
        || {
            let reach = reach(&["other"], vec![opened("other", &["."])]);
            let got = others(&reading(), &reach);
            assert_diagnostics(&got.diagnostics, &[("CFG_REQ23", PATH)]);
            assert!(got.diagnostics[0].message.contains("other"));
            assert_eq!(got.projects, vec![]);
        },
    );
    t.case(
            "相手の先から、読む側に戻る設定も、CFG_REQ23 一つ。メッセージは、輪の上のディレクトリを、輪の順に含む",
            || {
                let mut reach = reach(
                    &["alpha"],
                    vec![opened("alpha", &["beta"]), opened("beta", &["root"])],
                );
                reach.own = "root".to_string();
                let got = others(&reading(), &reach);
                assert_diagnostics(&got.diagnostics, &[("CFG_REQ23", PATH)]);
                let message = &got.diagnostics[0].message;
                let at = |dir: &str| message.find(dir).unwrap_or_else(|| panic!("{message}"));
                let last = message.rfind("root").unwrap();
                assert!(
                    at("root") < at("alpha") && at("alpha") < at("beta") && at("beta") < last,
                    "message: {message}"
                );
                assert_eq!(got.projects, vec![]);
            },
        );
    t.case(
        "輪は、読む側に戻る、直接の相手ごとに一つ",
        || {
            let reach = reach(
                &["alpha", "beta", "gamma"],
                vec![
                    opened("alpha", &["beta"]),
                    opened("beta", &["."]),
                    opened("gamma", &[]),
                ],
            );
            let got = others(&reading(), &reach);
            assert_diagnostics(
                &got.diagnostics,
                &[("CFG_REQ23", PATH), ("CFG_REQ23", PATH)],
            );
            assert_eq!(dirs(&got), passed(&[("gamma", true)]));
        },
    );
    t.case(
        "`hozo.toml` のない相手は、CFG_REQ22 一つ。その相手は、解析に渡さない",
        || {
            let reach = reach(
                &["gone", "other"],
                vec![absent("gone"), opened("other", &[])],
            );
            let got = others(&reading(), &reach);
            assert_diagnostics(&got.diagnostics, &[("CFG_REQ22", PATH)]);
            assert!(got.diagnostics[0].message.contains("gone"));
            assert_eq!(dirs(&got), passed(&[("other", true)]));
        },
    );
    t.case(
        "設定を読むときか、仕様のファイルを選ぶときに、診断のある相手は、CFG_REQ22 一つ",
        || {
            let mut misread = opened("other", &[]);
            misread.loaded = Some(load("[hozo]\nsources = 1\n"));
            let got = others(&reading(), &reach(&["other"], vec![misread]));
            assert_diagnostics(&got.diagnostics, &[("CFG_REQ22", PATH)]);
            assert_eq!(got.projects, vec![]);
            let mut barren = opened("other", &[]);
            barren.diagnostics = load("[hozo]\nsources = 1\n").diagnostics;
            let got = others(&reading(), &reach(&["other"], vec![barren]));
            assert_diagnostics(&got.diagnostics, &[("CFG_REQ22", PATH)]);
            assert_eq!(got.projects, vec![]);
        },
    );
    t.case(
            "相手の先のプロジェクトが読めなければ、その相手が、CFG_REQ22 一つ。メッセージは、相手と、読めない元を含む",
            || {
                let reach = reach(
                    &["other"],
                    vec![
                        opened("other", &["middle"]),
                        opened("middle", &["../gone"]),
                        absent("../gone"),
                    ],
                );
                let got = others(&reading(), &reach);
                assert_diagnostics(&got.diagnostics, &[("CFG_REQ22", PATH)]);
                let message = &got.diagnostics[0].message;
                assert!(message.contains("other"), "message: {message}");
                assert!(message.contains("../gone"), "message: {message}");
                assert_eq!(got.projects, vec![]);
            },
        );
    t.case(
        "読む側を通らない輪の上の相手と、そこに届く相手は、CFG_REQ22（CFG_REQ23 では、ない）",
        || {
            let reach = reach(
                &["alpha", "outer"],
                vec![
                    opened("alpha", &["beta"]),
                    opened("outer", &["alpha"]),
                    opened("beta", &["alpha"]),
                ],
            );
            let got = others(&reading(), &reach);
            assert_diagnostics(
                &got.diagnostics,
                &[("CFG_REQ22", PATH), ("CFG_REQ22", PATH)],
            );
            assert_eq!(got.projects, vec![]);
        },
    );
    t.case(
        "読めない相手の診断は、直接の相手ごとに一つで、並びは、設定に書いた順",
        || {
            let reach = reach(
                &["zeta", "fine", "alpha"],
                vec![
                    opened("zeta", &["gone"]),
                    opened("fine", &[]),
                    opened("alpha", &["gone"]),
                    absent("gone"),
                ],
            );
            let got = others(&reading(), &reach);
            assert_diagnostics(
                &got.diagnostics,
                &[("CFG_REQ22", PATH), ("CFG_REQ22", PATH)],
            );
            assert!(got.diagnostics[0].message.contains("zeta"));
            assert!(got.diagnostics[1].message.contains("alpha"));
            assert_eq!(dirs(&got), passed(&[("fine", true)]));
        },
    );
    t.case(
        "輪の上の相手は、その先に、読めないプロジェクトがあっても、CFG_REQ23 だけ",
        || {
            let reach = reach(
                &["other"],
                vec![opened("other", &["gone", "."]), absent("gone")],
            );
            let got = others(&reading(), &reach);
            assert_diagnostics(&got.diagnostics, &[("CFG_REQ23", PATH)]);
            assert_eq!(got.projects, vec![]);
        },
    );
    t.case(
        "診断の並びは、輪が先で、読めない相手が後",
        || {
            let reach = reach(
                &["gone", "other"],
                vec![absent("gone"), opened("other", &["."])],
            );
            let got = others(&reading(), &reach);
            let codes: Vec<&str> = got.diagnostics.iter().map(|d| d.code.as_str()).collect();
            assert_eq!(codes, ["CFG_REQ23", "CFG_REQ22"]);
        },
    );
    t.case(
        "解析に渡す並びは、たどった結果の並び。直接の相手かは、設定に書いたかで決まる",
        || {
            let reach = reach(
                &["beta", "alpha"],
                vec![
                    opened("beta", &["third", "alpha"]),
                    opened("alpha", &[]),
                    opened("third", &[]),
                ],
            );
            let got = others(&reading(), &reach);
            assert_eq!(got.diagnostics, vec![]);
            assert_eq!(
                dirs(&got),
                passed(&[("beta", true), ("alpha", true), ("third", false)])
            );
        },
    );
    t.case(
            "読めない相手だけから届くプロジェクトは、渡さない。読める相手からも届くプロジェクトは、渡す",
            || {
                let reach = reach(
                    &["bad", "good"],
                    vec![
                        opened("bad", &["gone", "lonely", "shared"]),
                        opened("good", &["shared"]),
                        absent("gone"),
                        opened("lonely", &[]),
                        opened("shared", &["deep"]),
                        opened("deep", &[]),
                    ],
                );
                let got = others(&reading(), &reach);
                assert_diagnostics(&got.diagnostics, &[("CFG_REQ22", PATH)]);
                assert_eq!(
                    dirs(&got),
                    passed(&[("good", true), ("shared", false), ("deep", false)])
                );
            },
        );
    t.case(
        "診断のファイルは、Loaded.file: 設定のファイルの名前を、決め打ちにしない",
        || {
            let mut elsewhere = reading();
            elsewhere.file = Some("elsewhere/settings.toml".to_string());
            let reach = reach(&["gone", "."], vec![absent("gone")]);
            assert_diagnostics(
                &others(&elsewhere, &reach).diagnostics,
                &[
                    ("CFG_REQ22", "elsewhere/settings.toml"),
                    ("CFG_REQ23", "elsewhere/settings.toml"),
                ],
            );
        },
    );
    t.case(
        "解析のあと: 渡したプロジェクトか、そこに届く、直接の相手ごとに、CFG_REQ22 一つ",
        || {
            let reach = reach(
                &["other", "more", "ring"],
                vec![
                    opened("other", &["../third"]),
                    opened("more", &[]),
                    opened("ring", &[".", "../third"]),
                    opened("../third", &[]),
                ],
            );
            let after = |faults: &[&str]| misread(&reading(), &reach, &strings(faults));
            assert_eq!(after(&[]), vec![]);
            assert_eq!(after(&["nowhere"]), vec![]);
            let got = after(&["../third"]);
            assert_diagnostics(&got, &[("CFG_REQ22", PATH)]);
            assert!(got[0].message.contains("other"));
            assert!(got[0].message.contains("../third"));
            let got = after(&["more", "other"]);
            assert_diagnostics(&got, &[("CFG_REQ22", PATH), ("CFG_REQ22", PATH)]);
            assert!(got[0].message.contains("other"));
            assert!(got[1].message.contains("more"));
        },
    );
    t.case(
        "解析のあと: op `others` が、診断にした相手は、二度、診断にしない",
        || {
            let reach = reach(
                &["early", "late"],
                vec![
                    opened("early", &["gone", "third"]),
                    opened("late", &["third"]),
                    absent("gone"),
                    opened("third", &[]),
                ],
            );
            let before = others(&reading(), &reach);
            assert_diagnostics(&before.diagnostics, &[("CFG_REQ22", PATH)]);
            assert!(before.diagnostics[0].message.contains("early"));
            let got = misread(&reading(), &reach, &strings(&["third"]));
            assert_diagnostics(&got, &[("CFG_REQ22", PATH)]);
            assert!(got[0].message.contains("late"));
            assert_eq!(misread(&reading(), &reach, &strings(&["gone"])), vec![]);
        },
    );
}
