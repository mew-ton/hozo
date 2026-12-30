use super::*;

impl InPathOrderCases for Cases {
    fn ok(&self) -> InPathOrderCase {
        // 場所の順と、パスの順が、逆になる並び。
        let files = vec![
            vocabulary_file(
                "a/http/spec/http.hozo",
                "hozo:plugin/http/spec/http.hozo",
                "a/http/hozo-plugin.toml",
            ),
            vocabulary_file(
                "b/design/spec/prd.hozo",
                "hozo:plugin/design/spec/prd.hozo",
                "b/design/hozo-plugin.toml",
            ),
            vocabulary_file(
                "b/design/spec/adr.hozo",
                "hozo:plugin/design/spec/adr.hozo",
                "b/design/hozo-plugin.toml",
            ),
        ];
        let want = vec![files[2].clone(), files[1].clone(), files[0].clone()];
        InPathOrderCase {
            files,
            then: then(move |got: &Got<Vec<VocabularyFile>>| assert_eq!(*value(got), want)),
        }
    }
}

impl LackingMessageCases for Cases {
    fn ok(&self) -> LackingMessageCase {
        LackingMessageCase {
            unit: unit(7, &[]),
            then: containing(&["7"]),
        }
    }
}

impl OutsideMessageCases for Cases {
    fn ok(&self) -> OutsideMessageCase {
        OutsideMessageCase {
            unit: placed("../elsewhere"),
            then: containing(&["7", "../elsewhere"]),
        }
    }
}

impl DoubledMessageCases for Cases {
    fn ok(&self) -> DoubledMessageCase {
        DoubledMessageCase {
            unit: unit(7, &["go", "go"]),
            name: "go".to_string(),
            then: containing(&["7", "go"]),
        }
    }
}

impl TranspilerNamesCases for Cases {
    fn ok(&self) -> TranspilerNamesCase {
        TranspilerNamesCase {
            units: vec![
                unit(1, &["go", "go-http-server"]),
                unit(2, &[]),
                unit(3, &["rust", "go"]),
            ],
            then: then(|got: &Got<Vec<String>>| {
                assert_eq!(
                    *value(got),
                    strings(&["go", "go-http-server", "rust", "go"])
                );
            }),
        }
    }
}

impl StrayOptionsCases for Cases {
    fn ok(&self) -> StrayOptionsCase {
        StrayOptionsCase {
            unit: optioned(
                &["go", "go-http-server"],
                &["go", "go-x", "go-http-server", "a"],
            ),
            then: then(|got: &Got<Vec<String>>| {
                assert_eq!(*value(got), strings(&["a", "go-x"]));
            }),
        }
    }
}

impl IdleOptionsCases for Cases {
    fn ok(&self) -> IdleOptionsCase {
        IdleOptionsCase {
            options: tables(&["go-http-server", "ts", "go", "rust"]),
            units: vec![unit(1, &["go"]), unit(2, &["go-valid", "go-http-server"])],
            then: then(|got: &Got<Vec<String>>| {
                assert_eq!(*value(got), strings(&["rust", "ts"]));
            }),
        }
    }
}

impl StrayOptionMessageCases for Cases {
    fn ok(&self) -> StrayOptionMessageCase {
        StrayOptionMessageCase {
            unit: optioned(&["go"], &["go-x"]),
            name: "go-x".to_string(),
            then: containing(&["7", "go-x"]),
        }
    }
}

impl IdleOptionMessageCases for Cases {
    fn ok(&self) -> IdleOptionMessageCase {
        IdleOptionMessageCase {
            name: "go-x".to_string(),
            then: containing(&["go-x"]),
        }
    }
}

/// 単位: `index` 番目で、`out` が `out`。
pub(super) fn out_at(index: i64, out: &str) -> Unit {
    Unit {
        out: out.to_string(),
        ..unit(index, &["go"])
    }
}

/// 重なる組の、単位の番号。返った順。
pub(super) fn pairs(found: &[Overlap]) -> Vec<(i64, i64)> {
    let each = found.iter();
    each.map(|pair| (pair.first.index, pair.second.index))
        .collect()
}

impl OverlapsCases for Cases {
    fn ok(&self) -> OverlapsCase {
        OverlapsCase {
            units: vec![
                out_at(1, "gen/a/sub"),
                out_at(2, "gen/b"),
                out_at(3, "gen/a"),
                out_at(4, "./gen/a/"),
            ],
            then: then(|got: &Got<Vec<Overlap>>| {
                let found = value(got);
                assert_eq!(pairs(found), vec![(1, 3), (1, 4), (3, 4)]);
                assert_eq!(found[0].first, out_at(1, "gen/a/sub"));
                assert_eq!(found[0].second, out_at(3, "gen/a"));
            }),
        }
    }
}

