//! `Requirement.CONFIG_REQ4` のケース。

use super::*;

pub(super) fn config_req4(t: &mut Suite) {
    t.case(
        "hozo がテーブルでなければ、診断を一つ返し、既定の値",
        || {
            assert_rejected("hozo = 1\n");
            assert_rejected("hozo = \"sources\"\n");
            assert_rejected("hozo = true\n");
            assert_rejected("hozo = [\"a.hozo\"]\n");
            // テーブルの配列
            assert_rejected("[[hozo]]\nsources = [\"a.hozo\"]\n");
        },
    );
    t.case(
        "hozo.sources が配列でなければ、診断を一つ返し、既定の値",
        || {
            assert_rejected("[hozo]\nsources = \"a.hozo\"\n");
            assert_rejected("[hozo]\nsources = 1\n");
            assert_rejected("[hozo]\nsources = false\n");
            assert_rejected("[hozo]\nsources = { a = \"a.hozo\" }\n");
            assert_rejected("[hozo.sources]\na = \"a.hozo\"\n");
        },
    );
    t.case(
        "hozo.sources の要素に、文字列でないものがあれば、診断を一つ返し、既定の値",
        || {
            assert_rejected("[hozo]\nsources = [1]\n");
            assert_rejected("[hozo]\nsources = [\"a.hozo\", 1]\n");
            assert_rejected("[hozo]\nsources = [1, \"a.hozo\", true]\n");
            assert_rejected("[hozo]\nsources = [[\"a.hozo\"]]\n");
            assert_rejected("[hozo]\nsources = [{ glob = \"a.hozo\" }]\n");
        },
    );
    t.case("ほかの鍵が正しくても、同じ", || {
        assert_rejected(
            "[hozo]\nplugin_dirs = [\"plugins\"]\nsources = 1\n[[emit]]\nnamespace = \"a\"\n",
        );
    });
}
