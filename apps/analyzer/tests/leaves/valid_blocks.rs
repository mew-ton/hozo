use super::*;

impl ValidBlocksCases for Cases {
    /// 語彙の名前空間に、仕様が書いたブロック: ブロックに書いた名前が、RES_REQ8。
    fn ok(&self) -> ValidBlocksCase {
        ValidBlocksCase {
            names: names(
                "namespace v {\n  model Y { id: string; }\n}\n",
                "namespace v {\n  model X { id: string; }\n}\n",
            ),
            then: then(|got| assert_eq!(place(only(got, "RES_REQ8", PATH)), (1, "v"))),
        }
    }
}

impl ValidSimilarCases for Cases {
    /// 大文字と小文字だけが違う名前の、宣言二つ: 後ろの宣言の名前が、RES_REQ11。
    fn ok(&self) -> ValidSimilarCase {
        ValidSimilarCase {
            names: names(
                "model Order { id: string; }\nmodel ORDER { id: string; }\n",
                "",
            ),
            then: then(|got| assert_eq!(place(only(got, "RES_REQ11", PATH)), (2, "ORDER"))),
        }
    }
}

impl ValidMembersCases for Cases {
    /// 同じ名前のフィールド二つ: 後ろのフィールドの名前が、RES_REQ12。
    fn ok(&self) -> ValidMembersCase {
        ValidMembersCase {
            names: names("model M {\n  id: string;\n  id: int;\n}\n", ""),
            then: then(|got| assert_eq!(place(only(got, "RES_REQ12", PATH)), (3, "id"))),
        }
    }
}

impl ValidFoundCases for Cases {
    /// 指す宣言のない型の名前: その名前が、RES_REQ1。
    fn ok(&self) -> ValidFoundCase {
        ValidFoundCase {
            names: names("model M { x: Nope; }\n", ""),
            then: then(|got| assert_eq!(place(only(got, "RES_REQ1", PATH)), (1, "Nope"))),
        }
    }
}

impl ValidAcceptedCases for Cases {
    /// 型の式に書いた、例外の名前: その名前が、RES_REQ4。
    fn ok(&self) -> ValidAcceptedCase {
        ValidAcceptedCase {
            names: names("exception E;\nmodel M { x: E; }\n", ""),
            then: then(|got| assert_eq!(place(only(got, "RES_REQ4", PATH)), (2, "E"))),
        }
    }
}

impl ValidReachedCases for Cases {
    /// 型の式に書いた、model の先を辿る名前: 辿れない要素が、RES_REQ3。
    fn ok(&self) -> ValidReachedCase {
        ValidReachedCase {
            names: names("model M { id: string; }\nmodel N { x: M.id; }\n", ""),
            then: then(|got| assert_eq!(place(only(got, "RES_REQ3", PATH)), (2, "id"))),
        }
    }
}

impl ValidUnambiguousCases for Cases {
    /// 名前空間の名前でも、宣言の名前でもある所を通る名前: その名前が、RES_REQ2。
    fn ok(&self) -> ValidUnambiguousCase {
        ValidUnambiguousCase {
            names: names(
                "namespace a {\n  model X { id: string; }\n  namespace X { model Y { id: string; } }\n}\nmodel M { v: a.X; }\n",
                "",
            ),
            then: then(|got| assert_eq!(place(only(got, "RES_REQ2", PATH)), (5, "a.X"))),
        }
    }
}

impl ResolvedCases for Cases {
    /// 同じファイルの宣言を指す名前と、見つからない名前: 参照は、見つかった名前の一つだけ。
    fn ok(&self) -> ResolvedCase {
        ResolvedCase {
            calls: Box::new(Disjoint),
            names: names("model A { id: string; }\nmodel B { a: A; n: Nope; }\n", ""),
            then: then(|got: &Got<Vec<Reference>>| {
                let references = value(got);
                assert_eq!(references.len(), 1, "{references:?}");
                assert_eq!(references[0].file, PATH);
                assert_eq!(references[0].name.text, "A");
                assert_eq!(references[0].name.range.start.line, 2);
                assert_eq!(references[0].target.file, PATH);
                assert_eq!(references[0].target.namespace, "");
                assert_eq!(references[0].target.name.text, "A");
                assert_eq!(references[0].target.name.range.start.line, 1);
            }),
        }
    }
}

