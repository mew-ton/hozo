//! `Requirement.CONFIG_REQ7` のケース。

use super::*;

pub(super) fn config_req7(t: &mut Suite) {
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
