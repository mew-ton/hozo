use super::*;

pub(super) fn cases(t: &mut Suite) {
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
}
