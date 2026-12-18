//! 名前空間の直下のコードを、範囲（[`Chunk`]）に分ける。範囲の種類（[`Boundary`]、[`Kind`]、[`ModelMember`]）も、ここが言う。

use hozo_common::generated::Range;

use crate::cursor::Cursor;
use crate::generated::Token;
use crate::lexeme::{lexeme, Lexeme};

/// 範囲一つ: 宣言か、本体（`{` と、対の `}` の間）の中の要素（フィールド、ケース、文、アームなど）。
///
/// - 本体になるのは、宣言の本体、その場で書く model（`ModelBody`）、配線のブロック（`Block`、`ArmBlock`、`CatchBlock`）、
///   `match`、`CatchArms`、`disjoint` のアームの並び。
/// - レコードリテラルの `{` と `}` は、先端の字句。レコードリテラルがあるのは、配線の文とアームの、値の位置だけ。宣言の先端の
///   `{` は、いつも、本体の始まり（`fn f(): M?? { … }` の `??` の後ろの `{` も）。
/// - `try` の文は、二つの範囲になる: `try` とそのブロック、`catch` と丸括弧とそのブロック。文の終わりの `;` は、後ろの範囲の終端。
#[derive(Debug, Clone)]
pub(crate) struct Chunk {
    /// 修飾: 先端の前の、説明のコメント、デコレータの適用、`export`
    pub(crate) modifiers: Cursor,
    /// 先端: 頭の語から、本体の `{` まで。本体がなければ、終端の前まで
    pub(crate) head: Cursor,
    /// 本体: `{` と、対の `}` の間の要素。要素ごとに、範囲一つ。本体がなければ、空。本体を持つ範囲の先端は、`{` で終わる
    pub(crate) body: Vec<Chunk>,
    /// 終端: 本体を閉じる `}` と、文の終わりの `;`
    pub(crate) tail: Cursor,
    /// 範囲の位置（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ8` の「範囲」）
    pub(crate) range: Range,
}

/// 字句の並びの頭が、どんな境目か。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Boundary {
    /// 名前空間の始まり
    Namespace,
    /// 範囲の始まり
    Start,
    /// 範囲の続き: 対のない `}` と、`;`
    Inside,
}

/// 宣言の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Model,
    Scalar,
    AmbientScalar,
    Union,
    State,
    Ambient,
    Op,
    Read,
    Effect,
    Exception,
    Classify,
    Decorator,
    Bind,
    /// どの種類の頭の語でもない
    Unknown,
}

/// model の本体の、要素の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ModelMember {
    Override,
    Index,
    Field,
}

fn is(token: &Token, text: &str) -> bool {
    token.text == text
}

fn text_at(tokens: &[Token], at: usize) -> &str {
    tokens.get(at).map_or("", |token| token.text.as_str())
}

/// `tokens[open]` の `(` と対の `)` の位置。`;`、`{`、`}` より前に対がなければ `None`。
fn closing_paren(tokens: &[Token], open: usize) -> Option<usize> {
    let mut depth = 0;
    for (at, token) in tokens.iter().enumerate().skip(open) {
        match token.text.as_str() {
            "(" => depth += 1,
            ")" => {
                depth -= 1;
                if depth == 0 {
                    return Some(at);
                }
            }
            ";" | "{" | "}" => return None,
            _ => {}
        }
    }
    None
}

/// `tokens[from]` から並ぶ修飾（説明のコメント、デコレータの適用、`export`）の、後ろの位置。順序は、確かめない。
///
/// - デコレータの適用は、`@`、名前の字句、丸括弧で囲んだ引数。
/// - 後ろが `:` の `export` は、フィールドの名前（`FieldName`）なので、修飾でない。
pub(crate) fn skip_modifiers(tokens: &[Token], from: usize) -> usize {
    let mut at = from;
    while let Some(token) = tokens.get(at) {
        if is(token, "@") {
            at += 1;
            let named = tokens.get(at).is_some_and(|name| {
                matches!(
                    lexeme(&name.text),
                    Lexeme::Ident | Lexeme::Word | Lexeme::Name
                )
            });
            at += usize::from(named);
            if text_at(tokens, at) == "(" {
                at = closing_paren(tokens, at).map_or(at, |close| close + 1);
            }
        } else if lexeme(&token.text) == Lexeme::DocComment
            || (is(token, "export") && text_at(tokens, at + 1) != ":")
        {
            at += 1;
        } else {
            break;
        }
    }
    at
}

