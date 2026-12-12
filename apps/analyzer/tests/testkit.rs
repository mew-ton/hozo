//! IR 生成のツールの、葉と、分類の述語の、単体テスト（`spec/analyzer.hozo` の葉の op と、分類 `Role`、`Word`、`Boundary`、
//! `Kind`、`ModelMember`）。
//!
//! 基底 `rust` が出す口（`hozo_analyzer::generated::testkit` の `LeafCases` と、分類ごとの `…Examples`）を実装し、`run_leaves` と
//! `run_<分類>` で走らせる。口が受け取る例は、結果一つ、ケース一つにつき、一つなので、仕様の文が言う、ほかの入力は、同じ葉と
//! 述語を、じかに呼ぶテストで確かめる。
//!
//! 期待は、仕様の文（葉と分類の説明）と、`main/docs/grammar.md` から、手で書く。仕様が、実装に任せた所（メッセージの文面、
//! `Violation.expected`、例外 `OutOfOrder` の中身、位置 `Cursor.end` の範囲）は、比べない。

use hozo_analyzer::generated::testkit::{
    run_boundary, run_kind, run_leaves, run_model_member, run_role, run_word, BoundaryExamples,
    CaseDeclCase, CaseDeclCases, ChunksCase, ChunksCases, ClassifyHeadCase, ClassifyHeadCases,
    DecoratorHeadCase, DecoratorHeadCases, DecoratorsCase, DecoratorsCases, EffectDeclCase,
    EffectDeclCases, EnclosedCase, EnclosedCases, KindExamples, LeafCases, ModelMemberExamples,
    OpTypeCase, OpTypeCases, OrderMessageCase, OrderMessageCases, RangeMessageCase,
    RangeMessageCases, RoleExamples, ScopesCase, ScopesCases, SeparatedCase, SeparatedCases,
    StatementsCase, StatementsCases, StepCase, StepCases, TokensCase, TokensCases, TypeExprCase,
    TypeExprCases, UnreadableMessageCase, UnreadableMessageCases, WiringElementCase,
    WiringElementCases, WordExamples,
};
use hozo_analyzer::generated::{
    classify_boundary, classify_kind, classify_model_member, classify_role, classify_word,
    Boundary, Chunk, Cursor, Declaration, Enclosed, Kind, Leaves, ModelMember, OutOfOrder,
    OutOfRange, Role, Scope, Scoping, Step, Token, Unreadable, Word,
};
use hozo_analyzer::Analyzer;
use hozo_common::generated::{Position, Range, SourceFile};
use hozo_runtime::testing::Suite;
use hozo_runtime::{Error, Exception};

/// 64 ビット符号付きの範囲を、一つ超える整数のリテラル（`main/spec/diagnostics/rule.hozo` の `Rule.LIT_REQ1`）。
const TOO_BIG: &str = "9223372036854775808";
/// どの字句にもならない文字（`main/docs/grammar.md`「記号」）。
const UNREADABLE: &str = "$";

// ---- 入力を作る ----

/// バイトのオフセット `offset` の位置: 1 始まりの行と、コードポイントで数えた 1 始まりの列（`main/docs/diagnostics.md`「位置」）。
fn position_at(content: &str, offset: usize) -> Position {
    let before = &content[..offset];
    let line_start = before.rfind('\n').map_or(0, |newline| newline + 1);
    Position {
        line: i64::try_from(before.matches('\n').count()).unwrap() + 1,
        col: i64::try_from(before[line_start..].chars().count()).unwrap() + 1,
    }
}

/// `content` の中の `texts` を、頭から順に探して、字句にする。
fn locate(content: &str, texts: &[&str]) -> Vec<Token> {
    let mut from = 0;
    texts
        .iter()
        .map(|text| {
            let start = from
                + content[from..]
                    .find(text)
                    .unwrap_or_else(|| panic!("{text:?} is not in {:?}", &content[from..]));
            from = start + text.len();
            Token {
                text: (*text).to_string(),
                range: Range {
                    start: position_at(content, start),
                    end: position_at(content, from),
                },
            }
        })
        .collect()
}

/// 空白で区切って書いた `source` を、字句の並びにする。説明のコメント（`/**` から `*/` まで）は、空白を含む、一つの字句。
fn lex(source: &str) -> Vec<Token> {
    let mut texts = Vec::new();
    let mut rest = source.trim_start();
    while !rest.is_empty() {
        let len = if rest.starts_with("/**") {
            rest.find("*/").expect("a doc comment is not closed") + 2
        } else {
            rest.find(char::is_whitespace).unwrap_or(rest.len())
        };
        texts.push(&rest[..len]);
        rest = rest[len..].trim_start();
    }
    locate(source, &texts)
}

/// 字句 `rest` を、まだ読んでいない位置。並びの終わりを表す字句は、文字を持たず、位置は、`after`。
fn cursor_ending(rest: Vec<Token>, after: Position) -> Cursor {
    Cursor {
        rest,
        end: Token {
            text: String::new(),
            range: Range {
                start: after.clone(),
                end: after,
            },
        },
    }
}

/// 空白で区切って書いた `source` の頭の位置。
fn cursor(source: &str) -> Cursor {
    let rest = lex(source);
    let after = rest
        .last()
        .map_or(Position { line: 1, col: 1 }, |last| last.range.end.clone());
    cursor_ending(rest, after)
}

