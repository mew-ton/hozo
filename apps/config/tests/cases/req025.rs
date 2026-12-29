//! `Requirement.CONFIG_REQ25` のケース。

use super::*;

pub(super) fn config_req25(t: &mut Suite) {
    let needs = || {
        manifest("needs", "[[transpiler]]\nname = \"go-v\"\nrequires = [\"go\", \"voc\"]\nlanguage = \"go\"\n[[transpiler]]\nname = \"go-w\"\nrequires = [\"go\", \"voc\", \"absent\"]\nlanguage = \"go\"\n[[transpiler]]\nname = \"go-z\"\nrequires = [\"go\", \"go-x\", \"absent\"]\nlanguage = \"go\"\n")
    };
    let voc = || manifest("voc", "vocabulary = [\"spec/voc.hozo\"]\n");
    t.case("requires のトランスパイラの名前が、transpilers になければ、単位と名前の組ごとに、診断 CFG_REQ12", || {
            // go-y は、go と go-x を要る。
            assert_units(&with_units(vec![unit(1, &["go", "go-y"])]), &[standard()], &["CFG_REQ12"]);
            let all = vec![unit(1, &["go", "go-y"]), unit(2, &["go", "go-x", "go-y"]), unit(3, &["go", "go-y"])];
            assert_units(&with_units(all), &[standard()], &["CFG_REQ12"; 2]);
        });
    t.case(
        "同じ名前を、二つのトランスパイラが要っても、診断は、一つ",
        || {
            // go-y と go-z が、どちらも、go-x を要る。absent は、入っていない。
            let got = units(
                &with_units(vec![unit(1, &["go", "go-y", "go-z"])]),
                &[standard(), needs(), voc()],
            );
            assert_diagnostics(
                &got.diagnostics,
                &[("CFG_REQ12", PATH), ("CFG_REQ18", PATH)],
            );
        },
    );
    t.case(
        "requires の名前のプラグインが、入っていれば、診断にしない",
        || {
            assert_units(
                &with_units(vec![unit(1, &["go", "go-v"])]),
                &[standard(), needs(), voc()],
                &[],
            );
        },
    );
    t.case("requires の名前の、トランスパイラも、プラグインも、入っていなければ、単位と名前の組ごとに、診断 CFG_REQ18", || {
            assert_units(&with_units(vec![unit(1, &["go", "go-w"])]), &[standard(), needs(), voc()], &["CFG_REQ18"]);
            // voc も、入っていない。
            assert_units(&with_units(vec![unit(1, &["go", "go-w"])]), &[standard(), needs()], &["CFG_REQ18"; 2]);
        });
    t.case("requires の名前が、トランスパイラの名前で、それを提供しない、別のプラグインの名前でもあれば、診断 CFG_REQ21", || {
            let rider = manifest("rider", "[[transpiler]]\nname = \"go-r\"\nlanguage = \"go\"\nrequires = [\"go\", \"go-x\"]\n");
            let clash = manifest("go-x", "");
            let loaded = with_units(vec![unit(1, &["go", "go-x", "go-r"])]);
            assert_units(&loaded, &[standard(), rider.clone(), clash], &["CFG_REQ21"]);
            assert_units(&loaded, &[standard(), rider], &[]);
        });
    t.case(
        "プラグインが、自分と同じ名前のトランスパイラを提供するのは、診断にしない",
        || {
            let go = manifest("go", "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n");
            let rider = manifest(
                "rider",
                "[[transpiler]]\nname = \"go-r\"\nlanguage = \"go\"\nrequires = [\"go\"]\n",
            );
            assert_units(
                &with_units(vec![unit(1, &["go", "go-r"])]),
                &[go, rider],
                &[],
            );
        },
    );
}
