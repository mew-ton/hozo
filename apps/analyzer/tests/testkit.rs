//! IR 生成のツールの、葉と、分類の述語の、単体テスト（`spec/analyzer.hozo` の葉の op と、分類 `Role`、`Word`、`Boundary`、
//! `Kind`、`ModelMember`、`Fault`）。
//!
//! 基底 `rust` が出す口（`hozo_analyzer::generated::testkit` の `LeafCases` と、分類ごとの `…Examples`）を実装し、`run_leaves` と
//! `run_<分類>` で走らせる。口が受け取る例は、結果一つ、ケース一つにつき、一つなので、仕様の文が言う、ほかの入力は、同じ葉と
//! 述語を、じかに呼ぶテストで確かめる。
//!
//! 期待は、仕様の文（葉と分類の説明）と、`main/docs/grammar.md` から、手で書く。仕様が、実装に任せた所（メッセージの文面と、
//! `Violation.expected` と、例外 `OutOfOrder` の `expected` の言葉）は、比べない。

mod common;

use common::{no_range, shown, unranged, Shown};
use hozo_analyzer::generated::testkit::*;
use hozo_analyzer::generated::{
    classify_boundary, classify_fault, classify_kind, classify_model_member, classify_role,
    classify_word, Block, Boundary, CaseTyping, Chunk, ClassifySubject, Cursor, Declaration,
    DecoratorDecl, DecoratorsRead, EffectType, Enclosed, Entry, Fault, FnTypeRead, Kind, Leaves,
    ModelMember, OutOfOrder, OutOfRange, Role, Scope, Scoping, ShapedType, Step, Token, TypeExpr,
    TypePrefix, TypeRead, Unreadable, Violation, WiringRead, Word,
};
use hozo_analyzer::Analyzer;
use hozo_common::generated::{Position, Range, SourceFile};
use hozo_runtime::testing::Suite;
use hozo_runtime::{Error, Exception};

/// 64 ビット符号付きの範囲を、一つ超える整数のリテラル（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ3`）。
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

/// 並びの終わりを表す字句: 文字を持たず、位置は `range`。
fn end_token(range: Range) -> Token {
    Token {
        text: String::new(),
        range,
    }
}

/// 長さのない位置。
fn empty_at(position: Position) -> Range {
    Range {
        start: position.clone(),
        end: position,
    }
}

/// 空白で区切って書いた `source` を、ファイルの全部として、その頭の位置。並びの終わりは、ファイルの終わり。
fn cursor(source: &str) -> Cursor {
    Cursor {
        rest: lex(source),
        end: end_token(empty_at(position_at(source, source.len()))),
    }
}

/// 名前空間 `name` のスコープ。直下のコードは、空白で区切って書いた `source`。並びの終わりの位置は、`source` の後ろに
/// 置いた、名前空間を閉じる `}`。
fn namespace_scope(name: &str, source: &str) -> Scope {
    let mut rest = lex(&format!("{source} }}"));
    let closing = rest.pop().expect("the closing brace");
    Scope {
        name: name.to_string(),
        code: Cursor {
            rest,
            end: end_token(closing.range),
        },
    }
}

/// 本体のない範囲。修飾、先端、終端を、空白で区切って書く。
fn chunk(modifiers: &str, head: &str, tail: &str) -> Chunk {
    chunk_with_body(modifiers, head, vec![], tail)
}

/// 範囲。修飾、先端、終端を、この順に、空白で区切って書いた一行を、ファイルの全部とする。本体 `body` の字句の位置は、
/// その一行と、そろえない。
///
/// 範囲の `range` は、その一行の、最初の字句の始まりから、最後の字句の終わりまで。
///
/// 並びの終わりの字句（`Cursor.end`）の位置は、すぐ後ろにある字句の位置: 修飾と先端は、後ろの部分の最初の字句（本体が
/// あれば、先端の後ろは、本体の最初の字句）。終端は、ファイルの終わり。
fn chunk_with_body(modifiers: &str, head: &str, body: Vec<Chunk>, tail: &str) -> Chunk {
    let source = format!("{modifiers} {head} {tail}");
    let source = source.trim();
    let mut tokens = lex(source).into_iter();
    let mut part = |text: &str| -> Vec<Token> { tokens.by_ref().take(lex(text).len()).collect() };
    let (modifiers, head, tail) = (part(modifiers), part(head), part(tail));
    let file_end = empty_at(position_at(source, source.len()));
    let tail_start = tail.first().map_or(file_end.clone(), |t| t.range.clone());
    let body_start = body.iter().flat_map(flatten).next().map(|t| t.range);
    let head_start = head.first().map_or(tail_start.clone(), |t| t.range.clone());
    let first = modifiers.first().or(head.first()).or(tail.first());
    let last = tail.last().or(head.last()).or(modifiers.last());
    let range = Range {
        start: first.map_or(file_end.start.clone(), |t| t.range.start.clone()),
        end: last.map_or(file_end.end.clone(), |t| t.range.end.clone()),
    };
    Chunk {
        range,
        modifiers: Cursor {
            rest: modifiers,
            end: end_token(head_start),
        },
        head: Cursor {
            rest: head,
            end: end_token(body_start.unwrap_or(tail_start)),
        },
        body,
        tail: Cursor {
            rest: tail,
            end: end_token(file_end),
        },
    }
}

/// 名前空間 `a` の宣言。
fn declaration(modifiers: &str, head: &str, tail: &str) -> Declaration {
    Declaration {
        namespace: "a".to_string(),
        chunk: chunk(modifiers, head, tail),
    }
}