/// 字句の並び `tokens` の頭の、境目。
///
/// - `Namespace`: 修飾（[`skip_modifiers`]）の後ろが `namespace`。位置が、宣言の始まる位置かは、見ない: 字句の並びの頭が、
///   宣言の始まる位置であることを、前提にする。
/// - `Inside`: 先頭が、`;` か `}`。字句がなくても、ここ。
/// - `Start`: ほか。
pub(crate) fn boundary(tokens: &[Token]) -> Boundary {
    if text_at(tokens, skip_modifiers(tokens, 0)) == "namespace" {
        return Boundary::Namespace;
    }
    match text_at(tokens, 0) {
        "" | ";" | "}" => Boundary::Inside,
        _ => Boundary::Start,
    }
}

// ---- 範囲 ----

/// 字句の並び一つ（名前空間の直下のコード）を、範囲に分ける。
struct Splitter<'a> {
    code: &'a Cursor,
    tokens: &'a [Token],
}

impl Splitter<'_> {
    fn cursor(&self, from: usize, to: usize) -> Cursor {
        self.code.part(from, to)
    }

    /// `tokens[at]` の `{` が、レコードリテラルの始まりか。`head` は、先端の頭の位置。
    ///
    /// レコードリテラルになるのは、値の来る位置: `=`、`return`、`collect`、`??` の後ろ。`=>` の後ろは、次の字句が `}` か、
    /// 名前の後ろが `:`、`,`、`}` のとき（`main/spec/grammar.hozo`「配線」の、アームの本体の読み分け）。
    fn opens_record(&self, at: usize, head: usize) -> bool {
        if at == head {
            return false;
        }
        match text_at(self.tokens, at - 1) {
            "=" | "return" | "collect" | "??" => true,
            "=>" => {
                let key = text_at(self.tokens, at + 1);
                let named = matches!(lexeme(key), Lexeme::Ident | Lexeme::Word);
                key == "}" || (named && matches!(text_at(self.tokens, at + 2), ":" | "," | "}"))
            }
            _ => false,
        }
    }

    /// `from` の字句 `first` から始まる範囲一つ。戻り値は、範囲と、その後ろの位置。`first` は、本体を閉じる `}` ではなく、
    /// 範囲は、`first` を持つ（どの範囲も、字句を一つ以上持つ）。
    ///
    /// - 先端は、`;` の前か、本体を開く `{` まで。丸括弧と角括弧の中の `{` と、[`Splitter::opens_record`] の `{` は、
    ///   レコードリテラルで、対の `}` までが、先端（間の `;` も）。
    /// - 丸括弧と角括弧の外で、いちばん外のレコードリテラルを閉じた `}` の、次の字句が、`;` でも `??` でもなければ、範囲は、
    ///   その `}` で終わる（レコードリテラルで終わる文は、`;` を省ける）。
    /// - 宣言（`declaration` が真）の先端では、丸括弧と角括弧の外の `{` は、いつも、本体の始まり（`Chunk` の決まり）。
    /// - 終端は、本体を閉じる `}` と、続く `;`。
    fn chunk(&self, from: usize, first: &Token, declaration: bool) -> (Chunk, usize) {
        let head = skip_modifiers(self.tokens, from);
        let mut at = head;
        let (mut brackets, mut records) = (0usize, 0usize);
        let mut opened = false;
        while let Some(token) = self.tokens.get(at) {
            match token.text.as_str() {
                ";" if records == 0 => break,
                "{" if brackets > 0
                    || records > 0
                    || (!declaration && self.opens_record(at, head)) =>
                {
                    records += 1
                }
                "{" => {
                    opened = true;
                    at += 1;
                    break;
                }
                "}" if records > 0 => {
                    records -= 1;
                    let goes_on = matches!(text_at(self.tokens, at + 1), ";" | "??");
                    if records == 0 && brackets == 0 && !goes_on {
                        at += 1;
                        break;
                    }
                }
                "}" => break,
                "(" | "[" => brackets += 1,
                ")" | "]" => brackets = brackets.saturating_sub(1),
                _ => {}
            }
            at += 1;
        }
        let (body, tail) = if opened {
            self.body(at)
        } else {
            (Vec::new(), at)
        };
        let mut next = tail + usize::from(opened && tail < self.tokens.len());
        while text_at(self.tokens, next) == ";" {
            next += 1;
        }
        // 範囲は、`first` と、その後ろの、`next` の前までの字句
        let last = self.tokens[..next].iter().skip(from + 1).next_back();
        let chunk = Chunk {
            range: Range {
                start: first.range.start.clone(),
                end: last.unwrap_or(first).range.end.clone(),
            },
            modifiers: self.cursor(from, head),
            head: self.cursor(head, at),
            body,
            tail: self.cursor(tail, next),
        };
        (chunk, next)
    }

    /// `from` から、本体を閉じる `}` の前までの要素。戻り値は、要素の範囲と、`}` の位置（閉じなければ、字句の数）。
    fn body(&self, from: usize) -> (Vec<Chunk>, usize) {
        let mut elements = Vec::new();
        let mut at = from;
        while let Some(first) = self.tokens.get(at).filter(|token| !is(token, "}")) {
            let (element, next) = self.chunk(at, first, false);
            elements.push(element);
            at = next;
        }
        (elements, at)
    }

    /// 並びの全部を、範囲に分ける。範囲の続きの字句（[`Boundary::Inside`]: 対のない `}` と、その後ろの `;`）は、
    /// 前の範囲の終端に入れる。前に範囲がなければ、その字句から、範囲を始める。
    fn all(&self) -> Vec<Chunk> {
        let mut chunks: Vec<Chunk> = Vec::new();
        let mut at = 0;
        while let Some(token) = self.tokens.get(at) {
            let inside = boundary(&self.tokens[at..]) == Boundary::Inside;
            match chunks.last_mut() {
                Some(last) if inside => {
                    last.tail = last.tail.extended(1);
                    last.range.end = token.range.end.clone();
                    at += 1;
                }
                _ if is(token, "}") => {
                    chunks.push(Chunk {
                        range: token.range.clone(),
                        modifiers: self.cursor(at, at),
                        head: self.cursor(at, at + 1),
                        body: Vec::new(),
                        tail: self.cursor(at + 1, at + 1),
                    });
                    at += 1;
                }
                _ => {
                    let (chunk, next) = self.chunk(at, token, true);
                    chunks.push(chunk);
                    at = next;
                }
            }
        }
        chunks
    }
}

