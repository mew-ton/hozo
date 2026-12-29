//! `Requirement.PLUGINHOST_REQ4` のケース。

use super::*;

pub(super) fn pluginhost_req4(t: &mut Suite) {
    for stdout in [
        "",
        "[]",
        r#"{"files":[]}"#,
        r#"{"recognized":true}"#,
        r#"{"recognized":null,"files":[]}"#,
        r#"{"recognized":"yes","files":[]}"#,
        r#"{"recognized":true,"files":null}"#,
        r#"{"recognized":true,"files":{}}"#,
        r#"{"recognized":true,"files":[]} 1"#,
        r#"{"recognized":true,"files":[{"lines":[]}]}"#,
        r#"{"recognized":true,"files":[{"path":1,"lines":[]}]}"#,
        r#"{"recognized":true,"files":[{"path":"a"}]}"#,
        r#"{"recognized":true,"files":[{"path":"a","lines":null}]}"#,
        r#"{"recognized":true,"files":[{"path":"a","lines":[{"start":1}]}]}"#,
        r#"{"recognized":true,"files":[{"path":"a","lines":[{"start":"1","end":1}]}]}"#,
        r#"{"recognized":true,"files":[{"path":"a","lines":[{"start":0,"end":1}]}]}"#,
        r#"{"recognized":true,"files":[{"path":"a","lines":[{"start":1.5,"end":2}]}]}"#,
        r#"{"recognized":true,"files":[{"path":"a","lines":[{"start":2,"end":1}]}]}"#,
        r#"{"recognized":true,"files":[{"path":"a","lines":[{"start":1,"end":2147483648}]}]}"#,
        r#"{"recognized":true,"files":[{"path":"a","lines":[]},{"path":"b","lines":[{"start":1,"end":1},{"start":-1,"end":1}]}]}"#,
    ] {
        t.case(&format!("coverage: {stdout}"), || {
            let (got, _) = cover(&[query("go")], &[("coverage go", exited(0, stdout))]);
            assert_eq!(thrown::<MalformedOutput>(&got).plugin, "go");
        });
    }
    t.case("coverage: UTF-8 でない", || {
        let ended = Ended {
            code: Some(0),
            stdout: None,
            failure: None,
        };
        let (got, _) = cover(&[query("go")], &[("coverage go", ended)]);
        assert_eq!(thrown::<MalformedOutput>(&got).plugin, "go");
    });
    t.case("coverage: 型にないフィールドと、後ろの空白", || {
            let stdout = r#"{"more":1,"recognized":true,"files":[{"path":"a","lines":[{"start":1,"end":1,"x":1}],"y":2}]} "#;
            let (got, _) = cover(&[query("go")], &[("coverage go", exited(0, stdout))]);
            assert_eq!(got.unwrap().answers[0].response.files[0].path, "a");
        });

    t.case("UTF-8 でない", || {
        let ended = Ended {
            code: Some(0),
            stdout: None,
            failure: None,
        };
        let asked = ask(&[http()], &using_http(), &[], &[("read http", ended)]);
        asked.assert_malformed("http");
    });
    for stdout in [
        "",
        "null",
        "[]",
        r#"{"errors":[],"warnings":[]} {}"#,
        r#"{"errors":[]}"#,
        r#"{"warnings":[]}"#,
        r#"{"errors":null,"warnings":[]}"#,
        r#"{"errors":[],"warnings":null}"#,
        r#"{"errors":{},"warnings":[]}"#,
        r#"{"errors":[null],"warnings":[]}"#,
        r#"{"errors":[{"message":"m"}],"warnings":[]}"#,
        r#"{"errors":[{"code":null,"message":"m"}],"warnings":[]}"#,
        r#"{"errors":[{"code":"A_REQ1"}],"warnings":[]}"#,
        r#"{"errors":[{"code":"A_REQ1","at":1,"message":"m"}],"warnings":[]}"#,
        r#"{"errors":[],"warnings":[{}]}"#,
        r#"{"errors":[],"warnings":[{"code":1,"message":"m"}]}"#,
    ] {
        t.case(&format!("read: {stdout}"), || {
            answered(stdout).assert_malformed("http");
        });
    }
    t.case(
        "read: なくてよいものと、型にないフィールドと、後ろの空白",
        || {
            let stdout = concat!(
                r#"{"more":1,"errors":[{"code":"A_REQ1","at":null,"message":"m","severity":"x"}],"#,
                r#""warnings":[{"code":null,"at":null,"message":"n"}]}"#,
                " \n"
            );
            let asked = answered(stdout);
            assert_eq!(
                asked.outcome().diagnostics,
                [error("A_REQ1", "m"), warning("PLG_REQ4", "http: n")]
            );
        },
    );
    let one = r#"{"files":[],"warnings":[]}"#;
    for stdout in [
        r#"{}"#.to_string(),
        r#"{"outputs":null}"#.to_string(),
        format!(r#"{{"outputs":[{{"results":[{one},{one}]}}]}}"#),
        format!(
            r#"{{"outputs":[{{"results":[{one},{one}]}},{{"results":[{one}]}},{{"results":[]}}]}}"#
        ),
        format!(r#"{{"outputs":[{{"results":[{one}]}},{{"results":[{one}]}}]}}"#),
        format!(r#"{{"outputs":[{{"results":[{one},{one}]}},{{"results":[{one},{one}]}}]}}"#),
        format!(r#"{{"outputs":[{{"results":[{one},{one}]}},{{}}]}}"#),
        format!(r#"{{"outputs":[{{"results":[{one},{one}]}},{{"results":[{{"files":[]}}]}}]}}"#),
        format!(r#"{{"outputs":[{{"results":[{one},{one}]}},{{"results":null}}]}}"#),
        format!(
            r#"{{"outputs":[{{"results":[{one},{one}]}},{{"results":[{{"files":null,"warnings":[]}}]}}]}}"#
        ),
        format!(
            r#"{{"outputs":[{{"results":[{one},{one}]}},{{"results":[{{"files":[],"warnings":null}}]}}]}}"#
        ),
        format!(
            r#"{{"outputs":[{{"results":[{one},{one}]}},{{"results":[{{"files":[{{"path":"a"}}],"warnings":[]}}]}}]}}"#
        ),
    ] {
        t.case(&format!("emit: {stdout}"), || {
            built(&stdout).assert_malformed("go");
        });
    }
    t.case(
        "emit: トランスパイラのない出力の results が null",
        || {
            let asked = ask(
                &[],
                &program(vec![]),
                &[order("go", &[&[]])],
                &[("emit go", exited(0, r#"{"outputs":[{"results":null}]}"#))],
            );
            asked.assert_malformed("go");
        },
    );
    t.case("emit: errors は、null でもよい", || {
            let stdout = format!(
                r#"{{"outputs":[{{"results":[{one},{one}]}},{{"results":[{{"files":[],"warnings":[],"errors":null}}]}}]}}"#
            );
            assert_eq!(built(&stdout).outcome().answers.len(), 1);
        });
}
