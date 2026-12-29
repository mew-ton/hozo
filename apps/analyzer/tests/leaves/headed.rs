use super::*;

impl HeadedCases for Cases {
    /// 口が、どの宣言にも、誤りと答える: 葉は、答えを、宣言ごとに段 2 の誤りにし、宣言の木を作らない。
    fn ok(&self) -> HeadedCase {
        let judges = Judges::rejecting();
        let seen = judges.clone();
        HeadedCase {
            calls: Box::new(judges),
            scoped: scoped("model M { id: string; }\nfn f();\n"),
            then: then(move |got| {
                assert_eq!(seen.seen().len(), 2, "求めた判定は、宣言ごとに一つ");
                let wired = after_head(value(got));
                let mistakes = Analyzer.mistakes(&wired).expect("mistakes");
                assert_eq!(mistakes.heads, vec![misplaced(), misplaced()]);
                assert!(Analyzer.trees_of(&wired).expect("trees_of").is_empty());
            }),
        }
    }
}

impl WiredCases for Cases {
    /// 口が、どの単位にも、誤りがないと答える: 葉は、本体を読み、段 3 の誤りを持たない。
    fn ok(&self) -> WiredCase {
        let judges = Judges::passing();
        let seen = judges.clone();
        WiredCase {
            calls: Box::new(judges),
            headed: headed("fn f() {\n  g();\n  h();\n}\n"),
            then: then(move |got| {
                assert!(!seen.seen().is_empty(), "本体の単位ごとに、判定を求める");
                let wired = value(got);
                let mistakes = Analyzer.mistakes(wired).expect("mistakes");
                assert_eq!(mistakes.bodies, vec![]);
                assert_eq!(Analyzer.trees_of(wired).expect("trees_of").len(), 1);
            }),
        }
    }
}

impl MistakesCases for Cases {
    /// 段ごとに一つずつ誤りのある仕様: 誤りは、段ごとに分かれる。
    fn ok(&self) -> MistakesCase {
        MistakesCase {
            wired: wired("namespace 1 { }\nmodel M { id string; }\nfn f() {\n  g()\n  h();\n}\n"),
            then: then(|got: &Got<Mistakes>| {
                let mistakes = value(got);
                assert_eq!(mistakes.scopes.len(), 1);
                assert_eq!(found(&mistakes.scopes[0], "SYN_REQ3"), "1");
                assert_eq!(mistakes.heads.len(), 1);
                assert_eq!(found(&mistakes.heads[0], "SYN_REQ3"), "string");
                assert_eq!(mistakes.bodies.len(), 1);
                assert_eq!(found(&mistakes.bodies[0], "SYN_REQ3"), "h");
            }),
        }
    }
}

impl TreesOfCases for Cases {
    /// 誤りのない宣言二つ: 木は、宣言ごとに一つ。
    fn ok(&self) -> TreesOfCase {
        TreesOfCase {
            wired: wired("model M { id: string; }\nfn f();\n"),
            then: then(|got: &Got<Vec<Tree>>| assert_eq!(value(got).len(), 2)),
        }
    }
}

impl OutlinedCases for Cases {
    /// 名前空間のブロックの中の宣言一つ: ブロックが、宣言を、子に持つ。
    fn ok(&self) -> OutlinedCase {
        OutlinedCase {
            wired: wired("namespace a {\n  fn f();\n}\n"),
            then: then(|got: &Got<Vec<Symbol>>| {
                let found = value(got);
                assert_eq!(found.len(), 1);
                assert_eq!(found[0].children.len(), 1);
            }),
        }
    }
}

