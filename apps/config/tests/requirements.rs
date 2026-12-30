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
use hozo_ir::generated::{NamespaceConfig, TranspilerOptions};
use hozo_lint::generated::Level;
use hozo_runtime::testing::Suite;
use serde_json::json;

mod cases;
mod drives;
mod loading;
use loading::*;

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
/// 提供し、語彙 `spec/go.hozo` を配るプラグイン go、トランスパイラ `go-http-server`（`requires` は `go`、`go-valid`、`http`）を提供する
/// プラグイン go-http-server、トランスパイラ `go-valid`（`requires` は `go`、`valid`）を提供するプラグイン go-valid。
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
            "go-http-server",
            "[[transpiler]]\nname = \"go-http-server\"\nlanguage = \"go\"\nrequires = [\"go\", \"go-valid\", \"http\"]\n",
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
