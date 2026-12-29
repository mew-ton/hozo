//! `Requirement.CONFIG_REQ31` のケース。

use super::*;

pub(super) fn config_req31(t: &mut Suite) {
    let whole = |index: i64, namespace: &str| scoped(scoping(index, namespace, &[]), &["a.hozo"]);
    t.case(
        "namespace の名前空間も、子孫も、仕様になければ、診断 CFG_REQ4",
        || {
            assert_aimed(&[whole(1, "a"), whole(2, "b")], &["", "a"], &["CFG_REQ4"]);
            assert_aimed(&[whole(1, "a.b")], &["a"], &["CFG_REQ4"]);
            assert_aimed(&[whole(1, "a")], &["ab"], &["CFG_REQ4"]);
        },
    );
    t.case(
        "名前空間そのものか、子孫が、仕様にあれば、診断にしない",
        || {
            assert_aimed(&[whole(1, "a"), whole(2, "b")], &["a", "b.c.d"], &[]);
        },
    );
    t.case(
        "同じ namespace の単位が、二つあっても、診断は、一つ",
        || {
            assert_aimed(
                &[whole(1, "b"), whole(2, "c"), whole(3, "b")],
                &["a"],
                &["CFG_REQ4", "CFG_REQ4"],
            );
        },
    );
    t.case("in の診断が先で、namespace の診断が後", || {
        let all = [
            scoped(scoping(1, "lost", &[]), &[]),
            scoped(scoping(2, "a", &["api/*.hozo"]), &[]),
        ];
        assert_aimed(&all, &["a"], &["CFG_REQ11", "CFG_REQ4"]);
    });
    t.case(
        "並びは、単位の順。メッセージは、名前を含む",
        || {
            let got = aimed_messages(&[whole(1, "lost.deep"), whole(2, "gone")], &["a"]);
            assert_eq!(got.len(), 2, "{got:?}");
            assert!(got[0].contains("lost.deep"), "{got:?}");
            assert!(got[1].contains("gone"), "{got:?}");
        },
    );
}
