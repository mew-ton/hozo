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
    classify_boundary, classify_fault, classify_group, classify_kind, classify_model_member,
    classify_rivalry, classify_role, classify_word, Block, Boundary, CaseTyping, Chunk,
    ClassifySubject, Cursor, Declaration, DecoratorDecl, DecoratorsRead, EffectType, Enclosed,
    Entry, Fault, FileRead, FnTypeRead, Group, Heading, Kind, Leaves, Lookup, ModelMember,
    OutOfOrder, OutOfRange, Placed, Rival, Rivalry, Role, Scope, Scoping, ShapedType, Space, Step,
    Token, Tree, TypeExpr, TypePrefix, TypeRead, Unreadable, Violation, WiringRead, Word,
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
        let heading = |name: &str, outer: &str, label: &Token| Heading {
            name: name.to_string(),
            outer: outer.to_string(),
            label: label.range.clone(),
        };
        let headings = vec![
            heading("a", "", &tokens[6]),
            heading("a.b", "a", &tokens[14]),
        ];
        ScopesCase {
            tokens: input,
            then: then(move |got: &Got<Scoping>| {
                let got = value(got);
                assert_eq!(got.scopes, want);
                assert_eq!(got.headings, headings);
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

/// 宣言の種類ごとの、宣言の表の行: 先端、終端、名前。名前空間は `a`。分類 `Group` の、組ごと。
const TYPED: [(&str, &str, &str); 6] = [
    ("model Order {", "}", "Order"),
    ("scalar Email extends string", ";", "Email"),
    ("ambient scalar Tree", ";", "Tree"),
    ("union Result {", "}", "Result"),
    ("exception Gone", ";", "Gone"),
    ("classify Size of User {", "}", "Size"),
];
const APPLIED: [(&str, &str, &str); 6] = [
    ("state users : list < User >", ";", "users"),
    ("ambient label : string", ";", "label"),
    ("fn ping ( )", ";", "ping"),
    ("read fn all ( ) : User [ ] reads users", ";", "all"),
    (
        "effect fn add ( user : User ) : effects users.post",
        ";",
        "add",
    ),
    ("decorator mark for model", ";", "mark"),
];

/// 名前 `name` のデコレータの宣言の行。
fn decorator_entry(file: &str, namespace: &str, name: &str) -> Entry {
    entry(
        file,
        namespace,
        &format!("decorator {name} for state"),
        ";",
        name,
    )
}

impl FoldedCases for Cases {
    fn ok(&self) -> FoldedCase {
        FoldedCase {
            name: word("Order_Item"),
            then: then(|got: &Got<String>| assert_eq!(value(got), "orderitem")),
        }
    }
}

impl SimilarCases for Cases {
    fn ok(&self) -> SimilarCase {
        let table = vec![
            model_entry("a.hozo", "a", "OrderItem"),
            op_entry("a.hozo", "a", "orderItem"),
            model_entry("a.hozo", "a", "Order_Item"),
            decorator_entry("b.hozo", "", "g_mark"),
        ];
        let known = vec![decorator_entry("hozo:plugin/v/v.hozo", "", "gMark")];
        let want = vec![table[2].clone(), table[3].clone()];
        SimilarCase {
            table,
            known,
            then: then(move |got: &Got<Vec<Entry>>| {
                assert_eq!(*value(got), want);
            }),
        }
    }
}

impl SimilarMessageCases for Cases {
    fn ok(&self) -> SimilarMessageCase {
        SimilarMessageCase {
            name: word("order_item"),
            then: not_empty(),
        }
    }
}

/// 名前空間のブロック: ファイル `file` の、名前 `name` のブロック。外側のブロックの名前は `outer`。書いた名前の位置は、
/// 行 `line` の、列 1 から、一文字。
fn space(file: &str, name: &str, outer: &str, line: i64) -> Space {
    Space {
        file: file.to_string(),
        heading: Heading {
            name: name.to_string(),
            outer: outer.to_string(),
            label: Range {
                start: Position { line, col: 1 },
                end: Position { line, col: 2 },
            },
        },
    }
}

/// 語彙のファイルのブロック。
fn supplied(name: &str, outer: &str) -> Space {
    space("hozo:plugin/v/v.hozo", name, outer, 1)
}

impl ClaimedCases for Cases {
    fn ok(&self) -> ClaimedCase {
        let spaces = vec![
            space("a.hozo", "app", "", 1),
            space("a.hozo", "acme.auth", "", 2),
            space("a.hozo", "acme", "", 3),
            space("b.hozo", "acme.auth.x", "acme.auth", 4),
            space("b.hozo", "acme.authx", "", 5),
        ];
        let want = vec![spaces[1].clone(), spaces[3].clone()];
        ClaimedCase {
            spaces,
            vocabulary: vec![supplied("http", ""), supplied("acme.auth", "")],
            then: then(move |got: &Got<Vec<Space>>| assert_eq!(*value(got), want)),
        }
    }
}

impl OutermostCases for Cases {
    fn ok(&self) -> OutermostCase {
        let spaces = vec![
            space("a.hozo", "http", "", 1),
            space("a.hozo", "http.sub", "http", 2),
            space("a.hozo", "http.sub.deep", "http.sub", 3),
            space("b.hozo", "acme.auth", "acme", 4),
        ];
        let want = vec![spaces[0].clone(), spaces[3].clone()];
        OutermostCase {
            spaces,
            then: then(move |got: &Got<Vec<Space>>| assert_eq!(*value(got), want)),
        }
    }
}

impl ClaimedMessageCases for Cases {
    fn ok(&self) -> ClaimedMessageCase {
        ClaimedMessageCase {
            space: space("a.hozo", "http", "", 1),
            then: not_empty(),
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

/// 名前 `name` の字句。位置は、一行めの、列 `col` から。
fn word_at(name: &str, col: i64) -> Token {
    Token {
        text: name.to_string(),
        range: Range {
            start: Position { line: 1, col },
            end: Position {
                line: 1,
                col: col + i64::try_from(name.chars().count()).unwrap(),
            },
        },
    }
}

/// 宣言の中の名前 `name` と、相手 `peers`、`guarded`。字句の位置は、一行めに、書いた順に、一文字ずつ空けて並べる。
fn rival(name: &str, peers: &[&str], guarded: &[&str]) -> Rival {
    let mut col = 1;
    let mut place = |text: &&str| {
        let token = word_at(text, col);
        col = token.range.end.col + 1;
        token
    };
    let guarded = guarded.iter().map(&mut place).collect();
    let peers = peers.iter().map(&mut place).collect();
    Rival {
        name: place(&name),
        peers,
        guarded,
    }
}

impl RivalsCases for Cases {
    fn ok(&self) -> RivalsCase {
        let source = "model M { id: string; label: string; }";
        let want = vec![
            Rival {
                name: nth_token(source, "id", 0),
                peers: vec![],
                guarded: vec![],
            },
            Rival {
                name: nth_token(source, "label", 0),
                peers: vec![nth_token(source, "id", 0)],
                guarded: vec![],
            },
        ];
        RivalsCase {
            tree: trees_of(source).remove(0),
            then: then(move |got: &Got<Vec<Rival>>| assert_eq!(*value(got), want)),
        }
    }
}

impl RivalMessageCases for Cases {
    fn ok(&self) -> RivalMessageCase {
        RivalMessageCase {
            rival: rival("user_id", &["userId"], &[]),
            then: not_empty(),
        }
    }
}

impl UsesCases for Cases {
    fn ok(&self) -> UsesCase {
        let source = "model M extends Base { a: Order; b: string; }";
        let want = vec![nth_token(source, "Base", 0), nth_token(source, "Order", 0)];
        UsesCase {
            tree: trees_of(source).remove(0),
            then: then(move |got: &Got<Vec<Token>>| assert_eq!(*value(got), want)),
        }
    }
}

/// ファイルを読んだ結果: 宣言の表の行 `entries` と、名前空間のブロック `spaces`。木と診断は、ない。
fn read_of(entries: Vec<Entry>, spaces: Vec<Space>) -> FileRead {
    FileRead {
        diagnostics: vec![],
        trees: vec![],
        entries,
        spaces,
    }
}

/// 名前 `name` を型に書いた model の木。宣言は、ファイル `a.hozo` の、名前空間 `namespace` にある。返すのは、その名前の字句と、
/// 木。
fn written(name: &str, namespace: &str) -> (Token, Placed) {
    let source = format!("model Writer {{ x: {name}; }}");
    let token = nth_token(&source, name, 0);
    let placed = Placed {
        file: "a.hozo".to_string(),
        namespace: namespace.to_string(),
        tree: trees_of(&source).remove(0),
    };
    (token, placed)
}

impl LookupCases for Cases {
    fn ok(&self) -> LookupCase {
        let (name, placed) = written("Order", "a");
        let target = model_entry("a.hozo", "a", "Order");
        let want = Lookup::Found(target.clone());
        LookupCase {
            name,
            placed,
            spec: read_of(vec![target], vec![space("a.hozo", "a", "", 1)]),
            vocabulary: read_of(vec![], vec![]),
            then: then(move |got: &Got<Lookup>| assert_eq!(*value(got), want)),
        }
    }
}

impl MissingMessageCases for Cases {
    fn ok(&self) -> MissingMessageCase {
        MissingMessageCase {
            name: word("shop.Order"),
            then: not_empty(),
        }
    }
}

impl AmbiguousMessageCases for Cases {
    fn ok(&self) -> AmbiguousMessageCase {
        AmbiguousMessageCase {
            name: word("a.x.Y"),
            then: not_empty(),
        }
    }
}

impl LeafCases for Cases {
    fn uses(&self) -> &dyn UsesCases {
        self
    }
    fn lookup(&self) -> &dyn LookupCases {
        self
    }
    fn missing_message(&self) -> &dyn MissingMessageCases {
        self
    }
    fn ambiguous_message(&self) -> &dyn AmbiguousMessageCases {
        self
    }
    fn rivals(&self) -> &dyn RivalsCases {
        self
    }
    fn rival_message(&self) -> &dyn RivalMessageCases {
        self
    }
    fn folded(&self) -> &dyn FoldedCases {
        self
    }
    fn similar(&self) -> &dyn SimilarCases {
        self
    }
    fn similar_message(&self) -> &dyn SimilarMessageCases {
        self
    }
    fn claimed(&self) -> &dyn ClaimedCases {
        self
    }
    fn outermost(&self) -> &dyn OutermostCases {
        self
    }
    fn claimed_message(&self) -> &dyn ClaimedMessageCases {
        self
    }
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

/// `source` の宣言の木（op `trees`）。
fn trees_of(source: &str) -> Vec<Tree> {
    let file = SourceFile {
        path: "a.hozo".to_string(),
        content: source.to_string(),
    };
    match hozo_analyzer::ops().trees(&file) {
        Ok(trees) => trees,
        Err(err) => panic!("{source}: want the trees, got {err}"),
    }
}

/// 字句を、`文字#番号` で書いたもの: `source` を、葉 `tokens` で分けた字句のうち、その文字の、番号（0 から）のもの。
fn numbered(source: &str, written: &str) -> Token {
    let (text, nth) = written
        .split_once('#')
        .unwrap_or_else(|| panic!("{written:?} has no #"));
    nth_token(source, text, nth.parse().unwrap())
}

/// 葉 `rivals` が、`source` の木ごとに返すものを、木の順に、つないだものが、`want`（名前、`peers`、`guarded`。字句は
/// `文字#番号`）であることを確かめる。
fn assert_rivals(source: &str, want: &[(&str, &[&str], &[&str])]) {
    let want: Vec<Rival> = want
        .iter()
        .map(|(name, peers, guarded)| Rival {
            name: numbered(source, name),
            peers: peers.iter().map(|peer| numbered(source, peer)).collect(),
            guarded: guarded.iter().map(|one| numbered(source, one)).collect(),
        })
        .collect();
    let trees = trees_of(source);
    assert!(!trees.is_empty(), "{source}: no trees");
    let mut got = Vec::new();
    for tree in &trees {
        got.extend(value(&Analyzer.rivals(tree)).clone());
    }
    assert_eq!(got, want, "source: {source:?}");
}

/// 葉 `rivals`: 宣言の木から、宣言の中で宣言する名前と、比べる相手を、書いた順に取り出す（`Requirement.ANALYZER_REQ20`）。
#[test]
fn rivals_of_trees() {
    let mut s = Suite::new();
    s.case(
        "model: フィールドごとに、前のフィールドが peers",
        || {
            assert_rivals(
                "model M { id: string; label: string; Id: int; }",
                &[
                    ("id#0", &[], &[]),
                    ("label#0", &["id#0"], &[]),
                    ("Id#0", &["id#0", "label#0"], &[]),
                ],
            );
        },
    );
    s.case(
        "model: 同じ名前のフィールドも、返し、相手にする",
        || {
            assert_rivals(
                "model M { id: string; id: int; }",
                &[("id#0", &[], &[]), ("id#1", &["id#0"], &[])],
            );
        },
    );
    s.case("model: フィールドのない本体は、空", || {
        assert_rivals("model M { }", &[]);
    });
    s.case("model: override の名前は、返さず、相手にもしない", || {
        assert_rivals(
            "model B extends A { first: int; override second; override third: never; fourth: int; }",
            &[("first#0", &[], &[]), ("fourth#0", &["first#0"], &[])],
        );
    });
    s.case(
        "model: インデックスのキーの名前は、返さない",
        || {
            assert_rivals("model A { [key: string]: int; }", &[]);
        },
    );
    s.case(
        "union: 型のあるアームごとに、前のアームが guarded",
        || {
            assert_rivals(
                "union U { A: int; B: string; a: Other; }",
                &[
                    ("A#0", &[], &[]),
                    ("B#0", &[], &["A#0"]),
                    ("a#0", &[], &["A#0", "B#0"]),
                ],
            );
        },
    );
    s.case(
        "union: 名前だけのメンバーは、返さず、相手にもしない",
        || {
            assert_rivals(
                "union U { Ready; A: int; shop.Offline; B: int; }",
                &[("A#0", &[], &[]), ("B#0", &[], &["A#0"])],
            );
        },
    );
    s.case(
        "union: 名前だけのメンバーだけなら、空",
        || {
            assert_rivals("union U { Ready; Ready; }", &[]);
        },
    );
    s.case(
        "union: その場で書いた model のフィールドは、その本体の、前のフィールドが peers。アームと、ほかの本体のフィールドは、相手にしない",
        || {
            assert_rivals(
                "union U { A: { x: int; y: int; }; B: { x: int; a: int; }; }",
                &[
                    ("A#0", &[], &[]),
                    ("x#0", &[], &[]),
                    ("y#0", &["x#0"], &[]),
                    ("B#0", &[], &["A#0"]),
                    ("x#1", &[], &[]),
                    ("a#0", &["x#1"], &[]),
                ],
            );
        },
    );
    s.case(
        "classify: ケースごとに、前のケースが guarded",
        || {
            assert_rivals(
                "classify Size of Order { Small; Large; small; }",
                &[
                    ("Small#0", &[], &[]),
                    ("Large#0", &[], &["Small#0"]),
                    ("small#0", &[], &["Small#0", "Large#0"]),
                ],
            );
        },
    );
    s.case("op: 引数ごとに、前の引数が peers", || {
        assert_rivals(
            "fn f(a: int, b: int, c: int): void;",
            &[
                ("a#0", &[], &[]),
                ("b#0", &["a#0"], &[]),
                ("c#0", &["a#0", "b#0"], &[]),
            ],
        );
    });
    s.case("op: 引数がなければ、空", || {
        assert_rivals("fn f();", &[]);
    });
    s.case("op: 配線の本体の中の名前は、返さず、相手にもしない", || {
        assert_rivals(
            "fn f(a: int, xs: X) { val b = g(); for (val x of xs) { h(); } try { g(); } catch (e) { h(); } }",
            &[("a#0", &[], &[]), ("xs#0", &["a#0"], &[])],
        );
    });
    s.case("read: 引数ごとに、前の引数が peers", || {
        assert_rivals(
            "read fn all(a: int, b: int): Order[] reads orders;",
            &[("a#0", &[], &[]), ("b#0", &["a#0"], &[])],
        );
    });
    s.case("効果: 引数ごとに、前の引数が peers", || {
        assert_rivals(
            "effect fn add(a: Order, b: Order): effects orders.post;",
            &[("a#0", &[], &[]), ("b#0", &["a#0"], &[])],
        );
    });
    s.case("例外: 引数ごとに、前の引数が peers", || {
        assert_rivals(
            "exception Broken(reason: string, code: int);",
            &[("reason#0", &[], &[]), ("code#0", &["reason#0"], &[])],
        );
    });
    s.case("例外: 引数がなければ、空", || {
        assert_rivals("exception Gone;", &[]);
    });
    s.case(
        "対象に付けるデコレータ: 引数と、残りの引数。guarded は、ない",
        || {
            assert_rivals(
                "decorator tags(first: string, second: int, ...more: string | int) for state;",
                &[
                    ("first#0", &[], &[]),
                    ("second#0", &["first#0"], &[]),
                    ("more#0", &["first#0", "second#0"], &[]),
                ],
            );
        },
    );
    s.case(
        "対象に付けるデコレータ: 残りの引数だけ",
        || {
            assert_rivals(
                "decorator tags(...more: string) for state;",
                &[("more#0", &[], &[])],
            );
        },
    );
    s.case(
        "decorator fn: 包んだ関数の引数は、返さず、どの引数にも guarded",
        || {
            assert_rivals(
                "decorator fn twice(next: fn, count: int, ...more: int) { next(); }",
                &[
                    ("count#0", &[], &["next#0"]),
                    ("more#0", &["count#0"], &["next#0"]),
                ],
            );
        },
    );
    s.case(
        "decorator fn: 包んだ関数の引数がなければ、guarded は、ない",
        || {
            assert_rivals(
                "decorator fn limited(a: int, b: int);",
                &[("a#0", &[], &[]), ("b#0", &["a#0"], &[])],
            );
        },
    );
    s.case(
        "decorator fn: 包んだ関数の引数だけなら、空",
        || {
            assert_rivals("decorator fn audited(next: fn) { next(); }", &[]);
        },
    );
    s.case("中に名前を宣言しない宣言は、空", || {
        for source in [
            "scalar Email extends string;",
            "state s: list<string>;",
            "ambient label: string;",
            "decorator alias = plain(1, name: \"x\");",
            "bind orders to store.*;",
        ] {
            assert_rivals(source, &[]);
        }
    });
    s.case("別の宣言の名前は、相手にしない", || {
        assert_rivals(
            "model A { id: int; } model B { id: int; } fn f(id: int); fn g(id: int);",
            &[
                ("id#0", &[], &[]),
                ("id#1", &[], &[]),
                ("id#2", &[], &[]),
                ("id#3", &[], &[]),
            ],
        );
    });
    s.finish();
}

struct Rivalries;

impl RivalryExamples for Rivalries {
    fn clashing(&self) -> Rival {
        rival("user_id", &["userId"], &[])
    }
    fn clear(&self) -> Rival {
        rival("user_id", &["user", "id"], &["next"])
    }
}

#[test]
fn rivalry() {
    run_rivalry(&Analyzer, &Rivalries);
}

/// `rival` の、分類 `Rivalry` のケース。
fn rivalry_of(rival: &Rival) -> Rivalry {
    match classify_rivalry(&Analyzer, rival) {
        Ok(kind) => kind,
        Err(err) => panic!("{rival:?}: want a case, got {err}"),
    }
}

/// 分類 `Rivalry`: `peers` に、畳んだ名前の同じものがあるか、`guarded` に、畳んだ名前が同じで、名前の違うものがあれば、
/// `Clashing`。
#[test]
fn rivalry_of_rivals() {
    let mut s = Suite::new();
    let cases: &[(&str, Rival, Rivalry)] = &[
        ("相手がない", rival("id", &[], &[]), Rivalry::Clear),
        (
            "peers に、同じ名前",
            rival("id", &["id"], &[]),
            Rivalry::Clashing,
        ),
        (
            "peers に、大文字と小文字だけが違う名前",
            rival("ID", &["id"], &[]),
            Rivalry::Clashing,
        ),
        (
            "peers に、_ だけが違う名前",
            rival("userid", &["user_id"], &[]),
            Rivalry::Clashing,
        ),
        (
            "peers の、最初でない相手と重なる",
            rival("user_Id", &["name", "userId", "age"], &[]),
            Rivalry::Clashing,
        ),
        (
            "peers に、畳んだ名前の違うものだけ",
            rival("userId", &["user", "id", "userIds"], &[]),
            Rivalry::Clear,
        ),
        (
            "guarded に、同じ名前だけ",
            rival("next", &[], &["next"]),
            Rivalry::Clear,
        ),
        (
            "guarded に、大文字と小文字だけが違う名前",
            rival("Next", &[], &["next"]),
            Rivalry::Clashing,
        ),
        (
            "guarded に、_ だけが違う名前",
            rival("big_one", &[], &["bigOne"]),
            Rivalry::Clashing,
        ),
        (
            "guarded に、同じ名前と、畳んだ名前が同じで、名前の違うもの",
            rival("A", &[], &["A", "a"]),
            Rivalry::Clashing,
        ),
        (
            "guarded に、畳んだ名前の違うものだけ",
            rival("Small", &[], &["Large", "Smaller"]),
            Rivalry::Clear,
        ),
        (
            "guarded と同じ名前でも、peers に、同じ名前があれば、重なる",
            rival("next", &["next"], &["next"]),
            Rivalry::Clashing,
        ),
        (
            "guarded と同じ名前で、peers が、畳んだ名前の違うものだけ",
            rival("next", &["count"], &["next"]),
            Rivalry::Clear,
        ),
    ];
    for (name, rival, want) in cases {
        s.case(name, || {
            assert_eq!(rivalry_of(rival), *want, "{rival:?}");
        });
    }
    s.finish();
}

/// 文字 `text` の字句。位置は、行 `line` の、列 `col` から。
fn word_on(text: &str, line: i64, col: i64) -> Token {
    Token {
        text: text.to_string(),
        range: Range {
            start: Position { line, col },
            end: Position {
                line,
                col: col + i64::try_from(text.chars().count()).unwrap(),
            },
        },
    }
}

/// 葉 `uses` が、`source` の木ごとに返すものを、木の順に、つないだものが、`want`（字句は `文字#番号`）であることを確かめる。
fn assert_uses(source: &str, want: &[&str]) {
    let want: Vec<Token> = want.iter().map(|one| numbered(source, one)).collect();
    let trees = trees_of(source);
    assert!(!trees.is_empty(), "{source}: no trees");
    let mut got = Vec::new();
    for tree in &trees {
        got.extend(value(&Analyzer.uses(tree)).clone());
    }
    assert_eq!(got, want, "source: {source:?}");
}

/// 葉 `uses`: 宣言の木に書いた、宣言を指す名前を、書いた順に取り出す（`Requirement.ANALYZER_REQ21`）。
#[test]
fn uses_of_trees() {
    let mut s = Suite::new();
    s.case(
        "model: extends の後ろの名前と、フィールドの型の名前。書いた順",
        || {
            assert_uses(
                "model M extends Base { a: Order; b: Item; }",
                &["Base#0", "Order#0", "Item#0"],
            );
        },
    );
    s.case("修飾した名前は、字句一つ", || {
        assert_uses(
            "model M extends shop.Base { a: shop.orders.Order; }",
            &["shop.Base#0", "shop.orders.Order#0"],
        );
    });
    s.case("同じ名前を、二度書けば、二つ", || {
        assert_uses("model M { a: Order; b: Order; }", &["Order#0", "Order#1"]);
    });
    s.case("核の型の名前は、返さない", || {
        assert_uses(
            "model M { a: string; b: boolean; c: int; d: float; e: datetime; f: date; g: time; h: duration; i: unknown; }",
            &[],
        );
    });
    s.case("リテラルの型は、返さない", || {
        assert_uses("model M { a: \"open\"; b: 1; }", &[]);
    });
    s.case(
        "形の語は、返さず、その中の型の名前を返す",
        || {
            assert_uses(
                "model M { a: list<Order>; b: nullable<Item>; c: single<Page>; d: list<string>; }",
                &["Order#0", "Item#0", "Page#0"],
            );
        },
    );
    s.case("「[]」と「?」を付けた型の名前", || {
        assert_uses(
            "model M { a: Order[]; b: Item?; c: Page[]?; }",
            &["Order#0", "Item#0", "Page#0"],
        );
    });
    s.case(
        "model: フィールドの名前と、宣言の名前は、返さない",
        || {
            assert_uses("model M { other: int; }", &[]);
        },
    );
    s.case(
        "model: override の型と、インデックスの値の型",
        || {
            assert_uses(
                "model B extends A { override f: Order; override g; override h: never; }",
                &["A#0", "Order#0"],
            );
            assert_uses("model A { [key: string]: Order; }", &["Order#0"]);
        },
    );
    s.case("scalar: 元の型", || {
        assert_uses("scalar Email extends string;", &[]);
        assert_uses("scalar Code extends Other;", &["Other#0"]);
    });
    s.case(
        "union: 名前だけのメンバーの名前と、アームの型の名前。アームの名前は、返さない",
        || {
            assert_uses(
                "union U { Ready; A: Order; shop.Offline; B: int; }",
                &["Ready#0", "Order#0", "shop.Offline#0"],
            );
        },
    );
    s.case(
        "union: その場で書いた model の、フィールドの型の名前",
        || {
            assert_uses(
                "union U { A: { x: Order; y: int; }; Gone; B: { z: Item[]; }; }",
                &["Order#0", "Gone#0", "Item#0"],
            );
        },
    );
    s.case("状態と ambient: 型の名前", || {
        assert_uses("state orders: list<Order>;", &["Order#0"]);
        assert_uses("ambient label: Label;", &["Label#0"]);
        assert_uses("state count: int;", &[]);
    });
    s.case(
        "op: 引数の型、戻り値の型、節の名前。書いた順",
        || {
            assert_uses(
                "fn place(order: Order, count: int): Receipt throws Broken reads all effects add;",
                &["Order#0", "Receipt#0", "Broken#0", "all#0", "add#0"],
            );
            assert_uses("fn ping();", &[]);
            assert_uses("fn f(): void;", &[]);
        },
    );
    s.case(
        "op: 配線の本体の中の名前は、返さない",
        || {
            assert_uses(
                "fn f(a: Order) { val b = g(); for (val x of xs) { h(x); } return b; }",
                &["Order#0"],
            );
        },
    );
    s.case(
        "read: 引数の型、戻り値の型、宛先の状態の名前",
        || {
            assert_uses(
                "read fn all(filter: Filter): Order[] reads orders;",
                &["Filter#0", "Order#0", "orders#0"],
            );
        },
    );
    s.case(
        "効果: 引数の型、戻り値の型、宛先。状態の名前と操作は、字句一つのまま",
        || {
            assert_uses(
                "effect fn add(order: Order): Receipt effects orders.post;",
                &["Order#0", "Receipt#0", "orders.post#0"],
            );
        },
    );
    s.case("例外: 引数の型", || {
        assert_uses(
            "exception Broken(reason: Reason, code: int);",
            &["Reason#0"],
        );
        assert_uses("exception Gone;", &[]);
    });
    s.case(
        "デコレータ: 引数と、残りの引数の、型の名前。付ける先は、返さない",
        || {
            assert_uses(
                "decorator mark(a: Order, ...more: string | Item) for model, state;",
                &["Order#0", "Item#0"],
            );
            assert_uses(
                "decorator fn limited(next: fn, a: Order) { next(); }",
                &["Order#0"],
            );
        },
    );
    s.case(
        "デコレータの別名: 「=」の後ろの名前",
        || {
            assert_uses("decorator alias = plain(1, name: \"x\");", &["plain#0"]);
            assert_uses("decorator short = a.b();", &["a.b#0"]);
        },
    );
    s.case("bind: 状態の名前", || {
        assert_uses("bind orders to store.*;", &["orders#0"]);
    });
    s.case(
        "classify: 対象の型と、ケースの型。書いた順",
        || {
            assert_uses(
                "classify K of Order { A: Order as Item; B; C: Order as else; }",
                &["Order#0", "Order#1", "Item#0", "Order#2"],
            );
            assert_uses("classify K of Order, Item { A; }", &["Order#0", "Item#0"]);
            assert_uses("classify K of string { A: string as int; }", &[]);
        },
    );
    s.case(
        "デコレータ: any case of と case of の後ろの型",
        || {
            assert_uses(
                "decorator fn d(x: any case of Order, y: Item);",
                &["Order#0", "Item#0"],
            );
            assert_uses(
                "decorator e(x: any case of Order) for case of Item;",
                &["Order#0", "Item#0"],
            );
            assert_uses("decorator e(x: any case) for case, case of any;", &[]);
        },
    );
    s.case(
        "model: インデックスの鍵の型と、値の型。並びは、鍵、値",
        || {
            assert_uses("model A { [key: Key]: Order; }", &["Key#0", "Order#0"]);
        },
    );
    s.case(
        "decorator fn: 引数と、残りの引数の、型の名前",
        || {
            assert_uses(
                "decorator fn limited(next: fn, a: Order, ...more: Item | string) { next(); }",
                &["Order#0", "Item#0"],
            );
            assert_uses("decorator fn d(...more: Item);", &["Item#0"]);
        },
    );
    s.case(
        "デコレータの適用の名前: 宣言の前と、本体の要素の前。書いた順",
        || {
            assert_uses(
                "@db.table(\"orders\") model M extends Base { @db.key id: Order; @mark override name; }",
                &["db.table#0", "Base#0", "db.key#0", "Order#0", "mark#0"],
            );
            assert_uses("@mark @other state s: int;", &["mark#0", "other#0"]);
            assert_uses("@mark fn f();", &["mark#0"]);
            assert_uses(
                "classify K of Order { @mark A; B; }",
                &["Order#0", "mark#0"],
            );
            assert_uses(
                "union U { A: { @mark x: int; }; }",
                &["mark#0"],
            );
        },
    );
    s.case(
        "デコレータの適用の名前は、核の型と形の名前でも、返す",
        || {
            let source = "@string @list model M { a: string; }";
            let got: Vec<Token> = trees_of(source)
                .iter()
                .flat_map(|tree| value(&Analyzer.uses(tree)).clone())
                .collect();
            assert_eq!(got, vec![word_on("string", 1, 2), word_on("list", 1, 10)]);
        },
    );
    s.case("効果: throws の例外の名前", || {
        assert_uses(
            "effect fn add(o: Order): Receipt throws Broken, shop.Gone effects orders.post;",
            &[
                "Order#0",
                "Receipt#0",
                "Broken#0",
                "shop.Gone#0",
                "orders.post#0",
            ],
        );
    });
    s.case(
        "効果: 遷移は、状態か分類の名前だけ。遷移のケースの名前は、返さない",
        || {
            assert_uses(
                "effect fn close(): effects orders as Open -> Closed;",
                &["orders#0"],
            );
        },
    );
    s.case("op: 節の要素は、書いた数だけ", || {
        assert_uses(
            "fn f(): void throws Broken, Gone reads all, rows effects add, rows.put;",
            &[
                "Broken#0",
                "Gone#0",
                "all#0",
                "rows#0",
                "add#0",
                "rows.put#0",
            ],
        );
        assert_uses("fn f(): throws Broken;", &["Broken#0"]);
    });
    s.case(
        "decorator fn: 節の、例外の名前、halts の後ろの名前、reads と effects の要素",
        || {
            assert_uses(
                "decorator fn guarded(): throws Broken catches Gone, Lost halts Stopped reads all effects add;",
                &["Broken#0", "Gone#0", "Lost#0", "Stopped#0", "all#0", "add#0"],
            );
            assert_uses("decorator fn quiet(): catches Gone ignores;", &["Gone#0"]);
        },
    );
    s.case(
        "decorator fn: 節に書いた、その宣言の引数の名前は、返さない。残りの引数も",
        || {
            assert_uses(
                "decorator fn fallback(error: any exception, view: any model): catches error recovers;",
                &[],
            );
            assert_uses(
                "decorator fn list(table: any state, column: string?): reads table;",
                &[],
            );
            assert_uses(
                "decorator fn effects(...targets: any effect): effects targets;",
                &[],
            );
        },
    );
    s.case(
        "decorator fn: 節に書いた、引数でない名前は、返す",
        || {
            assert_uses(
                "decorator fn both(extra: any state?, ...more: any effect): reads logs, extra throws Busy effects more, add;",
                &["logs#0", "Busy#0", "add#0"],
            );
        },
    );
    s.case(
        "op: 節に書いた、引数と同じ名前は、返す",
        || {
            assert_uses("fn f(error: string): void throws error;", &["error#1"]);
        },
    );
    s.case(
        "decorator fn: 包む相手を受ける引数は、引数に数えない。節に書いた、その名前は、返す",
        || {
            assert_uses("decorator fn wrap(next: fn): throws next;", &["next#1"]);
            assert_uses(
                "decorator fn wrap(next: fn, error: any exception): catches error, next recovers;",
                &["next#1"],
            );
        },
    );
    s.case(
        "decorator fn: 節に書いた、引数の名前で始まる名前は、返さない。残りの引数でも",
        || {
            assert_uses(
                "decorator fn keep(table: any state, ...more: any effect): reads table.rows effects table.put, more.post;",
                &[],
            );
        },
    );
    s.case(
        "decorator fn: 引数の名前で始まるのは、先頭の要素が、引数の名前のとき。綴りが、引数の名前で始まるだけの名前は、返す",
        || {
            assert_uses(
                "decorator fn keep(table: any state): reads tables, tables.rows effects other.table, table.put;",
                &["tables#0", "tables.rows#0", "other.table#0"],
            );
        },
    );
    s.case(
        "op: 節に書いた、核の型の名前は、返す",
        || {
            assert_uses("fn f(): void throws string;", &["string#0"]);
        },
    );
    s.case(
        "宣言の前のデコレータの適用の名前: 宣言の種類ごと",
        || {
            for declaration in [
                "model M { id: int; }",
                "scalar Email extends string;",
                "union U { A: int; }",
                "exception Gone;",
                "classify K of boolean { A: boolean as true; B: boolean as false; }",
                "state s: int;",
                "fn f();",
                "read fn all(): int reads rows;",
                "effect fn add(): effects rows.post;",
                "decorator d(x: int) for state;",
                "decorator fn wrap();",
                "decorator alias = plain(1);",
            ] {
                let source = format!("@nope {declaration}");
                let name = if declaration.starts_with("decorator alias") {
                    vec!["nope#0", "plain#0"]
                } else if declaration.starts_with("read fn") {
                    vec!["nope#0", "rows#0"]
                } else if declaration.starts_with("effect fn") {
                    vec!["nope#0", "rows.post#0"]
                } else {
                    vec!["nope#0"]
                };
                assert_uses(&source, &name);
            }
        },
    );
    s.case(
        "デコレータの引数の種類の、on の後ろ",
        || {
            assert_uses(
                "decorator d(x: any effect on orders.put, y: Item) for state;",
                &["orders.put#0", "Item#0"],
            );
        },
    );
    s.case("classify: any exception のケースの、例外の名前", || {
        assert_uses(
            "classify Failure of any exception { Known: any exception as Broken | shop.Gone; Rest: any exception as else; }",
            &["Broken#0", "shop.Gone#0"],
        );
    });
    s.case(
        "説明のコメントの、文章のあるデコレータのタグの名前: コメントの中の、名前の部分",
        || {
            let source = "/**\n * 説明\n * @note.context 文章\n * @adr.said 言葉\n */\n@mark\nmodel M {\n  /** @db.note 文章 */\n  id: Order;\n}";
            let got: Vec<Token> = trees_of(source)
                .iter()
                .flat_map(|tree| value(&Analyzer.uses(tree)).clone())
                .collect();
            assert_eq!(
                got,
                vec![
                    word_on("note.context", 3, 5),
                    word_on("adr.said", 4, 5),
                    nth_token(source, "mark", 0),
                    word_on("db.note", 8, 8),
                    nth_token(source, "Order", 0),
                ]
            );
        },
    );
    s.case(
        "説明のコメントの、言語のタグの名前は、返さない",
        || {
            assert_uses(
                "/**\n * 説明\n * @param a 引数\n * @throws Gone 説明\n */\nfn f(a: int);",
                &[],
            );
        },
    );
    s.case(
        "デコレータの適用の引数に書いた文字列と数は、返さない",
        || {
            assert_uses("@db.table(\"orders\", 1) state s: int;", &["db.table#0"]);
        },
    );
    s.finish();
}

/// 葉 `lookup` が、名前空間 `namespace` の宣言に書いた名前 `name` から返すもの。
fn looked_up(name: &str, namespace: &str, spec: &FileRead, vocabulary: &FileRead) -> Lookup {
    let (token, placed) = written(name, namespace);
    value(&Analyzer.lookup(&token, &placed, spec, vocabulary)).clone()
}

/// 葉 `lookup`: 名前一つを、仕様と語彙の、宣言と名前空間から探す（`Requirement.ANALYZER_REQ21`、`Requirement.ANALYZER_REQ22`）。
#[test]
fn lookup_of_names() {
    let mut s = Suite::new();
    let none = read_of(vec![], vec![]);
    s.case(
        "修飾しない名前: 書いた所の名前空間の宣言",
        || {
            let target = model_entry("b.hozo", "a", "Order");
            let spec = read_of(
                vec![model_entry("b.hozo", "", "Other"), target.clone()],
                vec![space("b.hozo", "a", "", 1)],
            );
            assert_eq!(looked_up("Order", "a", &spec, &none), Lookup::Found(target));
        },
    );
    s.case(
        "修飾しない名前: ファイルの直下に書いた名前は、ファイルの直下の宣言",
        || {
            let target = model_entry("b.hozo", "", "Order");
            let spec = read_of(vec![target.clone()], vec![]);
            assert_eq!(looked_up("Order", "", &spec, &none), Lookup::Found(target));
        },
    );
    s.case(
        "修飾しない名前: 書いた所の名前空間になければ、ファイルの直下の宣言",
        || {
            let target = model_entry("b.hozo", "", "Order");
            let spec = read_of(
                vec![target.clone(), model_entry("a.hozo", "a", "Other")],
                vec![space("a.hozo", "a", "", 1)],
            );
            assert_eq!(looked_up("Order", "a", &spec, &none), Lookup::Found(target));
        },
    );
    s.case(
        "修飾しない名前: 書いた所の名前空間にも、ファイルの直下にもあれば、書いた所の名前空間の宣言",
        || {
            let target = model_entry("a.hozo", "a", "Order");
            let spec = read_of(
                vec![model_entry("a.hozo", "", "Order"), target.clone()],
                vec![space("a.hozo", "a", "", 2)],
            );
            assert_eq!(looked_up("Order", "a", &spec, &none), Lookup::Found(target));
        },
    );
    s.case(
        "修飾しない名前: 外側の名前空間の宣言は、探さない",
        || {
            let spec = read_of(
                vec![model_entry("a.hozo", "a", "Order")],
                vec![space("a.hozo", "a", "", 1), space("a.hozo", "a.b", "a", 2)],
            );
            assert_eq!(looked_up("Order", "a.b", &spec, &none), Lookup::Missing);
        },
    );
    s.case(
        "修飾しない名前: 内側と、ほかの名前空間の宣言は、探さない",
        || {
            let spec = read_of(
                vec![
                    model_entry("a.hozo", "a.b", "Order"),
                    model_entry("a.hozo", "c", "Order"),
                ],
                vec![
                    space("a.hozo", "a", "", 1),
                    space("a.hozo", "a.b", "a", 2),
                    space("a.hozo", "c", "", 3),
                ],
            );
            assert_eq!(looked_up("Order", "a", &spec, &none), Lookup::Missing);
            assert_eq!(looked_up("Order", "", &spec, &none), Lookup::Missing);
        },
    );
    s.case("宣言が一つもなければ、Missing", || {
        assert_eq!(looked_up("Order", "", &none, &none), Lookup::Missing);
        assert_eq!(looked_up("a.Order", "", &none, &none), Lookup::Missing);
    });
    s.case(
        "修飾しない名前: 宣言の種類は、問わない",
        || {
            let target = op_entry("a.hozo", "a", "place");
            let spec = read_of(vec![target.clone()], vec![space("a.hozo", "a", "", 1)]);
            assert_eq!(looked_up("place", "a", &spec, &none), Lookup::Found(target));
        },
    );
    s.case(
        "修飾しない名前: 語彙の宣言も、同じに探す",
        || {
            let inside = model_entry("hozo:plugin/v/v.hozo", "a", "Order");
            let top = model_entry("hozo:plugin/v/v.hozo", "", "Shared");
            let vocabulary = read_of(vec![inside.clone(), top.clone()], vec![supplied("a", "")]);
            assert_eq!(
                looked_up("Order", "a", &none, &vocabulary),
                Lookup::Found(inside)
            );
            assert_eq!(
                looked_up("Shared", "b", &none, &vocabulary),
                Lookup::Found(top)
            );
        },
    );
    s.case(
        "同じ名前空間に、同じ名前の宣言が二つあれば、宣言の表で、先にある宣言",
        || {
            let first = op_entry("a.hozo", "a", "Order");
            let spec = read_of(
                vec![
                    model_entry("a.hozo", "", "Order"),
                    first.clone(),
                    model_entry("a.hozo", "a", "Order"),
                    model_entry("b.hozo", "a", "Order"),
                ],
                vec![space("a.hozo", "a", "", 1), space("b.hozo", "a", "", 1)],
            );
            assert_eq!(
                looked_up("Order", "a", &spec, &none),
                Lookup::Found(first.clone())
            );
            assert_eq!(looked_up("a.Order", "", &spec, &none), Lookup::Found(first));
        },
    );
    s.case(
        "同じ名前の宣言が、仕様と語彙にあれば、仕様の宣言。語彙に二つあれば、先にある宣言",
        || {
            let own = model_entry("a.hozo", "a", "Order");
            let first = model_entry("hozo:plugin/v/v.hozo", "a", "Order");
            let vocabulary = read_of(
                vec![
                    first.clone(),
                    model_entry("hozo:plugin/w/w.hozo", "a", "Order"),
                ],
                vec![supplied("a", "")],
            );
            let spec = read_of(vec![own.clone()], vec![space("a.hozo", "a", "", 1)]);
            assert_eq!(
                looked_up("Order", "a", &spec, &vocabulary),
                Lookup::Found(own.clone())
            );
            assert_eq!(
                looked_up("a.Order", "b", &spec, &vocabulary),
                Lookup::Found(own)
            );
            assert_eq!(
                looked_up("a.Order", "", &none, &vocabulary),
                Lookup::Found(first)
            );
        },
    );
    s.case(
        "修飾した名前: 最後の要素の前までが、ファイルの直下の宣言を指せば、Member",
        || {
            let spec = read_of(vec![model_entry("b.hozo", "", "Order")], vec![]);
            assert_eq!(looked_up("Order.id", "", &spec, &none), Lookup::Member);
            assert_eq!(looked_up("Order.id", "a", &spec, &none), Lookup::Member);
        },
    );
    s.case(
        "修飾した名前: 最後の要素の前までが、書いた所の名前空間の宣言を指せば、Member",
        || {
            let spec = read_of(
                vec![model_entry("a.hozo", "a", "Order")],
                vec![space("a.hozo", "a", "", 1)],
            );
            assert_eq!(looked_up("Order.id", "a", &spec, &none), Lookup::Member);
        },
    );
    s.case(
        "修飾した名前: 最後の要素の前までが、修飾した名前で、宣言を指せば、Member",
        || {
            let spec = read_of(
                vec![model_entry("a.hozo", "a", "Order")],
                vec![space("a.hozo", "a", "", 1)],
            );
            assert_eq!(looked_up("a.Order.id", "", &spec, &none), Lookup::Member);
            assert_eq!(looked_up("a.Order.id", "a", &spec, &none), Lookup::Member);
            assert_eq!(looked_up("a.Order.id", "b", &spec, &none), Lookup::Member);
        },
    );
    s.case(
        "修飾した名前: 最後の要素の前までが、語彙の宣言を指しても、Member",
        || {
            let vocabulary = read_of(
                vec![model_entry("hozo:plugin/v/v.hozo", "http", "Page")],
                vec![supplied("http", "")],
            );
            assert_eq!(
                looked_up("http.Page.id", "", &none, &vocabulary),
                Lookup::Member
            );
        },
    );
    s.case(
        "修飾した名前: 最後の要素の前までが、宣言でも、名前空間でもなければ、Missing",
        || {
            let spec = read_of(
                vec![
                    model_entry("a.hozo", "", "Order"),
                    model_entry("a.hozo", "a", "Item"),
                ],
                vec![space("a.hozo", "a", "", 1)],
            );
            assert_eq!(looked_up("Nope.id", "", &spec, &none), Lookup::Missing);
            assert_eq!(looked_up("Nope.id", "a", &spec, &none), Lookup::Missing);
            assert_eq!(looked_up("a.Nope.id", "", &spec, &none), Lookup::Missing);
        },
    );
    s.case(
        "名前空間の名前は、名前空間のブロックの名前だけ: ブロックの名前の、前の要素だけの名前は、名前空間の名前でない",
        || {
            let target = model_entry("a.hozo", "a.b.c", "T");
            let spec = read_of(
                vec![model_entry("a.hozo", "a", "b"), target.clone()],
                vec![space("a.hozo", "a", "", 1), space("a.hozo", "a.b.c", "", 2)],
            );
            assert_eq!(
                looked_up("a.b.c.T", "", &spec, &none),
                Lookup::Found(target)
            );
            let deep = read_of(
                vec![model_entry("a.hozo", "a.b", "X")],
                vec![space("a.hozo", "a.b", "", 1)],
            );
            assert_eq!(looked_up("a", "", &deep, &none), Lookup::Missing);
        },
    );
    s.case(
        "修飾した名前: 最後の要素の前までの、名前空間の宣言。export は、見ない",
        || {
            let target = model_entry("b.hozo", "shop.orders", "Order");
            let spec = read_of(
                vec![model_entry("b.hozo", "shop", "Order"), target.clone()],
                vec![
                    space("b.hozo", "shop", "", 1),
                    space("b.hozo", "shop.orders", "shop", 2),
                ],
            );
            assert_eq!(
                looked_up("shop.orders.Order", "", &spec, &none),
                Lookup::Found(target.clone())
            );
            assert_eq!(
                looked_up("shop.orders.Order", "other", &spec, &none),
                Lookup::Found(target)
            );
        },
    );
    s.case(
        "修飾した名前: 書いた所の名前空間の宣言でも、修飾して指せる",
        || {
            let target = model_entry("a.hozo", "a", "Order");
            let spec = read_of(vec![target.clone()], vec![space("a.hozo", "a", "", 1)]);
            assert_eq!(
                looked_up("a.Order", "a", &spec, &none),
                Lookup::Found(target)
            );
        },
    );
    s.case(
        "修飾した名前: 名前空間は、書いた所からの相対では、読まない",
        || {
            let spec = read_of(
                vec![model_entry("a.hozo", "a.b", "Order")],
                vec![space("a.hozo", "a", "", 1), space("a.hozo", "a.b", "a", 2)],
            );
            assert_eq!(looked_up("b.Order", "a", &spec, &none), Lookup::Missing);
            assert_eq!(looked_up("b.Order", "a.b", &spec, &none), Lookup::Missing);
        },
    );
    s.case(
        "修飾した名前: 名前空間に、その宣言がなければ、Missing",
        || {
            let spec = read_of(
                vec![
                    model_entry("a.hozo", "a", "Order"),
                    model_entry("a.hozo", "", "Item"),
                ],
                vec![space("a.hozo", "a", "", 1)],
            );
            assert_eq!(looked_up("a.Item", "", &spec, &none), Lookup::Missing);
            assert_eq!(looked_up("a.Item", "a", &spec, &none), Lookup::Missing);
        },
    );
    s.case(
        "修飾した名前: その名前空間がなければ、Missing",
        || {
            let spec = read_of(
                vec![model_entry("a.hozo", "a", "Order")],
                vec![space("a.hozo", "a", "", 1)],
            );
            assert_eq!(looked_up("b.Order", "", &spec, &none), Lookup::Missing);
            assert_eq!(looked_up("a.b.Order", "", &spec, &none), Lookup::Missing);
        },
    );
    s.case("修飾した名前: 語彙の名前空間の宣言", || {
        let target = model_entry("hozo:plugin/v/v.hozo", "http", "Page");
        let vocabulary = read_of(vec![target.clone()], vec![supplied("http", "")]);
        assert_eq!(
            looked_up("http.Page", "a", &none, &vocabulary),
            Lookup::Found(target)
        );
    });
    s.case(
        "修飾した名前: 途中までが、名前空間の名前でも、宣言でもあれば、Ambiguous",
        || {
            let spec = read_of(
                vec![
                    op_entry("a.hozo", "a", "x"),
                    model_entry("a.hozo", "a.x", "Y"),
                ],
                vec![space("a.hozo", "a", "", 1), space("a.hozo", "a.x", "a", 2)],
            );
            assert_eq!(looked_up("a.x.Y", "b", &spec, &none), Lookup::Ambiguous);
            assert_eq!(looked_up("a.x.Y", "a", &spec, &none), Lookup::Ambiguous);
        },
    );
    s.case(
        "修飾した名前: 先頭の要素一つだけが、名前空間の名前でも、ファイルの直下の宣言でもあれば、名前空間として読む",
        || {
            let target = model_entry("a.hozo", "x", "Y");
            let spec = read_of(
                vec![op_entry("a.hozo", "", "x"), target.clone()],
                vec![space("a.hozo", "x", "", 2)],
            );
            assert_eq!(looked_up("x.Y", "", &spec, &none), Lookup::Found(target.clone()));
            assert_eq!(looked_up("x.Y", "b", &spec, &none), Lookup::Found(target));
            assert_eq!(looked_up("x.Nope", "", &spec, &none), Lookup::Missing);
        },
    );
    s.case(
        "修飾した名前: 名前空間が、語彙にあり、同じ名前の宣言が、仕様にあっても、Ambiguous",
        || {
            let spec = read_of(
                vec![op_entry("a.hozo", "a", "x")],
                vec![space("a.hozo", "a", "", 1)],
            );
            let vocabulary = read_of(
                vec![model_entry("hozo:plugin/v/v.hozo", "a.x", "Y")],
                vec![supplied("a.x", "")],
            );
            assert_eq!(
                looked_up("a.x.Y", "", &spec, &vocabulary),
                Lookup::Ambiguous
            );
        },
    );
    s.case(
        "修飾した名前: 子の名前空間と、名前の違う宣言なら、その名前空間の宣言",
        || {
            let target = model_entry("a.hozo", "a.x", "Y");
            let spec = read_of(
                vec![op_entry("a.hozo", "a", "y"), target.clone()],
                vec![space("a.hozo", "a", "", 1), space("a.hozo", "a.x", "a", 2)],
            );
            assert_eq!(looked_up("a.x.Y", "b", &spec, &none), Lookup::Found(target));
        },
    );
    s.finish();
}

/// 葉 `similar` が、`table` と、先にある表 `known` から、`table` の、番号 `want` の行を、その順に返すことを確かめる。
fn assert_similar(table: &Vec<Entry>, known: &Vec<Entry>, want: &[usize]) {
    let want: Vec<Entry> = want.iter().map(|at| table[*at].clone()).collect();
    assert_eq!(*value(&Analyzer.similar(table, known)), want);
}

/// 葉 `similar`: 同じスコープの、同じ組に、畳んだ名前が同じで、名前の違う、前の行か、先にある表の行がある行
/// （`Requirement.ANALYZER_REQ19`）。
#[test]
fn similar_entries() {
    let mut s = Suite::new();
    s.case("空の表", || {
        assert_similar(&vec![], &vec![], &[]);
        assert_similar(&vec![], &vec![model_entry("v.hozo", "a", "X")], &[]);
    });
    s.case("似た名前のない表", || {
        let table = vec![
            model_entry("a.hozo", "a", "Order"),
            model_entry("a.hozo", "a", "Item"),
            op_entry("a.hozo", "a", "place"),
        ];
        assert_similar(&table, &vec![], &[]);
    });
    s.case(
        "大文字と小文字だけが違う名前は、後の行。前の行は、返さない",
        || {
            let table = vec![
                model_entry("a.hozo", "a", "Order"),
                model_entry("a.hozo", "a", "order"),
            ];
            assert_similar(&table, &vec![], &[1]);
        },
    );
    s.case("_ だけが違う名前", || {
        let table = vec![
            op_entry("a.hozo", "a", "get_user"),
            op_entry("a.hozo", "a", "getUser"),
            op_entry("a.hozo", "a", "_get__user_"),
        ];
        assert_similar(&table, &vec![], &[1, 2]);
    });
    s.case("組の違う宣言は、比べない", || {
        let table = vec![
            model_entry("a.hozo", "a", "Order"),
            op_entry("a.hozo", "a", "order"),
        ];
        assert_similar(&table, &vec![], &[]);
        let known = vec![op_entry("v.hozo", "a", "ORDER")];
        assert_similar(&vec![model_entry("a.hozo", "a", "order")], &known, &[]);
    });
    s.case(
        "同じ組なら、宣言の種類が違っても、比べる",
        || {
            let rows = |group: &[(&str, &str, &str)]| -> Vec<Entry> {
                group
                    .iter()
                    .map(|(head, tail, name)| entry("a.hozo", "a", head, tail, name))
                    .collect()
            };
            // Typed: Order、Email、Tree、Result、Gone、Size の後ろに、種類の違う、似た名前。
            let mut typed = rows(&TYPED);
            typed.push(entry("a.hozo", "a", "exception ORDER", ";", "ORDER"));
            typed.push(model_entry("a.hozo", "a", "e_mail"));
            typed.push(entry(
                "a.hozo",
                "a",
                "scalar gone extends string",
                ";",
                "gone",
            ));
            typed.push(model_entry("a.hozo", "a", "TREE"));
            assert_similar(&typed, &vec![], &[6, 7, 8, 9]);
            // Applied: users、label、ping、all、add、mark の後ろに、種類の違う、似た名前。
            let mut applied = rows(&APPLIED);
            applied.push(decorator_entry("a.hozo", "a", "Users"));
            applied.push(op_entry("a.hozo", "a", "LABEL"));
            applied.push(entry("a.hozo", "a", "state p_ing : int", ";", "p_ing"));
            assert_similar(&applied, &vec![], &[6, 7, 8]);
        },
    );
    s.case(
        "別のスコープの、似た名前は、当たらない",
        || {
            let table = vec![
                model_entry("a.hozo", "a", "Order"),
                model_entry("a.hozo", "a.sub", "order"),
                model_entry("a.hozo", "", "ORDER"),
                model_entry("a.hozo", "b", "Order_"),
            ];
            assert_similar(&table, &vec![], &[]);
        },
    );
    s.case("グローバルの、似た名前", || {
        let table = vec![
            decorator_entry("a.hozo", "", "gMark"),
            decorator_entry("b.hozo", "", "g_mark"),
        ];
        assert_similar(&table, &vec![], &[1]);
    });
    s.case(
        "同じ名前の行（葉 duplicates が返す行）は、返さない",
        || {
            let table = vec![
                model_entry("a.hozo", "a", "Order"),
                model_entry("a.hozo", "a", "Order"),
            ];
            assert_similar(&table, &vec![], &[]);
        },
    );
    s.case(
        "同じ名前の、前の行がある行は、似た名前の、前の行もあっても、返さない",
        || {
            let table = vec![
                model_entry("a.hozo", "a", "Order"),
                model_entry("a.hozo", "a", "order"),
                model_entry("a.hozo", "a", "order"),
            ];
            assert_similar(&table, &vec![], &[1]);
        },
    );
    s.case(
        "組の違う、同じ名前の行（葉 duplicates が返す行）も、比べる相手になる",
        || {
            // fn Order は、model Order と同じ名前なので、返さない。fn ORDER は、fn Order と、似た名前。
            let table = vec![
                model_entry("a.hozo", "a", "Order"),
                op_entry("a.hozo", "a", "Order"),
                op_entry("a.hozo", "a", "ORDER"),
            ];
            assert_similar(&table, &vec![], &[2]);
        },
    );
    s.case("三つあれば、二つ目と、三つ目", || {
        let table = vec![
            model_entry("a.hozo", "a", "a_b"),
            model_entry("a.hozo", "a", "aB"),
            model_entry("b.hozo", "a", "AB"),
        ];
        assert_similar(&table, &vec![], &[1, 2]);
    });
    s.case("先にある表の行と、似た名前の行", || {
        let known = vec![decorator_entry("hozo:plugin/v/v.hozo", "", "gMark")];
        let table = vec![
            decorator_entry("a.hozo", "", "other"),
            decorator_entry("a.hozo", "", "g_mark"),
        ];
        assert_similar(&table, &known, &[1]);
    });
    s.case(
        "先にある表の行と、同じ名前の行は、返さない。その行があっても、似た名前の行は、返す",
        || {
            let known = vec![decorator_entry("hozo:plugin/v/v.hozo", "", "gMark")];
            let table = vec![
                model_entry("a.hozo", "", "gMark"),
                decorator_entry("a.hozo", "", "g_mark"),
            ];
            assert_similar(&table, &known, &[1]);
        },
    );
    s.case(
        "先にある表に、同じ名前の行と、似た名前の行があれば、返さない: 同じ名前の、前の行がある行",
        || {
            let known = vec![
                model_entry("hozo:plugin/v/v.hozo", "a", "X"),
                model_entry("hozo:plugin/v/v.hozo", "a", "x"),
            ];
            let table = vec![model_entry("a.hozo", "a", "X")];
            assert_similar(&table, &known, &[]);
        },
    );
    s.case(
        "先にある表の行は、返さない: 先にある表の中の、似た名前も",
        || {
            let known = vec![
                model_entry("hozo:plugin/x/x.hozo", "x", "Same"),
                model_entry("hozo:plugin/y/y.hozo", "x", "same"),
            ];
            let table = vec![model_entry("a.hozo", "a", "Other")];
            assert_similar(&table, &known, &[]);
        },
    );
    s.case(
        "先にある表の行は、表のどの行よりも、前: 表の最初の行も、当たる",
        || {
            let known = vec![model_entry("hozo:plugin/v/v.hozo", "a", "order")];
            let table = vec![model_entry("a.hozo", "a", "Order")];
            assert_similar(&table, &known, &[0]);
        },
    );
    s.finish();
}

/// 葉 `folded`: 大文字を小文字にし、`_` を除く。
#[test]
fn folded_names() {
    let mut s = Suite::new();
    for (name, want) in [
        ("order", "order"),
        ("ORDER", "order"),
        ("gMark", "gmark"),
        ("g_mark", "gmark"),
        ("__a__B_", "ab"),
        ("a_1B2", "a1b2"),
        ("_", ""),
    ] {
        s.case(&format!("{name} は {want:?}"), || {
            assert_eq!(value(&Analyzer.folded(&word(name))), want);
        });
    }
    s.finish();
}

/// 分類 `Group` の例。
struct Groups;

impl GroupExamples for Groups {
    fn typed(&self) -> Entry {
        model_entry("a.hozo", "a", "Order")
    }
    fn applied(&self) -> Entry {
        op_entry("a.hozo", "a", "place")
    }
}

#[test]
fn group() {
    run_group(&Analyzer, &Groups);
}

/// 分類 `Group`: 宣言の種類（分類 `Kind`）ごとの組。
#[test]
fn group_of_kinds() {
    let group_of = |(head, tail, name): &(&str, &str, &str)| match classify_group(
        &Analyzer,
        &entry("a.hozo", "a", head, tail, name),
    ) {
        Ok(group) => group,
        Err(err) => panic!("{head:?}: want a case, got {err}"),
    };
    let mut s = Suite::new();
    for row in &TYPED {
        s.case(&format!("Typed: {}", row.0), || {
            assert_eq!(group_of(row), Group::Typed);
        });
    }
    for row in &APPLIED {
        s.case(&format!("Applied: {}", row.0), || {
            assert_eq!(group_of(row), Group::Applied);
        });
    }
    s.finish();
}

/// 葉 `claimed`: 名前が、語彙のブロックの名前と同じか、その下のブロック（`Requirement.ANALYZER_REQ18`）。
#[test]
fn claimed_spaces() {
    let claimed = |spaces: &Vec<Space>, vocabulary: &Vec<Space>, want: &[usize]| {
        let want: Vec<Space> = want.iter().map(|at| spaces[*at].clone()).collect();
        assert_eq!(*value(&Analyzer.claimed(spaces, vocabulary)), want);
    };
    let vocabulary = vec![supplied("acme.auth", ""), supplied("http", "")];
    let mut s = Suite::new();
    s.case("空の並び", || {
        claimed(&vec![], &vocabulary, &[]);
        claimed(&vec![], &vec![], &[]);
    });
    s.case("語彙のブロックがなければ、空", || {
        claimed(&vec![space("a.hozo", "http", "", 1)], &vec![], &[]);
    });
    s.case("語彙のブロックと、同じ名前", || {
        claimed(
            &vec![space("a.hozo", "acme.auth", "", 1)],
            &vocabulary,
            &[0],
        );
        claimed(&vec![space("a.hozo", "http", "", 1)], &vocabulary, &[0]);
    });
    s.case("語彙のブロックの名前の、下", || {
        let spaces = vec![
            space("a.hozo", "acme.auth.x", "", 1),
            space("a.hozo", "http.a.b.c", "http.a.b", 2),
        ];
        claimed(&spaces, &vocabulary, &[0, 1]);
    });
    s.case(
        "語彙のブロックの名前の、上は、下でない",
        || {
            claimed(&vec![space("a.hozo", "acme", "", 1)], &vocabulary, &[]);
        },
    );
    s.case(
        "下は、要素の並びで比べる: 文字の並びの前が同じだけでは、下でない",
        || {
            let spaces = vec![
                space("a.hozo", "acme.authx", "", 1),
                space("a.hozo", "httpx", "", 2),
                space("a.hozo", "http2.sub", "", 3),
            ];
            claimed(&spaces, &vocabulary, &[]);
        },
    );
    s.case(
        "要素の並びの、途中や、後ろが同じだけでは、下でない",
        || {
            let spaces = vec![
                space("a.hozo", "app.http", "app", 1),
                space("a.hozo", "x.acme.auth", "", 2),
                space("a.hozo", "auth", "", 3),
            ];
            claimed(&spaces, &vocabulary, &[]);
        },
    );
    s.case(
        "見るのは、名前だけ: 外側の名前と、ファイルは、関わらない",
        || {
            let spaces = vec![
                space("hozo:plugin/v/v.hozo", "http", "", 1),
                space("a.hozo", "app", "http", 2),
            ];
            claimed(&spaces, &vocabulary, &[0]);
        },
    );
    s.case(
        "並びは、spaces の順。同じ名前のブロックが二つあれば、二つ",
        || {
            let spaces = vec![
                space("a.hozo", "http.z", "", 1),
                space("a.hozo", "app", "", 2),
                space("a.hozo", "acme.auth", "", 3),
                space("b.hozo", "http.z", "", 4),
            ];
            claimed(&spaces, &vocabulary, &[0, 2, 3]);
        },
    );
    s.case("語彙のブロックは、返さない", || {
        let spaces = vec![space("a.hozo", "app", "", 1)];
        claimed(&spaces, &vocabulary, &[]);
    });
    s.finish();
}

/// 葉 `outermost`: 外側の名前が、並びのどのブロックの名前でもないブロック（`Requirement.ANALYZER_REQ18`）。
#[test]
fn outermost_spaces() {
    let outermost = |spaces: &Vec<Space>, want: &[usize]| {
        let want: Vec<Space> = want.iter().map(|at| spaces[*at].clone()).collect();
        assert_eq!(*value(&Analyzer.outermost(spaces)), want);
    };
    let mut s = Suite::new();
    s.case("空の並び", || {
        outermost(&vec![], &[]);
    });
    s.case(
        "ファイルの直下のブロックは、どれも残る",
        || {
            let spaces = vec![
                space("a.hozo", "http", "", 1),
                space("a.hozo", "http.sub", "", 2),
                space("b.hozo", "http", "", 3),
            ];
            outermost(&spaces, &[0, 1, 2]);
        },
    );
    s.case(
        "外側のブロックが、並びにあるブロックは、残らない",
        || {
            let spaces = vec![
                space("a.hozo", "http", "", 1),
                space("a.hozo", "http.sub", "http", 2),
                space("a.hozo", "http.sub.deep", "http.sub", 3),
            ];
            outermost(&spaces, &[0]);
        },
    );
    s.case(
        "外側のブロックが、並びにないブロックは、残る",
        || {
            let spaces = vec![
                space("a.hozo", "acme.auth", "acme", 1),
                space("a.hozo", "acme.auth.x", "acme.auth", 2),
            ];
            outermost(&spaces, &[0]);
        },
    );
    s.case(
        "外側のブロックが、並びの後ろにあっても、残らない",
        || {
            let spaces = vec![
                space("a.hozo", "http.sub", "http", 1),
                space("b.hozo", "http", "", 2),
            ];
            outermost(&spaces, &[1]);
        },
    );
    s.case("並びは、spaces の順", || {
        let spaces = vec![
            space("a.hozo", "z", "", 1),
            space("a.hozo", "z.in", "z", 2),
            space("a.hozo", "a", "", 3),
            space("a.hozo", "m.x", "m", 4),
        ];
        outermost(&spaces, &[0, 2, 3]);
    });
    s.finish();
}

/// 一行の `source` を、葉 `tokens` で字句に分けて、葉 `scopes` が返す、ブロックの頭。
fn headings_of(source: &str) -> Vec<Heading> {
    let file = SourceFile {
        path: "a.hozo".to_string(),
        content: source.to_string(),
    };
    let tokens = Analyzer.tokens(&file);
    let got = Analyzer.scopes(value(&tokens));
    value(&got).headings.clone()
}

/// ブロックの頭: 名前 `name`、外側の名前 `outer`、書いた名前は、一行めの、列 `col` から、`len` 文字。
fn heading(name: &str, outer: &str, col: i64, len: i64) -> Heading {
    Heading {
        name: name.to_string(),
        outer: outer.to_string(),
        label: Range {
            start: Position { line: 1, col },
            end: Position {
                line: 1,
                col: col + len,
            },
        },
    }
}

/// 葉 `scopes` の `Scoping.headings`: 頭に違反のない名前空間のブロックごとに、一つ。
#[test]
fn scopes_headings() {
    let mut s = Suite::new();
    s.case("名前空間のないファイルは、空", || {
        assert_eq!(headings_of("model M { x: int; } fn f();"), vec![]);
        assert_eq!(headings_of(""), vec![]);
    });
    s.case("中身が空のブロックも、入る", || {
        assert_eq!(
            headings_of("namespace acme { }"),
            vec![heading("acme", "", 11, 4)]
        );
    });
    s.case(
        "「.」でつないだ名前: 書いた名前は、字句一つ。外側は、空",
        || {
            assert_eq!(
                headings_of("namespace acme.auth.x { fn f(); }"),
                vec![heading("acme.auth.x", "", 11, 11)]
            );
        },
    );
    s.case(
        "入れ子のブロック: 名前は、外側の名前につないだもの。書いた名前の位置は、そのブロックに書いた分だけ",
        || {
            assert_eq!(
                headings_of("namespace a { namespace b.c { namespace d { } } }"),
                vec![
                    heading("a", "", 11, 1),
                    heading("a.b.c", "a", 25, 3),
                    heading("a.b.c.d", "a.b.c", 41, 1),
                ]
            );
        },
    );
    s.case("並びは、始まりの順", || {
        let source = "namespace p { namespace q { } } namespace r { } namespace s { }";
        let names: Vec<(String, String)> = headings_of(source)
            .into_iter()
            .map(|h| (h.name, h.outer))
            .collect();
        let pair = |name: &str, outer: &str| (name.to_string(), outer.to_string());
        assert_eq!(
            names,
            vec![
                pair("p", ""),
                pair("p.q", "p"),
                pair("r", ""),
                pair("s", "")
            ]
        );
    });
    s.case(
        "同じ名前のブロックが二つあれば、二つ",
        || {
            assert_eq!(
                headings_of("namespace acme { } model M { x: int; } namespace acme { }"),
                vec![heading("acme", "", 11, 4), heading("acme", "", 50, 4)]
            );
        },
    );
    s.case(
        "頭に違反のあるブロックと、その中のブロックは、入らない",
        || {
            assert_eq!(
                headings_of("export namespace c { namespace inner { } } namespace b { }"),
                vec![heading("b", "", 54, 1)]
            );
        },
    );
    s.case(
        "対の「}」のないブロックと、その中のブロックは、入らない",
        || {
            assert_eq!(
                headings_of("namespace b { } namespace a { fn f(); namespace inner { }"),
                vec![heading("b", "", 11, 1)]
            );
        },
    );
    s.case(
        "説明のコメントのタグに違反のある名前空間は、入る",
        || {
            let source = format!("{DECORATOR_TAG_COMMENT} namespace acme {{ fn f(); }}");
            let got = headings_of(&source);
            let names: Vec<(&str, &str)> = got
                .iter()
                .map(|h| (h.name.as_str(), h.outer.as_str()))
                .collect();
            assert_eq!(names, vec![("acme", "")]);
        },
    );
    s.finish();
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
    s.case("型と分類の宣言の、六つの種類", || {
        let table = vec![
            entry("a.hozo", "a", "model time {", "}", "time"),
            entry("a.hozo", "a", "scalar date extends string", ";", "date"),
            entry("a.hozo", "a", "ambient scalar duration", ";", "duration"),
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
            entry("a.hozo", "a", "ambient unknown : int", ";", "unknown"),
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
    fn ambient_scalar(&self) -> Declaration {
        declaration("", "ambient scalar Tree", ";")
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
