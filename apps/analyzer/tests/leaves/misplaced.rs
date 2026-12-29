use super::*;

/// 渡すファイルのパス。
pub(super) const PATH: &str = "spec/a.hozo";

/// 渡す語彙のファイルのパス。
pub(super) const VOCABULARY: &str = "hozo:plugin/v/spec/v.hozo";

pub(super) type Got<T> = Result<T, Error>;
pub(super) type Then<T> = Option<Box<dyn Fn(&Got<T>)>>;

pub(super) fn then<T>(check: impl Fn(&Got<T>) + 'static) -> Then<T> {
    Some(Box::new(check))
}

/// 葉が返した値。誤りなら、落とす。
pub(super) fn value<T>(got: &Got<T>) -> &T {
    match got {
        Ok(value) => value,
        Err(err) => panic!("want a value, got {err}"),
    }
}

pub(super) fn files(content: &str) -> Vec<SourceFile> {
    vec![SourceFile {
        path: PATH.to_string(),
        content: content.to_string(),
    }]
}

/// コード `code` の誤り。位置は、どの単位にも当たらない字句。
pub(super) fn error(code: &str) -> ParseError {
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
pub(super) fn misplaced() -> ParseError {
    error("SYN_REQ3")
}

/// `calls` の相手の口のにせもの: 受けた単位を、受けた順に覚え、どの単位にも、決めた答えを返す。`fail` なら、誤りを返す。
#[derive(Clone)]
pub(super) struct Judges {
    pub(super) seen: Rc<RefCell<Vec<Code>>>,
    pub(super) answer: Vec<ParseError>,
    pub(super) fail: bool,
}

impl Judges {
    /// どの単位にも、誤りがないと答える。
    pub(super) fn passing() -> Judges {
        Judges {
            seen: Rc::default(),
            answer: vec![],
            fail: false,
        }
    }

    /// どの単位にも、順序の違反（`misplaced`）と答える。
    pub(super) fn rejecting() -> Judges {
        Judges {
            answer: vec![misplaced()],
            ..Judges::passing()
        }
    }

    /// 判定を求められたら、答えずに、誤りを返す。
    pub(super) fn failing() -> Judges {
        Judges {
            fail: true,
            ..Judges::passing()
        }
    }

    pub(super) fn answer(&self, code: &Code) -> Result<Vec<ParseError>, Error> {
        self.seen.borrow_mut().push(code.clone());
        if self.fail {
            return Err(Error::other(std::io::Error::other("judge failed")));
        }
        Ok(self.answer.clone())
    }

    pub(super) fn seen(&self) -> Vec<Code> {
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
pub(super) fn scoped(content: &str) -> Scoped {
    Analyzer.scoped(&ops(), &files(content)).expect("scoped")
}

pub(super) fn headed(content: &str) -> Headed {
    Analyzer.headed(&ops(), &scoped(content)).expect("headed")
}

pub(super) fn wired(content: &str) -> Wired {
    read(files(content))
}

/// ファイルの並びを、段 1 から段 3 まで、本物の判定で、通す。
pub(super) fn read(files: Vec<SourceFile>) -> Wired {
    let scoped = Analyzer.scoped(&ops(), &files).expect("scoped");
    let headed = Analyzer.headed(&ops(), &scoped).expect("headed");
    Analyzer.wired(&ops(), &headed).expect("wired")
}

/// 語彙のファイル一つを、読んだもの。
pub(super) fn vocabulary(content: &str) -> Wired {
    read(vec![SourceFile {
        path: VOCABULARY.to_string(),
        content: content.to_string(),
    }])
}

/// 名前の段の材料: 仕様のファイル一つと、語彙のファイル一つ（空なら、語彙のファイルはない）。
pub(super) fn names(spec: &str, supplied: &str) -> Names {
    let supplied = if supplied.is_empty() {
        read(vec![])
    } else {
        vocabulary(supplied)
    };
    Analyzer.indexed(&wired(spec), &supplied).expect("indexed")
}

/// 段 1 を、本物の判定で通した後の、段 2 と段 3。
pub(super) fn rest(scoped: &Scoped) -> Mistakes {
    let headed = Analyzer.headed(&ops(), scoped).expect("headed");
    let wired = Analyzer.wired(&ops(), &headed).expect("wired");
    Analyzer.mistakes(&wired).expect("mistakes")
}

/// 段 2 を通した後の、段 3。
pub(super) fn after_head(headed: &Headed) -> Wired {
    Analyzer.wired(&ops(), headed).expect("wired")
}

/// 段ごとの葉が、にせものに求めた単位。
pub(super) fn scope_codes(content: &str) -> Vec<Code> {
    let judges = Judges::passing();
    Analyzer.scoped(&judges, &files(content)).expect("scoped");
    judges.seen()
}

pub(super) fn head_codes(content: &str) -> Vec<Code> {
    let judges = Judges::passing();
    Analyzer.headed(&judges, &scoped(content)).expect("headed");
    judges.seen()
}

pub(super) fn body_codes(content: &str) -> Vec<Code> {
    let judges = Judges::passing();
    Analyzer.wired(&judges, &headed(content)).expect("wired");
    judges.seen()
}

/// 誤りの位置の字句。コードが `code` でなければ、落とす。
pub(super) fn found<'a>(error: &'a ParseError, code: &str) -> &'a str {
    assert_eq!(error.code, code, "{error:?}");
    &error.at.text
}

/// 判定の葉が返した、ただ一つの誤り: コードは `code`、ファイルは `file`、メッセージは空でない。
pub(super) fn only<'a>(got: &'a Got<Vec<ParseError>>, code: &str, file: &str) -> &'a ParseError {
    let errors = value(got);
    assert_eq!(errors.len(), 1, "誤りは、一つ: {errors:?}");
    let error = &errors[0];
    assert_eq!(error.code, code, "{error:?}");
    assert_eq!(error.file, file, "{error:?}");
    assert!(!error.message.is_empty(), "{error:?}");
    error
}

/// 誤りの位置の、行と、字句。
pub(super) fn place(error: &ParseError) -> (i64, &str) {
    (error.at.range.start.line, error.at.text.as_str())
}

pub(super) struct Cases;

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
