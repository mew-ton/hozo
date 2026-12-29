//! `Requirement.CONFIG_REQ11` のケース。

use super::*;

pub(super) fn config_req11(t: &mut Suite) {
    t.case(
        "書いた整数が、そのまま、上限になる",
        || {
            assert_limits("[hozo]\nmax_bindings = 8\nmax_nesting = 2\n", limits(8, 2));
            assert_limits("[hozo]\nmax_bindings = 0\nmax_nesting = 0\n", limits(0, 0));
        },
    );
    t.case("鍵がなければ、既定の値: 鍵ごと", || {
        assert_limits("", default_limits());
        assert_limits("[hozo]\n", default_limits());
        assert_limits("[hozo]\nmax_bindings = 8\n", limits(8, 3));
        assert_limits("[hozo]\nmax_nesting = 2\n", limits(5, 2));
    });
    let wrong = ["5.0", "\"5\"", "-1", "true", "[5]", "{ max = 5 }"];
    for value in wrong {
        t.case(
            &format!("max_bindings が 0 以上の整数でなければ、診断を一つ返し、既定の値: {value}"),
            || {
                let got = load(&format!(
                    "[hozo]\nmax_bindings = {value}\nmax_nesting = 2\n"
                ));
                assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH)]);
                assert_eq!(got.limits, limits(5, 2));
            },
        );
        t.case(
            &format!("max_nesting が 0 以上の整数でなければ、診断を一つ返し、既定の値: {value}"),
            || {
                let got = load(&format!(
                    "[hozo]\nmax_bindings = 8\nmax_nesting = {value}\n"
                ));
                assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH)]);
                assert_eq!(got.limits, limits(8, 3));
            },
        );
    }
    t.case("二つとも違えば、診断は二つ", || {
        let got = load("[hozo]\nmax_bindings = -1\nmax_nesting = \"3\"\n");
        assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH), ("CFG_REQ3", PATH)]);
        assert_eq!(got.limits, default_limits());
    });
    t.case(
        "ファイルがないとき、TOML として読めないとき、hozo がテーブルでないときは、既定の値",
        || {
            assert_eq!(load_file(None).limits, default_limits());
            assert_eq!(
                load("[hozo]\nmax_bindings = 8\nmax_nesting = \n").limits,
                default_limits()
            );
            assert_eq!(load("hozo = 1\n").limits, default_limits());
        },
    );
}
