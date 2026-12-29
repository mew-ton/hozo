//! `Requirement.CONFIG_REQ29` のケース。

use super::*;

pub(super) fn config_req29(t: &mut Suite) {
    let declaring = || {
        manifest(
                "decl",
                "[[transpiler]]\nname = \"base\"\nlanguage = \"go\"\nseams = [\"a.seam\"]\ninterprets = [\"a.read\", \"a.both\"]\nunsupported = [\"a.old\", \"a.gone\"]\n[[transpiler]]\nname = \"rider\"\nlanguage = \"go\"\nrequires = [\"base\"]\nseams = [\"a.both\"]\ninterprets = [\"a.more\"]\nunsupported = [\"a.gone\", \"a.worn\"]\n[[transpiler]]\nname = \"alone\"\nlanguage = \"go\"\ninterprets = [\"a.alone\"]\nunsupported = [\"a.never\"]\n",
            )
    };
    let unsupported = |checked: &Units| -> Vec<Vec<String>> {
        let targets = checked.targets.iter();
        targets.map(|target| target.unsupported.clone()).collect()
    };
    t.case("対応しないデコレータは、単位ごと: その単位のトランスパイラの unsupported を、最初に出た順で、一度ずつ", || {
            let all = vec![unit(1, &["base", "rider"]), unit(2, &["base"])];
            let got = units(&with_units(all.clone()), &[declaring()]);
            assert_eq!(got.diagnostics, vec![]);
            assert_eq!(usable(&got), all);
            assert_eq!(
                unsupported(&got),
                vec![strings(&["a.old", "a.gone", "a.worn"]), strings(&["a.old", "a.gone"])]
            );
        });
    t.case("解釈するデコレータは、使える単位のすべての、interprets と seams。単位に書いていないトランスパイラのものは、入らない", || {
            let all = vec![unit(1, &["base"]), unit(2, &["base", "rider"])];
            let got = units(&with_units(all), &[declaring()]);
            assert_eq!(
                got.interpreted,
                strings(&["a.read", "a.both", "a.seam", "a.more"])
            );
        });
    t.case(
        "使わない単位のトランスパイラのものは、入らない",
        || {
            let lacking = Unit {
                out: String::new(),
                ..unit(1, &["alone"])
            };
            let got = units(
                &with_units(vec![lacking, unit(2, &["base"])]),
                &[declaring()],
            );
            assert_eq!(got.interpreted, strings(&["a.read", "a.both", "a.seam"]));
            assert_eq!(unsupported(&got), vec![strings(&["a.old", "a.gone"])]);
        },
    );
    t.case("提供するプラグインが、ちょうど一つでない名前のトランスパイラのものは、入らない", || {
            let twin = |plugin: &str| {
                manifest(plugin, "[[transpiler]]\nname = \"twin\"\nlanguage = \"go\"\ninterprets = [\"a.twin\"]\nunsupported = [\"a.twin\"]\n")
            };
            let got = units(&with_units(vec![unit(1, &["base", "twin", "nope"])]), &[declaring(), twin("one"), twin("two")]);
            assert_eq!(got.interpreted, strings(&["a.read", "a.both", "a.seam"]));
            assert_eq!(unsupported(&got), vec![strings(&["a.old", "a.gone"])]);
        });
    t.case("単位がなければ、どちらも、空", || {
        let got = units(&with_units(vec![]), &[declaring()]);
        assert_eq!(got.targets, vec![]);
        assert_eq!(got.interpreted, strings(&[]));
    });
}
