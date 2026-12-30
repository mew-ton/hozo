//! 名前空間直下の字句列を範囲（[`Chunk`]）へ分割し、種類を判定する。

use hozo_common::generated::Range;

use crate::cursor::Cursor;
use crate::generated::Token;
use crate::lexeme::{lexeme, Lexeme};

/// 宣言または本体内の要素を表す字句範囲（範囲位置は `ANALYZER_REQ8`）。
///
/// レコードリテラルの `{}` は先端に含め、宣言先端の `{` は常に本体の始まりとする。
/// `try` 文は `try` 部と `catch` 部の 2 範囲に分かれる。
#[derive(Debug, Clone)]
pub(crate) struct Chunk {
    pub(crate) modifiers: Cursor,
    pub(crate) head: Cursor,
    /// 修飾と先端を合わせた区間（呼び出しの前のデコレータの適用を、先端として読むため）。
    pub(crate) adorned: Cursor,
    /// 本体内の要素群（本体を持つ範囲の先端は `{` で終わる）。
    pub(crate) body: Vec<Chunk>,
    pub(crate) tail: Cursor,
    pub(crate) range: Range,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Boundary {
    Namespace,
    Start,
    /// 対のない `}` と `;`。
    Inside,
}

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
    Unknown,
}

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

/// 対の `)` の位置（`;` か対のない `}` の前に見つからなければ `None`。中の `{}` は引数のレコード）。
fn closing_paren(tokens: &[Token], open: usize) -> Option<usize> {
    let (mut depth, mut braces) = (0, 0);
    for (at, token) in tokens.iter().enumerate().skip(open) {
        match token.text.as_str() {
            "(" => depth += 1,
            ")" => {
                depth -= 1;
                if depth == 0 {
                    return Some(at);
                }
            }
            "{" => braces += 1,
            "}" if braces > 0 => braces -= 1,
            ";" | "}" => return None,
            _ => {}
        }
    }
    None
}

/// 先頭から並ぶ修飾の直後の位置（順序は不問。後ろが `:` の `export` はフィールド名のため修飾でない）。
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

/// 宣言先頭位置を前提に字句列の境目を判定する（修飾後が `namespace` なら `Namespace`、`;`・`}`・空なら `Inside`）。
pub(crate) fn boundary(tokens: &[Token]) -> Boundary {
    if text_at(tokens, skip_modifiers(tokens, 0)) == "namespace" {
        return Boundary::Namespace;
    }
    match text_at(tokens, 0) {
        "" | ";" | "}" => Boundary::Inside,
        _ => Boundary::Start,
    }
}

struct Splitter<'a> {
    code: &'a Cursor,
    tokens: &'a [Token],
}

impl Splitter<'_> {
    fn cursor(&self, from: usize, to: usize) -> Cursor {
        self.code.part(from, to)
    }

    /// `{` がレコードリテラルの始まりか（`=`・`return`・`collect`・`??` の後ろ、
    /// または `=>` の後ろで `{}` / `{ name: ... }` / `{ name, ... }` の形）。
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

    /// `first` から始まる範囲と次の位置（常に 1 字句以上を含む）。
    ///
    /// 括弧内または [`Splitter::opens_record`] の `{}` はレコードリテラルとして先端に含め、
    /// 宣言先端の括弧外 `{` は常に本体とする。最外レコードリテラル直後が `;`・`??` 以外なら `}` で終了する。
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
        let last = self.tokens[..next].iter().skip(from + 1).next_back();
        let chunk = Chunk {
            range: Range {
                start: first.range.start.clone(),
                end: last.unwrap_or(first).range.end.clone(),
            },
            modifiers: self.cursor(from, head),
            head: self.cursor(head, at),
            adorned: self.cursor(from, at),
            body,
            tail: self.cursor(tail, next),
        };
        (chunk, next)
    }

    /// 本体内の要素と閉じ `}` の位置（未閉鎖時は字句数）。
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

    /// 並び全体を範囲に分割する（[`Boundary::Inside`] は直前の範囲の終端へ吸収する）。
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
                        adorned: self.cursor(at, at + 1),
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

pub(crate) fn chunks(code: &Cursor) -> Vec<Chunk> {
    let splitter = Splitter {
        code,
        tokens: code.rest(),
    };
    splitter.all()
}

/// 先頭語から宣言の種類を判定する（`implicit` は後続が `fn`/`read`/`effect`/`decorator` の場合のみ）。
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

pub(crate) fn model_member(chunk: &Chunk) -> ModelMember {
    let head = chunk.head.rest();
    match text_at(head, 0) {
        "override" if text_at(head, 1) != ":" => ModelMember::Override,
        "[" => ModelMember::Index,
        _ => ModelMember::Field,
    }
}

/// 範囲の最初の字句（修飾→先端→終端の順。空範囲では先端の終端字句）。
pub(crate) fn first_token(chunk: &Chunk) -> &Token {
    chunk
        .modifiers
        .rest()
        .first()
        .or(chunk.head.rest().first())
        .or(chunk.tail.rest().first())
        .unwrap_or(chunk.head.end())
}