impl IndexedCases for Cases {
    /// 語彙の宣言を指す、仕様の名前: 材料は、仕様と語彙の両方の宣言を持ち、名前は、語彙の宣言に解決する。
    fn ok(&self) -> IndexedCase {
        IndexedCase {
            spec: wired("model M { x: v.X; }\n"),
            vocabulary: vocabulary("namespace v {\n  model X { id: string; }\n}\n"),
            then: then(|got: &Got<Names>| {
                let names = value(got);
                let references = Analyzer.resolved(&Disjoint, names).expect("resolved");
                assert_eq!(references.len(), 1, "{references:?}");
                assert_eq!(references[0].file, PATH);
                assert_eq!(references[0].name.text, "v.X");
                assert_eq!(references[0].target.file, VOCABULARY);
                assert_eq!(references[0].target.namespace, "v");
                assert_eq!(references[0].target.name.text, "X");
                assert_eq!(Analyzer.valid_found(names).expect("valid_found"), vec![]);
            }),
        }
    }
}

/// 別のプロジェクトのファイルのパス。
pub(super) const FOREIGN: &str = "other/b.hozo";

/// 別のプロジェクト一つ: `dir` は `other`、ファイルは、一つ。
pub(super) fn projects(direct: bool, content: &str) -> Vec<ProjectFiles> {
    vec![ProjectFiles {
        dir: "other".to_string(),
        direct,
        files: vec![SourceFile {
            path: FOREIGN.to_string(),
            content: content.to_string(),
        }],
    }]
}

/// 名前の段の材料: 仕様のファイル一つと、別のプロジェクト一つ。
pub(super) fn names_across(spec: &str, direct: bool, foreign: &str) -> Names {
    let projects = projects(direct, foreign);
    let files = Analyzer.foreign_files(&projects).expect("foreign_files");
    Analyzer
        .joined(&names(spec, ""), &read(files), &projects)
        .expect("joined")
}

/// ファイル `file` を指す、重要度 `severity` の診断。
pub(super) fn diagnostic(severity: Severity, file: &str) -> Diagnostic {
    Diagnostic {
        severity,
        code: "RES_REQ1".to_string(),
        message: "fake".to_string(),
        file: Some(file.to_string()),
        range: None,
    }
}

impl ForeignFilesCases for Cases {
    /// プロジェクト二つ: ファイルは、プロジェクトを渡した順で、その中は、ファイルの順。
    fn ok(&self) -> ForeignFilesCase {
        let file = |path: &str| SourceFile {
            path: path.to_string(),
            content: String::new(),
        };
        let project = |dir: &str, files: Vec<SourceFile>| ProjectFiles {
            dir: dir.to_string(),
            direct: true,
            files,
        };
        ForeignFilesCase {
            projects: vec![
                project("z", vec![file("z/2.hozo"), file("z/1.hozo")]),
                project("a", vec![file("a/1.hozo")]),
            ],
            then: then(|got: &Got<Vec<SourceFile>>| {
                let paths: Vec<&str> = value(got).iter().map(|file| file.path.as_str()).collect();
                assert_eq!(paths, vec!["z/2.hozo", "z/1.hozo", "a/1.hozo"]);
            }),
        }
    }
}

impl JoinedCases for Cases {
    /// 別のプロジェクトの宣言を指す、仕様の名前: 材料は、別のプロジェクトの宣言を持ち、名前は、その宣言に解決する。
    fn ok(&self) -> JoinedCase {
        let projects = projects(
            true,
            "namespace b {\n  export model Item { id: string; }\n}\n",
        );
        let files = Analyzer.foreign_files(&projects).expect("foreign_files");
        JoinedCase {
            names: names("model M { item: b.Item; }\n", ""),
            foreign: read(files),
            projects,
            then: then(|got: &Got<Names>| {
                let names = value(got);
                let references = Analyzer.resolved(&Disjoint, names).expect("resolved");
                assert_eq!(references.len(), 1, "{references:?}");
                assert_eq!(references[0].file, PATH);
                assert_eq!(references[0].target.file, FOREIGN);
                assert_eq!(references[0].target.namespace, "b");
                assert_eq!(references[0].target.name.text, "Item");
                assert_eq!(Analyzer.valid_found(names).expect("valid_found"), vec![]);
            }),
        }
    }
}

