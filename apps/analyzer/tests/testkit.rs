//! IR 生成のツールの、葉の単体テスト（`spec/analyzer.hozo`）。
//!
//! 生成した口（`hozo_analyzer::generated::testkit`）の、葉ごとのケース（`LeafCases`）を実装する。`calls` の op（`scoped`、
//! `headed`、`wired`）のケースには、`calls` の相手の口（`ScopedCalls`、`HeadedCalls`、`WiredCalls`）のにせもの `Judges` を渡す
//! （決定 LANG_ADR505）。期待する値は、葉と型の説明から、手で書く。
//!
//! - 構文の規則ごとの入力と、診断の位置は、`tests/requirements.rs` と `tests/rules.rs` が確かめる。ここでは、段の葉が、単位ごとに
//!   口へ判定を求め、口の答えに従うこと（`Requirement.ANALYZER_REQ4`）を確かめる。
//! - 判定の葉（`validScope`、`validHead`、`validBody`）に渡す単位（`Code`）は、クレートの外では作れないので、段の葉に、答えを覚える
//!   にせものを渡して、受け取る。
//! - 名前の段の葉（`validUnique` など）に渡す材料（`Names`）も、クレートの外では作れないので、葉 `indexed` で作る。名前の段の
//!   判定の葉は、それぞれ、自分の規則の誤りだけを返すことを確かめる。
//! - メッセージの文面は、実装が決めるので、比べない。

use std::cell::RefCell;
use std::rc::Rc;

use hozo_analyzer::generated::testkit::*;
use hozo_analyzer::generated::{
    BuiltCalls, Code, Headed, HeadedCalls, Leaves, Mistakes, Names, Output, ParseError,
    ProjectFiles, Reference, ResolvedCalls, Scoped, ScopedCalls, Symbol, Token, Tree,
    ValidAppliedValuesCalls, ValidCaseTypesCalls, ValidCommentTagsCalls, ValidNarrowedTypesCalls,
    ValidPlacedValuesCalls, ValidRelationsCalls, Viewed, Wired, WiredCalls,
};
use hozo_analyzer::{ops, Analyzer};
use hozo_common::generated::{Diagnostic, Position, Range, Severity, SourceFile};
use hozo_ir::generated::{
    Decl, Entry, NamespaceConfig, NamespaceConfigs, OptionalType, Program, RefType, Seams,
    TranspilerOptions, Type,
};
use hozo_runtime::Error;

/// 渡すファイルのパス。
const PATH: &str = "spec/a.hozo";

/// 渡す語彙のファイルのパス。
const VOCABULARY: &str = "hozo:plugin/v/spec/v.hozo";

type Got<T> = Result<T, Error>;
type Then<T> = Option<Box<dyn Fn(&Got<T>)>>;

fn then<T>(check: impl Fn(&Got<T>) + 'static) -> Then<T> {
    Some(Box::new(check))
}

/// 葉が返した値。誤りなら、落とす。
fn value<T>(got: &Got<T>) -> &T {
    match got {
        Ok(value) => value,
        Err(err) => panic!("want a value, got {err}"),
    }
}

fn files(content: &str) -> Vec<SourceFile> {
    vec![SourceFile {
        path: PATH.to_string(),
        content: content.to_string(),
    }]
}

/// コード `code` の誤り。位置は、どの単位にも当たらない字句。
fn error(code: &str) -> ParseError {
    ParseError {
        code: code.to_string(),
        file: PATH.to_string(),
        at: Token {
            text: "fake".to_string(),
            range: Range {
                start: Position { line: 9, col: 1 },
                end: Position { line: 9, col: 5 },
            },
        },
        message: "にせもの".to_string(),
    }
}

/// にせものが答える、順序の違反。
fn misplaced() -> ParseError {
    error("SYN_REQ3")
}

/// `calls` の相手の口のにせもの: 受けた単位を、受けた順に覚え、どの単位にも、決めた答えを返す。`fail` なら、誤りを返す。
#[derive(Clone)]
struct Judges {
    seen: Rc<RefCell<Vec<Code>>>,
    answer: Vec<ParseError>,
    fail: bool,
}

impl Judges {
    /// どの単位にも、誤りがないと答える。
    fn passing() -> Judges {
        Judges {
            seen: Rc::default(),
            answer: vec![],
            fail: false,
        }
    }

