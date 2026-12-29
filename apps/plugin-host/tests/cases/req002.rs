//! `Requirement.PLUGINHOST_REQ2` のケース。

use super::*;

pub(super) fn pluginhost_req2(t: &mut Suite) {
    let orders = || [order("ts", &[&["ts"]]), order("go", &[&["go"]])];
    t.case("並びの順に、read の後に送る", || {
        let asked = ask(
            &[http()],
            &using_http(),
            &orders(),
            &[
                (
                    "read http",
                    exited(0, r#"{"errors":[],"warnings":[{"message":"m"}]}"#),
                ),
                ("emit ts", exited(0, DONE)),
                ("emit go", exited(0, DONE)),
            ],
        );
        assert_eq!(asked.runs, ["read http", "emit ts", "emit go"]);
        let sent: Vec<Order> = asked
            .outcome()
            .answers
            .iter()
            .map(|each| each.order.clone())
            .collect();
        assert_eq!(sent, orders());
    });
    t.case("read に error があれば、送らない", || {
        let stdout = r#"{"errors":[{"code":"HTTP_REQ1","message":"m"}],"warnings":[]}"#;
        let asked = ask(
            &[http()],
            &using_http(),
            &orders(),
            &[("read http", exited(0, stdout))],
        );
        assert_eq!(asked.runs, ["read http"]);
        assert_eq!(asked.outcome().answers, []);
        assert_eq!(asked.outcome().diagnostics, [error("HTTP_REQ1", "m")]);
    });
    t.case("emit の error は、後ろの emit を止めない", || {
            let failed = r#"{"outputs":[{"results":[{"files":[],"warnings":[],"errors":[{"code":"TS_REQ1","message":"m"}]}]}]}"#;
            let asked = ask(
                &[],
                &program(vec![]),
                &orders(),
                &[
                    ("emit ts", exited(0, failed)),
                    ("emit go", exited(0, DONE)),
                ],
            );
            assert_eq!(asked.runs, ["emit ts", "emit go"]);
            assert_eq!(asked.outcome().answers.len(), 2);
            assert_eq!(asked.outcome().diagnostics, [error("TS_REQ1", "m")]);
        });
}
