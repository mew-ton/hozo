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
//! - メッセージの文面は、実装が決めるので、比べない。

use std::cell::RefCell;
use std::rc::Rc;

use hozo_analyzer::generated::testkit::*;
use hozo_analyzer::generated::{
    Code, CodeError, Headed, HeadedCalls, Leaves, Linked, Misplaced, Mistakes, ScopeError, Scoped,
    ScopedCalls, SyntaxError, Token, Tree, Wired, WiredCalls,
};
use hozo_analyzer::{ops, Analyzer};
use hozo_common::generated::{Position, Range, SourceFile};
use hozo_runtime::Error;

/// 渡すファイルのパス。
const PATH: &str = "spec/a.hozo";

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

/// にせものが答える、順序の違反。中身は、どの単位にも当たらない字句。
fn misplaced() -> Misplaced {
    Misplaced {
        file: PATH.to_string(),
        found: Token {
            text: "fake".to_string(),
            range: Range {
                start: Position { line: 9, col: 1 },
                end: Position { line: 9, col: 5 },
            },
        },
        message: "にせもの".to_string(),
    }
}

/// `calls` の相手の口のにせもの: 受けた単位を、受けた順に覚え、どの単位にも、決めた答えを返す。`fail` なら、誤りを返す。
#[derive(Clone)]
struct Judges {
    seen: Rc<RefCell<Vec<Code>>>,
    scope: ScopeError,
    code: CodeError,
    fail: bool,
}

impl Judges {
    /// どの単位にも、誤りがないと答える。
    fn passing() -> Judges {
        Judges {
            seen: Rc::default(),
            scope: ScopeError::NoError,
            code: CodeError::NoError,
            fail: false,
        }
    }

    /// どの単位にも、順序の違反（`misplaced`）と答える。
    fn rejecting() -> Judges {
        Judges {
            seen: Rc::default(),
            scope: ScopeError::OrderError(misplaced()),
            code: CodeError::OrderError(misplaced()),
            fail: false,
        }
    }

    /// 判定を求められたら、答えずに、誤りを返す。
    fn failing() -> Judges {
        Judges {
            fail: true,
            ..Judges::passing()
        }
    }

    fn answer<T: Clone>(&self, code: &Code, answer: &T) -> Result<T, Error> {
        self.seen.borrow_mut().push(code.clone());
        if self.fail {
            return Err(Error::other(std::io::Error::other("judge failed")));
        }
        Ok(answer.clone())
    }

    fn seen(&self) -> Vec<Code> {
        self.seen.borrow().clone()
    }
}

impl ScopedCalls for Judges {
    fn valid_scope(&self, code: &Code) -> Result<ScopeError, Error> {
        self.answer(code, &self.scope)
    }
}

impl HeadedCalls for Judges {
    fn valid_head(&self, code: &Code) -> Result<CodeError, Error> {
        self.answer(code, &self.code)
    }
}

impl WiredCalls for Judges {
    fn valid_body(&self, code: &Code) -> Result<CodeError, Error> {
        self.answer(code, &self.code)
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
    Analyzer.wired(&ops(), &headed(content)).expect("wired")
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

/// 順序の違反の、来た字句。
fn order_found(error: &SyntaxError) -> &str {
    match error {
        SyntaxError::OrderError(found) => &found.found.text,
        other => panic!("want an order error, got {other:?}"),
    }
}

struct Cases;

impl ValidScopeCases for Cases {
    /// 名前の要素が数の、名前空間の頭: 順序の違反で、来た字句は、その数。
    fn ok(&self) -> ValidScopeCase {
        let codes = scope_codes("namespace 1 { }\n");
        assert_eq!(codes.len(), 1, "名前空間の頭だけが、単位");
        ValidScopeCase {
            code: codes[0].clone(),
            then: then(|got| match value(got) {
                ScopeError::OrderError(found) => {
                    assert_eq!(found.file, PATH);
                    assert_eq!(found.found.text, "1");
                    assert!(!found.message.is_empty());
                }
                other => panic!("want an order error, got {other:?}"),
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
            then: then(|got| match value(got) {
                CodeError::OrderError(found) => {
                    assert_eq!(found.file, PATH);
                    assert_eq!(found.found.text, "int");
                }
                other => panic!("want an order error, got {other:?}"),
            }),
        }
    }
}

impl ValidBodyCases for Cases {
    /// 文の後ろに `;` のない、配線の本体: 文の単位の判定は、順序の違反で、来た字句は、次の文の頭。
    fn ok(&self) -> ValidBodyCase {
        let codes = body_codes("fn f() {\n  g()\n  h();\n}\n");
        let failing: Vec<CodeError> = codes
            .iter()
            .map(|code| Analyzer.valid_body(code).expect("valid_body"))
            .filter(|found| *found != CodeError::NoError)
            .collect();
        assert_eq!(failing.len(), 1, "誤りのある単位は、一つ: {failing:?}");
        let code = codes
            .into_iter()
            .find(|code| Analyzer.valid_body(code).expect("valid_body") != CodeError::NoError)
            .expect("a failing unit");
        ValidBodyCase {
            code,
            then: then(|got| match value(got) {
                CodeError::OrderError(found) => {
                    assert_eq!(found.file, PATH);
                    assert_eq!(found.found.text, "h");
                }
                other => panic!("want an order error, got {other:?}"),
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
                assert_eq!(
                    mistakes.heads,
                    vec![
                        SyntaxError::OrderError(misplaced()),
                        SyntaxError::OrderError(misplaced())
                    ]
                );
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
                assert_eq!(mistakes.scopes[0].found.text, "1");
                assert_eq!(mistakes.heads.len(), 1);
                assert_eq!(order_found(&mistakes.heads[0]), "string");
                assert_eq!(mistakes.bodies.len(), 1);
                assert_eq!(order_found(&mistakes.bodies[0]), "h");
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

impl LinkedCases for Cases {
    /// 同じ名前の、仕様の宣言二つ: 後ろの宣言が、重なり（`duplicates`）。
    fn ok(&self) -> LinkedCase {
        LinkedCase {
            spec: wired("model M { }\nmodel M { }\n"),
            vocabulary: Analyzer
                .wired(
                    &ops(),
                    &Analyzer
                        .headed(&ops(), &Analyzer.scoped(&ops(), &vec![]).expect("scoped"))
                        .expect("headed"),
                )
                .expect("wired"),
            then: then(|got: &Got<Linked>| {
                let linked = value(got);
                assert_eq!(linked.duplicates.len(), 1);
                assert_eq!(linked.duplicates[0].name.range.start.line, 2);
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
    fn linked(&self) -> &dyn LinkedCases {
        self
    }
}

#[test]
fn leaves() {
    run_leaves(&Analyzer, &Cases);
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
