use super::*;

impl Wiring<'_> {
    /// 要素の判定を求めて先端を読む。先端失敗時は本体を読み捨て、終端誤りは本体後に記録する。
    pub(super) fn headed<'a, T>(
        &mut self,
        chunk: &'a Chunk,
        of: ElementKind,
        parse: impl FnOnce(&mut Reader<'a>) -> Checked<T>,
    ) -> Option<(T, Option<ParseError>)> {
        let verdict = self.judge.judge(Unit::Element(chunk.clone(), of));
        match unit_head(chunk, parse) {
            Ok(head) => Some((head, verdict)),
            Err(_) => {
                if let Some(mistake) = verdict {
                    self.judge.record(mistake);
                }
                self.discard(chunk);
                None
            }
        }
    }

    pub(super) fn ended(&mut self, tail: Option<ParseError>) -> Option<()> {
        match tail {
            Some(mistake) => {
                self.judge.record(mistake);
                None
            }
            None => Some(()),
        }
    }

    /// ブロックの並び判定。誤りは並び外れの要素または末尾の要素不足の位置で記録する。
    pub(super) fn sequence(&mut self, owner: &Chunk, of: SequenceKind) -> Option<ParseError> {
        self.judge.judge(Unit::Sequence(owner.clone(), of))
    }

    pub(super) fn misplaced(&mut self, reported: &mut bool, pending: &mut Option<ParseError>) {
        if !*reported {
            *reported = true;
            self.flush(pending);
        }
    }

    pub(super) fn short(&mut self, pending: &mut Option<ParseError>) {
        self.flush(pending);
    }

    pub(super) fn flush(&mut self, pending: &mut Option<ParseError>) {
        if let Some(mistake) = pending.take() {
            self.judge.record(mistake);
        }
    }

    pub(super) fn discard(&mut self, chunk: &Chunk) {
        if !opens(chunk) {
            return;
        }
        match inner_of(chunk) {
            Inner::Statements => drop(self.block(chunk, false)),
            Inner::Closing => drop(self.block(chunk, true)),
            Inner::Arms => drop(self.arms(chunk)),
            Inner::Disjoint => drop(self.disjoint(chunk)),
        }
    }

    /// 文の並び（`throwable` は末尾の `throw` 文を許すブロック）。
    pub(super) fn block(&mut self, owner: &Chunk, throwable: bool) -> Block {
        let mut block = Block {
            statements: Vec::new(),
            closing: None,
            unread: Vec::new(),
            range: braces(owner),
        };
        let mut pending = self.sequence(owner, SequenceKind::Statements { throwable });
        let mut reported = false;
        let mut elements = owner.body.iter().peekable();
        while let Some(element) = elements.next() {
            let read = match head_word(element) {
                "try" => match elements.next_if(|next| head_word(next) == "catch") {
                    Some(catch) => self.try_statement(element, catch),
                    None => {
                        self.try_part(element);
                        self.misplaced(&mut reported, &mut pending);
                        None
                    }
                },
                "catch" => {
                    self.misplaced(&mut reported, &mut pending);
                    self.catch_part(element);
                    None
                }
                "throw" => {
                    let last = throwable && elements.peek().is_none();
                    if !last {
                        self.misplaced(&mut reported, &mut pending);
                    }
                    let thrown = self.throw_statement(element);
                    if last && thrown.is_some() {
                        block.closing = thrown;
                        continue;
                    }
                    None
                }
                _ => self.statement(element, ElementKind::Statement),
            };
            match read {
                Some(statement) => block.statements.push(statement),
                None => block.unread.push(first_token(element).clone()),
            }
        }
        self.flush(&mut pending);
        block
    }

    pub(super) fn throw_statement(&mut self, chunk: &Chunk) -> Option<Throw> {
        let (thrown, tail) = self.headed(chunk, ElementKind::Throw, throw)?;
        self.ended(tail)?;
        Some(thrown)
    }

    /// 単文（`try`・`catch`・`throw` 以外。`disjoint` アームでは `of` に `DisjointArm` を渡す）。
    pub(super) fn statement(&mut self, chunk: &Chunk, of: ElementKind) -> Option<Stmt> {
        let (head, tail) = self.headed(chunk, of, stmt_head)?;
        let form = match head {
            StmtHead::Done(form) => Some(*form),
            StmtHead::Match(slot, head) => {
                let (body, enough) = self.arms(chunk);
                let found = Match {
                    subject: head.subject,
                    classifier: head.classifier,
                    body,
                    range: span(&head.first, closing(chunk)),
                };
                let form = match slot {
                    Some(slot) => slot.form(Expr::Match(found)),
                    None => StmtForm::Match(found),
                };
                enough.then_some(form)
            }
            StmtHead::Disjoint => {
                let (found, enough) = self.disjoint(chunk);
                enough.then_some(StmtForm::Disjoint(found))
            }
            StmtHead::For {
                disjoint,
                variable,
                source,
            } => {
                let body = self.block(chunk, false);
                Some(StmtForm::For(For {
                    disjoint,
                    variable,
                    source,
                    body,
                }))
            }
        };
        let ended = self.ended(tail);
        let form = form?;
        ended?;
        Some(Stmt {
            form,
            range: span(first_token(chunk), last_token(chunk)),
        })
    }

    pub(super) fn try_statement(&mut self, tried: &Chunk, catch: &Chunk) -> Option<Stmt> {
        let body = self.try_part(tried);
        let handler = self.catch_part(catch);
        let body = body?;
        let (caught, handler) = handler?;
        let found = Try {
            body,
            caught,
            handler,
            catching: span(first_token(catch), closing(catch)),
        };
        Some(Stmt {
            form: StmtForm::Try(found),
            range: span(first_token(tried), last_token(catch)),
        })
    }

    /// `try` 部（`}` の後ろに `;` は不可）。
    pub(super) fn try_part(&mut self, chunk: &Chunk) -> Option<Block> {
        let ((), tail) = self.headed(chunk, ElementKind::TryPart, try_head)?;
        let body = self.block(chunk, false);
        self.ended(tail)?;
        Some(body)
    }

    pub(super) fn catch_part(&mut self, chunk: &Chunk) -> Option<(Token, Handler)> {
        let ((caught, classifier), tail) =
            self.headed(chunk, ElementKind::CatchPart, catch_head)?;
        let handler = match classifier {
            Some(classifier) => {
                let (body, enough) = self.arms(chunk);
                enough.then_some(Handler::Arms(CatchArms { classifier, body }))
            }
            None => Some(Handler::Block(self.block(chunk, true))),
        };
        let ended = self.ended(tail);
        let handler = handler?;
        ended?;
        Some((caught, handler))
    }

    /// アーム並びと 1 つ以上あるかの組（頭に誤りのある `else` も並びの 1 要素に数える）。
    pub(super) fn arms(&mut self, owner: &Chunk) -> (MatchArms, bool) {
        let mut arms = MatchArms {
            arms: Vec::new(),
            rest: None,
            unread: Vec::new(),
        };
        let mut pending = self.sequence(owner, SequenceKind::Arms);
        let mut reported = false;
        let (mut cased, mut closed) = (false, false);
        for element in &owner.body {
            let is_else = head_word(element) == "else";
            let placed = !closed && (cased || !is_else);
            if !placed {
                self.misplaced(&mut reported, &mut pending);
            }
            cased |= !is_else;
            closed |= is_else;
            match self.arm(element) {
                Some(ArmRead::Case(arm)) if placed => arms.arms.push(arm),
                Some(ArmRead::Else(arm)) if placed => arms.rest = Some(arm),
                _ => arms.unread.push(first_token(element).clone()),
            }
        }
        let enough = !owner.body.is_empty();
        if !enough {
            self.short(&mut pending);
        }
        self.flush(&mut pending);
        (arms, enough)
    }

    /// アーム一つ（末尾の `;` は省略不可）。
    pub(super) fn arm(&mut self, chunk: &Chunk) -> Option<ArmRead> {
        let (head, tail) = self.headed(chunk, ElementKind::Arm, arm_head)?;
        let body = match head.body {
            Some(body) => body,
            None => ArmBody::Block(self.block(chunk, true)),
        };
        self.ended(tail)?;
        let range = span(first_token(chunk), last_token(chunk));
        Some(match head.cases {
            Some(cases) => ArmRead::Case(MatchArm { cases, body, range }),
            None => ArmRead::Else(ElseArm { body, range }),
        })
    }

    pub(super) fn disjoint(&mut self, owner: &Chunk) -> (Disjoint, bool) {
        let mut found = Disjoint {
            arms: Vec::new(),
            unread: Vec::new(),
        };
        let mut pending = self.sequence(owner, SequenceKind::Disjoint);
        for element in &owner.body {
            match self.disjoint_arm(element) {
                Some(arm) => found.arms.push(arm),
                None => found.unread.push(first_token(element).clone()),
            }
        }
        let enough = owner.body.len() >= 2;
        if !enough {
            self.short(&mut pending);
        }
        self.flush(&mut pending);
        (found, enough)
    }

    pub(super) fn disjoint_arm(&mut self, chunk: &Chunk) -> Option<Arm> {
        match head_word(chunk) {
            "{" => {
                let ((), tail) = self.headed(chunk, ElementKind::DisjointArm, |r| r.expect("{"))?;
                let body = self.block(chunk, false);
                self.ended(tail)?;
                Some(Arm::Block(body))
            }
            "val" | "return" | "try" | "catch" | "throw" => {
                self.headed(chunk, ElementKind::DisjointArm, unarmed);
                None
            }
            _ => self
                .statement(chunk, ElementKind::DisjointArm)
                .map(Arm::Single),
        }
    }
}
