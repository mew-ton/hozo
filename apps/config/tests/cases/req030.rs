//! `Requirement.CONFIG_REQ30` のケース。

use super::*;

pub(super) fn config_req30(t: &mut Suite) {
    t.case(
        "in を書いた単位に、合ったファイルが、一つもなければ、単位ごとに、診断 CFG_REQ11",
        || {
            let all = [
                scoped(scoping(1, "a", &["api/*.hozo"]), &[]),
                scoped(scoping(2, "a", &["spec/*.hozo"]), &["spec/a.hozo"]),
                scoped(scoping(3, "a", &["x/*.hozo", "y/*.hozo"]), &[]),
            ];
            assert_aimed(&all, &["a"], &["CFG_REQ11", "CFG_REQ11"]);
        },
    );
    t.case(
        "in のない単位は、合ったファイルがなくても、診断にしない",
        || {
            assert_aimed(&[scoped(scoping(1, "a", &[]), &[])], &["a"], &[]);
        },
    );
    t.case(
        "合ったファイルがあれば、診断にしない",
        || {
            assert_aimed(
                &[scoped(scoping(1, "a", &["*.hozo"]), &["a.hozo", "b.hozo"])],
                &["a"],
                &[],
            );
        },
    );
    t.case("単位がなければ、診断はない", || {
        assert_aimed(&[], &["a"], &[]);
    });
    t.case(
        "並びは、単位の順。メッセージは、何番目の単位かと、glob を含む",
        || {
            let all = [
                scoped(scoping(4, "a", &["late/*.hozo"]), &[]),
                scoped(scoping(2, "a", &["x/*.hozo", "y/*.hozo"]), &[]),
            ];
            let got = aimed_messages(&all, &["a"]);
            assert_eq!(got.len(), 2, "{got:?}");
            assert!(
                got[0].contains('4') && got[0].contains("late/*.hozo"),
                "{got:?}"
            );
            for part in ["2", "x/*.hozo", "y/*.hozo"] {
                assert!(got[1].contains(part), "{got:?}");
            }
        },
    );
}
