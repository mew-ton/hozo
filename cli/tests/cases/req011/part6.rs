use super::*;

pub(super) fn cases(t: &mut Suite) {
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
