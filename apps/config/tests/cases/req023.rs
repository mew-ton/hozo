//! `Requirement.CONFIG_REQ23` のケース。

use super::*;

pub(super) fn config_req23(t: &mut Suite) {
    let dup = |plugin: &str| {
        manifest(
            plugin,
            "[[transpiler]]\nname = \"dup\"\nlanguage = \"go\"\n",
        )
    };
    t.case(
        "どのプラグインも提供しない名前は、単位と名前の組ごとに、診断 CFG_REQ7",
        || {
            // std は、プラグインの名前で、トランスパイラの名前ではない。
            let all = vec![unit(1, &["go", "nope"]), unit(2, &["nope", "std"])];
            assert_units(&with_units(all), &[standard()], &["CFG_REQ7"; 3]);
        },
    );
    t.case(
        "二つ以上のプラグインが提供する名前は、単位と名前の組ごとに、診断 CFG_REQ8",
        || {
            let all = vec![unit(1, &["dup"]), unit(2, &["go", "dup"])];
            assert_units(
                &with_units(all),
                &[standard(), dup("one"), dup("two"), dup("three")],
                &["CFG_REQ8"; 2],
            );
        },
    );
    t.case(
        "ちょうど一つのプラグインが提供する名前は、診断にしない",
        || {
            assert_units(
                &with_units(vec![unit(1, &["go", "go-x"])]),
                &[standard(), dup("one")],
                &[],
            );
        },
    );
    t.case(
        "プラグインが、一つも入っていなければ、どの名前も、診断 CFG_REQ7",
        || {
            assert_units(
                &with_units(vec![unit(1, &["go", "go-x"])]),
                &[],
                &["CFG_REQ7"; 2],
            );
        },
    );
    t.case(
        "読めないマニフェストのプラグインは、入っていない",
        || {
            let broken = manifest(
                "std",
                "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\nrequires = 5\n",
            );
            assert_units(
                &with_units(vec![unit(1, &["go"])]),
                &[broken],
                &["CFG_REQ7"],
            );
        },
    );
    t.case("同じ名前のプラグインが、二つのディレクトリにあれば、plugin_dirs の順で、最初のものだけが、入っている", || {
            let loaded = Loaded {
                plugin_dirs: strings(&["near", "far"]),
                ..with_units(vec![unit(1, &["go"])])
            };
            let go = "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n";
            assert_units(&loaded, &[manifest_in("far/std", go), manifest_in("near/std", go)], &[]);
        });
}
