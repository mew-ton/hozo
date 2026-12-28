//! 設定のツールの、要求ごとのテスト（`spec/config.hozo` の `hozo.config.Requirement`）。
//!
//! 相乗り `rust-design` が出す口 `Requirements` を実装し、`run_requirements` で走らせる。期待する値は、仕様から、手で書く:
//!
//! - 既定の `sources` は、`plugins/language/spec/config.hozo`「形」の鍵 `sources` の既定（`["**/*.hozo"]`）。
//! - 返す診断は、どれも、重さが error で、位置を持たない（`spec/config.hozo` の頭のコメント）。メッセージの文面は、仕様が決めていないので、空でないことだけを確かめる。
//! - 上限の既定の値（5 と 3）は、`Requirement.CONFIG_REQ11`。
//! - op `vocabulary` に渡す設定（`Loaded`）は、手で組み立てる: op `load` の結果に、頼らない。
//! - 診断の並びは、比べない（要求は、並びを決めていない）: 返った診断と、期待を、コードとファイルの順に並べ替えてから比べる。
//!   葉の説明が決める、結果の並びは、`tests/testkit.rs` が確かめる。

use hozo_common::generated::{Diagnostic, Severity, SourceFile};
use hozo_config::generated::rust_design::{run_requirements, Requirements};
use hozo_config::generated::{
    Abroad, Declared, Home, Imported, Launchable, Loaded, Opened, Other, Others, Reach, Scoped,
    Selected, Target, Unit, Units, Used, VocabularyFile,
};
use hozo_ir::generated::{NamespaceConfig, Options, TranspilerOptions};
use hozo_lint::generated::{Level, Limits, Setting};
use hozo_runtime::testing::Suite;
use serde_json::json;

/// 受け取ったファイルのパス。診断のファイルが、決まった名前（`hozo.toml`）でなく、受け取ったパスであることが分かる値にする。
const PATH: &str = "conf/project.toml";

/// 既定の `sources`（`plugins/language/spec/config.hozo`「形」の鍵 `sources`）。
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

/// オプション: 名前ごとに、値。
fn valued(each: &[(&str, serde_json::Value)]) -> TranspilerOptions {
    let table = |value: &serde_json::Value| {
        Options(value.as_object().unwrap().clone().into_iter().collect())
    };
    let each = each.iter();
    TranspilerOptions(
        each.map(|(name, value)| (name.to_string(), table(value)))
            .collect(),
    )
}