/// 本体のない範囲。修飾、先端、終端を、空白で区切って書く。
fn chunk(modifiers: &str, head: &str, tail: &str) -> Chunk {
    chunk_with_body(modifiers, head, vec![], tail)
}

/// 範囲。本体 `body` の字句の位置は、修飾、先端、終端の字句の位置と、そろえない。
fn chunk_with_body(modifiers: &str, head: &str, body: Vec<Chunk>, tail: &str) -> Chunk {
    let source = format!("{modifiers} {head} {tail}");
    let mut tokens = lex(&source).into_iter();
    let mut after = Position { line: 1, col: 1 };
    let mut part = |text: &str| {
        let rest: Vec<Token> = tokens.by_ref().take(lex(text).len()).collect();
        if let Some(last) = rest.last() {
            after = last.range.end.clone();
        }
        cursor_ending(rest, after.clone())
    };
    let modifiers = part(modifiers);
    let head = part(head);
    let tail = part(tail);
    Chunk {
        modifiers,
        head,
        body,
        tail,
    }
}

/// 名前空間 `a` の宣言。`name` は、先端の中の、宣言の名前の字句の文字（名前として読めない宣言は `None`）。
fn declaration(modifiers: &str, head: &str, tail: &str, name: Option<&str>) -> Declaration {
    let chunk = chunk(modifiers, head, tail);
    let name = name.map(|name| {
        let found = chunk.head.rest.iter().find(|token| token.text == name);
        found
            .unwrap_or_else(|| panic!("{name:?} is not in {head:?}"))
            .clone()
    });
    Declaration {
        namespace: "a".to_string(),
        name,
        exported: lex(modifiers).iter().any(|token| token.text == "export"),
        chunk,
    }
}

/// 一行目の頭にある字句。
fn word(text: &str) -> Token {
    Token {
        text: text.to_string(),
        range: Range {
            start: Position { line: 1, col: 1 },
            end: Position {
                line: 1,
                col: i64::try_from(text.chars().count()).unwrap() + 1,
            },
        },
    }
}

// ---- 結果を読む ----

fn texts(tokens: &[Token]) -> Vec<&str> {
    tokens.iter().map(|token| token.text.as_str()).collect()
}

/// 葉が返したもの。
type Got<T> = Result<T, Error>;

/// 口のケースが持つ、足りない確かめ。
type Then<T> = Option<Box<dyn Fn(&Got<T>)>>;

/// 口のケースの、足りない確かめ。
fn then<T>(check: impl Fn(&Got<T>) + 'static) -> Then<T> {
    Some(Box::new(check))
}

/// 葉が返した値。
fn value<T>(got: &Got<T>) -> &T {
    match got {
        Ok(value) => value,
        Err(err) => panic!("want no error, got {err}"),
    }
}

/// 葉が投げた例外。
fn thrown<T, E: Exception>(got: &Got<T>) -> &E {
    match got {
        Err(err) => err
            .downcast_ref::<E>()
            .unwrap_or_else(|| panic!("want the exception, got {err}")),
        Ok(_) => panic!("want the exception, got no error"),
    }
}

/// 範囲の形: `<修飾|先端|本体の要素の形の並び|終端>`。字句は、空白でつなぐ。
fn shape(chunk: &Chunk) -> String {
    let body: Vec<String> = chunk.body.iter().map(shape).collect();
    format!(
        "<{}|{}|{}|{}>",
        texts(&chunk.modifiers.rest).join(" "),
        texts(&chunk.head.rest).join(" "),
        body.join(","),
        texts(&chunk.tail.rest).join(" ")
    )
}

/// 範囲が持つ字句を、修飾、先端、本体、終端の順に並べる。
fn flatten(chunk: &Chunk) -> Vec<Token> {
    let mut tokens = chunk.modifiers.rest.clone();
    tokens.extend(chunk.head.rest.iter().cloned());
    tokens.extend(chunk.body.iter().flat_map(flatten));
    tokens.extend(chunk.tail.rest.iter().cloned());
    tokens
}

/// 仕様の文「どの字句も、ちょうど一つの範囲の、修飾、先端、終端のどれかに入る」と「並びは、コードの順」（葉 `chunks`）。
fn assert_covers(declarations: &[Declaration], code: &[Token]) {
    let got: Vec<Token> = declarations
        .iter()
        .flat_map(|declaration| flatten(&declaration.chunk))
        .collect();
    assert_eq!(got, code);
}

// ---- 葉の、結果ごとのケース ----

struct Cases;

/// 葉 `tokens` の例のファイル: 捨てるコメント二つと、説明のコメントを持つ。
const TOKENS_CONTENT: &str =
    "// 行のコメント\nnamespace a.b {\n  /* 捨てる */\n  /** 説明 */\n  model M { x: string[]; }\n}\n";

impl TokensCases for Cases {
    fn ok(&self) -> TokensCase {
        TokensCase {
            file: SourceFile {
                path: "spec/a.hozo".to_string(),
                content: TOKENS_CONTENT.to_string(),
            },
            then: then(|got: &Got<Vec<Token>>| {
                let want = locate(
                    TOKENS_CONTENT,
                    &[
                        "namespace",
                        "a.b",
                        "{",
                        "/** 説明 */",
                        "model",
                        "M",
                        "{",
                        "x",
                        ":",
                        "string",
                        "[",
                        "]",
                        ";",
                        "}",
                        "}",
                    ],
                );
                assert_eq!(*value(got), want);
            }),
        }
    }
}