impl ValidVisibleCases for Cases {
    /// 別のプロジェクトの、`export` でない宣言を指す、仕様の名前: その名前が、RES_REQ1。`export` の宣言を指す名前は、当たらない。
    fn ok(&self) -> ValidVisibleCase {
        ValidVisibleCase {
            names: names_across(
                "model M {\n  item: b.Item;\n  secret: b.Secret;\n}\n",
                true,
                "namespace b {\n  export model Item { id: string; }\n  model Secret { item: Item; }\n}\n",
            ),
            then: then(|got| assert_eq!(place(only(got, "RES_REQ1", PATH)), (3, "b.Secret"))),
        }
    }
}

impl KeptCases for Cases {
    /// 仕様、別のプロジェクト、ファイルを持たない診断: 別のプロジェクトのファイルのものだけを、落とす。並びは、そのまま。
    fn ok(&self) -> KeptCase {
        let nowhere = Diagnostic {
            file: None,
            ..diagnostic(Severity::Error, PATH)
        };
        let given = vec![
            diagnostic(Severity::Warning, PATH),
            diagnostic(Severity::Error, FOREIGN),
            nowhere.clone(),
            diagnostic(Severity::Error, PATH),
        ];
        let want = vec![given[0].clone(), nowhere, given[3].clone()];
        KeptCase {
            diagnostics: given,
            names: names_across("", true, "namespace b {}\n"),
            then: then(move |got: &Got<Vec<Diagnostic>>| assert_eq!(value(got), &want)),
        }
    }
}

impl UnreadableCases for Cases {
    /// プロジェクト三つ: error の診断のあるものの `dir` だけを、渡した順で返す。warning の診断と、仕様のファイルの診断は、数えない。
    fn ok(&self) -> UnreadableCase {
        let project = |dir: &str| ProjectFiles {
            dir: dir.to_string(),
            direct: true,
            files: vec![SourceFile {
                path: format!("{dir}/x.hozo"),
                content: String::new(),
            }],
        };
        let projects = vec![project("z"), project("m"), project("a")];
        let files = Analyzer.foreign_files(&projects).expect("foreign_files");
        let joined = Analyzer.joined(&names("", ""), &read(files), &projects);
        UnreadableCase {
            diagnostics: vec![
                diagnostic(Severity::Error, PATH),
                diagnostic(Severity::Error, "a/x.hozo"),
                diagnostic(Severity::Warning, "m/x.hozo"),
                diagnostic(Severity::Error, "z/x.hozo"),
                diagnostic(Severity::Error, "z/x.hozo"),
            ],
            names: joined.expect("joined"),
            then: then(|got: &Got<Vec<String>>| {
                assert_eq!(value(got), &vec!["z".to_string(), "a".to_string()]);
            }),
        }
    }
}

impl ValidUniqueCases for Cases {
    /// 同じ名前の、仕様の宣言二つ: 後ろの宣言の名前が、RES_REQ6。
    fn ok(&self) -> ValidUniqueCase {
        ValidUniqueCase {
            names: names("model M { id: string; }\nmodel M { id: string; }\n", ""),
            then: then(|got| assert_eq!(place(only(got, "RES_REQ6", PATH)), (2, "M"))),
        }
    }
}

impl ValidVocabularyUniqueCases for Cases {
    /// 同じ名前の、語彙の宣言二つ: 後ろの宣言の名前が、NS_REQ3。
    fn ok(&self) -> ValidVocabularyUniqueCase {
        ValidVocabularyUniqueCase {
            names: names(
                "",
                "namespace v {\n  model X { id: string; }\n  model X { id: string; }\n}\n",
            ),
            then: then(|got| assert_eq!(place(only(got, "NS_REQ3", VOCABULARY)), (3, "X"))),
        }
    }
}

impl ValidCoreNamesCases for Cases {
    /// 核の型の名前の、model の宣言: その名前が、RES_REQ7。
    fn ok(&self) -> ValidCoreNamesCase {
        ValidCoreNamesCase {
            names: names("model string { text: int; }\n", ""),
            then: then(|got| assert_eq!(place(only(got, "RES_REQ7", PATH)), (1, "string"))),
        }
    }
}
