use super::*;

/// 葉 `resolved` と `sharedSeams`、分類 `Languages` と `Based`。
#[test]
fn resolved_units() {
    let mut s = Suite::new();
    let languages = |found: &Resolved| case(classify_languages(&Config, found));
    let based = |found: &Resolved| case(classify_based(&Config, found));
    s.case(
        "提供するプラグインが一つの名前は、certain。transpilers の順",
        || {
            let found = resolve(&unit(1, &["go-x", "go"]), &standard());
            assert_eq!(
                found,
                Resolved {
                    bases: strings(&["go"]),
                    ..material(
                        unit(1, &["go-x", "go"]),
                        vec![transpiler("go-x", &["go"]), transpiler("go", &[])]
                    )
                }
            );
        },
    );
    s.case(
        "どのプラグインも提供しない名前は、unprovided: プラグインの名前でも",
        || {
            let found = resolve(&unit(1, &["go", "nope", "std", "zzz"]), &standard());
            assert_eq!(found.unprovided, strings(&["nope", "std", "zzz"]));
            assert_eq!(found.certain, vec![transpiler("go", &[])]);
            assert_eq!(found.contested, strings(&[]));
        },
    );
    s.case(
        "二つ以上のプラグインが提供する名前は、contested で、certain に入らない",
        || {
            let plugins = [
                plugin(
                    "one",
                    &[],
                    vec![transpiler("dup", &[]), transpiler("solo", &["dup"])],
                ),
                plugin("two", &[], vec![transpiler("dup", &["missing"])]),
            ];
            let found = resolve(&unit(1, &["dup", "solo"]), &plugins);
            assert_eq!(found.contested, strings(&["dup"]));
            assert_eq!(found.certain, vec![transpiler("solo", &["dup"])]);
            // dup の requires（missing）は、見ない
            assert_eq!(found.uninstalled, strings(&[]));
            assert_eq!(found.bases, strings(&[]));
        },
    );
    s.case("unlisted: requires のトランスパイラの名前のうち、transpilers にないもの。一度だけ、最初に出た順", || {
        let plugins = [plugin(
            "p",
            &[],
            vec![
                transpiler("base", &[]),
                transpiler("mid", &["base"]),
                transpiler("top", &["mid", "base"]),
                transpiler("side", &["base", "mid"]),
            ],
        )];
        let found = resolve(&unit(1, &["top", "side"]), &plugins);
        assert_eq!(found.unlisted, strings(&["mid", "base"]));
        assert_eq!(found.bases, strings(&[]));
        let whole = resolve(&unit(1, &["base", "mid", "top"]), &plugins);
        assert_eq!(whole.unlisted, strings(&[]));
        assert_eq!(whole.bases, strings(&["base"]));
    });
    s.case(
        "uninstalled: requires の名前のうち、トランスパイラでも、プラグインでもないもの",
        || {
            let plugins = [
                plugin(
                    "needs",
                    &[],
                    vec![
                        transpiler("go", &[]),
                        transpiler("go-v", &["go", "voc"]),
                        transpiler("go-w", &["go", "voc", "absent", "gone"]),
                        transpiler("go-z", &["gone"]),
                    ],
                ),
                plugin("voc", &[], vec![]),
            ];
            let found = resolve(&unit(1, &["go", "go-v"]), &plugins);
            assert_eq!(found.uninstalled, strings(&[]));
            let found = resolve(&unit(1, &["go", "go-w", "go-z"]), &plugins);
            assert_eq!(found.uninstalled, strings(&["absent", "gone"]));
            assert_eq!(found.unlisted, strings(&[]));
            // プラグインの名前だけを要るトランスパイラは、ベース
            assert_eq!(found.bases, strings(&["go", "go-z"]));
        },
    );
    s.case("ambiguous: トランスパイラの名前で、それを提供しない、別のプラグインの名前でもある requires", || {
        let plugins = [
            plugin("std", &[], vec![transpiler("go", &[]), transpiler("go-x", &["go"])]),
            plugin("go-x", &[], vec![]),
            plugin("rider", &[], vec![transpiler("go-r", &["go", "go-x"])]),
        ];
        let found = resolve(&unit(1, &["go", "go-x", "go-r"]), &plugins);
        assert_eq!(found.ambiguous, strings(&["go-x"]));
        assert_eq!(found.unlisted, strings(&[]));
        assert_eq!(found.uninstalled, strings(&[]));
    });
    s.case(
        "プラグインが、自分と同じ名前のトランスパイラを提供するのは、ambiguous でない",
        || {
            let plugins = [
                plugin("go", &[], vec![transpiler("go", &[])]),
                plugin("rider", &[], vec![transpiler("go-r", &["go"])]),
            ];
            let found = resolve(&unit(1, &["go", "go-r"]), &plugins);
            assert_eq!(found.ambiguous, strings(&[]));
            assert_eq!(found.bases, strings(&["go"]));
        },
    );
    s.case(
        "プラグインがなければ、どの名前も unprovided",
        || {
            let found = resolve(&unit(1, &["go", "go-x"]), &[]);
            assert_eq!(
                found,
                Resolved {
                    unprovided: strings(&["go", "go-x"]),
                    ..material(unit(1, &["go", "go-x"]), vec![])
                }
            );
        },
    );
    s.case(
        "Languages: certain が、空か、一つか、どれも同じ language なら、Uniform",
        || {
            let of = |certain: Vec<Transpiler>| material(unit(1, &["go"]), certain);
            assert_eq!(languages(&of(vec![])), Languages::Uniform);
            assert_eq!(
                languages(&of(vec![speaking("ts", "ts")])),
                Languages::Uniform
            );
            assert_eq!(
                languages(&of(vec![
                    speaking("a", "go"),
                    speaking("b", "go"),
                    speaking("c", "go")
                ])),
                Languages::Uniform
            );
        },
    );
    s.case(
        "Languages: 違う language が、どこにあっても、Mixed",
        || {
            let of = |languages: &[&str]| {
                let each = languages.iter();
                material(
                    unit(1, &["go"]),
                    each.map(|language| speaking("t", language)).collect(),
                )
            };
            assert_eq!(languages(&of(&["go", "ts"])), Languages::Mixed);
            assert_eq!(languages(&of(&["go", "go", "ts"])), Languages::Mixed);
            assert_eq!(languages(&of(&["ts", "go", "go"])), Languages::Mixed);
            assert_eq!(languages(&of(&["go", ""])), Languages::Mixed);
        },
    );
    s.case(
        "Based: unprovided、contested、uninstalled のどれかがあれば、bases がいくつでも、Unsettled",
        || {
            for bases in [&[][..], &["go"][..], &["go", "go-b"][..]] {
                let open = [
                    Resolved {
                        unprovided: strings(&["x"]),
                        ..based_on(bases)
                    },
                    Resolved {
                        contested: strings(&["x"]),
                        ..based_on(bases)
                    },
                    Resolved {
                        uninstalled: strings(&["x"]),
                        ..based_on(bases)
                    },
                ];
                for found in open {
                    assert_eq!(based(&found), Based::Unsettled, "found: {found:?}");
                }
            }
        },
    );
    s.case(
        "Based: unlisted と ambiguous があっても、bases の数で決まる",
        || {
            let noisy = |bases: &[&str]| Resolved {
                unlisted: strings(&["x"]),
                ambiguous: strings(&["y"]),
                ..based_on(bases)
            };
            assert_eq!(based(&noisy(&[])), Based::Baseless);
            assert_eq!(based(&noisy(&["go"])), Based::Single);
            assert_eq!(based(&noisy(&["go", "go-b"])), Based::Crowded);
            assert_eq!(based(&noisy(&["a", "b", "c"])), Based::Crowded);
        },
    );
    s.case(
        "sharedSeams: 一つのトランスパイラだけが書くデコレータは、返さない",
        || {
            let alone = material(
                unit(1, &["s1", "s2"]),
                vec![
                    seaming("s1", &["a.one"]),
                    seaming("s2", &["a.two"]),
                    seaming("s3", &[]),
                ],
            );
            assert_eq!(case(Config.shared_seams(&alone)), strings(&[]));
            assert_eq!(
                case(Config.shared_seams(&material(unit(1, &[]), vec![]))),
                strings(&[])
            );
        },
    );
    s.case(
        "sharedSeams: 一つのトランスパイラが、同じデコレータを二度書いても、二つに数えない",
        || {
            let twice = material(unit(1, &["s1"]), vec![seaming("s1", &["a.dec", "a.dec"])]);
            assert_eq!(case(Config.shared_seams(&twice)), strings(&[]));
        },
    );
    s.finish();
}

/// プラグイン `plugins/p` の `vocabulary` が `vocabulary` のときの、分類 `Paths` のケース。
pub(super) fn paths_of(vocabulary: &[&str]) -> Paths {
    match classify_paths(&Config, &plugin("p", vocabulary, vec![])) {
        Ok(kind) => kind,
        Err(err) => panic!("vocabulary {vocabulary:?}: want a case, got {err}"),
    }
}