/// オプション: 名前ごとに、空のテーブル。
fn tables(names: &[&str]) -> TranspilerOptions {
    let each = names.iter();
    TranspilerOptions(
        each.map(|name| (name.to_string(), Options(Default::default())))
            .collect(),
    )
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

/// `hozo.toml` の中身 `content` の、`pluginDirs`、`vocabularies` が、`want` で、診断がないことを確かめる。
fn assert_keys(content: &str, want: (&[&str], &[&str])) {
    let got = load(content);
    let keys = (got.plugin_dirs, got.vocabularies);
    assert_eq!(
        keys,
        (strings(want.0), strings(want.1)),
        "content: {content:?}"
    );
    assert_eq!(got.diagnostics, vec![], "content: {content:?}");
}

/// 単位: `index` 番目、`namespace` は `a`、`out` は `gen/<index>`、`[emit.options]` は、ない。
fn unit(index: i64, transpilers: &[&str]) -> Unit {
    Unit {
        index,
        namespace: "a".to_string(),
        transpilers: strings(transpilers),
        out: format!("gen/{index}"),
        options: tables(&[]),
        scope: vec![],
        rejected: vec![],
    }
}

/// 鍵のない単位: `index` 番目。
fn bare(index: i64) -> Unit {
    Unit {
        index,
        namespace: String::new(),
        transpilers: vec![],
        out: String::new(),
        options: tables(&[]),
        scope: vec![],
        rejected: vec![],
    }
}

/// 確かめた結果の、使える単位。
fn usable(checked: &Units) -> Vec<Unit> {
    let targets = checked.targets.iter();
    targets.map(|target| target.unit.clone()).collect()
}

/// 単位 `unit` と、その対象のファイル `files`。
fn scoped(unit: Unit, files: &[&str]) -> Scoped {
    Scoped {
        target: Target {
            unit,
            unsupported: vec![],
            base: None,
        },
        files: strings(files),
    }
}

/// `index` 番目の単位: `namespace` が `namespace`、ベースが `base`、対象のファイルが `files`。
fn housing(index: i64, namespace: &str, base: &str, files: &[&str]) -> Scoped {
    let mut found = scoped(scoping(index, namespace, &[]), files);
    found.target.base = Some(base.to_string());
    found
}

/// ファイル `file` の、名前空間 `namespace` の宣言（op でない）。使う宣言は、`uses`（FQN）: 名前空間は、FQN の、最後の `.` の前。
fn declared(namespace: &str, file: &str, uses: &[&str]) -> Declared {
    let uses = uses.iter().map(|decl| Used {
        decl: decl.to_string(),
        namespace: decl
            .rsplit_once('.')
            .map_or("", |(space, _)| space)
            .to_string(),
        project: None,
    });
    Declared {
        namespace: namespace.to_string(),
        file: file.to_string(),
        op: false,
        uses: uses.collect(),
    }
}

/// 宣言 `found` を、op にする。
fn as_op(found: Declared) -> Declared {
    Declared { op: true, ..found }
}

/// 宣言 `found` の、使う宣言を、`project` 番目のプロジェクトの宣言にする。
fn from_project(mut found: Declared, project: i64) -> Declared {
    for used in &mut found.uses {
        used.project = Some(project);
    }
    found
}

/// 読む側の設定の外にある置き場: 名前空間と、ベースの組 `homes`。
fn abroad(project: Option<i64>, dir: Option<&str>, homes: &[(&str, &str)]) -> Abroad {
    let homes = homes.iter().map(|(namespace, base)| Home {
        namespace: namespace.to_string(),
        base: base.to_string(),
    });
    Abroad {
        project,
        dir: dir.map(str::to_string),
        homes: homes.collect(),
    }
}

/// 使える単位 `scoped` の、置き場の診断の、メッセージ。診断は、どれも、`CFG_REQ15` の error で、ファイルが `PATH`、位置がない。
fn housed(scoped: &[Scoped], declared: &[Declared], abroad: &[Abroad]) -> Vec<String> {
    let loaded = loaded(&[], &[]);
    let got = hozo_config::ops().housed(
        &loaded,
        &scoped.to_vec(),
        &declared.to_vec(),
        &abroad.to_vec(),
    );
    let got = got.unwrap_or_else(|err| panic!("want no error, got {err}"));
    for each in &got {
        assert_eq!(each.code, "CFG_REQ15");
        assert_eq!(each.file.as_deref(), Some(PATH));
        assert_eq!(each.severity, Severity::Error);
        assert_eq!(each.range, None);
    }
    got.into_iter().map(|each| each.message).collect()
}

/// `index` 番目の単位: `namespace` が `namespace`、`in` が `globs`。
fn scoping(index: i64, namespace: &str, globs: &[&str]) -> Unit {
    Unit {
        namespace: namespace.to_string(),
        scope: strings(globs),
        ..unit(index, &["go"])
    }
}

/// 使える単位 `scoped` を、名前空間 `namespaces` のある仕様に照らした診断の、メッセージ。
fn aimed_messages(scoped: &[Scoped], namespaces: &[&str]) -> Vec<String> {
    let got = hozo_config::ops().aimed(&loaded(&[], &[]), &scoped.to_vec(), &strings(namespaces));
    let got = got.unwrap_or_else(|err| panic!("want no error, got {err}"));
    got.into_iter().map(|each| each.message).collect()
}

/// 使える単位 `scoped` を、名前空間 `namespaces` のある仕様に照らした診断が、`want`（コード。ファイルは、どれも `PATH`）であることを
/// 確かめる。
fn assert_aimed(scoped: &[Scoped], namespaces: &[&str], want: &[&str]) {
    let loaded = loaded(&[], &[]);
    let got = match hozo_config::ops().aimed(&loaded, &scoped.to_vec(), &strings(namespaces)) {
        Ok(found) => found,
        Err(err) => panic!("want no error, got {err}"),
    };
    let codes: Vec<&str> = got.iter().map(|each| each.code.as_str()).collect();
    assert_eq!(codes, want, "diagnostics: {got:?}");
    for each in &got {
        assert_eq!(each.file.as_deref(), Some(PATH));
        assert_eq!(each.severity, Severity::Error);
        assert_eq!(each.range, None);
    }
}

/// 読んだ設定: 設定のファイルは `PATH`、`pluginDirs` は `plugins`、単位が `units`。
fn with_units(units: Vec<Unit>) -> Loaded {
    Loaded {
        units,
        ..loaded(&[], &[])
    }
}

fn units(loaded: &Loaded, manifests: &[SourceFile]) -> Units {
    match hozo_config::ops().units(loaded, &manifests.to_vec()) {
        Ok(checked) => checked,
        Err(err) => panic!("want no error, got {err}"),
    }
}

/// 設定 `loaded` の単位を、プラグイン `manifests` で確かめた診断が、`want`（コード。ファイルは、どれも `PATH`）であることを確かめる。
fn assert_units(loaded: &Loaded, manifests: &[SourceFile], want: &[&str]) {
    let got = units(loaded, manifests);
    let want: Vec<(&str, &str)> = want.iter().map(|code| (*code, PATH)).collect();
    assert_diagnostics(&got.diagnostics, &want);
}

/// トランスパイラを提供するプラグイン `std`: ベース `go`、`go-b`（言語は go）、`ts`（言語は ts）、`go` に乗る `go-x`、`go` と
/// `go-x` に乗る `go-y`。
fn standard() -> SourceFile {
    manifest(
        "std",
        "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n[[transpiler]]\nname = \"go-b\"\nlanguage = \"go\"\n[[transpiler]]\nname = \"ts\"\nlanguage = \"ts\"\n[[transpiler]]\nname = \"go-x\"\nlanguage = \"go\"\nrequires = [\"go\"]\n[[transpiler]]\nname = \"go-y\"\nlanguage = \"go\"\nrequires = [\"go\", \"go-x\"]\n",
    )
}

/// 読んだ設定: 設定のファイルは `PATH`、`pluginDirs` は `plugins`。`transpilers` が空でなければ、それを並べた単位が、一つ。
fn loaded(vocabularies: &[&str], transpilers: &[&str]) -> Loaded {
    Loaded {
        file: Some(PATH.to_string()),
        sources: default_sources(),
        imports: vec![],
        projects: vec![],
        plugin_dirs: strings(&["plugins"]),
        vocabularies: strings(vocabularies),
        units: if transpilers.is_empty() {
            vec![]
        } else {
            vec![unit(1, transpilers)]
        },
        options: tables(&[]),
        limits: default_limits(),
        settings: vec![],
        diagnostics: vec![],
    }
}

/// マニフェストのファイル: ディレクトリ `dir`（`plugins/http` など）の `hozo-plugin.toml`。
/// 中身は、鍵 `name`（ディレクトリの名前）と `wasm` の後ろに、`content`。
fn manifest_in(dir: &str, content: &str) -> SourceFile {
    let name = dir.rsplit('/').next().unwrap();
    bare_manifest(
        dir,
        &format!("name = \"{name}\"\nwasm = \"plugin.wasm\"\n{content}"),
    )
}

/// マニフェストのファイル: ディレクトリ `dir` の `hozo-plugin.toml`。中身は、`content` だけ。
fn bare_manifest(dir: &str, content: &str) -> SourceFile {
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
            "vocabulary = [\"spec/http.hozo\"]\n",
        ),
        manifest("valid", "vocabulary = [\"spec/valid.hozo\"]\n"),
        manifest(
            "design",
            "vocabulary = [\"spec/prd.hozo\", \"spec/adr.hozo\"]\n",
        ),
        manifest(
            "go",
            "vocabulary = [\"spec/go.hozo\"]\n[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\nrequires = []\n",
        ),
        manifest(
            "go-http",
            "[[transpiler]]\nname = \"go-http\"\nlanguage = \"go\"\nrequires = [\"go\", \"go-valid\", \"http\"]\n",
        ),
        manifest(
            "go-valid",
            "[[transpiler]]\nname = \"go-valid\"\nlanguage = \"go\"\nrequires = [\"go\", \"valid\"]\n",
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
                        units: vec![],
                        options: tables(&[]),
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
            "/ で始まる glob は、glob ごとに、診断 CFG_REQ3 で、sources に入れない。残りが空でも、既定の値にしない",
            || {
                let got = load("[hozo]\nsources = [\"a/*.hozo\", \"/abs/*.hozo\", \"b.hozo\", \"//c\"]\n");
                assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH), ("CFG_REQ3", PATH)]);
                assert_eq!(got.sources, strings(&["a/*.hozo", "b.hozo"]));
                for written in ["\"/abs/*.hozo\"", "\"//c\""] {
                    let named = |d: &Diagnostic| d.message.contains(written) && d.message.contains("sources");
                    assert_eq!(got.diagnostics.iter().filter(|d| named(d)).count(), 1, "{written}: {got:?}");
                }
                let got = load("[hozo]\nsources = [\"/abs/*.hozo\"]\n");
                assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH)]);
                assert_eq!(got.sources, strings(&[]));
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
        t.case(
            "ほかの鍵に誤りがあっても、sources は、読む",
            || {
                let got =
                    load("unknown = 1\nemit = 3\n[hozo]\nsources = [\"a.hozo\"]\nnope = true\n");
                assert_eq!(got.sources, strings(&["a.hozo"]));
                assert_eq!(
                    got.diagnostics.len(),
                    3,
                    "diagnostics: {:?}",
                    got.diagnostics
                );
            },
        );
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
            "書いた順に、pluginDirs と vocabularies になる",
            || {
                assert_keys(
                    "[hozo]\nplugin_dirs = [\"z\", \"vendor/plugins\", \"a\"]\nvocabularies = [\"http\", \"design\", \"db\"]\n",
                    (&["z", "vendor/plugins", "a"], &["http", "design", "db"]),
                );
            },
        );
        t.case(
            "同じ文字列を二度書いても、書いた並びのまま",
            || {
                assert_keys(
                    "[hozo]\nplugin_dirs = [\"a\", \"b\", \"a\"]\nvocabularies = [\"http\", \"http\"]\n",
                    (&["a", "b", "a"], &["http", "http"]),
                );
            },
        );
        t.case(
            "plugin_dirs の要素は、綴りを畳む: 空の要素と . を落とし、<名前>/.. を消す。頭の .. は残す",
            || {
                let dirs = "\"./plugins/\", \"sub/../plugins\", \"a//b/./c\", \"../shared/x/..\", \"../../up\", \"./\", \"a/..\", \"a/../..\"";
                assert_keys(
                    &format!("[hozo]\nplugin_dirs = [{dirs}]\nvocabularies = [\"./http\"]\n"),
                    (
                        &["plugins", "plugins", "a/b/c", "../shared", "../../up", ".", ".", ".."],
                        &["./http"],
                    ),
                );
            },
        );
        t.case(
            "plugin_dirs の、畳むと要素が残らない綴りと、.. だけの綴り",
            || {
                let dirs = "\"\", \"..\", \"./..\", \"a/../../b\"";
                assert_keys(
                    &format!("[hozo]\nplugin_dirs = [{dirs}]\n"),
                    (&[".", "..", "..", "../b"], &[]),
                );
            },
        );
        t.case(
            "plugin_dirs の / で始まる要素は、要素ごとに、診断を一つ返し、pluginDirs に入れない。ほかの要素と鍵は、そのまま",
            || {
                let got = load(
                    "[hozo]\nplugin_dirs = [\"./a/\", \"/abs/p\", \"../b\", \"/\", \"//c/..\"]\nvocabularies = [\"http\"]\n",
                );
                assert_diagnostics(
                    &got.diagnostics,
                    &[("CFG_REQ3", PATH), ("CFG_REQ3", PATH), ("CFG_REQ3", PATH)],
                );
                assert_eq!(got.plugin_dirs, strings(&["a", "../b"]));
                assert_eq!(got.vocabularies, strings(&["http"]));
                for written in ["\"/abs/p\"", "\"/\"", "\"//c/..\""] {
                    let named = |d: &Diagnostic| d.message.contains(written);
                    assert_eq!(got.diagnostics.iter().filter(|d| named(d)).count(), 1, "{written}: {got:?}");
                }
            },
        );
        t.case("鍵がなければ、空", || {
            assert_keys("", (&[], &[]));
            assert_keys("[hozo]\n", (&[], &[]));
            assert_keys("[hozo]\nsources = [\"a.hozo\"]\n", (&[], &[]));
            assert_keys("[hozo]\nplugin_dirs = [\"plugins\"]\n", (&["plugins"], &[]));
            assert_keys("[hozo]\nvocabularies = [\"http\"]\n", (&[], &["http"]));
        });
        t.case("空の配列は、空", || {
            assert_keys("[hozo]\nplugin_dirs = []\nvocabularies = []\n", (&[], &[]));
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

    fn config_req34(&self, t: &mut Suite) {
        /// `protocol` が `protocol` のプラグイン `name`（`None` なら、鍵がない）。後ろに、`content`。
        fn speaking(name: &str, protocol: Option<&str>, content: &str) -> SourceFile {
            let line = protocol.map_or(String::new(), |each| format!("protocol = \"{each}\"\n"));
            manifest(name, &format!("{line}{content}"))
        }
        fn protocols(loaded: &Loaded, manifests: &[SourceFile], version: &str) -> Vec<Diagnostic> {
            let got =
                hozo_config::ops().protocols(loaded, &manifests.to_vec(), &version.to_string());
            got.unwrap_or_else(|err| panic!("want no error, got {err}"))
        }
        const VOCABULARY: &str = "vocabulary = [\"v.hozo\"]\n";
        const GO: &str = "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n";
        const GO_HTTP: &str = "[[transpiler]]\nname = \"go-http\"\nlanguage = \"go\"\nrequires = [\"go\", \"http\"]\n";
        t.case(
            "語彙を読むプラグインの protocol が、版と合えば、診断にしない",
            || {
                let manifests = [speaking("http", Some("0.7"), VOCABULARY)];
                assert_eq!(
                    protocols(&loaded(&["http"], &[]), &manifests, "0.7"),
                    vec![]
                );
            },
        );
        t.case("vocabularies に書いたプラグインの protocol が合わなければ、診断 MAN_REQ1。ファイルは、マニフェスト", || {
            let manifests = [speaking("http", Some("0.6"), VOCABULARY)];
            let got = protocols(&loaded(&["http"], &[]), &manifests, "0.7");
            assert_diagnostics(&got, &[("MAN_REQ1", "plugins/http/hozo-plugin.toml")]);
            assert_eq!(got[0].severity, Severity::Error);
            assert_eq!(got[0].range, None);
        });
        t.case("protocol のないプラグインも、診断", || {
            let manifests = [speaking("http", None, VOCABULARY)];
            let got = protocols(&loaded(&["http"], &[]), &manifests, "0.7");
            assert_diagnostics(&got, &[("MAN_REQ1", "plugins/http/hozo-plugin.toml")]);
        });
        t.case(
            "単位のトランスパイラを提供するプラグインと、その requires のプラグインも、確かめる",
            || {
                let manifests = [
                    speaking("go", Some("0.6"), GO),
                    speaking("go-http", Some("0.5"), GO_HTTP),
                    speaking("http", None, VOCABULARY),
                ];
                let got = protocols(&loaded(&[], &["go", "go-http"]), &manifests, "0.7");
                assert_diagnostics(
                    &got,
                    &[
                        ("MAN_REQ1", "plugins/go-http/hozo-plugin.toml"),
                        ("MAN_REQ1", "plugins/go/hozo-plugin.toml"),
                        ("MAN_REQ1", "plugins/http/hozo-plugin.toml"),
                    ],
                );
            },
        );
        t.case(
            "requires でだけ届くプラグインは、単位に書かなければ、確かめない",
            || {
                let manifests = [
                    speaking("go", Some("0.7"), GO),
                    speaking("go-http", Some("0.7"), GO_HTTP),
                    speaking("http", None, VOCABULARY),
                ];
                assert_eq!(protocols(&loaded(&[], &["go"]), &manifests, "0.7"), vec![]);
            },
        );
        t.case(
            "vocabularies にも、requires にもあるプラグインの診断は、一つ",
            || {
                let manifests = [
                    speaking("go", Some("0.7"), GO),
                    speaking("go-http", Some("0.7"), GO_HTTP),
                    speaking("http", None, VOCABULARY),
                ];
                let got = protocols(&loaded(&["http"], &["go", "go-http"]), &manifests, "0.7");
                assert_diagnostics(&got, &[("MAN_REQ1", "plugins/http/hozo-plugin.toml")]);
            },
        );
        t.case(
            "入っているだけのプラグインの protocol は、診断にしない",
            || {
                let manifests = [
                    speaking("go", Some("0.6"), GO),
                    speaking("http", None, VOCABULARY),
                    speaking("used", Some("0.7"), VOCABULARY),
                ];
                assert_eq!(
                    protocols(&loaded(&["used"], &[]), &manifests, "0.7"),
                    vec![]
                );
            },
        );
        t.case(
            "protocol の合わないプラグインも、入っているものとして扱う: 語彙を選び、単位を確かめる",
            || {
                let manifests = [speaking("go", Some("0.6"), &format!("{VOCABULARY}{GO}"))];
                let chosen = vocabulary(&loaded(&[], &["go"]), &manifests);
                assert_eq!(chosen.diagnostics, vec![]);
                assert_eq!(chosen.files, vec![file("go", "v.hozo")]);
                assert_eq!(units(&loaded(&[], &["go"]), &manifests).diagnostics, vec![]);
            },
        );
        t.case(
            "診断にしたマニフェスト（MAN_REQ3 など）のプラグインは、確かめない",
            || {
                let manifests = [speaking("http", Some("0.6"), "nosuch = 1\n")];
                assert_eq!(
                    protocols(&loaded(&["http"], &[]), &manifests, "0.7"),
                    vec![]
                );
            },
        );
    }

    fn config_req33(&self, t: &mut Suite) {
        /// マニフェスト `plugins/p/hozo-plugin.toml`（中身は `content` だけ）一つの、診断のコードと、プラグインに数えたか。
        fn judged(content: &str) -> (Vec<String>, bool) {
            let got = vocabulary(&loaded(&["p"], &[]), &[bare_manifest("plugins/p", content)]);
            let manifest = Some("plugins/p/hozo-plugin.toml");
            let about = got
                .diagnostics
                .iter()
                .filter(|each| each.file.as_deref() == manifest);
            (
                about.map(|each| each.code.clone()).collect(),
                !got.files.is_empty(),
            )
        }
        /// 読める、いちばん多くの鍵を持つマニフェスト。
        const FULL: &str = "name = \"p\"\nwasm = \"bin/plugin.wasm\"\nprotocol = \"0.1\"\nvocabulary = [\"v.hozo\"]\ncontracts = [\"c\"]\n\n[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\nrequires = [\"base\"]\nseams = [\"a.s\"]\ninterprets = [\"a.i\"]\nunsupported = [\"a.u\"]\n\n[transpiler.language_options]\nfills = [\"anything\"]\nany = { deep = 1 }\n\n[read]\nnamespaces = [\"a\"]\n\n[import]\nformats = [\"openapi\"]\n\n[coverage]\nenabled = true\n";
        let unreadable = |content: &str| {
            assert_eq!(
                judged(content),
                (vec!["MAN_REQ3".to_string()], false),
                "{content}"
            );
        };
        t.case(
            "知っている鍵だけのマニフェストは、診断にせず、プラグインに数える",
            || {
                assert_eq!(judged(FULL), (vec![], true));
                assert_eq!(
                    judged("name = \"p\"\nvocabulary = [\"v.hozo\"]\n"),
                    (vec![], true)
                );
            },
        );
        t.case("知らない鍵のあるマニフェストは、読めない: ルート、[[transpiler]]、[read]、[import]、[coverage]", || {
            for (at, with) in [
                ("name = \"p\"\n", "name = \"p\"\nnosuch = 1\n"),
                ("language = \"go\"\n", "language = \"go\"\nnosuch = 1\n"),
                ("namespaces = [\"a\"]\n", "namespaces = [\"a\"]\nnosuch = 1\n"),
                ("formats = [\"openapi\"]\n", "formats = [\"openapi\"]\nnosuch = 1\n"),
                ("enabled = true\n", "enabled = true\nnosuch = 1\n"),
            ] {
                assert_eq!(FULL.matches(at).count(), 1, "{at}");
                unreadable(&FULL.replace(at, with));
            }
        });
        t.case("値の型が違うマニフェストは、読めない", || {
            for (at, with) in [
                ("name = \"p\"\n", "name = 1\n"),
                ("wasm = \"bin/plugin.wasm\"\n", "wasm = [\"bin/plugin.wasm\"]\n"),
                ("protocol = \"0.1\"\n", "protocol = 0.1\n"),
                ("vocabulary = [\"v.hozo\"]\n", "vocabulary = \"v.hozo\"\n"),
                ("contracts = [\"c\"]\n", "contracts = [1]\n"),
                ("language = \"go\"\n", "language = 1\n"),
                ("requires = [\"base\"]\n", "requires = \"base\"\n"),
                ("seams = [\"a.s\"]\n", "seams = [1]\n"),
                ("interprets = [\"a.i\"]\n", "interprets = \"a.i\"\n"),
                ("unsupported = [\"a.u\"]\n", "unsupported = \"a.u\"\n"),
                ("namespaces = [\"a\"]\n", "namespaces = \"a\"\n"),
                ("formats = [\"openapi\"]\n", "formats = \"openapi\"\n"),
                ("enabled = true\n", "enabled = \"yes\"\n"),
            ] {
                assert_eq!(FULL.matches(at).count(), 1, "{at}");
                unreadable(&FULL.replace(at, with));
            }
            unreadable("name = \"p\"\ntranspiler = \"go\"\n");
            unreadable("name = \"p\"\nread = \"a\"\n");
            unreadable("name = \"p\"\nimport = [\"openapi\"]\n");
            unreadable("name = \"p\"\ncoverage = true\n");
            unreadable("name = \"p\"\nwasm = \"w\"\n[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\nlanguage_options = \"x\"\n");
        });
        t.case("language_options に、JSON に写せない値（日時、inf、nan）があるマニフェストは、読めない", || {
            for value in ["1979-05-27", "inf", "[{ deep = nan }]"] {
                unreadable(&FULL.replace("fills = [\"anything\"]", &format!("fills = {value}")));
            }
        });
        t.case(
            "name が、ないか、空のマニフェストは、読めない",
            || {
                unreadable("vocabulary = [\"v.hozo\"]\n");
                unreadable("name = \"\"\nvocabulary = [\"v.hozo\"]\n");
            },
        );
        t.case("動かす口（[[transpiler]]、[read]、空でない [import] の formats）があるのに、wasm がなければ、読めない", || {
            unreadable("name = \"p\"\n[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n");
            unreadable("name = \"p\"\n[read]\nnamespaces = [\"a\"]\n");
            unreadable("name = \"p\"\n[import]\nformats = [\"openapi\"]\n");
            assert_eq!(judged("name = \"p\"\nvocabulary = [\"v.hozo\"]\n[import]\nformats = []\n[coverage]\nenabled = true\n"), (vec![], true));
        });
        t.case(
            "wasm が、空か、マニフェストのディレクトリの中を指す相対パスでなければ、読めない",
            || {
                for wasm in [
                    "",
                    "/abs/plugin.wasm",
                    "../plugin.wasm",
                    "a/../../plugin.wasm",
                ] {
                    unreadable(&format!(
                        "name = \"p\"\nwasm = \"{wasm}\"\nvocabulary = [\"v.hozo\"]\n"
                    ));
                }
                assert_eq!(
                    judged(
                        "name = \"p\"\nwasm = \"a/../plugin.wasm\"\nvocabulary = [\"v.hozo\"]\n"
                    ),
                    (vec![], true)
                );
            },
        );
        t.case("[[transpiler]] に、name か language がないか、空なら、読めない。同じ name が二つあっても、読めない", || {
            let with = |body: &str| format!("name = \"p\"\nwasm = \"w\"\n[[transpiler]]\n{body}");
            unreadable(&with("language = \"go\"\n"));
            unreadable(&with("name = \"\"\nlanguage = \"go\"\n"));
            unreadable(&with("name = \"go\"\n"));
            unreadable(&with("name = \"go\"\nlanguage = \"\"\n"));
            unreadable(&with("name = \"go\"\nlanguage = \"go\"\n[[transpiler]]\nname = \"go\"\nlanguage = \"ts\"\n"));
        });
        t.case("requires に、空の文字列か、自分の名前か、同じ名前が二度あれば、読めない", || {
            let with = |requires: &str| format!("name = \"p\"\nwasm = \"w\"\n[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\nrequires = {requires}\n");
            unreadable(&with("[\"\"]"));
            unreadable(&with("[\"base\", \"go\"]"));
            unreadable(&with("[\"base\", \"other\", \"base\"]"));
            assert_eq!(judged(&with("[\"base\", \"other\"]")).0, Vec::<String>::new());
        });
        t.case("seams か interprets に、空の文字列か、同じ FQN が二度あれば、読めない。両方にある FQN も、読めない", || {
            let with = |lists: &str| format!("name = \"p\"\nwasm = \"w\"\n[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n{lists}");
            unreadable(&with("seams = [\"\"]\n"));
            unreadable(&with("seams = [\"a.s\", \"a.s\"]\n"));
            unreadable(&with("interprets = [\"\"]\n"));
            unreadable(&with("interprets = [\"a.i\", \"a.i\"]\n"));
            unreadable(&with("seams = [\"a.s\", \"a.x\"]\ninterprets = [\"a.i\", \"a.x\"]\n"));
            assert_eq!(judged(&with("seams = [\"a.s\"]\ninterprets = [\"a.i\"]\nunsupported = [\"a.s\", \"a.s\", \"\"]\n")).0, Vec::<String>::new());
        });
        t.case(
            "[read] の namespaces が、ないか、空か、空の文字列か、同じ名前を二度持てば、読めない",
            || {
                let with = |body: &str| format!("name = \"p\"\nwasm = \"w\"\n[read]\n{body}");
                unreadable(&with(""));
                unreadable(&with("namespaces = []\n"));
                unreadable(&with("namespaces = [\"\"]\n"));
                unreadable(&with("namespaces = [\"a\", \"a\"]\n"));
            },
        );
        t.case("鍵 command のあるマニフェストは、診断 MAN_REQ5。ほかの誤りがあっても、これ一つ", || {
            let coded = |code: &str| (vec![code.to_string()], false);
            assert_eq!(judged(&format!("command = [\"old\"]\n{FULL}")), coded("MAN_REQ5"));
            assert_eq!(judged("command = \"old\"\nnosuch = 1\n[[transpiler]]\nrequires_vocabulary = [\"http\"]\n"), coded("MAN_REQ5"));
        });
        t.case("[[transpiler]] に requires_vocabulary のあるマニフェストは、診断 MAN_REQ6。読めない中身でも、これ一つ", || {
            let coded = |code: &str| (vec![code.to_string()], false);
            assert_eq!(judged(&FULL.replace("requires = [\"base\"]\n", "requires_vocabulary = [\"http\"]\n")), coded("MAN_REQ6"));
            assert_eq!(judged("nosuch = 1\n[[transpiler]]\nname = \"a\"\n[[transpiler]]\nrequires_vocabulary = 1\n"), coded("MAN_REQ6"));
        });
        t.case("なくした鍵も、置き場が違えば、知らない鍵: [[transpiler]] の command と、ルートの requires_vocabulary", || {
            unreadable("name = \"p\"\nwasm = \"w\"\n[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\ncommand = 1\n");
            unreadable("name = \"p\"\nrequires_vocabulary = []\n");
        });
        t.case(
            "空の transpiler と、formats のない [import] は、wasm を求めない",
            || {
                assert_eq!(
                    judged("name = \"p\"\nvocabulary = [\"v.hozo\"]\ntranspiler = []\n[import]\n"),
                    (vec![], true)
                );
            },
        );
        t.case(
            "TOML として読めないマニフェストは、なくした鍵の綴りがあっても、MAN_REQ3",
            || {
                unreadable("command = [\"old\"\n");
            },
        );
        t.case(
            "語彙のパスが、ディレクトリの上に出るマニフェストは、name が違っても、MAN_REQ3 一つ",
            || {
                assert_eq!(
                    judged("name = \"other\"\nvocabulary = [\"../v.hozo\"]\n"),
                    (vec!["MAN_REQ3".to_string()], false)
                );
            },
        );
        t.case("鍵 name が、ディレクトリの名前と違うマニフェストは、診断 MAN_REQ2 で、プラグインに数えない", || {
            assert_eq!(judged("name = \"other\"\nvocabulary = [\"v.hozo\"]\n"), (vec!["MAN_REQ2".to_string()], false));
            assert_eq!(judged("name = \"P\"\nvocabulary = [\"v.hozo\"]\n"), (vec!["MAN_REQ2".to_string()], false));
        });
        t.case(
            "診断は、重さが error で、位置を持たない",
            || {
                for content in [
                    "command = 1\n",
                    "[[transpiler]]\nrequires_vocabulary = 1\n",
                    "nosuch = 1\n",
                    "name = \"other\"\n",
                ] {
                    let got = vocabulary(&loaded(&[], &[]), &[bare_manifest("plugins/p", content)]);
                    assert_eq!(got.diagnostics.len(), 1, "{content}");
                    assert_eq!(got.diagnostics[0].severity, Severity::Error);
                    assert_eq!(got.diagnostics[0].range, None);
                    assert!(!got.diagnostics[0].message.is_empty());
                }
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
            "同じ名前の [[transpiler]] が、二つあるマニフェストは、読めない",
            || {
                let got = vocabulary(
                    &loaded(&[], &[]),
                    &[manifest(
                        "twice",
                        "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n",
                    )],
                );
                assert_diagnostics(
                    &got.diagnostics,
                    &[("MAN_REQ3", "plugins/twice/hozo-plugin.toml")],
                );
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
                        "vocabulary = [\"spec/go.hozo\"]\n[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\nrequires = [\n",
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
                            "vocabulary = [\"spec/go.hozo\"]\n[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\nrequires = \"http\"\n",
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
            "語彙もトランスパイラもないマニフェストは、読める",
            || {
                let got = vocabulary(
                    &loaded(&["http"], &["go"]),
                    &[
                        manifest("empty", ""),
                        manifest("go", "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n"),
                        manifest("http", "vocabulary = [\"spec/http.hozo\"]\n"),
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
                            &format!("vocabulary = [\"spec/web.hozo\", \"{path}\"]\n[[transpiler]]\nname = \"web\"\nlanguage = \"go\"\n"),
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
                            "vocabulary = [\"../x.hozo\"]\n[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\nrequires = [\"http\"]\n",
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
                        manifest("quiet", "[[transpiler]]\nname = \"q\"\nlanguage = \"go\"\n"),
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
            "プラグインの名前は、ディレクトリの名前",
            || {
                let manifests = [manifest("web", "vocabulary = [\"spec/http.hozo\"]\n")];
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
                    units: vec![],
                    options: tables(&[]),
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
            "/ で始まる glob は、glob ごとに、診断 CFG_REQ3 で、imports に入れない",
            || {
                let got = load(
                    "[hozo]\nimports = [\"../s/*.hozo\", \"/abs/*.hozo\", \"/\", \"b.hozo\"]\n",
                );
                assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH), ("CFG_REQ3", PATH)]);
                assert_eq!(got.imports, strings(&["../s/*.hozo", "b.hozo"]));
                for written in ["\"/abs/*.hozo\"", "\"/\""] {
                    let named = |d: &Diagnostic| {
                        d.message.contains(written) && d.message.contains("imports")
                    };
                    assert_eq!(
                        got.diagnostics.iter().filter(|d| named(d)).count(),
                        1,
                        "{written}: {got:?}"
                    );
                }
            },
        );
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
            let got = load("[lint]\n[options.other]\nimports = [\"b.hozo\"]\n");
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
            let got = load("[lint]\n[options.other]\nprojects = [\"b\"]\n");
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

    fn config_req17(&self, t: &mut Suite) {
        t.case(
            "トップレベルの、知らない鍵は、鍵ごとに、診断 CFG_REQ3",
            || {
                let got = load("unknown = 1\n[server]\nx = 1\n");
                assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH), ("CFG_REQ3", PATH)]);
            },
        );
        t.case(
            "テーブル hozo の、知らない鍵は、鍵ごとに、診断 CFG_REQ3",
            || {
                let got = load("[hozo]\nroot = 5\nwatch = \"many\"\n");
                assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH), ("CFG_REQ3", PATH)]);
            },
        );
        t.case("書ける鍵だけなら、診断はない", || {
            let got = load("[hozo]\nsources = [\"a.hozo\"]\nimports = []\nprojects = []\nplugin_dirs = []\nvocabularies = []\nmax_bindings = 1\nmax_nesting = 1\n[lint]\nnaming = \"off\"\n[options.go]\n[[emit]]\nnamespace = \"a\"\n");
            assert_eq!(got.diagnostics, vec![]);
        });
        t.case("知らない鍵があっても、書ける鍵の値は、読む", || {
            let got = load("extra = true\n[hozo]\nroot = 1\nsources = [\"a.hozo\"]\nplugin_dirs = [\"p\"]\n");
            assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH), ("CFG_REQ3", PATH)]);
            assert_eq!(got.sources, strings(&["a.hozo"]));
            assert_eq!(got.plugin_dirs, strings(&["p"]));
        });
        t.case("[lint] の鍵は、確かめない", || {
            assert_eq!(load("[lint]\nno-such-rule = \"off\"\n").diagnostics, vec![]);
        });
    }

    fn config_req18(&self, t: &mut Suite) {
        let read = |content: &str, codes: usize| -> Vec<Unit> {
            let got = load(content);
            let want = vec![("CFG_REQ3", PATH); codes];
            assert_diagnostics(&got.diagnostics, &want);
            got.units
        };
        let rejected = |content: &str, codes: usize| -> Vec<Vec<String>> {
            read(content, codes)
                .into_iter()
                .map(|unit| unit.rejected)
                .collect()
        };
        t.case("単位が、書いた順に並ぶ", || {
            let content = "[[emit]]\nnamespace = \"b\"\ntranspilers = [\"rust\", \"go\"]\nout = \"./gen/b/\"\nin = [\"spec/*.hozo\"]\n[emit.options.zeta]\n[emit.options.alpha]\nx = 1\n[[emit]]\nnamespace = \"a\"\ntranspilers = [\"go\"]\nout = \"gen/a\"\n";
            assert_eq!(
                read(content, 0),
                vec![
                    Unit {
                        index: 1,
                        namespace: "b".to_string(),
                        transpilers: strings(&["rust", "go"]),
                        out: "./gen/b/".to_string(),
                        options: valued(&[("alpha", json!({"x": 1})), ("zeta", json!({}))]),
                        scope: strings(&["spec/*.hozo"]),
                        rejected: vec![],
                    },
                    Unit {
                        index: 2,
                        namespace: "a".to_string(),
                        transpilers: strings(&["go"]),
                        out: "gen/a".to_string(),
                        options: tables(&[]),
                        scope: vec![],
                        rejected: vec![],
                    },
                ]
            );
        });
        t.case(
            "鍵のない単位は、文字列は、空の文字列、並びは、空",
            || {
                assert_eq!(read("[[emit]]\n", 0), vec![bare(1)]);
            },
        );
        t.case("emit がなければ、空", || {
            assert_eq!(read("", 0), vec![]);
            assert_eq!(read("[hozo]\nsources = [\"a.hozo\"]\n", 0), vec![]);
            assert_eq!(read("emit = []\n", 0), vec![]);
        });
        t.case(
            "インラインのテーブルの配列も、読む",
            || {
                let got = read("emit = [{ namespace = \"a\" }, { namespace = \"b\" }]\n", 0);
                let numbered: Vec<(i64, &str)> = got
                    .iter()
                    .map(|unit| (unit.index, unit.namespace.as_str()))
                    .collect();
                assert_eq!(numbered, vec![(1, "a"), (2, "b")]);
            },
        );
        t.case(
            "emit が、テーブルの配列でなければ、診断 CFG_REQ3 一つで、空",
            || {
                for content in [
                    "emit = 3\n",
                    "emit = \"go\"\n",
                    "[emit]\ntranspilers = [\"go\"]\n",
                    "emit = [1, 2]\n",
                    "emit = [{ namespace = \"a\" }, 1]\n",
                ] {
                    assert_eq!(read(content, 1), vec![], "content: {content:?}");
                }
            },
        );
        t.case(
            "in の / で始まる glob は、glob ごとに、診断 CFG_REQ3。その単位の rejected は、in が一つで、scope は、空",
            || {
                let good = "[[emit]]\nnamespace = \"a\"\ntranspilers = [\"go\"]\nout = \"gen/2\"\nin = [\"spec/*.hozo\"]\n";
                let bad = "[[emit]]\nnamespace = \"a\"\ntranspilers = [\"go\"]\nout = \"gen/1\"\nin = [\"spec/*.hozo\", \"/abs/*.hozo\", \"/b\"]\n";
                let units = read(&format!("{bad}\n{good}"), 2);
                let read_in: Vec<(Vec<String>, Vec<String>)> =
                    units.into_iter().map(|unit| (unit.rejected, unit.scope)).collect();
                assert_eq!(
                    read_in,
                    vec![(strings(&["in"]), vec![]), (vec![], strings(&["spec/*.hozo"]))]
                );
                let got = load(&format!("{good}\n{bad}"));
                for written in ["\"/abs/*.hozo\"", "\"/b\""] {
                    let named = |d: &Diagnostic| d.message.contains(written) && d.message.contains("2 番目");
                    assert_eq!(got.diagnostics.iter().filter(|d| named(d)).count(), 1, "{written}: {got:?}");
                }
                // 文字列の配列でない in は、型の診断だけ
                assert_eq!(rejected("[[emit]]\nin = [\"/abs/*.hozo\", 1]\n", 1), vec![strings(&["in"])]);
            },
        );
        t.case(
            "値の型が違う鍵は、鍵ごとに、診断 CFG_REQ3。鍵の名前が、rejected に入り、値は、鍵がないときと同じ",
            || {
                for (content, key) in [
                    ("[[emit]]\nnamespace = [3]\n", "namespace"),
                    ("[[emit]]\nout = 1\n", "out"),
                    ("[[emit]]\ntranspilers = 5\n", "transpilers"),
                    ("[[emit]]\ntranspilers = \"go\"\n", "transpilers"),
                    ("[[emit]]\ntranspilers = [\"a\", 1]\n", "transpilers"),
                    ("[[emit]]\nin = \"spec/*.hozo\"\n", "in"),
                    ("[[emit]]\nin = [1]\n", "in"),
                    ("[[emit]]\noptions = 1\n", "options"),
                    ("[[emit]]\n[emit.options]\ngo = 1\n[emit.options.rust]\n", "options"),
                ] {
                    let want = Unit { rejected: strings(&[key]), ..bare(1) };
                    assert_eq!(read(content, 1), vec![want], "content: {content:?}");
                }
                assert_eq!(
                    rejected("[[emit]]\ntranspilers = 3\nout = 2\nnamespace = 1\n", 3),
                    vec![strings(&["namespace", "out", "transpilers"])]
                );
            },
        );
        t.case(
            "知らない鍵は、鍵ごとに、診断 CFG_REQ3。鍵の名前が、rejected に入り、読めた鍵は、そのまま",
            || {
                let named = Unit {
                    namespace: "a".to_string(),
                    rejected: strings(&["color"]),
                    ..bare(1)
                };
                assert_eq!(
                    read("[[emit]]\nnamespace = \"a\"\ncolor = \"blue\"\n", 1),
                    vec![named]
                );
                assert_eq!(
                    rejected("[[emit]]\nsources = \"x\"\ncolor = \"blue\"\n", 2),
                    vec![strings(&["color", "sources"])]
                );
            },
        );
        t.case("options の中に、JSON に写せない値（日時、inf、nan）があれば、値の型が違う: 入れ子のテーブルと、配列の中も", || {
            for content in [
                "[[emit]]\n[emit.options.go]\nwhen = 1979-05-27\n",
                "[[emit]]\n[emit.options.go]\nnested = { at = 1979-05-27T07:32:00Z }\n",
                "[[emit]]\n[emit.options.go]\nlist = [1, [07:32:00]]\n",
                "[[emit]]\n[emit.options.go]\nx = -inf\n",
                "[[emit]]\n[emit.options.go]\nx = { y = nan }\n",
                "[[emit]]\n[emit.options.go]\nwhen = 1979-05-27\n[emit.options.rust]\nwhen = 1979-05-27\n",
            ] {
                assert_eq!(rejected(content, 1), vec![strings(&["options"])], "content: {content:?}");
            }
        });
        t.case("拒否した鍵のある単位も、書いた順に並ぶ。番号は、1 から", || {
            let got = read("[[emit]]\nout = 1\n[[emit]]\nnamespace = \"b\"\n[[emit]]\ncolor = 1\n[[emit]]\nnamespace = \"d\"\n", 2);
            let numbered: Vec<(i64, &str, usize)> =
                got.iter().map(|unit| (unit.index, unit.namespace.as_str(), unit.rejected.len())).collect();
            assert_eq!(numbered, vec![(1, "", 1), (2, "b", 0), (3, "", 1), (4, "d", 0)]);
        });
        t.case("in は、書いた順に、scope になる。空の配列は、空", || {
            let got = read(
                "[[emit]]\nin = [\"spec/*.hozo\", \"more/*.hozo\", \"spec/*.hozo\"]\n[[emit]]\nin = []\n",
                0,
            );
            let scopes: Vec<Vec<String>> = got.into_iter().map(|unit| unit.scope).collect();
            assert_eq!(
                scopes,
                vec![strings(&["spec/*.hozo", "more/*.hozo", "spec/*.hozo"]), vec![]]
            );
        });
        t.case(
            "設定のファイルがないときと、TOML として読めないときは、空",
            || {
                assert_eq!(load_file(None).units, vec![]);
                assert_eq!(read("[[emit]]\nnamespace = \"a\"\n[hozo\n", 1), vec![]);
            },
        );
        t.case(
            "鍵 hozo が、テーブルでなくても、単位は、読む",
            || {
                assert_eq!(read("hozo = 1\n[[emit]]\nnamespace = \"a\"\n", 1).len(), 1);
            },
        );
    }

    fn config_req19(&self, t: &mut Suite) {
        let read = |content: &str, codes: usize| -> TranspilerOptions {
            let got = load(content);
            let want = vec![("CFG_REQ3", PATH); codes];
            assert_diagnostics(&got.diagnostics, &want);
            got.options
        };
        t.case("鍵と、その値が、options になる", || {
            assert_eq!(
                read("[options.rust]\ncrate = \"c\"\n[options.go]\n[options.Zed]\nlist = [1, \"a\"]\n", 0),
                valued(&[
                    ("Zed", json!({"list": [1, "a"]})),
                    ("go", json!({})),
                    ("rust", json!({"crate": "c"})),
                ])
            );
        });
        t.case(
            "options がなければ、空。設定のファイルがないときと、TOML として読めないときも",
            || {
                assert_eq!(read("", 0), tables(&[]));
                assert_eq!(load_file(None).options, tables(&[]));
                assert_eq!(read("[options.go]\n[hozo\n", 1), tables(&[]));
            },
        );
        t.case(
            "options がテーブルでなければ、診断 CFG_REQ3 一つで、空",
            || {
                assert_eq!(read("options = 1\n", 1), tables(&[]));
                assert_eq!(read("options = [\"go\"]\n", 1), tables(&[]));
            },
        );
        t.case(
            "値がテーブルでない鍵は、鍵ごとに、診断 CFG_REQ3。その鍵は、入れない",
            || {
                assert_eq!(
                    read(
                        "[options]\ngo = 1\nrust = { crate = \"c\" }\nts = \"x\"\n",
                        2
                    ),
                    valued(&[("rust", json!({"crate": "c"}))])
                );
            },
        );
        t.case("値の中に、JSON に写せない値（日時、inf、nan）がある鍵は、鍵ごとに、診断 CFG_REQ3。その鍵は、入れない", || {
            assert_eq!(
                read("[options.go]\nwhen = 1979-05-27\n[options.rust]\ndeep = { list = [{ at = 1979-05-27 }] }\n[options.ts]\nx = 1\n[options.a]\nx = inf\n[options.b]\nx = [nan]\n", 4),
                valued(&[("ts", json!({"x": 1}))])
            );
        });
    }

    fn config_req20(&self, t: &mut Suite) {
        let std = || [standard()];
        t.case(
            "使える単位は、書いた順に返り、診断はない",
            || {
                let all = vec![unit(1, &["go"]), unit(2, &["go", "go-x"])];
                let got = units(&with_units(all.clone()), &std());
                assert_eq!(got.diagnostics, vec![]);
                assert_eq!(usable(&got), all);
            },
        );
        t.case("namespace、transpilers、out のどれかが欠けた単位は、単位ごとに、診断 CFG_REQ5 一つで、使わない", || {
            let whole = unit(5, &["go"]);
            let lacking = vec![
                Unit { namespace: String::new(), ..unit(1, &["go"]) },
                Unit { out: String::new(), ..unit(2, &["go"]) },
                unit(3, &[]),
                unit(4, &["go", ""]),
                whole.clone(),
                Unit { namespace: String::new(), out: String::new(), ..unit(6, &[]) },
            ];
            let got = units(&with_units(lacking), &std());
            assert_diagnostics(&got.diagnostics, &[("CFG_REQ5", PATH); 5]);
            assert_eq!(usable(&got), vec![whole]);
        });
        t.case("out が、ルートの下のディレクトリでない単位は、単位ごとに、診断 CFG_REQ3 一つで、使わない", || {
            let outside = |index: i64, out: &str| Unit { out: out.to_string(), ..unit(index, &["go"]) };
            let all = vec![outside(1, "../gen"), outside(2, "."), outside(3, "/tmp/gen"), outside(4, "./gen/")];
            let got = units(&with_units(all), &std());
            assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH); 3]);
            assert_eq!(usable(&got), vec![outside(4, "./gen/")]);
        });
        t.case("transpilers に、同じ名前を二度書いた単位は、二度目から後の一つごとに、診断 CFG_REQ3 で、使わない", || {
            let got = units(&with_units(vec![unit(1, &["go", "go-x", "go", "go"])]), &std());
            assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH); 2]);
            assert_eq!(usable(&got), vec![]);
        });
        t.case(
            "欠けている所が二つあれば、診断も二つ",
            || {
                let both = Unit {
                    out: "..".to_string(),
                    ..unit(1, &[])
                };
                assert_units(&with_units(vec![both]), &std(), &["CFG_REQ3", "CFG_REQ5"]);
            },
        );
        t.case(
            "拒否した鍵のある単位は、使わない。読めた鍵の、欠けている所は、診断にする",
            || {
                let refused = |index: i64, keys: &[&str]| Unit {
                    rejected: strings(keys),
                    ..unit(index, &["go"])
                };
                let got = units(
                    &with_units(vec![refused(1, &["color"]), unit(2, &["go"])]),
                    &std(),
                );
                assert_eq!(got.diagnostics, vec![]);
                assert_eq!(usable(&got), vec![unit(2, &["go"])]);
                let flawed = vec![
                    Unit {
                        namespace: String::new(),
                        ..refused(1, &["color"])
                    },
                    Unit {
                        out: "../x".to_string(),
                        transpilers: strings(&["go", "go"]),
                        ..refused(2, &["in"])
                    },
                ];
                assert_units(
                    &with_units(flawed),
                    &std(),
                    &["CFG_REQ5", "CFG_REQ3", "CFG_REQ3"],
                );
            },
        );
        t.case(
            "拒否した鍵は、欠けている鍵に数えない: ほかの鍵が欠けていれば、診断 CFG_REQ5",
            || {
                let refused = |keys: &[&str]| Unit {
                    rejected: strings(keys),
                    ..bare(1)
                };
                let whole = unit(1, &["go"]);
                let silent = vec![
                    Unit {
                        namespace: whole.namespace.clone(),
                        out: whole.out.clone(),
                        ..refused(&["transpilers"])
                    },
                    Unit {
                        transpilers: whole.transpilers.clone(),
                        out: whole.out.clone(),
                        ..refused(&["namespace"])
                    },
                    Unit {
                        namespace: whole.namespace.clone(),
                        transpilers: whole.transpilers.clone(),
                        ..refused(&["out"])
                    },
                    refused(&["namespace", "out", "transpilers"]),
                ];
                let got = units(&with_units(silent), &std());
                assert_eq!(got.diagnostics, vec![]);
                assert_eq!(usable(&got), vec![]);
                for keys in [
                    &["transpilers"][..],
                    &["namespace"],
                    &["out"],
                    &["namespace", "out"],
                ] {
                    assert_units(&with_units(vec![refused(keys)]), &std(), &["CFG_REQ5"]);
                }
            },
        );
        t.case(
            "使わない単位は、プラグインに照らさない",
            || {
                // nope を提供するプラグインは、ない。使える単位なら、CFG_REQ7。
                assert_units(
                    &with_units(vec![unit(1, &["nope", "nope"])]),
                    &std(),
                    &["CFG_REQ3"],
                );
            },
        );
    }

    fn config_req21(&self, t: &mut Suite) {
        let std = || [standard()];
        let optioned = |index: i64, transpilers: &[&str], options: &[&str]| Unit {
            options: tables(options),
            ..unit(index, transpilers)
        };
        t.case(
            "単位の transpilers にない [emit.options.<名前>] は、診断 CFG_REQ14。その単位は、使う",
            || {
                let stray = optioned(1, &["go"], &["go", "go-x"]);
                let got = units(&with_units(vec![stray.clone()]), &std());
                assert_diagnostics(&got.diagnostics, &[("CFG_REQ14", PATH)]);
                assert_eq!(usable(&got), vec![stray]);
            },
        );
        t.case(
            "transpilers を拒否した単位は、CFG_REQ14 にしない。ほかの鍵を拒否した単位は、する",
            || {
                let refused = |key: &str, transpilers: &[&str]| Unit {
                    rejected: strings(&[key]),
                    ..optioned(1, transpilers, &["go", "go-x"])
                };
                let got = units(&with_units(vec![refused("transpilers", &[])]), &std());
                assert_eq!(got.diagnostics, vec![]);
                let got = units(&with_units(vec![refused("color", &["go"])]), &std());
                assert_diagnostics(&got.diagnostics, &[("CFG_REQ14", PATH)]);
                assert_eq!(usable(&got), vec![]);
            },
        );
        t.case(
            "CFG_REQ14 は、単位と名前の組ごと: ほかの単位の transpilers にあっても",
            || {
                let all = vec![
                    optioned(1, &["go", "go-x"], &["go-x"]),
                    optioned(2, &["go-b"], &["go-x", "ts"]),
                    optioned(3, &["ts"], &["go"]),
                ];
                assert_units(&with_units(all), &std(), &["CFG_REQ14"; 3]);
            },
        );
        t.case(
            "使わない単位の [emit.options.<名前>] も、確かめる",
            || {
                let lacking = Unit {
                    out: String::new(),
                    ..optioned(1, &["go"], &["go-x"])
                };
                assert_units(
                    &with_units(vec![lacking]),
                    &std(),
                    &["CFG_REQ14", "CFG_REQ5"],
                );
            },
        );
        t.case(
            "どの単位の transpilers にもない [options.<名前>] は、名前ごとに、診断 CFG_REQ17",
            || {
                let loaded = Loaded {
                    options: tables(&["go", "go-x", "ts"]),
                    ..with_units(vec![unit(1, &["go"]), unit(2, &["go-b"])])
                };
                assert_units(&loaded, &std(), &["CFG_REQ17"; 2]);
            },
        );
        t.case(
            "どれかの単位の transpilers にあれば、診断はない",
            || {
                let loaded = Loaded {
                    options: tables(&["go", "go-x"]),
                    ..with_units(vec![unit(1, &["go"]), unit(2, &["go", "go-x"])])
                };
                assert_units(&loaded, &std(), &[]);
            },
        );
        t.case("CFG_REQ17 が見るのは、使える単位だけ", || {
            let lacking = Unit {
                out: String::new(),
                ..unit(1, &["go"])
            };
            let loaded = Loaded {
                options: tables(&["go"]),
                ..with_units(vec![lacking])
            };
            assert_units(&loaded, &std(), &["CFG_REQ17", "CFG_REQ5"]);
        });
        t.case(
            "単位がなければ、[options.<名前>] は、どれも、診断 CFG_REQ17",
            || {
                let loaded = Loaded {
                    options: tables(&["go"]),
                    ..with_units(vec![])
                };
                assert_units(&loaded, &std(), &["CFG_REQ17"]);
            },
        );
    }

    fn config_req22(&self, t: &mut Suite) {
        let std = || [standard()];
        let at = |index: i64, out: &str| Unit {
            out: out.to_string(),
            ..unit(index, &["go"])
        };
        t.case(
            "同じディレクトリの out は、診断 CFG_REQ10 一つ。どちらの単位も、使う",
            || {
                let all = vec![at(1, "gen/a"), at(2, "./gen/a/")];
                let got = units(&with_units(all.clone()), &std());
                assert_diagnostics(&got.diagnostics, &[("CFG_REQ10", PATH)]);
                assert_eq!(usable(&got), all);
            },
        );
        t.case(
            "一方が、他方の下にある out は、診断 CFG_REQ10 一つ",
            || {
                assert_units(
                    &with_units(vec![at(1, "gen/a/sub"), at(2, "gen/a")]),
                    &std(),
                    &["CFG_REQ10"],
                );
            },
        );
        t.case(
            "診断は、単位の組ごと: 三つが重なれば、三つ",
            || {
                let all = vec![
                    at(1, "gen"),
                    at(2, "gen/a"),
                    at(3, "other"),
                    at(4, "gen/a/b"),
                ];
                assert_units(&with_units(all), &std(), &["CFG_REQ10"; 3]);
            },
        );
        t.case("重ならない out は、診断にしない", || {
            assert_units(
                &with_units(vec![at(1, "gen/a"), at(2, "gen/ab"), at(3, "gen/b")]),
                &std(),
                &[],
            );
        });
        t.case("使わない単位の out は、比べない", || {
            let lacking = Unit {
                transpilers: vec![],
                ..at(2, "gen/a")
            };
            assert_units(
                &with_units(vec![at(1, "gen/a"), lacking]),
                &std(),
                &["CFG_REQ5"],
            );
        });
    }

    fn config_req23(&self, t: &mut Suite) {
        let dup = |plugin: &str| {
            manifest(
                plugin,
                "[[transpiler]]\nname = \"dup\"\nlanguage = \"go\"\n",
            )
        };
        t.case(
            "どのプラグインも提供しない名前は、単位と名前の組ごとに、診断 CFG_REQ7",
            || {
                // std は、プラグインの名前で、トランスパイラの名前ではない。
                let all = vec![unit(1, &["go", "nope"]), unit(2, &["nope", "std"])];
                assert_units(&with_units(all), &[standard()], &["CFG_REQ7"; 3]);
            },
        );
        t.case(
            "二つ以上のプラグインが提供する名前は、単位と名前の組ごとに、診断 CFG_REQ8",
            || {
                let all = vec![unit(1, &["dup"]), unit(2, &["go", "dup"])];
                assert_units(
                    &with_units(all),
                    &[standard(), dup("one"), dup("two"), dup("three")],
                    &["CFG_REQ8"; 2],
                );
            },
        );
        t.case(
            "ちょうど一つのプラグインが提供する名前は、診断にしない",
            || {
                assert_units(
                    &with_units(vec![unit(1, &["go", "go-x"])]),
                    &[standard(), dup("one")],
                    &[],
                );
            },
        );
        t.case(
            "プラグインが、一つも入っていなければ、どの名前も、診断 CFG_REQ7",
            || {
                assert_units(
                    &with_units(vec![unit(1, &["go", "go-x"])]),
                    &[],
                    &["CFG_REQ7"; 2],
                );
            },
        );
        t.case(
            "読めないマニフェストのプラグインは、入っていない",
            || {
                let broken = manifest(
                    "std",
                    "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\nrequires = 5\n",
                );
                assert_units(
                    &with_units(vec![unit(1, &["go"])]),
                    &[broken],
                    &["CFG_REQ7"],
                );
            },
        );
        t.case("同じ名前のプラグインが、二つのディレクトリにあれば、plugin_dirs の順で、最初のものだけが、入っている", || {
            let loaded = Loaded {
                plugin_dirs: strings(&["near", "far"]),
                ..with_units(vec![unit(1, &["go"])])
            };
            let go = "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n";
            assert_units(&loaded, &[manifest_in("far/std", go), manifest_in("near/std", go)], &[]);
        });
    }

    fn config_req24(&self, t: &mut Suite) {
        let mixed = || {
            manifest(
                "mixed",
                "[[transpiler]]\nname = \"ts-on-go\"\nlanguage = \"ts\"\nrequires = [\"go\"]\n",
            )
        };
        t.case(
            "language が、そろっていない単位は、単位ごとに、診断 CFG_REQ9 一つ",
            || {
                let all = vec![
                    unit(1, &["go", "ts-on-go"]),
                    unit(2, &["go", "go-x", "ts-on-go"]),
                    unit(3, &["go", "go-x"]),
                ];
                assert_units(&with_units(all), &[standard(), mixed()], &["CFG_REQ9"; 2]);
            },
        );
        t.case(
            "language が、そろっていれば、診断にしない",
            || {
                assert_units(
                    &with_units(vec![unit(1, &["go", "go-x", "go-y"])]),
                    &[standard()],
                    &[],
                );
                assert_units(&with_units(vec![unit(1, &["ts"])]), &[standard()], &[]);
            },
        );
        t.case(
            "二つ以上のプラグインが提供する名前の language は、見ない",
            || {
                let one = manifest(
                    "one",
                    "[[transpiler]]\nname = \"dup\"\nlanguage = \"ts\"\nrequires = [\"go\"]\n",
                );
                let two = manifest(
                    "two",
                    "[[transpiler]]\nname = \"dup\"\nlanguage = \"ts\"\nrequires = [\"go\"]\n",
                );
                assert_units(
                    &with_units(vec![unit(1, &["go", "dup"])]),
                    &[standard(), one, two],
                    &["CFG_REQ8"],
                );
            },
        );
    }

    fn config_req25(&self, t: &mut Suite) {
        let needs = || {
            manifest("needs", "[[transpiler]]\nname = \"go-v\"\nrequires = [\"go\", \"voc\"]\nlanguage = \"go\"\n[[transpiler]]\nname = \"go-w\"\nrequires = [\"go\", \"voc\", \"absent\"]\nlanguage = \"go\"\n[[transpiler]]\nname = \"go-z\"\nrequires = [\"go\", \"go-x\", \"absent\"]\nlanguage = \"go\"\n")
        };
        let voc = || manifest("voc", "vocabulary = [\"spec/voc.hozo\"]\n");
        t.case("requires のトランスパイラの名前が、transpilers になければ、単位と名前の組ごとに、診断 CFG_REQ12", || {
            // go-y は、go と go-x を要る。
            assert_units(&with_units(vec![unit(1, &["go", "go-y"])]), &[standard()], &["CFG_REQ12"]);
            let all = vec![unit(1, &["go", "go-y"]), unit(2, &["go", "go-x", "go-y"]), unit(3, &["go", "go-y"])];
            assert_units(&with_units(all), &[standard()], &["CFG_REQ12"; 2]);
        });
        t.case(
            "同じ名前を、二つのトランスパイラが要っても、診断は、一つ",
            || {
                // go-y と go-z が、どちらも、go-x を要る。absent は、入っていない。
                let got = units(
                    &with_units(vec![unit(1, &["go", "go-y", "go-z"])]),
                    &[standard(), needs(), voc()],
                );
                assert_diagnostics(
                    &got.diagnostics,
                    &[("CFG_REQ12", PATH), ("CFG_REQ18", PATH)],
                );
            },
        );
        t.case(
            "requires の名前のプラグインが、入っていれば、診断にしない",
            || {
                assert_units(
                    &with_units(vec![unit(1, &["go", "go-v"])]),
                    &[standard(), needs(), voc()],
                    &[],
                );
            },
        );
        t.case("requires の名前の、トランスパイラも、プラグインも、入っていなければ、単位と名前の組ごとに、診断 CFG_REQ18", || {
            assert_units(&with_units(vec![unit(1, &["go", "go-w"])]), &[standard(), needs(), voc()], &["CFG_REQ18"]);
            // voc も、入っていない。
            assert_units(&with_units(vec![unit(1, &["go", "go-w"])]), &[standard(), needs()], &["CFG_REQ18"; 2]);
        });
        t.case("requires の名前が、トランスパイラの名前で、それを提供しない、別のプラグインの名前でもあれば、診断 CFG_REQ21", || {
            let rider = manifest("rider", "[[transpiler]]\nname = \"go-r\"\nlanguage = \"go\"\nrequires = [\"go\", \"go-x\"]\n");
            let clash = manifest("go-x", "");
            let loaded = with_units(vec![unit(1, &["go", "go-x", "go-r"])]);
            assert_units(&loaded, &[standard(), rider.clone(), clash], &["CFG_REQ21"]);
            assert_units(&loaded, &[standard(), rider], &[]);
        });
        t.case(
            "プラグインが、自分と同じ名前のトランスパイラを提供するのは、診断にしない",
            || {
                let go = manifest("go", "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n");
                let rider = manifest(
                    "rider",
                    "[[transpiler]]\nname = \"go-r\"\nlanguage = \"go\"\nrequires = [\"go\"]\n",
                );
                assert_units(
                    &with_units(vec![unit(1, &["go", "go-r"])]),
                    &[go, rider],
                    &[],
                );
            },
        );
    }

    fn config_req26(&self, t: &mut Suite) {
        let looped = || {
            manifest("loop", "[[transpiler]]\nname = \"loop-a\"\nlanguage = \"go\"\nrequires = [\"loop-b\"]\n[[transpiler]]\nname = \"loop-b\"\nlanguage = \"go\"\nrequires = [\"loop-a\"]\n")
        };
        t.case(
            "ベースが、二つ以上の単位は、単位ごとに、診断 CFG_REQ13 一つ",
            || {
                assert_units(
                    &with_units(vec![unit(1, &["go", "go-b"])]),
                    &[standard()],
                    &["CFG_REQ13"],
                );
                assert_units(
                    &with_units(vec![unit(1, &["go", "go-b", "go-x"])]),
                    &[standard()],
                    &["CFG_REQ13"],
                );
            },
        );
        t.case(
            "ベースが、一つもない単位は、単位ごとに、診断 CFG_REQ13 一つ",
            || {
                assert_units(
                    &with_units(vec![unit(1, &["loop-a", "loop-b"])]),
                    &[standard(), looped()],
                    &["CFG_REQ13"],
                );
                // go-x は、go を要る: go が、transpilers にない（CFG_REQ12）ので、ベースも、ない。
                assert_units(
                    &with_units(vec![unit(1, &["go-x"])]),
                    &[standard()],
                    &["CFG_REQ12", "CFG_REQ13"],
                );
            },
        );
        t.case(
            "ベースが、ちょうど一つなら、診断にしない",
            || {
                assert_units(
                    &with_units(vec![unit(1, &["go"]), unit(2, &["go-b", "go-x"])]),
                    &[standard()],
                    &["CFG_REQ12"],
                );
                assert_units(
                    &with_units(vec![unit(1, &["go", "go-x"])]),
                    &[standard()],
                    &[],
                );
            },
        );
        t.case("ベースが決まらない単位には、返さない: 提供されない名前、二つ以上が提供する名前、入っていない requires", || {
            assert_units(&with_units(vec![unit(1, &["go", "go-b", "nope"])]), &[standard()], &["CFG_REQ7"]);
            let dup = |plugin: &str| manifest(plugin, "[[transpiler]]\nname = \"dup\"\nlanguage = \"go\"\n");
            assert_units(&with_units(vec![unit(1, &["loop-a", "loop-b", "dup"])]), &[looped(), dup("one"), dup("two")], &["CFG_REQ8"]);
            let needy = manifest("needy", "[[transpiler]]\nname = \"needy\"\nlanguage = \"go\"\nrequires = [\"go\", \"absent\"]\n");
            assert_units(&with_units(vec![unit(1, &["go", "go-b", "needy"])]), &[standard(), needy], &["CFG_REQ18"]);
        });
    }

    fn config_req27(&self, t: &mut Suite) {
        let seams = || {
            manifest("seams", "[[transpiler]]\nname = \"seam-a\"\nrequires = [\"go\"]\nlanguage = \"go\"\nseams = [\"a.dec\"]\n[[transpiler]]\nname = \"seam-b\"\nrequires = [\"go\"]\nlanguage = \"go\"\nseams = [\"a.dec\", \"a.other\"]\n[[transpiler]]\nname = \"seam-c\"\nrequires = [\"go\"]\nlanguage = \"go\"\nseams = [\"a.other\", \"a.dec\"]\n[[transpiler]]\nname = \"seam-d\"\nrequires = [\"go\"]\nlanguage = \"go\"\nseams = [\"x.unknown\"]\n")
        };
        t.case("二つ以上のトランスパイラが、seams に書いたデコレータは、単位とデコレータの組ごとに、診断 CFG_REQ16", || {
            assert_units(&with_units(vec![unit(1, &["go", "seam-a", "seam-b"])]), &[standard(), seams()], &["CFG_REQ16"]);
            // a.dec は、三つが書くが、診断は、一つ。a.other も、一つ。
            assert_units(&with_units(vec![unit(1, &["go", "seam-a", "seam-b", "seam-c"])]), &[standard(), seams()], &["CFG_REQ16"; 2]);
        });
        t.case(
            "別の単位のトランスパイラが書いたデコレータとは、比べない",
            || {
                let all = vec![unit(1, &["go", "seam-a"]), unit(2, &["go", "seam-b"])];
                assert_units(&with_units(all), &[standard(), seams()], &[]);
            },
        );
        t.case(
            "一つのトランスパイラだけが書くデコレータは、診断にしない",
            || {
                assert_units(
                    &with_units(vec![unit(1, &["go", "seam-a", "seam-d"])]),
                    &[standard(), seams()],
                    &[],
                );
            },
        );
    }

    fn config_req28(&self, t: &mut Suite) {
        t.case(
            "使える単位のトランスパイラから、語彙を選ぶ: どの単位のものも",
            || {
                let loaded = with_units(vec![unit(1, &["go"]), unit(2, &["go-http"])]);
                assert_selected(
                    &loaded,
                    &plugins(),
                    &[file("go", "spec/go.hozo"), file("http", "spec/http.hozo")],
                );
            },
        );
        t.case(
            "使わない単位のトランスパイラからは、選ばない",
            || {
                let lacking = Unit {
                    out: String::new(),
                    ..unit(1, &["go"])
                };
                let outside = Unit {
                    out: "..".to_string(),
                    ..unit(2, &["go-http"])
                };
                let doubled = unit(3, &["go-valid", "go-valid"]);
                assert_selected(
                    &with_units(vec![lacking, outside, doubled]),
                    &plugins(),
                    &[],
                );
            },
        );
    }

    fn config_req29(&self, t: &mut Suite) {
        let declaring = || {
            manifest(
                "decl",
                "[[transpiler]]\nname = \"base\"\nlanguage = \"go\"\nseams = [\"a.seam\"]\ninterprets = [\"a.read\", \"a.both\"]\nunsupported = [\"a.old\", \"a.gone\"]\n[[transpiler]]\nname = \"rider\"\nlanguage = \"go\"\nrequires = [\"base\"]\nseams = [\"a.both\"]\ninterprets = [\"a.more\"]\nunsupported = [\"a.gone\", \"a.worn\"]\n[[transpiler]]\nname = \"alone\"\nlanguage = \"go\"\ninterprets = [\"a.alone\"]\nunsupported = [\"a.never\"]\n",
            )
        };
        let unsupported = |checked: &Units| -> Vec<Vec<String>> {
            let targets = checked.targets.iter();
            targets.map(|target| target.unsupported.clone()).collect()
        };
        t.case("対応しないデコレータは、単位ごと: その単位のトランスパイラの unsupported を、最初に出た順で、一度ずつ", || {
            let all = vec![unit(1, &["base", "rider"]), unit(2, &["base"])];
            let got = units(&with_units(all.clone()), &[declaring()]);
            assert_eq!(got.diagnostics, vec![]);
            assert_eq!(usable(&got), all);
            assert_eq!(
                unsupported(&got),
                vec![strings(&["a.old", "a.gone", "a.worn"]), strings(&["a.old", "a.gone"])]
            );
        });
        t.case("解釈するデコレータは、使える単位のすべての、interprets と seams。単位に書いていないトランスパイラのものは、入らない", || {
            let all = vec![unit(1, &["base"]), unit(2, &["base", "rider"])];
            let got = units(&with_units(all), &[declaring()]);
            assert_eq!(
                got.interpreted,
                strings(&["a.read", "a.both", "a.seam", "a.more"])
            );
        });
        t.case(
            "使わない単位のトランスパイラのものは、入らない",
            || {
                let lacking = Unit {
                    out: String::new(),
                    ..unit(1, &["alone"])
                };
                let got = units(
                    &with_units(vec![lacking, unit(2, &["base"])]),
                    &[declaring()],
                );
                assert_eq!(got.interpreted, strings(&["a.read", "a.both", "a.seam"]));
                assert_eq!(unsupported(&got), vec![strings(&["a.old", "a.gone"])]);
            },
        );
        t.case("提供するプラグインが、ちょうど一つでない名前のトランスパイラのものは、入らない", || {
            let twin = |plugin: &str| {
                manifest(plugin, "[[transpiler]]\nname = \"twin\"\nlanguage = \"go\"\ninterprets = [\"a.twin\"]\nunsupported = [\"a.twin\"]\n")
            };
            let got = units(&with_units(vec![unit(1, &["base", "twin", "nope"])]), &[declaring(), twin("one"), twin("two")]);
            assert_eq!(got.interpreted, strings(&["a.read", "a.both", "a.seam"]));
            assert_eq!(unsupported(&got), vec![strings(&["a.old", "a.gone"])]);
        });
        t.case("単位がなければ、どちらも、空", || {
            let got = units(&with_units(vec![]), &[declaring()]);
            assert_eq!(got.targets, vec![]);
            assert_eq!(got.interpreted, strings(&[]));
        });
    }

    fn config_req30(&self, t: &mut Suite) {
        t.case(
            "in を書いた単位に、合ったファイルが、一つもなければ、単位ごとに、診断 CFG_REQ11",
            || {
                let all = [
                    scoped(scoping(1, "a", &["api/*.hozo"]), &[]),
                    scoped(scoping(2, "a", &["spec/*.hozo"]), &["spec/a.hozo"]),
                    scoped(scoping(3, "a", &["x/*.hozo", "y/*.hozo"]), &[]),
                ];
                assert_aimed(&all, &["a"], &["CFG_REQ11", "CFG_REQ11"]);
            },
        );
        t.case(
            "in のない単位は、合ったファイルがなくても、診断にしない",
            || {
                assert_aimed(&[scoped(scoping(1, "a", &[]), &[])], &["a"], &[]);
            },
        );
        t.case(
            "合ったファイルがあれば、診断にしない",
            || {
                assert_aimed(
                    &[scoped(scoping(1, "a", &["*.hozo"]), &["a.hozo", "b.hozo"])],
                    &["a"],
                    &[],
                );
            },
        );
        t.case("単位がなければ、診断はない", || {
            assert_aimed(&[], &["a"], &[]);
        });
        t.case(
            "並びは、単位の順。メッセージは、何番目の単位かと、glob を含む",
            || {
                let all = [
                    scoped(scoping(4, "a", &["late/*.hozo"]), &[]),
                    scoped(scoping(2, "a", &["x/*.hozo", "y/*.hozo"]), &[]),
                ];
                let got = aimed_messages(&all, &["a"]);
                assert_eq!(got.len(), 2, "{got:?}");
                assert!(
                    got[0].contains('4') && got[0].contains("late/*.hozo"),
                    "{got:?}"
                );
                for part in ["2", "x/*.hozo", "y/*.hozo"] {
                    assert!(got[1].contains(part), "{got:?}");
                }
            },
        );
    }

    fn config_req31(&self, t: &mut Suite) {
        let whole =
            |index: i64, namespace: &str| scoped(scoping(index, namespace, &[]), &["a.hozo"]);
        t.case(
            "namespace の名前空間も、子孫も、仕様になければ、診断 CFG_REQ4",
            || {
                assert_aimed(&[whole(1, "a"), whole(2, "b")], &["", "a"], &["CFG_REQ4"]);
                assert_aimed(&[whole(1, "a.b")], &["a"], &["CFG_REQ4"]);
                assert_aimed(&[whole(1, "a")], &["ab"], &["CFG_REQ4"]);
            },
        );
        t.case(
            "名前空間そのものか、子孫が、仕様にあれば、診断にしない",
            || {
                assert_aimed(&[whole(1, "a"), whole(2, "b")], &["a", "b.c.d"], &[]);
            },
        );
        t.case(
            "同じ namespace の単位が、二つあっても、診断は、一つ",
            || {
                assert_aimed(
                    &[whole(1, "b"), whole(2, "c"), whole(3, "b")],
                    &["a"],
                    &["CFG_REQ4", "CFG_REQ4"],
                );
            },
        );
        t.case("in の診断が先で、namespace の診断が後", || {
            let all = [
                scoped(scoping(1, "lost", &[]), &[]),
                scoped(scoping(2, "a", &["api/*.hozo"]), &[]),
            ];
            assert_aimed(&all, &["a"], &["CFG_REQ11", "CFG_REQ4"]);
        });
        t.case(
            "並びは、単位の順。メッセージは、名前を含む",
            || {
                let got = aimed_messages(&[whole(1, "lost.deep"), whole(2, "gone")], &["a"]);
                assert_eq!(got.len(), 2, "{got:?}");
                assert!(got[0].contains("lost.deep"), "{got:?}");
                assert!(got[1].contains("gone"), "{got:?}");
            },
        );
    }

    fn config_req36(&self, t: &mut Suite) {
        fn contracts(loaded: &Loaded, manifests: &[SourceFile]) -> Vec<String> {
            let got = hozo_config::ops().contracts(loaded, &manifests.to_vec());
            got.unwrap_or_else(|err| panic!("want no error, got {err}"))
        }
        const GO: &str =
            "contracts = [\"go.c\"]\n[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n";
        t.case(
            "語彙を読むプラグインの contracts を、プラグインの順、書いた順に",
            || {
                let manifests = [
                    manifest("go", GO),
                    manifest(
                        "http",
                        "vocabulary = [\"v.hozo\"]\ncontracts = [\"http.b\", \"http.a\"]\n",
                    ),
                ];
                let got = contracts(&loaded(&["http"], &["go"]), &manifests);
                assert_eq!(got, ["go.c", "http.b", "http.a"]);
            },
        );
        t.case(
            "入っているだけのプラグインの contracts は、入らない",
            || {
                let manifests = [manifest("go", GO)];
                assert_eq!(
                    contracts(&loaded(&[], &[]), &manifests),
                    Vec::<String>::new()
                );
            },
        );
    }

    fn config_req37(&self, t: &mut Suite) {
        t.case(
            "error の CFG_REQ3 一つ。ファイルは、呼ぶ側が探したパスで、位置は、ない",
            || {
                let got = hozo_config::ops().absent(&"hozo.toml".to_string());
                let got = got.unwrap_or_else(|err| panic!("want no error, got {err}"));
                assert_eq!(got.severity, Severity::Error);
                assert_eq!(got.code, "CFG_REQ3");
                assert_eq!(got.file.as_deref(), Some("hozo.toml"));
                assert_eq!(got.range, None);
                assert!(got.message.contains("hozo.toml"), "{}", got.message);
            },
        );
    }

    fn config_req35(&self, t: &mut Suite) {
        const A: &str = "a.hozo";
        const B: &str = "b.hozo";
        let outputs =
            |loaded: &Loaded, manifests: &[SourceFile], scoped: &[Scoped], all: &[Declared]| {
                let ops = hozo_config::ops();
                let got = ops.outputs(loaded, &manifests.to_vec(), &scoped.to_vec(), &all.to_vec());
                got.unwrap_or_else(|err| panic!("want no error, got {err}"))
            };
        let settled = |scoped: &[Scoped], all: &[Declared]| {
            let each = scoped.iter();
            let loaded = with_units(each.map(|each| each.target.unit.clone()).collect());
            outputs(&loaded, &[standard()], scoped, all).namespaces.0
        };
        let indexes = |configs: &[NamespaceConfig]| -> Vec<i64> {
            configs.iter().map(|config| config.index).collect()
        };
        t.case(
            "出力は、ベースの決まった単位と、その単位が出力する名前空間の組。名前空間ごとに、単位の順",
            || {
                let all = [declared("b.c", B, &[]), declared("a", A, &[]), declared("b", A, &[])];
                let units = [
                    housing(1, "b", "go", &[A, B]),
                    housing(2, "a", "go", &[A]),
                    housing(3, "b", "go", &[B]),
                    scoped(scoping(4, "a", &[]), &[A]),
                    housing(5, "a", "go", &[B]),
                ];
                let got = settled(&units, &all);
                let names: Vec<&str> = got.keys().map(String::as_str).collect();
                assert_eq!(names, ["a", "b", "b.c"]);
                assert_eq!(indexes(&got["a"]), [2]);
                assert_eq!(indexes(&got["b"]), [1]);
                assert_eq!(indexes(&got["b.c"]), [1, 3]);
            },
        );
        t.case(
            "設定は、単位の番号、ベースの language、ベース、書いたとおりの out と transpilers",
            || {
                let unit = Unit {
                    namespace: "a".to_string(),
                    out: "./gen//a/".to_string(),
                    ..unit(7, &["go-x", "ts"])
                };
                let mut output = scoped(unit, &[A]);
                output.target.base = Some("ts".to_string());
                let got = settled(&[output], &[declared("a", A, &[])]);
                let config = &got["a"][0];
                assert_eq!(config.index, 7);
                assert_eq!(config.language, "ts");
                assert_eq!(config.base, "ts");
                assert_eq!(config.out, "./gen//a/");
                assert_eq!(config.transpilers, strings(&["go-x", "ts"]));
            },
        );
        t.case(
            "dir は、畳んだ out に、単位の namespace の先を、/ でつないだもの。単位の namespace なら、out",
            || {
                let dirs = |out: &str| -> Vec<String> {
                    let unit = Unit {
                        namespace: "a.b".to_string(),
                        out: out.to_string(),
                        ..unit(1, &["go"])
                    };
                    let mut output = scoped(unit, &[A]);
                    output.target.base = Some("go".to_string());
                    let all = [declared("a.b", A, &[]), declared("a.b.c.d", A, &[]), declared("a.bc", A, &[])];
                    let got = settled(&[output], &all);
                    assert_eq!(got.len(), 2, "{got:?}");
                    vec![got["a.b"][0].dir.clone(), got["a.b.c.d"][0].dir.clone()]
                };
                assert_eq!(dirs("./gen//x/../a/"), strings(&["gen/a", "gen/a/c/d"]));
            },
        );
        t.case(
            "options は、単位のトランスパイラごとに、[options] の値に、単位の値を、鍵ごとに上書きしたもの。どちらにもない名前の鍵は、ない",
            || {
                let unit = Unit {
                    namespace: "a".to_string(),
                    options: valued(&[
                        ("go", json!({"b": {"y": 2}, "c": 3})),
                        ("go-x", json!({"only": true})),
                    ]),
                    ..unit(1, &["go", "go-x", "go-y"])
                };
                let mut output = scoped(unit.clone(), &[A]);
                output.target.base = Some("go".to_string());
                let loaded = Loaded {
                    options: valued(&[
                        ("go", json!({"a": 1, "b": {"x": 1}})),
                        ("ts", json!({"other": 1})),
                    ]),
                    ..with_units(vec![unit])
                };
                let got = outputs(&loaded, &[standard()], &[output], &[declared("a", A, &[])]);
                assert_eq!(
                    got.namespaces.0["a"][0].options,
                    valued(&[
                        ("go", json!({"a": 1, "b": {"y": 2}, "c": 3})),
                        ("go-x", json!({"only": true})),
                    ])
                );
            },
        );
        t.case(
            "seams は、単位のトランスパイラの seams の FQN から、その名前。languageOptions は、language_options を書いたトランスパイラだけ",
            || {
                let plugin = manifest(
                    "std",
                    "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n[transpiler.language_options]\nfills = [\"x\"]\n[[transpiler]]\nname = \"go-x\"\nlanguage = \"go\"\nrequires = [\"go\"]\nseams = [\"a.s\", \"a.t\"]\n[[transpiler]]\nname = \"go-z\"\nlanguage = \"go\"\nrequires = [\"go\"]\nseams = [\"a.u\"]\n",
                );
                let unit = Unit {
                    namespace: "a".to_string(),
                    ..unit(1, &["go", "go-x"])
                };
                let mut output = scoped(unit.clone(), &[A]);
                output.target.base = Some("go".to_string());
                let loaded = with_units(vec![unit]);
                let got = outputs(&loaded, &[plugin], &[output], &[declared("a", A, &[])]);
                let config = &got.namespaces.0["a"][0];
                let seams: Vec<(&str, &str)> = config.seams.0.iter().map(|(fqn, name)| (fqn.as_str(), name.as_str())).collect();
                assert_eq!(seams, [("a.s", "go-x"), ("a.t", "go-x")]);
                assert_eq!(config.language_options, valued(&[("go", json!({"fills": ["x"]}))]));
            },
        );
        t.case(
            "起動できるプラグインは、語彙を読むプラグインのうち、wasm のあるもの。並びは、同じ。coverage は、[coverage] の enabled",
            || {
                let manifests = [
                    bare_manifest("plugins/http", "name = \"http\"\nwasm = \"./bin/../http.wasm\"\nvocabulary = [\"spec/http.hozo\"]\n[read]\nnamespaces = [\"http\", \"web\"]\n"),
                    bare_manifest("plugins/valid", "name = \"valid\"\nvocabulary = [\"spec/valid.hozo\"]\n"),
                    manifest("idle", "[[transpiler]]\nname = \"ts\"\nlanguage = \"ts\"\n"),
                    manifest("go", "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n[[transpiler]]\nname = \"go-x\"\nlanguage = \"go\"\nrequires = [\"go\"]\n[coverage]\nenabled = true\n"),
                ];
                let loaded = loaded(&["valid", "http"], &["go"]);
                let chosen = vocabulary(&loaded, &manifests);
                assert_eq!(chosen.diagnostics, vec![]);
                let got = outputs(&loaded, &manifests, &[], &[]).plugins;
                let launch = |name: &str, wasm: &str, namespaces: &[&str], transpilers: &[&str]| Launchable {
                    name: name.to_string(),
                    manifest: format!("plugins/{name}/hozo-plugin.toml"),
                    wasm: wasm.to_string(),
                    namespaces: strings(namespaces),
                    transpilers: strings(transpilers),
                    coverage: name == "go",
                };
                assert_eq!(
                    got,
                    vec![
                        launch("go", "plugins/go/plugin.wasm", &[], &["go", "go-x"]),
                        launch("http", "plugins/http/http.wasm", &["http", "web"], &[]),
                    ]
                );
            },
        );
    }

    fn config_req32(&self, t: &mut Suite) {
        const A: &str = "a.hozo";
        const B: &str = "b.hozo";
        t.case(
            "使う宣言の名前空間を、同じベースで出力する単位がなければ、診断 CFG_REQ15。メッセージは、単位、使う宣言、名前空間、ベースを含む",
            || {
                let all = [declared("a", A, &["b.M"]), declared("b", B, &[])];
                let got = housed(&[housing(3, "a", "go", &[A, B])], &all, &[]);
                assert_eq!(got.len(), 1, "{got:?}");
                for part in ["3 番目", "\"a\"", "b.M", "\"b\"", "go"] {
                    assert!(got[0].contains(part), "{part}: {got:?}");
                }
            },
        );
        t.case(
            "同じベースの単位が、その名前空間か、最も近い祖先を出力していれば、診断にしない。ベースが違えば、診断",
            || {
                let all = [declared("a", A, &["b.c.M"]), declared("b.c", B, &[])];
                let user = housing(1, "a", "go", &[A, B]);
                let same = [user.clone(), housing(2, "b", "go", &[A, B])];
                assert_eq!(housed(&same, &all, &[]), Vec::<String>::new());
                let exact = [user.clone(), housing(2, "b.c", "go", &[A, B])];
                assert_eq!(housed(&exact, &all, &[]), Vec::<String>::new());
                let other = [user.clone(), housing(2, "b", "rust", &[A, B])];
                assert_eq!(housed(&other, &all, &[]).len(), 1);
            },
        );
        t.case(
            "より近い祖先を namespace に書いた単位があれば、遠い祖先の単位は、その名前空間を出力しない。近い単位のベースが、決まらなくても",
            || {
                let all = [declared("a", A, &["b.c.M"]), declared("b.c", B, &[])];
                let user = housing(1, "a", "go", &[A, B]);
                let far = housing(2, "b", "go", &[A, B]);
                let near = [user.clone(), far.clone(), housing(3, "b.c", "rust", &[A, B])];
                assert_eq!(housed(&near, &all, &[]).len(), 1);
                let unsettled = [user, far, scoped(scoping(3, "b.c", &[]), &[A, B])];
                assert_eq!(housed(&unsettled, &all, &[]).len(), 1);
            },
        );
        t.case(
            "対象のファイルに、宣言のない名前空間は、出力しない: 置き場にならず、その宣言の使う宣言も、確かめない",
            || {
                let all = [declared("a", A, &["b.M"]), declared("b", B, &["c.N"])];
                let units = [housing(1, "a", "go", &[A]), housing(2, "b", "go", &[A])];
                let got = housed(&units, &all, &[]);
                assert_eq!(got.len(), 1, "{got:?}");
                assert!(got[0].contains("1 番目"), "{got:?}");
            },
        );
        t.case(
            "ベースが、ちょうど一つに決まらない単位は、確かめず、置き場にもならない",
            || {
                let all = [declared("a", A, &["b.M"]), declared("b", B, &["a.N"])];
                let unsettled = scoped(scoping(2, "b", &[]), &[A, B]);
                let got = housed(&[housing(1, "a", "go", &[A, B]), unsettled], &all, &[]);
                assert_eq!(got.len(), 1, "{got:?}");
                assert!(got[0].contains("1 番目"), "{got:?}");
            },
        );
        t.case(
            "op は、単位の対象のファイルにあるものだけを数える。ほかの宣言は、ファイルによらない",
            || {
                let op = as_op(declared("a", B, &["b.M"]));
                let all = [declared("a", A, &[]), op.clone(), declared("b", B, &[])];
                assert_eq!(
                    housed(&[housing(1, "a", "go", &[A])], &all, &[]),
                    Vec::<String>::new()
                );
                assert_eq!(
                    housed(&[housing(1, "a", "go", &[A, B])], &all, &[]).len(),
                    1
                );
                let model = Declared { op: false, ..op };
                let all = [declared("a", A, &[]), model, declared("b", B, &[])];
                assert_eq!(housed(&[housing(1, "a", "go", &[A])], &all, &[]).len(), 1);
            },
        );
        t.case(
            "診断は、単位と、足りない名前空間の組ごとに、一つ。並びは、単位の順、使う宣言の順",
            || {
                let all = [
                    declared("a", A, &["c.N", "b.M", "c.O"]),
                    declared("a.sub", A, &["b.P"]),
                    declared("z", A, &["b.M"]),
                ];
                let units = [housing(1, "z", "go", &[A]), housing(2, "a", "go", &[A])];
                let got = housed(&units, &all, &[]);
                assert_eq!(got.len(), 3, "{got:?}");
                assert!(
                    got[0].contains("1 番目") && got[0].contains("b.M"),
                    "{got:?}"
                );
                assert!(
                    got[1].contains("2 番目") && got[1].contains("c.N"),
                    "{got:?}"
                );
                assert!(
                    got[2].contains("2 番目") && got[2].contains("b.M"),
                    "{got:?}"
                );
            },
        );
        t.case(
            "グローバルの名前空間は、どの単位も、出力しない: グローバルの名前空間の宣言を使えば、診断",
            || {
                let all = [declared("a", A, &["Top"]), declared("", A, &["a.M"])];
                let got = housed(&[housing(1, "a", "go", &[A])], &all, &[]);
                assert_eq!(got.len(), 1, "{got:?}");
                assert!(got[0].contains("Top") && got[0].contains("グローバル"), "{got:?}");
            },
        );
        t.case(
            "読む側の宣言の置き場は、語彙の持ち主の置き場でもよい。別のプロジェクトの置き場は、数えない",
            || {
                let all = [declared("a", A, &["http.Status"])];
                let units = [housing(1, "a", "go", &[A])];
                let owner = abroad(None, None, &[("http", "go")]);
                assert_eq!(housed(&units, &all, &[owner]), Vec::<String>::new());
                let wrong = abroad(None, None, &[("http", "rust"), ("web", "go")]);
                assert_eq!(housed(&units, &all, &[wrong]).len(), 1);
                let project = abroad(Some(0), Some("../other"), &[("http", "go")]);
                assert_eq!(housed(&units, &all, &[project]).len(), 1);
            },
        );
        t.case(
            "別のプロジェクトの宣言の置き場は、そのプロジェクトの置き場だけ。メッセージは、そのディレクトリを含む",
            || {
                let all = [
                    from_project(declared("a", A, &["b.M"]), 1),
                    declared("b", B, &[]),
                ];
                let units = [housing(1, "a", "go", &[A, B]), housing(2, "b", "go", &[A, B])];
                let zero = abroad(Some(0), Some("../zero"), &[("b", "go")]);
                let one = |homes: &[(&str, &str)]| abroad(Some(1), Some("../one"), homes);
                assert_eq!(housed(&units, &all, &[zero.clone(), one(&[("b", "go")])]), Vec::<String>::new());
                let got = housed(&units, &all, &[zero, one(&[("b", "rust")]), abroad(None, None, &[("b", "go")])]);
                assert_eq!(got.len(), 1, "{got:?}");
                assert!(got[0].contains("../one") && got[0].contains("b.M"), "{got:?}");
            },
        );
        t.case(
            "op units は、使える単位ごとに、ちょうど一つに決まったベースを返す。決まらない単位には、ない",
            || {
                let all = vec![
                    unit(1, &["go", "go-x"]),
                    unit(2, &["go", "go-b"]),
                    unit(3, &["go-x"]),
                    unit(4, &["ts"]),
                    unit(5, &["go", "nowhere"]),
                ];
                let got = units(&with_units(all.clone()), &[standard()]);
                assert_eq!(usable(&got), all);
                let bases: Vec<Option<&str>> = got.targets.iter().map(|each| each.base.as_deref()).collect();
                assert_eq!(bases, vec![Some("go"), None, None, Some("ts"), None]);
            },
        );
        t.case(
            "op homes は、ベースの決まった単位が出力する名前空間と、そのベース。単位の順で、同じ組は、一度だけ",
            || {
                let all = [declared("b.z", A, &[]), declared("a", A, &[]), declared("b.c", B, &[]), declared("b.d.e", B, &[]), declared("a", B, &[]), declared("", A, &[])];
                let units = vec![
                    housing(1, "b", "go", &[A, B]),
                    housing(1, "b.d", "go", &[A, B]),
                    housing(2, "a", "go", &[A]),
                    housing(3, "a", "go", &[B]),
                    housing(4, "a", "rust", &[B]),
                    scoped(scoping(5, "b", &[]), &[A, B]),
                ];
                let got = hozo_config::ops().homes(&units, &all.to_vec());
                let got = got.unwrap_or_else(|err| panic!("want no error, got {err}"));
                let pairs: Vec<(&str, &str)> = got.iter().map(|home| (home.namespace.as_str(), home.base.as_str())).collect();
                assert_eq!(pairs, vec![("b.z", "go"), ("b.c", "go"), ("b.d.e", "go"), ("a", "go"), ("a", "rust")]);
            },
        );
        t.case(
            "別のプロジェクトの宣言の診断は、単位と、プロジェクトと、名前空間の組ごとに、一つ。op の数え方は、読む側の宣言と同じ",
            || {
                let mut user = declared("a", A, &["b.M", "b.N", "b.M", "c.O"]);
                for (used, project) in user.uses.iter_mut().zip([0, 0, 1, 0]) {
                    used.project = Some(project);
                }
                let places = [abroad(Some(0), Some("../zero"), &[]), abroad(Some(1), Some("../one"), &[])];
                let units = [housing(1, "a", "go", &[A])];
                let got = housed(&units, &[user.clone()], &places);
                assert_eq!(got.len(), 3, "{got:?}");
                assert!(got[0].contains("../zero") && got[0].contains("b.M"), "{got:?}");
                assert!(got[1].contains("../one") && got[1].contains("b.M"), "{got:?}");
                assert!(got[2].contains("../zero") && got[2].contains("c.O"), "{got:?}");
                let elsewhere = Declared { file: B.to_string(), ..as_op(user) };
                let all = [declared("a", A, &[]), elsewhere];
                assert_eq!(housed(&units, &all, &places), Vec::<String>::new());
            },
        );
        t.case(
            "プロジェクトの Abroad がなければ、そのプロジェクトの宣言は、確かめない。語彙の持ち主の Abroad の dir は、メッセージに使わない",
            || {
                let units = [housing(1, "a", "go", &[A])];
                let foreign = from_project(declared("a", A, &["b.M"]), 2);
                let other = abroad(Some(0), Some("../zero"), &[]);
                assert_eq!(housed(&units, &[foreign], &[other]), Vec::<String>::new());
                let owner = abroad(None, Some("plugins/http"), &[]);
                let got = housed(&units, &[declared("a", A, &["b.M"])], &[owner]);
                assert_eq!(got.len(), 1, "{got:?}");
                assert!(!got[0].contains("plugins/http"), "{got:?}");
            },
        );
        t.case(
            "同じ名前空間でも、読む側の宣言と、別のプロジェクトの宣言は、別々に確かめる",
            || {
                let mut user = declared("a", A, &["b.M", "b.N"]);
                user.uses[1].project = Some(0);
                let got = housed(
                    &[housing(1, "a", "go", &[A])],
                    &[user],
                    &[abroad(Some(0), Some("../zero"), &[])],
                );
                assert_eq!(got.len(), 2, "{got:?}");
                assert!(
                    !got[0].contains("../zero") && got[1].contains("../zero"),
                    "{got:?}"
                );
            },
        );
    }
}

#[test]
fn requirements() {
    run_requirements(&Config);
}
