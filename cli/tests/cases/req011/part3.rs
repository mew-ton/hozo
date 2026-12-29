use super::*;

pub(super) fn cases(t: &mut Suite) {
    for written in [
        "./plugins",
        "plugins/",
        "sub/../plugins",
        "./sub/.././plugins//",
    ] {
        t.case(
                &format!("plugin_dirs の、同じ場所を指す書き方は、どれも、同じ: {written}。その下は、仕様のファイルから除き、プラグインは、入っている"),
                || {
                    let p = Project::new();
                    p.file(
                        "hozo.toml",
                        &format!("[hozo]\nplugin_dirs = [\"{written}\"]\nvocabularies = [\"http\"]\n"),
                    )
                    .file("a.hozo", "")
                    .manifest("plugins/http/hozo-plugin.toml", SUPPLYING)
                    .file("plugins/http/spec/v.hozo", "v");
                    let got = p.build(vec![]);
                    got.assert_parsed_paths(&["a.hozo"]);
                    got.assert_vocabulary(&[("hozo:plugin/http/spec/v.hozo", "v")]);
                    got.assert_passed("0 errors, 0 warnings\n");
                },
            );
    }

    t.case(
            "頭が .. の plugin_dirs も、畳んだ綴りで比べる: imports の glob に合っても、その下は、仕様のファイルから除く",
            || {
                let p = Project::new();
                p.file(
                    "hozo.toml",
                    "[hozo]\nimports = [\"../ext/**/*.hozo\"]\nplugin_dirs = [\"./../ext/plugins/\"]\nvocabularies = [\"http\"]\n",
                )
                .file("a.hozo", "")
                .file("../ext/b.hozo", "")
                .manifest("../ext/plugins/http/hozo-plugin.toml", SUPPLYING)
                .file("../ext/plugins/http/spec/v.hozo", "v");
                let got = p.build(vec![]);
                got.assert_parsed_paths(&["../ext/b.hozo", "a.hozo"]);
                got.assert_vocabulary(&[("hozo:plugin/http/spec/v.hozo", "v")]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );

    t.case(
            "plugin_dirs の絶対パスは、hozo.toml の診断で、終わり方は、設定の誤り。その場所のプラグインは、入っていない",
            || {
                let p = Project::new();
                p.file("a.hozo", "")
                    .manifest("../ext/http/hozo-plugin.toml", SUPPLYING)
                    .file("../ext/http/spec/v.hozo", "v");
                let config = format!(
                    "[hozo]\nplugin_dirs = [\"{}\"]\nvocabularies = [\"http\"]\n",
                    p.outside("ext")
                );
                assert!(Path::new(&p.outside("ext")).is_absolute(), "{config}");
                p.file("hozo.toml", &config);
                let got = p.build(vec![]);
                got.assert_vocabulary(&[]);
                got.assert_misconfigured(
                    &["hozo.toml: error[CFG_REQ20]: ", "hozo.toml: error[CFG_REQ3]: "],
                    "2 errors, 0 warnings",
                );
            },
        );

    t.case(
        "マニフェストの vocabulary の、畳めるパスは、畳んだ場所を読み、畳んだパスで出す",
        || {
            let p = Project::new();
            p.file(
                "hozo.toml",
                "[hozo]\nplugin_dirs = [\"plugins\"]\nvocabularies = [\"http\"]\n",
            )
            .manifest(
                "plugins/http/hozo-plugin.toml",
                "vocabulary = [\"missing/../spec/./v.hozo\"]\n",
            )
            .file("plugins/http/spec/v.hozo", "v");
            let got = p.build(vec![]);
            got.assert_vocabulary(&[("hozo:plugin/http/spec/v.hozo", "v")]);
            got.assert_passed("0 errors, 0 warnings\n");
        },
    );

    t.case(
        "同じ名前のプラグインが、二つのディレクトリにあれば、plugin_dirs の順で、最初のもの",
        || {
            let p = Project::new();
            p.file(
                "hozo.toml",
                "[hozo]\nplugin_dirs = [\"near\", \"far\"]\nvocabularies = [\"http\"]\n",
            )
            .manifest("far/http/hozo-plugin.toml", SUPPLYING)
            .file("far/http/spec/v.hozo", "far")
            .manifest("near/http/hozo-plugin.toml", SUPPLYING)
            .file("near/http/spec/v.hozo", "near");
            let got = p.build(vec![]);
            got.assert_vocabulary(&[("hozo:plugin/http/spec/v.hozo", "near")]);
            got.assert_passed("0 errors, 0 warnings\n");
        },
    );

    t.case(
        "plugin_dirs の、二つ目のディレクトリだけにあるプラグインも、入っている",
        || {
            let p = Project::new();
            p.file(
                "hozo.toml",
                "[hozo]\nplugin_dirs = [\"near\", \"far\"]\nvocabularies = [\"db\", \"http\"]\n",
            )
            .manifest("near/http/hozo-plugin.toml", SUPPLYING)
            .file("near/http/spec/v.hozo", "near http")
            .manifest("far/db/hozo-plugin.toml", SUPPLYING)
            .file("far/db/spec/v.hozo", "far db");
            let got = p.build(vec![]);
            got.assert_vocabulary(&[
                ("hozo:plugin/db/spec/v.hozo", "far db"),
                ("hozo:plugin/http/spec/v.hozo", "near http"),
            ]);
            got.assert_passed("0 errors, 0 warnings\n");
        },
    );

    t.case(
            "語彙のパスが、プラグインのディレクトリの外を指すマニフェストは、MAN_REQ3 で、終わり方は、設定の誤り。外のファイルは、解析に渡さない。そのプラグインのトランスパイラは、入っていない（CFG_REQ7）",
            || {
                let p = Project::new();
                p.file("a.hozo", "")
                    .manifest(
                        "plugins/web/hozo-plugin.toml",
                        "vocabulary = [\"spec/in.hozo\", \"../../../outside/v.hozo\"]\n\n[[transpiler]]\nname = \"web\"\nlanguage = \"go\"\n",
                    )
                    .file("plugins/web/spec/in.hozo", "in")
                    .file("../outside/v.hozo", "out");
                let config = "[hozo]\nplugin_dirs = [\"plugins\"]\n\n[[emit]]\nnamespace = \"a\"\ntranspilers = [\"web\"]\nout = \"gen\"\n";
                p.file("hozo.toml", config);
                let got = p.build(vec![]);
                got.assert_parsed_paths(&["a.hozo"]);
                got.assert_vocabulary(&[]);
                got.assert_misconfigured(
                    &[
                        "hozo.toml: error[CFG_REQ7]: ",
                        "plugins/web/hozo-plugin.toml: error[MAN_REQ3]: ",
                    ],
                    "2 errors, 0 warnings",
                );
            },
        );

    t.case(
            "単位と、オプションの誤りは、hozo.toml の診断で、終わり方は、設定の誤り。仕様のファイルは、解析に渡す",
            || {
                let p = Project::new();
                p.file("a.hozo", "").manifest(
                    "plugins/p/hozo-plugin.toml",
                    "[[transpiler]]\nname = \"rust\"\nlanguage = \"go\"\n",
                );
                let config = "[hozo]\nplugin_dirs = [\"plugins\"]\n\n[options.idle]\n\n[[emit]]\nnamespace = \"a\"\ntranspilers = [\"rust\", \"nope\"]\nout = \"gen\"\n\n[[emit]]\nnamespace = \"a\"\ntranspilers = [\"rust\"]\n";
                p.file("hozo.toml", config);
                let got = p.build(vec![]);
                got.assert_parsed_paths(&["a.hozo"]);
                got.assert_misconfigured(
                    &[
                        "hozo.toml: error[CFG_REQ17]: ",
                        "hozo.toml: error[CFG_REQ5]: ",
                        "hozo.toml: error[CFG_REQ7]: ",
                    ],
                    "3 errors, 0 warnings",
                );
            },
        );

    t.case(
            "読めないマニフェストは、そのマニフェストのパス（plugin_dirs に書いたとおりのディレクトリから）の MAN_REQ3 で、終わり方は、設定の誤り",
            || {
                let p = Project::new();
                p.file("hozo.toml", &reading(&[]))
                    .file("a.hozo", "")
                    .manifest("plugins/bad/hozo-plugin.toml", "vocabulary = [\n");
                let got = p.build(vec![]);
                got.assert_parsed_paths(&["a.hozo"]);
                got.assert_misconfigured(
                    &["plugins/bad/hozo-plugin.toml: error[MAN_REQ3]: "],
                    "1 error, 0 warnings",
                );
            },
        );
    t.case(
        "設定の診断、語彙を選ぶときの診断、解析の診断を合わせて、順序の鍵で並べる",
        || {
            let p = Project::new();
            p.file(
                "hozo.toml",
                "[hozo]\nsources = 5\nplugin_dirs = [\"plugins\"]\nvocabularies = [\"none\"]\n",
            )
            .file("a.hozo", "")
            .file("z.hozo", "")
            .manifest("plugins/bad/hozo-plugin.toml", "vocabulary = [\n");
            let got = p.build(vec![
                error("SYN_REQ3", "z の誤り", Some("z.hozo"), at(1, 1)),
                error(
                    "SYN_REQ3",
                    "語彙の誤り",
                    Some("hozo:plugin/http/spec/v.hozo"),
                    at(1, 1),
                ),
                error("SYN_REQ3", "a の誤り", Some("a.hozo"), at(1, 1)),
            ]);
            // ファイルの順: a.hozo、hozo.toml、plugins/bad/hozo-plugin.toml、z.hozo、語彙のファイル。
            // hozo.toml の中は、コードの、バイトごとの順: CFG_REQ20、CFG_REQ3
            got.assert_misconfigured(
                &[
                    "a.hozo:1:1: error[SYN_REQ3]: a の誤",
                    "hozo.toml: error[CFG_REQ20]: ",
                    CONFIG_LINE,
                    "plugins/bad/hozo-plugin.toml: error[MAN_REQ3]: ",
                    "z.hozo:1:1: error[SYN_REQ3]: z の誤",
                    "hozo:plugin/http/spec/v.hozo:1:1: error[SYN_REQ3]: 語彙の誤",
                ],
                "6 errors, 0 warnings",
            );
        },
    );

    t.case(
        "設定のファイルがなければ、リンターに、解析が返した IR と、既定の上限と、空の設定を渡す",
        || {
            let p = Project::new();
            p.file("a.hozo", "");
            let got = p.build(vec![]);
            got.assert_linted(DEFAULT_LIMITS, &[]);
            got.assert_passed("0 errors, 0 warnings\n");
        },
    );

    t.case(
            "設定の max_bindings、max_nesting、[lint] を、リンターに渡す",
            || {
                let p = Project::new();
                p.file(
                    "hozo.toml",
                    "[hozo]\nmax_bindings = 8\nmax_nesting = 2\n[lint]\nunused-val = \"error\"\nnaming = \"off\"\n",
                );
                let got = p.build(vec![]);
                got.assert_linted(
                    Limits {
                        max_bindings: 8,
                        max_nesting: 2,
                    },
                    &[setting("naming", Level::Off), setting("unused-val", Level::Error)],
                );
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );

    t.case(
            "リンターの診断も、解析の診断と合わせて、順序の鍵で並べる",
            || {
                let p = Project::new();
                p.file("a.hozo", "").file("z.hozo", "");
                let got = p.build_linted(
                    vec![
                        error("SYN_REQ3", "z の誤り", Some("z.hozo"), at(1, 1)),
                        error("SYN_REQ3", "a の誤り", Some("a.hozo"), at(5, 1)),
                    ],
                    vec![
                        warning("WIRE_REQ8", "z の規則", Some("z.hozo"), at(1, 1)),
                        error("NS_REQ6", "a の規則", Some("a.hozo"), at(2, 1)),
                    ],
                );
                got.assert_failed(
                    1,
                    "a.hozo:2:1: error[NS_REQ6]: a の規則\na.hozo:5:1: error[SYN_REQ3]: a の誤り\nz.hozo:1:1: error[SYN_REQ3]: z の誤り\nz.hozo:1:1: warning[WIRE_REQ8]: z の規則\n3 errors, 1 warning\n",
                );
            },
        );
}