impl OverlapMessageCases for Cases {
    fn ok(&self) -> OverlapMessageCase {
        OverlapMessageCase {
            found: Overlap {
                first: out_at(4, "gen/a"),
                second: out_at(9, "gen/a/sub"),
            },
            then: containing(&["4", "9"]),
        }
    }
}

/// 既定のプラグイン: `std`（`go`、`go-b`、`ts`、`go` に乗る `go-x`、`go` と `go-x` に乗る `go-y`）と、語彙だけの `voc`。
pub(super) fn standard() -> Vec<Manifest> {
    vec![
        plugin(
            "std",
            &[],
            vec![
                transpiler("go", &[]),
                transpiler("go-b", &[]),
                speaking("ts", "ts"),
                transpiler("go-x", &["go"]),
                transpiler("go-y", &["go", "go-x", "voc"]),
            ],
        ),
        plugin("voc", &["spec/voc.hozo"], vec![]),
    ]
}

pub(super) fn resolve(unit: &Unit, plugins: &[Manifest]) -> Resolved {
    match Config.resolved(unit, &plugins.to_vec()) {
        Ok(found) => found,
        Err(err) => panic!("want a value, got {err}"),
    }
}

impl ResolvedCases for Cases {
    fn ok(&self) -> ResolvedCase {
        ResolvedCase {
            unit: unit(1, &["go", "go-y"]),
            plugins: standard(),
            then: then(|got: &Got<Resolved>| {
                assert_eq!(
                    *value(got),
                    Resolved {
                        unlisted: strings(&["go-x"]),
                        bases: strings(&["go"]),
                        ..material(
                            unit(1, &["go", "go-y"]),
                            vec![
                                transpiler("go", &[]),
                                transpiler("go-y", &["go", "go-x", "voc"])
                            ]
                        )
                    }
                );
            }),
        }
    }
}

impl SharedSeamsCases for Cases {
    fn ok(&self) -> SharedSeamsCase {
        let certain = vec![
            seaming("s1", &["a.only", "a.dec"]),
            seaming("s2", &["a.other", "a.dec"]),
            seaming("s3", &["a.other", "a.third", "a.dec"]),
        ];
        SharedSeamsCase {
            found: material(unit(1, &["s1", "s2", "s3"]), certain),
            then: then(|got: &Got<Vec<String>>| {
                assert_eq!(*value(got), strings(&["a.dec", "a.other"]));
            }),
        }
    }
}

/// 7 番目の単位の材料: トランスパイラ `go` と、`needed` を要り、`a.dec` の継ぎ目を書く `rider-one`、`rider-two`。
pub(super) fn needing(needed: &str) -> Resolved {
    let rider = |name: &str| Transpiler {
        seams: strings(&["a.dec"]),
        ..transpiler(name, &["go", needed])
    };
    material(
        unit(7, &["go", "rider-one", "rider-two"]),
        vec![
            transpiler("go", &[]),
            rider("rider-one"),
            rider("rider-two"),
        ],
    )
}

impl UnprovidedMessageCases for Cases {
    fn ok(&self) -> UnprovidedMessageCase {
        UnprovidedMessageCase {
            found: material(unit(7, &["nope"]), vec![]),
            name: "nope".to_string(),
            then: containing(&["7", "nope"]),
        }
    }
}

impl ContestedMessageCases for Cases {
    fn ok(&self) -> ContestedMessageCase {
        ContestedMessageCase {
            found: material(unit(7, &["dup"]), vec![]),
            name: "dup".to_string(),
            then: containing(&["7", "dup"]),
        }
    }
}

impl MixedMessageCases for Cases {
    fn ok(&self) -> MixedMessageCase {
        MixedMessageCase {
            found: material(
                unit(7, &["go", "ts-on-go"]),
                vec![speaking("go", "golang"), speaking("ts-on-go", "typescript")],
            ),
            then: containing(&["7", "golang", "typescript"]),
        }
    }
}

impl UnlistedMessageCases for Cases {
    fn ok(&self) -> UnlistedMessageCase {
        UnlistedMessageCase {
            found: needing("go-x"),
            name: "go-x".to_string(),
            then: containing(&["7", "go-x"]),
        }
    }
}
