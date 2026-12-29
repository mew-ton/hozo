//! `Requirement.PLUGINHOST_REQ3` のケース。

use super::*;

pub(super) fn pluginhost_req3(t: &mut Suite) {
    for (code, want) in [("protocol", "MAN_REQ1"), ("unsupported", "MAN_REQ4")] {
        t.case(
            &format!("read の断り {code}: 後ろにも送る"),
            || {
                let plugins = [http(), plugin("web", &["design.http"])];
                let asked = ask(
                    &plugins,
                    &using_http(),
                    &[order("go", &[&["go"]])],
                    &[("read http", refused(code)), ("read web", exited(0, QUIET))],
                );
                assert_eq!(asked.runs, ["read http", "read web"]);
                assert_refusal(&asked, want, "plugins/http/hozo-plugin.toml");
            },
        );
        t.case(
            &format!("emit の断り {code}: 後ろにも送る"),
            || {
                let asked = ask(
                    &[],
                    &program(vec![]),
                    &[order("ts", &[&["ts"]]), order("go", &[&["go"]])],
                    &[("emit ts", refused(code)), ("emit go", exited(0, DONE))],
                );
                assert_eq!(asked.runs, ["emit ts", "emit go"]);
                assert_eq!(asked.outcome().answers.len(), 1);
                assert_eq!(asked.outcome().answers[0].order.plugin.name, "go");
                assert_refusal(&asked, want, "plugins/ts/hozo-plugin.toml");
            },
        );
    }
    let not_utf8 = Ended {
        code: Some(2),
        stdout: None,
        failure: None,
    };
    for (name, ended) in [
        ("ほかの code", refused("other")),
        ("応答の形", exited(2, QUIET)),
        ("UTF-8 でない", not_utf8),
    ] {
        t.case(&format!("終了コード 2 で、{name}"), || {
            let plugins = [http(), plugin("web", &["design.http"])];
            let asked = ask(
                &plugins,
                &using_http(),
                &[],
                &[("read http", ended.clone())],
            );
            asked.assert_malformed("http");
            assert_eq!(asked.runs, ["read http"]);
        });
    }
    for (name, ended) in [
        ("終了コード 1", exited(1, QUIET)),
        ("終了コード 3", exited(3, DONE)),
        ("終了コードがない", stopped("unreachable")),
    ] {
        t.case(&format!("read の、{name}"), || {
            let plugins = [http(), plugin("web", &["design.http"])];
            let asked = ask(
                &plugins,
                &using_http(),
                &[],
                &[("read http", ended.clone())],
            );
            asked.assert_crashed("http");
            assert_eq!(asked.runs, ["read http"]);
        });
        t.case(&format!("emit の、{name}"), || {
            let asked = ask(
                &[],
                &program(vec![]),
                &[order("ts", &[&["ts"]]), order("go", &[&["go"]])],
                &[("emit ts", ended.clone())],
            );
            asked.assert_crashed("ts");
            assert_eq!(asked.runs, ["emit ts"]);
        });
    }
}
