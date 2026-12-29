use super::*;

/// 分類 `Filled`、`Placed`、`Shape`: 単位が、使えるか。
#[test]
fn unit_shapes() {
    let mut s = Suite::new();
    let filled = |unit: &Unit| case(classify_filled(&Config, unit));
    let place = |out: &str| case(classify_placed(&Config, &placed(out)));
    let shape = |unit: &Unit| case(classify_shape(&Config, unit));
    s.case("どの鍵も、空でなければ、Complete", || {
        assert_eq!(filled(&unit(1, &["go", "go-x"])), Filled::Complete);
    });
    s.case(
        "namespace、out、transpilers のどれかが空なら、Lacking",
        || {
            let whole = unit(1, &["go"]);
            let no_namespace = Unit {
                namespace: String::new(),
                ..whole.clone()
            };
            let no_out = Unit {
                out: String::new(),
                ..whole
            };
            for lacking in [no_namespace, no_out, unit(1, &[]), unit(1, &["go", ""])] {
                assert_eq!(filled(&lacking), Filled::Lacking, "unit: {lacking:?}");
            }
        },
    );
    s.case(
        "拒否した鍵は、空でも、Complete。拒否していない鍵が空なら、Lacking",
        || {
            let refused = |keys: &[&str], transpilers: &[&str]| Unit {
                rejected: strings(keys),
                ..unit(1, transpilers)
            };
            let unnamed = |keys: &[&str]| Unit {
                namespace: String::new(),
                ..refused(keys, &["go"])
            };
            let unplaced = |keys: &[&str]| Unit {
                out: String::new(),
                ..refused(keys, &["go"])
            };
            for complete in [
                unnamed(&["namespace"]),
                unplaced(&["out"]),
                refused(&["transpilers"], &[]),
                refused(&["transpilers"], &["go", ""]),
                refused(&["color"], &["go"]),
            ] {
                assert_eq!(filled(&complete), Filled::Complete, "unit: {complete:?}");
            }
            for lacking in [
                unnamed(&["out"]),
                unplaced(&["namespace"]),
                refused(&["namespace", "out"], &[]),
                refused(&["color"], &["go", ""]),
            ] {
                assert_eq!(filled(&lacking), Filled::Lacking, "unit: {lacking:?}");
            }
        },
    );
    s.case(
        "ルートの下のディレクトリは、Inside: 途中で上に出ない .. と、.、余分な / があっても",
        || {
            for out in [
                "gen",
                "gen/a",
                "./gen/a/",
                "gen//a",
                "gen/../out",
                "a/b/../../c",
                "..a",
            ] {
                assert_eq!(place(out), Placed::Inside, "out: {out:?}");
            }
        },
    );
    s.case("空の out は、Inside", || {
        assert_eq!(place(""), Placed::Inside);
    });
    s.case("/ で始まる out は、Outside", || {
        for out in ["/tmp/gen", "/", "/gen/../a"] {
            assert_eq!(place(out), Placed::Outside, "out: {out:?}");
        }
    });
    s.case(
        "ルートより上に出る out は、Outside: 途中で出て、戻っても",
        || {
            for out in [
                "..",
                "../gen",
                "gen/../../x",
                "../project/gen",
                "a/../../a/gen",
            ] {
                assert_eq!(place(out), Placed::Outside, "out: {out:?}");
            }
        },
    );
    s.case("ルートそのものは、Outside", || {
        for out in [".", "./", "a/..", "./a/./.."] {
            assert_eq!(place(out), Placed::Outside, "out: {out:?}");
        }
    });
    s.case(
        "Complete で、Inside で、同じ名前が二度なければ、Sound",
        || {
            assert_eq!(shape(&unit(1, &["go", "go-x"])), Shape::Sound);
            assert_eq!(shape(&placed("./gen/../out")), Shape::Sound);
        },
    );
    s.case(
        "Lacking か、Outside か、同じ名前が二度あれば、Flawed",
        || {
            assert_eq!(shape(&unit(1, &[])), Shape::Flawed);
            assert_eq!(shape(&placed("../gen")), Shape::Flawed);
            assert_eq!(shape(&placed(".")), Shape::Flawed);
            assert_eq!(shape(&unit(1, &["go", "go-x", "go"])), Shape::Flawed);
        },
    );
    s.case(
        "拒否した鍵があれば、ほかが正しくても、Flawed",
        || {
            let refused = Unit {
                rejected: strings(&["color"]),
                ..unit(1, &["go"])
            };
            assert_eq!(shape(&refused), Shape::Flawed);
        },
    );
    s.finish();
}