impl ValidScalarBasesCases for Cases {
    /// 型の式が、名前だけでない `extends` の先: 型の式の最初の字句が、TYPE_REQ9。
    fn ok(&self) -> ValidScalarBasesCase {
        ValidScalarBasesCase {
            names: names("scalar S extends string;\nscalar L extends S[];\n", ""),
            then: then(|got| assert_eq!(place(only(got, "TYPE_REQ9", PATH)), (2, "S"))),
        }
    }
}

impl ValidModelBasesCases for Cases {
    /// 元の model にないフィールドの `override`: そのフィールドの名前が、TYPE_REQ10。
    fn ok(&self) -> ValidModelBasesCase {
        ValidModelBasesCase {
            names: names(
                "model B { id: string; }\nmodel D extends B { override nope: never; }\n",
                "",
            ),
            then: then(|got| assert_eq!(place(only(got, "TYPE_REQ10", PATH)), (2, "nope"))),
        }
    }
}

impl ValidIndexKeysCases for Cases {
    /// `string` でないキーの型: その型の式の最初の字句が、TYPE_REQ11。
    fn ok(&self) -> ValidIndexKeysCase {
        ValidIndexKeysCase {
            names: names("model M { [k: int]: string; }\n", ""),
            then: then(|got| assert_eq!(place(only(got, "TYPE_REQ11", PATH)), (1, "int"))),
        }
    }
}

impl ValidKnownTypesCases for Cases {
    /// union のアームの型の `unknown`: その型の式の最初の字句が、TYPE_REQ20。
    fn ok(&self) -> ValidKnownTypesCase {
        ValidKnownTypesCase {
            names: names("union U { A: string; B: unknown; }\n", ""),
            then: then(|got| assert_eq!(place(only(got, "TYPE_REQ20", PATH)), (1, "unknown"))),
        }
    }
}

impl ValidInspectableTypesCases for Cases {
    /// model のフィールドの型の、ambient の型: その型の式の最初の字句が、TYPE_REQ24。
    fn ok(&self) -> ValidInspectableTypesCase {
        ValidInspectableTypesCase {
            names: names("ambient scalar T;\nmodel M { t: T; }\n", ""),
            then: then(|got| assert_eq!(place(only(got, "TYPE_REQ24", PATH)), (2, "T"))),
        }
    }
}

impl ValidAddedFieldsCases for Cases {
    /// 元の model にある名前のフィールド: その名前が、TYPE_REQ13。
    fn ok(&self) -> ValidAddedFieldsCase {
        ValidAddedFieldsCase {
            names: names(
                "model B { id: string; }\nmodel D extends B { id: int; }\n",
                "",
            ),
            then: then(|got| assert_eq!(place(only(got, "TYPE_REQ13", PATH)), (2, "id"))),
        }
    }
}

impl ValidOverrideTypesCases for Cases {
    /// 元の型から変えられない型: その型の式の最初の字句が、TYPE_REQ14。
    fn ok(&self) -> ValidOverrideTypesCase {
        ValidOverrideTypesCase {
            names: names(
                "model B { id: string; }\nmodel D extends B { override id: int; }\n",
                "",
            ),
            then: then(|got| assert_eq!(place(only(got, "TYPE_REQ14", PATH)), (2, "int"))),
        }
    }
}

impl ValidExceptionShapesCases for Cases {
    /// 形が scalar の exception: その形の名前が、TYPE_REQ21。
    fn ok(&self) -> ValidExceptionShapesCase {
        ValidExceptionShapesCase {
            names: names(
                "model M { }\nscalar S extends string;\nexception A: M { return { }; }\nexception B: S { return \"x\"; }\n",
                "",
            ),
            then: then(|got| assert_eq!(place(only(got, "TYPE_REQ21", PATH)), (4, "S"))),
        }
    }
}

