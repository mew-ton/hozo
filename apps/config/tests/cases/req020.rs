//! `Requirement.CONFIG_REQ20` のケース。

use super::*;

pub(super) fn config_req20(t: &mut Suite) {
    let std = || [standard()];
    drives::out(
        t,
        &|all| units(&with_units(all), &std()).diagnostics,
        unit(1, &["go"]),
    );
    t.case(
        "使える単位は、書いた順に返り、診断はない",
        || {
            let all = vec![unit(1, &["go"]), unit(2, &["go", "go-x"])];
            let got = units(&with_units(all.clone()), &std());
            assert_eq!(got.diagnostics, vec![]);
            assert_eq!(usable(&got), all);
        },
    );
    t.case("namespace、transpilers、out のどれかが欠けた単位は、単位ごとに、診断 CFG_REQ5 一つで、使わない", || {
            let whole = unit(5, &["go"]);
            let lacking = vec![
                Unit { namespace: String::new(), ..unit(1, &["go"]) },
                Unit { out: String::new(), ..unit(2, &["go"]) },
                unit(3, &[]),
                unit(4, &["go", ""]),
                whole.clone(),
                Unit { namespace: String::new(), out: String::new(), ..unit(6, &[]) },
            ];
            let got = units(&with_units(lacking), &std());
            assert_diagnostics(&got.diagnostics, &[("CFG_REQ5", PATH); 5]);
            assert_eq!(usable(&got), vec![whole]);
        });
    t.case(
        "out が、ルートの下のディレクトリでない単位は、単位ごとに、診断 CFG_REQ3 一つで、使わない",
        || {
            let outside = |index: i64, out: &str| Unit {
                out: out.to_string(),
                ..unit(index, &["go"])
            };
            let all = vec![
                outside(1, "../gen"),
                outside(2, "."),
                outside(3, "/tmp/gen"),
                outside(4, "./gen/"),
            ];
            let got = units(&with_units(all), &std());
            assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH); 3]);
            assert_eq!(usable(&got), vec![outside(4, "./gen/")]);
        },
    );
    t.case("transpilers に、同じ名前を二度書いた単位は、二度目から後の一つごとに、診断 CFG_REQ3 で、使わない", || {
            let got = units(&with_units(vec![unit(1, &["go", "go-x", "go", "go"])]), &std());
            assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH); 2]);
            assert_eq!(usable(&got), vec![]);
        });
    t.case(
        "欠けている所が二つあれば、診断も二つ",
        || {
            let both = Unit {
                out: "..".to_string(),
                ..unit(1, &[])
            };
            assert_units(&with_units(vec![both]), &std(), &["CFG_REQ3", "CFG_REQ5"]);
        },
    );
    t.case(
        "拒否した鍵のある単位は、使わない。読めた鍵の、欠けている所は、診断にする",
        || {
            let refused = |index: i64, keys: &[&str]| Unit {
                rejected: strings(keys),
                ..unit(index, &["go"])
            };
            let got = units(
                &with_units(vec![refused(1, &["color"]), unit(2, &["go"])]),
                &std(),
            );
            assert_eq!(got.diagnostics, vec![]);
            assert_eq!(usable(&got), vec![unit(2, &["go"])]);
            let flawed = vec![
                Unit {
                    namespace: String::new(),
                    ..refused(1, &["color"])
                },
                Unit {
                    out: "../x".to_string(),
                    transpilers: strings(&["go", "go"]),
                    ..refused(2, &["in"])
                },
            ];
            assert_units(
                &with_units(flawed),
                &std(),
                &["CFG_REQ5", "CFG_REQ3", "CFG_REQ3"],
            );
        },
    );
    t.case(
        "拒否した鍵は、欠けている鍵に数えない: ほかの鍵が欠けていれば、診断 CFG_REQ5",
        || {
            let refused = |keys: &[&str]| Unit {
                rejected: strings(keys),
                ..bare(1)
            };
            let whole = unit(1, &["go"]);
            let silent = vec![
                Unit {
                    namespace: whole.namespace.clone(),
                    out: whole.out.clone(),
                    ..refused(&["transpilers"])
                },
                Unit {
                    transpilers: whole.transpilers.clone(),
                    out: whole.out.clone(),
                    ..refused(&["namespace"])
                },
                Unit {
                    namespace: whole.namespace.clone(),
                    transpilers: whole.transpilers.clone(),
                    ..refused(&["out"])
                },
                refused(&["namespace", "out", "transpilers"]),
            ];
            let got = units(&with_units(silent), &std());
            assert_eq!(got.diagnostics, vec![]);
            assert_eq!(usable(&got), vec![]);
            for keys in [
                &["transpilers"][..],
                &["namespace"],
                &["out"],
                &["namespace", "out"],
            ] {
                assert_units(&with_units(vec![refused(keys)]), &std(), &["CFG_REQ5"]);
            }
        },
    );
    t.case(
        "使わない単位は、プラグインに照らさない",
        || {
            // nope を提供するプラグインは、ない。使える単位なら、CFG_REQ7。
            assert_units(
                &with_units(vec![unit(1, &["nope", "nope"])]),
                &std(),
                &["CFG_REQ3"],
            );
        },
    );
}
