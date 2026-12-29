//! `Requirement.CONFIG_REQ15` のケース。

use super::*;

pub(super) fn config_req15(t: &mut Suite) {
    t.case(
        "書いた並びが、そのまま projects になる",
        || {
            let got = load("[hozo]\nprojects = [\"z\", \"../shared\", \"b/c\"]\n");
            assert_eq!(got.projects, strings(&["z", "../shared", "b/c"]));
            assert_eq!(got.diagnostics, vec![]);
        },
    );
    t.case(
        "同じ文字列を二度書いても、書いた並びのまま",
        || {
            let got = load("[hozo]\nprojects = [\"a\", \"b\", \"a\"]\n");
            assert_eq!(got.projects, strings(&["a", "b", "a"]));
            assert_eq!(got.diagnostics, vec![]);
        },
    );
    t.case("鍵がなければ、空", || {
        for content in ["", "[hozo]\n", "[hozo]\nsources = [\"a.hozo\"]\n"] {
            let got = load(content);
            assert_eq!(got.projects, strings(&[]), "content: {content:?}");
            assert_eq!(got.diagnostics, vec![], "content: {content:?}");
        }
    });
    t.case("空の配列は、空", || {
        let got = load("[hozo]\nprojects = []\n");
        assert_eq!(got.projects, strings(&[]));
        assert_eq!(got.diagnostics, vec![]);
    });
    for value in [
        "5",
        "\"other\"",
        "true",
        "{ a = \"b\" }",
        "[1]",
        "[\"other\", 1]",
        "[[\"a\"]]",
    ] {
        t.case(
                &format!("projects が文字列の配列でなければ、診断を一つ返し、値は、空: {value}"),
                || {
                    let got = load(&format!(
                        "[hozo]\nprojects = {value}\nimports = [\"i.hozo\"]\nplugin_dirs = [\"p\"]\nsources = [\"a.hozo\"]\n"
                    ));
                    assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH)]);
                    assert_eq!(got.projects, strings(&[]));
                    assert_eq!(got.imports, strings(&["i.hozo"]));
                    assert_eq!(got.plugin_dirs, strings(&["p"]));
                    assert_eq!(got.sources, strings(&["a.hozo"]));
                },
            );
    }
    t.case("ほかの表の鍵 projects は、読まない", || {
        let got = load("[lint]\n[options.other]\nprojects = [\"b\"]\n");
        assert_eq!(got.projects, strings(&[]));
        assert_eq!(got.diagnostics, vec![]);
    });
    t.case("hozo がテーブルでないときも、空", || {
        let got = load("hozo = 1\n");
        assert_eq!(got.projects, strings(&[]));
        assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH)]);
    });
    t.case(
        "設定のファイルがないときと、TOML として読めないときも、空",
        || {
            assert_eq!(load_file(None).projects, strings(&[]));
            assert_eq!(load("[hozo\nprojects = [\"a\"]\n").projects, strings(&[]));
        },
    );
}
