use super::*;

pub(super) fn cases(t: &mut Suite) {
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
}
