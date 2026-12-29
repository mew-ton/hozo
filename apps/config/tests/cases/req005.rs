//! `Requirement.CONFIG_REQ5` のケース。

use super::*;

pub(super) fn config_req5(t: &mut Suite) {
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
            &format!("vocabularies が文字列の配列でなければ、診断を一つ返し、値は、空: {value}"),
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
