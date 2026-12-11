//! 要求（`spec/config.hozo` の `hozo.config.Requirement`）ごとのテスト。

use hozo_common::generated::{Diagnostic, Severity, SourceFile};
use hozo_config::generated::rust_design::{run_requirements, Requirements};
use hozo_config::generated::Loaded;
use hozo_runtime::testing::Suite;

fn load(content: Option<&str>) -> Loaded {
    let file = content.map(|content| SourceFile {
        path: "hozo.toml".to_string(),
        content: content.to_string(),
    });
    hozo_config::ops().load(&file).expect("load")
}

fn default_sources() -> Vec<String> {
    vec!["**/*.hozo".to_string()]
}

/// 断った中身の結果: `sources` は既定の値で、診断は、決まった形の一つ（メッセージは、比べない）。
fn assert_rejected(content: &str) {
    let got = load(Some(content));
    assert_eq!(got.sources, default_sources(), "sources of {content:?}");
    let shapes: Vec<Diagnostic> = got
        .diagnostics
        .into_iter()
        .map(|d| Diagnostic {
            message: String::new(),
            ..d
        })
        .collect();
    let want = vec![Diagnostic {
        severity: Severity::Error,
        code: "CFG_REQ3".to_string(),
        message: String::new(),
        file: Some("hozo.toml".to_string()),
        range: None,
    }];
    assert_eq!(shapes, want, "diagnostics of {content:?}");
}

struct Tests;

impl Requirements for Tests {
    fn config_req1(&self, t: &mut Suite) {
        t.case("no file", || {
            let got = load(None);
            assert_eq!(got.sources, default_sources());
            assert_eq!(got.diagnostics, vec![]);
        });
    }

    fn config_req2(&self, t: &mut Suite) {
        t.case("sources", || {
            let got = load(Some(
                "[hozo]\nsources = [\"spec/**/*.hozo\", \"extra.hozo\"]\n",
            ));
            assert_eq!(got.sources, vec!["spec/**/*.hozo", "extra.hozo"]);
            assert_eq!(got.diagnostics, vec![]);
        });
        t.case("empty sources", || {
            let got = load(Some("[hozo]\nsources = []\n"));
            assert_eq!(got.sources, Vec::<String>::new());
            assert_eq!(got.diagnostics, vec![]);
        });
        for (name, content) in [("no key", "[hozo]\n"), ("no table", "")] {
            t.case(name, || {
                let got = load(Some(content));
                assert_eq!(got.sources, default_sources());
                assert_eq!(got.diagnostics, vec![]);
            });
        }
    }

    fn config_req3(&self, t: &mut Suite) {
        t.case("broken table header", || assert_rejected("[hozo\n"));
    }

    fn config_req4(&self, t: &mut Suite) {
        t.case("hozo is not a table", || assert_rejected("hozo = 1\n"));
        t.case("sources is not an array", || {
            assert_rejected("[hozo]\nsources = \"spec\"\n")
        });
        t.case("sources has a non-string", || {
            assert_rejected("[hozo]\nsources = [\"spec\", 1]\n")
        });
    }
}

#[test]
fn requirements() {
    run_requirements(&Tests);
}