    /// どの単位にも、順序の違反（`misplaced`）と答える。
    fn rejecting() -> Judges {
        Judges {
            answer: vec![misplaced()],
            ..Judges::passing()
        }
    }

    /// 判定を求められたら、答えずに、誤りを返す。
    fn failing() -> Judges {
        Judges {
            fail: true,
            ..Judges::passing()
        }
    }

    fn answer(&self, code: &Code) -> Result<Vec<ParseError>, Error> {
        self.seen.borrow_mut().push(code.clone());
        if self.fail {
            return Err(Error::other(std::io::Error::other("judge failed")));
        }
        Ok(self.answer.clone())
    }

    fn seen(&self) -> Vec<Code> {
        self.seen.borrow().clone()
    }
}

impl ScopedCalls for Judges {
    fn valid_scope(&self, code: &Code) -> Result<Vec<ParseError>, Error> {
        self.answer(code)
    }
}

impl HeadedCalls for Judges {
    fn valid_head(&self, code: &Code) -> Result<Vec<ParseError>, Error> {
        self.answer(code)
    }
}

impl WiredCalls for Judges {
    fn valid_body(&self, code: &Code) -> Result<Vec<ParseError>, Error> {
        self.answer(code)
    }
}

/// 段 1 から段 3 までを、本物の判定で、通す。
fn scoped(content: &str) -> Scoped {
    Analyzer.scoped(&ops(), &files(content)).expect("scoped")
}

fn headed(content: &str) -> Headed {
    Analyzer.headed(&ops(), &scoped(content)).expect("headed")
}

fn wired(content: &str) -> Wired {
    read(files(content))
}

/// ファイルの並びを、段 1 から段 3 まで、本物の判定で、通す。
fn read(files: Vec<SourceFile>) -> Wired {
    let scoped = Analyzer.scoped(&ops(), &files).expect("scoped");
    let headed = Analyzer.headed(&ops(), &scoped).expect("headed");
    Analyzer.wired(&ops(), &headed).expect("wired")
}

/// 語彙のファイル一つを、読んだもの。
fn vocabulary(content: &str) -> Wired {
    read(vec![SourceFile {
        path: VOCABULARY.to_string(),
        content: content.to_string(),
    }])
}

/// 名前の段の材料: 仕様のファイル一つと、語彙のファイル一つ（空なら、語彙のファイルはない）。
fn names(spec: &str, supplied: &str) -> Names {
    let supplied = if supplied.is_empty() {
        read(vec![])
    } else {
        vocabulary(supplied)
    };
    Analyzer.indexed(&wired(spec), &supplied).expect("indexed")
}

/// 段 1 を、本物の判定で通した後の、段 2 と段 3。
fn rest(scoped: &Scoped) -> Mistakes {
    let headed = Analyzer.headed(&ops(), scoped).expect("headed");
    let wired = Analyzer.wired(&ops(), &headed).expect("wired");
    Analyzer.mistakes(&wired).expect("mistakes")
}

/// 段 2 を通した後の、段 3。
fn after_head(headed: &Headed) -> Wired {
    Analyzer.wired(&ops(), headed).expect("wired")
}

/// 段ごとの葉が、にせものに求めた単位。
fn scope_codes(content: &str) -> Vec<Code> {
    let judges = Judges::passing();
    Analyzer.scoped(&judges, &files(content)).expect("scoped");
    judges.seen()
}

fn head_codes(content: &str) -> Vec<Code> {
    let judges = Judges::passing();
    Analyzer.headed(&judges, &scoped(content)).expect("headed");
    judges.seen()
}

fn body_codes(content: &str) -> Vec<Code> {
    let judges = Judges::passing();
    Analyzer.wired(&judges, &headed(content)).expect("wired");
    judges.seen()
}

/// 誤りの位置の字句。コードが `code` でなければ、落とす。
fn found<'a>(error: &'a ParseError, code: &str) -> &'a str {
    assert_eq!(error.code, code, "{error:?}");
    &error.at.text
}

