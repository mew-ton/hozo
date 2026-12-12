//! 設定のツールの、要求ごとのテスト（`spec/config.hozo` の `hozo.config.Requirement`）。
//!
//! 相乗り `rust-design` が出す口 `Requirements` を実装し、`run_requirements` で走らせる。期待する値は、仕様から、手で書く:
//!
//! - 既定の `sources` は、`main/docs/config.md`「形」の鍵 `sources` の既定（`["**/*.hozo"]`）。
//! - 返す診断は、どれも、重さが error、コードが `CFG_REQ3`、ファイルが、受け取ったファイルのパスで、位置を持たない
//!   （`spec/config.hozo` の頭のコメント）。メッセージの文面は、仕様が決めていないので、空でないことだけを確かめる。

use hozo_common::generated::{Diagnostic, Severity, SourceFile};
use hozo_config::generated::rust_design::{run_requirements, Requirements};
use hozo_config::generated::Loaded;
use hozo_runtime::testing::Suite;

/// 受け取ったファイルのパス。診断のファイルが、決まった名前（`hozo.toml`）でなく、受け取ったパスであることが分かる値にする。
const PATH: &str = "conf/project.toml";

/// 既定の `sources`（`main/docs/config.md`「形」の鍵 `sources`）。
fn default_sources() -> Vec<String> {
    vec!["**/*.hozo".to_string()]
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(ToString::to_string).collect()
}

/// 設定のファイルの中身 `content` を、パス `PATH` のファイルとして読む。
fn load(content: &str) -> Loaded {
    load_file(Some(SourceFile {
        path: PATH.to_string(),
        content: content.to_string(),
    }))
}

fn load_file(file: Option<SourceFile>) -> Loaded {
    match hozo_config::ops().load(&file) {
        Ok(loaded) => loaded,
        Err(err) => panic!("want no error, got {err}"),
    }
}

/// 診断のない結果で、`sources` が `want` であることを確かめる。
fn assert_accepted(content: &str, want: &[&str]) {
    assert_eq!(
        load(content),
        Loaded {
            sources: strings(want),
            diagnostics: vec![],
        },
        "content: {content:?}"
    );
}

/// 断った結果であることを確かめる: 診断は、ちょうど一つで、`sources` は、既定の値。
fn assert_rejected(content: &str) {
    let got = load(content);
    assert_eq!(got.sources, default_sources(), "content: {content:?}");
    assert_eq!(
        got.diagnostics.len(),
        1,
        "content: {content:?}, diagnostics: {:?}",
        got.diagnostics
    );
    let d = &got.diagnostics[0];
    assert!(
        !d.message.is_empty(),
        "content: {content:?}: the message is empty"
    );
    assert_eq!(
        *d,
        Diagnostic {
            severity: Severity::Error,
            code: "CFG_REQ3".to_string(),
            message: d.message.clone(),
            file: Some(PATH.to_string()),
            range: None,
        },
        "content: {content:?}"
    );
}

struct Config;

impl Requirements for Config {
    fn config_req1(&self, t: &mut Suite) {
        t.case(
            "ファイルがなければ、既定の値で、診断はない",
            || {
                assert_eq!(
                    load_file(None),
                    Loaded {
                        sources: default_sources(),
                        diagnostics: vec![],
                    }
                );
            },
        );
    }

