#![allow(dead_code)]

use super::*;

/// 木が持つ `range` 一つ: 種類、範囲、その木の中に書いた字句（`Shown.tokens` の、どこからどこまでか）。
pub(super) struct Ranged {
    pub(super) kind: &'static str,
    pub(super) range: Range,
    pub(super) from: usize,
    pub(super) to: usize,
}

/// 位置 `at` の、`source` の中の、バイトのオフセット。列は、コードポイントで数える。
pub(super) fn offset_of(source: &str, at: &Position) -> usize {
    let line = usize::try_from(at.line).unwrap() - 1;
    let col = usize::try_from(at.col).unwrap() - 1;
    let start: usize = source.split('\n').take(line).map(|l| l.len() + 1).sum();
    let rest = &source[start..];
    start + rest.char_indices().nth(col).map_or(rest.len(), |(i, _)| i)
}

impl Shown {
    pub(super) fn put(&mut self, text: &str) {
        self.text.push_str(text);
    }

    pub(super) fn token(&mut self, token: &Token) {
        self.text.push_str(&token.text);
        self.tokens.push(token.clone());
    }

    /// 字句の並びを、`separator` で区切って書く。
    pub(super) fn tokens(&mut self, tokens: &[Token], separator: &str) {
        for (i, token) in tokens.iter().enumerate() {
            if i > 0 {
                self.put(separator);
            }
            self.token(token);
        }
    }

    /// 要素の並びを、`separator` で区切って書く。
    pub(super) fn each<T>(&mut self, items: &[T], separator: &str, show: impl Fn(&mut Shown, &T)) {
        for (i, item) in items.iter().enumerate() {
            if i > 0 {
                self.put(separator);
            }
            show(self, item);
        }
    }

    /// 書いた字句が、どれも、`source` の、その位置にある文字で、書いた順に、前から後ろへ並ぶことを確かめる。核の印は、
    /// 核の印どうしで、並びを確かめる。
    ///
    /// `unread` の字句は、位置だけを確かめる。`range` は、その木の中に書いた字句を、どれも含むことを確かめる
    /// （どこからどこまでかは、[`Shown::ranges`] で比べる）。
    pub fn assert_in(&self, source: &str) {
        self.assert_ordered(&self.tokens, source);
        self.assert_ordered(&self.marks, source);
        for token in &self.unread {
            self.assert_ordered(std::slice::from_ref(token), source);
        }
        for ranged in &self.ranges {
            let start = offset_of(source, &ranged.range.start);
            let end = offset_of(source, &ranged.range.end);
            assert!(
                start <= end,
                "the range of {} ends before it starts\ntree: {}",
                ranged.kind,
                self.text
            );
            for token in &self.tokens[ranged.from..ranged.to] {
                let at = offset_of(source, &token.range.start);
                assert!(
                    start <= at && offset_of(source, &token.range.end) <= end,
                    "{token:?} is outside the range of its {} ({:?})\ntree: {}",
                    ranged.kind,
                    source.get(start..end),
                    self.text
                );
            }
        }
    }

    /// 木が持つ `range` を、木を書いた順に、`種類: ソースの、その範囲の文字` で返す。
    pub fn ranges(&self, source: &str) -> Vec<String> {
        self.ranges
            .iter()
            .map(|ranged| {
                let start = offset_of(source, &ranged.range.start);
                let end = offset_of(source, &ranged.range.end);
                let text = source.get(start..end).unwrap_or("<outside the source>");
                format!("{}: {text}", ranged.kind)
            })
            .collect()
    }

    /// 宣言の木が持つ `range` を、木を書いた順に、`種類: ソースの、その範囲の文字` で返す。
    pub fn spans(&self, source: &str) -> Vec<String> {
        self.spans
            .iter()
            .map(|(kind, range)| {
                let inside = |at: &Position| at.line >= 1 && at.col >= 1;
                let text = if inside(&range.start) && inside(&range.end) {
                    let start = offset_of(source, &range.start);
                    let end = offset_of(source, &range.end);
                    source.get(start..end).filter(|_| start < end)
                } else {
                    None
                };
                format!("{kind}: {}", text.unwrap_or("<outside the source>"))
            })
            .collect()
    }

    /// 宣言の木が持つ `range` を、覚える。
    pub(super) fn span(&mut self, kind: &'static str, range: &Range) {
        self.spans.push((kind, range.clone()));
    }