impl ValidTransitionsCases for Cases {
    /// 状態の分類のケースでない名前を、遷移の後に書いた効果: その名前が、STATE_REQ4。
    fn ok(&self) -> ValidTransitionsCase {
        ValidTransitionsCase {
            names: names(
                "state s: list<string>;\nclassify C of s { A; B; }\neffect fn a(): effects C as A -> B;\neffect fn b(): effects C as A -> Paid;\n",
                "",
            ),
            then: then(|got| assert_eq!(place(only(got, "STATE_REQ4", PATH)), (4, "Paid"))),
        }
    }
}

impl ValidResultsCases for Cases {
    /// `void` を返す read: その語が、TYPE_REQ17。
    fn ok(&self) -> ValidResultsCase {
        ValidResultsCase {
            names: names(
                "state rows: list<string>;\nread fn a(): string[] reads rows;\nread fn b(): void reads rows;\n",
                "",
            ),
            then: then(|got| assert_eq!(place(only(got, "TYPE_REQ17", PATH)), (3, "void"))),
        }
    }
}

impl ValidClassifySubjectsCases for Cases {
    /// 対象を二つ並べた classify の、state でない型の式: その最初の字句が、CLS_REQ3。
    fn ok(&self) -> ValidClassifySubjectsCase {
        ValidClassifySubjectsCase {
            names: names(
                "model M { }\nstate items: list<M>;\nclassify A of items { X; }\nclassify B of items, M { X; }\n",
                "",
            ),
            then: then(|got| assert_eq!(place(only(got, "CLS_REQ3", PATH)), (4, "M"))),
        }
    }
}

impl ValidOpSubjectsCases for Cases {
    /// 戻り値を書かない fn を対象にした classify: 対象の名前が、CLS_REQ4。
    fn ok(&self) -> ValidOpSubjectsCase {
        ValidOpSubjectsCase {
            names: names(
                "fn find(): string;\nfn run();\nclassify A of find { X; }\nclassify B of run { X; }\n",
                "",
            ),
            then: then(|got| assert_eq!(place(only(got, "CLS_REQ4", PATH)), (4, "run"))),
        }
    }
}

impl ValidCaseSubjectsCases for Cases {
    /// 対象と違う型を、`as` の前に書いたケース: その型の式の最初の字句が、CLS_REQ5。
    fn ok(&self) -> ValidCaseSubjectsCase {
        ValidCaseSubjectsCase {
            names: names(
                "model M { }\nclassify A of M? { Has: M? as M; }\nclassify B of M? { Has: M as M; }\n",
                "",
            ),
            then: then(|got| assert_eq!(place(only(got, "CLS_REQ5", PATH)), (3, "M"))),
        }
    }
}

impl ViewedCases for Cases {
    /// 別の名前空間から見ると、`outer throws` の例外が入り、その名前空間の `bind` が当たる引数が、除かれる。
    fn ok(&self) -> ViewedCase {
        let content = "namespace a {\n  exception E;\n  decorator fn d(): outer throws E;\n  export model Tok { v: string; }\n  @d\n  export fn run(t: Tok, n: string): void;\n}\nnamespace b {\n  state cur: single<a.Tok>;\n  bind cur to a.*;\n}\n";
        let file = SourceFile {
            path: PATH.to_string(),
            content: content.to_string(),
        };
        let analysis = ops().analyze(&vec![file], &vec![], &vec![]);
        ViewedCase {
            program: analysis.expect("analyze").program,
            viewer: "b".to_string(),
            then: then(|got: &Got<Viewed>| {
                let seen = &value(got).ops.0["a.run"];
                assert_eq!(seen.exceptions, ["a.E"]);
                assert_eq!(seen.bound.len(), 1);
                assert_eq!(seen.params.len(), 1);
                assert_eq!(seen.params[0].name, "n");
            }),
        }
    }
}
