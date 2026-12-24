//! 設定のツールの、要求ごとのテスト（`spec/config.hozo` の `hozo.config.Requirement`）。
//!
//! 相乗り `rust-design` が出す口 `Requirements` を実装し、`run_requirements` で走らせる。期待する値は、仕様から、手で書く:
//!
//! - 既定の `sources` は、`main/spec/config.hozo`「形」の鍵 `sources` の既定（`["**/*.hozo"]`）。
//! - 返す診断は、どれも、重さが error で、位置を持たない（`spec/config.hozo` の頭のコメント）。コードとファイルは、決定
//!   CONFIG_ADR3 の「返す診断」と、決定 CONFIG_ADR4 の「断る中身」。メッセージの文面は、仕様が決めていないので、空でないことだけを確かめる。
//! - 上限の既定の値（5 と 3）は、`Requirement.CONFIG_REQ11`。
//! - op `vocabulary` に渡す設定（`Loaded`）は、手で組み立てる: op `load` の結果に、頼らない。
//! - 診断の並びは、比べない（要求は、並びを決めていない）: 返った診断と、期待を、コードとファイルの順に並べ替えてから比べる。
//!   葉の説明が決める、結果の並びは、`tests/testkit.rs` が確かめる。

use hozo_common::generated::{Diagnostic, Severity, SourceFile};
use hozo_config::generated::rust_design::{run_requirements, Requirements};
use hozo_config::generated::{
    Imported, Loaded, Opened, Other, Others, Reach, Selected, VocabularyFile,
};
use hozo_lint::generated::{Level, Limits, Setting};
use hozo_runtime::testing::Suite;

/// 受け取ったファイルのパス。診断のファイルが、決まった名前（`hozo.toml`）でなく、受け取ったパスであることが分かる値にする。
const PATH: &str = "conf/project.toml";

/// 既定の `sources`（`main/spec/config.hozo`「形」の鍵 `sources`）。
fn default_sources() -> Vec<String> {
    vec!["**/*.hozo".to_string()]
}

/// 既定の上限（`Requirement.CONFIG_REQ11`）。
fn default_limits() -> Limits {
    limits(5, 3)
}

fn limits(max_bindings: i64, max_nesting: i64) -> Limits {
    Limits {
        max_bindings,
        max_nesting,
    }
}

fn setting(key: &str, level: Level) -> Setting {
    Setting {
        key: key.to_string(),
        level,
    }
}

/// `hozo.toml` の中身 `content` の、上限が `want` で、診断がないことを確かめる。
fn assert_limits(content: &str, want: Limits) {
    let got = load(content);
    assert_eq!(got.limits, want, "content: {content:?}");
    assert_eq!(got.diagnostics, vec![], "content: {content:?}");
}

/// `hozo.toml` の中身 `content` の、規則の重さの設定が `want` で、診断がないことを確かめる。
fn assert_settings(content: &str, want: &[Setting]) {
    let got = load(content);
    assert_eq!(got.settings, want, "content: {content:?}");
    assert_eq!(got.diagnostics, vec![], "content: {content:?}");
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
    let got = load(content);
    assert_eq!(got.sources, strings(want), "content: {content:?}");
    assert_eq!(got.diagnostics, vec![], "content: {content:?}");
}

/// 診断 `d` が、重さ error、コード `code`、ファイル `file` で、位置を持たず、メッセージが空でないことを確かめる。
fn assert_diagnostic(d: &Diagnostic, code: &str, file: &str) {
    assert!(!d.message.is_empty(), "the message is empty: {d:?}");
    assert_eq!(
        *d,
        Diagnostic {
            severity: Severity::Error,
            code: code.to_string(),
            message: d.message.clone(),
            file: Some(file.to_string()),
            range: None,
        }
    );
}

/// 診断 `got` が、`want`（コードとファイル）と、数も含めて同じであることを確かめる。並びは、比べない。
fn assert_diagnostics(got: &[Diagnostic], want: &[(&str, &str)]) {
    assert_eq!(got.len(), want.len(), "diagnostics: {got:#?}");
    let mut got: Vec<&Diagnostic> = got.iter().collect();
    got.sort_by(|a, b| (&a.code, &a.file).cmp(&(&b.code, &b.file)));
    let mut want = want.to_vec();
    want.sort_unstable();
    for (d, (code, file)) in got.iter().zip(want) {
        assert_diagnostic(d, code, file);
    }
}

/// `hozo.toml` の中身 `content` の、`pluginDirs`、`vocabularies`、`transpilers` が、`want` で、診断がないことを確かめる。
fn assert_keys(content: &str, want: (&[&str], &[&str], &[&str])) {
    let got = load(content);
    let keys = (got.plugin_dirs, got.vocabularies, got.transpilers);
    assert_eq!(
        keys,
        (strings(want.0), strings(want.1), strings(want.2)),
        "content: {content:?}"
    );
    assert_eq!(got.diagnostics, vec![], "content: {content:?}");
}

/// 読んだ設定: 設定のファイルは `PATH`、`pluginDirs` は `plugins`。
fn loaded(vocabularies: &[&str], transpilers: &[&str]) -> Loaded {
    Loaded {
        file: Some(PATH.to_string()),
        sources: default_sources(),
        imports: vec![],
        projects: vec![],
        plugin_dirs: strings(&["plugins"]),
        vocabularies: strings(vocabularies),
        transpilers: strings(transpilers),
        limits: default_limits(),
        settings: vec![],
        diagnostics: vec![],
    }
}

/// マニフェストのファイル: ディレクトリ `dir`（`plugins/http` など）の `hozo-plugin.toml`。
fn manifest_in(dir: &str, content: &str) -> SourceFile {
    SourceFile {
        path: format!("{dir}/hozo-plugin.toml"),
        content: content.to_string(),
    }
}

/// マニフェストのファイル: `plugins/<name>/hozo-plugin.toml`。
fn manifest(name: &str, content: &str) -> SourceFile {
    manifest_in(&format!("plugins/{name}"), content)
}

fn vocabulary(loaded: &Loaded, manifests: &[SourceFile]) -> Selected {
    match hozo_config::ops().vocabulary(loaded, &manifests.to_vec()) {
        Ok(selected) => selected,
        Err(err) => panic!("want no error, got {err}"),
    }
}

/// 語彙のファイル: プラグイン `plugin`（ディレクトリは `plugins/<plugin>`）の、マニフェストからの相対パス `relative`。挙げた
/// マニフェストは、`plugins/<plugin>/hozo-plugin.toml`。
fn file(plugin: &str, relative: &str) -> VocabularyFile {
    VocabularyFile {
        location: format!("plugins/{plugin}/{relative}"),
        path: format!("hozo:plugin/{plugin}/{relative}"),
        manifest: format!("plugins/{plugin}/hozo-plugin.toml"),
    }
}

/// 語彙 http を配るプラグイン http、語彙 valid を配るプラグイン valid、語彙を二つ配るプラグイン design、トランスパイラ `go` を
/// 提供し、語彙 `spec/go.hozo` を配るプラグイン go、トランスパイラ `go-http`（`requires` は `go`、`go-valid`、`http`）を提供する
/// プラグイン go-http、トランスパイラ `go-valid`（`requires` は `go`、`valid`）を提供するプラグイン go-valid。
fn plugins() -> Vec<SourceFile> {
    vec![
        manifest(
            "http",
            "name = \"http\"\nvocabulary = [\"spec/http.hozo\"]\n",
        ),
        manifest("valid", "vocabulary = [\"spec/valid.hozo\"]\n"),
        manifest(
            "design",
            "vocabulary = [\"spec/prd.hozo\", \"spec/adr.hozo\"]\n",
        ),
        manifest(
            "go",
            "vocabulary = [\"spec/go.hozo\"]\n[[transpiler]]\nname = \"go\"\nrequires = []\n",
        ),
        manifest(
            "go-http",
            "[[transpiler]]\nname = \"go-http\"\nrequires = [\"go\", \"go-valid\", \"http\"]\n",
        ),
        manifest(
            "go-valid",
            "[[transpiler]]\nname = \"go-valid\"\nrequires = [\"go\", \"valid\"]\n",
        ),
    ]
}