    /// `range` を持つ木を書く: `show` が書いた字句を、その `range` の中の字句として覚える。
    pub(super) fn ranged(
        &mut self,
        kind: &'static str,
        range: &Range,
        show: impl FnOnce(&mut Shown),
    ) {
        let at = self.ranges.len();
        self.ranges.push(Ranged {
            kind,
            range: range.clone(),
            from: self.tokens.len(),
            to: self.tokens.len(),
        });
        show(self);
        self.ranges[at].to = self.tokens.len();
    }

    /// 木に入らなかった要素の印を、` unread[字句, 字句]` と書く。空なら、書かない。
    pub(super) fn unread(&mut self, unread: &[Token]) {
        if unread.is_empty() {
            return;
        }
        let texts: Vec<&str> = unread.iter().map(|token| token.text.as_str()).collect();
        self.put(&format!(" unread[{}]", texts.join(", ")));
        self.unread.extend(unread.iter().cloned());
    }

    pub(super) fn primary(&mut self, primary: &Primary) {
        match primary {
            Primary::Path(path) => self.token(path),
            Primary::Literal(value) => {
                self.put("lit(");
                self.token(value);
                self.put(")");
            }
            Primary::None(word) => {
                self.put("kw(");
                self.token(word);
                self.put(")");
            }
            Primary::Record(record) => self.ranged("Record", &record.range, |s| {
                s.put("rec{");
                s.each(&record.fields, ", ", |s, field| {
                    s.token(&field.name);
                    if let Some(value) = &field.value {
                        s.put(": ");
                        s.atom(value);
                    }
                });
                s.put("}");
            }),
            Primary::List(list) => self.ranged("List", &list.range, |s| {
                s.put("[");
                s.each(&list.items, ", ", Shown::atom);
                s.put("]");
            }),
        }
    }

    pub(super) fn atom(&mut self, atom: &Atom) {
        self.each(&atom.terms, " ?? ", Shown::primary);
    }

    pub(super) fn call(&mut self, call: &Call) {
        for decorator in &call.decorators {
            self.decorator(decorator);
            self.put(" ");
        }
        self.ranged("Call", &call.range, |s| {
            s.token(&call.name);
            s.put("(");
            s.each(&call.args, ", ", Shown::atom);
            s.put(")");
        });
    }

    pub(super) fn throw(&mut self, throw: &Throw) {
        self.ranged("Throw", &throw.range, |s| {
            s.put("throw ");
            s.token(&throw.exception);
            if !throw.args.is_empty() {
                s.put("(");
                s.each(&throw.args, ", ", Shown::atom);
                s.put(")");
            }
        });
    }

    pub(super) fn arm_body(&mut self, body: &ArmBody) {
        match body {
            ArmBody::Call(call) => self.call(call),
            ArmBody::Atom(atom) => self.atom(atom),
            ArmBody::Throw(throw) => self.throw(throw),
            ArmBody::Block(block) => self.body(block),
        }
    }

    pub(super) fn match_arms(&mut self, arms: &MatchArms) {
        self.put("{");
        for arm in &arms.arms {
            self.put(" ");
            self.ranged("MatchArm", &arm.range, |s| {
                s.tokens(&arm.cases, ", ");
                s.put(" => ");
                s.arm_body(&arm.body);
            });
            self.put(";");
        }
        if let Some(rest) = &arms.rest {
            self.put(" ");
            self.ranged("ElseArm", &rest.range, |s| {
                s.put("else => ");
                s.arm_body(&rest.body);
            });
            self.put(";");
        }
        self.unread(&arms.unread);
        self.put(" }");
    }

    pub(super) fn matching(&mut self, matching: &Match) {
        self.ranged("Match", &matching.range, |s| {
            s.put("match (");
            if let Some(subject) = &matching.subject {
                s.atom(subject);
                s.put(" ");
            }
            s.put("by ");
            s.token(&matching.classifier);
            s.put(") ");
            s.match_arms(&matching.body);
        });
    }

    pub(super) fn expr(&mut self, expr: &Expr) {
        match expr {
            Expr::Call(call) => self.call(call),
            Expr::Match(matching) => self.matching(matching),
            Expr::Atom(atom) => self.atom(atom),
        }
    }
}
