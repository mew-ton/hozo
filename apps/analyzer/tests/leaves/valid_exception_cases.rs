use super::*;

impl ValidExceptionCasesCases for Cases {
    /// 例外の分類の、`any exception as …` を持たないケース: CLS_REQ10。
    fn ok(&self) -> ValidExceptionCasesCase {
        ValidExceptionCasesCase {
            names: names(
                "exception Failed;\nclassify C of any exception {\n  Soft;\n  Hard: any exception as Failed;\n}\n",
                "",
            ),
            then: then(|got| assert_eq!(place(only(got, "CLS_REQ10", PATH)), (3, "Soft"))),
        }
    }
}

impl ValidRemainderCasesCases for Cases {
    /// ほかのケースのない classify の、残りのケースと `as none`: `else` が CLS_REQ7、`none` が CLS_REQ8。
    fn ok(&self) -> ValidRemainderCasesCase {
        ValidRemainderCasesCase {
            names: names(
                "model M { }\nclassify A of M? { Has: M? as M; Lacks: M? as else; }\nclassify B of M? { Rest: M? as else; }\nclassify C of M? { Gone: M? as none; }\n",
                "",
            ),
            then: then(|got: &Got<Vec<ParseError>>| {
                let found: Vec<(&str, (i64, &str))> = value(got)
                    .iter()
                    .map(|error| (error.code.as_str(), place(error)))
                    .collect();
                assert_eq!(found, [("CLS_REQ7", (3, "else")), ("CLS_REQ8", (4, "none"))]);
            }),
        }
    }
}

impl ValidFiniteDeclsCases for Cases {
    /// 自分を、省略できないフィールドに持つ model: その名前が、TYPE_REQ18。
    fn ok(&self) -> ValidFiniteDeclsCase {
        ValidFiniteDeclsCase {
            names: names("model A { n: int; }\nmodel B { b: B; }\n", ""),
            then: then(|got| assert_eq!(place(only(got, "TYPE_REQ18", PATH)), (2, "B"))),
        }
    }
}

impl ValidNarrowedCyclesCases for Cases {
    /// 自分を絞り込んだ型を、フィールドに持つ model: その名前が、TYPE_REQ25。
    fn ok(&self) -> ValidNarrowedCyclesCase {
        ValidNarrowedCyclesCase {
            names: names(
                "classify K of A? { No: A? as none; Yes: A? as A; }\nmodel A { a: A? on K.Yes; }\n",
                "",
            ),
            then: then(|got| assert_eq!(place(only(got, "TYPE_REQ25", PATH)), (2, "A"))),
        }
    }
}

impl ValidDisjointCasesCases for Cases {
    /// 前に書いたケースと、共通の値があるケース: `as` の後ろの型が、CLS_REQ12。
    fn ok(&self) -> ValidDisjointCasesCase {
        ValidDisjointCasesCase {
            names: names(
                "classify C of boolean? { Yes: boolean? as true;\n  Any: boolean? as boolean; }\n",
                "",
            ),
            then: then(|got| assert_eq!(place(only(got, "CLS_REQ12", PATH)), (2, "boolean"))),
        }
    }
}

impl ValidOverrideShapesCases for Cases {
    /// 何も変えない `override`: そのフィールドの名前が、TYPE_REQ15。
    fn ok(&self) -> ValidOverrideShapesCase {
        ValidOverrideShapesCase {
            names: names(
                "model B { id: string; }\nmodel D extends B { override id; }\n",
                "",
            ),
            then: then(|got| assert_eq!(place(only(got, "TYPE_REQ15", PATH)), (2, "id"))),
        }
    }
}

impl ValidUnionMembersCases for Cases {
    /// 同じ名前のアームが、前にあるアーム: その名前が、UNION_REQ1。
    fn ok(&self) -> ValidUnionMembersCase {
        ValidUnionMembersCase {
            names: names("union U { A: string;\n  A: int; }\n", ""),
            then: then(|got| assert_eq!(place(only(got, "UNION_REQ1", PATH)), (2, "A"))),
        }
    }
}

impl DistinctLiteralArmsCases for Cases {
    /// 前のアームと等しいリテラルの型: 後ろのアームの型が、UNION_REQ2。
    fn ok(&self) -> DistinctLiteralArmsCase {
        DistinctLiteralArmsCase {
            names: names("union L { X: 1;\n  Y: 1; }\n", ""),
            then: then(|got| assert_eq!(place(only(got, "UNION_REQ2", PATH)), (2, "1"))),
        }
    }
}

/// 名前空間一つの、scalar の宣言の名前と `base`。
pub(super) type Bases<'a> = Vec<(&'a str, Option<&'a Type>)>;

impl BuiltCases for Cases {
    /// 仕様と語彙の scalar: 名前空間は、グローバル、仕様のもの、語彙のものの順。見つからない元は、代わり。
    fn ok(&self) -> BuiltCase {
        BuiltCase {
            calls: Box::new(Disjoint),
            names: names(
                "namespace a { scalar S extends Nope; }\n",
                "namespace v { ambient scalar V; }\n",
            ),
            then: then(|got: &Got<Program>| {
                let program = value(got);
                let found: Vec<(&str, Bases<'_>)> = program
                    .namespaces
                    .iter()
                    .map(|space| {
                        let decls = space
                            .decls
                            .iter()
                            .map(|decl| match decl {
                                Decl::Scalar(scalar) => {
                                    (scalar.name.as_str(), scalar.base.as_ref())
                                }
                                other => panic!("want a scalar, got {other:?}"),
                            })
                            .collect();
                        (space.name.as_str(), decls)
                    })
                    .collect();
                let missing = Type::Ref(RefType {
                    target: "$missing:scalar".to_string(),
                });
                assert_eq!(
                    found,
                    [
                        ("", vec![]),
                        ("a", vec![("a.S", Some(&missing))]),
                        ("v", vec![("v.V", None)]),
                    ]
                );
            }),
        }
    }
}
