//! 段 1（葉 `scoped`）: ファイルごとに、字句に分け、名前空間ごとに、直下のコードを切り出す。名前空間の頭（`main/spec/grammar.hozo`
//! 「ファイルと宣言」の `NamespaceDecl`）と、名前空間の説明のコメントを、判定の葉 `validScope` で確かめ、違反（`Misplaced`）を
//! 集める。
//!
//! - 名前空間の入れ子は、ほどく: 名前空間の中の名前空間は、別の [`Scope`] になる。ファイルの直下も、`Scope` 一つ。
//! - 頭に違反のある名前空間は、中の名前空間も含めて、切り出さない。
//! - 名前空間の始まりは、宣言の始まる位置の `namespace`（[`Boundary::Namespace`]）。宣言の途中の `namespace`
//!   （`decorator mark for namespace;`）は、始まりでない。

use std::rc::Rc;

use hozo_common::generated::SourceFile;
use hozo_runtime::Error;

use crate::cursor::{Cursor, Listing};
use crate::generated::{Misplaced, ScopedCalls, Token};
use crate::lexeme::{empty_token, end_before, lexeme, tokens, Lexeme};
use crate::ranges::{boundary, skip_modifiers, Boundary};
use crate::valid::{scope_error, Code, Unit};

/// 段 1 の結果（`spec/analyzer.hozo` の `ambient` の型 `Scoped`）: ファイルごとの、名前空間の直下のコードと、名前空間のブロック。
#[derive(Debug, Clone)]
pub struct Scoped {
    pub(crate) files: Rc<[ScopedFile]>,
}

/// ファイル一つを、段 1 で読んだもの。
#[derive(Debug)]
pub(crate) struct ScopedFile {
    pub(crate) path: String,
    /// 頭に違反のない名前空間と、ファイルの直下（いちばん前）。始まりの順
    pub(crate) scopes: Vec<Scope>,
    /// 頭に違反のない名前空間のブロックの頭。始まりの順。中身が空のブロックも、入る
    pub(crate) headings: Vec<Heading>,
    /// 名前空間の頭の違反（名前空間一つにつき、一つまで）と、名前空間の説明のコメントの中の、タグの違反（コメント一つにつき、
    /// 一つまで）。書いた順
    pub(crate) misplaced: Vec<Misplaced>,
}

/// 名前空間一つの、直下のコード。
#[derive(Debug)]
pub(crate) struct Scope {
    /// 名前空間の名前。入れ子の名前空間は、外側の名前を `.` でつないだ名前。ファイルの直下は、空
    pub(crate) name: String,
    /// 直下のコード。中の名前空間の字句は、含まない。並びの終わりの位置は、名前空間を閉じる `}`。ファイルの直下では、ファイルの
    /// 終わり
    pub(crate) code: Cursor,
}

/// 名前空間のブロック一つの頭。
#[derive(Debug, Clone)]
pub(crate) struct Heading {
    /// 名前空間の名前（`Scope.name` と同じ決まり）
    pub(crate) name: String,
    /// 外側のブロックの、名前空間の名前。ファイルの直下のブロックでは、空
    pub(crate) outer: String,
    /// ブロックに書いた名前の字句（`namespace a.b { }` の `a.b`）
    pub(crate) label: Token,
}

fn is(token: &Token, text: &str) -> bool {
    token.text == text
}

/// ファイル一つの、読んでいる途中の状態。
struct Scoper<'a> {
    calls: &'a dyn ScopedCalls,
    tokens: &'a [Token],
    /// ファイルの字句の全部
    listing: Rc<Listing>,
    /// ファイルの終わりを表す字句
    file_end: Token,
    /// まだ直下のコードを読み終えていない名前空間のための、空の並び
    empty: Rc<Listing>,
    scopes: Vec<Scope>,
    /// 名前空間のブロックの頭。`scopes[n + 1]` の頭が、`headings[n]`
    headings: Vec<Heading>,
    path: &'a str,
    violations: Vec<Misplaced>,
    /// 判定の葉を呼ぶ口が返した誤り
    error: Option<Error>,
}

impl Scoper<'_> {
    /// `from` から、名前空間一つの直下（`name` が空なら、ファイルの直下）を読み、直下のコードを、`scopes[slot]` に置く。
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
        self.scopes[slot].code = Cursor::all(&Listing::new(code, end));
        at
    }

    /// 単位 `unit` を、判定の葉 `validScope` で確かめ、違反があれば、足す。戻り値は、違反があったか。
    fn violated(&mut self, unit: Unit) -> bool {
        if self.error.is_some() {
            return false;
        }
        match self.calls.valid_scope(&Code::new(self.path, unit)) {
            Ok(found) => match scope_error(found) {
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

    /// `from` から始まる名前空間一つを読む。戻り値は、その後ろの位置。
    ///
    /// 名前空間の説明のコメントと、頭を、確かめる。頭に違反があれば、その名前空間の中は、読まない。頭の単位の字句は、修飾から、
    /// 読み飛ばす所（[`Scoper::skip_broken`]）か、`{` の来る位置の、後ろの方まで。
    fn namespace(&mut self, from: usize, outer: &str) -> usize {
        let word = skip_modifiers(self.tokens, from);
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
        });
        let close = self.level(open + 1, &full, slot);
        if close == self.tokens.len() {
            // 判定が、閉じない頭を、違反にしなかった: 中は、読まなかったことにする
            self.scopes.truncate(slot);
            self.headings.truncate(slot - 1);
            self.violations.truncate(violations);
            return close;
        }
        close + 1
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

/// ファイル一つを、段 1 で読む。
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

/// 葉 `scoped`。
pub(crate) fn scoped(calls: &dyn ScopedCalls, files: &[SourceFile]) -> Result<Scoped, Error> {
    Ok(Scoped {
        files: files
            .iter()
            .map(|file| scoped_file(calls, file))
            .collect::<Result<_, _>>()?,
    })
}
