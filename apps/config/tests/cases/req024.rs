//! `Requirement.CONFIG_REQ24` のケース。

use super::*;

pub(super) fn config_req24(t: &mut Suite) {
    let mixed = || {
        manifest(
            "mixed",
            "[[transpiler]]\nname = \"ts-on-go\"\nlanguage = \"ts\"\nrequires = [\"go\"]\n",
        )
    };
    t.case(
        "language が、そろっていない単位は、単位ごとに、診断 CFG_REQ9 一つ",
        || {
            let all = vec![
                unit(1, &["go", "ts-on-go"]),
                unit(2, &["go", "go-x", "ts-on-go"]),
                unit(3, &["go", "go-x"]),
            ];
            assert_units(&with_units(all), &[standard(), mixed()], &["CFG_REQ9"; 2]);
        },
    );
    t.case(
        "language が、そろっていれば、診断にしない",
        || {
            assert_units(
                &with_units(vec![unit(1, &["go", "go-x", "go-y"])]),
                &[standard()],
                &[],
            );
            assert_units(&with_units(vec![unit(1, &["ts"])]), &[standard()], &[]);
        },
    );
    t.case(
        "二つ以上のプラグインが提供する名前の language は、見ない",
        || {
            let one = manifest(
                "one",
                "[[transpiler]]\nname = \"dup\"\nlanguage = \"ts\"\nrequires = [\"go\"]\n",
            );
            let two = manifest(
                "two",
                "[[transpiler]]\nname = \"dup\"\nlanguage = \"ts\"\nrequires = [\"go\"]\n",
            );
            assert_units(
                &with_units(vec![unit(1, &["go", "dup"])]),
                &[standard(), one, two],
                &["CFG_REQ8"],
            );
        },
    );
}