/// 葉 `strayOptions`、`idleOptions`、`overlaps`、`transpilerNames`。
#[test]
fn unit_leaves() {
    let mut s = Suite::new();
    let overlapping = |outs: &[&str]| -> Vec<(i64, i64)> {
        let numbered = (1i64..).zip(outs);
        let units: Vec<Unit> = numbered.map(|(index, out)| out_at(index, out)).collect();
        pairs(&case(Config.overlaps(&units)))
    };
    s.case(
        "同じディレクトリの out は、重なる: 綴りが違っても",
        || {
            assert_eq!(overlapping(&["gen/a", "gen/a"]), vec![(1, 2)]);
            assert_eq!(overlapping(&["gen/a", "./gen/a/"]), vec![(1, 2)]);
            assert_eq!(overlapping(&["gen/a", "gen/x/../a"]), vec![(1, 2)]);
        },
    );
    s.case(
        "一方が、他方の下にある out は、重なる: どちらを先に書いても",
        || {
            assert_eq!(overlapping(&["gen/a", "gen/a/sub"]), vec![(1, 2)]);
            assert_eq!(overlapping(&["gen/a/sub/deep", "gen/a"]), vec![(1, 2)]);
        },
    );
    s.case(
        "名前が、前から同じなだけの out は、重ならない",
        || {
            assert_eq!(overlapping(&["gen/a", "gen/ab", "gen/b", "ge"]), vec![]);
        },
    );
    s.case("単位が、一つか、ないときは、空", || {
        assert_eq!(overlapping(&["gen/a"]), vec![]);
        assert_eq!(overlapping(&[]), vec![]);
    });
    s.case(
        "三つが重なれば、組は三つ。first の順、同じ first なら second の順",
        || {
            assert_eq!(
                overlapping(&["gen", "other", "gen/a", "gen/a/b"]),
                vec![(1, 3), (1, 4), (3, 4)]
            );
        },
    );
    s.case(
        "strayOptions: options が空か、どれも transpilers にあれば、空",
        || {
            assert_eq!(
                case(Config.stray_options(&optioned(&["go"], &[]))),
                strings(&[])
            );
            assert_eq!(
                case(Config.stray_options(&optioned(&["go", "go-x"], &["go-x", "go"]))),
                strings(&[])
            );
        },
    );
    s.case(
        "strayOptions: transpilers を拒否した単位は、空。ほかの鍵を拒否した単位は、transpilers にない名前",
        || {
            let refused = |key: &str| Unit {
                rejected: strings(&[key]),
                ..optioned(&["go"], &["go", "rust"])
            };
            assert_eq!(case(Config.stray_options(&refused("transpilers"))), strings(&[]));
            assert_eq!(case(Config.stray_options(&refused("color"))), strings(&["rust"]));
        },
    );
    s.case(
        "idleOptions: 単位がなければ、どの名前も返る",
        || {
            assert_eq!(
                case(Config.idle_options(&tables(&["go", "ts"]), &vec![])),
                strings(&["go", "ts"])
            );
            assert_eq!(
                case(Config.idle_options(&tables(&[]), &vec![unit(1, &["go"])])),
                strings(&[])
            );
        },
    );
    s.case("transpilerNames: 単位がなければ、空", || {
        assert_eq!(case(Config.transpiler_names(&vec![])), strings(&[]));
    });
    s.finish();
}
