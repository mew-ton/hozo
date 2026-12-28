//! 段 1（`scoped`）: 字句分割と名前空間ごとの直下コードの切り出し。
//!
//! 入れ子の名前空間は平坦化して個別の [`Scope`] とし、頭に違反のある名前空間は中身ごとスキップする。

use std::rc::Rc;

use hozo_common::generated::{Range, SourceFile};
use hozo_runtime::Error;

use crate::cursor::{Cursor, Listing};
use crate::generated::{ParseError, ScopedCalls, Token};
use crate::lexeme::{empty_token, end_before, lexeme, tokens, Lexeme};
use crate::ranges::{boundary, skip_modifiers, Boundary};
use crate::valid::{first, Code, Unit};

/// 段 1 の結果（`Scoped`）。
#[derive(Debug, Clone)]
pub struct Scoped {
    pub(crate) files: Rc<[ScopedFile]>,
}

#[derive(Debug)]
pub(crate) struct ScopedFile {
    pub(crate) path: String,
    /// 頭に違反のない名前空間とファイル直下（先頭）。
    pub(crate) scopes: Vec<Scope>,
    /// 頭に違反のない名前空間ブロックの頭（空ブロック含む）。
    pub(crate) headings: Vec<Heading>,
    /// 名前空間の頭および説明コメントのタグ違反（各 1 件まで、書いた順）。
    pub(crate) misplaced: Vec<ParseError>,
}

#[derive(Debug)]
pub(crate) struct Scope {
    /// 名前空間名（入れ子は `.` 連結、ファイル直下は空）。
    pub(crate) name: String,
    /// 直下のコード（内側名前空間を除く。終端は閉じ `}` またはファイル終端）。
    pub(crate) code: Cursor,
}

#[derive(Debug, Clone)]
pub(crate) struct Heading {
    pub(crate) name: String,
    /// 外側ブロックの名前空間名（ファイル直下では空）。
    pub(crate) outer: String,
    /// ブロックに書いた名前の字句。
    pub(crate) label: Token,
    /// ブロックの前の説明コメント。
    pub(crate) doc: Option<Token>,
    /// ブロックの最初の字句から、閉じ `}` まで。
    pub(crate) range: Range,
}

fn is(token: &Token, text: &str) -> bool {
    token.text == text
}

struct Scoper<'a> {
    calls: &'a dyn ScopedCalls,
    tokens: &'a [Token],
    listing: Rc<Listing>,
    file_end: Token,
    /// 読み取り途中の名前空間スロット用の空の並び。
    empty: Rc<Listing>,
    scopes: Vec<Scope>,
    /// `scopes[n + 1]` に対応する名前空間ブロックの頭。
    headings: Vec<Heading>,
    path: &'a str,
    violations: Vec<ParseError>,
    error: Option<Error>,
}

impl Scoper<'_> {
    /// 名前空間一つの直下を読み `scopes[slot]` に格納し、閉じ `}` の位置（未閉鎖時は字句数）を返す。
    fn level(&mut self, from: usize, name: &str, slot: usize) -> usize {
        let top = name.is_empty();
        let mut code = Vec::new();
        // 宣言本体とレコードリテラルの波括弧深さ。
        let mut depth = 0usize;
        // 宣言の開始位置か（直下先頭・`;` 後・本体閉じ `}` 後）。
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
        self.scopes[slot].code = Cursor::all(&Listing::new(code, end));
        at
    }

    fn violated(&mut self, unit: Unit) -> bool {
        if self.error.is_some() {
            return false;
        }
        match self.calls.valid_scope(&Code::new(self.path, unit)) {
            Ok(found) => match first(found) {
                Some(violation) => {
                    self.violations.push(violation);
                    true
                }
                None => false,
            },
            Err(error) => {
                self.error = Some(error);
                false
            }
        }
    }

    /// 名前空間一つを読み、後続位置を返す。
    /// 頭に違反があれば中身は読まず、判定単位はスキップ先と `{` 位置の後ろ側までとする。
    fn namespace(&mut self, from: usize, outer: &str) -> usize {
        let word = skip_modifiers(self.tokens, from);
        let doc = self.tokens[from..word]
            .iter()
            .find(|token| lexeme(&token.text) == Lexeme::DocComment)
            .cloned();
        for token in &self.tokens[from..word] {
            if lexeme(&token.text) == Lexeme::DocComment {
                self.violated(Unit::Comment {
                    comment: token.clone(),
                    plain: true,
                });
            }
        }
        let broken = self.skip_broken(word);
        let to = broken.max(word + 3).min(self.tokens.len());
        let head = Cursor::all(&self.listing).part(from, to);
        if self.violated(Unit::NamespaceHead(head)) {
            return broken;
        }
        let name = word + 1;
        let open = word + 2;
        let Some(label) = self.tokens.get(name).cloned() else {
            return broken;
        };
        let full = if outer.is_empty() {
            label.text.clone()
        } else {
            format!("{outer}.{}", label.text)
        };
        let slot = self.scopes.len();
        let violations = self.violations.len();
        self.scopes.push(Scope {
            name: full.clone(),
            code: Cursor::all(&self.empty),
        });
        self.headings.push(Heading {
            name: full.clone(),
            outer: outer.to_string(),
            label,
            doc,
            range: self.tokens[from].range.clone(),
        });
        let close = self.level(open + 1, &full, slot);
        if close == self.tokens.len() {
            // 判定が未閉鎖の頭を違反としなかった場合は中身を破棄する。
            self.scopes.truncate(slot);
            self.headings.truncate(slot - 1);
            self.violations.truncate(violations);
            return close;
        }
        self.headings[slot - 1].range.end = self.tokens[close].range.end.clone();
        close + 1
    }

    /// 頭に違反のある名前空間のスキップ先（最初の `{}` の後ろ、手前の `;`、または外側 `}` の手前）。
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

fn scoped_file(calls: &dyn ScopedCalls, file: &SourceFile) -> Result<ScopedFile, Error> {
    let (all, end) = tokens(&file.content);
    let file_end = empty_token(end);
    let empty = Listing::new(Vec::new(), file_end.clone());
    let listing = Listing::new(all.clone(), file_end.clone());
    let mut scoper = Scoper {
        calls,
        tokens: &all,
        listing,
        scopes: vec![Scope {
            name: String::new(),
            code: Cursor::all(&empty),
        }],
        empty,
        file_end,
        headings: Vec::new(),
        path: &file.path,
        violations: Vec::new(),
        error: None,
    };
    scoper.level(0, "", 0);
    if let Some(error) = scoper.error {
        return Err(error);
    }
    Ok(ScopedFile {
        path: file.path.clone(),
        scopes: scoper.scopes,
        headings: scoper.headings,
        misplaced: scoper.violations,
    })
}

pub(crate) fn scoped(calls: &dyn ScopedCalls, files: &[SourceFile]) -> Result<Scoped, Error> {
    Ok(Scoped {
        files: files
            .iter()
            .map(|file| scoped_file(calls, file))
            .collect::<Result<_, _>>()?,
    })
}