/// 設定 `loaded` と、マニフェスト `manifests` から選んだ語彙のファイルが、`want` で、診断がないことを確かめる。
fn assert_selected(loaded: &Loaded, manifests: &[SourceFile], want: &[VocabularyFile]) {
    let got = vocabulary(loaded, manifests);
    assert_eq!(got.files, want, "loaded: {loaded:?}");
    assert_eq!(got.diagnostics, vec![], "loaded: {loaded:?}");
}

/// 読めたファイル: パス `path`（`VocabularyFile.path`）。
fn read(path: &str) -> SourceFile {
    SourceFile {
        path: path.to_string(),
        content: String::new(),
    }
}

fn missing(chosen: &[VocabularyFile], files: &[SourceFile]) -> Vec<Diagnostic> {
    match hozo_config::ops().missing(&chosen.to_vec(), &files.to_vec()) {
        Ok(diagnostics) => diagnostics,
        Err(err) => panic!("want no error, got {err}"),
    }
}

/// glob `pattern` と、それに合ったファイル（パスが `paths`）。
fn imported(pattern: &str, paths: &[&str]) -> Imported {
    Imported {
        pattern: pattern.to_string(),
        files: paths.iter().map(|path| read(path)).collect(),
    }
}

fn barren(loaded: &Loaded, imported: &[Imported]) -> Vec<Diagnostic> {
    match hozo_config::ops().barren(loaded, &imported.to_vec()) {
        Ok(diagnostics) => diagnostics,
        Err(err) => panic!("want no error, got {err}"),
    }
}

/// たどって届いたプロジェクト `dir`: 設定があり、診断がなく、仕様のファイルは `<dir>/spec.hozo`。`projects` の先は `reads`。
fn opened(dir: &str, reads: &[&str]) -> Opened {
    Opened {
        dir: dir.to_string(),
        loaded: Some(loaded(&[], &[])),
        reads: strings(reads),
        files: vec![read(&format!("{dir}/spec.hozo"))],
        diagnostics: vec![],
    }
}

/// たどった先 `dir` に、`hozo.toml` がない。
fn absent(dir: &str) -> Opened {
    Opened {
        dir: dir.to_string(),
        loaded: None,
        reads: vec![],
        files: vec![],
        diagnostics: vec![],
    }
}

/// たどった結果: 読む側のディレクトリは `.`。
fn reach(direct: &[&str], projects: Vec<Opened>) -> Reach {
    Reach {
        own: ".".to_string(),
        direct: strings(direct),
        projects,
    }
}

fn others(loaded: &Loaded, reach: &Reach) -> Others {
    match hozo_config::ops().others(loaded, reach) {
        Ok(others) => others,
        Err(err) => panic!("want no error, got {err}"),
    }
}

