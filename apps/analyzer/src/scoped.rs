//! 段 1（葉 `scoped`）: ファイルごとに、字句に分け、名前空間ごとに、直下のコードを切り出す。名前空間の頭（`main/docs/grammar.md`
//! 「ファイルと宣言」の `NamespaceDecl`）と、名前空間の説明のコメントの中のタグを確かめ、違反を、順序の違反（`Misplaced`）で返す。
//!
//! - 名前空間の入れ子は、ほどく: 名前空間の中の名前空間は、別の [`Scope`] になる。ファイルの直下も、`Scope` 一つ。
//! - 頭に違反のある名前空間は、中の名前空間も含めて、切り出さない。
//! - 名前空間の始まりは、宣言の始まる位置の `namespace`（[`Boundary::Namespace`]）。宣言の途中の `namespace`
//!   （`decorator mark for namespace;`）は、始まりでない。

use std::rc::Rc;

use hozo_common::generated::SourceFile;

use crate::cursor::{Code, Cursor};
use crate::generated::{Misplaced, Token};
use crate::lexeme::{empty_token, end_before, is_qualified_name, lexeme, tokens, Lexeme};
use crate::message::misplaced;
use crate::ranges::{boundary, skip_modifiers, Boundary};
use crate::tags;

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

fn text_at(tokens: &[Token], at: usize) -> &str {
    tokens.get(at).map_or("", |token| token.text.as_str())
}

/// ファイル一つの、読んでいる途中の状態。
struct Scoper<'a> {
    tokens: &'a [Token],
    /// ファイルの終わりを表す字句
    file_end: Token,
    /// まだ直下のコードを読み終えていない名前空間のための、空の並び
    empty: Rc<Code>,
    scopes: Vec<Scope>,
    /// 名前空間のブロックの頭。`scopes[n + 1]` の頭が、`headings[n]`
    headings: Vec<Heading>,
    path: &'a str,
    violations: Vec<Misplaced>,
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
        self.scopes[slot].code = Cursor::all(&Code::new(code, end));
        at
    }

    /// `from` から始まる名前空間一つを読む。戻り値は、その後ろの位置。
    ///
    /// 頭の順序に違反があれば、違反一つを足し、その名前空間の中から作った `Scope` と違反を、捨てる。
    fn namespace(&mut self, from: usize, outer: &str) -> usize {
        let word = skip_modifiers(self.tokens, from);
        for token in &self.tokens[from..word] {
            if let Some((expected, found)) = tags::violation(token, true) {
                self.violations.push(misplaced(self.path, expected, found));
            }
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
        let label = self.tokens[name].clone();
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
            self.scopes.truncate(slot);
            self.headings.truncate(slot - 1);
            self.violations.truncate(violations);
            self.violate("}", close);
            return close;
        }
        close + 1
    }

    fn violate(&mut self, expected: &str, at: usize) {
        let found = self.tokens.get(at).unwrap_or(&self.file_end).clone();
        self.violations.push(misplaced(self.path, expected, found));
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
fn scoped_file(file: &SourceFile) -> ScopedFile {
    let (all, end) = tokens(&file.content);
    let file_end = empty_token(end);
    let empty = Code::new(Vec::new(), file_end.clone());
    let mut scoper = Scoper {
        tokens: &all,
        scopes: vec![Scope {
            name: String::new(),
            code: Cursor::all(&empty),
        }],
        empty,
        file_end,
        headings: Vec::new(),
        path: &file.path,
        violations: Vec::new(),
    };
    scoper.level(0, "", 0);
    ScopedFile {
        path: file.path.clone(),
        scopes: scoper.scopes,
        headings: scoper.headings,
        misplaced: scoper.violations,
    }
}

/// 葉 `scoped`。
pub(crate) fn scoped(files: &[SourceFile]) -> Scoped {
    Scoped {
        files: files.iter().map(scoped_file).collect(),
    }
}
