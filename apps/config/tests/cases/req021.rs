//! `Requirement.CONFIG_REQ21` のケース。

use super::*;

pub(super) fn config_req21(t: &mut Suite) {
    let std = || [standard()];
    let optioned = |index: i64, transpilers: &[&str], options: &[&str]| Unit {
        options: tables(options),
        ..unit(index, transpilers)
    };
    t.case(
        "単位の transpilers にない [emit.options.<名前>] は、診断 CFG_REQ14。その単位は、使う",
        || {
            let stray = optioned(1, &["go"], &["go", "go-x"]);
            let got = units(&with_units(vec![stray.clone()]), &std());
            assert_diagnostics(&got.diagnostics, &[("CFG_REQ14", PATH)]);
            assert_eq!(usable(&got), vec![stray]);
        },
    );
    t.case(
        "transpilers を拒否した単位は、CFG_REQ14 にしない。ほかの鍵を拒否した単位は、する",
        || {
            let refused = |key: &str, transpilers: &[&str]| Unit {
                rejected: strings(&[key]),
                ..optioned(1, transpilers, &["go", "go-x"])
            };
            let got = units(&with_units(vec![refused("transpilers", &[])]), &std());
            assert_eq!(got.diagnostics, vec![]);
            let got = units(&with_units(vec![refused("color", &["go"])]), &std());
            assert_diagnostics(&got.diagnostics, &[("CFG_REQ14", PATH)]);
            assert_eq!(usable(&got), vec![]);
        },
    );
    t.case(
        "CFG_REQ14 は、単位と名前の組ごと: ほかの単位の transpilers にあっても",
        || {
            let all = vec![
                optioned(1, &["go", "go-x"], &["go-x"]),
                optioned(2, &["go-b"], &["go-x", "ts"]),
                optioned(3, &["ts"], &["go"]),
            ];
            assert_units(&with_units(all), &std(), &["CFG_REQ14"; 3]);
        },
    );
    t.case(
        "使わない単位の [emit.options.<名前>] も、確かめる",
        || {
            let lacking = Unit {
                out: String::new(),
                ..optioned(1, &["go"], &["go-x"])
            };
            assert_units(
                &with_units(vec![lacking]),
                &std(),
                &["CFG_REQ14", "CFG_REQ5"],
            );
        },
    );
    t.case(
        "どの単位の transpilers にもない [options.<名前>] は、名前ごとに、診断 CFG_REQ17",
        || {
            let loaded = Loaded {
                options: tables(&["go", "go-x", "ts"]),
                ..with_units(vec![unit(1, &["go"]), unit(2, &["go-b"])])
            };
            assert_units(&loaded, &std(), &["CFG_REQ17"; 2]);
        },
    );
    t.case(
        "どれかの単位の transpilers にあれば、診断はない",
        || {
            let loaded = Loaded {
                options: tables(&["go", "go-x"]),
                ..with_units(vec![unit(1, &["go"]), unit(2, &["go", "go-x"])])
            };
            assert_units(&loaded, &std(), &[]);
        },
    );
    t.case("CFG_REQ17 が見るのは、使える単位だけ", || {
        let lacking = Unit {
            out: String::new(),
            ..unit(1, &["go"])
        };
        let loaded = Loaded {
            options: tables(&["go"]),
            ..with_units(vec![lacking])
        };
        assert_units(&loaded, &std(), &["CFG_REQ17", "CFG_REQ5"]);
    });
    t.case(
        "単位がなければ、[options.<名前>] は、どれも、診断 CFG_REQ17",
        || {
            let loaded = Loaded {
                options: tables(&["go"]),
                ..with_units(vec![])
            };
            assert_units(&loaded, &std(), &["CFG_REQ17"]);
        },
    );
}