    fn config_req2(&self, t: &mut Suite) {
        t.case(
            "書いた並びが、そのまま sources になる",
            || {
                assert_accepted(
                    "[hozo]\nsources = [\"z/*.hozo\", \"a/**/*.hozo\", \"m.hozo\"]\n",
                    &["z/*.hozo", "a/**/*.hozo", "m.hozo"],
                );
            },
        );
        t.case(
            "同じ文字列を二度書いても、書いた並びのまま",
            || {
                assert_accepted(
                    "[hozo]\nsources = [\"a.hozo\", \"b.hozo\", \"a.hozo\"]\n",
                    &["a.hozo", "b.hozo", "a.hozo"],
                );
            },
        );
        t.case("空の配列は、空の sources", || {
            assert_accepted("[hozo]\nsources = []\n", &[]);
        });
        t.case(
            "テーブル hozo は、どの書き方でもよい",
            || {
                assert_accepted("hozo = { sources = [\"x.hozo\"] }\n", &["x.hozo"]);
                assert_accepted("hozo.sources = [\"x.hozo\"]\n", &["x.hozo"]);
            },
        );
        t.case("テーブル hozo がなければ、既定の値", || {
            assert_accepted("", &["**/*.hozo"]);
            assert_accepted("# 何も書かない\n", &["**/*.hozo"]);
            assert_accepted("[[emit]]\nnamespace = \"a\"\n", &["**/*.hozo"]);
        });
        t.case("鍵 sources がなければ、既定の値", || {
            assert_accepted("[hozo]\n", &["**/*.hozo"]);
            assert_accepted("[hozo]\nplugin_dirs = [\"plugins\"]\n", &["**/*.hozo"]);
        });
        t.case("ほかの鍵は、読まず、確かめない", || {
            // 知らない鍵
            assert_accepted("unknown = 1\n[hozo]\nsources = [\"a.hozo\"]\nnope = true\n[server]\nx = 1\n", &["a.hozo"]);
            // ほかの鍵の、値の型の違い
            assert_accepted(
                "emit = 3\n[hozo]\nplugin_dirs = 5\nvocabularies = \"design\"\nprojects = [1, 2]\nmax_bindings = \"many\"\nsources = [\"a.hozo\"]\n",
                &["a.hozo"],
            );
            // 単位と、オプション
            assert_accepted(
                "[hozo]\nsources = [\"a.hozo\"]\n[options.rust]\ncrate = 1\n[[emit]]\nout = \"..\"\nwhat = 1979-05-27\n",
                &["a.hozo"],
            );
            // sources がなくても、同じ
            assert_accepted("[hozo]\nplugin_dirs = 5\n[[emit]]\nout = 1\n", &["**/*.hozo"]);
        });
    }

    fn config_req3(&self, t: &mut Suite) {
        t.case(
            "TOML として読めない中身は、診断を一つ返し、既定の値",
            || {
                assert_rejected("[hozo\nsources = [\"a.hozo\"]\n");
                assert_rejected("[hozo]\nsources = [\"a.hozo\"\n");
                assert_rejected("[hozo]\nsources = \n");
                assert_rejected("this is not toml\n");
            },
        );
        t.case(
            "同じ鍵を二度書いた中身は、TOML として読めない",
            || {
                assert_rejected("[hozo]\nsources = [\"a.hozo\"]\nsources = [\"b.hozo\"]\n");
                assert_rejected("[hozo]\nsources = [\"a.hozo\"]\n[hozo]\nplugin_dirs = []\n");
            },
        );
        t.case(
            "読めない所が、いくつあっても、診断は一つ",
            || {
                assert_rejected("[hozo\nsources = \n= 3\n[[emit\n");
            },
        );
        t.case(
            "読めない所が、sources と別の所でも、sources は既定の値",
            || {
                assert_rejected("[hozo]\nsources = [\"a.hozo\"]\n[[emit]]\nout = \n");
            },
        );
    }

    fn config_req4(&self, t: &mut Suite) {
        t.case(
            "hozo がテーブルでなければ、診断を一つ返し、既定の値",
            || {
                assert_rejected("hozo = 1\n");
                assert_rejected("hozo = \"sources\"\n");
                assert_rejected("hozo = true\n");
                assert_rejected("hozo = [\"a.hozo\"]\n");
                // テーブルの配列
                assert_rejected("[[hozo]]\nsources = [\"a.hozo\"]\n");
            },
        );
        t.case(
            "hozo.sources が配列でなければ、診断を一つ返し、既定の値",
            || {
                assert_rejected("[hozo]\nsources = \"a.hozo\"\n");
                assert_rejected("[hozo]\nsources = 1\n");
                assert_rejected("[hozo]\nsources = false\n");
                assert_rejected("[hozo]\nsources = { a = \"a.hozo\" }\n");
                assert_rejected("[hozo.sources]\na = \"a.hozo\"\n");
            },
        );
        t.case(
            "hozo.sources の要素に、文字列でないものがあれば、診断を一つ返し、既定の値",
            || {
                assert_rejected("[hozo]\nsources = [1]\n");
                assert_rejected("[hozo]\nsources = [\"a.hozo\", 1]\n");
                assert_rejected("[hozo]\nsources = [1, \"a.hozo\", true]\n");
                assert_rejected("[hozo]\nsources = [[\"a.hozo\"]]\n");
                assert_rejected("[hozo]\nsources = [{ glob = \"a.hozo\" }]\n");
            },
        );
        t.case("ほかの鍵が正しくても、同じ", || {
            assert_rejected(
                "[hozo]\nplugin_dirs = [\"plugins\"]\nsources = 1\n[[emit]]\nnamespace = \"a\"\n",
            );
        });
    }
}

#[test]
fn requirements() {
    run_requirements(&Config);
}
