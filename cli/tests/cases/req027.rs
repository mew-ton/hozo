//! `Requirement.CLI_REQ27` のケース。

use super::*;

pub(super) fn cli_req27(t: &mut Suite) {
    const BUILD: [&str; 4] = ["build", "--no-emit", "--format", "json"];
    const WARNED: &str = r#"{
      "severity": "warning",
      "code": "DOC_REQ1",
      "message": "m",
      "file": "a.hozo",
      "range": {
        "start": {
          "line": 2,
          "col": 3
        },
        "end": {
          "line": 2,
          "col": 5
        }
      }
    }"#;
    let warned = || warning("DOC_REQ1", "m", Some("a.hozo"), span((2, 3), (2, 5)));
    t.case("`build` の成功は、結果の JSON を、標準出力に", || {
            let got = Project::new().run_linted(&BUILD, vec![warned()], vec![]);
            got.assert_passed(&format!(
                "{{\n  \"warnings\": [\n    {WARNED}\n  ],\n  \"written\": [],\n  \"removed\": []\n}}\n"
            ));
        });
    t.case("`build` の例外は、例外の名前と値の JSON を、標準エラーに", || {
            let failed = error("RES_REQ1", "m", None, None);
            let got = Project::new().run_linted(&BUILD, vec![failed], vec![]);
            got.assert_failed(
                1,
                "{\n  \"error\": \"hozo.cli.CheckFailed\",\n  \"value\": {\n    \"diagnostics\": [\n      {\n        \"severity\": \"error\",\n        \"code\": \"RES_REQ1\",\n        \"message\": \"m\"\n      }\n    ]\n  }\n}\n",
            );
        });
    t.case("`coverage-analyze` も、同じ", || {
        let p = Project::new();
        p.file("hozo.toml", "[hozo]\n");
        let args = [
            "coverage-analyze",
            "--coverage",
            "cover.out",
            "--format",
            "json",
        ];
        p.run_linted(&args, vec![], vec![])
            .assert_passed("{\n  \"warnings\": [],\n  \"ran\": []\n}\n");
    });
    t.case("`text` は、行で出す", || {
        let args = ["build", "--no-emit", "--format", "text"];
        let got = Project::new().run_linted(&args, vec![], vec![]);
        got.assert_passed("0 errors, 0 warnings\n");
    });
    t.case("ほかの値は、使い方の誤り", || {
        let args = ["build", "--no-emit", "--format", "xml"];
        let got = Project::new().run_linted(&args, vec![], vec![]);
        assert_eq!((got.code, got.stdout.as_str()), (64, ""));
    });
}
