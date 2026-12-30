use super::*;

impl EntriesCases for Cases {
    /// 入口の op の、葉の例外が、発生源になる。
    fn ok(&self) -> EntriesCase {
        let content = "namespace a {\n  exception E;\n  @entry decorator fn route();\n  @route\n  export fn run(): void throws E;\n}\n";
        let file = SourceFile {
            path: PATH.to_string(),
            content: content.to_string(),
        };
        let analysis = ops().analyze(&vec![file], &vec![], &vec![]);
        let config = NamespaceConfig {
            index: 1,
            language: "go".to_string(),
            base: "t".to_string(),
            out: "gen".to_string(),
            dir: String::new(),
            transpilers: vec!["t".to_string()],
            options: TranspilerOptions(Default::default()),
            seams: Seams(Default::default()),
            language_options: TranspilerOptions(Default::default()),
        };
        EntriesCase {
            program: analysis.expect("analyze").program,
            namespaces: NamespaceConfigs([("a".to_string(), vec![config.clone()])].into()),
            output: Output {
                viewer: "a".to_string(),
                config,
                files: vec![PATH.to_string()],
            },
            then: then(|got: &Got<Vec<Entry>>| {
                let entries = value(got);
                assert_eq!(entries.len(), 1);
                assert_eq!(entries[0].sources[0].label, "a.run");
            }),
        }
    }
}

impl SubsetCases for Cases {
    /// 省略できない型は、その型を中に持つ、省略できる型の部分集合。
    fn ok(&self) -> SubsetCase {
        let model = Type::Ref(RefType {
            target: "M".to_string(),
        });
        SubsetCase {
            names: names("model M { }\n", ""),
            part: model.clone(),
            whole: Type::Optional(Box::new(OptionalType { of: model })),
            then: then(|got: &Got<bool>| assert!(*value(got))),
        }
    }
}

/// どの組にも、部分集合でないと答える口。
pub(super) struct Disjoint;

impl ValidCaseTypesCalls for Disjoint {
    fn subset(&self, _: &Names, _: &Type, _: &Type) -> Result<bool, Error> {
        Ok(false)
    }
}

impl ValidCaseTypesCases for Cases {
    /// 口が、部分集合でないと答える: 葉は、部分集合になる型も、CLS_REQ6 にする。
    fn ok(&self) -> ValidCaseTypesCase {
        ValidCaseTypesCase {
            calls: Box::new(Disjoint),
            names: names("model M { }\nclassify A of M? { Has: M? as M; }\n", ""),
            then: then(|got| assert_eq!(place(only(got, "CLS_REQ6", PATH)), (2, "M"))),
        }
    }
}

impl ValidNarrowedTypesCalls for Disjoint {
    fn subset(&self, _: &Names, _: &Type, _: &Type) -> Result<bool, Error> {
        Ok(false)
    }
}

impl ResolvedCalls for Disjoint {
    fn subset(&self, _: &Names, _: &Type, _: &Type) -> Result<bool, Error> {
        Ok(false)
    }
}

impl BuiltCalls for Disjoint {
    fn subset(&self, _: &Names, _: &Type, _: &Type) -> Result<bool, Error> {
        Ok(false)
    }
}

impl ValidNarrowedTypesCases for Cases {
    /// 口が、部分集合でないと答える: 葉は、対象の型と等しい型の絞り込みも、TYPE_REQ12 にする。
    fn ok(&self) -> ValidNarrowedTypesCase {
        ValidNarrowedTypesCase {
            calls: Box::new(Disjoint),
            names: names(
                "model M { }\nclassify K of M { A; B; }\nstate s: M on K.A;\n",
                "",
            ),
            then: then(|got| assert_eq!(place(only(got, "TYPE_REQ12", PATH)), (3, "M"))),
        }
    }
}

impl ValidPlacedValuesCalls for Disjoint {
    fn subset(&self, _: &Names, _: &Type, _: &Type) -> Result<bool, Error> {
        Ok(false)
    }
}

impl ValidPlacedValuesCases for Cases {
    /// 口が、部分集合でないと答える: 葉は、引数の型と等しい型の値も、TYPE_REQ4 にする。
    fn ok(&self) -> ValidPlacedValuesCase {
        ValidPlacedValuesCase {
            calls: Box::new(Disjoint),
            names: names(
                "model M { }\nfn take(m: M);\nfn f(m: M) {\n  take(m);\n}\n",
                "",
            ),
            then: then(|got| assert_eq!(place(only(got, "TYPE_REQ4", PATH)), (4, "m"))),
        }
    }
}

impl ValidAppliedValuesCalls for Disjoint {
    fn subset(&self, _: &Names, _: &Type, _: &Type) -> Result<bool, Error> {
        Ok(false)
    }
}

impl ValidApplicationTargetsCases for Cases {
    /// model に付けた、op のデコレータと、付けられるデコレータ: 前のものだけが、DEC_REQ1。
    fn ok(&self) -> ValidApplicationTargetsCase {
        ValidApplicationTargetsCase {
            names: names(
                "decorator fn onlyOp();\ndecorator onModel for model;\n@onlyOp\n@onModel\nmodel M { }\n",
                "",
            ),
            then: then(|got| assert_eq!(place(only(got, "DEC_REQ1", PATH)), (3, "onlyOp"))),
        }
    }
}

impl ValidApplicationArgumentsCases for Cases {
    /// 引数を渡さない適用と、渡した適用: 前のものだけが、DEC_REQ11。
    fn ok(&self) -> ValidApplicationArgumentsCase {
        ValidApplicationArgumentsCase {
            names: names(
                "decorator fn d(code: int);\n@d\nfn f();\n@d(1)\nfn g();\n",
                "",
            ),
            then: then(|got| assert_eq!(place(only(got, "DEC_REQ11", PATH)), (2, "d"))),
        }
    }
}