/// 葉 `scopes` の例: ファイルの直下の宣言と、名前空間 `a` と、その中の名前空間 `b`。
const SCOPES_SOURCE: &str =
    "model Top { } /** d */ namespace a { fn f ( ) ; namespace b { fn g ( ) ; } fn h ( ) ; }";

impl ScopesCases for Cases {
    fn ok(&self) -> ScopesCase {
        let tokens = lex(SCOPES_SOURCE);
        let want = vec![
            Scope {
                name: String::new(),
                code: tokens[..4].to_vec(),
            },
            Scope {
                name: "a".to_string(),
                code: [&tokens[8..13], &tokens[22..27]].concat(),
            },
            Scope {
                name: "a.b".to_string(),
                code: tokens[16..21].to_vec(),
            },
        ];
        ScopesCase {
            tokens,
            then: then(move |got: &Got<Scoping>| {
                let got = value(got);
                assert_eq!(got.scopes, want);
                assert!(
                    got.violations.is_empty(),
                    "violations: {:?}",
                    got.violations
                );
            }),
        }
    }
}

/// 葉 `chunks` の例: 修飾と本体を持つ宣言、本体のない宣言、名前が読めない宣言。
const CHUNKS_SOURCE: &str =
    "/** d */ @ m.k export model M extends B { x : string ; } fn f ( ) ; model else { }";

impl ChunksCases for Cases {
    fn ok(&self) -> ChunksCase {
        let code = lex(CHUNKS_SOURCE);
        let scope = Scope {
            name: "a".to_string(),
            code: code.clone(),
        };
        ChunksCase {
            scope,
            then: then(move |got: &Got<Vec<Declaration>>| {
                let got = value(got);
                assert_covers(got, &code);
                let shapes: Vec<String> = got.iter().map(|d| shape(&d.chunk)).collect();
                assert_eq!(
                    shapes,
                    vec![
                        "</** d */ @ m.k export|model M extends B {|<|x : string||;>|}>",
                        "<|fn f ( )||;>",
                        "<|model else {||}>",
                    ]
                );
                let namespaces: Vec<&str> = got.iter().map(|d| d.namespace.as_str()).collect();
                assert_eq!(namespaces, vec!["a", "a", "a"]);
                let names: Vec<Option<&Token>> = got.iter().map(|d| d.name.as_ref()).collect();
                assert_eq!(names, vec![Some(&code[5]), Some(&code[15]), None]);
                let exported: Vec<bool> = got.iter().map(|d| d.exported).collect();
                assert_eq!(exported, vec![true, false, false]);
            }),
        }
    }
}

impl StatementsCases for Cases {
    fn ok(&self) -> StatementsCase {
        let inner_arm = chunk_with_body("", "B => {", vec![chunk("", "h ( )", ";")], "} ;");
        let body = vec![
            chunk("", "val x = g ( )", ";"),
            chunk_with_body(
                "",
                "match ( x by K ) {",
                vec![chunk("", "A => f ( )", ";"), inner_arm],
                "} ;",
            ),
            chunk("", "return x", ";"),
        ];
        StatementsCase {
            body,
            then: then(|got: &Got<Vec<Chunk>>| {
                let heads: Vec<String> = value(got)
                    .iter()
                    .map(|chunk| texts(&chunk.head.rest).join(" "))
                    .collect();
                assert_eq!(
                    heads,
                    vec![
                        "val x = g ( )",
                        "match ( x by K ) {",
                        "A => f ( )",
                        "B => {",
                        "h ( )",
                        "return x",
                    ]
                );
            }),
        }
    }
}

impl EnclosedCases for Cases {
    fn ok(&self) -> EnclosedCase {
        EnclosedCase {
            at: cursor("( a , ( b ) ) c"),
            then: then(|got: &Got<Enclosed>| {
                let got = value(got);
                assert_eq!(texts(&got.inside.rest), vec!["a", ",", "(", "b", ")"]);
                assert_eq!(texts(&got.next.rest), vec!["c"]);
            }),
        }
    }

    fn out_of_order(&self) -> EnclosedCase {
        EnclosedCase {
            at: cursor("a ( )"),
            then: None,
        }
    }
}

impl SeparatedCases for Cases {
    fn ok(&self) -> SeparatedCase {
        SeparatedCase {
            at: cursor("a : x , f ( b , c ) , d"),
            then: then(|got: &Got<Vec<Cursor>>| {
                let items: Vec<String> = value(got)
                    .iter()
                    .map(|item| texts(&item.rest).join(" "))
                    .collect();
                assert_eq!(items, vec!["a : x", "f ( b , c )", "d"]);
            }),
        }
    }
}

impl StepCases for Cases {
    fn ok(&self) -> StepCase {
        let at = cursor("a b");
        let want = at.clone();
        StepCase {
            at,
            then: then(move |got: &Got<Step>| {
                let got = value(got);
                assert_eq!(got.token, want.rest[0]);
                assert_eq!(got.next.rest, want.rest[1..]);
                assert_eq!(got.next.end, want.end);
            }),
        }
    }