/// 判定の葉が返した、ただ一つの誤り: コードは `code`、ファイルは `file`、メッセージは空でない。
fn only<'a>(got: &'a Got<Vec<ParseError>>, code: &str, file: &str) -> &'a ParseError {
    let errors = value(got);
    assert_eq!(errors.len(), 1, "誤りは、一つ: {errors:?}");
    let error = &errors[0];
    assert_eq!(error.code, code, "{error:?}");
    assert_eq!(error.file, file, "{error:?}");
    assert!(!error.message.is_empty(), "{error:?}");
    error
}

/// 誤りの位置の、行と、字句。
fn place(error: &ParseError) -> (i64, &str) {
    (error.at.range.start.line, error.at.text.as_str())
}

struct Cases;

impl ValidScopeCases for Cases {
    /// 名前の要素が数の、名前空間の頭: 順序の違反で、来た字句は、その数。
    fn ok(&self) -> ValidScopeCase {
        let codes = scope_codes("namespace 1 { }\n");
        assert_eq!(codes.len(), 1, "名前空間の頭だけが、単位");
        ValidScopeCase {
            code: codes[0].clone(),
            then: then(|got| {
                let error = only(got, "SYN_REQ3", PATH);
                assert_eq!(error.at.text, "1");
            }),
        }
    }
}

impl ValidHeadCases for Cases {
    /// 引数の名前の後ろに `:` のない、op の宣言: 順序の違反で、来た字句は、型。
    fn ok(&self) -> ValidHeadCase {
        let codes = head_codes("fn f(x int);\n");
        assert_eq!(codes.len(), 1, "宣言だけが、単位");
        ValidHeadCase {
            code: codes[0].clone(),
            then: then(|got| {
                let error = only(got, "SYN_REQ3", PATH);
                assert_eq!(error.at.text, "int");
            }),
        }
    }
}

impl ValidBodyCases for Cases {
    /// 文の後ろに `;` のない、配線の本体: 文の単位の判定は、順序の違反で、来た字句は、次の文の頭。
    fn ok(&self) -> ValidBodyCase {
        let codes = body_codes("fn f() {\n  g()\n  h();\n}\n");
        let failing: Vec<Code> = codes
            .into_iter()
            .filter(|code| !Analyzer.valid_body(code).expect("valid_body").is_empty())
            .collect();
        assert_eq!(failing.len(), 1, "誤りのある単位は、一つ");
        ValidBodyCase {
            code: failing[0].clone(),
            then: then(|got| {
                let error = only(got, "SYN_REQ3", PATH);
                assert_eq!(error.at.text, "h");
            }),
        }
    }
}

impl ScopedCases for Cases {
    /// 口が、名前空間の頭に、誤りと答える: 葉は、答えを、段 1 の誤りにし、その名前空間の中を、読まない。
    fn ok(&self) -> ScopedCase {
        let judges = Judges::rejecting();
        let seen = judges.clone();
        ScopedCase {
            calls: Box::new(judges),
            files: files("namespace a {\n  model M { id string; }\n}\n"),
            then: then(move |got| {
                assert_eq!(seen.seen().len(), 1, "求めた判定は、名前空間の頭の一つ");
                let mistakes = rest(value(got));
                assert_eq!(mistakes.scopes, vec![misplaced()]);
                assert_eq!(mistakes.heads, vec![], "名前空間の中は、読まない");
            }),
        }
    }
}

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
const FOREIGN: &str = "other/b.hozo";

