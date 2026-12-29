//! `Requirement.CONFIG_REQ12` のケース。

use super::*;

pub(super) fn config_req12(t: &mut Suite) {
    t.case(
        "鍵と重さの組が、設定になる: 重さは三つ",
        || {
            assert_settings(
                "[lint]\nnaming = \"off\"\nnesting = \"warning\"\nunused-val = \"error\"\n",
                &[
                    setting("naming", Level::Off),
                    setting("nesting", Level::Warning),
                    setting("unused-val", Level::Error),
                ],
            );
        },
    );
    t.case("並びは、書いた順でなく、鍵のバイトの辞書順", || {
            assert_settings(
                "[lint]\nval-count = \"off\"\nnaming = \"error\"\nZ = \"off\"\nextra-read = \"off\"\n",
                &[
                    setting("Z", Level::Off),
                    setting("extra-read", Level::Off),
                    setting("naming", Level::Error),
                    setting("val-count", Level::Off),
                ],
            );
        });
    t.case(
        "テーブル lint がなければ、空。空のテーブルも、空",
        || {
            assert_settings("", &[]);
            assert_settings("[hozo]\nsources = [\"a.hozo\"]\n", &[]);
            assert_settings("[lint]\n", &[]);
        },
    );
    t.case(
        "ファイルがないときと、TOML として読めないときは、空",
        || {
            assert_eq!(load_file(None).settings, vec![]);
            assert_eq!(
                load("[lint]\nnaming = \"off\"\nnesting = \n").settings,
                vec![]
            );
        },
    );
    for value in ["1", "\"naming\"", "true", "[\"naming\"]"] {
        t.case(
            &format!("lint がテーブルでなければ、診断を一つ返し、空: {value}"),
            || {
                let got = load(&format!("lint = {value}\n[hozo]\nsources = [\"a.hozo\"]\n"));
                assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH)]);
                assert_eq!(got.settings, vec![]);
                assert_eq!(got.sources, strings(&["a.hozo"]));
            },
        );
    }
    t.case("テーブルの配列も、テーブルでない", || {
        let got = load("[[lint]]\nnaming = \"off\"\n");
        assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH)]);
        assert_eq!(got.settings, vec![]);
    });
    let wrong = [
        "\"silent\"",
        "\"Off\"",
        "\"\"",
        "1",
        "true",
        "[\"off\"]",
        "{ level = \"off\" }",
    ];
    for value in wrong {
        t.case(
            &format!("値が重さでない鍵は、診断を一つ返し、その鍵だけを入れない: {value}"),
            || {
                let got = load(&format!(
                    "[lint]\nnaming = {value}\nunused-val = \"error\"\n"
                ));
                assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH)]);
                assert_eq!(got.settings, vec![setting("unused-val", Level::Error)]);
            },
        );
    }
    t.case(
        "値が重さでない鍵が二つあれば、診断は二つ",
        || {
            let got = load("[lint]\nnaming = 1\nnesting = \"on\"\n");
            assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH), ("CFG_REQ3", PATH)]);
            assert_eq!(got.settings, vec![]);
        },
    );
    t.case(
        "どの規則の鍵でもない鍵も、入れ、診断にしない",
        || {
            assert_settings(
                "[lint]\nunsed-val = \"off\"\nWIRE_REQ8 = \"error\"\n",
                &[
                    setting("WIRE_REQ8", Level::Error),
                    setting("unsed-val", Level::Off),
                ],
            );
        },
    );
    t.case(
        "hozo がテーブルでないときも、lint は、読む",
        || {
            let got = load("hozo = 1\n[lint]\nnaming = \"off\"\n");
            assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH)]);
            assert_eq!(got.settings, vec![setting("naming", Level::Off)]);
        },
    );
}