    fn unreadable(&self) -> StepCase {
        let at = cursor("$ b");
        let want = at.rest[0].clone();
        StepCase {
            at,
            then: then(move |got: &Got<Step>| {
                assert_eq!(thrown::<_, Unreadable>(got).found, want);
            }),
        }
    }

    fn out_of_range(&self) -> StepCase {
        let at = cursor("9223372036854775808 b");
        let want = at.rest[0].clone();
        StepCase {
            at,
            then: then(move |got: &Got<Step>| {
                assert_eq!(thrown::<_, OutOfRange>(got).found, want);
            }),
        }
    }
}

impl TypeExprCases for Cases {
    fn ok(&self) -> TypeExprCase {
        TypeExprCase {
            at: cursor("list < a.B > [ ] ? ="),
            then: then(|got: &Got<Cursor>| {
                assert_eq!(texts(&value(got).rest), vec!["="]);
            }),
        }
    }

    fn out_of_order(&self) -> TypeExprCase {
        TypeExprCase {
            at: cursor("list < >"),
            then: None,
        }
    }

    fn unreadable(&self) -> TypeExprCase {
        TypeExprCase {
            at: cursor("list < $ >"),
            then: then(|got: &Got<Cursor>| {
                assert_eq!(thrown::<_, Unreadable>(got).found.text, UNREADABLE);
            }),
        }
    }

    fn out_of_range(&self) -> TypeExprCase {
        TypeExprCase {
            at: cursor("9223372036854775808 [ ]"),
            then: then(|got: &Got<Cursor>| {
                assert_eq!(thrown::<_, OutOfRange>(got).found.text, TOO_BIG);
            }),
        }
    }
}

impl DecoratorsCases for Cases {
    fn ok(&self) -> DecoratorsCase {
        DecoratorsCase {
            at: cursor("@ a.b ( 1 , name : \"x\" ) @ c export model"),
            then: then(|got: &Got<Cursor>| {
                assert_eq!(texts(&value(got).rest), vec!["export", "model"]);
            }),
        }
    }

    fn out_of_order(&self) -> DecoratorsCase {
        DecoratorsCase {
            at: cursor("@ ( 1 ) model"),
            then: None,
        }
    }

    fn unreadable(&self) -> DecoratorsCase {
        DecoratorsCase {
            at: cursor("@ a.b ( $ ) model"),
            then: then(|got: &Got<Cursor>| {
                assert_eq!(thrown::<_, Unreadable>(got).found.text, UNREADABLE);
            }),
        }
    }

    fn out_of_range(&self) -> DecoratorsCase {
        DecoratorsCase {
            at: cursor("@ a.b ( 9223372036854775808 ) model"),
            then: then(|got: &Got<Cursor>| {
                assert_eq!(thrown::<_, OutOfRange>(got).found.text, TOO_BIG);
            }),
        }
    }
}

impl OrderMessageCases for Cases {
    fn ok(&self) -> OrderMessageCase {
        OrderMessageCase {
            expected: ":".to_string(),
            found: word("string"),
            then: None,
        }
    }
}

impl UnreadableMessageCases for Cases {
    fn ok(&self) -> UnreadableMessageCase {
        UnreadableMessageCase {
            found: word(UNREADABLE),
            then: None,
        }
    }
}

impl RangeMessageCases for Cases {
    fn ok(&self) -> RangeMessageCase {
        RangeMessageCase {
            found: word(TOO_BIG),
            then: None,
        }
    }
}

impl OpTypeCases for Cases {
    fn ok(&self) -> OpTypeCase {
        OpTypeCase {
            at: cursor("User throws Taken , Gone prevents effects reads users effects add {"),
            then: then(|got: &Got<Cursor>| {
                assert_eq!(texts(&value(got).rest), vec!["{"]);
            }),
        }
    }

    fn out_of_order(&self) -> OpTypeCase {
        OpTypeCase {
            at: cursor("User throws {"),
            then: None,
        }
    }

    fn unreadable(&self) -> OpTypeCase {
        OpTypeCase {
            at: cursor("User throws $"),
            then: then(|got: &Got<Cursor>| {
                assert_eq!(thrown::<_, Unreadable>(got).found.text, UNREADABLE);
            }),
        }
    }

    fn out_of_range(&self) -> OpTypeCase {
        OpTypeCase {
            at: cursor("9223372036854775808 throws Taken"),
            then: then(|got: &Got<Cursor>| {
                assert_eq!(thrown::<_, OutOfRange>(got).found.text, TOO_BIG);
            }),
        }
    }
}

impl WiringElementCases for Cases {
    fn ok(&self) -> WiringElementCase {
        WiringElementCase {
            chunk: chunk("", "val x = g ( y )", ";"),
            then: None,
        }
    }

    fn out_of_order(&self) -> WiringElementCase {
        WiringElementCase {
            chunk: chunk("", "val = g ( y )", ";"),
            then: None,
        }
    }

    fn unreadable(&self) -> WiringElementCase {
        WiringElementCase {
            chunk: chunk("", "val x = g ( $ )", ";"),
            then: then(|got: &Got<()>| {
                assert_eq!(thrown::<_, Unreadable>(got).found.text, UNREADABLE);
            }),
        }
    }

