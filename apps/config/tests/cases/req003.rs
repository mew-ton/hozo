//! `Requirement.CONFIG_REQ3` のケース。

use super::*;

pub(super) fn config_req3(t: &mut Suite) {
    t.case(
        "TOML として読めない中身は、診断を一つ返し、既定の値",
        || {
            assert_rejected("[hozo\nsources = [\"a.hozo\"]\n");
            assert_rejected("[hozo]\nsources = [\"a.hozo\"\n");
            assert_rejected("[hozo]\nsources = \n");
            assert_rejected("this is not toml\n");
        },
    );
    t.case(
        "同じ鍵を二度書いた中身は、TOML として読めない",
        || {
            assert_rejected("[hozo]\nsources = [\"a.hozo\"]\nsources = [\"b.hozo\"]\n");
            assert_rejected("[hozo]\nsources = [\"a.hozo\"]\n[hozo]\nplugin_dirs = []\n");
        },
    );
    t.case(
        "読めない所が、いくつあっても、診断は一つ",
        || {
            assert_rejected("[hozo\nsources = \n= 3\n[[emit\n");
        },
    );
    t.case(
        "読めない所が、sources と別の所でも、sources は既定の値",
        || {
            assert_rejected("[hozo]\nsources = [\"a.hozo\"]\n[[emit]]\nout = \n");
        },
    );
}