fn misread(loaded: &Loaded, reach: &Reach, faults: &[String]) -> Vec<Diagnostic> {
    match hozo_config::ops().misread(loaded, reach, &faults.to_vec()) {
        Ok(diagnostics) => diagnostics,
        Err(err) => panic!("want no error, got {err}"),
    }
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
                        file: None,
                        sources: default_sources(),
                        imports: vec![],
                        projects: vec![],
                        plugin_dirs: vec![],
                        vocabularies: vec![],
                        transpilers: vec![],
                        limits: default_limits(),
                        settings: vec![],
                        diagnostics: vec![],
                    }
                );
            },
        );
        t.case(
            "ファイルがあれば、file は、受け取ったファイルのパス",
            || {
                assert_eq!(load("").file, Some(PATH.to_string()));
            },
        );
        t.case(
            "中身に誤りがあっても、file は、受け取ったファイルのパス",
            || {
                assert_eq!(load("[hozo]\nsources = 1\n").file, Some(PATH.to_string()));
                assert_eq!(load("[hozo\n").file, Some(PATH.to_string()));
                assert_eq!(
                    load("[hozo]\nplugin_dirs = 5\n").file,
                    Some(PATH.to_string())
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
                "emit = 3\n[hozo]\nroot = [1, 2]\nwatch = \"many\"\nsources = [\"a.hozo\"]\n",
                &["a.hozo"],
            );
            // 単位と、オプション
            assert_accepted(
                "[hozo]\nsources = [\"a.hozo\"]\n[options.rust]\ncrate = 1\n[[emit]]\nout = \"..\"\nwhat = 1979-05-27\n",
                &["a.hozo"],
            );
            // sources がなくても、同じ
            assert_accepted("[hozo]\nroot = 5\n[[emit]]\nout = 1\n", &["**/*.hozo"]);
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
    fn config_req5(&self, t: &mut Suite) {
        t.case(
            "書いた並びが、そのまま pluginDirs と vocabularies になる",
            || {
                assert_keys(
                    "[hozo]\nplugin_dirs = [\"z\", \"vendor/plugins\", \"a\"]\nvocabularies = [\"http\", \"design\", \"db\"]\n",
                    (&["z", "vendor/plugins", "a"], &["http", "design", "db"], &[]),
                );
            },
        );
        t.case(
            "同じ文字列を二度書いても、書いた並びのまま",
            || {
                assert_keys(
                    "[hozo]\nplugin_dirs = [\"a\", \"b\", \"a\"]\nvocabularies = [\"http\", \"http\"]\n",
                    (&["a", "b", "a"], &["http", "http"], &[]),
                );
            },
        );
        t.case("鍵がなければ、空", || {
            assert_keys("", (&[], &[], &[]));
            assert_keys("[hozo]\n", (&[], &[], &[]));
            assert_keys("[hozo]\nsources = [\"a.hozo\"]\n", (&[], &[], &[]));
            assert_keys(
                "[hozo]\nplugin_dirs = [\"plugins\"]\n",
                (&["plugins"], &[], &[]),
            );
            assert_keys("[hozo]\nvocabularies = [\"http\"]\n", (&[], &["http"], &[]));
        });
        t.case("空の配列は、空", || {
            assert_keys(
                "[hozo]\nplugin_dirs = []\nvocabularies = []\n",
                (&[], &[], &[]),
            );
        });
        let wrong = [
            "5",
            "\"plugins\"",
            "true",
            "{ a = \"b\" }",
            "[1]",
            "[\"a\", 1]",
            "[[\"a\"]]",
        ];
        for value in wrong {
            t.case(
                &format!("plugin_dirs が文字列の配列でなければ、診断を一つ返し、値は、空: {value}"),
                || {
                    let got = load(&format!(
                        "[hozo]\nplugin_dirs = {value}\nvocabularies = [\"http\"]\nsources = [\"a.hozo\"]\n"
                    ));
                    assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH)]);
                    assert_eq!(got.plugin_dirs, strings(&[]));
                    assert_eq!(got.vocabularies, strings(&["http"]));
                    assert_eq!(got.sources, strings(&["a.hozo"]));
                },
            );
            t.case(
                &format!(
                    "vocabularies が文字列の配列でなければ、診断を一つ返し、値は、空: {value}"
                ),
                || {
                    let got = load(&format!(
                        "[hozo]\nplugin_dirs = [\"plugins\"]\nvocabularies = {value}\n"
                    ));
                    assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH)]);
                    assert_eq!(got.vocabularies, strings(&[]));
                    assert_eq!(got.plugin_dirs, strings(&["plugins"]));
                    assert_eq!(got.sources, default_sources());
                },
            );
        }
        t.case(
            "二つの鍵が、どちらも違えば、診断は、鍵ごとに一つ",
            || {
                let got = load("[hozo]\nplugin_dirs = 5\nvocabularies = \"design\"\n");
                assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH), ("CFG_REQ3", PATH)]);
                assert_eq!(got.plugin_dirs, strings(&[]));
                assert_eq!(got.vocabularies, strings(&[]));
            },
        );
        t.case(
            "設定のファイルがないときと、TOML として読めないときは、空",
            || {
                let none = load_file(None);
                assert_eq!(
                    (none.plugin_dirs, none.vocabularies),
                    (strings(&[]), strings(&[]))
                );
                let broken =
                    load("[hozo]\nplugin_dirs = [\"plugins\"]\nvocabularies = [\"http\"]\n[hozo\n");
                assert_diagnostics(&broken.diagnostics, &[("CFG_REQ3", PATH)]);
                assert_eq!(
                    (broken.plugin_dirs, broken.vocabularies),
                    (strings(&[]), strings(&[]))
                );
            },
        );
        t.case(
            "三つの鍵が、どれも違えば、診断は、鍵ごとに一つで、三つ",
            || {
                let got = load("[hozo]\nvocabularies = 1\nplugin_dirs = 2\nsources = 3\n");
                assert_diagnostics(
                    &got.diagnostics,
                    &[("CFG_REQ3", PATH), ("CFG_REQ3", PATH), ("CFG_REQ3", PATH)],
                );
                assert_eq!(got.sources, default_sources());
                assert_eq!(got.plugin_dirs, strings(&[]));
                assert_eq!(got.vocabularies, strings(&[]));
            },
        );
        t.case(
            "sources と plugin_dirs が、どちらも違えば、診断は、鍵ごとに一つ",
            || {
                let got = load("[hozo]\nsources = 1\nplugin_dirs = 5\nvocabularies = [\"http\"]\n");
                assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH), ("CFG_REQ3", PATH)]);
                assert_eq!(got.sources, default_sources());
                assert_eq!(got.plugin_dirs, strings(&[]));
                assert_eq!(got.vocabularies, strings(&["http"]));
            },
        );
    }

    fn config_req6(&self, t: &mut Suite) {
        t.case(
            "すべての単位の transpilers を、書いた順に並べる",
            || {
                assert_keys(
                    "[[emit]]\nnamespace = \"a\"\ntranspilers = [\"go\", \"go-http\"]\n[[emit]]\nnamespace = \"b\"\ntranspilers = [\"rust\"]\n",
                    (&[], &[], &["go", "go-http", "rust"]),
                );
            },
        );
        t.case(
            "二つの単位に書いた、同じ名前は、二度並ぶ",
            || {
                assert_keys(
                "[[emit]]\ntranspilers = [\"go\", \"go-http\"]\n[[emit]]\ntranspilers = [\"go\"]\n",
                (&[], &[], &["go", "go-http", "go"]),
            );
            },
        );
        t.case("単位がなければ、空", || {
            assert_keys("", (&[], &[], &[]));
            assert_keys("[hozo]\nsources = [\"a.hozo\"]\n", (&[], &[], &[]));
        });
        t.case("transpilers のない単位は、飛ばす", || {
            assert_keys(
                "[[emit]]\nnamespace = \"a\"\n[[emit]]\ntranspilers = [\"rust\"]\n[[emit]]\nout = \"gen\"\n",
                (&[], &[], &["rust"]),
            );
        });
        t.case("空の transpilers は、名前を足さない", || {
            assert_keys(
                "[[emit]]\ntranspilers = []\n[[emit]]\ntranspilers = [\"rust\"]\n",
                (&[], &[], &["rust"]),
            );
        });
        t.case(
            "emit が、テーブルの配列でなければ、空で、診断は、返さない",
            || {
                assert_keys("emit = 3\n", (&[], &[], &[]));
                assert_keys("emit = \"go\"\n", (&[], &[], &[]));
                assert_keys("[emit]\ntranspilers = [\"go\"]\n", (&[], &[], &[]));
                assert_keys("emit = [1, 2]\n", (&[], &[], &[]));
            },
        );
        t.case(
            "transpilers が配列でない単位は、飛ばし、ほかの単位は、読む。診断は、返さない",
            || {
                assert_keys(
                    "[[emit]]\ntranspilers = 5\n[[emit]]\ntranspilers = [\"rust\"]\n[[emit]]\ntranspilers = \"go\"\n",
                    (&[], &[], &["rust"]),
                );
            },
        );
        t.case(
            "文字列でない要素のある単位からは、名前を一つも取らない。ほかの単位は、読む。診断は、返さない",
            || {
                assert_keys(
                    "[[emit]]\ntranspilers = [\"a\", 1]\n[[emit]]\ntranspilers = [\"rust\"]\n[[emit]]\ntranspilers = [[\"b\"], \"c\"]\n",
                    (&[], &[], &["rust"]),
                );
            },
        );
        t.case(
            "設定のファイルがないときと、TOML として読めないときは、空",
            || {
                assert_eq!(load_file(None).transpilers, strings(&[]));
                let broken = load("[[emit]]\ntranspilers = [\"go\"]\n[hozo\n");
                assert_diagnostics(&broken.diagnostics, &[("CFG_REQ3", PATH)]);
                assert_eq!(broken.transpilers, strings(&[]));
            },
        );
        t.case(
            "鍵 hozo が、テーブルでなくても、transpilers は、読む",
            || {
                let got = load("hozo = 1\n[[emit]]\ntranspilers = [\"go\", \"go-http\"]\n");
                assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH)]);
                assert_eq!(got.transpilers, strings(&["go", "go-http"]));
            },
        );
        t.case(
            "sources の誤りがあっても、transpilers は、読む",
            || {
                let got = load("[hozo]\nsources = 1\n[[emit]]\ntranspilers = [\"go\"]\n");
                assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH)]);
                assert_eq!(got.transpilers, strings(&["go"]));
            },
        );
        t.case(
            "単位の、ほかの鍵は、読まず、確かめない",
            || {
                assert_keys(
                    "[[emit]]\nout = 1\nsources = \"x\"\nnamespace = [3]\ntranspilers = [\"go\"]\n",
                    (&[], &[], &["go"]),
                );
            },
        );
    }

    fn config_req7(&self, t: &mut Suite) {
        t.case(
            "読めないマニフェストは、診断 MAN_REQ3 一つ。ファイルは、そのマニフェスト",
            || {
                let got = vocabulary(
                    &loaded(&["http"], &[]),
                    &[
                        manifest("broken", "vocabulary = [\"spec/x.hozo\"\n"),
                        manifest("http", "vocabulary = [\"spec/http.hozo\"]\n"),
                    ],
                );
                assert_diagnostics(
                    &got.diagnostics,
                    &[("MAN_REQ3", "plugins/broken/hozo-plugin.toml")],
                );
                assert_eq!(got.files, vec![file("http", "spec/http.hozo")]);
            },
        );
        t.case(
            "読めないマニフェストが二つあれば、診断は、二つ",
            || {
                let got = vocabulary(
                    &loaded(&[], &[]),
                    &[manifest("a", "name = \n"), manifest("b", "[[transpiler\n")],
                );
                assert_diagnostics(
                    &got.diagnostics,
                    &[
                        ("MAN_REQ3", "plugins/a/hozo-plugin.toml"),
                        ("MAN_REQ3", "plugins/b/hozo-plugin.toml"),
                    ],
                );
                assert_eq!(got.files, vec![]);
            },
        );
        t.case(
            "読めないマニフェストのプラグインは、入っていないものとして扱う: vocabularies の名前は、CFG_REQ20 にもなる",
            || {
                let got = vocabulary(
                    &loaded(&["broken"], &[]),
                    &[manifest("broken", "vocabulary = [\"spec/x.hozo\"\n")],
                );
                assert_diagnostics(
                    &got.diagnostics,
                    &[
                        ("MAN_REQ3", "plugins/broken/hozo-plugin.toml"),
                        ("CFG_REQ20", PATH),
                    ],
                );
                assert_eq!(got.files, vec![]);
            },
        );
        t.case(
            "読めないマニフェストのプラグインが提供するトランスパイラは、ない: 単位の名前は、飛ばす",
            || {
                let got = vocabulary(
                    &loaded(&[], &["go"]),
                    &[manifest(
                        "go",
                        "vocabulary = [\"spec/go.hozo\"]\n[[transpiler]]\nname = \"go\"\nrequires = [\n",
                    )],
                );
                assert_diagnostics(
                    &got.diagnostics,
                    &[("MAN_REQ3", "plugins/go/hozo-plugin.toml")],
                );
                assert_eq!(got.files, vec![]);
            },
        );
        t.case(
            "読む鍵の値の型が違うマニフェストも、読めない: MAN_REQ3 で、プラグインは、入っていないものとして扱う",
            || {
                let got = vocabulary(
                    &loaded(&["typed", "http"], &["go"]),
                    &[
                        manifest("typed", "vocabulary = \"spec/x.hozo\"\n"),
                        manifest(
                            "go",
                            "vocabulary = [\"spec/go.hozo\"]\n[[transpiler]]\nname = \"go\"\nrequires = \"http\"\n",
                        ),
                        manifest("nameless", "[[transpiler]]\nlanguage = \"go\"\n"),
                        manifest("http", "vocabulary = [\"spec/http.hozo\"]\n"),
                    ],
                );
                assert_diagnostics(
                    &got.diagnostics,
                    &[
                        ("MAN_REQ3", "plugins/typed/hozo-plugin.toml"),
                        ("MAN_REQ3", "plugins/go/hozo-plugin.toml"),
                        ("MAN_REQ3", "plugins/nameless/hozo-plugin.toml"),
                        ("CFG_REQ20", PATH),
                    ],
                );
                assert_eq!(got.files, vec![file("http", "spec/http.hozo")]);
            },
        );
        t.case(
            "読む鍵のないマニフェストと、ほかの鍵の型が違うマニフェストは、読める",
            || {
                let got = vocabulary(
                    &loaded(&["http"], &["go"]),
                    &[
                        manifest("empty", ""),
                        manifest("go", "[[transpiler]]\nname = \"go\"\n"),
                        manifest(
                            "http",
                            "name = 5\nprotocol = [1]\nvocabulary = [\"spec/http.hozo\"]\n",
                        ),
                    ],
                );
                assert_eq!(got.diagnostics, vec![]);
                assert_eq!(got.files, vec![file("http", "spec/http.hozo")]);
            },
        );
        for path in [
            "",
            "/abs/spec/x.hozo",
            "../../outside.hozo",
            "../web/spec/x.hozo",
        ] {
            t.case(
                &format!("語彙のパスが、ディレクトリの下を指さないマニフェストは、MAN_REQ3 一つで、プラグインに数えない: {path:?}"),
                || {
                    let got = vocabulary(
                        &loaded(&[], &["web"]),
                        &[manifest(
                            "web",
                            &format!("vocabulary = [\"spec/web.hozo\", \"{path}\"]\n[[transpiler]]\nname = \"web\"\n"),
                        )],
                    );
                    assert_diagnostics(
                        &got.diagnostics,
                        &[("MAN_REQ3", "plugins/web/hozo-plugin.toml")],
                    );
                    assert_eq!(got.files, vec![]);
                },
            );
        }
        t.case(
            "下を指さないパスが、二つあっても、診断は、マニフェスト一つに、一つ",
            || {
                let got = vocabulary(
                    &loaded(&[], &[]),
                    &[manifest(
                        "web",
                        "vocabulary = [\"../a.hozo\", \"/b.hozo\", \"\", \"../../c.hozo\"]\n",
                    )],
                );
                assert_diagnostics(
                    &got.diagnostics,
                    &[("MAN_REQ3", "plugins/web/hozo-plugin.toml")],
                );
            },
        );
        t.case(
            "下を指さないマニフェストのプラグインの名前が、vocabularies にあれば、CFG_REQ20 にもなる",
            || {
                let got = vocabulary(
                    &loaded(&["web", "http"], &[]),
                    &[
                        manifest("web", "vocabulary = [\"../http/spec/http.hozo\"]\n"),
                        manifest("http", "vocabulary = [\"spec/http.hozo\"]\n"),
                    ],
                );
                assert_diagnostics(
                    &got.diagnostics,
                    &[
                        ("MAN_REQ3", "plugins/web/hozo-plugin.toml"),
                        ("CFG_REQ20", PATH),
                    ],
                );
                assert_eq!(got.files, vec![file("http", "spec/http.hozo")]);
            },
        );
        t.case(
            "下を指さないマニフェストのプラグインが提供するトランスパイラは、ない: その requires も、見ない",
            || {
                let got = vocabulary(
                    &loaded(&[], &["go"]),
                    &[
                        manifest(
                            "go",
                            "vocabulary = [\"../x.hozo\"]\n[[transpiler]]\nname = \"go\"\nrequires = [\"http\"]\n",
                        ),
                        manifest("http", "vocabulary = [\"spec/http.hozo\"]\n"),
                    ],
                );
                assert_diagnostics(
                    &got.diagnostics,
                    &[("MAN_REQ3", "plugins/go/hozo-plugin.toml")],
                );
                assert_eq!(got.files, vec![]);
            },
        );
        t.case(
            "たどって、ディレクトリの上に出ないパスのマニフェストは、プラグインに数える",
            || {
                let got = vocabulary(
                    &loaded(&["web", "quiet"], &[]),
                    &[
                        manifest(
                            "web",
                            "vocabulary = [\"sub/../spec/a.hozo\", \"./spec/b.hozo\"]\n",
                        ),
                        manifest("quiet", "[[transpiler]]\nname = \"q\"\n"),
                    ],
                );
                // quiet は、語彙を配らない（vocabulary が空）: 断るのは、CFG_REQ20 で、MAN_REQ3 では、ない。
                assert_diagnostics(&got.diagnostics, &[("CFG_REQ20", PATH)]);
                assert_eq!(got.files.len(), 2, "files: {:?}", got.files);
            },
        );
        let two_dirs = Loaded {
            plugin_dirs: strings(&["near", "far"]),
            ..loaded(&["http"], &[])
        };
        t.case(
            "同じ名前のプラグインが、二つのディレクトリにあれば、plugin_dirs の順で、最初のもの",
            || {
                let got = vocabulary(
                    &two_dirs,
                    &[
                        manifest_in("far/http", "vocabulary = [\"spec/far.hozo\"]\n"),
                        manifest_in("near/http", "vocabulary = [\"spec/near.hozo\"]\n"),
                    ],
                );
                assert_eq!(
                    got.files,
                    vec![VocabularyFile {
                        location: "near/http/spec/near.hozo".to_string(),
                        path: "hozo:plugin/http/spec/near.hozo".to_string(),
                        manifest: "near/http/hozo-plugin.toml".to_string(),
                    }]
                );
                assert_eq!(got.diagnostics, vec![]);
            },
        );
        t.case(
            "使わない方の、同じ名前のプラグインのマニフェストは、読めなくても、診断にならない",
            || {
                let got = vocabulary(
                    &two_dirs,
                    &[
                        manifest_in("far/http", "vocabulary = [\n"),
                        manifest_in("near/http", "vocabulary = [\"spec/near.hozo\"]\n"),
                    ],
                );
                assert_eq!(got.diagnostics, vec![]);
            },
        );
        t.case(
            "使う方のマニフェストが読めなければ、MAN_REQ3 で、後ろのディレクトリのものは、使わない",
            || {
                let got = vocabulary(
                    &two_dirs,
                    &[
                        manifest_in("far/http", "vocabulary = [\"spec/far.hozo\"]\n"),
                        manifest_in("near/http", "vocabulary = [\n"),
                    ],
                );
                assert_diagnostics(
                    &got.diagnostics,
                    &[
                        ("MAN_REQ3", "near/http/hozo-plugin.toml"),
                        ("CFG_REQ20", PATH),
                    ],
                );
                assert_eq!(got.files, vec![]);
            },
        );
        t.case(
            "プラグインの名前は、ディレクトリの名前: マニフェストの鍵 name とは、比べない",
            || {
                let manifests = [manifest(
                    "web",
                    "name = \"http\"\nvocabulary = [\"spec/http.hozo\"]\n",
                )];
                assert_selected(
                    &loaded(&["web"], &[]),
                    &manifests,
                    &[file("web", "spec/http.hozo")],
                );
                let got = vocabulary(&loaded(&["http"], &[]), &manifests);
                assert_diagnostics(&got.diagnostics, &[("CFG_REQ20", PATH)]);
                assert_eq!(got.files, vec![]);
            },
        );
    }

    fn config_req8(&self, t: &mut Suite) {
        t.case(
            "設定も、プラグインもなければ、ファイルも、診断も、ない",
            || {
                let empty = Loaded {
                    file: None,
                    sources: default_sources(),
                    imports: vec![],
                    projects: vec![],
                    plugin_dirs: vec![],
                    vocabularies: vec![],
                    transpilers: vec![],
                    limits: default_limits(),
                    settings: vec![],
                    diagnostics: vec![],
                };
                assert_selected(&empty, &[], &[]);
            },
        );
        t.case(
            "入っているだけのプラグインの語彙は、選ばない",
            || {
                assert_selected(&loaded(&[], &[]), &plugins(), &[]);
            },
        );
        t.case(
            "使うプラグイン: 単位の transpilers の名前のトランスパイラを、提供するプラグイン",
            || {
                assert_selected(
                    &loaded(&[], &["go"]),
                    &plugins(),
                    &[file("go", "spec/go.hozo")],
                );
            },
        );
        t.case(
            "使うトランスパイラが、requires に名前を書いたプラグイン",
            || {
                assert_selected(
                    &loaded(&[], &["go-http"]),
                    &plugins(),
                    &[file("go", "spec/go.hozo"), file("http", "spec/http.hozo")],
                );
            },
        );
        t.case(
            "requires に書かれたプラグインのトランスパイラの requires は、たどらない",
            || {
                // go-http は go-valid を requires に書くが、go-valid は、単位の transpilers にないので、その requires の valid は、選ばない。
                let got = vocabulary(&loaded(&[], &["go-http"]), &plugins());
                assert!(
                    !got.files.contains(&file("valid", "spec/valid.hozo")),
                    "files: {:?}",
                    got.files
                );
            },
        );
        t.case(
            "単位に並べたトランスパイラごとに、requires を見る",
            || {
                assert_selected(
                    &loaded(&[], &["go", "go-http", "go-valid"]),
                    &plugins(),
                    &[
                        file("go", "spec/go.hozo"),
                        file("http", "spec/http.hozo"),
                        file("valid", "spec/valid.hozo"),
                    ],
                );
            },
        );
        t.case("vocabularies に名前を書いたプラグイン", || {
            assert_selected(
                &loaded(&["valid"], &[]),
                &plugins(),
                &[file("valid", "spec/valid.hozo")],
            );
        });
        t.case(
            "並びは、診断に書くパスの辞書順: プラグインをまたぎ、マニフェストに書いた順に、よらない",
            || {
                assert_selected(
                    &loaded(&["valid", "http", "design"], &["go"]),
                    &plugins(),
                    &[
                        file("design", "spec/adr.hozo"),
                        file("design", "spec/prd.hozo"),
                        file("go", "spec/go.hozo"),
                        file("http", "spec/http.hozo"),
                        file("valid", "spec/valid.hozo"),
                    ],
                );
            },
        );
        t.case(
            "三つの道で、同じプラグインに当たっても、語彙は、一度",
            || {
                // go は、使うプラグインで、go-http の requires にあり、vocabularies にも書いてある。
                assert_selected(
                    &loaded(&["go", "http"], &["go", "go-http", "go"]),
                    &plugins(),
                    &[file("go", "spec/go.hozo"), file("http", "spec/http.hozo")],
                );
            },
        );
        t.case(
            "どのプラグインも提供しない、単位のトランスパイラの名前は、飛ばし、診断にしない",
            || {
                assert_selected(
                    &loaded(&[], &["nope", "go"]),
                    &plugins(),
                    &[file("go", "spec/go.hozo")],
                );
            },
        );
        t.case(
            "語彙のファイルの場所は、マニフェストのディレクトリからの相対パスを、そのディレクトリにつないだもの",
            || {
                let nested = Loaded {
                    plugin_dirs: strings(&["vendor/hozo"]),
                    ..loaded(&["browser"], &[])
                };
                assert_selected(
                    &nested,
                    &[manifest_in(
                        "vendor/hozo/browser",
                        "vocabulary = [\"spec/page/browser.hozo\"]\n",
                    )],
                    &[VocabularyFile {
                        location: "vendor/hozo/browser/spec/page/browser.hozo".to_string(),
                        path: "hozo:plugin/browser/spec/page/browser.hozo".to_string(),
                        manifest: "vendor/hozo/browser/hozo-plugin.toml".to_string(),
                    }],
                );
            },
        );
    }

    fn config_req9(&self, t: &mut Suite) {
        t.case(
            "入っていないプラグインの名前は、CFG_REQ20。ファイルは、設定のファイル",
            || {
                let got = vocabulary(&loaded(&["nope"], &[]), &plugins());
                assert_diagnostics(&got.diagnostics, &[("CFG_REQ20", PATH)]);
                assert_eq!(got.files, vec![]);
            },
        );
        t.case(
            "入っているが、語彙を配らないプラグインの名前は、CFG_REQ20",
            || {
                let got = vocabulary(&loaded(&["go-http"], &[]), &plugins());
                assert_diagnostics(&got.diagnostics, &[("CFG_REQ20", PATH)]);
                assert_eq!(got.files, vec![]);
            },
        );
        t.case(
            "vocabulary が空の配列のプラグインの名前も、CFG_REQ20",
            || {
                let got = vocabulary(
                    &loaded(&["quiet"], &[]),
                    &[manifest("quiet", "vocabulary = []\n")],
                );
                assert_diagnostics(&got.diagnostics, &[("CFG_REQ20", PATH)]);
            },
        );
        t.case(
            "語彙を配るプラグインの名前に、診断はない",
            || {
                assert_selected(
                    &loaded(&["http", "design"], &[]),
                    &plugins(),
                    &[
                        file("design", "spec/adr.hozo"),
                        file("design", "spec/prd.hozo"),
                        file("http", "spec/http.hozo"),
                    ],
                );
            },
        );
        t.case(
            "読めない名前は、名前ごとに、診断。読める名前の語彙は、選ぶ",
            || {
                let got = vocabulary(&loaded(&["nope", "http", "go-valid"], &[]), &plugins());
                assert_diagnostics(
                    &got.diagnostics,
                    &[("CFG_REQ20", PATH), ("CFG_REQ20", PATH)],
                );
                assert_eq!(got.files, vec![file("http", "spec/http.hozo")]);
            },
        );
        t.case(
            "使うプラグインでも、語彙を配らなければ、vocabularies の名前は、CFG_REQ20",
            || {
                let got = vocabulary(&loaded(&["go-http"], &["go-http"]), &plugins());
                assert_diagnostics(&got.diagnostics, &[("CFG_REQ20", PATH)]);
            },
        );
        t.case(
            "二度書いた名前は、CFG_REQ3 一つ。語彙は、一度",
            || {
                let got = vocabulary(&loaded(&["design", "http", "design"], &[]), &plugins());
                assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH)]);
                assert_eq!(
                    got.files,
                    vec![
                        file("design", "spec/adr.hozo"),
                        file("design", "spec/prd.hozo"),
                        file("http", "spec/http.hozo"),
                    ]
                );
            },
        );
        t.case(
            "二つの名前を、それぞれ二度書けば、CFG_REQ3 は、二つ",
            || {
                let got = vocabulary(
                    &loaded(&["http", "valid", "valid", "http"], &[]),
                    &plugins(),
                );
                assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH), ("CFG_REQ3", PATH)]);
            },
        );
        t.case(
            "同じ名前を、三度書けば、CFG_REQ3 は、二つ。語彙は、一度",
            || {
                let got = vocabulary(&loaded(&["http", "http", "http"], &[]), &plugins());
                assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH), ("CFG_REQ3", PATH)]);
                assert_eq!(got.files, vec![file("http", "spec/http.hozo")]);
            },
        );
        t.case(
            "読めない名前を、二度書いても、CFG_REQ20 は、一つ。CFG_REQ3 も、一つ",
            || {
                let got = vocabulary(&loaded(&["nope", "nope"], &[]), &plugins());
                assert_diagnostics(&got.diagnostics, &[("CFG_REQ20", PATH), ("CFG_REQ3", PATH)]);
            },
        );
        t.case(
            "読めない名前を、三度書いても、CFG_REQ20 は、一つ。CFG_REQ3 は、二つ",
            || {
                let got = vocabulary(
                    &loaded(&["go-http", "nope", "go-http", "go-http"], &[]),
                    &plugins(),
                );
                assert_diagnostics(
                    &got.diagnostics,
                    &[
                        ("CFG_REQ20", PATH),
                        ("CFG_REQ20", PATH),
                        ("CFG_REQ3", PATH),
                        ("CFG_REQ3", PATH),
                    ],
                );
            },
        );
        t.case(
            "読めないマニフェスト、読めない名前、二度書いた名前が、一度にあれば、診断は、それぞれ",
            || {
                let mut manifests = plugins();
                manifests.push(manifest("broken", "vocabulary = [\n"));
                let got = vocabulary(&loaded(&["http", "nope", "http"], &[]), &manifests);
                assert_diagnostics(
                    &got.diagnostics,
                    &[
                        ("MAN_REQ3", "plugins/broken/hozo-plugin.toml"),
                        ("CFG_REQ20", PATH),
                        ("CFG_REQ3", PATH),
                    ],
                );
                assert_eq!(got.files, vec![file("http", "spec/http.hozo")]);
            },
        );
    }

    fn config_req10(&self, t: &mut Suite) {
        let chosen = || {
            vec![
                file("design", "spec/adr.hozo"),
                file("design", "spec/prd.hozo"),
                file("http", "spec/http.hozo"),
            ]
        };
        t.case(
            "選んだファイルが、すべて読めていれば、診断はない",
            || {
                let files = [
                    read("hozo:plugin/design/spec/adr.hozo"),
                    read("hozo:plugin/design/spec/prd.hozo"),
                    read("hozo:plugin/http/spec/http.hozo"),
                ];
                assert_eq!(missing(&chosen(), &files), vec![]);
            },
        );
        t.case(
            "選んだファイルがなければ、診断はない",
            || {
                assert_eq!(missing(&[], &[]), vec![]);
            },
        );
        t.case(
            "読めなかったファイルは、MAN_REQ3 一つ。ファイルは、そのファイルを挙げたマニフェスト",
            || {
                let files = [
                    read("hozo:plugin/design/spec/adr.hozo"),
                    read("hozo:plugin/design/spec/prd.hozo"),
                ];
                assert_diagnostics(
                    &missing(&chosen(), &files),
                    &[("MAN_REQ3", "plugins/http/hozo-plugin.toml")],
                );
            },
        );
        t.case(
            "診断のファイルは、VocabularyFile.manifest: 場所からも、パスからも、作らない",
            || {
                let lost = VocabularyFile {
                    location: "vendor/hozo/http/spec/http.hozo".to_string(),
                    path: "hozo:plugin/http/spec/http.hozo".to_string(),
                    manifest: "elsewhere/manifest.toml".to_string(),
                };
                assert_diagnostics(
                    &missing(&[lost], &[]),
                    &[("MAN_REQ3", "elsewhere/manifest.toml")],
                );
            },
        );
        t.case(
            "同じマニフェストのファイルが、二つ読めなければ、診断は、ファイルごとに一つで、二つ",
            || {
                let files = [read("hozo:plugin/http/spec/http.hozo")];
                assert_diagnostics(
                    &missing(&chosen(), &files),
                    &[
                        ("MAN_REQ3", "plugins/design/hozo-plugin.toml"),
                        ("MAN_REQ3", "plugins/design/hozo-plugin.toml"),
                    ],
                );
            },
        );
        t.case(
            "一つも読めなければ、選んだファイルごとに一つ",
            || {
                let chosen = [
                    file("valid", "spec/valid.hozo"),
                    file("db", "spec/db.hozo"),
                    file("http", "spec/http.hozo"),
                ];
                assert_diagnostics(
                    &missing(&chosen, &[]),
                    &[
                        ("MAN_REQ3", "plugins/valid/hozo-plugin.toml"),
                        ("MAN_REQ3", "plugins/db/hozo-plugin.toml"),
                        ("MAN_REQ3", "plugins/http/hozo-plugin.toml"),
                    ],
                );
            },
        );
        t.case(
            "読めたファイルの並びの順は、関わらない",
            || {
                let files = [
                    read("hozo:plugin/http/spec/http.hozo"),
                    read("hozo:plugin/design/spec/adr.hozo"),
                ];
                assert_diagnostics(
                    &missing(&chosen(), &files),
                    &[("MAN_REQ3", "plugins/design/hozo-plugin.toml")],
                );
            },
        );
        t.case(
            "比べるのは、パス（VocabularyFile.path）: 場所のパスのファイルは、読めたことにならない",
            || {
                let files = [read("plugins/http/spec/http.hozo")];
                assert_diagnostics(
                    &missing(&[file("http", "spec/http.hozo")], &files),
                    &[("MAN_REQ3", "plugins/http/hozo-plugin.toml")],
                );
            },
        );
    }

    fn config_req11(&self, t: &mut Suite) {
        t.case(
            "書いた整数が、そのまま、上限になる",
            || {
                assert_limits("[hozo]\nmax_bindings = 8\nmax_nesting = 2\n", limits(8, 2));
                assert_limits("[hozo]\nmax_bindings = 0\nmax_nesting = 0\n", limits(0, 0));
            },
        );
        t.case("鍵がなければ、既定の値: 鍵ごと", || {
            assert_limits("", default_limits());
            assert_limits("[hozo]\n", default_limits());
            assert_limits("[hozo]\nmax_bindings = 8\n", limits(8, 3));
            assert_limits("[hozo]\nmax_nesting = 2\n", limits(5, 2));
        });
        let wrong = ["5.0", "\"5\"", "-1", "true", "[5]", "{ max = 5 }"];
        for value in wrong {
            t.case(
                &format!(
                    "max_bindings が 0 以上の整数でなければ、診断を一つ返し、既定の値: {value}"
                ),
                || {
                    let got = load(&format!(
                        "[hozo]\nmax_bindings = {value}\nmax_nesting = 2\n"
                    ));
                    assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH)]);
                    assert_eq!(got.limits, limits(5, 2));
                },
            );
            t.case(
                &format!(
                    "max_nesting が 0 以上の整数でなければ、診断を一つ返し、既定の値: {value}"
                ),
                || {
                    let got = load(&format!(
                        "[hozo]\nmax_bindings = 8\nmax_nesting = {value}\n"
                    ));
                    assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH)]);
                    assert_eq!(got.limits, limits(8, 3));
                },
            );
        }
        t.case("二つとも違えば、診断は二つ", || {
            let got = load("[hozo]\nmax_bindings = -1\nmax_nesting = \"3\"\n");
            assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH), ("CFG_REQ3", PATH)]);
            assert_eq!(got.limits, default_limits());
        });
        t.case(
            "ファイルがないとき、TOML として読めないとき、hozo がテーブルでないときは、既定の値",
            || {
                assert_eq!(load_file(None).limits, default_limits());
                assert_eq!(
                    load("[hozo]\nmax_bindings = 8\nmax_nesting = \n").limits,
                    default_limits()
                );
                assert_eq!(load("hozo = 1\n").limits, default_limits());
            },
        );
    }

    fn config_req12(&self, t: &mut Suite) {
        t.case(
            "鍵と重さの組が、設定になる: 重さは三つ",
            || {
                assert_settings(
                    "[lint]\nnaming = \"off\"\nnesting = \"warning\"\nunused-val = \"error\"\n",
                    &[
                        setting("naming", Level::Off),
                        setting("nesting", Level::Warning),
                        setting("unused-val", Level::Error),
                    ],
                );
            },
        );
        t.case("並びは、書いた順でなく、鍵のバイトの辞書順", || {
            assert_settings(
                "[lint]\nval-count = \"off\"\nnaming = \"error\"\nZ = \"off\"\nextra-read = \"off\"\n",
                &[
                    setting("Z", Level::Off),
                    setting("extra-read", Level::Off),
                    setting("naming", Level::Error),
                    setting("val-count", Level::Off),
                ],
            );
        });
        t.case(
            "テーブル lint がなければ、空。空のテーブルも、空",
            || {
                assert_settings("", &[]);
                assert_settings("[hozo]\nsources = [\"a.hozo\"]\n", &[]);
                assert_settings("[lint]\n", &[]);
            },
        );
        t.case(
            "ファイルがないときと、TOML として読めないときは、空",
            || {
                assert_eq!(load_file(None).settings, vec![]);
                assert_eq!(
                    load("[lint]\nnaming = \"off\"\nnesting = \n").settings,
                    vec![]
                );
            },
        );
        for value in ["1", "\"naming\"", "true", "[\"naming\"]"] {
            t.case(
                &format!("lint がテーブルでなければ、診断を一つ返し、空: {value}"),
                || {
                    let got = load(&format!("lint = {value}\n[hozo]\nsources = [\"a.hozo\"]\n"));
                    assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH)]);
                    assert_eq!(got.settings, vec![]);
                    assert_eq!(got.sources, strings(&["a.hozo"]));
                },
            );
        }
        t.case("テーブルの配列も、テーブルでない", || {
            let got = load("[[lint]]\nnaming = \"off\"\n");
            assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH)]);
            assert_eq!(got.settings, vec![]);
        });
        let wrong = [
            "\"silent\"",
            "\"Off\"",
            "\"\"",
            "1",
            "true",
            "[\"off\"]",
            "{ level = \"off\" }",
        ];
        for value in wrong {
            t.case(
                &format!("値が重さでない鍵は、診断を一つ返し、その鍵だけを入れない: {value}"),
                || {
                    let got = load(&format!(
                        "[lint]\nnaming = {value}\nunused-val = \"error\"\n"
                    ));
                    assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH)]);
                    assert_eq!(got.settings, vec![setting("unused-val", Level::Error)]);
                },
            );
        }
        t.case(
            "値が重さでない鍵が二つあれば、診断は二つ",
            || {
                let got = load("[lint]\nnaming = 1\nnesting = \"on\"\n");
                assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH), ("CFG_REQ3", PATH)]);
                assert_eq!(got.settings, vec![]);
            },
        );
        t.case(
            "どの規則の鍵でもない鍵も、入れ、診断にしない",
            || {
                assert_settings(
                    "[lint]\nunsed-val = \"off\"\nWIRE_REQ8 = \"error\"\n",
                    &[
                        setting("WIRE_REQ8", Level::Error),
                        setting("unsed-val", Level::Off),
                    ],
                );
            },
        );
        t.case(
            "hozo がテーブルでないときも、lint は、読む",
            || {
                let got = load("hozo = 1\n[lint]\nnaming = \"off\"\n");
                assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH)]);
                assert_eq!(got.settings, vec![setting("naming", Level::Off)]);
            },
        );
    }

    fn config_req13(&self, t: &mut Suite) {
        t.case(
            "書いた並びが、そのまま imports になる",
            || {
                let got = load(
                    "[hozo]\nimports = [\"z/*.hozo\", \"../shared/a.hozo\", \"b/**/*.hozo\"]\n",
                );
                assert_eq!(
                    got.imports,
                    strings(&["z/*.hozo", "../shared/a.hozo", "b/**/*.hozo"])
                );
                assert_eq!(got.diagnostics, vec![]);
            },
        );
        t.case(
            "同じ文字列を二度書いても、書いた並びのまま",
            || {
                let got = load("[hozo]\nimports = [\"a.hozo\", \"b.hozo\", \"a.hozo\"]\n");
                assert_eq!(got.imports, strings(&["a.hozo", "b.hozo", "a.hozo"]));
                assert_eq!(got.diagnostics, vec![]);
            },
        );
        t.case("鍵がなければ、空", || {
            for content in ["", "[hozo]\n", "[hozo]\nsources = [\"a.hozo\"]\n"] {
                let got = load(content);
                assert_eq!(got.imports, strings(&[]), "content: {content:?}");
                assert_eq!(got.diagnostics, vec![], "content: {content:?}");
            }
        });
        t.case("空の配列は、空", || {
            let got = load("[hozo]\nimports = []\n");
            assert_eq!(got.imports, strings(&[]));
            assert_eq!(got.diagnostics, vec![]);
        });
        for value in [
            "5",
            "\"a.hozo\"",
            "true",
            "{ a = \"b\" }",
            "[1]",
            "[\"shared/*.hozo\", 1]",
            "[[\"a\"]]",
        ] {
            t.case(
                &format!("imports が文字列の配列でなければ、診断を一つ返し、値は、空: {value}"),
                || {
                    let got = load(&format!(
                        "[hozo]\nimports = {value}\nplugin_dirs = [\"p\"]\nsources = [\"a.hozo\"]\n"
                    ));
                    assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH)]);
                    assert_eq!(got.imports, strings(&[]));
                    assert_eq!(got.plugin_dirs, strings(&["p"]));
                    assert_eq!(got.sources, strings(&["a.hozo"]));
                },
            );
        }
        t.case("ほかの表の鍵 imports は、読まない", || {
            let got = load("imports = [\"a.hozo\"]\n[lint]\n[other]\nimports = [\"b.hozo\"]\n");
            assert_eq!(got.imports, strings(&[]));
            assert_eq!(got.diagnostics, vec![]);
        });
        t.case("hozo がテーブルでないときも、空", || {
            let got = load("hozo = 1\n");
            assert_eq!(got.imports, strings(&[]));
            assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH)]);
        });
        t.case(
            "設定のファイルがないときと、TOML として読めないときも、空",
            || {
                assert_eq!(load_file(None).imports, strings(&[]));
                assert_eq!(
                    load("[hozo\nimports = [\"a.hozo\"]\n").imports,
                    strings(&[])
                );
            },
        );
    }

    fn config_req14(&self, t: &mut Suite) {
        let reading = || loaded(&[], &[]);
        t.case(
            "どの glob にも、合ったファイルがあれば、診断はない",
            || {
                let found = [
                    imported("shared/*.hozo", &["shared/a.hozo", "shared/b.hozo"]),
                    imported("../types.hozo", &["../types.hozo"]),
                ];
                assert_eq!(barren(&reading(), &found), vec![]);
            },
        );
        t.case("glob がなければ、診断はない", || {
            assert_eq!(barren(&reading(), &[]), vec![]);
        });
        t.case(
            "見るのは、渡した imported だけ: Loaded.imports に書いた glob からは、診断を作らない",
            || {
                let mut written = reading();
                written.imports = strings(&["none/*.hozo", "gone.hozo"]);
                assert_eq!(barren(&written, &[]), vec![]);
                assert_eq!(
                    barren(&written, &[imported("shared/*.hozo", &["shared/a.hozo"])]),
                    vec![]
                );
            },
        );
        t.case(
            "合ったファイルのない glob は、CFG_REQ24 一つ。ファイルは、設定のファイル",
            || {
                let found = [
                    imported("shared/*.hozo", &["shared/a.hozo"]),
                    imported("none/*.hozo", &[]),
                ];
                assert_diagnostics(&barren(&reading(), &found), &[("CFG_REQ24", PATH)]);
            },
        );
        t.case(
            "glob ごとに一つ。同じ glob を二度渡せば、二つ",
            || {
                let found = [
                    imported("none/*.hozo", &[]),
                    imported("shared/*.hozo", &["shared/a.hozo"]),
                    imported("gone.hozo", &[]),
                    imported("none/*.hozo", &[]),
                ];
                assert_diagnostics(
                    &barren(&reading(), &found),
                    &[
                        ("CFG_REQ24", PATH),
                        ("CFG_REQ24", PATH),
                        ("CFG_REQ24", PATH),
                    ],
                );
            },
        );
        t.case("並びは、渡した順", || {
            let found = [
                imported("z/*.hozo", &[]),
                imported("a/*.hozo", &[]),
                imported("m/*.hozo", &[]),
            ];
            let got = barren(&reading(), &found);
            assert_eq!(got.len(), 3);
            for (d, pattern) in got.iter().zip(["z/*.hozo", "a/*.hozo", "m/*.hozo"]) {
                assert!(
                    d.message.contains(pattern),
                    "message: {}, want {pattern}",
                    d.message
                );
            }
        });
        t.case(
            "診断のファイルは、Loaded.file: 設定のファイルの名前を、決め打ちにしない",
            || {
                let mut elsewhere = reading();
                elsewhere.file = Some("elsewhere/settings.toml".to_string());
                assert_diagnostics(
                    &barren(&elsewhere, &[imported("none/*.hozo", &[])]),
                    &[("CFG_REQ24", "elsewhere/settings.toml")],
                );
            },
        );
    }

    fn config_req15(&self, t: &mut Suite) {
        t.case(
            "書いた並びが、そのまま projects になる",
            || {
                let got = load("[hozo]\nprojects = [\"z\", \"../shared\", \"b/c\"]\n");
                assert_eq!(got.projects, strings(&["z", "../shared", "b/c"]));
                assert_eq!(got.diagnostics, vec![]);
            },
        );
        t.case(
            "同じ文字列を二度書いても、書いた並びのまま",
            || {
                let got = load("[hozo]\nprojects = [\"a\", \"b\", \"a\"]\n");
                assert_eq!(got.projects, strings(&["a", "b", "a"]));
                assert_eq!(got.diagnostics, vec![]);
            },
        );
        t.case("鍵がなければ、空", || {
            for content in ["", "[hozo]\n", "[hozo]\nsources = [\"a.hozo\"]\n"] {
                let got = load(content);
                assert_eq!(got.projects, strings(&[]), "content: {content:?}");
                assert_eq!(got.diagnostics, vec![], "content: {content:?}");
            }
        });
        t.case("空の配列は、空", || {
            let got = load("[hozo]\nprojects = []\n");
            assert_eq!(got.projects, strings(&[]));
            assert_eq!(got.diagnostics, vec![]);
        });
        for value in [
            "5",
            "\"other\"",
            "true",
            "{ a = \"b\" }",
            "[1]",
            "[\"other\", 1]",
            "[[\"a\"]]",
        ] {
            t.case(
                &format!("projects が文字列の配列でなければ、診断を一つ返し、値は、空: {value}"),
                || {
                    let got = load(&format!(
                        "[hozo]\nprojects = {value}\nimports = [\"i.hozo\"]\nplugin_dirs = [\"p\"]\nsources = [\"a.hozo\"]\n"
                    ));
                    assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH)]);
                    assert_eq!(got.projects, strings(&[]));
                    assert_eq!(got.imports, strings(&["i.hozo"]));
                    assert_eq!(got.plugin_dirs, strings(&["p"]));
                    assert_eq!(got.sources, strings(&["a.hozo"]));
                },
            );
        }
        t.case("ほかの表の鍵 projects は、読まない", || {
            let got = load("projects = [\"a\"]\n[lint]\n[other]\nprojects = [\"b\"]\n");
            assert_eq!(got.projects, strings(&[]));
            assert_eq!(got.diagnostics, vec![]);
        });
        t.case("hozo がテーブルでないときも、空", || {
            let got = load("hozo = 1\n");
            assert_eq!(got.projects, strings(&[]));
            assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH)]);
        });
        t.case(
            "設定のファイルがないときと、TOML として読めないときも、空",
            || {
                assert_eq!(load_file(None).projects, strings(&[]));
                assert_eq!(load("[hozo\nprojects = [\"a\"]\n").projects, strings(&[]));
            },
        );
    }

    fn config_req16(&self, t: &mut Suite) {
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
}

#[test]
fn requirements() {
    run_requirements(&Config);
}
