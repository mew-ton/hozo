//! `Requirement.CONFIG_REQ17` のケース。

use super::*;

pub(super) fn config_req17(t: &mut Suite) {
    t.case(
        "トップレベルの、知らない鍵は、鍵ごとに、診断 CFG_REQ3",
        || {
            let got = load("unknown = 1\n[server]\nx = 1\n");
            assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH), ("CFG_REQ3", PATH)]);
        },
    );
    t.case(
        "テーブル hozo の、知らない鍵は、鍵ごとに、診断 CFG_REQ3",
        || {
            let got = load("[hozo]\nroot = 5\nwatch = \"many\"\n");
            assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH), ("CFG_REQ3", PATH)]);
        },
    );
    t.case("書ける鍵だけなら、診断はない", || {
            let got = load("[hozo]\nsources = [\"a.hozo\"]\nimports = []\nprojects = []\nplugin_dirs = []\nvocabularies = []\nmax_bindings = 1\nmax_nesting = 1\n[lint]\nnaming = \"off\"\n[options.go]\n[[emit]]\nnamespace = \"a\"\n");
            assert_eq!(got.diagnostics, vec![]);
        });
    t.case(
        "知らない鍵があっても、書ける鍵の値は、読む",
        || {
            let got = load(
                "extra = true\n[hozo]\nroot = 1\nsources = [\"a.hozo\"]\nplugin_dirs = [\"p\"]\n",
            );
            assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH), ("CFG_REQ3", PATH)]);
            assert_eq!(got.sources, strings(&["a.hozo"]));
            assert_eq!(got.plugin_dirs, strings(&["p"]));
        },
    );
    t.case("[lint] の鍵は、確かめない", || {
        assert_eq!(load("[lint]\nno-such-rule = \"off\"\n").diagnostics, vec![]);
    });
}
