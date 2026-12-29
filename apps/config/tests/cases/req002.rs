//! `Requirement.CONFIG_REQ2` のケース。

use super::*;

pub(super) fn config_req2(t: &mut Suite) {
    drives::keys(t);
    t.case(
        "書いた並びが、そのまま sources になる",
        || {
            assert_accepted(
                "[hozo]\nsources = [\"z/*.hozo\", \"a/**/*.hozo\", \"m.hozo\"]\n",
                &["z/*.hozo", "a/**/*.hozo", "m.hozo"],
            );
        },
    );
    t.case(
            "/ で始まる glob は、glob ごとに、診断 CFG_REQ3 で、sources に入れない。残りが空でも、既定の値にしない",
            || {
                let got = load("[hozo]\nsources = [\"a/*.hozo\", \"/abs/*.hozo\", \"b.hozo\", \"//c\"]\n");
                assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH), ("CFG_REQ3", PATH)]);
                assert_eq!(got.sources, strings(&["a/*.hozo", "b.hozo"]));
                for written in ["\"/abs/*.hozo\"", "\"//c\""] {
                    let named = |d: &Diagnostic| d.message.contains(written) && d.message.contains("sources");
                    assert_eq!(got.diagnostics.iter().filter(|d| named(d)).count(), 1, "{written}: {got:?}");
                }
                let got = load("[hozo]\nsources = [\"/abs/*.hozo\"]\n");
                assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH)]);
                assert_eq!(got.sources, strings(&[]));
            },
        );
    t.case(
        "同じ文字列を二度書いても、書いた並びのまま",
        || {
            assert_accepted(
                "[hozo]\nsources = [\"a.hozo\", \"b.hozo\", \"a.hozo\"]\n",
                &["a.hozo", "b.hozo", "a.hozo"],
            );
        },
    );
    t.case("空の配列は、空の sources", || {
        assert_accepted("[hozo]\nsources = []\n", &[]);
    });
    t.case(
        "テーブル hozo は、どの書き方でもよい",
        || {
            assert_accepted("hozo = { sources = [\"x.hozo\"] }\n", &["x.hozo"]);
            assert_accepted("hozo.sources = [\"x.hozo\"]\n", &["x.hozo"]);
        },
    );
    t.case("テーブル hozo がなければ、既定の値", || {
        assert_accepted("", &["**/*.hozo"]);
        assert_accepted("# 何も書かない\n", &["**/*.hozo"]);
        assert_accepted("[[emit]]\nnamespace = \"a\"\n", &["**/*.hozo"]);
    });
    t.case("鍵 sources がなければ、既定の値", || {
        assert_accepted("[hozo]\n", &["**/*.hozo"]);
        assert_accepted("[hozo]\nplugin_dirs = [\"plugins\"]\n", &["**/*.hozo"]);
    });
    t.case(
        "ほかの鍵に誤りがあっても、sources は、読む",
        || {
            let got = load("unknown = 1\nemit = 3\n[hozo]\nsources = [\"a.hozo\"]\nnope = true\n");
            assert_eq!(got.sources, strings(&["a.hozo"]));
            assert_eq!(
                got.diagnostics.len(),
                3,
                "diagnostics: {:?}",
                got.diagnostics
            );
        },
    );
}
