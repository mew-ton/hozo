//! 設定のツールの、葉と分類の、単体テスト（`spec/config.hozo`）。
//!
//! 生成した口（`hozo_config::generated::testkit`）の、葉ごとのケース（`LeafCases`）と、分類の例（`NamedExamples`）を実装する。
//! 期待する値は、葉と型の説明から、手で書く。口の例のほかの入力は、葉ごとのテストに置く。
//!
//! - メッセージの文面は、実装が決めるので、空でないことだけを確かめる。

use hozo_common::generated::SourceFile;
use hozo_config::generated::testkit::*;
use hozo_config::generated::{
    classify_paths, Blocked, Imported, Leaves, Loaded, Manifest, Opened, Other, Paths, Reach, Ring,
    Transpiler, VocabularyFile,
};
use hozo_config::Config;
use hozo_lint::generated::{Level, Limits, Setting};
use hozo_runtime::testing::Suite;
use hozo_runtime::Error;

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

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(ToString::to_string).collect()
}

fn source(path: &str, content: &str) -> SourceFile {
    SourceFile {
        path: path.to_string(),
        content: content.to_string(),
    }
}

/// トランスパイラ: 名前と、`requires`。
fn transpiler(name: &str, requires: &[&str]) -> Transpiler {
    Transpiler {
        name: name.to_string(),
        requires: strings(requires),
    }
}

/// 入っているプラグイン `plugins/<name>`: 配る語彙のファイルと、提供するトランスパイラ。
fn plugin(name: &str, vocabulary: &[&str], transpilers: Vec<Transpiler>) -> Manifest {
    Manifest {
        plugin: name.to_string(),
        dir: format!("plugins/{name}"),
        vocabulary: strings(vocabulary),
        transpilers,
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
        let content = "[hozo]\nsources = [\"spec/**/*.hozo\"]\nimports = [\"../shared/*.hozo\", \"types.hozo\"]\nprojects = [\"other\", \"../third\"]\nplugin_dirs = [\"plugins\", \"vendor\"]\nvocabularies = [\"http\"]\nmax_bindings = 8\nmax_nesting = 2\n[lint]\nunused-val = \"error\"\nnaming = \"off\"\n[[emit]]\ntranspilers = [\"go\", \"go-http\"]\n";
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
                        transpilers: strings(&["go", "go-http"]),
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
        let content = "name = \"other\"\nwasm = \"plugin.wasm\"\nvocabulary = [\"spec/b.hozo\", \"spec/a.hozo\"]\n[[transpiler]]\nname = \"go-http\"\nlanguage = \"go\"\nrequires = [\"go\", \"http\"]\n[[transpiler]]\nname = \"go-http-client\"\nrequires = []\n";
        ManifestCase {
            file: source("vendor/hozo/go-http/hozo-plugin.toml", content),
            then: then(|got: &Got<Option<Manifest>>| {
                assert_eq!(
                    *value(got),
                    Some(Manifest {
                        plugin: "go-http".to_string(),
                        dir: "vendor/hozo/go-http".to_string(),
                        vocabulary: strings(&["spec/b.hozo", "spec/a.hozo"]),
                        transpilers: vec![
                            transpiler("go-http", &["go", "http"]),
                            transpiler("go-http-client", &[]),
                        ],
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
                dir: "vendor/hozo/design".to_string(),
                vocabulary: strings(&["spec/prd.hozo", "spec/adr.hozo"]),
                transpilers: vec![],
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

impl LeafCases for Cases {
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
                dir: "vendor/hozo/p".to_string(),
                vocabulary: strings(vocabulary),
                transpilers: vec![transpiler("../t", &["../r", "/r", ""])],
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

/// 葉 `manifest`: マニフェストから、語彙を選ぶのに読む所。
#[test]
fn manifests() {
    let mut s = Suite::new();
    s.case("TOML として読めなければ、ない", || {
        for content in [
            "vocabulary = [\n",
            "[[transpiler\n",
            "name = \n",
            "not toml\n",
        ] {
            let got = Config.manifest(&source("plugins/x/hozo-plugin.toml", content));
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
            "[[transpiler]]\nname = \"go\"\nrequires = \"http\"\n",
            "[[transpiler]]\nname = \"go\"\nrequires = [\"http\", 1]\n",
            "[[transpiler]]\nname = \"go\"\n[[transpiler]]\nname = 5\n",
        ] {
            let got = Config.manifest(&source("plugins/x/hozo-plugin.toml", content));
            assert_eq!(*value(&got), None, "content: {content:?}");
        }
    });
    s.case("[[transpiler]] に name がなければ、ない", || {
        for content in [
            "[[transpiler]]\nlanguage = \"go\"\n",
            "[[transpiler]]\nname = \"go\"\n[[transpiler]]\nrequires = []\n",
        ] {
            let got = Config.manifest(&source("plugins/x/hozo-plugin.toml", content));
            assert_eq!(*value(&got), None, "content: {content:?}");
        }
    });
    s.case(
        "ほかの鍵は、読まず、確かめない: 型が違っても、知らない鍵があっても、読める",
        || {
            let got = Config.manifest(&source(
                "plugins/http/hozo-plugin.toml",
                "name = 5\nprotocol = [1]\nunknown = { a = 1 }\nvocabulary = [\"spec/http.hozo\"]\n",
            ));
            assert_eq!(*value(&got), Some(http()));
            let got = Config.manifest(&source(
                "plugins/go/hozo-plugin.toml",
                "[[transpiler]]\nname = \"go\"\nlanguage = 5\ninterprets = \"x\"\n",
            ));
            assert_eq!(*value(&got), Some(go()));
        },
    );
    s.case(
        "空のマニフェストは、読めて、どれも空",
        || {
            let got = Config.manifest(&source("plugins/x/hozo-plugin.toml", ""));
            assert_eq!(*value(&got), Some(plugin("x", &[], vec![])));
        },
    );
    s.case(
        "語彙を配らず、トランスパイラも提供しないマニフェスト",
        || {
            let got = Config.manifest(&source("plugins/x/hozo-plugin.toml", "name = \"x\"\n"));
            assert_eq!(*value(&got), Some(plugin("x", &[], vec![])));
        },
    );
    s.case("語彙だけを配るマニフェスト", || {
        let got = Config.manifest(&source(
            "plugins/http/hozo-plugin.toml",
            "name = \"http\"\nvocabulary = [\"spec/http.hozo\"]\ncontracts = [\"http.contracts\"]\n[read]\nnamespaces = [\"http\"]\n",
        ));
        assert_eq!(*value(&got), Some(http()));
    });
    s.case(
        "requires のないトランスパイラの requires は、空",
        || {
            let got = Config.manifest(&source(
                "plugins/go/hozo-plugin.toml",
                "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n",
            ));
            assert_eq!(*value(&got), Some(go()));
        },
    );
    s.case(
        "プラグインの名前は、ディレクトリの名前: 鍵 name では、ない",
        || {
            let got = Config.manifest(&source(
                "plugins/web/hozo-plugin.toml",
                "name = \"http\"\nvocabulary = [\"spec/http.hozo\"]\n",
            ));
            let want = Manifest {
                plugin: "web".to_string(),
                dir: "plugins/web".to_string(),
                vocabulary: strings(&["spec/http.hozo"]),
                transpilers: vec![],
            };
            assert_eq!(*value(&got), Some(want));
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
