//! `Requirement.CLI_REQ11` のケース（残りは `req011b.rs`）。

use super::*;

pub(super) fn cli_req11(t: &mut Suite) {
    t.case(
        "設定のファイルがなければ、既定の sources に合うファイルを、中身と一緒に、解析に渡す",
        || {
            let p = Project::new();
            p.file("a.hozo", "namespace a {}\n")
                .file("sub/deep/b.hozo", "namespace b {}\n")
                .file("notes.txt", "x")
                .file("sub/a.hozo.bak", "x");
            let got = p.build(vec![]);
            assert_eq!(
                got.parsed,
                vec![vec![
                    source("a.hozo", "namespace a {}\n"),
                    source("sub/deep/b.hozo", "namespace b {}\n")
                ]],
                "{got:?}"
            );
            got.assert_passed("0 errors, 0 warnings\n");
        },
    );

    t.case(
        "既定の sources は、隠しディレクトリを除かない",
        || {
            let p = Project::new();
            p.file(".hidden/c.hozo", "")
                .file("a.hozo", "")
                .file("sub/.git/d.hozo", "");
            p.build(vec![])
                .assert_parsed_paths(&[".hidden/c.hozo", "a.hozo", "sub/.git/d.hozo"]);
        },
    );

    t.case(
        "設定の sources に合うファイルだけを、解析に渡す",
        || {
            let p = Project::new();
            p.file("hozo.toml", "[hozo]\nsources = [\"spec/**/*.hozo\"]\n")
                .file("spec/a.hozo", "")
                .file("spec/sub/b.hozo", "")
                .file("spec/sub/deep/c.hozo", "")
                .file("spec/readme.md", "")
                .file("other/d.hozo", "")
                .file("e.hozo", "");
            let got = p.build(vec![]);
            got.assert_parsed_paths(&["spec/a.hozo", "spec/sub/b.hozo", "spec/sub/deep/c.hozo"]);
            got.assert_passed("0 errors, 0 warnings\n");
        },
    );

    t.case("glob の * は、/ を越えない", || {
        let p = Project::new();
        p.file(
            "hozo.toml",
            "[hozo]\nsources = [\"spec/*.hozo\", \"*/x-*.hozo\"]\n",
        )
        .file("spec/a.hozo", "")
        .file("spec/sub/b.hozo", "")
        .file("spec/sub/deep/c.hozo", "")
        .file("lib/x-1.hozo", "")
        .file("lib/more/x-2.hozo", "")
        .file("x-3.hozo", "");
        p.build(vec![])
            .assert_parsed_paths(&["lib/x-1.hozo", "spec/a.hozo"]);
    });

    t.case(
        "メタ文字のない決まったパスは、そのファイルに合う",
        || {
            let p = Project::new();
            p.file(
                "hozo.toml",
                "[hozo]\nsources = [\"spec/a.hozo\", \"spec/none.hozo\"]\n",
            )
            .file("spec/a.hozo", "")
            .file("spec/b.hozo", "");
            p.build(vec![]).assert_parsed_paths(&["spec/a.hozo"]);
        },
    );

    t.case("ファイルの並びは、glob の並びによらず、パスの辞書順で、二つの glob に合うファイルも一度だけ", || {
            let p = Project::new();
            p.file("hozo.toml", "[hozo]\nsources = [\"z/*.hozo\", \"**/*.hozo\", \"a/*.hozo\", \"a/z.hozo\"]\n")
                .file("z/1.hozo", "")
                .file("c.hozo", "")
                .file("a/z.hozo", "")
                .file("a.hozo", "")
                .file("a-b.hozo", "")
                .file("B.hozo", "")
                .file("a/10.hozo", "")
                .file("a/9.hozo", "");
            // 文字ごとの順: `B` < `a`、`-` < `.` < `/`、`1` < `9`
            p.build(vec![]).assert_parsed_paths(&["B.hozo", "a-b.hozo", "a.hozo", "a/10.hozo", "a/9.hozo", "a/z.hozo", "c.hozo", "z/1.hozo"]);
        });

    t.case(
        "sources に合うのは、普通のファイルだけ: ディレクトリは、合わない",
        || {
            let p = Project::new();
            p.dir("d.hozo")
                .file("d.hozo/inner.txt", "")
                .dir("empty.hozo")
                .file("a.hozo", "");
            p.build(vec![]).assert_parsed_paths(&["a.hozo"]);
        },
    );

    t.case("sources に合うのは、普通のファイルだけ: シンボリックリンクは、glob にも、決まったパスにも合わず、リンクのディレクトリの中には入らない", || {
            let p = Project::new();
            p.file("hozo.toml", "[hozo]\nsources = [\"**/*.hozo\", \"link.hozo\", \"linked/in.hozo\"]\n")
                .file("real.hozo", "")
                .file("target/in.hozo", "")
                .file("../outside/out.hozo", "");
            symlink(p.root.join("real.hozo"), p.root.join("link.hozo")).unwrap();
            symlink(p.root.join("target"), p.root.join("linked")).unwrap();
            symlink(p.top.join("outside"), p.root.join("away")).unwrap();
            p.build(vec![]).assert_parsed_paths(&["real.hozo", "target/in.hozo"]);
        });

    t.case(
        "作業ディレクトリの外のファイルは、読まない",
        || {
            let p = Project::new();
            p.file(
                "hozo.toml",
                "[hozo]\nsources = [\"../outside/*.hozo\", \"../*.hozo\", \"*.hozo\"]\n",
            )
            .file("../outside/out.hozo", "")
            .file("../top.hozo", "")
            .file("in.hozo", "");
            p.build(vec![]).assert_parsed_paths(&["in.hozo"]);
        },
    );

    t.case(
        "設定のファイルは、作業ディレクトリの hozo.toml だけ: 親のディレクトリは、探さない",
        || {
            let p = Project::new();
            p.file("../hozo.toml", "[hozo]\nsources = [\"only/*.hozo\"]\n")
                .file("a.hozo", "")
                .file("only/b.hozo", "");
            let got = p.build(vec![]);
            got.assert_parsed_paths(&["a.hozo", "only/b.hozo"]);
            got.assert_passed("0 errors, 0 warnings\n");
        },
    );

    t.case("単位の out の下は、除かず、plugin_dirs の下は、除く", || {
            let p = Project::new();
            p.file("hozo.toml", "[hozo]\nplugin_dirs = [\"plugins\"]\n\n[[emit]]\nnamespace = \"a\"\ntranspilers = [\"rust\"]\nout = \"gen\"\n")
                .file("a.hozo", "")
                .file("gen/g.hozo", "")
                .manifest("plugins/p/hozo-plugin.toml", "[[transpiler]]\nname = \"rust\"\nlanguage = \"go\"\n")
                .file("plugins/p/spec/p.hozo", "")
                .file("plugins/top.hozo", "");
            let got = p.build(vec![]);
            got.assert_parsed_paths(&["a.hozo", "gen/g.hozo"]);
            got.assert_passed("0 errors, 0 warnings\n");
        });

    t.case(
        "plugin_dirs を書かなければ、何も除かない",
        || {
            let p = Project::new();
            p.file("hozo.toml", "[hozo]\nsources = [\"**/*.hozo\"]\n")
                .file("a.hozo", "")
                .file("plugins/p/spec/p.hozo", "");
            p.build(vec![])
                .assert_parsed_paths(&["a.hozo", "plugins/p/spec/p.hozo"]);
        },
    );

    t.case(
            "除くのは、plugin_dirs のディレクトリの下だけ: 名前が、そのディレクトリの名前で始まるだけのものと、別の所の、同じ名前のディレクトリは、除かない",
            || {
                let p = Project::new();
                p.file("hozo.toml", "[hozo]\nplugin_dirs = [\"plugins\"]\n")
                    .file("plugins/p/spec/p.hozo", "")
                    .file("plugins-more/q.hozo", "")
                    .file("plugins.hozo", "")
                    .file("sub/plugins/r.hozo", "");
                p.build(vec![]).assert_parsed_paths(&[
                    "plugins-more/q.hozo",
                    "plugins.hozo",
                    "sub/plugins/r.hozo",
                ]);
            },
        );

    t.case(
        "plugin_dirs が二つあれば、どちらの下も除く。深いディレクトリも、書いたとおりに除く",
        || {
            let p = Project::new();
            p.file(
                "hozo.toml",
                "[hozo]\nplugin_dirs = [\"plugins\", \"vendor/hozo\"]\n",
            )
            .file("a.hozo", "")
            .file("plugins/p/spec/p.hozo", "")
            .file("vendor/hozo/q/spec/q.hozo", "")
            .file("vendor/other/r.hozo", "");
            p.build(vec![])
                .assert_parsed_paths(&["a.hozo", "vendor/other/r.hozo"]);
        },
    );

    t.case(
            "vocabularies に書いたプラグインの語彙のファイルを、hozo:plugin/ のパスと、中身で、解析の、語彙の引数に渡す",
            || {
                let p = Project::new();
                p.file("hozo.toml", &reading(&["http"]))
                    .file("a.hozo", "namespace a {}\n")
                    .manifest("plugins/http/hozo-plugin.toml", SUPPLYING)
                    .file("plugins/http/spec/v.hozo", "namespace http {}\n");
                let got = p.build(vec![]);
                assert_eq!(
                    got.parsed,
                    vec![vec![source("a.hozo", "namespace a {}\n")]],
                    "{got:?}"
                );
                got.assert_vocabulary(&[("hozo:plugin/http/spec/v.hozo", "namespace http {}\n")]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );

    t.case(
            "単位の transpilers に書いたトランスパイラを提供するプラグインの語彙のファイルも、渡す",
            || {
                let p = Project::new();
                p.file("hozo.toml", "[hozo]\nplugin_dirs = [\"plugins\"]\n\n[[emit]]\nnamespace = \"a\"\ntranspilers = [\"go\"]\nout = \"gen\"\n")
                    .manifest("plugins/golang/hozo-plugin.toml", GO)
                    .file("plugins/golang/spec/v.hozo", "namespace go {}\n");
                let got = p.build(vec![]);
                got.assert_vocabulary(&[("hozo:plugin/golang/spec/v.hozo", "namespace go {}\n")]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );

    t.case(
            "リンターに渡す出力の単位: 使える単位ごとの、namespace、in に合うファイル、対応しないデコレータと、語彙のファイルのパス、設定が解釈するデコレータ",
            || {
                let p = Project::new();
                p.file("hozo.toml", "[hozo]\nplugin_dirs = [\"plugins\"]\n\n[[emit]]\nnamespace = \"a\"\ntranspilers = [\"go\"]\nout = \"gen/a\"\nin = [\"api/*.hozo\", \"./z.hozo\"]\n\n[[emit]]\nnamespace = \"b\"\ntranspilers = [\"go\"]\nout = \"gen/b\"\n\n[[emit]]\nnamespace = \"a\"\ntranspilers = [\"go\"]\n")
                    .manifest("plugins/golang/hozo-plugin.toml", "vocabulary = [\"spec/v.hozo\"]\n[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\nseams = [\"go.seam\"]\ninterprets = [\"go.read\"]\nunsupported = [\"go.old\"]\n")
                    .file("plugins/golang/spec/v.hozo", "namespace go {}\n")
                    .file("a.hozo", "")
                    .file("api/b.hozo", "")
                    .file("api/deep/c.hozo", "")
                    .file("z.hozo", "");
                let got = p.build(vec![]);
                let target = |namespace: &str, files: &[&str]| Target {
                    namespace: namespace.to_string(),
                    files: files.iter().map(ToString::to_string).collect(),
                    unsupported: vec!["go.old".to_string()],
                };
                got.assert_emitting(&Emitting {
                    targets: vec![
                        target("a", &["api/b.hozo", "z.hozo"]),
                        target("b", &["a.hozo", "api/b.hozo", "api/deep/c.hozo", "z.hozo"]),
                    ],
                    shared: vec!["hozo:plugin/golang/spec/v.hozo".to_string()],
                    interpreted: vec!["go.read".to_string(), "go.seam".to_string()],
                });
                // 使わない単位（3 番目）の診断だけ。
                got.assert_misconfigured(&["hozo.toml: error[CFG_REQ5]: "], "1 error, 0 warnings");
            },
        );

    t.case(
        "単位がなければ、リンターに渡す出力の単位は、空",
        || {
            let p = Project::new();
            p.file("a.hozo", "");
            p.build(vec![]).assert_emitting(&Emitting {
                targets: vec![],
                shared: vec![],
                interpreted: vec![],
            });
        },
    );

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
    super::req011b::rest(t);
}
