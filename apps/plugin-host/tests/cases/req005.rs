//! `Requirement.PLUGINHOST_REQ5` のケース。

use super::*;

pub(super) fn pluginhost_req5(t: &mut Suite) {
    let shop = || Some(FILE.to_string());
    for (at, file, range) in [
        ("null", None, None),
        (r#""""#, None, None),
        (r#""shop.Order""#, shop(), Some((3, 1, 3, 9))),
        (r#""shop.Missing""#, None, None),
        (r#""spec/shop.hozo:7:2""#, shop(), Some((7, 2, 7, 2))),
        (
            r#""hozo:plugin/http/http.hozo:4:5""#,
            Some(VOCABULARY.to_string()),
            Some((4, 5, 4, 5)),
        ),
        (r#""other.hozo:7:2""#, Some("other.hozo".to_string()), None),
        (r#""spec/shop.hozo:0:2""#, None, None),
        (r#""spec/shop.hozo:7:0""#, None, None),
        (r#""spec/shop.hozo:7:x""#, None, None),
        (r#""spec/shop.hozo:7""#, None, None),
        (r#""spec/shop.hozo""#, shop(), None),
        (
            r#""hozo:plugin/http/http.hozo""#,
            Some(VOCABULARY.to_string()),
            None,
        ),
        (r#""other.hozo""#, None, None),
    ] {
        t.case(&format!("位置 {at}"), || {
            assert_eq!(located(at), (file.clone(), range));
        });
    }
    t.case("read: errors、warnings の順で、code のない警告に、プラグインの名前", || {
            let stdout = concat!(
                r#"{"warnings":[{"code":"W_REQ1","message":"w1"},{"message":"w2"},{"code":"","message":"w3"}],"#,
                r#""errors":[{"code":"E_REQ1","message":"e1"},{"code":"E_REQ2","message":"e2"}]}"#
            );
            let want = [
                error("E_REQ1", "e1"),
                error("E_REQ2", "e2"),
                warning("W_REQ1", "w1"),
                warning("PLG_REQ4", "http: w2"),
                warning("PLG_REQ4", "http: w3"),
            ];
            assert_eq!(answered(stdout).outcome().diagnostics, want);
        });
    t.case("emit: 結果ごとの順で、宣言の位置は、送った仕様で引く", || {
            let result = |name: &str| {
                format!(
                    r#"{{"files":[],"warnings":[{{"message":"{name}"}}],"errors":[{{"code":"E_REQ1","at":"shop.Order","message":"{name}"}}]}}"#
                )
            };
            let stdout = format!(
                r#"{{"outputs":[{{"results":[{},{}]}},{{"results":[{}]}}]}}"#,
                result("a"),
                result("b"),
                result("c")
            );
            let decls = program(vec![model("shop.Order", 5, &[], &[])]);
            let asked = ask(
                &[],
                &program(vec![]),
                &[order_on("go", &[&["go", "go-http-server"], &["ts"]], decls)],
                &[("emit go", exited(0, &stdout))],
            );
            let placed = |message: &str| {
                let range = Some((5, 1, 5, 9));
                diagnostic(Severity::Error, "E_REQ1", message, Some(FILE), range)
            };
            let want = [
                placed("a"),
                warning("PLG_REQ4", "go: a"),
                placed("b"),
                warning("PLG_REQ4", "go-http-server: b"),
                placed("c"),
                warning("PLG_REQ4", "ts: c"),
            ];
            assert_eq!(asked.outcome().diagnostics, want);
        });
    t.case("同じ診断は、read と emit をまたいで、最初の一つ", || {
            let heard = r#"{"errors":[],"warnings":[{"code":"A_REQ1","message":"m"},{"code":"A_REQ1","message":"m"}]}"#;
            let result = concat!(
                r#"{"files":[],"errors":[{"code":"A_REQ1","message":"m"}],"warnings":["#,
                r#"{"code":"A_REQ1","message":"m"},{"code":"A_REQ1","message":"n"},"#,
                r#"{"code":"B_REQ1","message":"m"},{"code":"A_REQ1","at":"spec/shop.hozo","message":"m"}]}"#
            );
            let asked = ask(
                &[http()],
                &using_http(),
                &[order("go", &[&["go"]])],
                &[
                    ("read http", exited(0, heard)),
                    (
                        "emit go",
                        exited(0, &format!(r#"{{"outputs":[{{"results":[{result}]}}]}}"#)),
                    ),
                ],
            );
            let want = [
                warning("A_REQ1", "m"),
                error("A_REQ1", "m"),
                warning("A_REQ1", "n"),
                warning("B_REQ1", "m"),
                diagnostic(Severity::Warning, "A_REQ1", "m", Some(FILE), None),
            ];
            assert_eq!(asked.outcome().diagnostics, want);
        });
}
