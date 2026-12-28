//! 設定のツールの、葉と分類の、単体テスト（`spec/config.hozo`）。
//!
//! 生成した口（`hozo_config::generated::testkit`）の、葉ごとのケース（`LeafCases`）と、分類の例（`NamedExamples`）を実装する。
//! 期待する値は、葉と型の説明から、手で書く。口の例のほかの入力は、葉ごとのテストに置く。
//!
//! - メッセージの文面は、実装が決めるので、空でないことと、葉の説明が「含む」と言うものを含むことだけを確かめる。

use hozo_common::generated::SourceFile;
use hozo_config::generated::testkit::*;
use hozo_config::generated::{
    classify_aim, classify_based, classify_filled, classify_languages, classify_paths,
    classify_placed, classify_shape, Aim, Based, Blocked, Declared, Filled, Home, Homeless,
    Imported, Languages, Launchable, Leaves, Loaded, Manifest, Opened, Other, Overlap, Paths,
    Placed, Reach, Resolved, Ring, Scoped, Shape, Target, Transpiler, Unit, Used, VocabularyFile,
};
use hozo_config::Config;
use hozo_ir::generated::{NamespaceConfig, NamespaceConfigs, Options, Seams, TranspilerOptions};
use hozo_lint::generated::{Level, Limits, Setting};
use hozo_runtime::testing::Suite;
use hozo_runtime::Error;
use serde_json::json;

type Got<T> = Result<T, Error>;
type Then<T> = Option<Box<dyn Fn(&Got<T>)>>;

fn then<T>(check: impl Fn(&Got<T>) + 'static) -> Then<T> {
    Some(Box::new(check))
}

