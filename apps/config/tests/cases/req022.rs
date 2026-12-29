//! `Requirement.CONFIG_REQ22` のケース。

use super::*;

pub(super) fn config_req22(t: &mut Suite) {
    let std = || [standard()];
    let at = |index: i64, out: &str| Unit {
        out: out.to_string(),
        ..unit(index, &["go"])
    };
    t.case(
        "同じディレクトリの out は、診断 CFG_REQ10 一つ。どちらの単位も、使う",
        || {
            let all = vec![at(1, "gen/a"), at(2, "./gen/a/")];
            let got = units(&with_units(all.clone()), &std());
            assert_diagnostics(&got.diagnostics, &[("CFG_REQ10", PATH)]);
            assert_eq!(usable(&got), all);
        },
    );
    t.case(
        "一方が、他方の下にある out は、診断 CFG_REQ10 一つ",
        || {
            assert_units(
                &with_units(vec![at(1, "gen/a/sub"), at(2, "gen/a")]),
                &std(),
                &["CFG_REQ10"],
            );
        },
    );
    t.case(
        "診断は、単位の組ごと: 三つが重なれば、三つ",
        || {
            let all = vec![
                at(1, "gen"),
                at(2, "gen/a"),
                at(3, "other"),
                at(4, "gen/a/b"),
            ];
            assert_units(&with_units(all), &std(), &["CFG_REQ10"; 3]);
        },
    );
    t.case("重ならない out は、診断にしない", || {
        assert_units(
            &with_units(vec![at(1, "gen/a"), at(2, "gen/ab"), at(3, "gen/b")]),
            &std(),
            &[],
        );
    });
    t.case("使わない単位の out は、比べない", || {
        let lacking = Unit {
            transpilers: vec![],
            ..at(2, "gen/a")
        };
        assert_units(
            &with_units(vec![at(1, "gen/a"), lacking]),
            &std(),
            &["CFG_REQ5"],
        );
    });
}