    fn out_of_range(&self) -> WiringElementCase {
        WiringElementCase {
            chunk: chunk("", "val x = g ( 9223372036854775808 )", ";"),
            then: then(|got: &Got<()>| {
                assert_eq!(thrown::<_, OutOfRange>(got).found.text, TOO_BIG);
            }),
        }
    }
}

impl EffectDeclCases for Cases {
    fn ok(&self) -> EffectDeclCase {
        EffectDeclCase {
            chunk: chunk(
                "/** d */ @ m.k",
                "effect fn add ( user : User ) : throws Taken effects users.post",
                ";",
            ),
            then: None,
        }
    }

    fn out_of_order(&self) -> EffectDeclCase {
        EffectDeclCase {
            chunk: chunk("", "effect fn old : effects users.post", ";"),
            then: None,
        }
    }

    fn unreadable(&self) -> EffectDeclCase {
        EffectDeclCase {
            chunk: chunk("", "effect fn $ ( ) : effects users.post", ";"),
            then: then(|got: &Got<()>| {
                assert_eq!(thrown::<_, Unreadable>(got).found.text, UNREADABLE);
            }),
        }
    }

    fn out_of_range(&self) -> EffectDeclCase {
        EffectDeclCase {
            chunk: chunk(
                "",
                "effect fn add ( n : 9223372036854775808 ) : effects users.post",
                ";",
            ),
            then: then(|got: &Got<()>| {
                assert_eq!(thrown::<_, OutOfRange>(got).found.text, TOO_BIG);
            }),
        }
    }
}

impl ClassifyHeadCases for Cases {
    fn ok(&self) -> ClassifyHeadCase {
        ClassifyHeadCase {
            chunk: chunk("/** d */ export", "classify Stage of carts , orders {", "}"),
            then: None,
        }
    }

    fn out_of_order(&self) -> ClassifyHeadCase {
        ClassifyHeadCase {
            chunk: chunk("", "classify Stage carts {", "}"),
            then: None,
        }
    }

    fn unreadable(&self) -> ClassifyHeadCase {
        ClassifyHeadCase {
            chunk: chunk("", "classify $ of carts {", "}"),
            then: then(|got: &Got<()>| {
                assert_eq!(thrown::<_, Unreadable>(got).found.text, UNREADABLE);
            }),
        }
    }

    fn out_of_range(&self) -> ClassifyHeadCase {
        ClassifyHeadCase {
            chunk: chunk("", "classify Stage of 9223372036854775808 {", "}"),
            then: then(|got: &Got<()>| {
                assert_eq!(thrown::<_, OutOfRange>(got).found.text, TOO_BIG);
            }),
        }
    }
}

impl CaseDeclCases for Cases {
    fn ok(&self) -> CaseDeclCase {
        CaseDeclCase {
            chunk: chunk("/** d */", "Found : find as M", ";"),
            then: None,
        }
    }

    fn out_of_order(&self) -> CaseDeclCase {
        CaseDeclCase {
            chunk: chunk("", "default", ";"),
            then: None,
        }
    }

    fn unreadable(&self) -> CaseDeclCase {
        CaseDeclCase {
            chunk: chunk("", "$", ";"),
            then: then(|got: &Got<()>| {
                assert_eq!(thrown::<_, Unreadable>(got).found.text, UNREADABLE);
            }),
        }
    }

    fn out_of_range(&self) -> CaseDeclCase {
        CaseDeclCase {
            chunk: chunk("", "Big : 9223372036854775808 as M", ";"),
            then: then(|got: &Got<()>| {
                assert_eq!(thrown::<_, OutOfRange>(got).found.text, TOO_BIG);
            }),
        }
    }
}

impl DecoratorHeadCases for Cases {
    fn ok(&self) -> DecoratorHeadCase {
        DecoratorHeadCase {
            chunk: chunk(
                "@ repeatable export",
                "decorator mark ( name : string ) for model , state",
                ";",
            ),
            then: None,
        }
    }

    fn out_of_order(&self) -> DecoratorHeadCase {
        DecoratorHeadCase {
            chunk: chunk("", "decorator mark for namespace", ";"),
            then: None,
        }
    }

    fn unreadable(&self) -> DecoratorHeadCase {
        DecoratorHeadCase {
            chunk: chunk("", "decorator $ for model", ";"),
            then: then(|got: &Got<()>| {
                assert_eq!(thrown::<_, Unreadable>(got).found.text, UNREADABLE);
            }),
        }
    }

    fn out_of_range(&self) -> DecoratorHeadCase {
        DecoratorHeadCase {
            chunk: chunk("", "decorator alias = plain ( 9223372036854775808 )", ";"),
            then: then(|got: &Got<()>| {
                assert_eq!(thrown::<_, OutOfRange>(got).found.text, TOO_BIG);
            }),
        }
    }
}

