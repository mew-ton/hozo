//! 字句の並びを分ける: 名前空間ごとの直下のコード（葉 `scopes`）、宣言と要素の範囲（葉 `chunks`、`blocks`）と、範囲の種類を
//! 言う分類（`Boundary`、`Kind`、`ModelMember`、`Block`）の条件。設計は `spec/analyzer.hozo`、進め方は決定 ANALYZER_ADR2。

use crate::generated::{
    Block, Boundary, Chunk, Cursor, Declaration, Kind, ModelMember, Scope, Scoping, Token,
    Violation,
};
use crate::lexeme::{end_before, is_qualified_name, lexeme, Lexeme};
use crate::tags;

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

/// 分類 `Boundary` の条件。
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

// ---- 葉 scopes ----

/// 葉 `scopes` の、読んでいる途中の状態。
struct Scoper<'a> {
    tokens: &'a [Token],
    /// ファイルの終わりを表す字句
    file_end: Token,
    scopes: Vec<Scope>,
    violations: Vec<Violation>,
}

impl Scoper<'_> {
    /// `from` から、名前空間一つの直下（`name` が空なら、ファイルの直下）を読み、`Scope` を、`scopes[slot]` に置く。
    ///
    /// 戻り値は、名前空間を閉じる `}` の位置。閉じないまま字句が終われば、字句の数。
    fn level(&mut self, from: usize, name: &str, slot: usize) -> usize {
        let top = name.is_empty();
        let mut code = Vec::new();
        // 宣言の本体とレコードリテラルの、波括弧の深さ
        let mut depth = 0usize;
        // 宣言の始まる位置か: 直下の頭、`;` の後ろ、本体を閉じる `}` の後ろ
        let mut declaration_start = true;
        let mut at = from;
        while at < self.tokens.len() {
            if depth == 0
                && declaration_start
                && boundary(&self.tokens[at..]) == Boundary::Namespace
            {
                at = self.namespace(at, name);
                continue;
            }
            let token = &self.tokens[at];
            if depth == 0 && is(token, "}") && !top {
                break;
            }
            match token.text.as_str() {
                "{" => depth += 1,
                "}" => depth = depth.saturating_sub(1),
                _ => {}
            }
            declaration_start = depth == 0 && (is(token, ";") || is(token, "}"));
            code.push(token.clone());
            at += 1;
        }
        let end = self
            .tokens
            .get(at)
            .map_or_else(|| self.file_end.clone(), end_before);
        self.scopes[slot].code = Cursor { rest: code, end };
        at
    }

    /// `from` から始まる名前空間一つを読む。戻り値は、その後ろの位置。
    ///
    /// 頭の順序に違反があれば、違反一つを足し、その名前空間の中から作った `Scope` と違反を、捨てる。
    fn namespace(&mut self, from: usize, outer: &str) -> usize {
        let word = skip_modifiers(self.tokens, from);
        for token in &self.tokens[from..word] {
            self.violations.extend(tags::violation(token, true));
        }
        let modifier = (from..word)
            .find(|at| *at != from || lexeme(&self.tokens[*at].text) != Lexeme::DocComment);
        let name = word + 1;
        let open = word + 2;
        let head = if let Some(at) = modifier {
            Some(("namespace", at))
        } else if !self
            .tokens
            .get(name)
            .is_some_and(|t| is_qualified_name(&t.text))
        {
            Some(("名前空間の名前", name))
        } else if text_at(self.tokens, open) != "{" {
            Some(("{", open))
        } else {
            None
        };
        if let Some((expected, at)) = head {
            self.violate(expected, at);
            return self.skip_broken(word);
        }
        let full = if outer.is_empty() {
            self.tokens[name].text.clone()
        } else {
            format!("{outer}.{}", self.tokens[name].text)
        };
        let slot = self.scopes.len();
        let violations = self.violations.len();
        self.scopes.push(Scope {
            name: full.clone(),
            code: Cursor {
                rest: Vec::new(),
                end: self.file_end.clone(),
            },
        });
        let close = self.level(open + 1, &full, slot);
        if close == self.tokens.len() {
            self.scopes.truncate(slot);
            self.violations.truncate(violations);
            self.violate("}", close);
            return close;
        }
        close + 1
    }

    fn violate(&mut self, expected: &str, at: usize) {
        let found = self.tokens.get(at).unwrap_or(&self.file_end).clone();
        self.violations.push(Violation {
            expected: expected.to_string(),
            found,
        });
    }

    /// 頭に違反のある名前空間の、終わりの後ろの位置: `from` から後ろの、最初の `{` と対の `}` まで。`{` より前に `;` があれば、
    /// そこまで。`{` より前の `}` は、囲む名前空間のものなので、その前まで。どれもなければ、字句の終わり。
    fn skip_broken(&self, from: usize) -> usize {
        let mut depth = 0usize;
        for (at, token) in self.tokens.iter().enumerate().skip(from) {
            match token.text.as_str() {
                "{" => depth += 1,
                "}" if depth == 0 => return at,
                "}" if depth == 1 => return at + 1,
                "}" => depth -= 1,
                ";" if depth == 0 => return at + 1,
                _ => {}
            }
        }
        self.tokens.len()
    }
}

