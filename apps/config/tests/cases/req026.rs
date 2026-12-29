//! `Requirement.CONFIG_REQ26` のケース。

use super::*;

pub(super) fn config_req26(t: &mut Suite) {
    let looped = || {
        manifest("loop", "[[transpiler]]\nname = \"loop-a\"\nlanguage = \"go\"\nrequires = [\"loop-b\"]\n[[transpiler]]\nname = \"loop-b\"\nlanguage = \"go\"\nrequires = [\"loop-a\"]\n")
    };
    t.case(
        "ベースが、二つ以上の単位は、単位ごとに、診断 CFG_REQ13 一つ",
        || {
            assert_units(
                &with_units(vec![unit(1, &["go", "go-b"])]),
                &[standard()],
                &["CFG_REQ13"],
            );
            assert_units(
                &with_units(vec![unit(1, &["go", "go-b", "go-x"])]),
                &[standard()],
                &["CFG_REQ13"],
            );
        },
    );
    t.case(
        "ベースが、一つもない単位は、単位ごとに、診断 CFG_REQ13 一つ",
        || {
            assert_units(
                &with_units(vec![unit(1, &["loop-a", "loop-b"])]),
                &[standard(), looped()],
                &["CFG_REQ13"],
            );
            // go-x は、go を要る: go が、transpilers にない（CFG_REQ12）ので、ベースも、ない。
            assert_units(
                &with_units(vec![unit(1, &["go-x"])]),
                &[standard()],
                &["CFG_REQ12", "CFG_REQ13"],
            );
        },
    );
    t.case(
        "ベースが、ちょうど一つなら、診断にしない",
        || {
            assert_units(
                &with_units(vec![unit(1, &["go"]), unit(2, &["go-b", "go-x"])]),
                &[standard()],
                &["CFG_REQ12"],
            );
            assert_units(
                &with_units(vec![unit(1, &["go", "go-x"])]),
                &[standard()],
                &[],
            );
        },
    );
    t.case("ベースが決まらない単位には、返さない: 提供されない名前、二つ以上が提供する名前、入っていない requires", || {
            assert_units(&with_units(vec![unit(1, &["go", "go-b", "nope"])]), &[standard()], &["CFG_REQ7"]);
            let dup = |plugin: &str| manifest(plugin, "[[transpiler]]\nname = \"dup\"\nlanguage = \"go\"\n");
            assert_units(&with_units(vec![unit(1, &["loop-a", "loop-b", "dup"])]), &[looped(), dup("one"), dup("two")], &["CFG_REQ8"]);
            let needy = manifest("needy", "[[transpiler]]\nname = \"needy\"\nlanguage = \"go\"\nrequires = [\"go\", \"absent\"]\n");
            assert_units(&with_units(vec![unit(1, &["go", "go-b", "needy"])]), &[standard(), needy], &["CFG_REQ18"]);
        });
}
