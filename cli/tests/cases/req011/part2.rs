use super::*;

pub(super) fn cases(t: &mut Suite) {
    t.case(
            "in の glob に合うファイルがない単位（CFG_REQ11）と、namespace も、その子孫も、IR にない単位（CFG_REQ4）は、hozo.toml の診断で、終わり方は、設定の誤り。リンターの診断と、合わせる",
            || {
                let p = Project::new();
                p.file("hozo.toml", "[hozo]\nplugin_dirs = [\"plugins\"]\n\n[[emit]]\nnamespace = \"b\"\ntranspilers = [\"go\"]\nout = \"gen/b\"\nin = [\"api/*.hozo\"]\n\n[[emit]]\nnamespace = \"lost\"\ntranspilers = [\"go\"]\nout = \"gen/lost\"\n")
                    .manifest("plugins/golang/hozo-plugin.toml", "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n")
                    .file("a.hozo", "")
                    .file("api/deep/c.hozo", "");
                let linted = error("NS_REQ6", "リンターの誤り", Some("a.hozo"), at(1, 1));
                let got = p.build_linted(vec![], vec![linted]);
                got.assert_misconfigured(
                    &[
                        "a.hozo:1:1: error[NS_REQ6]: リンターの誤",
                        "hozo.toml: error[CFG_REQ11]: ",
                        "hozo.toml: error[CFG_REQ4]: ",
                    ],
                    "3 errors, 0 warnings",
                );
                assert_eq!(got.linted[0].3.targets[0].files, Vec::<String>::new());
            },
        );

    t.case(
            "in の glob: 畳むと空になるものと、glob として読めないものは、どのファイルにも合わない。./ と、a/.. は、畳む。imports の、作業ディレクトリの外のファイルにも、合う",
            || {
                let p = Project::new();
                let config = |globs: &str| {
                    format!("[hozo]\nimports = [\"../shared/*.hozo\"]\nplugin_dirs = [\"plugins\"]\n\n[[emit]]\nnamespace = \"a\"\ntranspilers = [\"go\"]\nout = \"gen\"\nin = [{globs}]\n")
                };
                p.manifest("plugins/golang/hozo-plugin.toml", "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n")
                    .file("a.hozo", "")
                    .file("api/b.hozo", "")
                    .file("../shared/s.hozo", "");
                let files = |globs: &str| -> Vec<String> {
                    p.file("hozo.toml", &config(globs));
                    let got = p.build(vec![]);
                    got.linted[0].3.targets[0].files.clone()
                };
                assert_eq!(files("\"[\", \".\", \"a/..\""), Vec::<String>::new());
                assert_eq!(files("\"./api/../a.hozo\""), ["a.hozo"]);
                assert_eq!(files("\"../shared/*.hozo\", \"api/**\""), ["../shared/s.hozo", "api/b.hozo"]);
                assert_eq!(files("\"*\""), ["a.hozo"]);
            },
        );

    t.case(
            "環境変数 HOZO_PLUGIN_PATH のディレクトリでも、プラグインを探す: 区切りは、OS の、パスの並びの区切りで、空の要素は、数えない。同じ名前のプラグインは、先に書いたディレクトリのもの",
            || {
                let p = Project::new();
                p.file("hozo.toml", "[hozo]\nvocabularies = [\"http\", \"db\"]\n")
                    .file("a.hozo", "")
                    .manifest("../one/http/hozo-plugin.toml", SUPPLYING)
                    .file("../one/http/spec/v.hozo", "h")
                    .manifest("../two/db/hozo-plugin.toml", SUPPLYING)
                    .file("../two/db/spec/v.hozo", "d")
                    .manifest("../two/http/hozo-plugin.toml", SUPPLYING)
                    .file("../two/http/spec/v.hozo", "later");
                let joined = std::env::join_paths(["", &p.outside("one"), "", &p.outside("two")]);
                p.plugin_path(joined.unwrap().to_str().unwrap());
                let got = p.build(vec![]);
                got.assert_vocabulary(&[
                    ("hozo:plugin/db/spec/v.hozo", "d"),
                    ("hozo:plugin/http/spec/v.hozo", "h"),
                ]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );

    t.case(
            "同じ名前のプラグインが、plugin_dirs と、環境変数のディレクトリにあれば、plugin_dirs のものを使う",
            || {
                let p = Project::new();
                p.file("hozo.toml", &reading(&["http"]))
                    .file("a.hozo", "")
                    .manifest("plugins/http/hozo-plugin.toml", SUPPLYING)
                    .file("plugins/http/spec/v.hozo", "inner")
                    .manifest("../env/http/hozo-plugin.toml", SUPPLYING)
                    .file("../env/http/spec/v.hozo", "outer");
                p.plugin_path(&p.outside("env"));
                let got = p.build(vec![]);
                got.assert_vocabulary(&[("hozo:plugin/http/spec/v.hozo", "inner")]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );

    t.case(
            "環境変数のディレクトリの下の、読めないマニフェストの診断は、パスが、環境変数に書いたとおりの綴りで始まる",
            || {
                let p = Project::new();
                p.file("hozo.toml", "[hozo]\n")
                    .file("a.hozo", "")
                    .manifest("../env/bad/hozo-plugin.toml", "vocabulary = [\n");
                let dir = p.outside("env");
                p.plugin_path(&dir);
                let got = p.build(vec![]);
                let line = format!("{dir}/bad/hozo-plugin.toml: error[MAN_REQ3]: ");
                got.assert_misconfigured(&[&line], "1 error, 0 warnings");
            },
        );

    t.case(
        "環境変数の相対パスのディレクトリは、作業ディレクトリから辿る",
        || {
            let p = Project::new();
            p.file("hozo.toml", "[hozo]\nvocabularies = [\"http\"]\n")
                .file("a.hozo", "")
                .manifest("../rel/http/hozo-plugin.toml", SUPPLYING)
                .file("../rel/http/spec/v.hozo", "h");
            p.plugin_path("../rel");
            let got = p.build(vec![]);
            got.assert_vocabulary(&[("hozo:plugin/http/spec/v.hozo", "h")]);
            got.assert_passed("0 errors, 0 warnings\n");
        },
    );

    t.case(
        "設定のファイルがなければ、環境変数のディレクトリでも、プラグインを探さない",
        || {
            let p = Project::new();
            p.file("a.hozo", "")
                .manifest("../env/bad/hozo-plugin.toml", "vocabulary = [\n");
            p.plugin_path(&p.outside("env"));
            p.build(vec![]).assert_passed("0 errors, 0 warnings\n");
        },
    );

    t.case(
        "入っているだけのプラグインの語彙のファイルは、渡さない",
        || {
            let p = Project::new();
            p.file("hozo.toml", &reading(&["http"]))
                .manifest("plugins/http/hozo-plugin.toml", SUPPLYING)
                .file("plugins/http/spec/v.hozo", "h")
                .manifest("plugins/db/hozo-plugin.toml", SUPPLYING)
                .file("plugins/db/spec/v.hozo", "d");
            let got = p.build(vec![]);
            got.assert_vocabulary(&[("hozo:plugin/http/spec/v.hozo", "h")]);
            got.assert_passed("0 errors, 0 warnings\n");
        },
    );

    t.case(
        "語彙を読まない設定でも、解析は、空の語彙の並びで呼ぶ",
        || {
            let p = Project::new();
            p.file("a.hozo", "")
                .manifest("plugins/http/hozo-plugin.toml", SUPPLYING)
                .file("plugins/http/spec/v.hozo", "h");
            let got = p.build(vec![]);
            got.assert_vocabulary(&[]);
            got.assert_passed("0 errors, 0 warnings\n");
        },
    );

    t.case(
            "語彙のファイルの並びは、設定のツールが選んだ順（パスの辞書順）: vocabularies に書いた順ではない",
            || {
                let p = Project::new();
                p.file("hozo.toml", &reading(&["web", "db"]))
                    .manifest(
                        "plugins/web/hozo-plugin.toml",
                        "vocabulary = [\"spec/z.hozo\", \"spec/a.hozo\"]\n",
                    )
                    .file("plugins/web/spec/z.hozo", "wz")
                    .file("plugins/web/spec/a.hozo", "wa")
                    .manifest("plugins/db/hozo-plugin.toml", SUPPLYING)
                    .file("plugins/db/spec/v.hozo", "d");
                p.build(vec![]).assert_vocabulary(&[
                    ("hozo:plugin/db/spec/v.hozo", "d"),
                    ("hozo:plugin/web/spec/a.hozo", "wa"),
                    ("hozo:plugin/web/spec/z.hozo", "wz"),
                ]);
            },
        );

    t.case(
            "場所にない語彙のファイルは、渡さず、マニフェストのファイルの MAN_REQ3 にする。ほかの語彙のファイルと、仕様のファイルは、解析に渡し、終わり方は、設定の誤り",
            || {
                let p = Project::new();
                p.file("hozo.toml", &reading(&["web"]))
                    .file("a.hozo", "")
                    .manifest(
                        "plugins/web/hozo-plugin.toml",
                        "vocabulary = [\"spec/gone.hozo\", \"spec/here.hozo\"]\n",
                    )
                    .file("plugins/web/spec/here.hozo", "w");
                let got = p.build(vec![]);
                got.assert_parsed_paths(&["a.hozo"]);
                got.assert_vocabulary(&[("hozo:plugin/web/spec/here.hozo", "w")]);
                got.assert_misconfigured(
                    &["plugins/web/hozo-plugin.toml: error[MAN_REQ3]: "],
                    "1 error, 0 warnings",
                );
            },
        );

    t.case(
        "場所にない語彙のファイルが、二つのプラグインにあれば、MAN_REQ3 は、ファイルごとに一つ",
        || {
            let p = Project::new();
            p.file("hozo.toml", &reading(&["web", "db"]))
                .manifest(
                    "plugins/web/hozo-plugin.toml",
                    "vocabulary = [\"spec/a.hozo\", \"spec/b.hozo\"]\n",
                )
                .manifest("plugins/db/hozo-plugin.toml", SUPPLYING);
            let got = p.build(vec![]);
            got.assert_vocabulary(&[]);
            got.assert_misconfigured(
                &[
                    "plugins/db/hozo-plugin.toml: error[MAN_REQ3]: ",
                    "plugins/web/hozo-plugin.toml: error[MAN_REQ3]: ",
                    "plugins/web/hozo-plugin.toml: error[MAN_REQ3]: ",
                ],
                "3 errors, 0 warnings",
            );
        },
    );

    t.case(
        "読めなかった語彙のファイルの診断も、解析の診断と合わせて、順序の鍵で並べる",
        || {
            let p = Project::new();
            p.file("hozo.toml", &reading(&["web"]))
                .file("a.hozo", "")
                .file("z.hozo", "")
                .manifest("plugins/web/hozo-plugin.toml", SUPPLYING);
            let got = p.build(vec![
                error("SYN_REQ3", "z の誤り", Some("z.hozo"), at(1, 1)),
                error("SYN_REQ3", "a の誤り", Some("a.hozo"), at(1, 1)),
            ]);
            got.assert_parsed_paths(&["a.hozo", "z.hozo"]);
            got.assert_misconfigured(
                &[
                    "a.hozo:1:1: error[SYN_REQ3]: a の誤",
                    "plugins/web/hozo-plugin.toml: error[MAN_REQ3]: ",
                    "z.hozo:1:1: error[SYN_REQ3]: z の誤",
                ],
                "3 errors, 0 warnings",
            );
        },
    );

    t.case(
            "plugin_dirs にも、環境変数にも書いていなければ、作業ディレクトリの plugins/ のプラグインは、入っていない",
            || {
                let p = Project::new();
                p.file("hozo.toml", "[hozo]\nvocabularies = [\"http\"]\n")
                    .manifest("plugins/http/hozo-plugin.toml", SUPPLYING)
                    .file("plugins/http/spec/v.hozo", "");
                let got = p.build(vec![]);
                got.assert_vocabulary(&[]);
                got.assert_parsed_paths(&["plugins/http/spec/v.hozo"]);
                got.assert_misconfigured(&["hozo.toml: error[CFG_REQ20]: "], "1 error, 0 warnings");
            },
        );

    t.case(
            "プラグインは、plugin_dirs のディレクトリの、直下のディレクトリ: もっと深い所のマニフェストは、プラグインにならない",
            || {
                let p = Project::new();
                p.file("hozo.toml", &reading(&["http"]))
                    .manifest("plugins/group/http/hozo-plugin.toml", SUPPLYING)
                    .file("plugins/group/http/spec/v.hozo", "");
                let got = p.build(vec![]);
                got.assert_vocabulary(&[]);
                got.assert_misconfigured(&["hozo.toml: error[CFG_REQ20]: "], "1 error, 0 warnings");
            },
        );
}