/// 葉が返した値。誤りなら、落とす。
fn value<T>(got: &Got<T>) -> &T {
    match got {
        Ok(value) => value,
        Err(err) => panic!("want a value, got {err}"),
    }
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

fn source(path: &str, content: &str) -> SourceFile {
    SourceFile {
        path: path.to_string(),
        content: content.to_string(),
    }
}

/// トランスパイラ: 名前と、`requires`。`language` は `go`、`seams`、`interprets`、`unsupported` は、空。
fn transpiler(name: &str, requires: &[&str]) -> Transpiler {
    Transpiler {
        name: name.to_string(),
        requires: strings(requires),
        language: "go".to_string(),
        seams: vec![],
        interprets: vec![],
        unsupported: vec![],
        language_options: None,
    }
}

/// トランスパイラ: `seams`、`interprets`、`unsupported` が、引数のもの。
fn declaring(name: &str, seams: &[&str], interprets: &[&str], unsupported: &[&str]) -> Transpiler {
    Transpiler {
        seams: strings(seams),
        interprets: strings(interprets),
        unsupported: strings(unsupported),
        ..transpiler(name, &[])
    }
}

/// 単位 `unit` と、その対象のファイル `files`。対応しないデコレータは、ない。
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

/// 7 番目の単位: `in` が `globs`、`namespace` が `namespace`。
fn scoping(namespace: &str, globs: &[&str]) -> Unit {
    Unit {
        namespace: namespace.to_string(),
        scope: strings(globs),
        ..unit(7, &["go"])
    }
}

/// トランスパイラ: `language` が `language`。
fn speaking(name: &str, language: &str) -> Transpiler {
    Transpiler {
        language: language.to_string(),
        ..transpiler(name, &[])
    }
}

/// トランスパイラ: `requires` は `go`、`seams` が `seams`。
fn seaming(name: &str, seams: &[&str]) -> Transpiler {
    Transpiler {
        seams: strings(seams),
        ..transpiler(name, &["go"])
    }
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

/// 単位: 7 番目で、`out` が `out`。
fn placed(out: &str) -> Unit {
    Unit {
        out: out.to_string(),
        ..unit(7, &["go"])
    }
}

/// 単位: 7 番目で、`[emit.options.<名前>]` が `options`。
fn optioned(transpilers: &[&str], options: &[&str]) -> Unit {
    Unit {
        options: tables(options),
        ..unit(7, transpilers)
    }
}

/// 単位を照らした材料: `certain` のほかは、空。
fn material(unit: Unit, certain: Vec<Transpiler>) -> Resolved {
    Resolved {
        unit,
        unprovided: vec![],
        contested: vec![],
        certain,
        unlisted: vec![],
        ambiguous: vec![],
        uninstalled: vec![],
        bases: vec![],
    }
}

/// メッセージが、空でなく、`parts` のどれも含むことを確かめる。
fn containing(parts: &'static [&'static str]) -> Then<String> {
    then(move |got: &Got<String>| {
        let message = value(got);
        assert!(!message.is_empty(), "the message is empty");
        for part in parts {
            assert!(message.contains(part), "no {part:?} in {message:?}");
        }
    })
}

/// 入っているプラグイン `plugins/<name>`: 配る語彙のファイルと、提供するトランスパイラ。
fn plugin(name: &str, vocabulary: &[&str], transpilers: Vec<Transpiler>) -> Manifest {
    Manifest {
        plugin: name.to_string(),
        name: name.to_string(),
        protocol: None,
        dir: format!("plugins/{name}"),
        vocabulary: strings(vocabulary),
        transpilers,
        wasm: None,
        reads: vec![],
        contracts: vec![],
        coverage: false,
    }
}

/// `plugin` に、`written` が書く `wasm` を足したもの。
fn running(plugin: Manifest) -> Manifest {
    Manifest {
        wasm: Some("plugin.wasm".to_string()),
        ..plugin
    }
}

fn http() -> Manifest {
    plugin("http", &["spec/http.hozo"], vec![])
}

fn valid() -> Manifest {
    plugin("valid", &["spec/valid.hozo"], vec![])
}

fn go() -> Manifest {
    plugin("go", &[], vec![transpiler("go", &[])])
}

fn go_http() -> Manifest {
    plugin(
        "go-http",
        &[],
        vec![transpiler("go-http", &["go", "go-valid", "http"])],
    )
}

fn go_valid() -> Manifest {
    plugin(
        "go-valid",
        &[],
        vec![transpiler("go-valid", &["go", "valid"])],
    )
}

fn installed() -> Vec<Manifest> {
    vec![http(), valid(), go(), go_http(), go_valid()]
}

/// プラグインの名前。返った順。
fn names(plugins: &[Manifest]) -> Vec<&str> {
    plugins.iter().map(|p| p.plugin.as_str()).collect()
}

/// ファイルのパス。返った順。
fn paths(files: &[SourceFile]) -> Vec<&str> {
    files.iter().map(|f| f.path.as_str()).collect()
}

/// 語彙のファイル: 場所、パス、挙げたマニフェストのパス。
fn vocabulary_file(location: &str, path: &str, manifest: &str) -> VocabularyFile {
    VocabularyFile {
        location: location.to_string(),
        path: path.to_string(),
        manifest: manifest.to_string(),
    }
}

/// プラグイン `plugins/<plugin>` が配る、語彙のファイル `spec/<plugin>.hozo`。
fn supplied(plugin: &str) -> VocabularyFile {
    vocabulary_file(
        &format!("plugins/{plugin}/spec/{plugin}.hozo"),
        &format!("hozo:plugin/{plugin}/spec/{plugin}.hozo"),
        &format!("plugins/{plugin}/hozo-plugin.toml"),
    )
}

fn not_empty() -> Then<String> {
    then(|got: &Got<String>| assert!(!value(got).is_empty(), "the message is empty"))
}

struct Cases;

impl LoadCases for Cases {
    fn ok(&self) -> LoadCase {
        let content = "[hozo]\nsources = [\"spec/**/*.hozo\"]\nimports = [\"../shared/*.hozo\", \"types.hozo\"]\nprojects = [\"other\", \"../third\"]\nplugin_dirs = [\"plugins\", \"vendor\"]\nvocabularies = [\"http\"]\nmax_bindings = 8\nmax_nesting = 2\n[lint]\nunused-val = \"error\"\nnaming = \"off\"\n[options.go]\nmodule = \"m\"\n[[emit]]\nnamespace = \"a\"\ntranspilers = [\"go\", \"go-http\"]\nout = \"gen/a\"\nin = [\"spec/*.hozo\"]\n[emit.options.go-http]\nstrict = true\n[emit.options.go]\n";
        LoadCase {
            file: Some(source("conf/hozo.toml", content)),
            then: then(|got: &Got<Loaded>| {
                assert_eq!(
                    *value(got),
                    Loaded {
                        file: Some("conf/hozo.toml".to_string()),
                        sources: strings(&["spec/**/*.hozo"]),
                        imports: strings(&["../shared/*.hozo", "types.hozo"]),
                        projects: strings(&["other", "../third"]),
                        plugin_dirs: strings(&["plugins", "vendor"]),
                        vocabularies: strings(&["http"]),
                        units: vec![Unit {
                            index: 1,
                            namespace: "a".to_string(),
                            transpilers: strings(&["go", "go-http"]),
                            out: "gen/a".to_string(),
                            options: valued(&[
                                ("go", json!({})),
                                ("go-http", json!({"strict": true}))
                            ]),
                            scope: strings(&["spec/*.hozo"]),
                            rejected: vec![],
                        }],
                        options: valued(&[("go", json!({"module": "m"}))]),
                        limits: Limits {
                            max_bindings: 8,
                            max_nesting: 2,
                        },
                        settings: vec![
                            Setting {
                                key: "naming".to_string(),
                                level: Level::Off,
                            },
                            Setting {
                                key: "unused-val".to_string(),
                                level: Level::Error,
                            },
                        ],
                        diagnostics: vec![],
                    }
                );
            }),
        }
    }
}

impl NearestCases for Cases {
    fn ok(&self) -> NearestCase {
        NearestCase {
            dirs: strings(&["near", "far"]),
            manifests: vec![
                source("far/http/hozo-plugin.toml", "# far http"),
                source("near/http/hozo-plugin.toml", "# near http"),
                source("far/db/hozo-plugin.toml", "# far db"),
            ],
            then: then(|got: &Got<Vec<SourceFile>>| {
                assert_eq!(
                    paths(value(got)),
                    vec!["near/http/hozo-plugin.toml", "far/db/hozo-plugin.toml"]
                );
            }),
        }
    }
}

impl ManifestCases for Cases {
    fn ok(&self) -> ManifestCase {
        let content = "name = \"other\"\nwasm = \"bin/../plugin.wasm\"\nvocabulary = [\"spec/b.hozo\", \"spec/a.hozo\"]\n[[transpiler]]\nname = \"go-http\"\nlanguage = \"go\"\nrequires = [\"go\", \"http\"]\nseams = [\"http.get\", \"a.dec\"]\n[transpiler.language_options]\nfills = [\"a\", 1]\ndeep = { on = true }\n[[transpiler]]\nname = \"go-http-client\"\nlanguage = \"ts\"\nrequires = []\n[read]\nnamespaces = [\"http\", \"a\"]\n";
        ManifestCase {
            file: source("vendor/hozo/go-http/hozo-plugin.toml", content),
            then: then(|got: &Got<Option<Manifest>>| {
                assert_eq!(
                    *value(got),
                    Some(Manifest {
                        plugin: "go-http".to_string(),
                        name: "other".to_string(),
                        protocol: None,
                        dir: "vendor/hozo/go-http".to_string(),
                        vocabulary: strings(&["spec/b.hozo", "spec/a.hozo"]),
                        transpilers: vec![
                            Transpiler {
                                seams: strings(&["http.get", "a.dec"]),
                                language_options: Some(Options(
                                    [
                                        ("fills".to_string(), json!(["a", 1])),
                                        ("deep".to_string(), json!({"on": true})),
                                    ]
                                    .into(),
                                )),
                                ..transpiler("go-http", &["go", "http"])
                            },
                            speaking("go-http-client", "ts"),
                        ],
                        wasm: Some("bin/../plugin.wasm".to_string()),
                        reads: strings(&["http", "a"]),
                        contracts: vec![],
                        coverage: false,
                    })
                );
            }),
        }
    }
}

impl UnreadableMessageCases for Cases {
    fn ok(&self) -> UnreadableMessageCase {
        UnreadableMessageCase {
            file: source("plugins/broken/hozo-plugin.toml", "vocabulary = [\n"),
            then: not_empty(),
        }
    }
}

impl CommandedMessageCases for Cases {
    fn ok(&self) -> CommandedMessageCase {
        CommandedMessageCase {
            file: source("plugins/old/hozo-plugin.toml", "command = [\"old\"]\n"),
            then: then(|got: &Got<String>| {
                assert!(value(got).contains("plugins/old/hozo-plugin.toml"));
            }),
        }
    }
}

impl OutdatedMessageCases for Cases {
    fn ok(&self) -> OutdatedMessageCase {
        OutdatedMessageCase {
            file: source("plugins/old/hozo-plugin.toml", ""),
            then: then(|got: &Got<String>| {
                assert!(value(got).contains("plugins/old/hozo-plugin.toml"));
            }),
        }
    }
}

impl MisnamedMessageCases for Cases {
    fn ok(&self) -> MisnamedMessageCase {
        let mut misnamed = plugin("web", &[], vec![]);
        misnamed.name = "http".to_string();
        MisnamedMessageCase {
            plugin: misnamed,
            then: then(|got: &Got<String>| {
                assert!(value(got).contains("`http`") && value(got).contains("`web`"));
            }),
        }
    }
}

/// `protocol` が `protocol` のプラグイン `name`。
fn versioned(name: &str, protocol: Option<&str>) -> Manifest {
    let mut spoken = plugin(name, &[], vec![]);
    spoken.protocol = protocol.map(str::to_string);
    spoken
}

impl MismatchedCases for Cases {
    fn ok(&self) -> MismatchedCase {
        MismatchedCase {
            plugins: vec![
                versioned("old", Some("0.6")),
                versioned("same", Some("0.7")),
                versioned("none", None),
            ],
            version: "0.7".to_string(),
            then: then(|got: &Got<Vec<Manifest>>| {
                assert_eq!(names(value(got)), vec!["old", "none"]);
            }),
        }
    }
}

impl MismatchedMessageCases for Cases {
    fn ok(&self) -> MismatchedMessageCase {
        MismatchedMessageCase {
            plugin: versioned("old", Some("0.6")),
            version: "0.7".to_string(),
            then: then(|got: &Got<String>| {
                assert!(value(got).contains("`0.6`") && value(got).contains("`0.7`"));
            }),
        }
    }
}

/// 読めないマニフェストのメッセージは、当たった決まりを、表と鍵と、決め手の語で言う。
#[test]
fn unreadable_message_names_the_reason() {
    let wasm = "name = \"p\"\nwasm = \"p.wasm\"\n";
    let transpiler =
        |rest: &str| format!("{wasm}[[transpiler]]\nname = \"t\"\nlanguage = \"go\"\n{rest}");
    let bare = |rest: &str| format!("{wasm}[[transpiler]]\n{rest}");
    let cases: Vec<(String, Vec<&str>)> = vec![
        ("vocabulary = [\n".into(), vec!["TOML"]),
        (
            "name = \"p\"\nnmae = \"x\"\n".into(),
            vec!["ルートに", "知らない鍵 `nmae`"],
        ),
        (
            "name = 1\n".into(),
            vec!["ルートの鍵 `name`", "文字列でない"],
        ),
        (
            "name = \"p\"\nvocabulary = \"x\"\n".into(),
            vec!["ルートの鍵 `vocabulary`", "文字列の配列でない"],
        ),
        (
            "name = \"p\"\ntranspiler = [1]\n".into(),
            vec!["ルートの鍵 `transpiler`", "テーブルの配列でない"],
        ),
        (
            "name = \"p\"\nread = 1\n".into(),
            vec!["ルートの鍵 `read`", "テーブルでない"],
        ),
        (
            "vocabulary = []\n".into(),
            vec!["ルートの鍵 `name`", "ないか、空"],
        ),
        (
            "name = \"\"\n".into(),
            vec!["ルートの鍵 `name`", "ないか、空"],
        ),
        (
            "name = \"p\"\n[[transpiler]]\nname = \"t\"\nlanguage = \"go\"\n".into(),
            vec!["`wasm` がない"],
        ),
        (
            "name = \"p\"\n[read]\nnamespaces = [\"a\"]\n".into(),
            vec!["`wasm` がない"],
        ),
        (
            "name = \"p\"\n[import]\nformats = [\"x\"]\n".into(),
            vec!["`wasm` がない"],
        ),
        (
            "name = \"p\"\nwasm = \"../p.wasm\"\n".into(),
            vec!["`wasm` が、空か", "相対パスでない"],
        ),
        (
            "name = \"p\"\nwasm = \"/p.wasm\"\n".into(),
            vec!["`wasm` が、空か", "相対パスでない"],
        ),
        (
            "name = \"p\"\nwasm = \"\"\n".into(),
            vec!["`wasm` が、空か", "相対パスでない"],
        ),
        (
            bare("name = \"t\"\nlang = \"go\"\n"),
            vec!["`[[transpiler]]` の表に", "知らない鍵 `lang`"],
        ),
        (
            bare("name = 5\n"),
            vec!["`[[transpiler]]` の表の鍵 `name`", "文字列でない"],
        ),
        (
            bare("language = \"go\"\n"),
            vec!["`[[transpiler]]` の表の鍵 `name`", "ないか、空"],
        ),
        (
            bare("name = \"t\"\n"),
            vec!["`[[transpiler]]` の表の鍵 `language`", "ないか、空"],
        ),
        (
            transpiler("requires = [\"t\"]\n"),
            vec!["`requires`", "自分の名前 `t`"],
        ),
        (
            transpiler("requires = [\"a\", \"a\"]\n"),
            vec!["`requires`", "繰り返し"],
        ),
        (
            transpiler("seams = [\"a.x\", \"a.x\"]\n"),
            vec!["`seams`", "繰り返し"],
        ),
        (
            transpiler("interprets = [\"\"]\n"),
            vec!["`interprets`", "空の文字列"],
        ),
        (
            transpiler("seams = [\"a.x\"]\ninterprets = [\"a.x\"]\n"),
            vec!["両方に", "`a.x`"],
        ),
        (
            transpiler("[[transpiler]]\nname = \"t\"\nlanguage = \"go\"\n"),
            vec!["同じ名前 `t`", "二つ以上"],
        ),
        (
            format!("{wasm}[read]\nnamespaces = []\n"),
            vec!["`[read]` の表の鍵 `namespaces`", "ないか、空"],
        ),
        (
            format!("{wasm}[read]\nnamespaces = [\"a\", \"a\"]\n"),
            vec!["`[read]` の表の鍵 `namespaces`", "繰り返し"],
        ),
        (
            format!("{wasm}[read]\nnamespaces = \"a\"\n"),
            vec!["`[read]` の表の鍵 `namespaces`", "文字列の配列でない"],
        ),
        (
            format!("{wasm}[read]\nnamespace = [\"a\"]\n"),
            vec!["`[read]` の表に", "知らない鍵 `namespace`"],
        ),
        (
            format!("{wasm}[import]\nformat = [\"x\"]\n"),
            vec!["`[import]` の表に", "知らない鍵 `format`"],
        ),
        (
            format!("{wasm}[coverage]\nenable = true\n"),
            vec!["`[coverage]` の表に", "知らない鍵 `enable`"],
        ),
        (
            format!("{wasm}[coverage]\nenabled = \"x\"\n"),
            vec!["`[coverage]` の表の鍵 `enabled`", "真偽値でない"],
        ),
    ];
    for (content, words) in cases {
        let file = source("plugins/p/hozo-plugin.toml", &content);
        assert_eq!(Config.manifest(&file).expect("manifest"), None, "{content}");
        let got = Config.unreadable_message(&file);
        let text = value(&got);
        assert!(
            text.contains("plugins/p/hozo-plugin.toml"),
            "{content}: {text}"
        );
        for word in words {
            assert!(text.contains(word), "{content}: want {word} in: {text}");
        }
    }
}

/// 語彙のファイルの、マニフェストからの相対パスは、場所でも、出すパスでも、綴りを畳む。
#[test]
fn files_of_folds_the_relative_path() {
    let plugin = Manifest {
        plugin: "design".to_string(),
        name: "design".to_string(),
        protocol: None,
        dir: "vendor/design".to_string(),
        vocabulary: strings(&["sub/../spec/a.hozo", "./spec//b.hozo"]),
        transpilers: vec![],
        wasm: None,
        reads: vec![],
        contracts: vec![],
        coverage: false,
    };
    let got = Config.files_of(&plugin);
    assert_eq!(
        *value(&got),
        vec![
            vocabulary_file(
                "vendor/design/spec/a.hozo",
                "hozo:plugin/design/spec/a.hozo",
                "vendor/design/hozo-plugin.toml"
            ),
            vocabulary_file(
                "vendor/design/spec/b.hozo",
                "hozo:plugin/design/spec/b.hozo",
                "vendor/design/hozo-plugin.toml"
            ),
        ]
    );
}

#[test]
fn mismatched_message_without_protocol() {
    let got = Config.mismatched_message(&versioned("bare", None), &"0.7".to_string());
    assert!(value(&got).contains("`bare`") && value(&got).contains("`0.7`"));
}

impl ManifestPathCases for Cases {
    fn ok(&self) -> ManifestPathCase {
        ManifestPathCase {
            plugin: plugin("web", &[], vec![]),
            then: then(|got: &Got<String>| {
                assert_eq!(value(got), "plugins/web/hozo-plugin.toml");
            }),
        }
    }
}

impl StrayingMessageCases for Cases {
    fn ok(&self) -> StrayingMessageCase {
        StrayingMessageCase {
            plugin: plugin("web", &["spec/web.hozo", "../outside.hozo"], vec![]),
            then: not_empty(),
        }
    }
}

impl UsedCases for Cases {
    fn ok(&self) -> UsedCase {
        UsedCase {
            transpilers: strings(&["go-http", "nope", "go"]),
            plugins: installed(),
            then: then(|got: &Got<Vec<Manifest>>| {
                assert_eq!(names(value(got)), vec!["go", "go-http"]);
            }),
        }
    }
}

impl RequiredCases for Cases {
    fn ok(&self) -> RequiredCase {
        RequiredCase {
            transpilers: strings(&["go-http"]),
            plugins: installed(),
            then: then(|got: &Got<Vec<Manifest>>| {
                assert_eq!(names(value(got)), vec!["http", "go", "go-valid"]);
            }),
        }
    }
}

impl PluginCases for Cases {
    fn ok(&self) -> PluginCase {
        PluginCase {
            name: "valid".to_string(),
            plugins: installed(),
            then: then(|got: &Got<Option<Manifest>>| assert_eq!(*value(got), Some(valid()))),
        }
    }
}

impl NamedMessageCases for Cases {
    fn ok(&self) -> NamedMessageCase {
        NamedMessageCase {
            name: "nope".to_string(),
            then: not_empty(),
        }
    }
}

impl RepeatedMessageCases for Cases {
    fn ok(&self) -> RepeatedMessageCase {
        RepeatedMessageCase {
            name: "http".to_string(),
            then: not_empty(),
        }
    }
}

impl RepeatedCases for Cases {
    fn ok(&self) -> RepeatedCase {
        RepeatedCase {
            names: strings(&["http", "design", "valid", "design", "http"]),
            then: then(|got: &Got<Vec<String>>| {
                assert_eq!(*value(got), strings(&["design", "http"]));
            }),
        }
    }
}

impl DistinctCases for Cases {
    fn ok(&self) -> DistinctCase {
        DistinctCase {
            names: strings(&["http", "design", "http", "valid", "design", "http"]),
            then: then(|got: &Got<Vec<String>>| {
                assert_eq!(*value(got), strings(&["http", "design", "valid"]));
            }),
        }
    }
}

impl UnreadCases for Cases {
    fn ok(&self) -> UnreadCase {
        UnreadCase {
            chosen: vec![supplied("db"), supplied("http"), supplied("valid")],
            files: vec![source(
                "hozo:plugin/http/spec/http.hozo",
                "namespace http {}\n",
            )],
            then: then(|got: &Got<Vec<VocabularyFile>>| {
                assert_eq!(*value(got), vec![supplied("db"), supplied("valid")]);
            }),
        }
    }
}

impl UnreadMessageCases for Cases {
    fn ok(&self) -> UnreadMessageCase {
        UnreadMessageCase {
            file: supplied("http"),
            then: not_empty(),
        }
    }
}

fn imported(pattern: &str, paths: &[&str]) -> Imported {
    Imported {
        pattern: pattern.to_string(),
        files: paths.iter().map(|path| source(path, "")).collect(),
    }
}

impl UnmatchedCases for Cases {
    fn ok(&self) -> UnmatchedCase {
        UnmatchedCase {
            imported: vec![
                imported("none/*.hozo", &[]),
                imported("shared/*.hozo", &["shared/a.hozo"]),
                imported("gone.hozo", &[]),
            ],
            then: then(|got: &Got<Vec<String>>| {
                assert_eq!(*value(got), strings(&["none/*.hozo", "gone.hozo"]));
            }),
        }
    }
}

impl AbsentMessageCases for Cases {
    fn ok(&self) -> AbsentMessageCase {
        AbsentMessageCase {
            file: "hozo.toml".to_string(),
            then: not_empty(),
        }
    }
}

impl UnmatchedMessageCases for Cases {
    fn ok(&self) -> UnmatchedMessageCase {
        UnmatchedMessageCase {
            pattern: "shared/*.hozo".to_string(),
            then: not_empty(),
        }
    }
}

/// 読んだ設定。`mistaken` なら、診断が、一つある。
fn settings(mistaken: bool) -> Loaded {
    let content = if mistaken {
        "[hozo]\nsources = 1\n"
    } else {
        ""
    };
    let loaded = Config.load(&Some(source("hozo.toml", content)));
    let loaded = value(&loaded).clone();
    assert_eq!(loaded.diagnostics.len(), usize::from(mistaken));
    loaded
}

/// たどって届いたプロジェクト `dir`: 設定があり、診断がなく、仕様のファイルは `<dir>/spec.hozo`。`projects` の先は `reads`。
fn opened(dir: &str, reads: &[&str]) -> Opened {
    Opened {
        dir: dir.to_string(),
        loaded: Some(settings(false)),
        reads: strings(reads),
        files: vec![source(&format!("{dir}/spec.hozo"), "")],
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

fn ring(dirs: &[&str]) -> Ring {
    Ring {
        dirs: strings(dirs),
    }
}

fn blocked(dir: &str, at: &str) -> Blocked {
    Blocked {
        dir: dir.to_string(),
        at: at.to_string(),
    }
}

fn other(dir: &str, direct: bool) -> Other {
    Other {
        dir: dir.to_string(),
        direct,
        files: vec![source(&format!("{dir}/spec.hozo"), "")],
    }
}

/// 読む側から、`other`、`third` と届き、`third` から、読む側に戻る。`gone` には、`hozo.toml` がない。
fn travelled() -> Reach {
    reach(
        &["other", "gone", "fine"],
        vec![
            opened("other", &["third"]),
            absent("gone"),
            opened("fine", &["deep"]),
            opened("third", &["."]),
            opened("deep", &[]),
        ],
    )
}

impl RingsCases for Cases {
    fn ok(&self) -> RingsCase {
        RingsCase {
            reach: travelled(),
            then: then(|got: &Got<Vec<Ring>>| {
                assert_eq!(*value(got), vec![ring(&[".", "other", "third", "."])]);
            }),
        }
    }
}

impl FaultyCases for Cases {
    fn ok(&self) -> FaultyCase {
        FaultyCase {
            reach: travelled(),
            then: then(|got: &Got<Vec<String>>| {
                assert_eq!(*value(got), strings(&["gone"]));
            }),
        }
    }
}

impl BlockedCases for Cases {
    fn ok(&self) -> BlockedCase {
        BlockedCase {
            reach: travelled(),
            faults: strings(&["gone", "deep", "third"]),
            then: then(|got: &Got<Vec<Blocked>>| {
                assert_eq!(
                    *value(got),
                    vec![blocked("gone", "gone"), blocked("fine", "deep")]
                );
            }),
        }
    }
}

impl NewlyBlockedCases for Cases {
    fn ok(&self) -> NewlyBlockedCase {
        NewlyBlockedCase {
            reach: travelled(),
            faults: strings(&["gone", "deep"]),
            then: then(|got: &Got<Vec<Blocked>>| {
                assert_eq!(*value(got), vec![blocked("fine", "deep")]);
            }),
        }
    }
}

impl ReadableCases for Cases {
    fn ok(&self) -> ReadableCase {
        ReadableCase {
            reach: travelled(),
            faults: strings(&["gone"]),
            then: then(|got: &Got<Vec<Other>>| {
                assert_eq!(*value(got), vec![other("fine", true), other("deep", false)]);
            }),
        }
    }
}

impl RingMessageCases for Cases {
    fn ok(&self) -> RingMessageCase {
        RingMessageCase {
            ring: ring(&[".", "other", "."]),
            then: not_empty(),
        }
    }
}

impl BlockedMessageCases for Cases {
    fn ok(&self) -> BlockedMessageCase {
        BlockedMessageCase {
            found: blocked("fine", "deep"),
            reach: travelled(),
            then: not_empty(),
        }
    }
}

impl OnceCases for Cases {
    fn ok(&self) -> OnceCase {
        OnceCase {
            plugins: vec![go(), http(), go(), valid(), http()],
            then: then(|got: &Got<Vec<Manifest>>| {
                assert_eq!(*value(got), vec![go(), http(), valid()]);
            }),
        }
    }
}

impl FilesOfCases for Cases {
    fn ok(&self) -> FilesOfCase {
        FilesOfCase {
            plugin: Manifest {
                plugin: "design".to_string(),
                name: "design".to_string(),
                protocol: None,
                dir: "vendor/hozo/design".to_string(),
                vocabulary: strings(&["spec/prd.hozo", "spec/adr.hozo"]),
                transpilers: vec![],
                wasm: None,
                reads: vec![],
                contracts: vec![],
                coverage: false,
            },
            then: then(|got: &Got<Vec<VocabularyFile>>| {
                assert_eq!(
                    *value(got),
                    vec![
                        vocabulary_file(
                            "vendor/hozo/design/spec/prd.hozo",
                            "hozo:plugin/design/spec/prd.hozo",
                            "vendor/hozo/design/hozo-plugin.toml"
                        ),
                        vocabulary_file(
                            "vendor/hozo/design/spec/adr.hozo",
                            "hozo:plugin/design/spec/adr.hozo",
                            "vendor/hozo/design/hozo-plugin.toml"
                        ),
                    ]
                );
            }),
        }
    }
}

impl InPathOrderCases for Cases {
    fn ok(&self) -> InPathOrderCase {
        // 場所の順と、パスの順が、逆になる並び。
        let files = vec![
            vocabulary_file(
                "a/http/spec/http.hozo",
                "hozo:plugin/http/spec/http.hozo",
                "a/http/hozo-plugin.toml",
            ),
            vocabulary_file(
                "b/design/spec/prd.hozo",
                "hozo:plugin/design/spec/prd.hozo",
                "b/design/hozo-plugin.toml",
            ),
            vocabulary_file(
                "b/design/spec/adr.hozo",
                "hozo:plugin/design/spec/adr.hozo",
                "b/design/hozo-plugin.toml",
            ),
        ];
        let want = vec![files[2].clone(), files[1].clone(), files[0].clone()];
        InPathOrderCase {
            files,
            then: then(move |got: &Got<Vec<VocabularyFile>>| assert_eq!(*value(got), want)),
        }
    }
}

impl LackingMessageCases for Cases {
    fn ok(&self) -> LackingMessageCase {
        LackingMessageCase {
            unit: unit(7, &[]),
            then: containing(&["7"]),
        }
    }
}

impl OutsideMessageCases for Cases {
    fn ok(&self) -> OutsideMessageCase {
        OutsideMessageCase {
            unit: placed("../elsewhere"),
            then: containing(&["7", "../elsewhere"]),
        }
    }
}

impl DoubledMessageCases for Cases {
    fn ok(&self) -> DoubledMessageCase {
        DoubledMessageCase {
            unit: unit(7, &["go", "go"]),
            name: "go".to_string(),
            then: containing(&["7", "go"]),
        }
    }
}

impl TranspilerNamesCases for Cases {
    fn ok(&self) -> TranspilerNamesCase {
        TranspilerNamesCase {
            units: vec![
                unit(1, &["go", "go-http"]),
                unit(2, &[]),
                unit(3, &["rust", "go"]),
            ],
            then: then(|got: &Got<Vec<String>>| {
                assert_eq!(*value(got), strings(&["go", "go-http", "rust", "go"]));
            }),
        }
    }
}

impl StrayOptionsCases for Cases {
    fn ok(&self) -> StrayOptionsCase {
        StrayOptionsCase {
            unit: optioned(&["go", "go-http"], &["go", "go-x", "go-http", "a"]),
            then: then(|got: &Got<Vec<String>>| {
                assert_eq!(*value(got), strings(&["a", "go-x"]));
            }),
        }
    }
}

impl IdleOptionsCases for Cases {
    fn ok(&self) -> IdleOptionsCase {
        IdleOptionsCase {
            options: tables(&["go-http", "ts", "go", "rust"]),
            units: vec![unit(1, &["go"]), unit(2, &["go-valid", "go-http"])],
            then: then(|got: &Got<Vec<String>>| {
                assert_eq!(*value(got), strings(&["rust", "ts"]));
            }),
        }
    }
}

impl StrayOptionMessageCases for Cases {
    fn ok(&self) -> StrayOptionMessageCase {
        StrayOptionMessageCase {
            unit: optioned(&["go"], &["go-x"]),
            name: "go-x".to_string(),
            then: containing(&["7", "go-x"]),
        }
    }
}

impl IdleOptionMessageCases for Cases {
    fn ok(&self) -> IdleOptionMessageCase {
        IdleOptionMessageCase {
            name: "go-x".to_string(),
            then: containing(&["go-x"]),
        }
    }
}

/// 単位: `index` 番目で、`out` が `out`。
fn out_at(index: i64, out: &str) -> Unit {
    Unit {
        out: out.to_string(),
        ..unit(index, &["go"])
    }
}

/// 重なる組の、単位の番号。返った順。
fn pairs(found: &[Overlap]) -> Vec<(i64, i64)> {
    let each = found.iter();
    each.map(|pair| (pair.first.index, pair.second.index))
        .collect()
}

impl OverlapsCases for Cases {
    fn ok(&self) -> OverlapsCase {
        OverlapsCase {
            units: vec![
                out_at(1, "gen/a/sub"),
                out_at(2, "gen/b"),
                out_at(3, "gen/a"),
                out_at(4, "./gen/a/"),
            ],
            then: then(|got: &Got<Vec<Overlap>>| {
                let found = value(got);
                assert_eq!(pairs(found), vec![(1, 3), (1, 4), (3, 4)]);
                assert_eq!(found[0].first, out_at(1, "gen/a/sub"));
                assert_eq!(found[0].second, out_at(3, "gen/a"));
            }),
        }
    }
}

impl OverlapMessageCases for Cases {
    fn ok(&self) -> OverlapMessageCase {
        OverlapMessageCase {
            found: Overlap {
                first: out_at(4, "gen/a"),
                second: out_at(9, "gen/a/sub"),
            },
            then: containing(&["4", "9"]),
        }
    }
}

/// 既定のプラグイン: `std`（`go`、`go-b`、`ts`、`go` に乗る `go-x`、`go` と `go-x` に乗る `go-y`）と、語彙だけの `voc`。
fn standard() -> Vec<Manifest> {
    vec![
        plugin(
            "std",
            &[],
            vec![
                transpiler("go", &[]),
                transpiler("go-b", &[]),
                speaking("ts", "ts"),
                transpiler("go-x", &["go"]),
                transpiler("go-y", &["go", "go-x", "voc"]),
            ],
        ),
        plugin("voc", &["spec/voc.hozo"], vec![]),
    ]
}

fn resolve(unit: &Unit, plugins: &[Manifest]) -> Resolved {
    match Config.resolved(unit, &plugins.to_vec()) {
        Ok(found) => found,
        Err(err) => panic!("want a value, got {err}"),
    }
}

impl ResolvedCases for Cases {
    fn ok(&self) -> ResolvedCase {
        ResolvedCase {
            unit: unit(1, &["go", "go-y"]),
            plugins: standard(),
            then: then(|got: &Got<Resolved>| {
                assert_eq!(
                    *value(got),
                    Resolved {
                        unlisted: strings(&["go-x"]),
                        bases: strings(&["go"]),
                        ..material(
                            unit(1, &["go", "go-y"]),
                            vec![
                                transpiler("go", &[]),
                                transpiler("go-y", &["go", "go-x", "voc"])
                            ]
                        )
                    }
                );
            }),
        }
    }
}

impl SharedSeamsCases for Cases {
    fn ok(&self) -> SharedSeamsCase {
        let certain = vec![
            seaming("s1", &["a.only", "a.dec"]),
            seaming("s2", &["a.other", "a.dec"]),
            seaming("s3", &["a.other", "a.third", "a.dec"]),
        ];
        SharedSeamsCase {
            found: material(unit(1, &["s1", "s2", "s3"]), certain),
            then: then(|got: &Got<Vec<String>>| {
                assert_eq!(*value(got), strings(&["a.dec", "a.other"]));
            }),
        }
    }
}

/// 7 番目の単位の材料: トランスパイラ `go` と、`needed` を要り、`a.dec` の継ぎ目を書く `rider-one`、`rider-two`。
fn needing(needed: &str) -> Resolved {
    let rider = |name: &str| Transpiler {
        seams: strings(&["a.dec"]),
        ..transpiler(name, &["go", needed])
    };
    material(
        unit(7, &["go", "rider-one", "rider-two"]),
        vec![
            transpiler("go", &[]),
            rider("rider-one"),
            rider("rider-two"),
        ],
    )
}

impl UnprovidedMessageCases for Cases {
    fn ok(&self) -> UnprovidedMessageCase {
        UnprovidedMessageCase {
            found: material(unit(7, &["nope"]), vec![]),
            name: "nope".to_string(),
            then: containing(&["7", "nope"]),
        }
    }
}

impl ContestedMessageCases for Cases {
    fn ok(&self) -> ContestedMessageCase {
        ContestedMessageCase {
            found: material(unit(7, &["dup"]), vec![]),
            name: "dup".to_string(),
            then: containing(&["7", "dup"]),
        }
    }
}

impl MixedMessageCases for Cases {
    fn ok(&self) -> MixedMessageCase {
        MixedMessageCase {
            found: material(
                unit(7, &["go", "ts-on-go"]),
                vec![speaking("go", "golang"), speaking("ts-on-go", "typescript")],
            ),
            then: containing(&["7", "golang", "typescript"]),
        }
    }
}

impl UnlistedMessageCases for Cases {
    fn ok(&self) -> UnlistedMessageCase {
        UnlistedMessageCase {
            found: needing("go-x"),
            name: "go-x".to_string(),
            then: containing(&["7", "go-x"]),
        }
    }
}

impl AmbiguousMessageCases for Cases {
    fn ok(&self) -> AmbiguousMessageCase {
        AmbiguousMessageCase {
            found: needing("go-x"),
            name: "go-x".to_string(),
            then: containing(&["7", "go-x"]),
        }
    }
}

impl UninstalledMessageCases for Cases {
    fn ok(&self) -> UninstalledMessageCase {
        UninstalledMessageCase {
            found: needing("absent"),
            name: "absent".to_string(),
            then: containing(&["7", "absent"]),
        }
    }
}

impl BasesMessageCases for Cases {
    fn ok(&self) -> BasesMessageCase {
        BasesMessageCase {
            found: Resolved {
                bases: strings(&["go", "go-b"]),
                ..material(unit(7, &["go", "go-b"]), vec![])
            },
            then: containing(&["7", "go", "go-b"]),
        }
    }
}

impl SharedSeamMessageCases for Cases {
    fn ok(&self) -> SharedSeamMessageCase {
        SharedSeamMessageCase {
            found: needing("go-x"),
            seam: "a.dec".to_string(),
            then: containing(&["7", "a.dec"]),
        }
    }
}

impl UnsupportedByCases for Cases {
    fn ok(&self) -> UnsupportedByCase {
        let certain = vec![
            declaring("one", &["a.seam"], &["a.read"], &["a.old", "a.gone"]),
            declaring("two", &[], &[], &["a.gone", "a.worn"]),
        ];
        UnsupportedByCase {
            found: material(unit(1, &["one", "two"]), certain),
            then: then(|got: &Got<Vec<String>>| {
                assert_eq!(*value(got), strings(&["a.old", "a.gone", "a.worn"]));
            }),
        }
    }
}

impl InterpretedByCases for Cases {
    fn ok(&self) -> InterpretedByCase {
        let first = vec![
            declaring("one", &["a.seam"], &["a.read", "a.both"], &["a.old"]),
            declaring("two", &["a.both"], &["a.more"], &[]),
        ];
        let second = vec![declaring("three", &["a.last", "a.seam"], &["a.read"], &[])];
        InterpretedByCase {
            each: vec![
                material(unit(1, &["one", "two"]), first),
                material(unit(2, &["three"]), second),
            ],
            then: then(|got: &Got<Vec<String>>| {
                assert_eq!(
                    *value(got),
                    strings(&["a.read", "a.both", "a.seam", "a.more", "a.last"])
                );
            }),
        }
    }
}

impl UnmatchedScopeMessageCases for Cases {
    fn ok(&self) -> UnmatchedScopeMessageCase {
        UnmatchedScopeMessageCase {
            found: scoped(scoping("a", &["api/**/*.hozo", "more/*.hozo"]), &[]),
            then: containing(&["7", "api/**/*.hozo", "more/*.hozo"]),
        }
    }
}

impl AbsentNamespacesCases for Cases {
    fn ok(&self) -> AbsentNamespacesCase {
        AbsentNamespacesCase {
            scoped: vec![
                scoped(scoping("lost", &[]), &["a.hozo"]),
                scoped(scoping("a", &[]), &["a.hozo"]),
                scoped(scoping("gone.deep", &[]), &["a.hozo"]),
                scoped(scoping("lost", &[]), &[]),
            ],
            namespaces: strings(&["", "a", "gone"]),
            then: then(|got: &Got<Vec<String>>| {
                assert_eq!(*value(got), strings(&["lost", "gone.deep"]));
            }),
        }
    }
}

impl AbsentNamespaceMessageCases for Cases {
    fn ok(&self) -> AbsentNamespaceMessageCase {
        AbsentNamespaceMessageCase {
            name: "lost.deep".to_string(),
            then: containing(&["lost.deep"]),
        }
    }
}

/// 単位（`namespace` が `namespace`、ベースが `base`）と、対象のファイル `files`。
fn housing(namespace: &str, base: &str, files: &[&str]) -> Scoped {
    let mut found = scoped(scoping(namespace, &[]), files);
    found.target.base = Some(base.to_string());
    found
}

/// ファイル `file` の、名前空間 `namespace` の宣言（op でない）。使う宣言は、`uses`（FQN と、名前空間）。
fn declared(namespace: &str, file: &str, uses: &[(&str, &str)]) -> Declared {
    let uses = uses.iter().map(|(decl, space)| Used {
        decl: decl.to_string(),
        namespace: space.to_string(),
        project: None,
    });
    Declared {
        namespace: namespace.to_string(),
        file: file.to_string(),
        op: false,
        uses: uses.collect(),
    }
}

fn home(namespace: &str, base: &str) -> Home {
    Home {
        namespace: namespace.to_string(),
        base: base.to_string(),
    }
}

impl SoleBaseCases for Cases {
    fn ok(&self) -> SoleBaseCase {
        let mut found = material(unit(1, &["go", "go-x"]), vec![]);
        found.bases = strings(&["go"]);
        SoleBaseCase {
            found,
            then: then(|got: &Got<Option<String>>| {
                assert_eq!(value(got).as_deref(), Some("go"));
            }),
        }
    }
}

impl HomesCases for Cases {
    fn ok(&self) -> HomesCase {
        HomesCase {
            scoped: vec![
                housing("a", "go", &["a.hozo"]),
                scoped(scoping("b", &[]), &["a.hozo"]),
            ],
            declared: vec![
                declared("a.sub", "a.hozo", &[]),
                declared("b", "a.hozo", &[]),
                declared("a", "other.hozo", &[]),
            ],
            then: then(|got: &Got<Vec<Home>>| {
                assert_eq!(*value(got), vec![home("a.sub", "go")]);
            }),
        }
    }
}

impl SettledCases for Cases {
    fn ok(&self) -> SettledCase {
        let unit = Unit {
            namespace: "a".to_string(),
            ..unit(2, &["go"])
        };
        let found = Resolved {
            bases: strings(&["go"]),
            ..material(unit.clone(), vec![transpiler("go", &[])])
        };
        let mut output = scoped(unit, &["a.hozo"]);
        output.target.base = Some("go".to_string());
        SettledCase {
            loaded: settings(false),
            each: vec![found],
            scoped: vec![output],
            declared: vec![declared("a.sub", "a.hozo", &[])],
            then: then(|got: &Got<NamespaceConfigs>| {
                let want = NamespaceConfig {
                    index: 2,
                    language: "go".to_string(),
                    base: "go".to_string(),
                    out: "gen/2".to_string(),
                    dir: "gen/2/sub".to_string(),
                    transpilers: strings(&["go"]),
                    options: tables(&[]),
                    seams: Seams(Default::default()),
                    language_options: tables(&[]),
                };
                let want = NamespaceConfigs([("a.sub".to_string(), vec![want])].into());
                assert_eq!(*value(got), want);
            }),
        }
    }
}

impl LaunchableCases for Cases {
    fn ok(&self) -> LaunchableCase {
        let running = Manifest {
            name: "other".to_string(),
            dir: "/abs/go-http".to_string(),
            wasm: Some("./bin/plugin.wasm".to_string()),
            reads: strings(&["http"]),
            coverage: true,
            ..go_http()
        };
        LaunchableCase {
            plugins: vec![http(), running],
            then: then(|got: &Got<Vec<Launchable>>| {
                let want = Launchable {
                    name: "go-http".to_string(),
                    manifest: "/abs/go-http/hozo-plugin.toml".to_string(),
                    wasm: "/abs/go-http/bin/plugin.wasm".to_string(),
                    namespaces: strings(&["http"]),
                    transpilers: strings(&["go-http"]),
                    coverage: true,
                };
                assert_eq!(*value(got), vec![want]);
            }),
        }
    }
}

impl HomelessCases for Cases {
    fn ok(&self) -> HomelessCase {
        HomelessCase {
            scoped: vec![housing("a", "go", &["a.hozo"])],
            declared: vec![declared(
                "a",
                "a.hozo",
                &[("b.M", "b"), ("c.N", "c"), ("b.O", "b")],
            )],
            own: vec![home("a", "go"), home("c", "go")],
            abroad: vec![],
            then: then(|got: &Got<Vec<Homeless>>| {
                let found = value(got);
                assert_eq!(found.len(), 1, "{found:?}");
                assert_eq!(found[0].unit, scoping("a", &[]));
                assert_eq!(found[0].base, "go");
                assert_eq!(found[0].used.decl, "b.M");
                assert_eq!(found[0].dir, None);
            }),
        }
    }
}

impl HomelessMessageCases for Cases {
    fn ok(&self) -> HomelessMessageCase {
        HomelessMessageCase {
            found: Homeless {
                unit: scoping("a", &[]),
                base: "go".to_string(),
                used: Used {
                    decl: "b.M".to_string(),
                    namespace: "b".to_string(),
                    project: Some(0),
                },
                dir: Some("../other".to_string()),
            },
            then: containing(&["7 番目", "\"a\"", "b.M", "\"b\"", "go", "../other"]),
        }
    }
}

impl LeafCases for Cases {
    fn unsupported_by(&self) -> &dyn UnsupportedByCases {
        self
    }
    fn sole_base(&self) -> &dyn SoleBaseCases {
        self
    }
    fn settled(&self) -> &dyn SettledCases {
        self
    }
    fn launchable(&self) -> &dyn LaunchableCases {
        self
    }
    fn homes(&self) -> &dyn HomesCases {
        self
    }
    fn homeless(&self) -> &dyn HomelessCases {
        self
    }
    fn homeless_message(&self) -> &dyn HomelessMessageCases {
        self
    }
    fn interpreted_by(&self) -> &dyn InterpretedByCases {
        self
    }
    fn unmatched_scope_message(&self) -> &dyn UnmatchedScopeMessageCases {
        self
    }
    fn absent_namespaces(&self) -> &dyn AbsentNamespacesCases {
        self
    }
    fn absent_namespace_message(&self) -> &dyn AbsentNamespaceMessageCases {
        self
    }
    fn lacking_message(&self) -> &dyn LackingMessageCases {
        self
    }
    fn outside_message(&self) -> &dyn OutsideMessageCases {
        self
    }
    fn doubled_message(&self) -> &dyn DoubledMessageCases {
        self
    }
    fn transpiler_names(&self) -> &dyn TranspilerNamesCases {
        self
    }
    fn stray_options(&self) -> &dyn StrayOptionsCases {
        self
    }
    fn idle_options(&self) -> &dyn IdleOptionsCases {
        self
    }
    fn stray_option_message(&self) -> &dyn StrayOptionMessageCases {
        self
    }
    fn idle_option_message(&self) -> &dyn IdleOptionMessageCases {
        self
    }
    fn overlaps(&self) -> &dyn OverlapsCases {
        self
    }
    fn overlap_message(&self) -> &dyn OverlapMessageCases {
        self
    }
    fn resolved(&self) -> &dyn ResolvedCases {
        self
    }
    fn shared_seams(&self) -> &dyn SharedSeamsCases {
        self
    }
    fn unprovided_message(&self) -> &dyn UnprovidedMessageCases {
        self
    }
    fn contested_message(&self) -> &dyn ContestedMessageCases {
        self
    }
    fn mixed_message(&self) -> &dyn MixedMessageCases {
        self
    }
    fn unlisted_message(&self) -> &dyn UnlistedMessageCases {
        self
    }
    fn ambiguous_message(&self) -> &dyn AmbiguousMessageCases {
        self
    }
    fn uninstalled_message(&self) -> &dyn UninstalledMessageCases {
        self
    }
    fn bases_message(&self) -> &dyn BasesMessageCases {
        self
    }
    fn shared_seam_message(&self) -> &dyn SharedSeamMessageCases {
        self
    }
    fn load(&self) -> &dyn LoadCases {
        self
    }
    fn nearest(&self) -> &dyn NearestCases {
        self
    }
    fn manifest(&self) -> &dyn ManifestCases {
        self
    }
    fn unreadable_message(&self) -> &dyn UnreadableMessageCases {
        self
    }
    fn straying_message(&self) -> &dyn StrayingMessageCases {
        self
    }
    fn mismatched(&self) -> &dyn MismatchedCases {
        self
    }
    fn mismatched_message(&self) -> &dyn MismatchedMessageCases {
        self
    }
    fn manifest_path(&self) -> &dyn ManifestPathCases {
        self
    }
    fn commanded_message(&self) -> &dyn CommandedMessageCases {
        self
    }
    fn outdated_message(&self) -> &dyn OutdatedMessageCases {
        self
    }
    fn misnamed_message(&self) -> &dyn MisnamedMessageCases {
        self
    }
    fn used(&self) -> &dyn UsedCases {
        self
    }
    fn required(&self) -> &dyn RequiredCases {
        self
    }
    fn plugin(&self) -> &dyn PluginCases {
        self
    }
    fn named_message(&self) -> &dyn NamedMessageCases {
        self
    }
    fn repeated_message(&self) -> &dyn RepeatedMessageCases {
        self
    }
    fn repeated(&self) -> &dyn RepeatedCases {
        self
    }
    fn distinct(&self) -> &dyn DistinctCases {
        self
    }
    fn unread(&self) -> &dyn UnreadCases {
        self
    }
    fn unread_message(&self) -> &dyn UnreadMessageCases {
        self
    }
    fn unmatched(&self) -> &dyn UnmatchedCases {
        self
    }
    fn unmatched_message(&self) -> &dyn UnmatchedMessageCases {
        self
    }
    fn absent_message(&self) -> &dyn AbsentMessageCases {
        self
    }
    fn rings(&self) -> &dyn RingsCases {
        self
    }
    fn faulty(&self) -> &dyn FaultyCases {
        self
    }
    fn blocked(&self) -> &dyn BlockedCases {
        self
    }
    fn newly_blocked(&self) -> &dyn NewlyBlockedCases {
        self
    }
    fn readable(&self) -> &dyn ReadableCases {
        self
    }
    fn ring_message(&self) -> &dyn RingMessageCases {
        self
    }
    fn blocked_message(&self) -> &dyn BlockedMessageCases {
        self
    }
    fn once(&self) -> &dyn OnceCases {
        self
    }
    fn files_of(&self) -> &dyn FilesOfCases {
        self
    }
    fn in_path_order(&self) -> &dyn InPathOrderCases {
        self
    }
}

#[test]
fn leaves() {
    run_leaves(&Config, &Cases);
}

impl NamedExamples for Cases {
    fn silent(&self) -> Option<Manifest> {
        Some(go_http())
    }
    fn supplying(&self) -> Option<Manifest> {
        Some(http())
    }
}

#[test]
fn named() {
    run_named(&Config, &Cases);
}

impl WrittenExamples for Cases {
    fn commanded(&self) -> SourceFile {
        let content = "command = [\"old\"]\n[[transpiler]]\nrequires_vocabulary = [\"http\"]\n";
        source("plugins/old/hozo-plugin.toml", content)
    }
    fn outdated(&self) -> SourceFile {
        let content =
            "[[transpiler]]\nname = \"a\"\n[[transpiler]]\nrequires_vocabulary = [\"http\"]\n";
        source("plugins/old/hozo-plugin.toml", content)
    }
    fn current(&self) -> SourceFile {
        source("plugins/new/hozo-plugin.toml", "name = \"new\"\n")
    }
}

#[test]
fn written_examples() {
    run_written(&Config, &Cases);
}

impl TitledExamples for Cases {
    fn matching(&self) -> Manifest {
        plugin("web", &[], vec![])
    }
    fn misnamed(&self) -> Manifest {
        let mut misnamed = plugin("web", &[], vec![]);
        misnamed.name = "Web".to_string();
        misnamed
    }
}

#[test]
fn titled_examples() {
    run_titled(&Config, &Cases);
}

impl PathsExamples for Cases {
    fn confined(&self) -> Manifest {
        plugin("design", &["spec/prd.hozo", "spec/adr.hozo"], vec![])
    }
    fn straying(&self) -> Manifest {
        plugin("web", &["spec/web.hozo", "../outside.hozo"], vec![])
    }
}

#[test]
fn paths_examples() {
    run_paths(&Config, &Cases);
}

impl FilledExamples for Cases {
    fn complete(&self) -> Unit {
        unit(1, &["go"])
    }
    fn lacking(&self) -> Unit {
        unit(1, &[])
    }
}

impl PlacedExamples for Cases {
    fn inside(&self) -> Unit {
        placed("gen/a")
    }
    fn outside(&self) -> Unit {
        placed("../gen/a")
    }
}

impl ShapeExamples for Cases {
    fn sound(&self) -> Unit {
        unit(1, &["go", "go-x"])
    }
    fn flawed(&self) -> Unit {
        unit(1, &["go", "go"])
    }
}

impl LanguagesExamples for Cases {
    fn uniform(&self) -> Resolved {
        material(
            unit(1, &["go", "go-x"]),
            vec![speaking("go", "go"), speaking("go-x", "go")],
        )
    }
    fn mixed(&self) -> Resolved {
        material(
            unit(1, &["go", "ts"]),
            vec![speaking("go", "go"), speaking("ts", "ts")],
        )
    }
}

/// 材料: `bases` が `bases`。ほかは、空。
fn based_on(bases: &[&str]) -> Resolved {
    Resolved {
        bases: strings(bases),
        ..material(unit(1, &["go"]), vec![])
    }
}

impl BasedExamples for Cases {
    fn unsettled(&self) -> Resolved {
        Resolved {
            unprovided: strings(&["nope"]),
            ..based_on(&["go"])
        }
    }
    fn single(&self) -> Resolved {
        based_on(&["go"])
    }
    fn baseless(&self) -> Resolved {
        based_on(&[])
    }
    fn crowded(&self) -> Resolved {
        based_on(&["go", "go-b"])
    }
}

impl AimExamples for Cases {
    fn matched(&self) -> Scoped {
        scoped(scoping("a", &["api/*.hozo"]), &["api/a.hozo"])
    }
    fn unmatched(&self) -> Scoped {
        scoped(scoping("a", &["api/*.hozo"]), &[])
    }
}

/// 分類 `Aim` と、葉 `absentNamespaces`、`unsupportedBy`、`interpretedBy`: 単位を、仕様に照らす。
#[test]
fn unit_targets() {
    let mut s = Suite::new();
    let aim = |unit: Unit, files: &[&str]| case(classify_aim(&Config, &scoped(unit, files)));
    s.case(
        "in が空なら、ファイルがなくても、Matched",
        || {
            assert_eq!(aim(scoping("a", &[]), &[]), Aim::Matched);
            assert_eq!(aim(scoping("a", &[]), &["a.hozo"]), Aim::Matched);
        },
    );
    s.case(
        "in があって、ファイルがあれば、Matched。なければ、Unmatched",
        || {
            assert_eq!(
                aim(scoping("a", &["x/*.hozo"]), &["x/a.hozo"]),
                Aim::Matched
            );
            assert_eq!(aim(scoping("a", &["x/*.hozo"]), &[]), Aim::Unmatched);
        },
    );
    let absent = |units: &[&str], namespaces: &[&str]| -> Vec<String> {
        let scoped: Vec<Scoped> = units
            .iter()
            .map(|name| scoped(scoping(name, &[]), &[]))
            .collect();
        case(Config.absent_namespaces(&scoped, &strings(namespaces)))
    };
    s.case("名前空間そのものがあれば、ある", || {
        assert_eq!(absent(&["a", "a.b"], &["a", "a.b"]), strings(&[]));
    });
    s.case(
        "子孫があれば、ある: 名前が <namespace>. で始まるもの",
        || {
            assert_eq!(absent(&["a"], &["a.b.c"]), strings(&[]));
            assert_eq!(absent(&["a"], &["ab", "b.a", "aa.b"]), strings(&["a"]));
        },
    );
    s.case("祖先だけがあっても、ない", || {
        assert_eq!(absent(&["a.b"], &["a"]), strings(&["a.b"]));
    });
    s.case(
        "名前空間が、一つもなければ、どれも、ない。単位がなければ、空",
        || {
            assert_eq!(absent(&["a", "b"], &[]), strings(&["a", "b"]));
            assert_eq!(absent(&[], &["a"]), strings(&[]));
        },
    );
    s.case(
        "同じ namespace は、一度だけ。並びは、最初に出た順",
        || {
            assert_eq!(absent(&["z", "a", "z", "a"], &["x"]), strings(&["z", "a"]));
        },
    );
    s.case(
        "soleBase: ベースが、一つもないか、二つ以上か、決まらない単位には、ない",
        || {
            let with = |bases: &[&str], change: &dyn Fn(&mut Resolved)| {
                let mut found = material(unit(1, &["go"]), vec![]);
                found.bases = strings(bases);
                change(&mut found);
                case(Config.sole_base(&found))
            };
            assert_eq!(with(&[], &|_| {}), None);
            assert_eq!(with(&["go", "ts"], &|_| {}), None);
            assert_eq!(
                with(&["go"], &|found| found.unprovided = strings(&["nowhere"])),
                None
            );
            assert_eq!(
                with(&["go"], &|found| found.contested = strings(&["twice"])),
                None
            );
            assert_eq!(
                with(&["go"], &|found| found.uninstalled = strings(&["gone"])),
                None
            );
        },
    );
    s.case(
        "homelessMessage: 読む側の宣言なら、ディレクトリを含まない。グローバルの名前空間は、その呼び名で書く",
        || {
            let found = Homeless {
                unit: scoping("a", &[]),
                base: "go".to_string(),
                used: Used {
                    decl: "Top".to_string(),
                    namespace: String::new(),
                    project: None,
                },
                dir: None,
            };
            let got = case(Config.homeless_message(&found));
            assert!(got.contains("グローバルの名前空間") && got.contains("Top"), "{got}");
            assert!(!got.contains("projects"), "{got}");
        },
    );
    s.case(
        "unsupportedBy: トランスパイラがなければ、空",
        || {
            let got = case(Config.unsupported_by(&material(unit(1, &[]), vec![])));
            assert_eq!(got, strings(&[]));
        },
    );
    s.case(
        "interpretedBy: 単位がなければ、空。unsupported は、数えない",
        || {
            assert_eq!(case(Config.interpreted_by(&vec![])), strings(&[]));
            let only = vec![declaring("one", &[], &[], &["a.old"])];
            let got = case(Config.interpreted_by(&vec![material(unit(1, &["one"]), only)]));
            assert_eq!(got, strings(&[]));
        },
    );
    s.finish();
}

#[test]
fn unit_examples() {
    run_aim(&Config, &Cases);
    run_filled(&Config, &Cases);
    run_placed(&Config, &Cases);
    run_shape(&Config, &Cases);
    run_languages(&Config, &Cases);
    run_based(&Config, &Cases);
}

fn case<T>(got: Got<T>) -> T {
    match got {
        Ok(kind) => kind,
        Err(err) => panic!("want a case, got {err}"),
    }
}

/// 分類 `Filled`、`Placed`、`Shape`: 単位が、使えるか。
#[test]
fn unit_shapes() {
    let mut s = Suite::new();
    let filled = |unit: &Unit| case(classify_filled(&Config, unit));
    let place = |out: &str| case(classify_placed(&Config, &placed(out)));
    let shape = |unit: &Unit| case(classify_shape(&Config, unit));
    s.case("どの鍵も、空でなければ、Complete", || {
        assert_eq!(filled(&unit(1, &["go", "go-x"])), Filled::Complete);
    });
    s.case(
        "namespace、out、transpilers のどれかが空なら、Lacking",
        || {
            let whole = unit(1, &["go"]);
            let no_namespace = Unit {
                namespace: String::new(),
                ..whole.clone()
            };
            let no_out = Unit {
                out: String::new(),
                ..whole
            };
            for lacking in [no_namespace, no_out, unit(1, &[]), unit(1, &["go", ""])] {
                assert_eq!(filled(&lacking), Filled::Lacking, "unit: {lacking:?}");
            }
        },
    );
    s.case(
        "拒否した鍵は、空でも、Complete。拒否していない鍵が空なら、Lacking",
        || {
            let refused = |keys: &[&str], transpilers: &[&str]| Unit {
                rejected: strings(keys),
                ..unit(1, transpilers)
            };
            let unnamed = |keys: &[&str]| Unit {
                namespace: String::new(),
                ..refused(keys, &["go"])
            };
            let unplaced = |keys: &[&str]| Unit {
                out: String::new(),
                ..refused(keys, &["go"])
            };
            for complete in [
                unnamed(&["namespace"]),
                unplaced(&["out"]),
                refused(&["transpilers"], &[]),
                refused(&["transpilers"], &["go", ""]),
                refused(&["color"], &["go"]),
            ] {
                assert_eq!(filled(&complete), Filled::Complete, "unit: {complete:?}");
            }
            for lacking in [
                unnamed(&["out"]),
                unplaced(&["namespace"]),
                refused(&["namespace", "out"], &[]),
                refused(&["color"], &["go", ""]),
            ] {
                assert_eq!(filled(&lacking), Filled::Lacking, "unit: {lacking:?}");
            }
        },
    );
    s.case(
        "ルートの下のディレクトリは、Inside: 途中で上に出ない .. と、.、余分な / があっても",
        || {
            for out in [
                "gen",
                "gen/a",
                "./gen/a/",
                "gen//a",
                "gen/../out",
                "a/b/../../c",
                "..a",
            ] {
                assert_eq!(place(out), Placed::Inside, "out: {out:?}");
            }
        },
    );
    s.case("空の out は、Inside", || {
        assert_eq!(place(""), Placed::Inside);
    });
    s.case("/ で始まる out は、Outside", || {
        for out in ["/tmp/gen", "/", "/gen/../a"] {
            assert_eq!(place(out), Placed::Outside, "out: {out:?}");
        }
    });
    s.case(
        "ルートより上に出る out は、Outside: 途中で出て、戻っても",
        || {
            for out in [
                "..",
                "../gen",
                "gen/../../x",
                "../project/gen",
                "a/../../a/gen",
            ] {
                assert_eq!(place(out), Placed::Outside, "out: {out:?}");
            }
        },
    );
    s.case("ルートそのものは、Outside", || {
        for out in [".", "./", "a/..", "./a/./.."] {
            assert_eq!(place(out), Placed::Outside, "out: {out:?}");
        }
    });
    s.case(
        "Complete で、Inside で、同じ名前が二度なければ、Sound",
        || {
            assert_eq!(shape(&unit(1, &["go", "go-x"])), Shape::Sound);
            assert_eq!(shape(&placed("./gen/../out")), Shape::Sound);
        },
    );
    s.case(
        "Lacking か、Outside か、同じ名前が二度あれば、Flawed",
        || {
            assert_eq!(shape(&unit(1, &[])), Shape::Flawed);
            assert_eq!(shape(&placed("../gen")), Shape::Flawed);
            assert_eq!(shape(&placed(".")), Shape::Flawed);
            assert_eq!(shape(&unit(1, &["go", "go-x", "go"])), Shape::Flawed);
        },
    );
    s.case(
        "拒否した鍵があれば、ほかが正しくても、Flawed",
        || {
            let refused = Unit {
                rejected: strings(&["color"]),
                ..unit(1, &["go"])
            };
            assert_eq!(shape(&refused), Shape::Flawed);
        },
    );
    s.finish();
}

/// 葉 `strayOptions`、`idleOptions`、`overlaps`、`transpilerNames`。
#[test]
fn unit_leaves() {
    let mut s = Suite::new();
    let overlapping = |outs: &[&str]| -> Vec<(i64, i64)> {
        let numbered = (1i64..).zip(outs);
        let units: Vec<Unit> = numbered.map(|(index, out)| out_at(index, out)).collect();
        pairs(&case(Config.overlaps(&units)))
    };
    s.case(
        "同じディレクトリの out は、重なる: 綴りが違っても",
        || {
            assert_eq!(overlapping(&["gen/a", "gen/a"]), vec![(1, 2)]);
            assert_eq!(overlapping(&["gen/a", "./gen/a/"]), vec![(1, 2)]);
            assert_eq!(overlapping(&["gen/a", "gen/x/../a"]), vec![(1, 2)]);
        },
    );
    s.case(
        "一方が、他方の下にある out は、重なる: どちらを先に書いても",
        || {
            assert_eq!(overlapping(&["gen/a", "gen/a/sub"]), vec![(1, 2)]);
            assert_eq!(overlapping(&["gen/a/sub/deep", "gen/a"]), vec![(1, 2)]);
        },
    );
    s.case(
        "名前が、前から同じなだけの out は、重ならない",
        || {
            assert_eq!(overlapping(&["gen/a", "gen/ab", "gen/b", "ge"]), vec![]);
        },
    );
    s.case("単位が、一つか、ないときは、空", || {
        assert_eq!(overlapping(&["gen/a"]), vec![]);
        assert_eq!(overlapping(&[]), vec![]);
    });
    s.case(
        "三つが重なれば、組は三つ。first の順、同じ first なら second の順",
        || {
            assert_eq!(
                overlapping(&["gen", "other", "gen/a", "gen/a/b"]),
                vec![(1, 3), (1, 4), (3, 4)]
            );
        },
    );
    s.case(
        "strayOptions: options が空か、どれも transpilers にあれば、空",
        || {
            assert_eq!(
                case(Config.stray_options(&optioned(&["go"], &[]))),
                strings(&[])
            );
            assert_eq!(
                case(Config.stray_options(&optioned(&["go", "go-x"], &["go-x", "go"]))),
                strings(&[])
            );
        },
    );
    s.case(
        "strayOptions: transpilers を拒否した単位は、空。ほかの鍵を拒否した単位は、transpilers にない名前",
        || {
            let refused = |key: &str| Unit {
                rejected: strings(&[key]),
                ..optioned(&["go"], &["go", "rust"])
            };
            assert_eq!(case(Config.stray_options(&refused("transpilers"))), strings(&[]));
            assert_eq!(case(Config.stray_options(&refused("color"))), strings(&["rust"]));
        },
    );
    s.case(
        "idleOptions: 単位がなければ、どの名前も返る",
        || {
            assert_eq!(
                case(Config.idle_options(&tables(&["go", "ts"]), &vec![])),
                strings(&["go", "ts"])
            );
            assert_eq!(
                case(Config.idle_options(&tables(&[]), &vec![unit(1, &["go"])])),
                strings(&[])
            );
        },
    );
    s.case("transpilerNames: 単位がなければ、空", || {
        assert_eq!(case(Config.transpiler_names(&vec![])), strings(&[]));
    });
    s.finish();
}

/// 葉 `resolved` と `sharedSeams`、分類 `Languages` と `Based`。
#[test]
fn resolved_units() {
    let mut s = Suite::new();
    let languages = |found: &Resolved| case(classify_languages(&Config, found));
    let based = |found: &Resolved| case(classify_based(&Config, found));
    s.case(
        "提供するプラグインが一つの名前は、certain。transpilers の順",
        || {
            let found = resolve(&unit(1, &["go-x", "go"]), &standard());
            assert_eq!(
                found,
                Resolved {
                    bases: strings(&["go"]),
                    ..material(
                        unit(1, &["go-x", "go"]),
                        vec![transpiler("go-x", &["go"]), transpiler("go", &[])]
                    )
                }
            );
        },
    );
    s.case(
        "どのプラグインも提供しない名前は、unprovided: プラグインの名前でも",
        || {
            let found = resolve(&unit(1, &["go", "nope", "std", "zzz"]), &standard());
            assert_eq!(found.unprovided, strings(&["nope", "std", "zzz"]));
            assert_eq!(found.certain, vec![transpiler("go", &[])]);
            assert_eq!(found.contested, strings(&[]));
        },
    );
    s.case(
        "二つ以上のプラグインが提供する名前は、contested で、certain に入らない",
        || {
            let plugins = [
                plugin(
                    "one",
                    &[],
                    vec![transpiler("dup", &[]), transpiler("solo", &["dup"])],
                ),
                plugin("two", &[], vec![transpiler("dup", &["missing"])]),
            ];
            let found = resolve(&unit(1, &["dup", "solo"]), &plugins);
            assert_eq!(found.contested, strings(&["dup"]));
            assert_eq!(found.certain, vec![transpiler("solo", &["dup"])]);
            // dup の requires（missing）は、見ない
            assert_eq!(found.uninstalled, strings(&[]));
            assert_eq!(found.bases, strings(&[]));
        },
    );
    s.case("unlisted: requires のトランスパイラの名前のうち、transpilers にないもの。一度だけ、最初に出た順", || {
        let plugins = [plugin(
            "p",
            &[],
            vec![
                transpiler("base", &[]),
                transpiler("mid", &["base"]),
                transpiler("top", &["mid", "base"]),
                transpiler("side", &["base", "mid"]),
            ],
        )];
        let found = resolve(&unit(1, &["top", "side"]), &plugins);
        assert_eq!(found.unlisted, strings(&["mid", "base"]));
        assert_eq!(found.bases, strings(&[]));
        let whole = resolve(&unit(1, &["base", "mid", "top"]), &plugins);
        assert_eq!(whole.unlisted, strings(&[]));
        assert_eq!(whole.bases, strings(&["base"]));
    });
    s.case(
        "uninstalled: requires の名前のうち、トランスパイラでも、プラグインでもないもの",
        || {
            let plugins = [
                plugin(
                    "needs",
                    &[],
                    vec![
                        transpiler("go", &[]),
                        transpiler("go-v", &["go", "voc"]),
                        transpiler("go-w", &["go", "voc", "absent", "gone"]),
                        transpiler("go-z", &["gone"]),
                    ],
                ),
                plugin("voc", &[], vec![]),
            ];
            let found = resolve(&unit(1, &["go", "go-v"]), &plugins);
            assert_eq!(found.uninstalled, strings(&[]));
            let found = resolve(&unit(1, &["go", "go-w", "go-z"]), &plugins);
            assert_eq!(found.uninstalled, strings(&["absent", "gone"]));
            assert_eq!(found.unlisted, strings(&[]));
            // プラグインの名前だけを要るトランスパイラは、ベース
            assert_eq!(found.bases, strings(&["go", "go-z"]));
        },
    );
    s.case("ambiguous: トランスパイラの名前で、それを提供しない、別のプラグインの名前でもある requires", || {
        let plugins = [
            plugin("std", &[], vec![transpiler("go", &[]), transpiler("go-x", &["go"])]),
            plugin("go-x", &[], vec![]),
            plugin("rider", &[], vec![transpiler("go-r", &["go", "go-x"])]),
        ];
        let found = resolve(&unit(1, &["go", "go-x", "go-r"]), &plugins);
        assert_eq!(found.ambiguous, strings(&["go-x"]));
        assert_eq!(found.unlisted, strings(&[]));
        assert_eq!(found.uninstalled, strings(&[]));
    });
    s.case(
        "プラグインが、自分と同じ名前のトランスパイラを提供するのは、ambiguous でない",
        || {
            let plugins = [
                plugin("go", &[], vec![transpiler("go", &[])]),
                plugin("rider", &[], vec![transpiler("go-r", &["go"])]),
            ];
            let found = resolve(&unit(1, &["go", "go-r"]), &plugins);
            assert_eq!(found.ambiguous, strings(&[]));
            assert_eq!(found.bases, strings(&["go"]));
        },
    );
    s.case(
        "プラグインがなければ、どの名前も unprovided",
        || {
            let found = resolve(&unit(1, &["go", "go-x"]), &[]);
            assert_eq!(
                found,
                Resolved {
                    unprovided: strings(&["go", "go-x"]),
                    ..material(unit(1, &["go", "go-x"]), vec![])
                }
            );
        },
    );
    s.case(
        "Languages: certain が、空か、一つか、どれも同じ language なら、Uniform",
        || {
            let of = |certain: Vec<Transpiler>| material(unit(1, &["go"]), certain);
            assert_eq!(languages(&of(vec![])), Languages::Uniform);
            assert_eq!(
                languages(&of(vec![speaking("ts", "ts")])),
                Languages::Uniform
            );
            assert_eq!(
                languages(&of(vec![
                    speaking("a", "go"),
                    speaking("b", "go"),
                    speaking("c", "go")
                ])),
                Languages::Uniform
            );
        },
    );
    s.case(
        "Languages: 違う language が、どこにあっても、Mixed",
        || {
            let of = |languages: &[&str]| {
                let each = languages.iter();
                material(
                    unit(1, &["go"]),
                    each.map(|language| speaking("t", language)).collect(),
                )
            };
            assert_eq!(languages(&of(&["go", "ts"])), Languages::Mixed);
            assert_eq!(languages(&of(&["go", "go", "ts"])), Languages::Mixed);
            assert_eq!(languages(&of(&["ts", "go", "go"])), Languages::Mixed);
            assert_eq!(languages(&of(&["go", ""])), Languages::Mixed);
        },
    );
    s.case(
        "Based: unprovided、contested、uninstalled のどれかがあれば、bases がいくつでも、Unsettled",
        || {
            for bases in [&[][..], &["go"][..], &["go", "go-b"][..]] {
                let open = [
                    Resolved {
                        unprovided: strings(&["x"]),
                        ..based_on(bases)
                    },
                    Resolved {
                        contested: strings(&["x"]),
                        ..based_on(bases)
                    },
                    Resolved {
                        uninstalled: strings(&["x"]),
                        ..based_on(bases)
                    },
                ];
                for found in open {
                    assert_eq!(based(&found), Based::Unsettled, "found: {found:?}");
                }
            }
        },
    );
    s.case(
        "Based: unlisted と ambiguous があっても、bases の数で決まる",
        || {
            let noisy = |bases: &[&str]| Resolved {
                unlisted: strings(&["x"]),
                ambiguous: strings(&["y"]),
                ..based_on(bases)
            };
            assert_eq!(based(&noisy(&[])), Based::Baseless);
            assert_eq!(based(&noisy(&["go"])), Based::Single);
            assert_eq!(based(&noisy(&["go", "go-b"])), Based::Crowded);
            assert_eq!(based(&noisy(&["a", "b", "c"])), Based::Crowded);
        },
    );
    s.case(
        "sharedSeams: 一つのトランスパイラだけが書くデコレータは、返さない",
        || {
            let alone = material(
                unit(1, &["s1", "s2"]),
                vec![
                    seaming("s1", &["a.one"]),
                    seaming("s2", &["a.two"]),
                    seaming("s3", &[]),
                ],
            );
            assert_eq!(case(Config.shared_seams(&alone)), strings(&[]));
            assert_eq!(
                case(Config.shared_seams(&material(unit(1, &[]), vec![]))),
                strings(&[])
            );
        },
    );
    s.case(
        "sharedSeams: 一つのトランスパイラが、同じデコレータを二度書いても、二つに数えない",
        || {
            let twice = material(unit(1, &["s1"]), vec![seaming("s1", &["a.dec", "a.dec"])]);
            assert_eq!(case(Config.shared_seams(&twice)), strings(&[]));
        },
    );
    s.finish();
}

/// プラグイン `plugins/p` の `vocabulary` が `vocabulary` のときの、分類 `Paths` のケース。
fn paths_of(vocabulary: &[&str]) -> Paths {
    match classify_paths(&Config, &plugin("p", vocabulary, vec![])) {
        Ok(kind) => kind,
        Err(err) => panic!("vocabulary {vocabulary:?}: want a case, got {err}"),
    }
}

/// 分類 `Paths`: `vocabulary` のパスが、マニフェストのディレクトリの下を指すか。
#[test]
fn vocabulary_paths() {
    let mut s = Suite::new();
    s.case("vocabulary が空なら、Confined", || {
        assert_eq!(paths_of(&[]), Paths::Confined);
    });
    s.case(
        "ディレクトリの下を指すパスは、Confined: 途中で上に出ない .. と、. があっても",
        || {
            for path in [
                "v.hozo",
                "vocabulary/v.hozo",
                "sub/../vocabulary/v.hozo",
                "./vocabulary/v.hozo",
                "a/b/../../v.hozo",
                "a/./b/../v.hozo",
            ] {
                assert_eq!(paths_of(&[path]), Paths::Confined, "path: {path:?}");
            }
        },
    );
    s.case("空の文字列は、Straying", || {
        assert_eq!(paths_of(&[""]), Paths::Straying);
    });
    s.case("/ で始まるパスは、Straying", || {
        for path in ["/v.hozo", "/abs/vocabulary/v.hozo"] {
            assert_eq!(paths_of(&[path]), Paths::Straying, "path: {path:?}");
        }
    });
    s.case(
        "たどって、ディレクトリより上に出るパスは、Straying",
        || {
            for path in [
                "../v.hozo",
                "../../outside.hozo",
                "../p/vocabulary/v.hozo",
                "sub/../../v.hozo",
                "a//../../v.hozo",
                "a/b//../../../v.hozo",
                "./../v.hozo",
            ] {
                assert_eq!(paths_of(&[path]), Paths::Straying, "path: {path:?}");
            }
        },
    );
    s.case(
        "途中で上に出れば、Straying: その後で、ディレクトリの名前に戻っても",
        || {
            // プラグインのディレクトリは plugins/p。上に出てから、p に入り直す。
            assert_eq!(paths_of(&["a/../../p/v.hozo"]), Paths::Straying);
        },
    );
    s.case(
        "どれか一つが、下を指さなければ、Straying: 並びの、どこにあっても",
        || {
            assert_eq!(
                paths_of(&["../v.hozo", "a.hozo", "b.hozo"]),
                Paths::Straying
            );
            assert_eq!(paths_of(&["a.hozo", "/v.hozo", "b.hozo"]), Paths::Straying);
            assert_eq!(paths_of(&["a.hozo", "b.hozo", ""]), Paths::Straying);
        },
    );
    s.case(
        "見るのは、vocabulary だけ: プラグインのディレクトリが深くても、同じ",
        || {
            let deep = |vocabulary: &[&str]| Manifest {
                plugin: "p".to_string(),
                name: "p".to_string(),
                protocol: None,
                dir: "vendor/hozo/p".to_string(),
                vocabulary: strings(vocabulary),
                transpilers: vec![transpiler("../t", &["../r", "/r", ""])],
                wasm: None,
                reads: vec![],
                contracts: vec![],
                coverage: false,
            };
            let kind = |m: &Manifest| match classify_paths(&Config, m) {
                Ok(kind) => kind,
                Err(err) => panic!("want a case, got {err}"),
            };
            assert_eq!(kind(&deep(&["spec/v.hozo"])), Paths::Confined);
            // 上に二つ出ても、vendor の下だが、マニフェストのディレクトリの外。
            assert_eq!(kind(&deep(&["../../v.hozo"])), Paths::Straying);
        },
    );
    s.finish();
}

/// 葉 `nearest`: プラグインごとに、`dirs` の順で、最初のディレクトリのマニフェスト。並びは、`manifests` の順。
#[test]
fn nearest_manifests() {
    let mut s = Suite::new();
    s.case("マニフェストがなければ、空", || {
        let got = Config.nearest(&strings(&["plugins"]), &vec![]);
        assert_eq!(paths(value(&got)), Vec::<&str>::new());
    });
    s.case(
        "名前の違うプラグインは、どれも残る",
        || {
            let manifests = vec![
                source("plugins/http/hozo-plugin.toml", ""),
                source("plugins/db/hozo-plugin.toml", ""),
            ];
            let got = Config.nearest(&strings(&["plugins"]), &manifests);
            assert_eq!(
                paths(value(&got)),
                vec![
                    "plugins/http/hozo-plugin.toml",
                    "plugins/db/hozo-plugin.toml"
                ]
            );
        },
    );
    s.case(
        "残るのは、渡した並びの順でなく、dirs の順で、最初のもの。中身も、そのファイルのもの",
        || {
            let manifests = vec![
                source("c/http/hozo-plugin.toml", "# c"),
                source("b/http/hozo-plugin.toml", "# b"),
                source("a/http/hozo-plugin.toml", "# a"),
            ];
            let got = Config.nearest(&strings(&["b", "a", "c"]), &manifests);
            assert_eq!(*value(&got), vec![source("b/http/hozo-plugin.toml", "# b")]);
        },
    );
    s.case(
        "並びは、dirs の順でなく、manifests の順",
        || {
            let manifests = vec![
                source("far/db/hozo-plugin.toml", ""),
                source("near/http/hozo-plugin.toml", ""),
                source("far/http/hozo-plugin.toml", ""),
                source("near/valid/hozo-plugin.toml", ""),
            ];
            let got = Config.nearest(&strings(&["near", "far"]), &manifests);
            assert_eq!(
                paths(value(&got)),
                vec![
                    "far/db/hozo-plugin.toml",
                    "near/http/hozo-plugin.toml",
                    "near/valid/hozo-plugin.toml"
                ]
            );
        },
    );
    s.case(
        "dirs にないディレクトリのものは、dirs のものより後。その中では、manifests の順で、最初のもの",
        || {
            let manifests = vec![
                source("/env/one/http/hozo-plugin.toml", "# one"),
                source("/env/two/db/hozo-plugin.toml", "# two"),
                source("/env/one/db/hozo-plugin.toml", "# one"),
                source("plugins/http/hozo-plugin.toml", "# inner"),
            ];
            let got = Config.nearest(&strings(&["plugins"]), &manifests);
            assert_eq!(
                *value(&got),
                vec![
                    source("/env/two/db/hozo-plugin.toml", "# two"),
                    source("plugins/http/hozo-plugin.toml", "# inner"),
                ]
            );
        },
    );
    s.case(
        "深いディレクトリでも、プラグインの名前は、マニフェストのあるディレクトリの名前",
        || {
            let manifests = vec![
                source("vendor/x/http/hozo-plugin.toml", "# x"),
                source("vendor/y/http/hozo-plugin.toml", "# y"),
                source("vendor/y/db/hozo-plugin.toml", "# db"),
            ];
            let got = Config.nearest(&strings(&["vendor/y", "vendor/x"]), &manifests);
            assert_eq!(
                paths(value(&got)),
                vec![
                    "vendor/y/http/hozo-plugin.toml",
                    "vendor/y/db/hozo-plugin.toml"
                ]
            );
        },
    );
    s.finish();
}

/// マニフェスト `plugins/<name>/hozo-plugin.toml`: 鍵 `name`（ディレクトリの名前）と `wasm` の後ろに、`content`。
fn written(name: &str, content: &str) -> SourceFile {
    source(
        &format!("plugins/{name}/hozo-plugin.toml"),
        &format!("name = \"{name}\"\nwasm = \"plugin.wasm\"\n{content}"),
    )
}

/// 葉 `manifest`: マニフェストを読む。
#[test]
fn manifests() {
    let mut s = Suite::new();
    s.case("TOML として読めなければ、ない", || {
        for content in [
            "vocabulary = [\n",
            "[[transpiler\n",
            "vocabulary = \n",
            "not toml\n",
        ] {
            let got = Config.manifest(&written("x", content));
            assert_eq!(*value(&got), None, "content: {content:?}");
        }
    });
    s.case("読む鍵の値の型が違えば、ない", || {
        for content in [
            "vocabulary = \"spec/x.hozo\"\n",
            "vocabulary = [\"spec/x.hozo\", 1]\n",
            "vocabulary = 5\n",
            "transpiler = \"go\"\n",
            "transpiler = [\"go\"]\n",
            "[transpiler]\nname = \"go\"\n",
            "[[transpiler]]\nname = 5\n",
            "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\nrequires = \"http\"\n",
            "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\nrequires = [\"http\", 1]\n",
            "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n[[transpiler]]\nname = 5\n",
            "[[transpiler]]\nname = \"go\"\nlanguage = 5\n",
            "[[transpiler]]\nname = \"go\"\nlanguage = [\"go\"]\n",
            "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\nseams = \"a.dec\"\n",
            "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\nseams = [\"a.dec\", 1]\n",
            "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\ninterprets = \"a.dec\"\n",
            "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\ninterprets = [1]\n",
            "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\nunsupported = \"a.dec\"\n",
            "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\nunsupported = [1]\n",
            "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n",
            "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n[[transpiler]]\nname = \"ts\"\nlanguage = \"go\"\n[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n",
        ] {
            let got = Config.manifest(&written("x", content));
            assert_eq!(*value(&got), None, "content: {content:?}");
        }
    });
    s.case(
        "なくした鍵も、表にない鍵: あれば、ない",
        || {
            for content in [
                "command = [\"old\"]\n",
                "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\nrequires_vocabulary = []\n",
            ] {
                let got = Config.manifest(&written("x", content));
                assert_eq!(*value(&got), None, "content: {content:?}");
            }
        },
    );
    s.case("[[transpiler]] に name がなければ、ない", || {
        for content in [
            "[[transpiler]]\nlanguage = \"go\"\n",
            "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n[[transpiler]]\nrequires = []\n",
        ] {
            let got = Config.manifest(&written("x", content));
            assert_eq!(*value(&got), None, "content: {content:?}");
        }
    });
    s.case(
        "seams、interprets、unsupported は、書いた順",
        || {
            let got = Config.manifest(&written(
                "go",
                "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\nseams = [\"b.s\", \"a.s\"]\ninterprets = [\"b.i\", \"a.i\"]\nunsupported = [\"b.u\", \"a.u\"]\n",
            ));
            let full = declaring("go", &["b.s", "a.s"], &["b.i", "a.i"], &["b.u", "a.u"]);
            assert_eq!(*value(&got), Some(running(plugin("go", &[], vec![full]))));
        },
    );
    s.case("空のマニフェストは、ない", || {
        let got = Config.manifest(&source("plugins/x/hozo-plugin.toml", ""));
        assert_eq!(*value(&got), None);
    });
    s.case(
        "語彙を配らず、トランスパイラも提供しないマニフェスト",
        || {
            let got = Config.manifest(&source("plugins/x/hozo-plugin.toml", "name = \"x\"\n"));
            assert_eq!(*value(&got), Some(plugin("x", &[], vec![])));
        },
    );
    s.case("語彙を配り、[read] を持つマニフェスト", || {
        let got = Config.manifest(&written(
            "http",
            "vocabulary = [\"spec/http.hozo\"]\ncontracts = [\"http.contracts\"]\n[read]\nnamespaces = [\"http\"]\n",
        ));
        let want = Manifest {
            reads: strings(&["http"]),
            contracts: strings(&["http.contracts"]),
            ..running(http())
        };
        assert_eq!(*value(&got), Some(want));
    });
    s.case(
        "requires、seams、interprets、unsupported がなければ、空",
        || {
            let got = Config.manifest(&written(
                "go",
                "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n",
            ));
            assert_eq!(*value(&got), Some(running(go())));
        },
    );
    s.case(
        "プラグインの名前は、ディレクトリの名前。鍵 name は、name に入る",
        || {
            let got = Config.manifest(&source(
                "plugins/web/hozo-plugin.toml",
                "name = \"http\"\nvocabulary = [\"spec/http.hozo\"]\n",
            ));
            let want = Manifest {
                plugin: "web".to_string(),
                name: "http".to_string(),
                protocol: None,
                dir: "plugins/web".to_string(),
                vocabulary: strings(&["spec/http.hozo"]),
                transpilers: vec![],
                wasm: None,
                reads: vec![],
                contracts: vec![],
                coverage: false,
            };
            assert_eq!(*value(&got), Some(want));
        },
    );
    s.case(
        "coverage は、[coverage] の enabled。鍵がなければ、偽",
        || {
            let read = |text: &str| {
                value(&Config.manifest(&written("x", text)))
                    .clone()
                    .unwrap()
                    .coverage
            };
            assert!(read("[coverage]\nenabled = true\n"));
            assert!(!read("[coverage]\nenabled = false\n"));
            assert!(!read("[coverage]\n"));
            assert!(!read(""));
        },
    );
    s.case(
        "読んだ protocol は、鍵の値。鍵がなければ、ない",
        || {
            let got = Config.manifest(&written("x", "protocol = \"0.7\"\n"));
            assert_eq!(
                value(&got).as_ref().unwrap().protocol.as_deref(),
                Some("0.7")
            );
            let got = Config.manifest(&written("x", ""));
            assert_eq!(value(&got).as_ref().unwrap().protocol, None);
        },
    );
    s.finish();
}

/// 葉 `mismatched`: 版が合うか。
#[test]
fn versions() {
    let mut s = Suite::new();
    let off = |protocol: Option<&str>, version: &str| {
        let got = Config.mismatched(&vec![versioned("p", protocol)], &version.to_string());
        !value(&got).is_empty()
    };
    s.case(
        "大きい版が 0 なら、小さい版が同じものだけが、合う",
        || {
            assert!(!off(Some("0.7"), "0.7"));
            assert!(off(Some("0.6"), "0.7"));
            assert!(off(Some("0.8"), "0.7"));
            assert!(off(Some("1.7"), "0.7"));
        },
    );
    s.case(
        "大きい版が 1 以上なら、大きい版が同じで、小さい版が以下のものが、合う",
        || {
            assert!(!off(Some("2.3"), "2.3"));
            assert!(!off(Some("2.0"), "2.3"));
            assert!(off(Some("2.4"), "2.3"));
            assert!(off(Some("1.3"), "2.3"));
            assert!(off(Some("3.0"), "2.3"));
            assert!(!off(Some("2.9"), "2.10"));
            assert!(off(Some("2.10"), "2.9"));
        },
    );
    s.case("版の綴りでない protocol は、合わない", || {
        for protocol in [
            "", "1", "1.", ".1", "1.2.3", "v1.2", "1.x", "+1.2", "1.+2", "1.-2", " 1.2",
        ] {
            assert!(off(Some(protocol), "1.2"), "{protocol:?}");
        }
        assert!(off(None, "1.2"));
    });
    s.case(
        "版は、数として比べる。64 ビットに収まらない数は、版の綴りでない",
        || {
            assert!(!off(Some("0.07"), "0.7"));
            assert!(!off(Some("00.7"), "0.7"));
            assert!(off(Some("0.70"), "0.7"));
            assert!(!off(
                Some("0.18446744073709551615"),
                "0.18446744073709551615"
            ));
            assert!(off(
                Some("0.18446744073709551616"),
                "0.18446744073709551616"
            ));
            assert!(off(Some("１.２"), "1.2"));
            assert!(off(Some("1.2 "), "1.2"));
        },
    );
    s.case(
        "版の綴りでない version には、どれも合わない",
        || {
            assert!(off(Some("1.2"), "1"));
            assert!(off(Some("x"), "x"));
        },
    );
    s.finish();
}

/// 葉 `used`、`required`、`plugin`: 入っているプラグインから、選ぶ。
#[test]
fn chosen_plugins() {
    let mut s = Suite::new();
    s.case(
        "used: 単位に書いた名前がなければ、空",
        || {
            let got = Config.used(&vec![], &installed());
            assert_eq!(names(value(&got)), Vec::<&str>::new());
        },
    );
    s.case(
        "used: 比べるのは、トランスパイラの名前で、プラグインの名前では、ない",
        || {
            let plugins = vec![plugin(
                "bundle",
                &[],
                vec![transpiler("ts", &[]), transpiler("ts-http", &[])],
            )];
            assert_eq!(
                names(value(&Config.used(&strings(&["ts-http"]), &plugins))),
                vec!["bundle"]
            );
            assert_eq!(
                names(value(&Config.used(&strings(&["bundle"]), &plugins))),
                Vec::<&str>::new()
            );
        },
    );
    s.case(
        "used: 並びは、transpilers の順でなく、plugins の順。二つのトランスパイラを書いたプラグインも、一度",
        || {
            let bundle = plugin(
                "bundle",
                &[],
                vec![transpiler("ts", &[]), transpiler("ts-http", &[])],
            );
            let plugins = vec![go_valid(), bundle, go()];
            let got = Config.used(&strings(&["go", "ts-http", "ts", "go-valid"]), &plugins);
            assert_eq!(names(value(&got)), vec!["go-valid", "bundle", "go"]);
        },
    );
    s.case(
        "required: 並びは、requires の順でなく、plugins の順",
        || {
            let plugins = vec![valid(), go_http(), http(), go_valid(), go()];
            let got = Config.required(&strings(&["go-http"]), &plugins);
            assert_eq!(names(value(&got)), vec!["http", "go-valid", "go"]);
        },
    );
    s.case(
        "used: トランスパイラを提供しないプラグインは、入らない",
        || {
            let got = Config.used(&strings(&["http", "valid"]), &installed());
            assert_eq!(names(value(&got)), Vec::<&str>::new());
        },
    );
    s.case(
        "required: requires の名前のうち、入っているプラグインだけ",
        || {
            let plugins = vec![go_http(), http()];
            let got = Config.required(&strings(&["go-http"]), &plugins);
            assert_eq!(names(value(&got)), vec!["http"]);
        },
    );
    s.case(
        "required: requires の名前と比べるのは、プラグインの名前で、トランスパイラの名前では、ない",
        || {
            let bundle = || plugin("bundle", &[], vec![transpiler("ts", &[])]);
            let by_transpiler = vec![
                bundle(),
                plugin("ts-http", &[], vec![transpiler("ts-http", &["ts"])]),
            ];
            assert_eq!(
                names(value(
                    &Config.required(&strings(&["ts-http"]), &by_transpiler)
                )),
                Vec::<&str>::new()
            );
            let by_plugin = vec![
                bundle(),
                plugin("ts-http", &[], vec![transpiler("ts-http", &["bundle"])]),
            ];
            assert_eq!(
                names(value(&Config.required(&strings(&["ts-http"]), &by_plugin))),
                vec!["bundle"]
            );
        },
    );
    s.case(
        "required: 単位に書いていないトランスパイラの requires は、見ない",
        || {
            let got = Config.required(&strings(&["go"]), &installed());
            assert_eq!(names(value(&got)), Vec::<&str>::new());
        },
    );
    s.case(
        "required: どのプラグインも提供しない名前は、飛ばす",
        || {
            let got = Config.required(&strings(&["nope", "go-valid"]), &installed());
            assert_eq!(names(value(&got)), vec!["valid", "go"]);
        },
    );
    s.case("plugin: 入っていなければ、ない", || {
        assert_eq!(
            *value(&Config.plugin(&"nope".to_string(), &installed())),
            None
        );
        assert_eq!(*value(&Config.plugin(&"http".to_string(), &vec![])), None);
    });
    s.case(
        "plugin: 比べるのは、プラグインの名前で、トランスパイラの名前では、ない",
        || {
            let plugins = vec![plugin("bundle", &[], vec![transpiler("ts", &[])])];
            assert_eq!(*value(&Config.plugin(&"ts".to_string(), &plugins)), None);
        },
    );
    s.finish();
}

/// 葉 `repeated`、`distinct`、`once`、`filesOf`、`inPathOrder`、`unread`、`unmatched`。
#[test]
fn sequences() {
    let mut s = Suite::new();
    s.case("repeated: 同じ名前がなければ、空", || {
        assert_eq!(
            *value(&Config.repeated(&strings(&["a", "b", "c"]))),
            strings(&[])
        );
        assert_eq!(*value(&Config.repeated(&vec![])), strings(&[]));
    });
    s.case(
        "repeated: 大文字と小文字の違う名前は、別の名前",
        || {
            assert_eq!(
                *value(&Config.repeated(&strings(&["http", "HTTP"]))),
                strings(&[])
            );
        },
    );
    s.case(
        "repeated: 三度あれば、二つ。並びは、書いた順",
        || {
            assert_eq!(
                *value(&Config.repeated(&strings(&["a", "b", "a", "b", "a"]))),
                strings(&["a", "b", "a"])
            );
        },
    );
    s.case(
        "distinct: 同じ名前がなければ、そのまま。空は、空",
        || {
            assert_eq!(
                *value(&Config.distinct(&strings(&["c", "a", "b"]))),
                strings(&["c", "a", "b"])
            );
            assert_eq!(*value(&Config.distinct(&vec![])), strings(&[]));
        },
    );
    s.case(
        "distinct: 大文字と小文字の違う名前は、別の名前",
        || {
            assert_eq!(
                *value(&Config.distinct(&strings(&["http", "HTTP", "http"]))),
                strings(&["http", "HTTP"])
            );
        },
    );
    s.case("unread: すべて読めていれば、空", || {
        let chosen = vec![supplied("db"), supplied("http")];
        let files = vec![
            source("hozo:plugin/http/spec/http.hozo", ""),
            source("hozo:plugin/db/spec/db.hozo", ""),
        ];
        assert_eq!(*value(&Config.unread(&chosen, &files)), vec![]);
        assert_eq!(*value(&Config.unread(&vec![], &vec![])), vec![]);
    });
    s.case(
        "unread: 一つも読めていなければ、選んだ並びのまま",
        || {
            let chosen = vec![supplied("valid"), supplied("db")];
            assert_eq!(*value(&Config.unread(&chosen, &vec![])), chosen);
        },
    );
    s.case(
        "unread: 比べるのは、パスで、場所では、ない",
        || {
            let chosen = vec![supplied("http")];
            let files = vec![source("plugins/http/spec/http.hozo", "")];
            assert_eq!(*value(&Config.unread(&chosen, &files)), chosen);
        },
    );
    s.case(
        "unmatched: どの glob にも、合ったファイルがあれば、空",
        || {
            let found = vec![
                imported("a/*.hozo", &["a/x.hozo"]),
                imported("b.hozo", &["b.hozo"]),
            ];
            assert_eq!(*value(&Config.unmatched(&found)), strings(&[]));
            assert_eq!(*value(&Config.unmatched(&vec![])), strings(&[]));
        },
    );
    s.case(
        "unmatched: 同じ glob を二度渡せば、二つ。並びは、渡した順",
        || {
            let found = vec![
                imported("z.hozo", &[]),
                imported("a.hozo", &[]),
                imported("z.hozo", &[]),
            ];
            assert_eq!(
                *value(&Config.unmatched(&found)),
                strings(&["z.hozo", "a.hozo", "z.hozo"])
            );
        },
    );
    s.case(
        "once: 同じプラグインがなければ、そのまま",
        || {
            let plugins = vec![valid(), go(), http()];
            assert_eq!(*value(&Config.once(&plugins)), plugins);
            assert_eq!(*value(&Config.once(&vec![])), vec![]);
        },
    );
    s.case(
        "filesOf: 語彙を配らないプラグインは、空",
        || {
            assert_eq!(*value(&Config.files_of(&go_http())), vec![]);
        },
    );
    s.case(
        "inPathOrder: 比べるのは、パスで、場所では、ない",
        || {
            let files = vec![
                vocabulary_file(
                    "a/z/spec/z.hozo",
                    "hozo:plugin/z/spec/z.hozo",
                    "a/z/hozo-plugin.toml",
                ),
                vocabulary_file(
                    "z/a/spec/a.hozo",
                    "hozo:plugin/a/spec/a.hozo",
                    "z/a/hozo-plugin.toml",
                ),
            ];
            let want = vec![files[1].clone(), files[0].clone()];
            assert_eq!(*value(&Config.in_path_order(&files)), want);
        },
    );
    s.case("inPathOrder: 空の並びは、空", || {
        assert_eq!(*value(&Config.in_path_order(&vec![])), vec![]);
    });
    s.finish();
}

/// 葉 `rings`、`faulty`、`blocked`、`readable` と、そのメッセージ。
#[test]
fn projects() {
    let rings = |reach: &Reach| value(&Config.rings(reach)).clone();
    let faulty = |reach: &Reach| value(&Config.faulty(reach)).clone();
    let stuck =
        |reach: &Reach, faults: &[&str]| value(&Config.blocked(reach, &strings(faults))).clone();
    let read =
        |reach: &Reach, faults: &[&str]| value(&Config.readable(reach, &strings(faults))).clone();
    let late = |reach: &Reach, faults: &[&str]| {
        value(&Config.newly_blocked(reach, &strings(faults))).clone()
    };
    let mut s = Suite::new();
    s.case(
        "rings: 読む側のプロジェクトが、Reach.projects に入っていても、道は、読む側で終わる",
        || {
            let through = reach(
                &["a"],
                vec![
                    opened("a", &["b"]),
                    opened("b", &["."]),
                    opened(".", &["a"]),
                ],
            );
            assert_eq!(rings(&through), vec![ring(&[".", "a", "b", "."])]);
        },
    );
    s.case(
        "faulty: 読む側のプロジェクトを通って、自分に届くプロジェクトも、当たる",
        || {
            let through = reach(&["a"], vec![opened("a", &["."]), opened(".", &["a"])]);
            assert_eq!(faulty(&through), strings(&["a", "."]));
        },
    );
    s.case(
        "readable: 読む側のプロジェクトは、渡さない",
        || {
            let through = reach(
                &["a", "fine"],
                vec![
                    opened("a", &["."]),
                    opened("fine", &[]),
                    opened(".", &["a", "fine"]),
                ],
            );
            assert_eq!(read(&through, &[]), vec![other("fine", true)]);
        },
    );
    s.case(
        "newlyBlocked: faults に届く相手のうち、葉 faulty のプロジェクトに届く相手は、返さない",
        || {
            let mixed = reach(
                &["early", "late", "fine"],
                vec![
                    opened("early", &["gone", "third"]),
                    opened("late", &["third"]),
                    opened("fine", &[]),
                    absent("gone"),
                    opened("third", &[]),
                ],
            );
            assert_eq!(late(&mixed, &["third"]), vec![blocked("late", "third")]);
            assert_eq!(late(&mixed, &["gone", "early"]), vec![]);
            assert_eq!(late(&mixed, &[]), vec![]);
            assert_eq!(
                late(&mixed, &["fine", "late"]),
                vec![blocked("late", "late"), blocked("fine", "fine")]
            );
        },
    );
    s.case("rings: 読む側に戻らなければ、空", || {
        assert_eq!(rings(&reach(&[], vec![])), vec![]);
        let apart = reach(
            &["a", "b"],
            vec![
                opened("a", &["b"]),
                opened("b", &["c"]),
                opened("c", &["b"]),
            ],
        );
        assert_eq!(rings(&apart), vec![]);
    });
    s.case(
        "rings: 相手が、読む側のプロジェクトなら、読む側を、二つ",
        || {
            assert_eq!(rings(&reach(&["."], vec![])), vec![ring(&[".", "."])]);
        },
    );
    s.case(
        "rings: 読む側のディレクトリは、Reach.own",
        || {
            let mut elsewhere = reach(&["root", "."], vec![opened(".", &["root"])]);
            elsewhere.own = "root".to_string();
            assert_eq!(
                rings(&elsewhere),
                vec![ring(&["root", "root"]), ring(&["root", ".", "root"])]
            );
        },
    );
    s.case("rings: 道は、最も短いもの", || {
        let far = reach(
            &["a"],
            vec![
                opened("a", &["b", "c"]),
                opened("b", &["d"]),
                opened("c", &["."]),
                opened("d", &["."]),
            ],
        );
        assert_eq!(rings(&far), vec![ring(&[".", "a", "c", "."])]);
    });
    s.case(
        "rings: 同じ長さの道は、reads の順で、先のもの",
        || {
            let twice = reach(
                &["a"],
                vec![
                    opened("a", &["c", "b"]),
                    opened("b", &["."]),
                    opened("c", &["."]),
                ],
            );
            assert_eq!(rings(&twice), vec![ring(&[".", "a", "c", "."])]);
        },
    );
    s.case(
        "rings: 直接の相手ごとに一つで、並びは、direct の順",
        || {
            let both = reach(
                &["b", "idle", "a"],
                vec![
                    opened("b", &["."]),
                    opened("idle", &[]),
                    opened("a", &["b"]),
                ],
            );
            assert_eq!(
                rings(&both),
                vec![ring(&[".", "b", "."]), ring(&[".", "a", "b", "."])]
            );
        },
    );
    s.case(
        "rings: 相手を通って、その相手に戻る道があっても、終わる",
        || {
            let looped = reach(&["a"], vec![opened("a", &["b"]), opened("b", &["a", "."])]);
            assert_eq!(rings(&looped), vec![ring(&[".", "a", "b", "."])]);
        },
    );
    s.case("faulty: どれにも当たらなければ、空", || {
        assert_eq!(faulty(&reach(&[], vec![])), strings(&[]));
        let sound = reach(&["a"], vec![opened("a", &["b", "."]), opened("b", &[])]);
        assert_eq!(faulty(&sound), strings(&[]));
    });
    s.case("faulty: hozo.toml がない", || {
        let missing = reach(&["a"], vec![opened("a", &["b"]), absent("b")]);
        assert_eq!(faulty(&missing), strings(&["b"]));
    });
    s.case("faulty: 設定を読むときに、診断がある", || {
        let mut misread = opened("a", &[]);
        misread.loaded = Some(settings(true));
        assert_eq!(faulty(&reach(&["a"], vec![misread])), strings(&["a"]));
    });
    s.case(
        "faulty: 仕様のファイルを選ぶときに、診断がある",
        || {
            let mut barren = opened("a", &[]);
            barren.diagnostics = settings(true).diagnostics;
            assert_eq!(faulty(&reach(&["a"], vec![barren])), strings(&["a"]));
        },
    );
    s.case(
        "faulty: 自分から、自分に届く。届くだけのプロジェクトは、当たらない",
        || {
            let looped = reach(
                &["a"],
                vec![
                    opened("a", &["b"]),
                    opened("b", &["c"]),
                    opened("c", &["b"]),
                ],
            );
            assert_eq!(faulty(&looped), strings(&["b", "c"]));
            let own = reach(&["a"], vec![opened("a", &["a"])]);
            assert_eq!(faulty(&own), strings(&["a"]));
        },
    );
    s.case(
        "faulty: 読む側に届くだけのプロジェクトは、当たらない",
        || {
            let through = reach(&["a"], vec![opened("a", &["."])]);
            assert_eq!(faulty(&through), strings(&[]));
        },
    );
    s.case("faulty: 並びは、Reach.projects の順", || {
        let many = reach(
            &["z", "m", "a"],
            vec![absent("z"), opened("m", &[]), absent("a")],
        );
        assert_eq!(faulty(&many), strings(&["z", "a"]));
    });
    s.case(
        "blocked: faults に、届くものがなければ、空",
        || {
            let sound = reach(
                &["a"],
                vec![opened("a", &["b"]), opened("b", &[]), opened("c", &[])],
            );
            assert_eq!(stuck(&sound, &[]), vec![]);
            assert_eq!(stuck(&sound, &["c", "nowhere"]), vec![]);
        },
    );
    s.case(
        "blocked: その相手が faults にあれば、at は、その相手",
        || {
            let near = reach(&["a"], vec![opened("a", &["b"]), opened("b", &[])]);
            assert_eq!(stuck(&near, &["b", "a"]), vec![blocked("a", "a")]);
        },
    );
    s.case("blocked: at は、最も近いもの", || {
        let far = reach(
            &["a"],
            vec![
                opened("a", &["b", "c"]),
                opened("b", &["d"]),
                opened("c", &[]),
                opened("d", &[]),
            ],
        );
        assert_eq!(stuck(&far, &["d", "c"]), vec![blocked("a", "c")]);
        assert_eq!(stuck(&far, &["d"]), vec![blocked("a", "d")]);
    });
    s.case(
        "blocked: 同じ近さなら、reads の順で、先のもの",
        || {
            let twice = reach(
                &["a"],
                vec![opened("a", &["c", "b"]), opened("b", &[]), opened("c", &[])],
            );
            assert_eq!(stuck(&twice, &["b", "c"]), vec![blocked("a", "c")]);
        },
    );
    s.case("blocked: 輪の上の相手は、返さない", || {
        let ringed = reach(&["a", "."], vec![opened("a", &[".", "b"]), absent("b")]);
        assert_eq!(stuck(&ringed, &["a", "b", "."]), vec![]);
    });
    s.case(
        "blocked: 直接の相手ごとに一つで、並びは、direct の順",
        || {
            let many = reach(
                &["z", "fine", "a"],
                vec![
                    opened("z", &["b"]),
                    opened("fine", &[]),
                    opened("a", &["b"]),
                    opened("b", &[]),
                ],
            );
            assert_eq!(
                stuck(&many, &["b"]),
                vec![blocked("z", "b"), blocked("a", "b")]
            );
        },
    );
    s.case(
        "readable: 輪の上の相手と、読めない相手は、渡さない",
        || {
            let mixed = reach(
                &["ring", "bad", "good"],
                vec![
                    opened("ring", &["."]),
                    opened("bad", &["gone"]),
                    opened("good", &[]),
                    absent("gone"),
                ],
            );
            assert_eq!(read(&mixed, &["gone"]), vec![other("good", true)]);
        },
    );
    s.case("readable: faults がなければ、輪の上にない相手と、そこから届くプロジェクトを、Reach.projects の順に渡す", || {
        let all = reach(
            &["b", "a"],
            vec![opened("b", &["t"]), opened("a", &["b"]), opened("t", &[]), opened("stray", &[])],
        );
        assert_eq!(
            read(&all, &[]),
            vec![other("b", true), other("a", true), other("t", false)]
        );
    });
    s.case(
        "readable: 読めない相手だけから届くプロジェクトは、渡さない",
        || {
            let split = reach(
                &["bad", "good"],
                vec![
                    opened("bad", &["lonely", "shared"]),
                    opened("good", &["shared"]),
                    opened("lonely", &[]),
                    opened("shared", &[]),
                ],
            );
            assert_eq!(
                read(&split, &["bad"]),
                vec![other("good", true), other("shared", false)]
            );
        },
    );
    s.case(
        "ringMessage: 輪の上のディレクトリを、輪の順に含む",
        || {
            let dirs = ring(&["root", "alpha", "beta", "root"]);
            let text = value(&Config.ring_message(&dirs)).clone();
            let at = |dir: &str| text.find(dir).unwrap_or_else(|| panic!("{text}"));
            let last = text.rfind("root").unwrap();
            assert!(
                at("root") < at("alpha") && at("alpha") < at("beta") && at("beta") < last,
                "message: {text}"
            );
        },
    );
    s.case(
        "blockedMessage: 相手と、読めない元のディレクトリを含む。読めない訳ごとに、文が違う",
        || {
            let mut misread = opened("misread", &[]);
            misread.loaded = Some(settings(true));
            let every = reach(
                &["alpha"],
                vec![
                    opened("alpha", &["gone", "misread", "looped", "plain", "/abs"]),
                    absent("gone"),
                    absent("/abs"),
                    misread,
                    opened("looped", &["looped"]),
                    opened("plain", &[]),
                ],
            );
            let mut texts = Vec::new();
            for at in ["gone", "misread", "looped", "plain", "/abs"] {
                let text = value(&Config.blocked_message(&blocked("alpha", at), &every)).clone();
                assert!(text.contains("alpha"), "message: {text}");
                assert!(text.contains(at), "message: {text}");
                texts.push(text.replace(at, ""));
            }
            texts.sort();
            texts.dedup();
            assert_eq!(texts.len(), 5);
        },
    );
    s.finish();
}