/// 名前空間の直下のコード `code` を、範囲に分ける。
pub(crate) fn chunks(code: &Cursor) -> Vec<Chunk> {
    let splitter = Splitter {
        code,
        tokens: code.rest(),
    };
    splitter.all()
}

// ---- 範囲の分類 ----

/// 宣言 `declaration` の種類: 先端の頭の語（`ambient` は、次の字句も）。頭の語が `implicit` なら、次の字句が `fn`、`read`、
/// `effect`、`decorator` のときだけ、その種類。
pub(crate) fn kind(declaration: &Chunk) -> Kind {
    let head = declaration.head.rest();
    if text_at(head, 0) == "implicit" {
        return match text_at(head, 1) {
            "fn" => Kind::Op,
            "read" => Kind::Read,
            "effect" => Kind::Effect,
            "decorator" => Kind::Decorator,
            _ => Kind::Unknown,
        };
    }
    match text_at(head, 0) {
        "model" => Kind::Model,
        "scalar" => Kind::Scalar,
        "union" => Kind::Union,
        "state" => Kind::State,
        "ambient" if text_at(head, 1) == "scalar" => Kind::AmbientScalar,
        "ambient" => Kind::Ambient,
        "fn" => Kind::Op,
        "read" => Kind::Read,
        "effect" => Kind::Effect,
        "exception" => Kind::Exception,
        "classify" => Kind::Classify,
        "decorator" => Kind::Decorator,
        "bind" => Kind::Bind,
        _ => Kind::Unknown,
    }
}

/// model の本体の要素 `chunk` の種類。
pub(crate) fn model_member(chunk: &Chunk) -> ModelMember {
    let head = chunk.head.rest();
    match text_at(head, 0) {
        "override" if text_at(head, 1) != ":" => ModelMember::Override,
        "[" => ModelMember::Index,
        _ => ModelMember::Field,
    }
}

/// 範囲の、最初の字句: 修飾、先端、終端の順に探す。字句を持たない範囲では、先端の、並びの終わりを表す字句。
pub(crate) fn first_token(chunk: &Chunk) -> &Token {
    chunk
        .modifiers
        .rest()
        .first()
        .or(chunk.head.rest().first())
        .or(chunk.tail.rest().first())
        .unwrap_or(chunk.head.end())
}
