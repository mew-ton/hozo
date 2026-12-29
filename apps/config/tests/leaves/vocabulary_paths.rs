use super::*;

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
pub(super) fn written(name: &str, content: &str) -> SourceFile {
    source(
        &format!("plugins/{name}/hozo-plugin.toml"),
        &format!("name = \"{name}\"\nwasm = \"plugin.wasm\"\n{content}"),
    )
}
