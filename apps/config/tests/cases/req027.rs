//! `Requirement.CONFIG_REQ27` のケース。

use super::*;

pub(super) fn config_req27(t: &mut Suite) {
    let seams = || {
        manifest("seams", "[[transpiler]]\nname = \"seam-a\"\nrequires = [\"go\"]\nlanguage = \"go\"\nseams = [\"a.dec\"]\n[[transpiler]]\nname = \"seam-b\"\nrequires = [\"go\"]\nlanguage = \"go\"\nseams = [\"a.dec\", \"a.other\"]\n[[transpiler]]\nname = \"seam-c\"\nrequires = [\"go\"]\nlanguage = \"go\"\nseams = [\"a.other\", \"a.dec\"]\n[[transpiler]]\nname = \"seam-d\"\nrequires = [\"go\"]\nlanguage = \"go\"\nseams = [\"x.unknown\"]\n")
    };
    t.case("二つ以上のトランスパイラが、seams に書いたデコレータは、単位とデコレータの組ごとに、診断 CFG_REQ16", || {
            assert_units(&with_units(vec![unit(1, &["go", "seam-a", "seam-b"])]), &[standard(), seams()], &["CFG_REQ16"]);
            // a.dec は、三つが書くが、診断は、一つ。a.other も、一つ。
            assert_units(&with_units(vec![unit(1, &["go", "seam-a", "seam-b", "seam-c"])]), &[standard(), seams()], &["CFG_REQ16"; 2]);
        });
    t.case(
        "別の単位のトランスパイラが書いたデコレータとは、比べない",
        || {
            let all = vec![unit(1, &["go", "seam-a"]), unit(2, &["go", "seam-b"])];
            assert_units(&with_units(all), &[standard(), seams()], &[]);
        },
    );
    t.case(
        "一つのトランスパイラだけが書くデコレータは、診断にしない",
        || {
            assert_units(
                &with_units(vec![unit(1, &["go", "seam-a", "seam-d"])]),
                &[standard(), seams()],
                &[],
            );
        },
    );
}