impl LeafCases for Cases {
    fn tokens(&self) -> &dyn TokensCases {
        self
    }
    fn scopes(&self) -> &dyn ScopesCases {
        self
    }
    fn chunks(&self) -> &dyn ChunksCases {
        self
    }
    fn statements(&self) -> &dyn StatementsCases {
        self
    }
    fn enclosed(&self) -> &dyn EnclosedCases {
        self
    }
    fn separated(&self) -> &dyn SeparatedCases {
        self
    }
    fn step(&self) -> &dyn StepCases {
        self
    }
    fn type_expr(&self) -> &dyn TypeExprCases {
        self
    }
    fn decorators(&self) -> &dyn DecoratorsCases {
        self
    }
    fn order_message(&self) -> &dyn OrderMessageCases {
        self
    }
    fn unreadable_message(&self) -> &dyn UnreadableMessageCases {
        self
    }
    fn range_message(&self) -> &dyn RangeMessageCases {
        self
    }
    fn op_type(&self) -> &dyn OpTypeCases {
        self
    }
    fn wiring_element(&self) -> &dyn WiringElementCases {
        self
    }
    fn effect_decl(&self) -> &dyn EffectDeclCases {
        self
    }
    fn classify_head(&self) -> &dyn ClassifyHeadCases {
        self
    }
    fn case_decl(&self) -> &dyn CaseDeclCases {
        self
    }
    fn decorator_head(&self) -> &dyn DecoratorHeadCases {
        self
    }
}

#[test]
fn leaves() {
    run_leaves(&Analyzer, &Cases);
}

// ---- 葉を、じかに呼ぶ ----

/// 葉 `tokens` が、`content` を、文字の並び `want` の字句に分けることを確かめる。
fn assert_tokens(content: &str, want: &[&str]) {
    let file = SourceFile {
        path: "spec/a.hozo".to_string(),
        content: content.to_string(),
    };
    let got = Analyzer.tokens(&file);
    assert_eq!(texts(value(&got)), want, "content: {content:?}");
}

/// 葉 `tokens`: `main/docs/grammar.md`「字句」の、字句の切れ目。
#[test]
fn tokens_split() {
    let mut s = Suite::new();
    s.case("リテラルは、一つの字句", || {
        assert_tokens(
            "\"a b\" -1 1.5 5m true",
            &["\"a b\"", "-1", "1.5", "5m", "true"],
        );
    });
    s.case("複数行の文字列は、一つの字句", || {
        assert_tokens("\"\"\"\n  a\n  \"\"\" x", &["\"\"\"\n  a\n  \"\"\"", "x"]);
    });
    s.case(
        "二文字と三文字の記号は、一つの字句",
        || {
            assert_tokens("** * => -> ...", &["**", "*", "=>", "->", "..."]);
        },
    );
    s.case("記号は、空白がなくても分かれる", || {
        assert_tokens(
            "fn f(x: T[]): U?;",
            &[
                "fn", "f", "(", "x", ":", "T", "[", "]", ")", ":", "U", "?", ";",
            ],
        );
    });
    s.case(
        "「.」で続く名前は、予約語の要素も含めて、一つの字句",
        || {
            assert_tokens("a.b.c res.op", &["a.b.c", "res.op"]);
        },
    );
    s.case("頭が予約語なら、「.」で続けない", || {
        assert_tokens("model.x", &["model", ".", "x"]);
    });
    s.case(
        "名前の後ろの「.」と「*」は、別の字句",
        || {
            assert_tokens("store.* store.**", &["store", ".", "*", "store", ".", "**"]);
        },
    );
    s.case("捨てるコメントは、字句にならない", || {
        assert_tokens("a // b\n/* c */ d /** e */", &["a", "d", "/** e */"]);
    });
    s.case(
        "範囲を超えるリテラルと、読めない文字も、字句にする",
        || {
            assert_tokens("9223372036854775808 $", &[TOO_BIG, UNREADABLE]);
        },
    );
    s.finish();
}

/// 葉 `scopes`: 頭の順序に違反のある名前空間は、違反一つにし、中の名前空間も含めて、`Scoping.scopes` に入れない。
#[test]
fn scopes_violations() {
    let mut s = Suite::new();
    s.case("名前の要素が予約語の名前空間", || {
        let tokens = lex(
            "namespace a.namespace { fn f ( ) ; namespace inner { } } namespace b { fn g ( ) ; }",
        );
        let got = Analyzer.scopes(&tokens);
        let got = value(&got);
        let scopes: Vec<(&str, Vec<&str>)> = got
            .scopes
            .iter()
            .map(|scope| (scope.name.as_str(), texts(&scope.code)))
            .collect();
        assert_eq!(
            scopes,
            vec![("", vec![]), ("b", vec!["fn", "g", "(", ")", ";"])]
        );
        let found: Vec<&Token> = got.violations.iter().map(|v| &v.found).collect();
        assert_eq!(found, vec![&tokens[1]]);
    });
    s.case("対の「}」のない名前空間", || {
        let tokens = lex("namespace a { fn f ( ) ; namespace inner { }");
        let got = Analyzer.scopes(&tokens);
        let got = value(&got);
        let names: Vec<&str> = got.scopes.iter().map(|scope| scope.name.as_str()).collect();
        assert_eq!(names, vec![""]);
        assert_eq!(got.violations.len(), 1);
    });
    s.case(
        "字句のない並びは、ファイルの直下の Scope 一つ",
        || {
            let got = Analyzer.scopes(&vec![]);
            let got = value(&got);
            assert_eq!(
                got.scopes,
                vec![Scope {
                    name: String::new(),
                    code: vec![],
                }]
            );
            assert!(
                got.violations.is_empty(),
                "violations: {:?}",
                got.violations
            );
        },
    );
    s.finish();
}

