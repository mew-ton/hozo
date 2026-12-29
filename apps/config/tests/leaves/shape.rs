use super::*;

impl ShapeExamples for Cases {
    fn sound(&self) -> Unit {
        unit(1, &["go", "go-x"])
    }
    fn flawed(&self) -> Unit {
        unit(1, &["go", "go"])
    }
}

impl LanguagesExamples for Cases {
    fn uniform(&self) -> Resolved {
        material(
            unit(1, &["go", "go-x"]),
            vec![speaking("go", "go"), speaking("go-x", "go")],
        )
    }
    fn mixed(&self) -> Resolved {
        material(
            unit(1, &["go", "ts"]),
            vec![speaking("go", "go"), speaking("ts", "ts")],
        )
    }
}

/// 材料: `bases` が `bases`。ほかは、空。
pub(super) fn based_on(bases: &[&str]) -> Resolved {
    Resolved {
        bases: strings(bases),
        ..material(unit(1, &["go"]), vec![])
    }
}

impl BasedExamples for Cases {
    fn unsettled(&self) -> Resolved {
        Resolved {
            unprovided: strings(&["nope"]),
            ..based_on(&["go"])
        }
    }
    fn single(&self) -> Resolved {
        based_on(&["go"])
    }
    fn baseless(&self) -> Resolved {
        based_on(&[])
    }
    fn crowded(&self) -> Resolved {
        based_on(&["go", "go-b"])
    }
}

impl AimExamples for Cases {
    fn matched(&self) -> Scoped {
        scoped(scoping("a", &["api/*.hozo"]), &["api/a.hozo"])
    }
    fn unmatched(&self) -> Scoped {
        scoped(scoping("a", &["api/*.hozo"]), &[])
    }
}

/// 分類 `Aim` と、葉 `absentNamespaces`、`unsupportedBy`、`interpretedBy`: 単位を、仕様に照らす。
#[test]
fn unit_targets() {
    let mut s = Suite::new();
    let aim = |unit: Unit, files: &[&str]| case(classify_aim(&Config, &scoped(unit, files)));
    s.case(
        "in が空なら、ファイルがなくても、Matched",
        || {
            assert_eq!(aim(scoping("a", &[]), &[]), Aim::Matched);
            assert_eq!(aim(scoping("a", &[]), &["a.hozo"]), Aim::Matched);
        },
    );
    s.case(
        "in があって、ファイルがあれば、Matched。なければ、Unmatched",
        || {
            assert_eq!(
                aim(scoping("a", &["x/*.hozo"]), &["x/a.hozo"]),
                Aim::Matched
            );
            assert_eq!(aim(scoping("a", &["x/*.hozo"]), &[]), Aim::Unmatched);
        },
    );
    let absent = |units: &[&str], namespaces: &[&str]| -> Vec<String> {
        let scoped: Vec<Scoped> = units
            .iter()
            .map(|name| scoped(scoping(name, &[]), &[]))
            .collect();
        case(Config.absent_namespaces(&scoped, &strings(namespaces)))
    };
    s.case("名前空間そのものがあれば、ある", || {
        assert_eq!(absent(&["a", "a.b"], &["a", "a.b"]), strings(&[]));
    });
    s.case(
        "子孫があれば、ある: 名前が <namespace>. で始まるもの",
        || {
            assert_eq!(absent(&["a"], &["a.b.c"]), strings(&[]));
            assert_eq!(absent(&["a"], &["ab", "b.a", "aa.b"]), strings(&["a"]));
        },
    );
    s.case("祖先だけがあっても、ない", || {
        assert_eq!(absent(&["a.b"], &["a"]), strings(&["a.b"]));
    });
    s.case(
        "名前空間が、一つもなければ、どれも、ない。単位がなければ、空",
        || {
            assert_eq!(absent(&["a", "b"], &[]), strings(&["a", "b"]));
            assert_eq!(absent(&[], &["a"]), strings(&[]));
        },
    );
    s.case(
        "同じ namespace は、一度だけ。並びは、最初に出た順",
        || {
            assert_eq!(absent(&["z", "a", "z", "a"], &["x"]), strings(&["z", "a"]));
        },
    );
    s.case(
        "soleBase: ベースが、一つもないか、二つ以上か、決まらない単位には、ない",
        || {
            let with = |bases: &[&str], change: &dyn Fn(&mut Resolved)| {
                let mut found = material(unit(1, &["go"]), vec![]);
                found.bases = strings(bases);
                change(&mut found);
                case(Config.sole_base(&found))
            };
            assert_eq!(with(&[], &|_| {}), None);
            assert_eq!(with(&["go", "ts"], &|_| {}), None);
            assert_eq!(
                with(&["go"], &|found| found.unprovided = strings(&["nowhere"])),
                None
            );
            assert_eq!(
                with(&["go"], &|found| found.contested = strings(&["twice"])),
                None
            );
            assert_eq!(
                with(&["go"], &|found| found.uninstalled = strings(&["gone"])),
                None
            );
        },
    );
    s.case(
        "homelessMessage: 読む側の宣言なら、ディレクトリを含まない。グローバルの名前空間は、その呼び名で書く",
        || {
            let found = Homeless {
                unit: scoping("a", &[]),
                base: "go".to_string(),
                used: Used {
                    decl: "Top".to_string(),
                    namespace: String::new(),
                    project: None,
                },
                dir: None,
            };
            let got = case(Config.homeless_message(&found));
            assert!(got.contains("グローバルの名前空間") && got.contains("Top"), "{got}");
            assert!(!got.contains("projects"), "{got}");
        },
    );
    s.case(
        "unsupportedBy: トランスパイラがなければ、空",
        || {
            let got = case(Config.unsupported_by(&material(unit(1, &[]), vec![])));
            assert_eq!(got, strings(&[]));
        },
    );
    s.case(
        "interpretedBy: 単位がなければ、空。unsupported は、数えない",
        || {
            assert_eq!(case(Config.interpreted_by(&vec![])), strings(&[]));
            let only = vec![declaring("one", &[], &[], &["a.old"])];
            let got = case(Config.interpreted_by(&vec![material(unit(1, &["one"]), only)]));
            assert_eq!(got, strings(&[]));
        },
    );
    s.finish();
}

#[test]
fn unit_examples() {
    run_aim(&Config, &Cases);
    run_filled(&Config, &Cases);
    run_placed(&Config, &Cases);
    run_shape(&Config, &Cases);
    run_languages(&Config, &Cases);
    run_based(&Config, &Cases);
}

pub(super) fn case<T>(got: Got<T>) -> T {
    match got {
        Ok(kind) => kind,
        Err(err) => panic!("want a case, got {err}"),
    }
}
