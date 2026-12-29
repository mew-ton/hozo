//! `Requirement.CONFIG_REQ14` のケース。

use super::*;

pub(super) fn config_req14(t: &mut Suite) {
    let reading = || loaded(&[], &[]);
    t.case(
        "どの glob にも、合ったファイルがあれば、診断はない",
        || {
            let found = [
                imported("shared/*.hozo", &["shared/a.hozo", "shared/b.hozo"]),
                imported("../types.hozo", &["../types.hozo"]),
            ];
            assert_eq!(barren(&reading(), &found), vec![]);
        },
    );
    t.case("glob がなければ、診断はない", || {
        assert_eq!(barren(&reading(), &[]), vec![]);
    });
    t.case(
        "見るのは、渡した imported だけ: Loaded.imports に書いた glob からは、診断を作らない",
        || {
            let mut written = reading();
            written.imports = strings(&["none/*.hozo", "gone.hozo"]);
            assert_eq!(barren(&written, &[]), vec![]);
            assert_eq!(
                barren(&written, &[imported("shared/*.hozo", &["shared/a.hozo"])]),
                vec![]
            );
        },
    );
    t.case(
        "合ったファイルのない glob は、CFG_REQ24 一つ。ファイルは、設定のファイル",
        || {
            let found = [
                imported("shared/*.hozo", &["shared/a.hozo"]),
                imported("none/*.hozo", &[]),
            ];
            assert_diagnostics(&barren(&reading(), &found), &[("CFG_REQ24", PATH)]);
        },
    );
    t.case(
        "glob ごとに一つ。同じ glob を二度渡せば、二つ",
        || {
            let found = [
                imported("none/*.hozo", &[]),
                imported("shared/*.hozo", &["shared/a.hozo"]),
                imported("gone.hozo", &[]),
                imported("none/*.hozo", &[]),
            ];
            assert_diagnostics(
                &barren(&reading(), &found),
                &[
                    ("CFG_REQ24", PATH),
                    ("CFG_REQ24", PATH),
                    ("CFG_REQ24", PATH),
                ],
            );
        },
    );
    t.case("並びは、渡した順", || {
        let found = [
            imported("z/*.hozo", &[]),
            imported("a/*.hozo", &[]),
            imported("m/*.hozo", &[]),
        ];
        let got = barren(&reading(), &found);
        assert_eq!(got.len(), 3);
        for (d, pattern) in got.iter().zip(["z/*.hozo", "a/*.hozo", "m/*.hozo"]) {
            assert!(
                d.message.contains(pattern),
                "message: {}, want {pattern}",
                d.message
            );
        }
    });
    t.case(
        "診断のファイルは、Loaded.file: 設定のファイルの名前を、決め打ちにしない",
        || {
            let mut elsewhere = reading();
            elsewhere.file = Some("elsewhere/settings.toml".to_string());
            assert_diagnostics(
                &barren(&elsewhere, &[imported("none/*.hozo", &[])]),
                &[("CFG_REQ24", "elsewhere/settings.toml")],
            );
        },
    );
}