impl ValidAppliedNamesCalls for Disjoint {
    fn subset(&self, _: &Names, _: &Type, _: &Type) -> Result<bool, Error> {
        Ok(false)
    }
}

impl ValidAppliedNamesCases for Cases {
    /// 口が、部分集合でないと答える: 葉は、`any ambient of string` の引数に渡した、string の ambient の値も、DEC_REQ7 にする。
    fn ok(&self) -> ValidAppliedNamesCase {
        ValidAppliedNamesCase {
            calls: Box::new(Disjoint),
            names: names(
                "ambient base: string;\ndecorator fn d(x: any ambient of string);\n@d(base)\nfn f();\n",
                "",
            ),
            then: then(|got| assert_eq!(place(only(got, "DEC_REQ7", PATH)), (3, "base"))),
        }
    }
}

impl ValidAppliedValuesCases for Cases {
    /// 口が、部分集合でないと答える: 葉は、引数の型と等しい型の値も、TYPE_REQ4 にする。
    fn ok(&self) -> ValidAppliedValuesCase {
        ValidAppliedValuesCase {
            calls: Box::new(Disjoint),
            names: names("decorator fn d(x: string);\n@d(\"a\")\nfn f();\n", ""),
            then: then(|got| assert_eq!(place(only(got, "TYPE_REQ4", PATH)), (2, "\"a\""))),
        }
    }
}

impl ValidCommentTagsCalls for Disjoint {
    fn subset(&self, _: &Names, _: &Type, _: &Type) -> Result<bool, Error> {
        Ok(false)
    }
}

impl ValidCommentTagsCases for Cases {
    /// 引数にある名前と、ない名前の `@param`: 後ろのものだけが、DOC_REQ1。
    fn ok(&self) -> ValidCommentTagsCase {
        ValidCommentTagsCase {
            calls: Box::new(Disjoint),
            names: names(
                "/**\n * @param a ある\n * @param nope ない\n */\nfn f(a: string);\n",
                "",
            ),
            then: then(|got| assert_eq!(place(only(got, "DOC_REQ1", PATH)), (3, "nope"))),
        }
    }
}

impl ValidRowsCases for Cases {
    /// 行の分類のケースでない名前を、行の遷移に書いた効果: その名前が、STATE_REQ7。
    fn ok(&self) -> ValidRowsCase {
        ValidRowsCase {
            names: names(
                "state s: list<string>;\nclassify C of string { A; B; }\neffect fn a(row: string): effects s.put as C.A;\neffect fn b(row: string): effects s.put as C.X;\n",
                "",
            ),
            then: then(|got| assert_eq!(place(only(got, "STATE_REQ7", PATH)), (4, "X"))),
        }
    }
}

impl ValidOpClausesCases for Cases {
    /// 本体を持たず、`reads` の節を書いた op: その節の、最初の名前が、STATE_REQ5。
    fn ok(&self) -> ValidOpClausesCase {
        ValidOpClausesCase {
            names: names(
                "namespace a {\n  state rows: list<string>;\n  fn find(): string? reads rows;\n}\n",
                "",
            ),
            then: then(|got| assert_eq!(place(only(got, "STATE_REQ5", PATH)), (3, "rows"))),
        }
    }
}

impl ValidNeverOpsCases for Cases {
    /// 引数を持つ、`never` を返す op: その引数の名前が、THROWS_REQ1。
    fn ok(&self) -> ValidNeverOpsCase {
        ValidNeverOpsCase {
            names: names(
                "namespace a {\n  exception E;\n  fn fail(why: string): never throws E;\n}\n",
                "",
            ),
            then: then(|got| assert_eq!(place(only(got, "THROWS_REQ1", PATH)), (3, "why"))),
        }
    }
}

impl ValidRelationsCalls for Disjoint {
    fn subset(&self, _: &Names, _: &Type, _: &Type) -> Result<bool, Error> {
        Ok(false)
    }
}

impl ValidRelationsCases for Cases {
    /// 効果の後ろで投げる例外に、`prevents effects` を書いた op: その宣言の始まりが、REL_REQ3。
    fn ok(&self) -> ValidRelationsCase {
        ValidRelationsCase {
            calls: Box::new(Disjoint),
            names: names(
                "namespace a {\n  state s: list<string>;\n  effect fn e(): effects s.post;\n  exception E;\n  fn fail(): throws E;\n  fn w(): throws E prevents effects {\n    e();\n    fail();\n  }\n}\n",
                "",
            ),
            then: then(|got| assert_eq!(place(only(got, "REL_REQ3", PATH)), (6, ""))),
        }
    }
}

impl ValidBindsCases for Cases {
    /// 一つの op の、二つの引数に当たる `bind`: その状態の名前が、BIND_REQ1。
    fn ok(&self) -> ValidBindsCase {
        ValidBindsCase {
            names: names(
                "namespace a {\n  scalar Token extends string;\n  state token: single<Token>;\n  bind token to a.*;\n  fn g(x: Token, y: Token);\n}\n",
                "",
            ),
            then: then(|got| assert_eq!(place(only(got, "BIND_REQ1", PATH)), (4, "token"))),
        }
    }
}

impl ValidDecoratorDeclsCases for Cases {
    /// 本体を持ち、包む相手を受ける引数を持たない `decorator fn`: DEC_REQ24。
    fn ok(&self) -> ValidDecoratorDeclsCase {
        ValidDecoratorDeclsCase {
            names: names("fn note();\ndecorator fn bodied() {\n  note();\n}\n", ""),
            then: then(|got| assert_eq!(place(only(got, "DEC_REQ24", PATH)), (2, "bodied"))),
        }
    }
}