/// 葉 `scopes`。ファイルの終わりは、受け取った `Cursor.end`。
pub(crate) fn scopes(file: &Cursor) -> Scoping {
    let file_end = file.end.clone();
    let mut scoper = Scoper {
        tokens: &file.rest,
        scopes: vec![Scope {
            name: String::new(),
            code: Cursor {
                rest: Vec::new(),
                end: file_end.clone(),
            },
        }],
        file_end,
        violations: Vec::new(),
    };
    scoper.level(0, "", 0);
    Scoping {
        scopes: scoper.scopes,
        violations: scoper.violations,
    }
}

// ---- 葉 chunks ----

/// 字句の並び一つ（名前空間の直下のコード）を、範囲に分ける。
struct Splitter<'a> {
    tokens: &'a [Token],
    /// 並びの終わりを表す字句
    end: &'a Token,
}

impl Splitter<'_> {
    /// `at` の字句の位置にある、並びの終わりを表す字句。
    fn end_at(&self, at: usize) -> Token {
        self.tokens
            .get(at)
            .map_or_else(|| self.end.clone(), end_before)
    }

    fn cursor(&self, from: usize, to: usize) -> Cursor {
        Cursor {
            rest: self.tokens[from..to].to_vec(),
            end: self.end_at(to),
        }
    }

    /// `tokens[at]` の `{` が、レコードリテラルの始まりか。`head` は、先端の頭の位置。
    ///
    /// レコードリテラルになるのは、値の来る位置: `=`、`return`、`collect`、`??` の後ろ。`=>` の後ろは、次の字句が `}` か、
    /// 名前の後ろが `:`、`,`、`}` のとき（`main/docs/grammar.md`「配線」の、アームの本体の読み分け）。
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

    /// `from` から始まる範囲一つ。戻り値は、範囲と、その後ろの位置。
    ///
    /// - 先端は、`;` の前か、本体を開く `{` まで。丸括弧と角括弧の中の `{` と、[`Splitter::opens_record`] の `{` は、
    ///   レコードリテラルで、対の `}` までが、先端。
    /// - 宣言（`declaration` が真）の先端では、丸括弧と角括弧の外の `{` は、いつも、本体の始まり（`Chunk` の決まり）。
    /// - 終端は、本体を閉じる `}` と、続く `;`。
    fn chunk(&self, from: usize, declaration: bool) -> (Chunk, usize) {
        let head = skip_modifiers(self.tokens, from);
        let mut at = head;
        let (mut brackets, mut records) = (0usize, 0usize);
        let mut opened = false;
        while let Some(token) = self.tokens.get(at) {
            match token.text.as_str() {
                ";" => break,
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
                "}" if records > 0 => records -= 1,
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
        let chunk = Chunk {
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
        while at < self.tokens.len() && !is(&self.tokens[at], "}") {
            let (element, next) = self.chunk(at, false);
            elements.push(element);
            at = next;
        }
        (elements, at)
    }

    /// 並びの全部を、範囲に分ける。範囲の続きの字句（分類 `Boundary` の `Inside`: 対のない `}` と、その後ろの `;`）は、
    /// 前の範囲の終端に入れる。前に範囲がなければ、その字句から、範囲を始める。
    fn all(&self) -> Vec<Chunk> {
        let mut chunks: Vec<Chunk> = Vec::new();
        let mut at = 0;
        while at < self.tokens.len() {
            let inside = boundary(&self.tokens[at..]) == Boundary::Inside;
            match chunks.last_mut() {
                Some(last) if inside => {
                    last.tail.rest.push(self.tokens[at].clone());
                    at += 1;
                    last.tail.end = self.end_at(at);
                }
                _ if is(&self.tokens[at], "}") => {
                    chunks.push(Chunk {
                        modifiers: self.cursor(at, at),
                        head: self.cursor(at, at + 1),
                        body: Vec::new(),
                        tail: self.cursor(at + 1, at + 1),
                    });
                    at += 1;
                }
                _ => {
                    let (chunk, next) = self.chunk(at, true);
                    chunks.push(chunk);
                    at = next;
                }
            }
        }
        chunks
    }
}

/// 宣言の名前: 頭の語の後ろの、名前の位置の字句。名前として読めなければ `None`。
///
/// 名前の位置は、`read` と `effect` と `decorator` では、`fn` の後ろ。デコレータの名前（`DecoratorName`）は、予約語でもよい。
fn declared_name(head: &[Token]) -> Option<Token> {
    let after_fn = usize::from(text_at(head, 1) == "fn");
    let (at, reserved_ok) = match text_at(head, 0) {
        "model" | "scalar" | "union" | "state" | "ambient" | "exception" | "classify" | "bind"
        | "fn" => (1, false),
        "read" | "effect" if after_fn == 1 => (2, false),
        "decorator" => (1 + after_fn, true),
        _ => return None,
    };
    let name = head.get(at)?;
    let readable = match lexeme(&name.text) {
        Lexeme::Ident => true,
        Lexeme::Word => reserved_ok && name.text != "fn",
        _ => false,
    };
    readable.then(|| name.clone())
}

/// 葉 `chunks`。
pub(crate) fn chunks(scope: &Scope) -> Vec<Declaration> {
    let splitter = Splitter {
        tokens: &scope.code.rest,
        end: &scope.code.end,
    };
    splitter
        .all()
        .into_iter()
        .map(|chunk| Declaration {
            namespace: scope.name.clone(),
            name: declared_name(&chunk.head.rest),
            exported: chunk.modifiers.rest.iter().any(|token| is(token, "export")),
            chunk,
        })
        .collect()
}

// ---- 葉 blocks と、範囲の分類 ----

/// 範囲が、本体を持つか: 先端が `{` で終わる（`Chunk.body` の決まり）。
pub(crate) fn has_body(chunk: &Chunk) -> bool {
    chunk.head.rest.last().is_some_and(|token| is(token, "{"))
}

/// 葉 `blocks`。
pub(crate) fn blocks(owner: &Chunk) -> Vec<Chunk> {
    let mut found = Vec::new();
    collect_blocks(owner, &mut found);
    found
}

fn collect_blocks(chunk: &Chunk, found: &mut Vec<Chunk>) {
    if has_body(chunk) {
        found.push(chunk.clone());
    }
    for element in &chunk.body {
        collect_blocks(element, found);
    }
}

/// 分類 `Kind` の条件: 先端の頭の語。
pub(crate) fn kind(declaration: &Declaration) -> Kind {
    match text_at(&declaration.chunk.head.rest, 0) {
        "model" => Kind::Model,
        "scalar" => Kind::Scalar,
        "union" => Kind::Union,
        "state" => Kind::State,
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

/// 分類 `ModelMember` の条件。
pub(crate) fn model_member(chunk: &Chunk) -> ModelMember {
    let head = &chunk.head.rest;
    match text_at(head, 0) {
        "override" if text_at(head, 1) != ":" => ModelMember::Override,
        "[" => ModelMember::Index,
        _ => ModelMember::Field,
    }
}

/// 分類 `Block` の条件。上から順に、最初に当たるもの。
///
/// - `Arms`: 頭が `catch` で、先端に `by` がある。または、頭が `catch` でなく、先端に `match` がある。
/// - `Disjoint`: 先端が、`disjoint` と、すぐ後ろの `{`。
/// - `Closing`: 頭が `catch` か、先端に `=>` がある。
/// - `Statements`: ほか。
pub(crate) fn block(chunk: &Chunk) -> Block {
    let head = &chunk.head.rest;
    let has = |text: &str| head.iter().any(|token| is(token, text));
    let catching = text_at(head, 0) == "catch";
    if has(if catching { "by" } else { "match" }) {
        Block::Arms
    } else if text_at(head, 0) == "disjoint" && text_at(head, 1) == "{" {
        Block::Disjoint
    } else if catching || has("=>") {
        Block::Closing
    } else {
        Block::Statements
    }
}

/// 範囲の、最初の字句: 修飾、先端、終端の順に探す。字句を持たない範囲では、先端の、並びの終わりを表す字句。
pub(crate) fn first_token(chunk: &Chunk) -> &Token {
    chunk
        .modifiers
        .rest
        .first()
        .or(chunk.head.rest.first())
        .or(chunk.tail.rest.first())
        .unwrap_or(&chunk.head.end)
}

/// 範囲の先端の、最初の字句。先端が空なら、先端の、並びの終わりを表す字句。
pub(crate) fn first_token_of_head(chunk: &Chunk) -> &Token {
    chunk.head.rest.first().unwrap_or(&chunk.head.end)
}

/// 範囲の先端の、頭の語。先端が空なら、空。
pub(crate) fn head_word(chunk: &Chunk) -> &str {
    text_at(&chunk.head.rest, 0)
}
