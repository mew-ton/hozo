//! `Requirement.CLI_REQ11` のケースの残り。

use super::*;

pub(super) fn rest(t: &mut Suite) {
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

    t.case(
        "リンターの診断だけでも、結果になる: warning は、成功。error は、例外 CheckFailed",
        || {
            let p = Project::new();
            p.file("a.hozo", "");
            let got = p.build_linted(
                vec![],
                vec![warning("WIRE_REQ8", "規則", Some("a.hozo"), at(1, 1))],
            );
            got.assert_passed("a.hozo:1:1: warning[WIRE_REQ8]: 規則\n0 errors, 1 warning\n");
            let got = p.build_linted(
                vec![],
                vec![error("NS_REQ6", "規則", Some("a.hozo"), at(1, 1))],
            );
            got.assert_failed(1, "a.hozo:1:1: error[NS_REQ6]: 規則\n1 error, 0 warnings\n");
        },
    );

    t.case(
        "解析に誤りがあっても、リンターを呼ぶ",
        || {
            let p = Project::new();
            p.file("a.hozo", "");
            let got = p.build(vec![error("SYN_REQ3", "誤り", Some("a.hozo"), at(1, 1))]);
            got.assert_linted(DEFAULT_LIMITS, &[]);
        },
    );

    t.case(
            "設定に誤りがあっても、返った設定の値で、リンターを呼ぶ",
            || {
                let p = Project::new();
                p.file(
                    "hozo.toml",
                    "[hozo]\nmax_bindings = -1\nmax_nesting = 2\n[lint]\nnaming = \"silent\"\nunused-val = \"off\"\n",
                );
                let got = p.build(vec![]);
                got.assert_linted(
                    Limits {
                        max_bindings: 5,
                        max_nesting: 2,
                    },
                    &[setting("unused-val", Level::Off)],
                );
                got.assert_misconfigured(&[CONFIG_LINE, CONFIG_LINE], "2 errors, 0 warnings");
            },
        );

    t.case(
        "合うファイルがなくても、解析を呼ぶ",
        || {
            let p = Project::new();
            p.file("hozo.toml", "[hozo]\nsources = [\"spec/*.hozo\"]\n")
                .file("a.hozo", "");
            let got = p.build(vec![]);
            got.assert_parsed_paths(&[]);
            got.assert_passed("0 errors, 0 warnings\n");
        },
    );

    t.case("設定に誤りがあっても、返った設定（既定の sources）で、解析し、設定の診断と、解析の診断を合わせる", || {
            let p = Project::new();
            p.file("hozo.toml", BROKEN_TOML).file("a.hozo", "").file("z/z.hozo", "");
            let got = p.build(vec![
                error("SYN_REQ3", "z の誤り", Some("z/z.hozo"), at(1, 1)),
                error("SYN_REQ3", "a の誤り", Some("a.hozo"), at(1, 1)),
            ]);
            got.assert_parsed_paths(&["a.hozo", "z/z.hozo"]);
            assert_eq!((got.code, got.stdout.as_str()), (2, ""), "{got:?}");
            // ファイルの順は、パスの辞書順: a.hozo、hozo.toml、z/z.hozo
            let lines: Vec<&str> = got.stderr.split('\n').collect();
            assert_eq!(lines.len(), 5, "{got:?}");
            assert_eq!(lines[0], "a.hozo:1:1: error[SYN_REQ3]: a の誤り", "{got:?}");
            assert!(lines[1].starts_with(CONFIG_LINE) && lines[1].len() > CONFIG_LINE.len(), "{got:?}");
            assert_eq!(lines[2], "z/z.hozo:1:1: error[SYN_REQ3]: z の誤り", "{got:?}");
            assert_eq!(lines[3], "3 errors, 0 warnings", "{got:?}");
            assert_eq!(lines[4], "", "{got:?}");
        });

    t.case(
        "順序: ファイルのない診断が先頭で、次に、ファイルの、パスの辞書順",
        || {
            let p = Project::new();
            let got = p.build(vec![
                error("SYN_REQ3", "z", Some("z.hozo"), at(1, 1)),
                error("SYN_REQ3", "b/a", Some("b/a.hozo"), at(1, 1)),
                error("IO_REQ1", "ファイルのない診断", None, None),
                error("SYN_REQ3", "b", Some("b.hozo"), at(9, 9)),
                error("SYN_REQ3", "B", Some("B.hozo"), at(5, 5)),
            ]);
            got.assert_failed(
                1,
                "hozoc: error[IO_REQ1]: ファイルのない診断\n\
                 B.hozo:5:5: error[SYN_REQ3]: B\n\
                 b.hozo:9:9: error[SYN_REQ3]: b\n\
                 b/a.hozo:1:1: error[SYN_REQ3]: b/a\n\
                 z.hozo:1:1: error[SYN_REQ3]: z\n\
                 5 errors, 0 warnings\n",
            );
        },
    );

    t.case(
        "順序: 語彙のファイル（hozo: で始まる）は、ユーザーのファイルの後",
        || {
            let p = Project::new();
            let got = p.build(vec![
                error("SYN_REQ3", "語彙 b", Some("hozo:b/b.hozo"), at(1, 1)),
                error("SYN_REQ3", "語彙 a", Some("hozo:a/a.hozo"), at(1, 1)),
                error("SYN_REQ3", "z", Some("z.hozo"), at(1, 1)),
                error("SYN_REQ3", "a", Some("a.hozo"), at(1, 1)),
            ]);
            got.assert_failed(
                1,
                "a.hozo:1:1: error[SYN_REQ3]: a\n\
                 z.hozo:1:1: error[SYN_REQ3]: z\n\
                 hozo:a/a.hozo:1:1: error[SYN_REQ3]: 語彙 a\n\
                 hozo:b/b.hozo:1:1: error[SYN_REQ3]: 語彙 b\n\
                 4 errors, 0 warnings\n",
            );
        },
    );

    t.case(
        "順序: 同じファイルでは、位置のないものが先、次に、始まりの順（行、列は、数の順）",
        || {
            let p = Project::new();
            let got = p.build(vec![
                error("SYN_REQ1", "十行め", Some("f.hozo"), at(10, 1)),
                error("SYN_REQ1", "二行めの十列め", Some("f.hozo"), at(2, 10)),
                error("SYN_REQ9", "二行めの七列め", Some("f.hozo"), at(2, 7)),
                error("SYN_REQ9", "位置のない診断", Some("f.hozo"), None),
                error("SYN_REQ1", "前のファイル", Some("e.hozo"), at(99, 99)),
            ]);
            got.assert_failed(
                1,
                "e.hozo:99:99: error[SYN_REQ1]: 前のファイル\n\
                 f.hozo: error[SYN_REQ9]: 位置のない診断\n\
                 f.hozo:2:7: error[SYN_REQ9]: 二行めの七列め\n\
                 f.hozo:2:10: error[SYN_REQ1]: 二行めの十列め\n\
                 f.hozo:10:1: error[SYN_REQ1]: 十行め\n\
                 5 errors, 0 warnings\n",
            );
        },
    );

    t.case("順序: 同じ始まりでは、コードの辞書順、次に、メッセージの辞書順。終わりと、重さは、順に関わらない", || {
            let p = Project::new();
            let got = p.build(vec![
                error("SYN_REQ2", "b", Some("f.hozo"), span((3, 1), (3, 2))),
                warning("SYN_REQ2", "a", Some("f.hozo"), span((3, 1), (3, 9))),
                error("SYN_REQ2", "Z", Some("f.hozo"), span((3, 1), (3, 5))),
                error("SYN_REQ10", "z", Some("f.hozo"), span((3, 1), (4, 1))),
                error("TYPE_REQ1", "a", Some("f.hozo"), span((3, 1), (3, 2))),
                warning("RES_REQ1", "y", Some("f.hozo"), span((3, 1), (3, 3))),
            ]);
            // コードは、文字ごとの順: `RES_REQ1` < `SYN_REQ10` < `SYN_REQ2` < `TYPE_REQ1`。メッセージも: `Z` < `a` < `b`
            got.assert_failed(
                1,
                "f.hozo:3:1: warning[RES_REQ1]: y\n\
                 f.hozo:3:1: error[SYN_REQ10]: z\n\
                 f.hozo:3:1: error[SYN_REQ2]: Z\n\
                 f.hozo:3:1: warning[SYN_REQ2]: a\n\
                 f.hozo:3:1: error[SYN_REQ2]: b\n\
                 f.hozo:3:1: error[TYPE_REQ1]: a\n\
                 4 errors, 2 warnings\n",
            );
        });

    t.case(
        "glob の最後の要素が ** なら、その下の、すべてのファイルに合う",
        || {
            let p = Project::new();
            p.file("hozo.toml", "[hozo]\nsources = [\"spec/**\"]\n")
                .file("spec/a.hozo", "")
                .file("spec/x/b.txt", "")
                .file("spec/x/y/c.hozo", "")
                .file("spec/.d", "")
                .file("other/e.hozo", "")
                .file("spec.hozo", "");
            p.build(vec![]).assert_parsed_paths(&[
                "spec/.d",
                "spec/a.hozo",
                "spec/x/b.txt",
                "spec/x/y/c.hozo",
            ]);
        },
    );

    t.case(
        "glob は、照らす前に、./ と、余分な / と、a/.. を畳む",
        || {
            let p = Project::new();
            p.file(
                "hozo.toml",
                "[hozo]\nsources = [\"./spec//*.hozo\", \"x/../lib/./b.hozo\", \"./top.hozo\"]\n",
            )
            .file("spec/a.hozo", "")
            .file("lib/b.hozo", "")
            .file("lib/c.hozo", "")
            .file("top.hozo", "")
            .file("x/d.hozo", "");
            p.build(vec![])
                .assert_parsed_paths(&["lib/b.hozo", "spec/a.hozo", "top.hozo"]);
        },
    );

    t.case(
        "glob が ** だけなら、作業ディレクトリの下の、すべてのファイルに合う",
        || {
            let p = Project::new();
            p.file("hozo.toml", "[hozo]\nsources = [\"**\"]\n")
                .file("a.txt", "")
                .file("d/b", "");
            p.build(vec![])
                .assert_parsed_paths(&["a.txt", "d/b", "hozo.toml"]);
        },
    );

    t.case(
        "名前が . で始まるディレクトリも、メタ文字に合う（*/x.hozo は .hidden/x.hozo に合う）",
        || {
            let p = Project::new();
            p.file("hozo.toml", "[hozo]\nsources = [\"*/x.hozo\"]\n")
                .file(".hidden/x.hozo", "")
                .file("seen/x.hozo", "")
                .file("x.hozo", "");
            p.build(vec![])
                .assert_parsed_paths(&[".hidden/x.hozo", "seen/x.hozo"]);
        },
    );

    t.case(
        "名前が . で始まるファイルも、メタ文字に合う（*.hozo は .a.hozo に合う）",
        || {
            let p = Project::new();
            p.file("hozo.toml", "[hozo]\nsources = [\"*.hozo\", \"spec/*\"]\n")
                .file(".a.hozo", "")
                .file("a.hozo", "")
                .file(".hozo", "")
                .file("spec/.b", "")
                .file("spec/b", "");
            p.build(vec![])
                .assert_parsed_paths(&[".a.hozo", ".hozo", "a.hozo", "spec/.b", "spec/b"]);
        },
    );

    t.case(
        "名前が . で始まるファイルも、メタ文字 ? と […] に合う",
        || {
            let p = Project::new();
            p.file(
                "hozo.toml",
                "[hozo]\nsources = [\"?b.hozo\", \"[.c]d.hozo\"]\n",
            )
            .file(".b.hozo", "")
            .file("xb.hozo", "")
            .file("b.hozo", "")
            .file(".d.hozo", "")
            .file("cd.hozo", "")
            .file("xd.hozo", "");
            p.build(vec![])
                .assert_parsed_paths(&[".b.hozo", ".d.hozo", "cd.hozo", "xb.hozo"]);
        },
    );

    t.case("順序: 鍵がすべて同じで、重さだけが違う診断は、渡した順のまま", || {
            let e = || error("SYN_REQ3", "同じ", Some("f.hozo"), at(3, 1));
            let w = || warning("SYN_REQ3", "同じ", Some("f.hozo"), at(3, 1));
            Project::new().build(vec![e(), w()]).assert_failed(
                1,
                "f.hozo:3:1: error[SYN_REQ3]: 同じ\nf.hozo:3:1: warning[SYN_REQ3]: 同じ\n1 error, 1 warning\n",
            );
            Project::new().build(vec![w(), e()]).assert_failed(
                1,
                "f.hozo:3:1: warning[SYN_REQ3]: 同じ\nf.hozo:3:1: error[SYN_REQ3]: 同じ\n1 error, 1 warning\n",
            );
            Project::new().build(vec![w(), e(), w(), e(), e()]).assert_failed(
                1,
                "f.hozo:3:1: warning[SYN_REQ3]: 同じ\nf.hozo:3:1: error[SYN_REQ3]: 同じ\n\
                 f.hozo:3:1: warning[SYN_REQ3]: 同じ\nf.hozo:3:1: error[SYN_REQ3]: 同じ\n\
                 f.hozo:3:1: error[SYN_REQ3]: 同じ\n3 errors, 2 warnings\n",
            );
        });

    // text の行は、範囲の終わりを出さないので、終わりだけが違う二つは、行が同じになり、順が見えない。
    // 重さも違える: 終わりで並べる実装なら、どちらかの組で、順が入れ替わる。
    t.case("順序: 鍵がすべて同じで、範囲の終わり（と重さ）が違う診断は、渡した順のまま", || {
            let error_first = "f.hozo:3:1: error[SYN_REQ3]: 同じ\nf.hozo:3:1: warning[SYN_REQ3]: 同じ\n1 error, 1 warning\n";
            let warning_first = "f.hozo:3:1: warning[SYN_REQ3]: 同じ\nf.hozo:3:1: error[SYN_REQ3]: 同じ\n1 error, 1 warning\n";
            let short = span((3, 1), (3, 2));
            let long = span((3, 1), (4, 9));
            let e = |r: &Option<Range>| error("SYN_REQ3", "同じ", Some("f.hozo"), r.clone());
            let w = |r: &Option<Range>| warning("SYN_REQ3", "同じ", Some("f.hozo"), r.clone());
            Project::new().build(vec![e(&short), w(&long)]).assert_failed(1, error_first);
            Project::new().build(vec![e(&long), w(&short)]).assert_failed(1, error_first);
            Project::new().build(vec![w(&short), e(&long)]).assert_failed(1, warning_first);
            Project::new().build(vec![w(&long), e(&short)]).assert_failed(1, warning_first);
        });

    t.case(
        "順序: 鍵がすべて同じなら、設定の診断が、解析の診断より先",
        || {
            let p = Project::new();
            p.file("hozo.toml", BROKEN_TOML);
            // 設定の診断のメッセージ（文面は、仕様が決めていない）を、一度走らせて、表示から取る
            let alone = p.build(vec![]);
            let line = alone.stderr.split('\n').next().unwrap().to_string();
            assert!(
                line.starts_with(CONFIG_LINE) && line.len() > CONFIG_LINE.len(),
                "{alone:?}"
            );
            let message = &line[CONFIG_LINE.len()..];
            // 解析が、鍵（ファイル、位置なし、コード、メッセージ）の同じ warning を返す
            let got = p.build(vec![warning("CFG_REQ3", message, Some("hozo.toml"), None)]);
            got.assert_failed(
                2,
                &format!("{line}\nhozo.toml: warning[CFG_REQ3]: {message}\n1 error, 1 warning\n"),
            );
        },
    );

    t.case(
        "imports に合うファイルを、sources に合うファイルと合わせて、中身と一緒に、解析に渡す",
        || {
            let p = Project::new();
            p.file(
                "hozo.toml",
                "[hozo]\nsources = [\"a.hozo\"]\nimports = [\"shared/*.hozo\"]\n",
            )
            .file("a.hozo", "namespace a {}\n")
            .file("shared/types.hozo", "namespace a { model User {} }\n")
            .file("shared/notes.txt", "x")
            .file("other/b.hozo", "");
            let got = p.build(vec![]);
            assert_eq!(
                got.parsed,
                vec![vec![
                    source("a.hozo", "namespace a {}\n"),
                    source("shared/types.hozo", "namespace a { model User {} }\n")
                ]],
                "{got:?}"
            );
            got.assert_passed("0 errors, 0 warnings\n");
        },
    );

    t.case(
            "imports は、作業ディレクトリの外のファイルにも合う。パスは、../ で始まる相対パスで、並びは、パスの辞書順",
            || {
                let p = Project::new();
                p.file(
                    "hozo.toml",
                    "[hozo]\nsources = [\"*.hozo\"]\nimports = [\"../shared/*.hozo\", \"../top.hozo\"]\n",
                )
                .file("a.hozo", "")
                .file("../shared/types.hozo", "namespace t {}\n")
                .file("../shared/deep/no.hozo", "")
                .file("../top.hozo", "")
                .file("../other.hozo", "");
                let got = p.build(vec![]);
                assert_eq!(
                    got.parsed,
                    vec![vec![
                        source("../shared/types.hozo", "namespace t {}\n"),
                        source("../top.hozo", ""),
                        source("a.hozo", "")
                    ]],
                    "{got:?}"
                );
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );

    t.case(
            "sources と imports の両方に合うファイルと、imports の二つの glob に合うファイルは、一度だけ渡す",
            || {
                let p = Project::new();
                p.file(
                    "hozo.toml",
                    "[hozo]\nsources = [\"**/*.hozo\"]\nimports = [\"shared/*.hozo\", \"./shared/types.hozo\", \"../out/*.hozo\", \"../out/o.hozo\"]\n",
                )
                .file("a.hozo", "")
                .file("shared/types.hozo", "")
                .file("../out/o.hozo", "");
                let got = p.build(vec![]);
                got.assert_parsed_paths(&["../out/o.hozo", "a.hozo", "shared/types.hozo"]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );

    t.case(
        "imports の glob も、* は / を越えず、最後の要素の ** は、その下のすべてに合う",
        || {
            let p = Project::new();
            p.file(
                "hozo.toml",
                "[hozo]\nsources = []\nimports = [\"../one/*.hozo\", \"../all/**\"]\n",
            )
            .file("../one/a.hozo", "")
            .file("../one/sub/b.hozo", "")
            .file("../all/c.hozo", "")
            .file("../all/sub/deep/d.txt", "");
            p.build(vec![]).assert_parsed_paths(&[
                "../all/c.hozo",
                "../all/sub/deep/d.txt",
                "../one/a.hozo",
            ]);
        },
    );

    t.case(
            "imports に合うファイルからも、plugin_dirs の下は、除く",
            || {
                let p = Project::new();
                p.file(
                    "hozo.toml",
                    "[hozo]\nsources = []\nplugin_dirs = [\"../vendor\", \"plugins\"]\nimports = [\"../*/*.hozo\", \"*/*.hozo\"]\n",
                )
                .file("../vendor/v.hozo", "")
                .file("../kept/k.hozo", "")
                .file("plugins/w.hozo", "")
                .file("spec/s.hozo", "");
                let got = p.build(vec![]);
                got.assert_parsed_paths(&["../kept/k.hozo", "spec/s.hozo"]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );

    t.case(
            "どのファイルにも合わない imports の glob は、glob ごとに、設定のファイルの CFG_REQ24。ほかのファイルは、解析に渡す",
            || {
                let p = Project::new();
                p.file(
                    "hozo.toml",
                    "[hozo]\nsources = [\"a.hozo\"]\nimports = [\"none/*.hozo\", \"shared/*.hozo\", \"../gone.hozo\", \"missing/*.hozo\", \"a.hozo/*.hozo\", \"shared/[.hozo\"]\n",
                )
                .file("a.hozo", "")
                .file("shared/types.hozo", "")
                .dir("none");
                let got = p.build(vec![]);
                got.assert_parsed_paths(&["a.hozo", "shared/types.hozo"]);
                got.assert_misconfigured(
                    &[
                        "hozo.toml: error[CFG_REQ24]: ",
                        "hozo.toml: error[CFG_REQ24]: ",
                        "hozo.toml: error[CFG_REQ24]: ",
                        "hozo.toml: error[CFG_REQ24]: ",
                        "hozo.toml: error[CFG_REQ24]: ",
                    ],
                    "5 errors, 0 warnings",
                );
                assert!(got.stderr.contains("none/*.hozo"), "{got:?}");
                assert!(got.stderr.contains("../gone.hozo"), "{got:?}");
                // 歩く先のディレクトリがない glob、歩く先がファイルの glob、glob として読めない綴り。
                assert!(got.stderr.contains("missing/*.hozo"), "{got:?}");
                assert!(got.stderr.contains("a.hozo/*.hozo"), "{got:?}");
                assert!(got.stderr.contains("shared/[.hozo"), "{got:?}");
                assert_eq!(got.linted.len(), 1, "the linter must be called: {got:?}");
            },
        );

    t.case(
            "imports の、畳むと空になる glob は、どのファイルにも合わない。/ で始まる glob は、設定の診断（CFG_REQ3）で、照らさない",
            || {
                let p = Project::new();
                let absolute = p.root.join("a.hozo");
                p.file(
                    "hozo.toml",
                    &format!(
                        "[hozo]\nsources = []\nimports = [{:?}, \"././\", \"sub/..\"]\n",
                        absolute.to_str().unwrap()
                    ),
                )
                .file("a.hozo", "")
                .file("sub/b.hozo", "");
                let got = p.build(vec![]);
                got.assert_parsed_paths(&[]);
                got.assert_misconfigured(
                    &[
                        "hozo.toml: error[CFG_REQ24]: ",
                        "hozo.toml: error[CFG_REQ24]: ",
                        "hozo.toml: error[CFG_REQ3]: ",
                    ],
                    "3 errors, 0 warnings",
                );
                // メッセージの glob は、畳む前の、書いたとおりのもの。
                assert!(got.stderr.contains("././"), "{got:?}");
                assert!(got.stderr.contains("sub/.."), "{got:?}");
            },
        );

    t.case(
        "imports に合うのは、普通のファイルだけ: ディレクトリは、合わない",
        || {
            let p = Project::new();
            p.file(
                "hozo.toml",
                "[hozo]\nsources = []\nimports = [\"../shared/*\", \"../dir.hozo\"]\n",
            )
            .dir("../shared/sub.hozo")
            .dir("../dir.hozo")
            .file("../shared/t.hozo", "");
            let got = p.build(vec![]);
            got.assert_parsed_paths(&["../shared/t.hozo"]);
            got.assert_misconfigured(&["hozo.toml: error[CFG_REQ24]: "], "1 error, 0 warnings");
        },
    );

    t.case(
        "imports を書かなければ、sources に合うファイルだけで、診断は、足さない",
        || {
            let p = Project::new();
            p.file("hozo.toml", "[hozo]\nsources = [\"a.hozo\"]\n")
                .file("a.hozo", "")
                .file("../shared/types.hozo", "");
            let got = p.build(vec![]);
            got.assert_parsed_paths(&["a.hozo"]);
            got.assert_passed("0 errors, 0 warnings\n");
        },
    );

    t.case(
        "imports の glob の診断も、ほかの診断と合わせて、順序の鍵で並べる",
        || {
            let p = Project::new();
            p.file(
                "hozo.toml",
                "[hozo]\nsources = [\"a.hozo\"]\nimports = [\"none.hozo\"]\n",
            )
            .file("a.hozo", "");
            let got = p.build(vec![error(
                "SYN_REQ3",
                "読めない",
                Some("a.hozo"),
                at(1, 1),
            )]);
            assert_eq!(got.code, 2, "{got:?}");
            let lines: Vec<&str> = got.stderr.lines().collect();
            assert_eq!(lines.len(), 3, "{got:?}");
            assert_eq!(lines[0], "a.hozo:1:1: error[SYN_REQ3]: 読めない", "{got:?}");
            assert!(
                lines[1].starts_with("hozo.toml: error[CFG_REQ24]: "),
                "{got:?}"
            );
            assert_eq!(lines[2], "2 errors, 0 warnings", "{got:?}");
        },
    );

    t.case(
            "imports の glob は、メタ文字の後ろに、要素が続いてもよい。途中の ** は、0 個以上のディレクトリに合う",
            || {
                let p = Project::new();
                p.file(
                    "hozo.toml",
                    "[hozo]\nsources = []\nimports = [\"../pkgs/*/spec/*.hozo\", \"../deep/**/x.hozo\"]\n",
                )
                .file("../pkgs/a/spec/one.hozo", "")
                .file("../pkgs/b/spec/two.hozo", "")
                .file("../pkgs/b/spec/sub/no.hozo", "")
                .file("../pkgs/b/other/no.hozo", "")
                .file("../pkgs/no.hozo", "")
                .file("../deep/x.hozo", "")
                .file("../deep/m/n/x.hozo", "")
                .file("../deep/m/y.hozo", "");
                let got = p.build(vec![]);
                got.assert_parsed_paths(&[
                    "../deep/m/n/x.hozo",
                    "../deep/x.hozo",
                    "../pkgs/a/spec/one.hozo",
                    "../pkgs/b/spec/two.hozo",
                ]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );

    t.case(
            "imports の glob は、照らす前に、余分な / と、a/.. を畳む。パスは、畳んだ綴りから作る",
            || {
                let p = Project::new();
                p.file(
                    "hozo.toml",
                    "[hozo]\nsources = []\nimports = [\"x/../shared/*.hozo\", \"lib//t.hozo\", \"../out/./o.hozo\"]\n",
                )
                .file("shared/s.hozo", "")
                .file("lib/t.hozo", "")
                .file("../out/o.hozo", "");
                let got = p.build(vec![]);
                got.assert_parsed_paths(&["../out/o.hozo", "lib/t.hozo", "shared/s.hozo"]);
                got.assert_passed("0 errors, 0 warnings\n");
            },
        );

    t.case(
            "imports に合うのは、普通のファイルだけ: シンボリックリンクは、ファイルも、glob の途中のディレクトリも、合わない",
            || {
                    let p = Project::new();
                p.file(
                    "hozo.toml",
                    "[hozo]\nsources = []\nimports = [\"../linked/in.hozo\", \"../linked/*.hozo\", \"../real/*.hozo\", \"../real/alias.hozo\", \"../*/in.hozo\"]\n",
                )
                .file("../real/in.hozo", "");
                symlink(p.top.join("real"), p.top.join("linked")).unwrap();
                symlink(p.top.join("real/in.hozo"), p.top.join("real/alias.hozo")).unwrap();
                let got = p.build(vec![]);
                got.assert_parsed_paths(&["../real/in.hozo"]);
                got.assert_misconfigured(
                    &[
                        "hozo.toml: error[CFG_REQ24]: ",
                        "hozo.toml: error[CFG_REQ24]: ",
                        "hozo.toml: error[CFG_REQ24]: ",
                    ],
                    "3 errors, 0 warnings",
                );
                assert!(got.stderr.contains("../linked/in.hozo"), "{got:?}");
                assert!(got.stderr.contains("../linked/*.hozo"), "{got:?}");
                assert!(got.stderr.contains("../real/alias.hozo"), "{got:?}");
            },
        );
}
