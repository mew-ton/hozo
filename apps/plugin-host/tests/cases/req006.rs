//! `Requirement.PLUGINHOST_REQ6` のケース。

use super::*;

pub(super) fn pluginhost_req6(t: &mut Suite) {
    t.case("並びの順に、一つずつ送る。answers は、送った順", || {
            let queries = [query("ts"), query("go")];
            let go = r#"{"recognized":false,"files":[{"path":"a","lines":[{"start":1,"end":1},{"start":2,"end":2147483647}]}]}"#;
            let (got, runs) = cover(&queries, &[("coverage go", exited(0, go)), ("coverage ts", exited(0, READ))]);
            assert_eq!(runs, ["coverage ts", "coverage go"]);
            let got = got.unwrap();
            assert_eq!(got.diagnostics, vec![]);
            let plugins: Vec<&str> = got.answers.iter().map(|each| each.query.plugin.name.as_str()).collect();
            assert_eq!(plugins, ["ts", "go"]);
            assert_eq!(got.answers[0].query, queries[0]);
            assert!(got.answers[0].response.recognized);
            assert!(!got.answers[1].response.recognized);
            assert_eq!(got.answers[1].response.files[0].lines.len(), 2);
        });
    t.case(
        "送るものがなければ、何も動かさない",
        || {
            let (got, runs) = cover(&[], &[]);
            assert_eq!(runs, Vec::<String>::new());
            assert_eq!(got.unwrap().answers, vec![]);
        },
    );
    for (code, want) in [("protocol", "MAN_REQ1"), ("unsupported", "MAN_REQ4")] {
        t.case(
            &format!("断り {code}: 診断にして、後ろにも送る"),
            || {
                let (got, runs) = cover(
                    &[query("ts"), query("go")],
                    &[
                        ("coverage ts", refused(code)),
                        ("coverage go", exited(0, READ)),
                    ],
                );
                assert_eq!(runs, ["coverage ts", "coverage go"]);
                let got = got.unwrap();
                assert_eq!(got.answers.len(), 1);
                assert_eq!(got.answers[0].query.plugin.name, "go");
                let [found] = got.diagnostics.as_slice() else {
                    panic!("want one, got {:?}", got.diagnostics);
                };
                assert_eq!(
                    (found.severity.clone(), found.code.as_str()),
                    (Severity::Error, want)
                );
                assert_eq!(found.file.as_deref(), Some("plugins/ts/hozo-plugin.toml"));
                assert_eq!(found.range, None);
            },
        );
    }
    t.case(
        "終了コード 2 で、断りの応答でなければ、MalformedOutput で、そこで終わる",
        || {
            let (got, runs) = cover(
                &[query("ts"), query("go")],
                &[("coverage ts", exited(2, READ))],
            );
            assert_eq!(thrown::<MalformedOutput>(&got).plugin, "ts");
            assert_eq!(runs, ["coverage ts"]);
        },
    );
    for ended in [exited(1, READ), stopped("unreachable")] {
        t.case(
            &format!(
                "ほかの終わり方（{:?}）は、Crashed で、そこで終わる",
                ended.code
            ),
            || {
                let (got, runs) = cover(
                    &[query("ts"), query("go")],
                    &[("coverage ts", ended.clone())],
                );
                let crashed = thrown::<Crashed>(&got);
                assert_eq!(crashed.plugin, "ts");
                assert!(!crashed.reason.is_empty());
                assert_eq!(runs, ["coverage ts"]);
            },
        );
    }
}
