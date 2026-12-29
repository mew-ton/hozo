use super::*;

pub(super) fn cases(t: &mut Suite) {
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
}
