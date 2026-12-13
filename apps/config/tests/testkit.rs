//! 設定のツールの、葉と分類の、単体テスト（`spec/config.hozo`）。
//!
//! 生成した口（`hozo_config::generated::testkit`）の、葉ごとのケース（`LeafCases`）と、分類の例（`NamedExamples`）を実装する。
//! 期待する値は、葉と型の説明から、手で書く。口の例のほかの入力は、葉ごとのテストに置く。
//!
//! - 並びの順を、説明が決めていない葉（`nearest`、`used`、`required`）は、並べ替えてから比べる。
//! - メッセージの文面は、実装が決めるので、空でないことだけを確かめる。

use hozo_common::generated::SourceFile;
use hozo_config::generated::testkit::*;
use hozo_config::generated::{Leaves, Loaded, Manifest, Transpiler, VocabularyFile};
use hozo_config::Config;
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

/// プラグインの名前。並べ替えたもの。
fn names(plugins: &[Manifest]) -> Vec<&str> {
    let mut names: Vec<&str> = plugins.iter().map(|p| p.plugin.as_str()).collect();
    names.sort_unstable();
    names
}

/// ファイルのパス。並べ替えたもの。
fn paths(files: &[SourceFile]) -> Vec<&str> {
    let mut paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
    paths.sort_unstable();
    paths
}

fn vocabulary_file(location: &str, path: &str) -> VocabularyFile {
    VocabularyFile {
        location: location.to_string(),
        path: path.to_string(),
    }
}

fn not_empty() -> Then<String> {
    then(|got: &Got<String>| assert!(!value(got).is_empty(), "the message is empty"))
}

struct Cases;

impl LoadCases for Cases {
    fn ok(&self) -> LoadCase {
        let content = "[hozo]\nsources = [\"spec/**/*.hozo\"]\nplugin_dirs = [\"plugins\", \"vendor\"]\nvocabularies = [\"http\"]\n[[emit]]\ntranspilers = [\"go\", \"go-http\"]\n";
        LoadCase {
            file: Some(source("conf/hozo.toml", content)),
            then: then(|got: &Got<Loaded>| {
                assert_eq!(
                    *value(got),
                    Loaded {
                        file: Some("conf/hozo.toml".to_string()),
                        sources: strings(&["spec/**/*.hozo"]),
                        plugin_dirs: strings(&["plugins", "vendor"]),
                        vocabularies: strings(&["http"]),
                        transpilers: strings(&["go", "go-http"]),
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
                    vec!["far/db/hozo-plugin.toml", "near/http/hozo-plugin.toml"]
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
                assert_eq!(names(value(got)), vec!["go", "go-valid", "http"]);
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
                            "hozo:plugin/design/spec/prd.hozo"
                        ),
                        vocabulary_file(
                            "vendor/hozo/design/spec/adr.hozo",
                            "hozo:plugin/design/spec/adr.hozo"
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
            vocabulary_file("a/http/spec/http.hozo", "hozo:plugin/http/spec/http.hozo"),
            vocabulary_file("b/design/spec/prd.hozo", "hozo:plugin/design/spec/prd.hozo"),
            vocabulary_file("b/design/spec/adr.hozo", "hozo:plugin/design/spec/adr.hozo"),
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

/// 葉 `nearest`: プラグインごとに、`dirs` の順で、最初のディレクトリのマニフェスト。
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
                    "plugins/db/hozo-plugin.toml",
                    "plugins/http/hozo-plugin.toml"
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
                    "vendor/y/db/hozo-plugin.toml",
                    "vendor/y/http/hozo-plugin.toml"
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
            assert_eq!(names(value(&got)), vec!["go", "valid"]);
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

/// 葉 `repeated`、`once`、`filesOf`、`inPathOrder`。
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
                vocabulary_file("a/z/spec/z.hozo", "hozo:plugin/z/spec/z.hozo"),
                vocabulary_file("z/a/spec/a.hozo", "hozo:plugin/a/spec/a.hozo"),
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