/// 葉 `chunks`: 誤りは、見つけない。対のない括弧も、範囲にする（決定 ANALYZER_ADR2）。
#[test]
fn chunks_cover_broken_code() {
    let code = lex("model M { x : ; fn ( ; } } ] state");
    let scope = Scope {
        name: String::new(),
        code: code.clone(),
    };
    let got = Analyzer.chunks(&scope);
    assert_covers(value(&got), &code);
}

/// 葉 `enclosed`、`separated`、`step`、`decorators` の、口の例のほかの入力。
#[test]
fn cursors() {
    let mut s = Suite::new();
    s.case(
        "enclosed: 対の「)」がなければ、OutOfOrder",
        || {
            let got = Analyzer.enclosed(&cursor("( a , ( b )"));
            thrown::<_, OutOfOrder>(&got);
        },
    );
    s.case("enclosed: 空の丸括弧の中は、空", || {
        let got = Analyzer.enclosed(&cursor("( ) :"));
        let got = value(&got);
        assert_eq!(texts(&got.inside.rest), Vec::<&str>::new());
        assert_eq!(texts(&got.next.rest), vec![":"]);
    });
    s.case("separated: 空の並びは、要素を持たない", || {
        let got = Analyzer.separated(&cursor(""));
        assert!(value(&got).is_empty(), "elements: {:?}", value(&got));
    });
    s.case(
        "step: 字句が残っていなければ、並びの終わりの字句を読み、位置は進まない",
        || {
            let at = cursor("");
            let got = Analyzer.step(&at);
            let got = value(&got);
            assert_eq!(got.token, at.end);
            assert_eq!(got.next, at);
        },
    );
    s.case(
        "decorators: デコレータの適用がなければ、位置は進まない",
        || {
            let at = cursor("export model");
            let got = Analyzer.decorators(&at);
            assert_eq!(*value(&got), at);
        },
    );
    s.finish();
}

// ---- 分類の、ケースごとの例 ----

struct Examples;

impl RoleExamples for Examples {
    fn word(&self) -> Token {
        word("model")
    }
    fn naming(&self) -> Token {
        word("user")
    }
    fn qualified(&self) -> Token {
        word("server.admin")
    }
    fn doc_comment(&self) -> Token {
        word("/** 説明 */")
    }
    fn colon(&self) -> Token {
        word(":")
    }
    fn scope_open(&self) -> Token {
        word("{")
    }
    fn scope_close(&self) -> Token {
        word("}")
    }
    fn terminator(&self) -> Token {
        word(";")
    }
    fn bracket_open(&self) -> Token {
        word("[")
    }
    fn bracket_close(&self) -> Token {
        word("]")
    }
    fn dot(&self) -> Token {
        word(".")
    }
    fn wildcard(&self) -> Token {
        word("*")
    }
    fn nothing(&self) -> Token {
        cursor("").end
    }
    fn other(&self) -> Token {
        word("(")
    }
}

impl WordExamples for Examples {
    fn export(&self) -> Token {
        word("export")
    }
    fn extends(&self) -> Token {
        word("extends")
    }
    fn fn_(&self) -> Token {
        word("fn")
    }
    fn reads(&self) -> Token {
        word("reads")
    }
    fn to(&self) -> Token {
        word("to")
    }
    fn other(&self) -> Token {
        word("model")
    }
}

impl BoundaryExamples for Examples {
    fn namespace(&self) -> Cursor {
        cursor("namespace a { }")
    }
    fn start(&self) -> Cursor {
        cursor("model M { }")
    }
    fn inside(&self) -> Cursor {
        cursor("; }")
    }
}

impl KindExamples for Examples {
    fn model(&self) -> Declaration {
        declaration("", "model M {", "}", Some("M"))
    }
    fn scalar(&self) -> Declaration {
        declaration("", "scalar Email extends string", ";", Some("Email"))
    }
    fn union(&self) -> Declaration {
        declaration("", "union Result {", "}", Some("Result"))
    }
    fn state(&self) -> Declaration {
        declaration("", "state users : list < User >", ";", Some("users"))
    }
    fn ambient(&self) -> Declaration {
        declaration("", "ambient label : string", ";", Some("label"))
    }
    fn op(&self) -> Declaration {
        declaration("", "fn ping ( )", ";", Some("ping"))
    }
    fn read(&self) -> Declaration {
        declaration(
            "",
            "read fn all ( ) : User [ ] reads users",
            ";",
            Some("all"),
        )
    }
    fn effect(&self) -> Declaration {
        declaration(
            "",
            "effect fn add ( user : User ) : effects users.post",
            ";",
            Some("add"),
        )
    }
    fn exception(&self) -> Declaration {
        declaration("", "exception Gone", ";", Some("Gone"))
    }
    fn classify(&self) -> Declaration {
        declaration("", "classify Size of User {", "}", Some("Size"))
    }
    fn decorator(&self) -> Declaration {
        declaration("", "decorator mark for model", ";", Some("mark"))
    }
    fn bind(&self) -> Declaration {
        declaration("", "bind users to store . *", ";", Some("users"))
    }
    fn unknown(&self) -> Declaration {
        declaration("", "condition Fresh of M", ";", None)
    }
}

impl ModelMemberExamples for Examples {
    fn override_(&self) -> Chunk {
        chunk("", "override hash : never", ";")
    }
    fn index(&self) -> Chunk {
        chunk("", "[ name : string ] : string", ";")
    }
    fn field(&self) -> Chunk {
        chunk("", "id : string", ";")
    }
}

