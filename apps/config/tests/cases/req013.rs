//! `Requirement.CONFIG_REQ13` のケース。

use super::*;

pub(super) fn config_req13(t: &mut Suite) {
    t.case(
        "/ で始まる glob は、glob ごとに、診断 CFG_REQ3 で、imports に入れない",
        || {
            let got =
                load("[hozo]\nimports = [\"../s/*.hozo\", \"/abs/*.hozo\", \"/\", \"b.hozo\"]\n");
            assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH), ("CFG_REQ3", PATH)]);
            assert_eq!(got.imports, strings(&["../s/*.hozo", "b.hozo"]));
            for written in ["\"/abs/*.hozo\"", "\"/\""] {
                let named =
                    |d: &Diagnostic| d.message.contains(written) && d.message.contains("imports");
                assert_eq!(
                    got.diagnostics.iter().filter(|d| named(d)).count(),
                    1,
                    "{written}: {got:?}"
                );
            }
        },
    );
    t.case(
        "書いた並びが、そのまま imports になる",
        || {
            let got =
                load("[hozo]\nimports = [\"z/*.hozo\", \"../shared/a.hozo\", \"b/**/*.hozo\"]\n");
            assert_eq!(
                got.imports,
                strings(&["z/*.hozo", "../shared/a.hozo", "b/**/*.hozo"])
            );
            assert_eq!(got.diagnostics, vec![]);
        },
    );
    t.case(
        "同じ文字列を二度書いても、書いた並びのまま",
        || {
            let got = load("[hozo]\nimports = [\"a.hozo\", \"b.hozo\", \"a.hozo\"]\n");
            assert_eq!(got.imports, strings(&["a.hozo", "b.hozo", "a.hozo"]));
            assert_eq!(got.diagnostics, vec![]);
        },
    );
    t.case("鍵がなければ、空", || {
        for content in ["", "[hozo]\n", "[hozo]\nsources = [\"a.hozo\"]\n"] {
            let got = load(content);
            assert_eq!(got.imports, strings(&[]), "content: {content:?}");
            assert_eq!(got.diagnostics, vec![], "content: {content:?}");
        }
    });
    t.case("空の配列は、空", || {
        let got = load("[hozo]\nimports = []\n");
        assert_eq!(got.imports, strings(&[]));
        assert_eq!(got.diagnostics, vec![]);
    });
    for value in [
        "5",
        "\"a.hozo\"",
        "true",
        "{ a = \"b\" }",
        "[1]",
        "[\"shared/*.hozo\", 1]",
        "[[\"a\"]]",
    ] {
        t.case(
            &format!("imports が文字列の配列でなければ、診断を一つ返し、値は、空: {value}"),
            || {
                let got = load(&format!(
                    "[hozo]\nimports = {value}\nplugin_dirs = [\"p\"]\nsources = [\"a.hozo\"]\n"
                ));
                assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH)]);
                assert_eq!(got.imports, strings(&[]));
                assert_eq!(got.plugin_dirs, strings(&["p"]));
                assert_eq!(got.sources, strings(&["a.hozo"]));
            },
        );
    }
    t.case("ほかの表の鍵 imports は、読まない", || {
        let got = load("[lint]\n[options.other]\nimports = [\"b.hozo\"]\n");
        assert_eq!(got.imports, strings(&[]));
        assert_eq!(got.diagnostics, vec![]);
    });
    t.case("hozo がテーブルでないときも、空", || {
        let got = load("hozo = 1\n");
        assert_eq!(got.imports, strings(&[]));
        assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH)]);
    });
    t.case(
        "設定のファイルがないときと、TOML として読めないときも、空",
        || {
            assert_eq!(load_file(None).imports, strings(&[]));
            assert_eq!(
                load("[hozo\nimports = [\"a.hozo\"]\n").imports,
                strings(&[])
            );
        },
    );
}