/// 別のプロジェクト一つ: `dir` は `other`、ファイルは、一つ。
fn projects(direct: bool, content: &str) -> Vec<ProjectFiles> {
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
fn names_across(spec: &str, direct: bool, foreign: &str) -> Names {
    let projects = projects(direct, foreign);
    let files = Analyzer.foreign_files(&projects).expect("foreign_files");
    Analyzer
        .joined(&names(spec, ""), &read(files), &projects)
        .expect("joined")
}

/// ファイル `file` を指す、重要度 `severity` の診断。
fn diagnostic(severity: Severity, file: &str) -> Diagnostic {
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
struct Disjoint;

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

impl ValidAppliedNamesCases for Cases {
    /// union のメンバーの例外と、メンバーでない例外: 後ろのものだけが、DEC_REQ7。
    fn ok(&self) -> ValidAppliedNamesCase {
        ValidAppliedNamesCase {
            names: names(
                "exception E;\nexception G;\nunion Errors { E; }\ndecorator fn onError(error: Errors);\n@onError(E)\nfn f();\n@onError(G)\nfn g();\n",
                "",
            ),
            then: then(|got| assert_eq!(place(only(got, "DEC_REQ7", PATH)), (7, "G"))),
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
type Bases<'a> = Vec<(&'a str, Option<&'a Type>)>;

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

impl LeafCases for Cases {
    fn valid_scope(&self) -> &dyn ValidScopeCases {
        self
    }
    fn valid_head(&self) -> &dyn ValidHeadCases {
        self
    }
    fn valid_body(&self) -> &dyn ValidBodyCases {
        self
    }
    fn scoped(&self) -> &dyn ScopedCases {
        self
    }
    fn headed(&self) -> &dyn HeadedCases {
        self
    }
    fn wired(&self) -> &dyn WiredCases {
        self
    }
    fn mistakes(&self) -> &dyn MistakesCases {
        self
    }
    fn trees_of(&self) -> &dyn TreesOfCases {
        self
    }
    fn outlined(&self) -> &dyn OutlinedCases {
        self
    }
    fn indexed(&self) -> &dyn IndexedCases {
        self
    }
    fn foreign_files(&self) -> &dyn ForeignFilesCases {
        self
    }
    fn joined(&self) -> &dyn JoinedCases {
        self
    }
    fn valid_visible(&self) -> &dyn ValidVisibleCases {
        self
    }
    fn kept(&self) -> &dyn KeptCases {
        self
    }
    fn unreadable(&self) -> &dyn UnreadableCases {
        self
    }
    fn valid_unique(&self) -> &dyn ValidUniqueCases {
        self
    }
    fn valid_vocabulary_unique(&self) -> &dyn ValidVocabularyUniqueCases {
        self
    }
    fn valid_core_names(&self) -> &dyn ValidCoreNamesCases {
        self
    }
    fn valid_blocks(&self) -> &dyn ValidBlocksCases {
        self
    }
    fn valid_similar(&self) -> &dyn ValidSimilarCases {
        self
    }
    fn valid_members(&self) -> &dyn ValidMembersCases {
        self
    }
    fn valid_found(&self) -> &dyn ValidFoundCases {
        self
    }
    fn valid_unambiguous(&self) -> &dyn ValidUnambiguousCases {
        self
    }
    fn valid_accepted(&self) -> &dyn ValidAcceptedCases {
        self
    }
    fn valid_reached(&self) -> &dyn ValidReachedCases {
        self
    }
    fn resolved(&self) -> &dyn ResolvedCases {
        self
    }
    fn valid_scalar_bases(&self) -> &dyn ValidScalarBasesCases {
        self
    }
    fn valid_model_bases(&self) -> &dyn ValidModelBasesCases {
        self
    }
    fn valid_index_keys(&self) -> &dyn ValidIndexKeysCases {
        self
    }
    fn valid_added_fields(&self) -> &dyn ValidAddedFieldsCases {
        self
    }
    fn valid_known_types(&self) -> &dyn ValidKnownTypesCases {
        self
    }
    fn valid_inspectable_types(&self) -> &dyn ValidInspectableTypesCases {
        self
    }
    fn valid_override_types(&self) -> &dyn ValidOverrideTypesCases {
        self
    }
    fn valid_exception_shapes(&self) -> &dyn ValidExceptionShapesCases {
        self
    }
    fn valid_transitions(&self) -> &dyn ValidTransitionsCases {
        self
    }
    fn valid_rows(&self) -> &dyn ValidRowsCases {
        self
    }
    fn valid_binds(&self) -> &dyn ValidBindsCases {
        self
    }
    fn valid_op_clauses(&self) -> &dyn ValidOpClausesCases {
        self
    }
    fn valid_never_ops(&self) -> &dyn ValidNeverOpsCases {
        self
    }
    fn valid_relations(&self) -> &dyn ValidRelationsCases {
        self
    }
    fn valid_results(&self) -> &dyn ValidResultsCases {
        self
    }
    fn valid_classify_subjects(&self) -> &dyn ValidClassifySubjectsCases {
        self
    }
    fn valid_op_subjects(&self) -> &dyn ValidOpSubjectsCases {
        self
    }
    fn valid_case_subjects(&self) -> &dyn ValidCaseSubjectsCases {
        self
    }
    fn viewed(&self) -> &dyn ViewedCases {
        self
    }
    fn entries(&self) -> &dyn EntriesCases {
        self
    }
    fn subset(&self) -> &dyn SubsetCases {
        self
    }
    fn valid_case_types(&self) -> &dyn ValidCaseTypesCases {
        self
    }
    fn valid_narrowed_types(&self) -> &dyn ValidNarrowedTypesCases {
        self
    }
    fn valid_placed_values(&self) -> &dyn ValidPlacedValuesCases {
        self
    }
    fn valid_application_targets(&self) -> &dyn ValidApplicationTargetsCases {
        self
    }
    fn valid_application_arguments(&self) -> &dyn ValidApplicationArgumentsCases {
        self
    }
    fn valid_applied_names(&self) -> &dyn ValidAppliedNamesCases {
        self
    }
    fn valid_comment_tags(&self) -> &dyn ValidCommentTagsCases {
        self
    }
    fn valid_exception_cases(&self) -> &dyn ValidExceptionCasesCases {
        self
    }
    fn valid_decorator_decls(&self) -> &dyn ValidDecoratorDeclsCases {
        self
    }
    fn valid_applied_values(&self) -> &dyn ValidAppliedValuesCases {
        self
    }
    fn valid_remainder_cases(&self) -> &dyn ValidRemainderCasesCases {
        self
    }
    fn valid_finite_decls(&self) -> &dyn ValidFiniteDeclsCases {
        self
    }
    fn valid_narrowed_cycles(&self) -> &dyn ValidNarrowedCyclesCases {
        self
    }
    fn valid_disjoint_cases(&self) -> &dyn ValidDisjointCasesCases {
        self
    }
    fn valid_override_shapes(&self) -> &dyn ValidOverrideShapesCases {
        self
    }
    fn valid_union_members(&self) -> &dyn ValidUnionMembersCases {
        self
    }
    fn distinct_literal_arms(&self) -> &dyn DistinctLiteralArmsCases {
        self
    }
    fn built(&self) -> &dyn BuiltCases {
        self
    }
}

#[test]
fn leaves() {
    run_leaves(&Analyzer, &Cases);
}

impl RuleExamples for Cases {
    fn syn_req3(&self) -> ParseError {
        error("SYN_REQ3")
    }
    fn lit_req1(&self) -> ParseError {
        error("LIT_REQ1")
    }
    fn res_req6(&self) -> ParseError {
        error("RES_REQ6")
    }
    fn ns_req3(&self) -> ParseError {
        error("NS_REQ3")
    }
    fn res_req7(&self) -> ParseError {
        error("RES_REQ7")
    }
    fn res_req8(&self) -> ParseError {
        error("RES_REQ8")
    }
    fn res_req11(&self) -> ParseError {
        error("RES_REQ11")
    }
    fn res_req12(&self) -> ParseError {
        error("RES_REQ12")
    }
    fn res_req1(&self) -> ParseError {
        error("RES_REQ1")
    }
    fn res_req2(&self) -> ParseError {
        error("RES_REQ2")
    }
    fn res_req4(&self) -> ParseError {
        error("RES_REQ4")
    }
    fn type_req9(&self) -> ParseError {
        error("TYPE_REQ9")
    }
    fn type_req10(&self) -> ParseError {
        error("TYPE_REQ10")
    }
    fn type_req11(&self) -> ParseError {
        error("TYPE_REQ11")
    }
    fn type_req12(&self) -> ParseError {
        error("TYPE_REQ12")
    }
    fn type_req13(&self) -> ParseError {
        error("TYPE_REQ13")
    }
    fn type_req14(&self) -> ParseError {
        error("TYPE_REQ14")
    }
    fn type_req15(&self) -> ParseError {
        error("TYPE_REQ15")
    }
    fn type_req18(&self) -> ParseError {
        error("TYPE_REQ18")
    }
    fn type_req25(&self) -> ParseError {
        error("TYPE_REQ25")
    }
    fn type_req17(&self) -> ParseError {
        error("TYPE_REQ17")
    }
    fn state_req4(&self) -> ParseError {
        error("STATE_REQ4")
    }
    fn type_req21(&self) -> ParseError {
        error("TYPE_REQ21")
    }
    fn type_req1(&self) -> ParseError {
        error("TYPE_REQ1")
    }
    fn type_req3(&self) -> ParseError {
        error("TYPE_REQ3")
    }
    fn type_req4(&self) -> ParseError {
        error("TYPE_REQ4")
    }
    fn type_req5(&self) -> ParseError {
        error("TYPE_REQ5")
    }
    fn type_req6(&self) -> ParseError {
        error("TYPE_REQ6")
    }
    fn type_req19(&self) -> ParseError {
        error("TYPE_REQ19")
    }
    fn match_req4(&self) -> ParseError {
        error("MATCH_REQ4")
    }
    fn match_req6(&self) -> ParseError {
        error("MATCH_REQ6")
    }
    fn match_req7(&self) -> ParseError {
        error("MATCH_REQ7")
    }
    fn match_req2(&self) -> ParseError {
        error("MATCH_REQ2")
    }
    fn match_req8(&self) -> ParseError {
        error("MATCH_REQ8")
    }
    fn type_req7(&self) -> ParseError {
        error("TYPE_REQ7")
    }
    fn type_req8(&self) -> ParseError {
        error("TYPE_REQ8")
    }
    fn type_req20(&self) -> ParseError {
        error("TYPE_REQ20")
    }
    fn type_req24(&self) -> ParseError {
        error("TYPE_REQ24")
    }
    fn res_req3(&self) -> ParseError {
        error("RES_REQ3")
    }
    fn res_req5(&self) -> ParseError {
        error("RES_REQ5")
    }
    fn res_req9(&self) -> ParseError {
        error("RES_REQ9")
    }
    fn res_req10(&self) -> ParseError {
        error("RES_REQ10")
    }
    fn bind_req4(&self) -> ParseError {
        error("BIND_REQ4")
    }
    fn wire_req16(&self) -> ParseError {
        error("WIRE_REQ16")
    }
    fn dec_req1(&self) -> ParseError {
        error("DEC_REQ1")
    }
    fn dec_req11(&self) -> ParseError {
        error("DEC_REQ11")
    }
    fn dec_req12(&self) -> ParseError {
        error("DEC_REQ12")
    }
    fn doc_req1(&self) -> ParseError {
        error("DOC_REQ1")
    }
    fn doc_req2(&self) -> ParseError {
        error("DOC_REQ2")
    }
    fn dec_req25(&self) -> ParseError {
        error("DEC_REQ25")
    }
    fn dec_req7(&self) -> ParseError {
        error("DEC_REQ7")
    }
    fn type_req16(&self) -> ParseError {
        error("TYPE_REQ16")
    }
    fn type_req22(&self) -> ParseError {
        error("TYPE_REQ22")
    }
    fn type_req23(&self) -> ParseError {
        error("TYPE_REQ23")
    }
    fn cls_req3(&self) -> ParseError {
        error("CLS_REQ3")
    }
    fn cls_req4(&self) -> ParseError {
        error("CLS_REQ4")
    }
    fn cls_req5(&self) -> ParseError {
        error("CLS_REQ5")
    }
    fn cls_req6(&self) -> ParseError {
        error("CLS_REQ6")
    }
    fn cls_req7(&self) -> ParseError {
        error("CLS_REQ7")
    }
    fn cls_req8(&self) -> ParseError {
        error("CLS_REQ8")
    }
    fn dec_req15(&self) -> ParseError {
        error("DEC_REQ15")
    }
    fn dec_req16(&self) -> ParseError {
        error("DEC_REQ16")
    }
    fn dec_req19(&self) -> ParseError {
        error("DEC_REQ19")
    }
    fn dec_req24(&self) -> ParseError {
        error("DEC_REQ24")
    }
    fn dec_req26(&self) -> ParseError {
        error("DEC_REQ26")
    }
    fn dec_req27(&self) -> ParseError {
        error("DEC_REQ27")
    }
    fn state_req7(&self) -> ParseError {
        error("STATE_REQ7")
    }
    fn bind_req1(&self) -> ParseError {
        error("BIND_REQ1")
    }
    fn bind_req2(&self) -> ParseError {
        error("BIND_REQ2")
    }
    fn bind_req5(&self) -> ParseError {
        error("BIND_REQ5")
    }
    fn wire_req19(&self) -> ParseError {
        error("WIRE_REQ19")
    }
    fn state_req5(&self) -> ParseError {
        error("STATE_REQ5")
    }
    fn rel_req3(&self) -> ParseError {
        error("REL_REQ3")
    }
    fn throws_req1(&self) -> ParseError {
        error("THROWS_REQ1")
    }
    fn wire_req2(&self) -> ParseError {
        error("WIRE_REQ2")
    }
    fn cls_req10(&self) -> ParseError {
        error("CLS_REQ10")
    }
    fn cls_req11(&self) -> ParseError {
        error("CLS_REQ11")
    }
    fn cls_req12(&self) -> ParseError {
        error("CLS_REQ12")
    }
    fn union_req1(&self) -> ParseError {
        error("UNION_REQ1")
    }
    fn union_req2(&self) -> ParseError {
        error("UNION_REQ2")
    }
}

/// 分類 `Rule`: 誤りは、コードと同じ名前のケースだけに当たる。
#[test]
fn rules() {
    run_rule(&Analyzer, &Cases);
}

/// 口が誤りを返したら、段の葉は、その誤りを返す。
#[test]
fn judge_errors_are_returned() {
    let content = "/** a */\nnamespace a {\n  fn f() {\n    g();\n  }\n}\n";
    assert!(Analyzer
        .scoped(&Judges::failing(), &files(content))
        .is_err());
    assert!(Analyzer
        .headed(&Judges::failing(), &scoped(content))
        .is_err());
    assert!(Analyzer
        .wired(&Judges::failing(), &headed(content))
        .is_err());
}

/// 誤りを返す、部分集合の口。
struct Refusing;

impl BuiltCalls for Refusing {
    fn subset(&self, _: &Names, _: &Type, _: &Type) -> Result<bool, Error> {
        Err(Error::unwritten("subset"))
    }
}

impl ResolvedCalls for Refusing {
    fn subset(&self, _: &Names, _: &Type, _: &Type) -> Result<bool, Error> {
        Err(Error::unwritten("subset"))
    }
}

/// 部分集合の口が誤りを返したら、IR を組む葉と、名前を解決する葉は、その誤りを返す。
#[test]
fn subset_errors_are_returned() {
    let content = "model M { }\nclassify K of M { A: M as M; B; }\nfn nothing(m: M): void;\nfn f(m: M): void {\n  match (m by K) { A => nothing(m); else => nothing(m); };\n}\n";
    assert!(Analyzer.built(&Refusing, &names(content, "")).is_err());
    assert!(Analyzer.resolved(&Refusing, &names(content, "")).is_err());
}

/// 状態の分類のアームは、`as` の型が、state の型と等しければ、部分集合の口の答えによらず、絞り込みを持たない。
#[test]
fn equal_state_types_are_not_narrowed() {
    let content = |as_: &str| {
        format!("model M {{ }}\nmodel N {{ }}\nstate one: single<M>;\nclassify K of one {{ A: one as {as_}; B; }}\nfn nothing(): void;\nfn f(): void {{\n  match (by K) {{ A => nothing(); else => nothing(); }};\n}}\n")
    };
    let narrowed = |as_: &str| {
        let program = Analyzer
            .built(&Disjoint, &names(&content(as_), ""))
            .expect("a program");
        format!("{program:?}").contains("Narrowing {")
    };
    assert!(!narrowed("M"));
    assert!(narrowed("N"));
}

/// 口が誤りを返したら、段の葉は、それより後ろの単位の判定を、求めない。
#[test]
fn judging_stops_at_a_judge_error() {
    let judges = Judges::failing();
    let _ = Analyzer.headed(&judges, &scoped("model A { }\nmodel B { }\n"));
    assert_eq!(judges.seen().len(), 1);
}

/// 説明のコメントも、単位: 段 1 は、名前空間の説明のコメントと頭の、二つの判定を求める。
#[test]
fn comments_are_units() {
    assert_eq!(scope_codes("/** a */\nnamespace a { }\n").len(), 2);
    assert_eq!(head_codes("/** a */\nmodel M { }\n").len(), 2);
}
