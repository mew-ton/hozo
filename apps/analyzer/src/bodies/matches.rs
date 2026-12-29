//! match の分類、ケースの網羅、アームを写す。

use super::*;

impl Body<'_> {
    pub(super) fn classify(&self, name: &Token) -> String {
        if standard_cases(&name.text).is_some() {
            return name.text.clone();
        }
        match self.looked(name) {
            Looked::Decl(pointed)
                if matches!(pointed.sort, Sort::Classify | Sort::Raised | Sort::States) =>
            {
                if pointed.sort == Sort::States && pointed.foreign {
                    let message = format!("別の名前空間の状態の分類 {} は、読めない", pointed.name);
                    self.mistake(Rule::ResReq5, name.clone(), &message);
                }
                self.refer_whole(name.clone());
                return pointed.name;
            }
            Looked::Decl(_) => self.unaccepted(name),
            Looked::Nothing => self.unfound(name),
            Looked::Unsettled => {}
        }
        MISSING_CLASSIFY.to_string()
    }

    /// 分類 `classify` のケースの名前と、その `exceptions`（宣言の順）。
    pub(super) fn cases(&self, classify: &str) -> Vec<(String, Vec<String>)> {
        match standard_cases(classify) {
            Some(cases) => cases.map(|case| (case.to_string(), Vec::new())).to_vec(),
            None => match self.seen.get(classify) {
                Some(Seen::Classify(cases)) => cases.clone(),
                _ => Vec::new(),
            },
        }
    }

    /// アームが、分類のケースと合うかを確かめる（ANALYZER_REQ101）。
    pub(super) fn covered(&self, classifier: &Token, classify: &str, written: &tree::MatchArms) {
        if classify == MISSING_CLASSIFY {
            return;
        }
        let declared: Vec<String> = self
            .cases(classify)
            .into_iter()
            .map(|each| each.0)
            .collect();
        let mut taken: Vec<&str> = Vec::new();
        let mut extra: Vec<&str> = Vec::new();
        for case in written.arms.iter().flat_map(|arm| &arm.cases) {
            let known = declared.contains(&case.text);
            if known && !taken.contains(&case.text.as_str()) {
                taken.push(&case.text);
            } else {
                extra.push(&case.text);
            }
        }
        let left = declared
            .iter()
            .filter(|case| !taken.contains(&case.as_str()));
        let left: Vec<&str> = left.map(String::as_str).collect();
        let open = written.rest.is_none() && written.unread.is_empty();
        let mut problems = Vec::new();
        if open && !left.is_empty() {
            problems.push(format!("足りないケース: {}", left.join("、")));
        }
        if !extra.is_empty() {
            problems.push(format!(
                "分類にないか、二度目のケース: {}",
                extra.join("、")
            ));
        }
        if !problems.is_empty() {
            let message = format!(
                "match のアームが、分類 {} のケース（{}）と合わない。{}",
                classifier.text,
                declared.join("、"),
                problems.join("。")
            );
            self.mistake(Rule::MatchReq2, classifier.clone(), &message);
        }
        if let Some(rest) = written.rest.as_ref().filter(|_| left.is_empty()) {
            let at = Token {
                text: "else".to_string(),
                range: rest.range.clone(),
            };
            let message = format!(
                "else のアームが受けるケースがない: ほかのアームが、分類 {} のケースを、すべて並べている",
                classifier.text
            );
            self.mistake(Rule::MatchReq8, at, &message);
        }
    }

    /// `valued` は、値の `match` か。`to` は、その受ける側の型（文の `match` は、持たない）。
    pub(super) fn arms(
        &mut self,
        classify: &str,
        over: &Over,
        written: &tree::MatchArms,
        valued: bool,
        to: Option<&Type>,
    ) -> (Vec<MatchArm>, Vec<Part>) {
        let declared = self.cases(classify);
        let rests: Vec<&str> = match self.firsts.get(classify) {
            Some(Decl::Classify(decl)) => {
                let rests = decl.cases.iter().filter(|case| case.rest == Some(true));
                rests.map(|case| case.name.as_str()).collect()
            }
            _ => Vec::new(),
        };
        let listed: Vec<&str> = written
            .arms
            .iter()
            .flat_map(|arm| arm.cases.iter().map(|case| case.text.as_str()))
            .collect();
        let rest = declared.iter().map(|(case, _)| case.clone());
        let rest: Vec<String> = rest
            .filter(|case| !listed.contains(&case.as_str()))
            .collect();
        let named = written.arms.iter().map(|arm| {
            let cases = arm.cases.iter().map(|case| case.text.clone()).collect();
            (cases, false, &arm.body, &arm.range)
        });
        let other = written
            .rest
            .iter()
            .map(|arm| (rest.clone(), true, &arm.body, &arm.range));
        let parts: Vec<(Vec<String>, bool, &tree::ArmBody, &Range)> = named.chain(other).collect();
        let mut found = Vec::new();
        let mut bodies = Vec::new();
        for (cases, else_, body, range) in parts {
            if let Over::Caught(name) = over {
                let received = declared.iter().filter(|(case, _)| cases.contains(case));
                let exceptions = received.flat_map(|(_, exceptions)| exceptions.clone());
                self.caught.push(Caught {
                    name: name.clone(),
                    exceptions: exceptions.collect(),
                    rest: cases.iter().any(|case| rests.contains(&case.as_str())),
                    unsettled: classify == MISSING_CLASSIFY
                        || cases
                            .iter()
                            .any(|case| !declared.iter().any(|(known, _)| known == case)),
                });
            }
            let outer = self.narrowed.len();
            let mut narrowed = Vec::new();
            for (state, key, type_) in self.arm_types(classify, &cases, else_, over) {
                narrowed.push(Narrowing {
                    state,
                    type_: type_.clone(),
                });
                if let Some((root, path)) = key {
                    self.narrowed.push(Narrowed { root, path, type_ });
                }
            }
            let direct = matches!(body, tree::ArmBody::Call(_) | tree::ArmBody::Throw(_));
            self.subject = match over {
                Over::Value(Some(key), _) if direct => Some(key.clone()),
                _ => None,
            };
            let (body, arm, part) = self.arm_body(body, valued, to);
            self.subject = None;
            bodies.push(part);
            self.narrowed.truncate(outer);
            if matches!(over, Over::Caught(_)) {
                self.caught.pop();
            }
            found.push(MatchArm {
                cases,
                else_,
                body,
                narrowed,
                arm,
                span: self.span(range),
            });
        }
        (found, bodies)
    }

    /// `match` と、値の `match` の、式の型。`to` は、値の `match` を書いた位置の、受ける側の型。
    pub(super) fn matched(
        &mut self,
        written: &tree::Match,
        valued: bool,
        to: Option<&Type>,
    ) -> (Match, Option<Type>) {
        let classify = self.classify(&written.classifier);
        let caught = match &written.subject {
            Some(tree::Atom { terms }) => match terms.as_slice() {
                [tree::Primary::Path(name)] if self.local(&name.text) == Some(true) => {
                    self.refer_local(name.clone());
                    Some(name.text.clone())
                }
                _ => None,
            },
            None => None,
        };
        let (subject, over) = match (caught, &written.subject) {
            (Some(name), _) => {
                let subject = MatchSubject::Caught(CaughtSubject { name: name.clone() });
                (subject, Over::Caught(name))
            }
            (None, Some(atom)) => {
                let (atom, _) = self.put(atom, None);
                let key = self.rooting(&atom);
                let key = key.map(|(root, _, path)| (root, path.to_vec()));
                let over = Over::Value(key, self.atom_type(&atom));
                (MatchSubject::Value(ValueSubject { atom }), over)
            }
            (None, None) => (MatchSubject::Classify(ClassifyOwnedSubject {}), Over::Owned),
        };
        self.suited(
            &written.classifier,
            written.subject.as_ref(),
            &classify,
            &subject,
        );
        self.covered(&written.classifier, &classify, &written.body);
        let before = self.locals.clone();
        let judged = self.mistakes.borrow().len();
        let (mut arms, bodies) = self.arms(&classify, &over, &written.body, valued, to);
        if valued && self.uneven(&bodies, to.is_some()) {
            let at = Token {
                text: "match".to_string(),
                range: written.range.clone(),
            };
            let message = "アームの本体の型が、そろわない";
            let found = error(Rule::TypeReq8, self.file, at, message.to_string());
            self.mistakes.borrow_mut().insert(judged, found);
        }
        let type_ = if valued { self.settled(bodies) } else { None };
        // 受ける側の型がなければ、式の型が、アームの本体の、受ける側の型: 式の型が決まってから、写し直す。
        if let (None, Some(type_)) = (to, &type_) {
            // アームの中で変えた、見えている名前の型と、最初の比べる型を、戻す: 二度目に、同じ診断を、出さない。
            self.locals = before;
            self.mistakes.borrow_mut().truncate(judged);
            (arms, _) = self.arms(&classify, &over, &written.body, valued, Some(type_));
        }
        let found = Match {
            subject,
            arms,
            classify,
            span: self.span(&written.range),
        };
        (found, type_)
    }

    /// ANALYZER_REQ100: `match` の対象が、分類に合うか。
    pub(super) fn suited(
        &self,
        classifier: &Token,
        written: Option<&tree::Atom>,
        classify: &str,
        subject: &MatchSubject,
    ) {
        let standard = standard_cases(classify).is_some();
        let kind = match self.firsts.get(classify) {
            Some(Decl::Classify(decl)) => Some(&decl.subject),
            _ => None,
        };
        if !standard && kind.is_none() {
            return;
        }
        let named = || classifier.clone();
        let value = match (subject, written) {
            (MatchSubject::Caught(_), _) => {
                if !matches!(kind, Some(ClassifySubject::Exception(_))) {
                    let message = "受けた例外の match に書ける分類は、例外の分類だけ";
                    self.mistake(Rule::MatchReq7, named(), message);
                }
                return;
            }
            (MatchSubject::Value(value), Some(atom)) => Some((&value.atom, value_token(atom))),
            _ => None,
        };
        let want = match kind {
            Some(ClassifySubject::Exception(_)) => {
                let message = "例外の分類は、受けた例外の match にだけ書ける";
                return self.mistake(Rule::MatchReq7, named(), message);
            }
            Some(ClassifySubject::Type(of)) if matches!(of.type_, Type::Never(_)) => {
                let message = "対象のない分類は、match に書けない";
                return self.mistake(Rule::MatchReq7, named(), message);
            }
            Some(ClassifySubject::States(_)) => {
                if let Some((_, at)) = value {
                    let message = "状態の分類の match に、対象は書けない";
                    self.mistake(Rule::MatchReq7, at, message);
                }
                return;
            }
            Some(ClassifySubject::Type(of)) => Some(&of.type_),
            Some(ClassifySubject::Op(of)) => Some(&of.type_),
            None => None,
        };
        let Some((atom, at)) = value else {
            return self.mistake(Rule::MatchReq7, named(), "match に、対象が要る");
        };
        match want {
            Some(want) => {
                if !self.fits(&Put::Atom(atom), want, true) {
                    let message =
                        format!("match の対象が、分類 {classify} の対象の型に当てはまらない");
                    self.mistake(Rule::MatchReq6, at, &message);
                }
            }
            None => {
                let optional = classify == "nullable";
                let suits = match (atom, self.known(&Put::Atom(atom))) {
                    (Atom::None(_), _) => optional,
                    (_, Some(type_)) => match widened(&type_) {
                        Type::Array(_) => !optional,
                        Type::Optional(_) => optional,
                        _ => false,
                    },
                    (_, None) => true,
                };
                if !suits {
                    let message = format!("match の対象の型が、分類 {classify} に合わない");
                    self.mistake(Rule::MatchReq7, at, &message);
                }
            }
        }
    }

    /// アームの本体と、その値の、入るアームと、数え方。
    pub(super) fn arm_body(
        &mut self,
        body: &tree::ArmBody,
        valued: bool,
        to: Option<&Type>,
    ) -> (ArmBody, Option<ArmRef>, Part) {
        match body {
            tree::ArmBody::Call(call) => {
                let written = call;
                let (call, arm) = self.called(call, to);
                let type_ = self.call_type(&call.call);
                let part = if self.never_call(&call.call) {
                    Part::Skipped
                } else if self.valueless(&call.call) {
                    Part::Void
                } else {
                    if let Some(to) = to {
                        let at = || Token {
                            text: written.name.text.clone(),
                            range: written.range.clone(),
                        };
                        self.judged(&Put::Call(type_.clone()), to, Position::Body, &at);
                    }
                    Self::typed(type_)
                };
                (ArmBody::Call(call), arm, part)
            }
            tree::ArmBody::Atom(atom) => match atom.terms.as_slice() {
                [tree::Primary::None(_)] => {
                    let (none, _) = self.put(atom, to);
                    self.check(atom, &none, to, Position::Body);
                    (ArmBody::None(NoneBody {}), None, Part::Absent)
                }
                _ => {
                    let written = atom;
                    let (atom, arm) = self.put(atom, to);
                    self.check(written, &atom, to, Position::Body);
                    self.filled(written, &atom, to);
                    let part = self.body_part(&atom, self.atom_type(&atom));
                    (ArmBody::Atom(AtomExpr { atom }), arm, part)
                }
            },
            tree::ArmBody::Throw(throw) => (ArmBody::Throw(self.throw(throw)), None, Part::Skipped),
            tree::ArmBody::Block(block) => {
                let (statements, value) = self.block(block, valued, to);
                let (value, arm, part) = match value {
                    Some((Expr::Atom(value), arm, type_)) => {
                        let part = self.body_part(&value.atom, type_);
                        (Some(Expr::Atom(value)), arm, part)
                    }
                    Some((Expr::Call(value), arm, None)) if self.valueless(&value.call) => {
                        (Some(Expr::Call(value)), arm, Part::Void)
                    }
                    Some((value, arm, type_)) => (Some(value), arm, Self::typed(type_)),
                    None => (None, None, Part::Void),
                };
                let never = match &value {
                    Some(value) => self.never_expr(value),
                    None => self.never(&statements),
                };
                let part = if never { Part::Skipped } else { part };
                let body = BlockBody {
                    statements,
                    value,
                    never,
                };
                (ArmBody::Block(body), arm, part)
            }
        }
    }

    /// 式として書いた呼び出しと、その入るアーム。
    pub(super) fn called(
        &self,
        call: &tree::Call,
        to: Option<&Type>,
    ) -> (CallExpr, Option<ArmRef>) {
        let call = self.call(call);
        let arm = Self::arm_ref(self.slot(&Put::Call(self.call_type(&call)), to));
        (CallExpr { call }, arm)
    }
}