#[test]
fn role() {
    run_role(&Analyzer, &Examples);
}

#[test]
fn word_() {
    run_word(&Analyzer, &Examples);
}

#[test]
fn boundary() {
    run_boundary(&Analyzer, &Examples);
}

#[test]
fn kind() {
    run_kind(&Analyzer, &Examples);
}

#[test]
fn model_member() {
    run_model_member(&Analyzer, &Examples);
}

// ---- 述語を、じかに呼ぶ ----

/// `main/docs/grammar.md`「予約語」の表の語。
const RESERVED: &[&str] = &[
    "namespace",
    "model",
    "scalar",
    "union",
    "state",
    "fn",
    "op",
    "exception",
    "effect",
    "read",
    "classify",
    "decorator",
    "bind",
    "ambient",
    "export",
    "override",
    "extends",
    "of",
    "on",
    "to",
    "by",
    "for",
    "as",
    "effects",
    "reads",
    "throws",
    "prevents",
    "keeps",
    "catches",
    "recovers",
    "halts",
    "ignores",
    "any",
    "case",
    "val",
    "return",
    "match",
    "disjoint",
    "collect",
    "default",
    "else",
    "none",
    "throw",
    "try",
    "catch",
    "true",
    "false",
];

fn role_of(token: &Token) -> Role {
    match classify_role(&Analyzer, token) {
        Ok(role) => role,
        Err(err) => panic!("{:?}: want a case, got error {err}", token.text),
    }
}

/// 分類 `Role` の、口の例のほかの字句。
#[test]
fn role_of_tokens() {
    let mut s = Suite::new();
    s.case("予約語の表の語は、どれも Word", || {
        for text in RESERVED {
            assert_eq!(role_of(&word(text)), Role::Word, "{text}");
        }
    });
    // 核の型と形の名前、文脈キーワード、予約語から外した語は、字句としては `Ident`（`main/docs/grammar.md`「予約語」）。
    s.case("予約語でない語は、Naming", || {
        for text in [
            "string", "list", "never", "post", "outer", "field", "is", "const", "_x1",
        ] {
            assert_eq!(role_of(&word(text)), Role::Naming, "{text}");
        }
    });
    s.case("要素が三つの名前は、Qualified", || {
        assert_eq!(role_of(&word("a.b.c")), Role::Qualified);
    });
    s.case(
        "要素に予約語のある名前は、Qualified でない",
        || {
            assert_eq!(role_of(&word("res.op")), Role::Other);
        },
    );
    s.case("「**」は、Wildcard", || {
        assert_eq!(role_of(&word("**")), Role::Wildcard);
    });
    s.case("ほかの記号とリテラルは、Other", || {
        for text in [
            ")", ",", "@", "=", "<", ">", "?", "|", "=>", "->", "...", "1", "\"x\"", "5m",
        ] {
            assert_eq!(role_of(&word(text)), Role::Other, "{text}");
        }
    });
    s.finish();
}

/// 分類 `Word` の `Other`: 名指しする五つの語のほかの字句。
#[test]
fn word_of_other_tokens() {
    for text in ["model", "read", "effects", "user", "a.b", ":", "{"] {
        match classify_word(&Analyzer, &word(text)) {
            Ok(got) => assert_eq!(got, Word::Other, "{text}"),
            Err(err) => panic!("{text}: want case Other, got error {err}"),
        }
    }
}

/// 分類 `Boundary` の `Namespace`: 名前空間の始まりは、説明のコメントを含む。
#[test]
fn boundary_of_documented_namespace() {
    match classify_boundary(&Analyzer, &cursor("/** 説明 */ namespace a { }")) {
        Ok(got) => assert_eq!(got, Boundary::Namespace),
        Err(err) => panic!("want case Namespace, got error {err}"),
    }
}

/// 分類 `Kind`: 宣言の種類は、先端の頭の語で決まり、修飾に依らない。
#[test]
fn kind_ignores_modifiers() {
    let declaration = declaration("/** d */ @ m.k export", "model M {", "}", Some("M"));
    match classify_kind(&Analyzer, &declaration) {
        Ok(got) => assert_eq!(got, Kind::Model),
        Err(err) => panic!("want case Model, got error {err}"),
    }
}

fn model_member_of(chunk: &Chunk) -> ModelMember {
    match classify_model_member(&Analyzer, chunk) {
        Ok(member) => member,
        Err(err) => panic!("want a case, got error {err}"),
    }
}

/// 分類 `ModelMember`: メンバーの頭の `override` は、直後が `:` なら、フィールドの名前（`main/docs/grammar.md`「model」）。
#[test]
fn model_member_named_override() {
    let mut s = Suite::new();
    s.case("override という名前のフィールド", || {
        let member = chunk("", "override : string", ";");
        assert_eq!(model_member_of(&member), ModelMember::Field);
    });
    s.case(
        "override という名前のフィールドを、なくす",
        || {
            let member = chunk("", "override override : never", ";");
            assert_eq!(model_member_of(&member), ModelMember::Override);
        },
    );
    s.case("型を変えず、デコレータを足す", || {
        let member = chunk("@ db.key", "override id", ";");
        assert_eq!(model_member_of(&member), ModelMember::Override);
    });
    s.finish();
}
