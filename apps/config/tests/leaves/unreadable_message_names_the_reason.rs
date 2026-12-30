use super::*;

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
            transpilers: strings(&["go-http-server", "nope", "go"]),
            plugins: installed(),
            then: then(|got: &Got<Vec<Manifest>>| {
                assert_eq!(names(value(got)), vec!["go", "go-http-server"]);
            }),
        }
    }
}

impl RequiredCases for Cases {
    fn ok(&self) -> RequiredCase {
        RequiredCase {
            transpilers: strings(&["go-http-server"]),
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