/// デコレータの宣言の範囲 `chunk` の、名前を読んだ結果（配線 `declaredName` が返すもの）: 先端の、`decorator` と、あれば `fn` の
/// 後ろの字句と、その後ろの位置。
fn decorator_named(chunk: &Chunk) -> Step {
    let head = &chunk.head.rest;
    let at = if head.get(1).is_some_and(|token| token.text == "fn") {
        2
    } else {
        1
    };
    Step {
        token: head[at].clone(),
        next: Cursor {
            rest: head[at + 1..].to_vec(),
            end: chunk.head.end.clone(),
        },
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
fn assert_covers(chunks: &[Chunk], code: &[Token]) {
    let got: Vec<Token> = chunks.iter().flat_map(flatten).collect();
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
            then: then(|got: &Got<Cursor>| {
                let rest = locate(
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
                let end = position_at(TOKENS_CONTENT, TOKENS_CONTENT.len());
                let want = Cursor {
                    rest,
                    end: end_token(empty_at(end)),
                };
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
        let input = cursor(SCOPES_SOURCE);
        let file_end = empty_at(position_at(SCOPES_SOURCE, SCOPES_SOURCE.len()));
        let scope = |name: &str, rest: Vec<Token>, end: Range| Scope {
            name: name.to_string(),
            code: Cursor {
                rest,
                end: end_token(end),
            },
        };
        let want = vec![
            scope("", tokens[..4].to_vec(), file_end),
            scope(
                "a",
                [&tokens[8..13], &tokens[22..27]].concat(),
                tokens[27].range.clone(),
            ),
            scope("a.b", tokens[16..21].to_vec(), tokens[21].range.clone()),
        ];
        ScopesCase {
            tokens: input,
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

/// 葉 `chunks` の例: 修飾と本体を持つ宣言、本体のない宣言、名前の位置が予約語の宣言（`model else`）、`try` の文とレコードリテラルを持つ op。
const CHUNKS_SOURCE: &str =
    "/** d */ @ m.k export model M extends B { x : string ; } fn f ( ) ; model else { } \
     fn g ( ) { try { h ( ) ; } catch ( e ) { k ( { a : 1 } ) ; } ; }";

/// 並びの終わりの字句が、文字を持たず、位置が、すぐ後ろにある字句 `next` の位置であることを確かめる。
fn assert_ends_before(cursor: &Cursor, next: &Token) {
    assert_eq!(cursor.end, end_token(next.range.clone()));
}

impl ChunksCases for Cases {
    fn ok(&self) -> ChunksCase {
        let scope = namespace_scope("a", CHUNKS_SOURCE);
        let code = scope.code.rest.clone();
        let closing = scope.code.end.clone();
        ChunksCase {
            scope,
            then: then(move |got: &Got<Vec<Chunk>>| {
                let got = value(got);
                assert_covers(got, &code);
                let shapes: Vec<String> = got.iter().map(shape).collect();
                assert_eq!(
                    shapes,
                    vec![
                        "</** d */ @ m.k export|model M extends B {|<|x : string||;>|}>",
                        "<|fn f ( )||;>",
                        "<|model else {||}>",
                        "<|fn g ( ) {|<|try {|<|h ( )||;>|}>,<|catch ( e ) {|<|k ( { a : 1 } )||;>|} ;>|}>",
                    ]
                );
                let model = &got[0];
                assert_ends_before(&model.modifiers, &code[4]);
                assert_ends_before(&model.head, &code[9]);
                assert_ends_before(&model.body[0].head, &code[12]);
                assert_ends_before(&model.body[0].tail, &code[13]);
                assert_ends_before(&model.tail, &code[14]);
                assert_eq!(got[3].tail.end, closing);
            }),
        }
    }
}

/// 文章のないデコレータのタグを持つ、説明のコメント。
const BARE_TAG_COMMENT: &str = "/**\n * 文章のないタグ\n * @note.mark\n */";
/// 文章のあるデコレータのタグを持つ、説明のコメント。
const DECORATOR_TAG_COMMENT: &str = "/**\n * 説明\n * @note.context 文章\n */";

/// 違反が一つで、その位置が、`source` の中の `tag` から始まることを確かめる。
fn assert_one_tag_violation(violations: &[Violation], source: &str, tag: &str) {
    assert_eq!(violations.len(), 1, "violations: {violations:?}");
    let offset = source.find(tag).unwrap();
    assert_eq!(violations[0].found.range.start, position_at(source, offset));
}

impl TagViolationsCases for Cases {
    fn ok(&self) -> TagViolationsCase {
        TagViolationsCase {
            modifiers: cursor(BARE_TAG_COMMENT),
            then: then(|got: &Got<Vec<Violation>>| {
                assert_one_tag_violation(value(got), BARE_TAG_COMMENT, "@note.mark");
            }),
        }
    }
}

impl PlainTagViolationsCases for Cases {
    fn ok(&self) -> PlainTagViolationsCase {
        PlainTagViolationsCase {
            modifiers: cursor(DECORATOR_TAG_COMMENT),
            then: then(|got: &Got<Vec<Violation>>| {
                assert_one_tag_violation(value(got), DECORATOR_TAG_COMMENT, "@note.context");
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
        let at = cursor("a ( )");
        let want = at.rest[0].clone();
        EnclosedCase {
            at,
            then: found_is(want),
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

/// 型の式: 頭 `prefix`、後ろの印 `suffixes`、絞り込みのケース `cases`。
fn expr(prefix: TypePrefix, suffixes: &[&Token], cases: &[&Token]) -> TypeExpr {
    TypeExpr {
        prefix,
        suffixes: suffixes.iter().map(|token| (*token).clone()).collect(),
        cases: cases.iter().map(|token| (*token).clone()).collect(),
        range: no_range(),
    }
}

/// 後ろの印も、絞り込みもない、型の式。
fn plain(prefix: TypePrefix) -> TypeExpr {
    expr(prefix, &[], &[])
}

/// 型の式の頭: 名前。
fn named(name: &Token) -> TypePrefix {
    TypePrefix::Named(name.clone())
}

/// 型の式の頭: リテラル。
fn literal(value: &Token) -> TypePrefix {
    TypePrefix::Literal(value.clone())
}

/// 型の式の頭: 形の語 `shape` と、中の型 `inner`。
fn shaped(shape: &Token, inner: TypeExpr) -> TypePrefix {
    TypePrefix::Shaped(Box::new(ShapedType {
        shape: shape.clone(),
        inner,
    }))
}

impl TypeExprCases for Cases {
    fn ok(&self) -> TypeExprCase {
        let at = cursor("list < a.B > [ ] ? =");
        let t = at.rest.clone();
        let want = expr(shaped(&t[0], plain(named(&t[2]))), &[&t[4], &t[6]], &[]);
        TypeExprCase {
            at,
            then: then(move |got: &Got<TypeRead>| {
                let got = value(got);
                assert_eq!(unranged(&got.expr), want);
                assert_eq!(texts(&got.next.rest), vec!["="]);
            }),
        }
    }

    fn out_of_order(&self) -> TypeExprCase {
        let at = cursor("list < >");
        let want = at.rest[2].clone();
        TypeExprCase {
            at,
            then: found_is(want),
        }
    }

    fn unreadable(&self) -> TypeExprCase {
        TypeExprCase {
            at: cursor("list < $ >"),
            then: then(|got: &Got<TypeRead>| {
                assert_eq!(thrown::<_, Unreadable>(got).found.text, UNREADABLE);
            }),
        }
    }

    fn out_of_range(&self) -> TypeExprCase {
        TypeExprCase {
            at: cursor("9223372036854775808 [ ]"),
            then: then(|got: &Got<TypeRead>| {
                assert_eq!(thrown::<_, OutOfRange>(got).found.text, TOO_BIG);
            }),
        }
    }
}

/// 一行に書いたものが、`want` で、その字句が、`source` の、その位置にあることを確かめる。
fn assert_shown(source: &str, got: &Shown, want: &str) {
    assert_eq!(got.text, want, "{source}");
    got.assert_in(source);
}

/// 葉 `decorators` が読んだ適用が、`want`（適用を、空白で区切る）で、後ろの位置の字句が、`rest` であることを確かめる。
fn assert_decorators(source: &str, got: &DecoratorsRead, want: &str, rest: &[&str]) {
    let line = shown(|s| {
        for (i, decorator) in got.decorators.iter().enumerate() {
            if i > 0 {
                s.text.push(' ');
            }
            s.decorator(decorator);
        }
    });
    assert_shown(source, &line, want);
    assert_eq!(texts(&got.next.rest), rest, "{source}");
}

impl DecoratorsCases for Cases {
    fn ok(&self) -> DecoratorsCase {
        let source = "@ a.b ( 1 , name : \"x\" ) @ c export model";
        DecoratorsCase {
            at: cursor(source),
            then: then(move |got: &Got<DecoratorsRead>| {
                assert_decorators(
                    source,
                    value(got),
                    "@a.b(1, name: \"x\") @c",
                    &["export", "model"],
                );
            }),
        }
    }

    fn out_of_order(&self) -> DecoratorsCase {
        let at = cursor("@ ( 1 ) model");
        let want = at.rest[1].clone();
        DecoratorsCase {
            at,
            then: found_is(want),
        }
    }

    fn unreadable(&self) -> DecoratorsCase {
        DecoratorsCase {
            at: cursor("@ a.b ( $ ) model"),
            then: then(|got: &Got<DecoratorsRead>| {
                assert_eq!(thrown::<_, Unreadable>(got).found.text, UNREADABLE);
            }),
        }
    }

    fn out_of_range(&self) -> DecoratorsCase {
        DecoratorsCase {
            at: cursor("@ a.b ( 9223372036854775808 ) model"),
            then: then(|got: &Got<DecoratorsRead>| {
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

/// 葉 `opType` が読んだ関数の型が、`want` で、後ろの位置の字句が、`rest` であることを確かめる。
fn assert_op_type(source: &str, got: &FnTypeRead, want: &str, rest: &[&str]) {
    assert_shown(source, &shown(|s| s.fn_type(&got.type_)), want);
    assert_eq!(texts(&got.next.rest), rest, "{source}");
}

impl OpTypeCases for Cases {
    fn ok(&self) -> OpTypeCase {
        let source = "User throws Taken , Gone prevents effects reads users effects add {";
        OpTypeCase {
            at: cursor(source),
            then: then(move |got: &Got<FnTypeRead>| {
                assert_op_type(
                    source,
                    value(got),
                    ": User throws Taken, Gone prevents reads users effects add",
                    &["{"],
                );
            }),
        }
    }

    fn out_of_order(&self) -> OpTypeCase {
        let at = cursor("User throws {");
        let want = at.rest[2].clone();
        OpTypeCase {
            at,
            then: found_is(want),
        }
    }

    fn unreadable(&self) -> OpTypeCase {
        OpTypeCase {
            at: cursor("User throws $"),
            then: then(|got: &Got<FnTypeRead>| {
                assert_eq!(thrown::<_, Unreadable>(got).found.text, UNREADABLE);
            }),
        }
    }

    fn out_of_range(&self) -> OpTypeCase {
        OpTypeCase {
            at: cursor("9223372036854775808 throws Taken"),
            then: then(|got: &Got<FnTypeRead>| {
                assert_eq!(thrown::<_, OutOfRange>(got).found.text, TOO_BIG);
            }),
        }
    }
}

/// 並びの葉が投げた例外の、来た字句が、`want` であることを確かめる。
fn found_is<T: 'static>(want: Token) -> Then<T> {
    then(move |got: &Got<T>| {
        assert_eq!(thrown::<_, OutOfOrder>(got).found, want);
    })
}

/// model の範囲。本体は `body`。
fn model_of(body: Vec<Chunk>) -> Chunk {
    chunk_with_body("", "model M {", body, "}")
}

fn field() -> Chunk {
    chunk("", "id : string", ";")
}

fn index() -> Chunk {
    chunk("", "[ name : string ] : string", ";")
}

fn call() -> Chunk {
    chunk("", "note ( )", ";")
}

impl MemberSequenceCases for Cases {
    fn ok(&self) -> MemberSequenceCase {
        MemberSequenceCase {
            owner: model_of(vec![field(), chunk("", "override hash : never", ";")]),
            then: None,
        }
    }

    fn out_of_order(&self) -> MemberSequenceCase {
        let owner = model_of(vec![index(), field()]);
        let want = owner.body[1].head.rest[0].clone();
        MemberSequenceCase {
            owner,
            then: found_is(want),
        }
    }
}

/// ソース `source` の、最初の宣言の範囲。葉 `tokens`、`scopes`、`chunks` で分ける（字句の位置は、`source` の中の位置）。
fn owner_of(source: &str) -> Chunk {
    let file = SourceFile {
        path: "a.hozo".to_string(),
        content: source.to_string(),
    };
    let tokens = Analyzer.tokens(&file);
    let scoping = Analyzer.scopes(value(&tokens));
    let declarations = Analyzer.chunks(&value(&scoping).scopes[0]);
    value(&declarations)[0].clone()
}

/// `source` を、葉 `tokens` で分けた字句のうち、文字が `text` の、`nth` 番目（0 から）。
fn nth_token(source: &str, text: &str, nth: usize) -> Token {
    let file = SourceFile {
        path: "a.hozo".to_string(),
        content: source.to_string(),
    };
    let tokens = Analyzer.tokens(&file);
    let found = value(&tokens)
        .rest
        .iter()
        .filter(|token| token.text == text)
        .nth(nth)
        .cloned();
    found.unwrap_or_else(|| panic!("{source}: no token {text:?} #{nth}"))
}

/// 期待する違反一つ: 種類と、来た字句（文字と、`source` の中で、その文字の字句の何番目か）。設計が、来た字句を決めて
/// いない違反は、来た字句を `None` にして、種類だけ比べる。
type WantFault = (Fault, Option<(&'static str, usize)>);

/// 葉 `wiringBody` が、`source` の最初の宣言の範囲から返したものが、木 `want`（本体を持たなければ `None`）と、違反
/// `faults`（書いた順）であることを確かめる。
fn assert_wiring(source: &str, got: &Got<WiringRead>, want: Option<&str>, faults: &[WantFault]) {
    let read = value(got);
    match (&read.block, want) {
        (Some(block), Some(want)) => assert_shown(source, &shown(|s| s.body(block)), want),
        (None, None) => {}
        (block, want) => panic!("{source}: want the body {want:?}, got {block:?}"),
    }
    let kinds: Vec<Fault> = read
        .violations
        .iter()
        .map(|violation| match classify_fault(&Analyzer, violation) {
            Ok(kind) => kind,
            Err(err) => panic!("{source}: want the kind of {violation:?}, got error {err}"),
        })
        .collect();
    let want_kinds: Vec<Fault> = faults.iter().map(|(kind, _)| *kind).collect();
    assert_eq!(kinds, want_kinds, "{source}: {:?}", read.violations);
    for (violation, (_, found)) in read.violations.iter().zip(faults) {
        if let Some((text, nth)) = found {
            assert_eq!(violation.found, nth_token(source, text, *nth), "{source}");
        }
    }
}

const WIRING_OK: &str = "fn f() { note(); try { note(); } catch (e) { note(); } return x; }";

impl WiringBodyCases for Cases {
    fn ok(&self) -> WiringBodyCase {
        WiringBodyCase {
            owner: owner_of(WIRING_OK),
            then: then(|got: &Got<WiringRead>| {
                assert_wiring(
                    WIRING_OK,
                    got,
                    Some("{ note(); try { note(); } catch (e) { note(); }; return x; }"),
                    &[],
                );
            }),
        }
    }
}

impl EffectTypeCases for Cases {
    fn ok(&self) -> EffectTypeCase {
        let source = "User throws Taken , Gone effects users.put as Stage.Accepted";
        EffectTypeCase {
            at: cursor(source),
            then: then(move |got: &Got<EffectType>| {
                assert_shown(
                    source,
                    &shown(|s| s.effect_type(value(got))),
                    ": User throws Taken, Gone effects users.put as Stage.Accepted",
                );
            }),
        }
    }

    fn out_of_order(&self) -> EffectTypeCase {
        let at = cursor("throws effects users.post");
        let want = at.rest[1].clone();
        EffectTypeCase {
            at,
            then: found_is(want),
        }
    }

    fn unreadable(&self) -> EffectTypeCase {
        EffectTypeCase {
            at: cursor("effects $"),
            then: then(|got: &Got<EffectType>| {
                assert_eq!(thrown::<_, Unreadable>(got).found.text, UNREADABLE);
            }),
        }
    }

    fn out_of_range(&self) -> EffectTypeCase {
        EffectTypeCase {
            at: cursor("9223372036854775808 effects users.post"),
            then: then(|got: &Got<EffectType>| {
                assert_eq!(thrown::<_, OutOfRange>(got).found.text, TOO_BIG);
            }),
        }
    }
}

impl ClassifySubjectCases for Cases {
    fn ok(&self) -> ClassifySubjectCase {
        let source = "of carts , orders {";
        ClassifySubjectCase {
            at: cursor(source),
            then: then(move |got: &Got<ClassifySubject>| {
                assert_shown(
                    source,
                    &shown(|s| s.classify_subject(value(got))),
                    "carts, orders",
                );
            }),
        }
    }

    fn out_of_order(&self) -> ClassifySubjectCase {
        let at = cursor("carts {");
        let want = at.rest[0].clone();
        ClassifySubjectCase {
            at,
            then: found_is(want),
        }
    }

    fn unreadable(&self) -> ClassifySubjectCase {
        ClassifySubjectCase {
            at: cursor("of $ {"),
            then: then(|got: &Got<ClassifySubject>| {
                assert_eq!(thrown::<_, Unreadable>(got).found.text, UNREADABLE);
            }),
        }
    }

    fn out_of_range(&self) -> ClassifySubjectCase {
        ClassifySubjectCase {
            at: cursor("of 9223372036854775808 {"),
            then: then(|got: &Got<ClassifySubject>| {
                assert_eq!(thrown::<_, OutOfRange>(got).found.text, TOO_BIG);
            }),
        }
    }
}

impl CaseTypingsCases for Cases {
    fn ok(&self) -> CaseTypingsCase {
        let source = ": find as M , User as else";
        CaseTypingsCase {
            at: cursor(source),
            then: then(move |got: &Got<Vec<CaseTyping>>| {
                assert_shown(
                    source,
                    &shown(|s| s.case_typings(value(got))),
                    "find as M, User as kw(else)",
                );
            }),
        }
    }

    fn out_of_order(&self) -> CaseTypingsCase {
        let at = cursor(": find M");
        let want = at.rest[2].clone();
        CaseTypingsCase {
            at,
            then: found_is(want),
        }
    }

    fn unreadable(&self) -> CaseTypingsCase {
        CaseTypingsCase {
            at: cursor(": $ as M"),
            then: then(|got: &Got<Vec<CaseTyping>>| {
                assert_eq!(thrown::<_, Unreadable>(got).found.text, UNREADABLE);
            }),
        }
    }

    fn out_of_range(&self) -> CaseTypingsCase {
        CaseTypingsCase {
            at: cursor(": 9223372036854775808 as M"),
            then: then(|got: &Got<Vec<CaseTyping>>| {
                assert_eq!(thrown::<_, OutOfRange>(got).found.text, TOO_BIG);
            }),
        }
    }
}

/// 修飾、先端、終端から、`chunk_with_body` が、ファイルの全部とする一行。
fn chunk_source(modifiers: &str, head: &str, tail: &str) -> String {
    format!("{modifiers} {head} {tail}").trim().to_string()
}

impl DecoratorHeadCases for Cases {
    fn ok(&self) -> DecoratorHeadCase {
        let (modifiers, head) = (
            "@ repeatable export",
            "decorator mark ( name : string ) for model , state",
        );
        let source = chunk_source(modifiers, head, ";");
        let chunk = chunk(modifiers, head, ";");
        DecoratorHeadCase {
            named: decorator_named(&chunk),
            chunk,
            body: None,
            then: then(move |got: &Got<DecoratorDecl>| {
                assert_shown(
                    &source,
                    &shown(|s| s.decorator_decl(value(got))),
                    "DecoratorFor: marks=[repeatable] export mark(name: string) for model, state",
                );
            }),
        }
    }

    fn out_of_order(&self) -> DecoratorHeadCase {
        let chunk = chunk("", "decorator mark for namespace", ";");
        let want = chunk.head.rest[3].clone();
        DecoratorHeadCase {
            named: decorator_named(&chunk),
            chunk,
            body: None,
            then: found_is(want),
        }
    }

    fn unreadable(&self) -> DecoratorHeadCase {
        let chunk = chunk("", "decorator alias = plain ( $ )", ";");
        DecoratorHeadCase {
            named: decorator_named(&chunk),
            chunk,
            body: None,
            then: then(|got: &Got<DecoratorDecl>| {
                assert_eq!(thrown::<_, Unreadable>(got).found.text, UNREADABLE);
            }),
        }
    }

    fn out_of_range(&self) -> DecoratorHeadCase {
        let chunk = chunk("", "decorator alias = plain ( 9223372036854775808 )", ";");
        DecoratorHeadCase {
            named: decorator_named(&chunk),
            chunk,
            body: None,
            then: then(|got: &Got<DecoratorDecl>| {
                assert_eq!(thrown::<_, OutOfRange>(got).found.text, TOO_BIG);
            }),
        }
    }
}

/// 宣言の表の一行: ファイル `file` の、名前空間 `namespace` の、名前 `name` の宣言。宣言は、先端 `head`（`name` を含む）と、
/// 終端 `tail`。
fn entry(file: &str, namespace: &str, head: &str, tail: &str, name: &str) -> Entry {
    let mut declaration = declaration("", head, tail);
    declaration.namespace = namespace.to_string();
    let found = declaration
        .chunk
        .head
        .rest
        .iter()
        .find(|token| token.text == name);
    Entry {
        file: file.to_string(),
        name: found
            .unwrap_or_else(|| panic!("{name:?} is not in {head:?}"))
            .clone(),
        declaration,
    }
}

/// 名前 `name` の model の行。
fn model_entry(file: &str, namespace: &str, name: &str) -> Entry {
    entry(file, namespace, &format!("model {name} {{"), "}", name)
}

/// 名前 `name` の op の行。
fn op_entry(file: &str, namespace: &str, name: &str) -> Entry {
    entry(file, namespace, &format!("fn {name} ( )"), ";", name)
}

/// 核の型と形の名前（`main/docs/grammar.md`「予約語」の 14 語）。
const CORE_NAMES: [&str; 14] = [
    "string", "boolean", "int", "float", "datetime", "date", "time", "duration", "unknown", "void",
    "never", "list", "nullable", "single",
];

impl DuplicatesCases for Cases {
    fn ok(&self) -> DuplicatesCase {
        let table = vec![
            model_entry("a.hozo", "a", "X"),
            model_entry("a.hozo", "a", "Y"),
            op_entry("a.hozo", "a", "Y"),
            model_entry("b.hozo", "a", "X"),
        ];
        let want = vec![table[2].clone(), table[3].clone()];
        DuplicatesCase {
            table,
            known: vec![],
            then: then(move |got: &Got<Vec<Entry>>| {
                assert_eq!(*value(got), want);
            }),
        }
    }
}

impl CoreNamedCases for Cases {
    fn ok(&self) -> CoreNamedCase {
        let table = vec![
            model_entry("a.hozo", "a", "Item"),
            model_entry("a.hozo", "a", "time"),
            op_entry("a.hozo", "a", "list"),
            entry("b.hozo", "", "exception void", ";", "void"),
        ];
        let want = vec![table[1].clone(), table[3].clone()];
        CoreNamedCase {
            table,
            then: then(move |got: &Got<Vec<Entry>>| {
                assert_eq!(*value(got), want);
            }),
        }
    }
}

/// メッセージが、空でないことを確かめる。文は、実装が決める。
fn not_empty() -> Then<String> {
    then(|got: &Got<String>| {
        assert!(!value(got).is_empty());
    })
}

impl DuplicateMessageCases for Cases {
    fn ok(&self) -> DuplicateMessageCase {
        DuplicateMessageCase {
            name: word("Order"),
            then: not_empty(),
        }
    }
}

impl VocabularyDuplicateMessageCases for Cases {
    fn ok(&self) -> VocabularyDuplicateMessageCase {
        VocabularyDuplicateMessageCase {
            name: word("get"),
            then: not_empty(),
        }
    }
}

impl CoreNameMessageCases for Cases {
    fn ok(&self) -> CoreNameMessageCase {
        CoreNameMessageCase {
            name: word("string"),
            then: not_empty(),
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
    fn tag_violations(&self) -> &dyn TagViolationsCases {
        self
    }
    fn plain_tag_violations(&self) -> &dyn PlainTagViolationsCases {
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
    fn member_sequence(&self) -> &dyn MemberSequenceCases {
        self
    }
    fn wiring_body(&self) -> &dyn WiringBodyCases {
        self
    }
    fn effect_type(&self) -> &dyn EffectTypeCases {
        self
    }
    fn classify_subject(&self) -> &dyn ClassifySubjectCases {
        self
    }
    fn case_typings(&self) -> &dyn CaseTypingsCases {
        self
    }
    fn decorator_head(&self) -> &dyn DecoratorHeadCases {
        self
    }
    fn duplicates(&self) -> &dyn DuplicatesCases {
        self
    }
    fn core_named(&self) -> &dyn CoreNamedCases {
        self
    }
    fn duplicate_message(&self) -> &dyn DuplicateMessageCases {
        self
    }
    fn vocabulary_duplicate_message(&self) -> &dyn VocabularyDuplicateMessageCases {
        self
    }
    fn core_name_message(&self) -> &dyn CoreNameMessageCases {
        self
    }
}

#[test]
fn leaves() {
    run_leaves(&Analyzer, &Cases);
}

// ---- 葉を、じかに呼ぶ ----

/// 葉 `duplicates` が、`table` から、番号 `want` の行を、その順に返すことを確かめる。
fn assert_duplicates(table: &Vec<Entry>, want: &[usize]) {
    let want: Vec<Entry> = want.iter().map(|at| table[*at].clone()).collect();
    assert_eq!(*value(&Analyzer.duplicates(table, &vec![])), want);
}

/// 葉 `duplicates` が、`table` と、先にある表 `known` から、`table` の、番号 `want` の行を、その順に返すことを確かめる。
fn assert_duplicates_after(table: &Vec<Entry>, known: &Vec<Entry>, want: &[usize]) {
    let want: Vec<Entry> = want.iter().map(|at| table[*at].clone()).collect();
    assert_eq!(*value(&Analyzer.duplicates(table, known)), want);
}

/// 葉 `duplicates`: 同じスコープに、同じ名前の、先にある表（`known`）の行がある行（`Requirement.ANALYZER_REQ5`、
/// 決定 ANALYZER_ADR10）。
#[test]
fn duplicate_entries_after_known() {
    let known = vec![
        entry(
            "hozo:plugin/http/spec/http.hozo",
            "http",
            "decorator get for op",
            ";",
            "get",
        ),
        model_entry("hozo:plugin/http/spec/http.hozo", "http", "Request"),
        model_entry("hozo:plugin/http/spec/http.hozo", "", "Global"),
    ];
    let mut s = Suite::new();
    s.case(
        "先にある表の行と、同じスコープの、同じ名前の行",
        || {
            let table = vec![
                model_entry("a.hozo", "http", "Mine"),
                model_entry("a.hozo", "http", "Request"),
            ];
            assert_duplicates_after(&table, &known, &[1]);
        },
    );
    s.case("宣言の種類が違っても、当たる", || {
        let table = vec![op_entry("a.hozo", "http", "get")];
        assert_duplicates_after(&table, &known, &[0]);
    });
    s.case(
        "別のスコープの、同じ名前は、当たらない",
        || {
            let table = vec![
                model_entry("a.hozo", "", "Request"),
                model_entry("a.hozo", "http.sub", "Request"),
                model_entry("a.hozo", "http", "Global"),
            ];
            assert_duplicates_after(&table, &known, &[]);
        },
    );
    s.case("グローバルの、同じ名前", || {
        let table = vec![model_entry("a.hozo", "", "Global")];
        assert_duplicates_after(&table, &known, &[0]);
    });
    s.case(
        "先にある表の行と当たる行が、二つあれば、どちらも返す。返す行は、一つの行につき、一度",
        || {
            let table = vec![
                model_entry("a.hozo", "http", "Request"),
                op_entry("b.hozo", "http", "Request"),
            ];
            assert_duplicates_after(&table, &known, &[0, 1]);
        },
    );
    s.case(
        "表の中の重なりと、先にある表との重なりを、表の順に返す",
        || {
            let table = vec![
                model_entry("a.hozo", "a", "X"),
                op_entry("a.hozo", "http", "get"),
                model_entry("a.hozo", "a", "X"),
            ];
            assert_duplicates_after(&table, &known, &[1, 2]);
        },
    );
    s.case(
        "先にある表の行は、返さない: 先にある表の中の重なりも",
        || {
            let twice = vec![
                model_entry("hozo:plugin/x/x.hozo", "x", "Same"),
                model_entry("hozo:plugin/y/y.hozo", "x", "Same"),
            ];
            let table = vec![model_entry("a.hozo", "a", "Other")];
            assert_duplicates_after(&table, &twice, &[]);
        },
    );
    s.case(
        "空の表は、先にある表があっても、空",
        || {
            assert_duplicates_after(&vec![], &known, &[]);
        },
    );
    s.finish();
}

/// 葉 `duplicates`: 同じスコープに、同じ名前の、前の行がある行（`Requirement.ANALYZER_REQ5`）。
#[test]
fn duplicate_entries() {
    let mut s = Suite::new();
    s.case("空の表", || {
        assert_duplicates(&vec![], &[]);
    });
    s.case("名前が、みな違う", || {
        let table = vec![
            model_entry("a.hozo", "a", "X"),
            op_entry("a.hozo", "a", "f"),
            model_entry("a.hozo", "a", "Y"),
        ];
        assert_duplicates(&table, &[]);
    });
    s.case(
        "別のスコープの、同じ名前は、当たらない",
        || {
            let table = vec![
                model_entry("a.hozo", "a", "X"),
                model_entry("a.hozo", "b", "X"),
                model_entry("a.hozo", "a.sub", "X"),
                model_entry("a.hozo", "", "X"),
            ];
            assert_duplicates(&table, &[]);
        },
    );
    s.case("宣言の種類が違っても、当たる", || {
        let table = vec![
            model_entry("a.hozo", "a", "X"),
            op_entry("a.hozo", "a", "X"),
        ];
        assert_duplicates(&table, &[1]);
    });
    s.case("三つ目も、当たる", || {
        let table = vec![
            model_entry("a.hozo", "a", "X"),
            op_entry("a.hozo", "a", "X"),
            entry("a.hozo", "a", "state X : int", ";", "X"),
        ];
        assert_duplicates(&table, &[1, 2]);
    });
    s.case("ファイルが分かれた、同じ名前空間", || {
        let table = vec![
            model_entry("a.hozo", "a", "X"),
            model_entry("a.hozo", "a", "Y"),
            model_entry("b.hozo", "a", "X"),
        ];
        assert_duplicates(&table, &[2]);
    });
    s.case("グローバル", || {
        let table = vec![
            model_entry("a.hozo", "", "G"),
            entry("b.hozo", "", "exception G", ";", "G"),
        ];
        assert_duplicates(&table, &[1]);
    });
    s.case(
        "大文字と小文字の違う名前は、当たらない",
        || {
            let table = vec![
                model_entry("a.hozo", "a", "Hover"),
                op_entry("a.hozo", "a", "hover"),
            ];
            assert_duplicates(&table, &[]);
        },
    );
    s.case("並びは、表の順", || {
        let table = vec![
            model_entry("a.hozo", "a", "X"),
            model_entry("a.hozo", "b", "Y"),
            model_entry("a.hozo", "b", "Y"),
            model_entry("b.hozo", "a", "X"),
            model_entry("b.hozo", "b", "Y"),
        ];
        assert_duplicates(&table, &[2, 3, 4]);
    });
    s.finish();
}

/// 葉 `coreNamed`: 型と分類の宣言で、名前が、核の型と形の名前の行（`Requirement.ANALYZER_REQ6`）。
#[test]
fn core_named_entries() {
    let mut s = Suite::new();
    s.case("空の表", || {
        assert!(value(&Analyzer.core_named(&vec![])).is_empty());
    });
    for name in CORE_NAMES {
        s.case(&format!("model {name}"), || {
            let table = vec![model_entry("a.hozo", "a", name)];
            assert_eq!(*value(&Analyzer.core_named(&table)), table);
        });
    }
    s.case("型と分類の宣言の、五つの種類", || {
        let table = vec![
            entry("a.hozo", "a", "model time {", "}", "time"),
            entry("a.hozo", "a", "scalar date extends string", ";", "date"),
            entry("a.hozo", "a", "union list {", "}", "list"),
            entry("a.hozo", "a", "exception void", ";", "void"),
            entry("a.hozo", "a", "classify nullable of U {", "}", "nullable"),
        ];
        assert_eq!(*value(&Analyzer.core_named(&table)), table);
    });
    s.case("ほかの種類の宣言は、当たらない", || {
        let table = vec![
            entry("a.hozo", "a", "fn string ( )", ";", "string"),
            entry("a.hozo", "a", "read fn list ( ) : reads items", ";", "list"),
            entry(
                "a.hozo",
                "a",
                "effect fn time ( ) : effects items.post",
                ";",
                "time",
            ),
            entry("a.hozo", "a", "state single : int", ";", "single"),
            entry("a.hozo", "a", "decorator date for model", ";", "date"),
        ];
        assert!(value(&Analyzer.core_named(&table)).is_empty());
    });
    s.case(
        "核の型と形の名前でない名前は、当たらない",
        || {
            let table = vec![
                model_entry("a.hozo", "a", "String"),
                model_entry("a.hozo", "a", "integer"),
                model_entry("a.hozo", "a", "any"),
            ];
            assert!(value(&Analyzer.core_named(&table)).is_empty());
        },
    );
    s.case("どのスコープでも、同じ", || {
        let table = vec![
            model_entry("a.hozo", "", "string"),
            model_entry("b.hozo", "a.b", "int"),
        ];
        assert_eq!(*value(&Analyzer.core_named(&table)), table);
    });
    s.finish();
}

/// 葉 `tokens` が、`content` を、文字の並び `want` の字句に分けることを確かめる。
fn assert_tokens(content: &str, want: &[&str]) {
    let file = SourceFile {
        path: "spec/a.hozo".to_string(),
        content: content.to_string(),
    };
    let got = Analyzer.tokens(&file);
    assert_eq!(texts(&value(&got).rest), want, "content: {content:?}");
}

/// 葉 `tokens` が返す、並びの終わりの字句が、文字を持たず、位置が、長さのない `line` 行 `col` 列であることを確かめる。
fn assert_tokens_end(content: &str, line: i64, col: i64) {
    let file = SourceFile {
        path: "spec/a.hozo".to_string(),
        content: content.to_string(),
    };
    let got = Analyzer.tokens(&file);
    assert_eq!(
        value(&got).end,
        end_token(empty_at(Position { line, col })),
        "content: {content:?}"
    );
}

/// 葉 `tokens`: ファイルの終わりの位置は、中身の、最後の文字の後ろ。
#[test]
fn tokens_end() {
    let mut s = Suite::new();
    s.case("中身が、字句で終わる", || {
        assert_tokens_end("state s: int", 1, 13);
    });
    s.case(
        "最後の字句の後ろに、改行とコメント",
        || {
            assert_tokens_end("state s: int\n\n// comment\n", 4, 1);
        },
    );
    s.case(
        "最後の字句の後ろに、改行で終わらないコメント",
        || {
            assert_tokens_end("state s: int; /* 捨てる */", 1, 24);
        },
    );
    s.case("最後の字句の後ろに、空白", || {
        assert_tokens_end("namespace a {\n  model M { }\n\n", 4, 1);
    });
    s.case("空の中身", || {
        assert_tokens_end("", 1, 1);
    });
    s.finish();
}

/// 葉 `tokens`: 空白として読み飛ばすのは、スペース、タブ、LF、CR だけ。ほかの、字句を作らない文字は、一つの字句にする。
#[test]
fn tokens_whitespace() {
    let mut s = Suite::new();
    s.case(
        "スペース、タブ、LF、CR は、読み飛ばす",
        || {
            assert_tokens("a b\tc\nd\r\ne", &["a", "b", "c", "d", "e"]);
        },
    );
    s.case("全角の空白（U+3000）は、字句", || {
        assert_tokens("a \u{3000} b", &["a", "\u{3000}", "b"]);
    });
    s.case("フォームフィード（U+000C）は、字句", || {
        assert_tokens("a \u{000C} b", &["a", "\u{000C}", "b"]);
    });
    s.finish();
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
        let input = cursor(
            "namespace a.namespace { fn f ( ) ; namespace inner { } } namespace b { fn g ( ) ; }",
        );
        let got = Analyzer.scopes(&input);
        let got = value(&got);
        let scopes: Vec<(&str, Vec<&str>)> = got
            .scopes
            .iter()
            .map(|scope| (scope.name.as_str(), texts(&scope.code.rest)))
            .collect();
        assert_eq!(
            scopes,
            vec![("", vec![]), ("b", vec!["fn", "g", "(", ")", ";"])]
        );
        let found: Vec<&Token> = got.violations.iter().map(|v| &v.found).collect();
        assert_eq!(found, vec![&input.rest[1]]);
    });
    s.case("対の「}」のない名前空間", || {
        let input = cursor("namespace a { fn f ( ) ; namespace inner { }");
        let got = Analyzer.scopes(&input);
        let got = value(&got);
        let names: Vec<&str> = got.scopes.iter().map(|scope| scope.name.as_str()).collect();
        assert_eq!(names, vec![""]);
        let found: Vec<&Token> = got.violations.iter().map(|v| &v.found).collect();
        assert_eq!(found, vec![&input.end]);
    });
    s.case(
        "前にデコレータの適用のある名前空間は、頭の違反",
        || {
            let input = cursor("@ m.k namespace a { fn f ( ) ; } namespace b { fn g ( ) ; }");
            let got = Analyzer.scopes(&input);
            let got = value(&got);
            let scopes: Vec<(&str, Vec<&str>)> = got
                .scopes
                .iter()
                .map(|scope| (scope.name.as_str(), texts(&scope.code.rest)))
                .collect();
            assert_eq!(
                scopes,
                vec![("", vec![]), ("b", vec!["fn", "g", "(", ")", ";"])]
            );
            assert_eq!(got.violations.len(), 1);
        },
    );
    s.case(
        "説明のコメントのタグに違反のある名前空間は、切り出す",
        || {
            let source = format!("{DECORATOR_TAG_COMMENT} namespace a {{ fn f ( ) ; }}");
            let got = Analyzer.scopes(&cursor(&source));
            let got = value(&got);
            let scopes: Vec<(&str, Vec<&str>)> = got
                .scopes
                .iter()
                .map(|scope| (scope.name.as_str(), texts(&scope.code.rest)))
                .collect();
            assert_eq!(
                scopes,
                vec![("", vec![]), ("a", vec!["fn", "f", "(", ")", ";"])]
            );
            assert_one_tag_violation(&got.violations, &source, "@note.context");
        },
    );
    s.case(
        "字句のない並びは、ファイルの直下の Scope 一つ",
        || {
            let got = Analyzer.scopes(&cursor(""));
            let got = value(&got);
            assert_eq!(
                got.scopes,
                vec![Scope {
                    name: String::new(),
                    code: cursor(""),
                }]
            );
            assert!(
                got.violations.is_empty(),
                "violations: {:?}",
                got.violations
            );
        },
    );
    s.case(
        "前に export のある名前空間は、頭の違反",
        || {
            let input = cursor("export namespace c { fn f ( ) ; } namespace b { fn g ( ) ; }");
            let got = Analyzer.scopes(&input);
            let got = value(&got);
            let scopes: Vec<(&str, Vec<&str>)> = got
                .scopes
                .iter()
                .map(|scope| (scope.name.as_str(), texts(&scope.code.rest)))
                .collect();
            assert_eq!(
                scopes,
                vec![("", vec![]), ("b", vec!["fn", "g", "(", ")", ";"])]
            );
            assert_eq!(got.violations.len(), 1);
        },
    );
    s.case(
        "ファイルの直下の並びの終わりは、受け取った並びの終わり",
        || {
            let mut input = cursor("state s : int");
            input.end = end_token(empty_at(Position { line: 4, col: 1 }));
            let got = Analyzer.scopes(&input);
            assert_eq!(value(&got).scopes[0].code, input);
        },
    );
    s.finish();
}

/// 葉 `chunks`: 誤りは、見つけない。対のない括弧も、範囲にする（決定 ANALYZER_ADR2）。
#[test]
fn chunks_cover_broken_code() {
    let code = cursor("model M { x : ; fn ( ; } } ] state");
    let scope = Scope {
        name: String::new(),
        code: code.clone(),
    };
    let got = Analyzer.chunks(&scope);
    assert_covers(value(&got), &code.rest);
}

/// 葉 `chunks`: スコープの最後の範囲の後ろに、字句がなければ、その範囲の並びの終わりの位置は、スコープの並びの終わり
/// （`Scope.code` の `Cursor.end`）。
#[test]
fn chunks_end_at_scope_end() {
    let mut s = Suite::new();
    s.case(
        "名前空間の最後の宣言は、名前空間を閉じる「}」",
        || {
            let scope = namespace_scope("a", "fn f ( ) ; state s : int");
            let got = Analyzer.chunks(&scope);
            let last = value(&got).last().expect("declarations");
            assert_eq!(last.head.end, scope.code.end);
            assert_eq!(last.tail.end, scope.code.end);
        },
    );
    s.case(
        "ファイルの直下の最後の宣言は、ファイルの終わり",
        || {
            let scope = Scope {
                name: String::new(),
                code: cursor("state s : int"),
            };
            let got = Analyzer.chunks(&scope);
            let last = value(&got).last().expect("declarations");
            assert_eq!(last.head.end, scope.code.end);
            assert_eq!(last.tail.end, scope.code.end);
        },
    );
    s.finish();
}

/// 葉 `chunks`: 宣言の先端の `{` は、型の `??` の後ろでも、本体の始まり。
#[test]
fn chunks_body_after_optional_type() {
    let scope = Scope {
        name: String::new(),
        code: cursor("fn f ( ) : M ?? { g ( ) ; }"),
    };
    let got = Analyzer.chunks(&scope);
    let shapes: Vec<String> = value(&got).iter().map(shape).collect();
    assert_eq!(shapes, vec!["<|fn f ( ) : M ?? {|<|g ( )||;>|}>"]);
}

/// 葉 `tagViolations` に、説明のコメント `comment` だけの修飾を渡す。
fn tag_violations(comment: &str) -> Vec<Violation> {
    value(&Analyzer.tag_violations(&cursor(comment))).clone()
}

/// 葉 `tagViolations` と `plainTagViolations`: `main/docs/grammar.md`「ドキュメンテーションコメント」の、タグの形。
#[test]
fn tags() {
    let mut s = Suite::new();
    s.case(
        "説明のコメントがなければ、違反はない",
        || {
            let got = Analyzer.tag_violations(&cursor("@ m.k export"));
            assert!(value(&got).is_empty(), "violations: {:?}", value(&got));
        },
    );
    s.case("形の正しいタグに、違反はない", || {
        let comment = "/**\n * 説明\n * @param id 番号\n * @throws a.Gone なくなった\n * @see a.b\n * @note.context 文章\n */";
        let got = tag_violations(comment);
        assert!(got.is_empty(), "violations: {got:?}");
    });
    s.case("名前のない @param", || {
        let comment = "/**\n * 説明\n * @param\n */";
        assert_one_tag_violation(&tag_violations(comment), comment, "@param");
    });
    s.case("名前が修飾された @param", || {
        let comment = "/**\n * @param a.b 説明\n */";
        assert_one_tag_violation(&tag_violations(comment), comment, "@param");
    });
    s.case("説明のある @see", || {
        let comment = "/**\n * @see a.b 説明\n */";
        assert_one_tag_violation(&tag_violations(comment), comment, "@see");
    });
    s.case(
        "説明のコメント一つが出す違反は、一つまで",
        || {
            let comment = "/**\n * @note.mark\n * @param\n */";
            assert_eq!(tag_violations(comment).len(), 1);
        },
    );
    s.case(
        "デコレータを付けられない所でも、言語のタグは書ける",
        || {
            let comment = "/**\n * 説明\n * @see a.b\n */";
            let got = Analyzer.plain_tag_violations(&cursor(comment));
            assert!(value(&got).is_empty(), "violations: {:?}", value(&got));
        },
    );
    s.case(
        "デコレータを付けられない所の、文章のないタグ",
        || {
            let got = Analyzer.plain_tag_violations(&cursor(BARE_TAG_COMMENT));
            assert_one_tag_violation(value(&got), BARE_TAG_COMMENT, "@note.mark");
        },
    );
    s.finish();
}

/// 葉 `memberSequence` が、例外 `OutOfOrder` を投げ、来た字句が `want` であることを確かめる。
fn assert_out_of_order(got: &Got<()>, want: &Token) {
    assert_eq!(thrown::<_, OutOfOrder>(got).found, *want);
}

fn assert_in_order(got: &Got<()>) {
    value(got);
}

/// 葉 `memberSequence` の、口の例のほかの並び。
#[test]
fn sequences() {
    let mut s = Suite::new();
    s.case("memberSequence: 空の本体", || {
        assert_in_order(&Analyzer.member_sequence(&model_of(vec![])));
    });
    s.case("memberSequence: Index 一つだけ", || {
        assert_in_order(&Analyzer.member_sequence(&model_of(vec![index()])));
    });
    s.case("memberSequence: フィールドの後ろの Index", || {
        let owner = model_of(vec![field(), index()]);
        assert_out_of_order(
            &Analyzer.member_sequence(&owner),
            &owner.body[1].head.rest[0],
        );
    });
    s.case(
        "memberSequence: フィールドの後ろの、修飾を持つ Index",
        || {
            let documented = chunk("/** d */", "[ name : string ] : string", ";");
            let owner = model_of(vec![field(), documented]);
            assert_out_of_order(
                &Analyzer.member_sequence(&owner),
                &owner.body[1].modifiers.rest[0],
            );
        },
    );
    s.case(
        "memberSequence: extends を持つ model の、修飾を持つ Index",
        || {
            let documented = chunk("/** d */", "[ name : string ] : string", ";");
            let owner = chunk_with_body("", "model M extends B {", vec![documented], "}");
            assert_out_of_order(
                &Analyzer.member_sequence(&owner),
                &owner.body[0].modifiers.rest[0],
            );
        },
    );
    s.case("memberSequence: extends を持つ model の Index", || {
        let owner = chunk_with_body("", "model M extends B {", vec![index()], "}");
        assert_out_of_order(
            &Analyzer.member_sequence(&owner),
            &owner.body[0].head.rest[0],
        );
    });
    s.case("memberSequence: その場で書く model の Index", || {
        let owner = chunk_with_body("", "Ready : {", vec![index()], "} ;");
        assert_out_of_order(
            &Analyzer.member_sequence(&owner),
            &owner.body[0].head.rest[0],
        );
    });
    s.case(
        "memberSequence: その場で書く model の、フィールドの並び",
        || {
            let owner = chunk_with_body("", "Ready : {", vec![field(), field()], "} ;");
            assert_in_order(&Analyzer.member_sequence(&owner));
        },
    );
    s.case("memberSequence: 二つ目の Index", || {
        let owner = model_of(vec![index(), index()]);
        assert_out_of_order(
            &Analyzer.member_sequence(&owner),
            &owner.body[1].head.rest[0],
        );
    });
    s.finish();
}

/// 葉 `wiringBody`: 本体の木と、違反（`Requirement.ANALYZER_REQ4`、`Requirement.ANALYZER_REQ13`〜`Requirement.ANALYZER_REQ15`）。
///
/// 行は、ソース、期待する木（本体を持たなければ `None`）、期待する違反。
#[test]
fn wiring_bodies() {
    use Fault::{Lexical, Order, Range as TooBig};
    let at = |text: &'static str, nth: usize| Some((text, nth));
    let cases: Vec<(&str, Option<&str>, Vec<WantFault>)> = vec![
        // 本体を持たない範囲
        ("fn f();", None, vec![]),
        ("exception Gone;", None, vec![]),
        ("decorator fn d();", None, vec![]),
        // 文の並び（`Block`）
        ("fn f() { }", Some("{ }"), vec![]),
        (
            "fn f() { note(); throw E; }",
            Some("{ note(); unread[throw] }"),
            vec![(Order, at("throw", 0))],
        ),
        (
            "fn f() { throw E; }",
            Some("{ unread[throw] }"),
            vec![(Order, at("throw", 0))],
        ),
        (
            "fn f() { note(); catch (e) { note(); } }",
            Some("{ note(); unread[catch] }"),
            vec![(Order, at("catch", 0))],
        ),
        (
            "fn f() { try { note(); } note(); }",
            Some("{ note(); unread[try] }"),
            vec![(Order, at("note", 1))],
        ),
        (
            "exception Gone: HttpError { throw E; }",
            Some("{ unread[throw] }"),
            vec![(Order, at("throw", 0))],
        ),
        (
            "decorator fn audited(next: fn) { next(); throw E; }",
            Some("{ next(); unread[throw] }"),
            vec![(Order, at("throw", 0))],
        ),
        (
            "fn f() { for (val i of xs) { throw E; } }",
            Some("{ for (i of xs) { unread[throw] }; }"),
            vec![(Order, at("throw", 0))],
        ),
        (
            "fn f() { try { throw E; } catch (e) { note(); } }",
            Some("{ try { unread[throw] } catch (e) { note(); }; }"),
            vec![(Order, at("throw", 0))],
        ),
        (
            "fn f() { disjoint { { throw E; } note(); } }",
            Some("{ disjoint { { unread[throw] }; note(); }; }"),
            vec![(Order, at("throw", 0))],
        ),
        // 最後にだけ `throw` の文を書ける、文の並び（`ArmBlock`、`CatchBlock`）
        (
            "fn f() { match (x by K) { A => { note(); throw E; }; } }",
            Some("{ match (x by K) { A => { note(); throw E; }; }; }"),
            vec![],
        ),
        (
            "fn f() { match (x by K) { A => { note(); note(); }; } }",
            Some("{ match (x by K) { A => { note(); note(); }; }; }"),
            vec![],
        ),
        (
            "fn f() { match (x by K) { A => { throw E; }; } }",
            Some("{ match (x by K) { A => { throw E; }; }; }"),
            vec![],
        ),
        (
            "fn f() { match (x by K) { A => { throw E; note(); }; } }",
            Some("{ match (x by K) { A => { note(); unread[throw] }; }; }"),
            vec![(Order, at("throw", 0))],
        ),
        (
            "fn f() { match (x by K) { A => note(); else => { note(); throw E; }; } }",
            Some("{ match (x by K) { A => note(); else => { note(); throw E; }; }; }"),
            vec![],
        ),
        (
            "fn f() { try { note(); } catch (e) { note(); throw e; } }",
            Some("{ try { note(); } catch (e) { note(); throw e; }; }"),
            vec![],
        ),
        // アームの並び（`MatchArms`）
        (
            "fn f() { match (x by K) { A, B => note(); else => note(); } }",
            Some("{ match (x by K) { A, B => note(); else => note(); }; }"),
            vec![],
        ),
        (
            "fn f() { match (x by K) { A => note(); B => note(); } }",
            Some("{ match (x by K) { A => note(); B => note(); }; }"),
            vec![],
        ),
        (
            "fn f() { match (x by K) { A => note(); else => note(); B => note(); } }",
            Some("{ match (x by K) { A => note(); else => note(); unread[B] }; }"),
            vec![(Order, at("B", 0))],
        ),
        (
            "fn f() { match (x by K) { else => note(); } }",
            Some("{ match (x by K) { unread[else] }; }"),
            vec![(Order, at("else", 0))],
        ),
        (
            "fn f() { match (x by K) { A => note(); else => note(); else => note(); } }",
            Some("{ match (x by K) { A => note(); else => note(); unread[else] }; }"),
            vec![(Order, at("else", 1))],
        ),
        (
            "fn f() { match (x by K) { } }",
            Some("{ unread[match] }"),
            vec![(Order, at("}", 0))],
        ),
        (
            "fn f() { try { note(); } catch (e by Failure) { A => note(); else => throw e; } }",
            Some("{ try { note(); } catch (e by Failure) { A => note(); else => throw e; }; }"),
            vec![],
        ),
        (
            "fn f() { val w = match (x by K) { A => note(); }; }",
            Some("{ val w = match (x by K) { A => note(); }; }"),
            vec![],
        ),
        // `disjoint` のアームの並び
        (
            "fn f() { disjoint { note(); note(); } }",
            Some("{ disjoint { note(); note(); }; }"),
            vec![],
        ),
        (
            "fn f() { disjoint { note(); note(); note(); } }",
            Some("{ disjoint { note(); note(); note(); }; }"),
            vec![],
        ),
        (
            "fn f() { disjoint { note(); } }",
            Some("{ unread[disjoint] }"),
            vec![(Order, at("}", 0))],
        ),
        (
            "fn f() { disjoint { } }",
            Some("{ unread[disjoint] }"),
            vec![(Order, at("}", 0))],
        ),
        // 文一つの頭
        (
            "fn f() { val x = g(y); }",
            Some("{ val x = g(y); }"),
            vec![],
        ),
        (
            "fn f() { val = g(y); }",
            Some("{ unread[val] }"),
            vec![(Order, at("=", 0))],
        ),
        (
            "fn f() { val x = g($); }",
            Some("{ unread[val] }"),
            vec![(Lexical, at(UNREADABLE, 0))],
        ),
        (
            "fn f() { val x = g(9223372036854775808); }",
            Some("{ unread[val] }"),
            vec![(TooBig, at(TOO_BIG, 0))],
        ),
        (
            "fn f() { k({ a: 1, b }); }",
            Some("{ k(rec{a: lit(1), b}); }"),
            vec![],
        ),
        (
            "fn f() { /** d */ val x = g(y); note(); }",
            Some("{ note(); unread[/** d */] }"),
            vec![(Order, at("/** d */", 0))],
        ),
        (
            "fn f() { @m.k val x = g(y); note(); }",
            Some("{ note(); unread[@] }"),
            vec![(Order, at("@", 0))],
        ),
        // アーム一つの頭（`MatchArm`、`ElseArm`）
        (
            "fn f() { match (x by K) { A | B => f(x); C => note(); } }",
            Some("{ match (x by K) { C => note(); unread[A] }; }"),
            vec![(Order, at("|", 0))],
        ),
        (
            "fn f() { match (x by K) { A => $; C => note(); } }",
            Some("{ match (x by K) { C => note(); unread[A] }; }"),
            vec![(Lexical, at(UNREADABLE, 0))],
        ),
        (
            "fn f() { match (x by K) { A => 9223372036854775808; C => note(); } }",
            Some("{ match (x by K) { C => note(); unread[A] }; }"),
            vec![(TooBig, at(TOO_BIG, 0))],
        ),
        (
            "fn f() { match (x by K) { A => note(); else => throw Gone(x); } }",
            Some("{ match (x by K) { A => note(); else => throw Gone(x); }; }"),
            vec![],
        ),
        // アーム一つの頭（`disjoint` の `Arm`）
        (
            "fn f() { disjoint { f(x); return x; } }",
            Some("{ disjoint { f(x); unread[return] }; }"),
            vec![(Order, at("return", 0))],
        ),
        (
            "fn f() { disjoint { f($); note(); } }",
            Some("{ disjoint { note(); unread[f] }; }"),
            vec![(Lexical, at(UNREADABLE, 0))],
        ),
        (
            "fn f() { disjoint { f(9223372036854775808); note(); } }",
            Some("{ disjoint { note(); unread[f] }; }"),
            vec![(TooBig, at(TOO_BIG, 0))],
        ),
        (
            "fn f() { disjoint { { note(); } note(); } }",
            Some("{ disjoint { { note(); }; note(); }; }"),
            vec![],
        ),
        // 並びの誤りの位置
        (
            "fn f() { try { note(); } }",
            Some("{ unread[try] }"),
            vec![(Order, at("}", 1))],
        ),
        (
            "fn f() { match (x by K) { A => note(); else => note(); $ => note(); } }",
            Some("{ match (x by K) { A => note(); else => note(); unread[$] }; }"),
            vec![(Lexical, at(UNREADABLE, 0))],
        ),
        (
            "fn f() { try { note(); } 9223372036854775808 note(); }",
            Some("{ unread[try, 9223372036854775808] }"),
            vec![(TooBig, at(TOO_BIG, 0))],
        ),
        // なくした書き方、by の後ろの名前、レコードリテラルで終わる文
        (
            "fn f() { const x = g(y); note(); }",
            Some("{ note(); unread[const] }"),
            vec![(Order, at("const", 0))],
        ),
        (
            "fn f() { match (x by single) { A => note(); } try { note(); } catch (e by list) { A => note(); } }",
            Some("{ match (x by single) { A => note(); }; try { note(); } catch (e by list) { A => note(); }; }"),
            vec![],
        ),
        (
            "fn f() { match (x by 1) { A => note(); } note(); }",
            Some("{ note(); unread[match] }"),
            vec![(Order, at("1", 0))],
        ),
        (
            "fn f() { val x = { a } note(); return { x } }",
            Some("{ val x = rec{a}; note(); return rec{x}; }"),
            vec![],
        ),
        (
            "fn f() { val x = { a; b }; note(); }",
            Some("{ note(); unread[val] }"),
            vec![(Order, at(";", 0))],
        ),
        // 誤りのある要素の中のブロックの種類
        (
            "fn f() { try { note(); } catch (e by K extra) { A => note(); else => note(); } }",
            Some("{ unread[try] }"),
            vec![(Order, at("extra", 0))],
        ),
        (
            "fn f() { val = match (x by K) { A => note(); B => note(); }; }",
            Some("{ unread[val] }"),
            vec![(Order, at("=", 0))],
        ),
        (
            "fn f() { match (x by K) { A | B => { note(); throw E; }; C => note(); } }",
            Some("{ match (x by K) { C => note(); unread[A] }; }"),
            vec![(Order, at("|", 0))],
        ),
        // 入れ子と、違反の順
        (
            "fn f() { val x = g(); match (x by K) { A => f(); B => { h(); }; } for (val i of xs) { k(i); } return x; }",
            Some("{ val x = g(); match (x by K) { A => f(); B => { h(); }; }; for (i of xs) { k(i); }; return x; }"),
            vec![],
        ),
        (
            "fn f() { val = g(); for (val i of xs) { val = h(); k(i); } }",
            Some("{ for (i of xs) { k(i); unread[val] }; unread[val] }"),
            vec![(Order, at("=", 0)), (Order, at("=", 1))],
        ),
        (
            "fn f() { for (val of xs) { val = h(); } note(); }",
            Some("{ note(); unread[for] }"),
            vec![(Order, at("of", 0)), (Order, at("=", 0))],
        ),
    ];
    let mut s = Suite::new();
    for (source, want, faults) in cases {
        s.case(source, move || {
            let got = Analyzer.wiring_body(&owner_of(source));
            assert_wiring(source, &got, want, &faults);
        });
    }
    s.case(
        "ブロックで囲まない match は、アームの本体に書けない",
        || {
            let source =
                "fn f() { match (x by K) { A => match (y by L) { B => note(); }; C => note(); } }";
            let got = Analyzer.wiring_body(&owner_of(source));
            let read = value(&got);
            let block = read.block.as_ref().expect("the body");
            assert_shown(
                source,
                &shown(|s| s.body(block)),
                "{ match (x by K) { C => note(); unread[A] }; }",
            );
            assert!(!read.violations.is_empty(), "{source}: no violation");
        },
    );
    s.finish();
}

/// 葉 `typeExpr` が、空白で区切って書いた `source` の頭から読んだ型の式が、`want`（`source` の字句から作る）で、後ろの位置の
/// 字句が、`rest` であることを確かめる。
fn assert_type(source: &str, want: impl Fn(&[Token]) -> TypeExpr, rest: &[&str]) {
    let at = cursor(source);
    let got = Analyzer.type_expr(&at);
    let got = value(&got);
    assert_eq!(unranged(&got.expr), want(&at.rest), "{source}");
    assert_eq!(texts(&got.next.rest), rest, "{source}");
    assert_eq!(got.next.end, at.end, "{source}");
}

/// 葉 `typeExpr`: 読んだ字句を、解決の前の木にする（`Requirement.ANALYZER_REQ7`、`main/docs/grammar.md`「型」）。
#[test]
fn type_exprs() {
    let mut s = Suite::new();
    for core in [
        "string", "boolean", "int", "float", "datetime", "date", "time", "duration", "unknown",
    ] {
        s.case(&format!("核の型: {core}"), || {
            assert_type(&format!("{core} ;"), |t| plain(named(&t[0])), &[";"]);
        });
    }
    s.case("宣言した型の名前", || {
        assert_type("Order ;", |t| plain(named(&t[0])), &[";"]);
    });
    s.case("修飾した名前は、字句一つ", || {
        assert_type("a.b.Order ;", |t| plain(named(&t[0])), &[";"]);
    });
    for value in ["\"error\"", "0", "-1", "1.5", "true", "false"] {
        s.case(&format!("リテラルの型: {value}"), || {
            assert_type(&format!("{value} ;"), |t| plain(literal(&t[0])), &[";"]);
        });
    }
    for shape in ["list", "nullable", "single"] {
        s.case(&format!("形の語: {shape}"), || {
            assert_type(
                &format!("{shape} < Order > ;"),
                |t| plain(shaped(&t[0], plain(named(&t[2])))),
                &[";"],
            );
        });
    }
    s.case("形の語の中の、リテラルの型", || {
        assert_type(
            "list < \"a\" > ;",
            |t| plain(shaped(&t[0], plain(literal(&t[2])))),
            &[";"],
        );
    });
    s.case(
        "入れ子の形の語と、中と外の、後ろの印",
        || {
            assert_type(
                "list < nullable < a.B > [ ] > ? ;",
                |t| {
                    let inner = expr(shaped(&t[2], plain(named(&t[4]))), &[&t[6]], &[]);
                    expr(shaped(&t[0], inner), &[&t[9]], &[])
                },
                &[";"],
            );
        },
    );
    s.case("後ろの印: []", || {
        assert_type(
            "string [ ] ;",
            |t| expr(named(&t[0]), &[&t[1]], &[]),
            &[";"],
        );
    });
    s.case("後ろの印: ?", || {
        assert_type("string ? ;", |t| expr(named(&t[0]), &[&t[1]], &[]), &[";"]);
    });
    s.case("後ろの印: []?", || {
        assert_type(
            "string [ ] ? ;",
            |t| expr(named(&t[0]), &[&t[1], &t[3]], &[]),
            &[";"],
        );
    });
    s.case("後ろの印: ?[]", || {
        assert_type(
            "string ? [ ] ;",
            |t| expr(named(&t[0]), &[&t[1], &t[2]], &[]),
            &[";"],
        );
    });
    s.case("後ろの印: [][]", || {
        assert_type(
            "string [ ] [ ] ;",
            |t| expr(named(&t[0]), &[&t[1], &t[3]], &[]),
            &[";"],
        );
    });
    s.case("後ろの印: ?? は、字句一つ", || {
        assert_type("string ?? ;", |t| expr(named(&t[0]), &[&t[1]], &[]), &[";"]);
    });
    s.case("絞り込み: ケース一つ", || {
        assert_type(
            "Order on Stage.Accepted ;",
            |t| expr(named(&t[0]), &[], &[&t[2]]),
            &[";"],
        );
    });
    s.case("絞り込み: 「|」で並べたケース", || {
        assert_type(
            "Order on Stage.Accepted | Stage.Shipped | Stage.Done {",
            |t| expr(named(&t[0]), &[], &[&t[2], &t[4], &t[6]]),
            &["{"],
        );
    });
    s.case("後ろの印と、絞り込み", || {
        assert_type(
            "Order [ ] ? on Stage.Accepted ;",
            |t| expr(named(&t[0]), &[&t[1], &t[3]], &[&t[5]]),
            &[";"],
        );
    });
    s.case("形の語の中の型の、絞り込み", || {
        assert_type(
            "list < Order on Stage.Accepted > ;",
            |t| plain(shaped(&t[0], expr(named(&t[2]), &[], &[&t[4]]))),
            &[";"],
        );
    });
    s.case(
        "型の式で終わる並びの、後ろの位置は、並びの終わり",
        || {
            assert_type("string", |t| plain(named(&t[0])), &[]);
        },
    );
    s.case(
        "on の後ろに、ケースがなければ、OutOfOrder",
        || {
            let at = cursor("Order on ;");
            let got = Analyzer.type_expr(&at);
            assert_eq!(thrown::<_, OutOfOrder>(&got).found, at.rest[2]);
        },
    );
    s.case(
        "「|」の後ろに、ケースがなければ、OutOfOrder",
        || {
            let at = cursor("Order on Stage.Accepted | ;");
            let got = Analyzer.type_expr(&at);
            assert_eq!(thrown::<_, OutOfOrder>(&got).found, at.rest[4]);
        },
    );
    s.finish();
}

/// 葉 `typeExpr`: `void` と `never` は、型の式でない。
#[test]
fn type_expr_rejects_void_and_never() {
    for source in ["never ;", "void ;"] {
        let at = cursor(source);
        let got = Analyzer.type_expr(&at);
        assert_eq!(thrown::<_, OutOfOrder>(&got).found, at.rest[0], "{source}");
    }
}

/// 葉 `decoratorHead`: `main/docs/grammar.md`「decorator の宣言」の三つの形の木（`Requirement.ANALYZER_REQ12`）と、葉の説明が
/// 挙げる、順序の違反。
#[test]
fn decorator_heads() {
    let mut s = Suite::new();
    // 修飾、先端、本体を持つか、期待する木。終端は、本体を持てば `}`、持たなければ `;`。
    let trees: [(&str, &str, bool, &str); 18] = [
        (
            "",
            "decorator d for case of M on K.A , case of a.M on K.A | K.B",
            false,
            "DecoratorFor: marks=[] d() for case of M on K.A, case of a.M on K.A|K.B",
        ),
        (
            "",
            "decorator fn d ( x : any case of M on K.A )",
            false,
            "DecoratorFn: marks=[] d(x: any case of M on K.A)",
        ),
        (
            "",
            "decorator fn d ( x : any case of M [ ] ? )",
            false,
            "DecoratorFn: marks=[] d(x: any case of M[] ?)",
        ),
        (
            "",
            "decorator fn limited ( ) : throws LimitExceeded prevents effects",
            false,
            "DecoratorFn: marks=[] limited(): throws LimitExceeded prevents",
        ),
        (
            "",
            "decorator fn note ( text : string )",
            false,
            "DecoratorFn: marks=[] note(text: string)",
        ),
        (
            "/** d */ @ repeatable export",
            "decorator fn audited ( next : fn , label : string ? , ... more : string | int ) : \
             outer throws Offline catches Gone halts Stop reads counter effects step {",
            true,
            "DecoratorFn: marks=[repeatable] /** d */ export audited(next: fn, label: string?, \
             ...more: string | int): outer+throws Offline catches Gone halts Stop reads counter \
             effects step",
        ),
        (
            "@ note ( \"x\" )",
            "decorator fn tagged ( )",
            false,
            "DecoratorFn: marks=[] @note(\"x\") tagged()",
        ),
        (
            "",
            "decorator fn limit ( counter : any state , step : any effect ) : reads counter effects step",
            false,
            "DecoratorFn: marks=[] limit(counter: any state, step: any effect): reads counter effects step",
        ),
        (
            "",
            "decorator fn opt ( x : any case of M ? , y : any state on orders.put ? , z : any case )",
            false,
            "DecoratorFn: marks=[] opt(x: any case of M ?, y: any state on-state orders.put ?, z: any case)",
        ),
        (
            "",
            "decorator fn inner ( x : any case of M ? [ ] , y : any case of M ? [ ] ? )",
            false,
            "DecoratorFn: marks=[] inner(x: any case of M?[], y: any case of M?[] ?)",
        ),
        (
            "",
            "decorator fn safe ( ) : catches A , B recovers catches C ignores",
            false,
            "DecoratorFn: marks=[] safe(): catches A, B recovers catches C ignores",
        ),
        (
            "",
            "decorator fn effects ( ... targets : any effect ) : effects targets",
            false,
            "DecoratorFn: marks=[] effects(...targets: any effect): effects targets",
        ),
        (
            "",
            "decorator tags ( first : string , ... more : string | int ) for op , effect",
            false,
            "DecoratorFor: marks=[] tags(first: string, ...more: string | int) for op, effect",
        ),
        (
            "@ repeatable @ hint",
            "decorator human for case of never",
            false,
            "DecoratorFor: marks=[repeatable, hint] human() for case of kw(never)",
        ),
        (
            "",
            "decorator known for case of any , case of Known , case , field",
            false,
            "DecoratorFor: marks=[] known() for case of kw(any), case of Known, case, field",
        ),
        (
            "",
            "decorator m for op , model",
            false,
            "DecoratorFor: marks=[] m() for op, model",
        ),
        (
            "",
            "decorator alias = plain ( 1 , name : \"x\" )",
            false,
            "DecoratorAlias: alias = @plain(1, name: \"x\")",
        ),
        (
            "/** d */ export",
            "decorator short = a.b ( )",
            false,
            "DecoratorAlias: /** d */ export short = @a.b",
        ),
    ];
    for (modifiers, head, has_body, want) in trees {
        s.case(want, move || {
            let (body, tail) = if has_body {
                (vec![call()], "}")
            } else {
                (vec![], ";")
            };
            let chunk = chunk_with_body(modifiers, head, body, tail);
            let got = Analyzer.decorator_head(&chunk, &decorator_named(&chunk), &None);
            let source = chunk_source(modifiers, head, tail);
            assert_shown(&source, &shown(|s| s.decorator_decl(value(&got))), want);
        });
    }
    s.case(
        "decorator fn の形の木は、渡した本体の木を、body に持つ",
        || {
            let (head, tail) = ("decorator fn audited ( next : fn ) {", "}");
            let chunk = chunk_with_body("", head, vec![], tail);
            let body = Block {
                statements: vec![],
                closing: None,
                unread: vec![],
                range: Range {
                    start: chunk.head.rest[8].range.start.clone(),
                    end: chunk.tail.rest[0].range.end.clone(),
                },
            };
            let got = Analyzer.decorator_head(&chunk, &decorator_named(&chunk), &Some(body));
            assert_shown(
                &chunk_source("", head, tail),
                &shown(|s| s.decorator_decl(value(&got))),
                "DecoratorFn: marks=[] audited(next: fn) { }",
            );
        },
    );
    s.case("for の形の木は、本体を持たない", || {
        let chunk = chunk("", "decorator mark for model", ";");
        let got = Analyzer.decorator_head(&chunk, &decorator_named(&chunk), &None);
        assert_shown(
            "decorator mark for model ;",
            &shown(|s| s.decorator_decl(value(&got))),
            "DecoratorFor: marks=[] mark() for model",
        );
    });
    let violations: [(&str, Chunk); 12] = [
        (
            "CaseKind の型の絞り込みの後ろの「?」",
            chunk("", "decorator fn d ( x : any case of M on K.A ? )", ";"),
        ),
        (
            "of のない any case の後ろの、on 状態.操作",
            chunk("", "decorator fn d ( x : any case on orders.put )", ";"),
        ),
        (
            "any case of never の後ろの、on 状態.操作",
            chunk(
                "",
                "decorator fn d ( x : any case of never on orders.put )",
                ";",
            ),
        ),
        (
            "付ける先の CaseKind の、省略可能な型: 「?」",
            chunk("", "decorator d for case of M ?", ";"),
        ),
        (
            "付ける先の CaseKind の、省略可能な型: nullable",
            chunk("", "decorator d for case of nullable < M >", ";"),
        ),
        (
            "any case of の、省略可能な型: 「??」",
            chunk("", "decorator fn d ( x : any case of M ?? )", ";"),
        ),
        (
            "any case of の、省略可能な型: nullable",
            chunk("", "decorator fn d ( x : any case of nullable < M > )", ";"),
        ),
        (
            "付ける先が op だけの、for の形",
            chunk("", "decorator m for op", ";"),
        ),
        (
            "付ける先が op だけの、引数を持つ for の形",
            chunk("", "decorator m ( x : int ) for op", ";"),
        ),
        ("fn も for も = もない形", chunk("", "decorator m", ";")),
        (
            "for の形の、付ける先の後ろの節",
            chunk("", "decorator m for model : throws E", ";"),
        ),
        (
            "for の形の、付ける先の後ろの本体",
            chunk_with_body("", "decorator m for model {", vec![call()], "}"),
        ),
    ];
    for (name, head) in violations {
        s.case(name, move || {
            thrown::<_, OutOfOrder>(&Analyzer.decorator_head(
                &head,
                &decorator_named(&head),
                &None,
            ));
        });
    }
    s.finish();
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
        "decorators: 適用の名前の、最後の要素は、予約語でよい",
        || {
            for (source, want) in [
                ("@ fn model", "@fn"),
                ("@ effects model", "@effects"),
                ("@ http.default model", "@http.default"),
            ] {
                let got = Analyzer.decorators(&cursor(source));
                assert_decorators(source, value(&got), want, &["model"]);
            }
        },
    );
    s.case(
        "decorators: 適用の名前の、最後でない要素が予約語なら、OutOfOrder",
        || {
            let at = cursor("@ a.op.x model");
            let got = Analyzer.decorators(&at);
            assert_eq!(thrown::<_, OutOfOrder>(&got).found, at.rest[1]);
        },
    );
    s.case(
        "decorators: デコレータの適用がなければ、位置は進まない",
        || {
            let at = cursor("export model");
            let got = Analyzer.decorators(&at);
            let got = value(&got);
            assert!(
                got.decorators.is_empty(),
                "decorators: {:?}",
                got.decorators
            );
            assert_eq!(got.next, at);
        },
    );
    s.finish();
}

/// 葉 `decorators`: 読んだ適用の木（`Requirement.ANALYZER_REQ9`、`main/docs/grammar.md`「デコレータの適用」）。
#[test]
fn decorator_trees() {
    let cases: [(&str, &str, &[&str]); 9] = [
        ("@ m model", "@m", &["model"]),
        ("@ m ( ) model", "@m", &["model"]),
        (
            "@ a.b ( 1 ) @ c @ d.e ( \"x\" ) export",
            "@a.b(1) @c @d.e(\"x\")",
            &["export"],
        ),
        (
            "@ m ( \"s\" , 0 , -1 , 1.5 , true , 5m , a.b.C ) fn",
            "@m(\"s\", 0, -1, 1.5, true, 5m, a.b.C)",
            &["fn"],
        ),
        (
            "@ m ( first : 1 , second : A ) fn",
            "@m(first: 1, second: A)",
            &["fn"],
        ),
        ("@ m ( A | B | \"c\" ) fn", "@m(A | B | \"c\")", &["fn"]),
        ("@ m ( [ 1 , 2 ] , [ ] ) fn", "@m([1, 2], [])", &["fn"]),
        (
            "@ m ( keys : [ A | B , [ \"x\" ] ] ) fn",
            "@m(keys: [A | B, [\"x\"]])",
            &["fn"],
        ),
        ("@ m ( 1 )", "@m(1)", &[]),
    ];
    let mut s = Suite::new();
    for (source, want, rest) in cases {
        s.case(source, || {
            let got = Analyzer.decorators(&cursor(source));
            assert_decorators(source, value(&got), want, rest);
        });
    }
    s.finish();
}

/// 葉 `opType`: 読んだ関数の型の木（`Requirement.ANALYZER_REQ11`、`main/docs/grammar.md`「op」）。
#[test]
fn op_types() {
    let cases: [(&str, &str, &[&str]); 9] = [
        ("User ;", ": User", &[";"]),
        ("outer throws E ;", ": outer throws E", &[";"]),
        ("void ;", ": kw(void)", &[";"]),
        ("never throws Gone ;", ": kw(never) throws Gone", &[";"]),
        ("list < User > [ ] {", ": list<User>[]", &["{"]),
        ("throws A , b.C ;", ": throws A, b.C", &[";"]),
        (
            "throws A prevents effects throws B keeps effects ;",
            ": throws A prevents throws B keeps",
            &[";"],
        ),
        (
            "effects users.post , add reads users , sessions {",
            ": effects users.post, add reads users, sessions",
            &["{"],
        ),
        (
            "User reads users throws Taken effects add reads sessions",
            ": User reads users throws Taken effects add reads sessions",
            &[],
        ),
    ];
    let mut s = Suite::new();
    for (source, want, rest) in cases {
        s.case(source, || {
            let got = Analyzer.op_type(&cursor(source));
            assert_op_type(source, value(&got), want, rest);
        });
    }
    s.finish();
}

/// 葉 `effectType`: 効果の関数の型の木（`Requirement.ANALYZER_REQ11`、`main/docs/grammar.md`「exception / effect / read」）。
#[test]
fn effect_types() {
    let trees: [(&str, &str); 10] = [
        ("effects users.post", ": effects users.post"),
        ("effects a.users.delete", ": effects a.users.delete"),
        ("User effects users.put", ": User effects users.put"),
        ("void effects users.put", ": kw(void) effects users.put"),
        (
            "never throws Gone effects users.put",
            ": kw(never) throws Gone effects users.put",
        ),
        (
            "throws Taken , a.Gone effects users.post",
            ": throws Taken, a.Gone effects users.post",
        ),
        (
            "effects orders.put as Stage.Accepted",
            ": effects orders.put as Stage.Accepted",
        ),
        (
            "effects orders.delete as else",
            ": effects orders.delete as else",
        ),
        (
            "effects Checkout as Shopping , Ordered -> any",
            ": effects Checkout as Shopping, Ordered -> any",
        ),
        (
            "effects a.b.Checkout as Ordered -> Paid",
            ": effects a.b.Checkout as Ordered -> Paid",
        ),
    ];
    let mut s = Suite::new();
    for (source, want) in trees {
        s.case(source, || {
            let got = Analyzer.effect_type(&cursor(source));
            assert_shown(source, &shown(|s| s.effect_type(value(&got))), want);
        });
    }
    s.case("effects Checkout as any -> Ordered , Shipped", || {
        let source = "effects Checkout as any -> Ordered , Shipped";
        let got = Analyzer.effect_type(&cursor(source));
        assert_shown(
            source,
            &shown(|s| s.effect_type(value(&got))),
            ": effects Checkout as any -> Ordered, Shipped",
        );
    });
    // 順序の違反と、来た字句の番号。番号がなければ、並びの終わり。
    let violations: [(&str, Option<usize>); 6] = [
        ("effects users.post extra", Some(2)),
        ("User users.post", Some(1)),
        ("effects", None),
        ("throws effects users.post", Some(1)),
        ("effects Checkout as Shopping", None),
        ("effects Checkout as Shopping -> ;", Some(5)),
    ];
    for (source, found) in violations {
        s.case(source, move || {
            let at = cursor(source);
            let got = Analyzer.effect_type(&at);
            let want = found.map_or(&at.end, |index| &at.rest[index]);
            assert_eq!(thrown::<_, OutOfOrder>(&got).found, *want);
        });
    }
    s.finish();
}

/// 葉 `classifySubject`: 分類の対象の木（`Requirement.ANALYZER_REQ12`、`main/docs/grammar.md`「classify」）。
#[test]
fn classify_subjects() {
    let trees: [(&str, &str); 6] = [
        ("of never {", "kw(never)"),
        ("of any exception {", "any-exception(any)"),
        ("of carts {", "carts"),
        ("of carts , a.orders {", "carts, a.orders"),
        ("of Order ? {", "Order?"),
        ("of list < Order > , \"x\" {", "list<Order>, lit(\"x\")"),
    ];
    let mut s = Suite::new();
    for (source, want) in trees {
        s.case(source, || {
            let got = Analyzer.classify_subject(&cursor(source));
            assert_shown(source, &shown(|s| s.classify_subject(value(&got))), want);
        });
    }
    let violations: [(&str, Option<usize>); 6] = [
        ("carts {", Some(0)),
        ("of {", Some(1)),
        ("of carts", None),
        ("of any {", Some(2)),
        ("of carts , {", Some(3)),
        ("of carts { extra", Some(3)),
    ];
    for (source, found) in violations {
        s.case(source, move || {
            let at = cursor(source);
            let got = Analyzer.classify_subject(&at);
            let want = found.map_or(&at.end, |index| &at.rest[index]);
            assert_eq!(thrown::<_, OutOfOrder>(&got).found, *want);
        });
    }
    s.finish();
}

/// 葉 `caseTypings`: ケースの名前の後ろの木（`Requirement.ANALYZER_REQ12`、`main/docs/grammar.md`「classify」）。
#[test]
fn case_typing_trees() {
    let trees: [(&str, &str); 9] = [
        ("", ""),
        (": find as M", "find as M"),
        (": User as else", "User as kw(else)"),
        (": User ? as none", "User? as kw(none)"),
        (": A as B , C as else", "A as B, C as kw(else)"),
        (": list < A > as B [ ]", "list<A> as B[]"),
        (": any exception as Gone", "any exception as Gone"),
        (
            ": any exception as Gone | a.Taken",
            "any exception as Gone | a.Taken",
        ),
        (": any exception as else", "any exception as kw(else)"),
    ];
    let mut s = Suite::new();
    for (source, want) in trees {
        s.case(&format!("「{source}」"), || {
            let got = Analyzer.case_typings(&cursor(source));
            assert_shown(source, &shown(|s| s.case_typings(value(&got))), want);
        });
    }
    let violations: [(&str, Option<usize>); 6] = [
        ("find as M", Some(0)),
        (":", None),
        (": find M", Some(2)),
        (": find as", None),
        (": any as M", Some(2)),
        (": find as M ,", None),
    ];
    for (source, found) in violations {
        s.case(source, move || {
            let at = cursor(source);
            let got = Analyzer.case_typings(&at);
            let want = found.map_or(&at.end, |index| &at.rest[index]);
            assert_eq!(thrown::<_, OutOfOrder>(&got).found, *want);
        });
    }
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
    fn void(&self) -> Token {
        word("void")
    }
    fn never(&self) -> Token {
        word("never")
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
        declaration("", "model M {", "}")
    }
    fn scalar(&self) -> Declaration {
        declaration("", "scalar Email extends string", ";")
    }
    fn union(&self) -> Declaration {
        declaration("", "union Result {", "}")
    }
    fn state(&self) -> Declaration {
        declaration("", "state users : list < User >", ";")
    }
    fn ambient(&self) -> Declaration {
        declaration("", "ambient label : string", ";")
    }
    fn op(&self) -> Declaration {
        declaration("", "fn ping ( )", ";")
    }
    fn read(&self) -> Declaration {
        declaration("", "read fn all ( ) : User [ ] reads users", ";")
    }
    fn effect(&self) -> Declaration {
        declaration(
            "",
            "effect fn add ( user : User ) : effects users.post",
            ";",
        )
    }
    fn exception(&self) -> Declaration {
        declaration("", "exception Gone", ";")
    }
    fn classify(&self) -> Declaration {
        declaration("", "classify Size of User {", "}")
    }
    fn decorator(&self) -> Declaration {
        declaration("", "decorator mark for model", ";")
    }
    fn bind(&self) -> Declaration {
        declaration("", "bind users to store . *", ";")
    }
    fn unknown(&self) -> Declaration {
        declaration("", "condition Fresh of M", ";")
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

impl FaultExamples for Examples {
    fn lexical(&self) -> Violation {
        Violation {
            expected: String::new(),
            found: word(UNREADABLE),
        }
    }
    fn range(&self) -> Violation {
        Violation {
            expected: String::new(),
            found: word(TOO_BIG),
        }
    }
    fn order(&self) -> Violation {
        Violation {
            expected: "名前".to_string(),
            found: word("else"),
        }
    }
}

#[test]
fn fault() {
    run_fault(&Analyzer, &Examples);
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
    let declaration = declaration("/** d */ @ m.k export", "model M {", "}");
    match classify_kind(&Analyzer, &declaration) {
        Ok(got) => assert_eq!(got, Kind::Model),
        Err(err) => panic!("want case Model, got error {err}"),
    }
}

/// 分類 `Boundary` の `Namespace`: 名前空間の始まりは、前の、デコレータの適用を含む。
#[test]
fn boundary_of_decorated_namespace() {
    match classify_boundary(&Analyzer, &cursor("@ m.k namespace a { }")) {
        Ok(got) => assert_eq!(got, Boundary::Namespace),
        Err(err) => panic!("want case Namespace, got error {err}"),
    }
}

/// 分類 `Boundary` の `Namespace`: 名前空間の始まりは、前の `export` を含む。
#[test]
fn boundary_of_exported_namespace() {
    match classify_boundary(&Analyzer, &cursor("export namespace c { }")) {
        Ok(got) => assert_eq!(got, Boundary::Namespace),
        Err(err) => panic!("want case Namespace, got error {err}"),
    }
}

/// 分類 `Boundary`: `export` の先が `namespace` でなければ、名前空間の始まりでない。
#[test]
fn boundary_of_exported_declaration() {
    match classify_boundary(&Analyzer, &cursor("/** d */ @ m.k export model M { }")) {
        Ok(got) => assert_ne!(got, Boundary::Namespace),
        Err(err) => panic!("want a case, got error {err}"),
    }
}

/// 分類 `Fault` の、口の例のほかの、来た字句: 読めない字句でも、範囲を超えるリテラルでもない字句は、順序の違反。
#[test]
fn fault_of_other_tokens() {
    let mut s = Suite::new();
    for text in [
        "x",
        "a.b",
        "}",
        ";",
        "\"s\"",
        "9223372036854775807",
        "1.5",
        "true",
        "/** d */",
        "",
    ] {
        s.case(&format!("「{text}」は、Order"), || {
            let violation = Violation {
                expected: "名前".to_string(),
                found: word(text),
            };
            match classify_fault(&Analyzer, &violation) {
                Ok(got) => assert_eq!(got, Fault::Order),
                Err(err) => panic!("want case Order, got error {err}"),
            }
        });
    }
    s.finish();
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

// ---- 木の範囲（`Requirement.ANALYZER_REQ8` の「範囲」） ----

/// 字句の並び `tokens` の、`first` 番目の字句の始まりから、`last` 番目の字句の終わりまで（0 から数える）。
fn between(tokens: &[Token], first: usize, last: usize) -> Range {
    Range {
        start: tokens[first].range.start.clone(),
        end: tokens[last].range.end.clone(),
    }
}

/// 範囲のケース: 名前、空白で区切って書いたソース、期待する `range` ごとの、最初の字句と最後の字句の番号（0 から）。
type RangeCase = (&'static str, &'static str, &'static [(usize, usize)]);

/// 型の式 `expr` と、その中の型の式の `range` を、外から内の順に並べる。
fn type_ranges(expr: &TypeExpr) -> Vec<Range> {
    let mut ranges = vec![expr.range.clone()];
    if let TypePrefix::Shaped(shaped) = &expr.prefix {
        ranges.extend(type_ranges(&shaped.inner));
    }
    ranges
}

/// 葉 `typeExpr`: `TypeExpr.range` は、頭の最初の字句から、後ろに付く `[]`、`?`、絞り込みの、最後の字句まで。
#[test]
fn type_expr_ranges() {
    // 空白で区切って書いたソースと、型の式（外から内の順）ごとの、最初の字句と最後の字句の番号。
    let cases: [RangeCase; 12] = [
        ("名前だけ", "Order ;", &[(0, 0)]),
        ("修飾した名前", "a.b.Order ;", &[(0, 0)]),
        ("リテラル", "\"open\" ;", &[(0, 0)]),
        ("? で終わる", "Order ? ;", &[(0, 1)]),
        ("?? で終わる", "Order ?? ;", &[(0, 1)]),
        ("[] で終わる: 最後の字句は ]", "Order [ ] ;", &[(0, 2)]),
        ("[] と ? が続く", "Order [ ] ? [ ] ;", &[(0, 5)]),
        (
            "形の語で終わる: 最後の字句は >",
            "list < Order > ;",
            &[(0, 3), (2, 2)],
        ),
        (
            "形の語の後ろに接尾辞",
            "list < a.B > [ ] ? =",
            &[(0, 6), (2, 2)],
        ),
        (
            "絞り込みで終わる: 最後の字句は、最後のケース",
            "Order on Stage.Accepted | Stage.Shipped ;",
            &[(0, 4)],
        ),
        (
            "接尾辞の後ろに絞り込み",
            "Order [ ] ? on Stage.Open ;",
            &[(0, 5)],
        ),
        (
            "形の語の中の絞り込み",
            "list < nullable < Order on Stage.Open > ? > [ ] ;",
            &[(0, 11), (2, 8), (4, 6)],
        ),
    ];
    let mut s = Suite::new();
    for (name, source, want) in cases {
        s.case(name, || {
            let at = cursor(source);
            let got = Analyzer.type_expr(&at);
            let want: Vec<Range> = want
                .iter()
                .map(|(first, last)| between(&at.rest, *first, *last))
                .collect();
            assert_eq!(type_ranges(&value(&got).expr), want, "{source}");
        });
    }
    s.finish();
}

/// 葉 `decorators`: `Decorator.range` は、`@` から、名前か、`)` まで。
#[test]
fn decorator_ranges() {
    let cases: [RangeCase; 5] = [
        ("引数がない: 名前まで", "@ m model", &[(0, 1)]),
        ("修飾した名前", "@ a.b model", &[(0, 1)]),
        ("空の丸括弧: ) まで", "@ m ( ) model", &[(0, 3)]),
        (
            "引数の中に、角括弧と丸括弧の対",
            "@ m ( keys : [ A | B , [ \"x\" ] ] ) fn",
            &[(0, 14)],
        ),
        (
            "続く適用は、一つずつ",
            "@ a.b ( 1 , name : \"x\" ) @ c export model",
            &[(0, 8), (9, 10)],
        ),
    ];
    let mut s = Suite::new();
    for (name, source, want) in cases {
        s.case(name, || {
            let at = cursor(source);
            let got = Analyzer.decorators(&at);
            let got: Vec<Range> = value(&got)
                .decorators
                .iter()
                .map(|decorator| decorator.range.clone())
                .collect();
            let want: Vec<Range> = want
                .iter()
                .map(|(first, last)| between(&at.rest, *first, *last))
                .collect();
            assert_eq!(got, want, "{source}");
        });
    }
    s.finish();
}

/// 葉 `caseTypings`: `ValueTyping.range` と `ExceptionTyping.range` は、型付けの最初の字句から、`as` の後ろの、最後の
/// 字句まで。区切りの `:` と `,` は、入らない。
#[test]
fn case_typing_ranges() {
    let cases: [RangeCase; 7] = [
        ("値の型付け", ": find as M", &[(1, 3)]),
        ("as の後ろが else", ": User as else", &[(1, 3)]),
        ("as の前が ? で終わる", ": User ? as none", &[(1, 4)]),
        (
            "二つの型付けは、一つずつ",
            ": A as B , C as else",
            &[(1, 3), (5, 7)],
        ),
        (
            "形の語で始まり、[] で終わる",
            ": list < A > as B [ ]",
            &[(1, 8)],
        ),
        (
            "例外の型付け: any から、最後の例外まで",
            ": any exception as Gone | a.Taken",
            &[(1, 6)],
        ),
        (
            "例外の型付け: any から、else まで",
            ": any exception as else",
            &[(1, 4)],
        ),
    ];
    let mut s = Suite::new();
    for (name, source, want) in cases {
        s.case(name, || {
            let at = cursor(source);
            let got = Analyzer.case_typings(&at);
            let got: Vec<Range> = value(&got)
                .iter()
                .map(|typing| match typing {
                    CaseTyping::Value(value) => value.range.clone(),
                    CaseTyping::Exception(exception) => exception.range.clone(),
                })
                .collect();
            let want: Vec<Range> = want
                .iter()
                .map(|(first, last)| between(&at.rest, *first, *last))
                .collect();
            assert_eq!(got, want, "{source}");
        });
    }
    s.finish();
}

/// 葉 `decoratorHead`: デコレータの宣言の `range` は、範囲の `Chunk.range`。`AliasDecorator.target` の `range` は、
/// 名前から、`)` まで。
#[test]
fn decorator_head_ranges() {
    let mut s = Suite::new();
    // 修飾、先端、本体を持つか。終端は、本体を持てば `}`、持たなければ `;`。
    let cases: [(&str, &str, &str, bool); 6] = [
        (
            "decorator fn",
            "",
            "decorator fn limited ( ) : throws Gone prevents effects",
            false,
        ),
        (
            "decorator fn: 修飾と本体",
            "/** d */ @ repeatable export",
            "decorator fn audited ( next : fn ) {",
            true,
        ),
        ("decorator for", "", "decorator mark for model", false),
        (
            "decorator for: 核の印と export",
            "@ repeatable export",
            "decorator mark ( name : string ) for model , state",
            false,
        ),
        (
            "名前付きのデコレータ",
            "",
            "decorator alias = plain ( 1 )",
            false,
        ),
        (
            "名前付きのデコレータ: 修飾",
            "/** d */ export",
            "decorator short = a.b ( )",
            false,
        ),
    ];
    for (name, modifiers, head, has_body) in cases {
        s.case(name, || {
            let chunk = if has_body {
                chunk_with_body(modifiers, head, vec![call()], "}")
            } else {
                chunk(modifiers, head, ";")
            };
            let got = Analyzer.decorator_head(&chunk, &decorator_named(&chunk), &None);
            let range = match value(&got) {
                DecoratorDecl::Fn(decl) => &decl.range,
                DecoratorDecl::For(decl) => &decl.range,
                DecoratorDecl::Alias(decl) => &decl.range,
            };
            assert_eq!(range, &chunk.range, "{modifiers} {head}");
        });
    }
    // 先端と、適用する先（`AliasDecorator.target`）の、最初の字句と最後の字句の、先端の中の番号。
    let targets: [(&str, usize, usize); 3] = [
        ("decorator alias = plain ( )", 3, 5),
        ("decorator alias = a.b ( 1 , name : \"x\" )", 3, 10),
        ("decorator alias = plain ( [ 1 , 2 ] )", 3, 10),
    ];
    for (head, first, last) in targets {
        s.case(&format!("適用する先: {head}"), || {
            let chunk = chunk("/** d */ export", head, ";");
            let got = Analyzer.decorator_head(&chunk, &decorator_named(&chunk), &None);
            let DecoratorDecl::Alias(decl) = value(&got) else {
                panic!("{head}: want an alias, got {:?}", value(&got));
            };
            assert_eq!(decl.target.range, between(&chunk.head.rest, first, last));
        });
    }
    s.finish();
}

/// `source` の、範囲 `range` の文字。
fn slice<'a>(source: &'a str, range: &Range) -> &'a str {
    let offset = |at: &Position| {
        let line = usize::try_from(at.line).expect("line");
        let before: usize = source
            .split('\n')
            .take(line.saturating_sub(1))
            .map(|l| l.len() + 1)
            .sum();
        let col = usize::try_from(at.col).expect("col").saturating_sub(1);
        let rest = source.get(before..).unwrap_or("");
        before + rest.char_indices().nth(col).map_or(rest.len(), |(i, _)| i)
    };
    source
        .get(offset(&range.start)..offset(&range.end))
        .unwrap_or("<outside the source>")
}

/// 葉 `chunks`: `Chunk.range` は、修飾の最初の字句の始まりから、終端の最後の字句の終わりまで。
#[test]
fn chunk_ranges() {
    // ソース（宣言一つ）と、宣言の範囲の文字、本体の範囲の文字（書いた順）。
    let cases: [(&str, &str, &str, &[&str]); 11] = [
        ("修飾も本体もない", "fn f();\n", "fn f();", &[]),
        (
            "前後の空白と改行は、入らない",
            "\n\n  state s: int;  \n",
            "state s: int;",
            &[],
        ),
        (
            "説明のコメントから",
            "/** d */\nmodel A { x: int; }\n",
            "/** d */\nmodel A { x: int; }",
            &["x: int;"],
        ),
        (
            "デコレータの適用の @ から",
            "@m(1)\nexport model A { x: int; }\n",
            "@m(1)\nexport model A { x: int; }",
            &["x: int;"],
        ),
        (
            "export から",
            "export scalar Email extends string;\n",
            "export scalar Email extends string;",
            &[],
        ),
        (
            "本体の要素は、要素の修飾から、; まで",
            "model A {\n  /** f */\n  @k id: string;\n  override hash: never;\n  [key: string]: int;\n}\n",
            "model A {\n  /** f */\n  @k id: string;\n  override hash: never;\n  [key: string]: int;\n}",
            &["/** f */\n  @k id: string;", "override hash: never;", "[key: string]: int;"],
        ),
        (
            "配線の本体の文は、; まで",
            "fn f() {\n  val x = g();\n  return x;\n}\n",
            "fn f() {\n  val x = g();\n  return x;\n}",
            &["val x = g();", "return x;"],
        ),
        (
            "終端の字句がない範囲は、最後の字句まで",
            "state s: T",
            "state s: T",
            &[],
        ),
        (
            "行の終わりのコメント（//）は、入らない",
            "// 前\n/** d */\n@m export model M { a: T; // 中\n} // c\n",
            "/** d */\n@m export model M { a: T; // 中\n}",
            &["a: T;"],
        ),
        (
            "誤りのある要素の字句も、入る",
            "model A { first second: int; third: ; }\n",
            "model A { first second: int; third: ; }",
            &["first second: int;", "third: ;"],
        ),
        (
            "字句一つだけの範囲は、その字句の始まりから、終わりまで",
            "\n  model  \n",
            "model",
            &[],
        ),
    ];
    let mut s = Suite::new();
    for (name, source, want, body) in cases {
        s.case(name, || {
            let chunk = owner_of(source);
            assert_eq!(slice(source, &chunk.range), want, "{source}");
            let got: Vec<&str> = chunk.body.iter().map(|c| slice(source, &c.range)).collect();
            assert_eq!(got, body, "{source}");
        });
    }
    s.finish();
}

/// 葉 `decoratorHead`: 木の `name` は、渡した、名前を読んだ結果の字句（`named.token`）。
#[test]
fn decorator_head_takes_the_name_read() {
    let cases: [(&str, &str); 3] = [
        ("decorator fn", "decorator fn audited ( next : fn )"),
        ("decorator for", "decorator mark for model"),
        ("名前付きのデコレータ", "decorator alias = plain ( )"),
    ];
    let mut s = Suite::new();
    for (name, head) in cases {
        s.case(name, || {
            let chunk = chunk("", head, ";");
            let mut named = decorator_named(&chunk);
            named.token.text = "given".to_string();
            let got = Analyzer.decorator_head(&chunk, &named, &None);
            let got = match value(&got) {
                DecoratorDecl::Fn(decl) => &decl.name,
                DecoratorDecl::For(decl) => &decl.name,
                DecoratorDecl::Alias(decl) => &decl.name,
            };
            assert_eq!(got, &named.token, "{head}");
        });
    }
    s.finish();
}
