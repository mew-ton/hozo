//! 値を受ける側の型に当てはめ、当てはまらない誤りを見つける。

use super::*;

impl Body<'_> {
    pub(crate) fn mistake(&self, rule: Rule, at: Token, message: &str) {
        let found = error(rule, self.file, at, message.to_string());
        self.mistakes.borrow_mut().push(found);
    }

    /// 受ける側の型 `to` の位置 `position` に書いた `put` の、型の誤り。返すのは、中を確かめるか。
    pub(crate) fn judged(
        &self,
        put: &Put<'_>,
        to: &Type,
        position: Position,
        at: &dyn Fn() -> Token,
    ) -> bool {
        if missing(to) {
            return false;
        }
        if self.fitting(put, Some(to)).len() > 1 {
            // 代わりの型には、どの値も当てはまるので、アームが二つ以上に見える
            if self.unsure(to, &mut Vec::new()) {
                return false;
            }
            let message = "値が、union の二つ以上のアームに当てはまる";
            self.mistake(Rule::TypeReq19, at(), message);
            return false;
        }
        if self.fits(put, to, true) {
            return true;
        }
        if matches!(put, Put::Atom(Atom::Record(_))) && self.model(to).is_some() {
            return true;
        }
        let scalar = match bare(to) {
            Type::Ref(pointed) => matches!(self.firsts.get(&pointed.target), Some(Decl::Scalar(_))),
            _ => false,
        };
        let plain = matches!(self.known(put), Some(Type::Core(_) | Type::Literal(_)));
        match position {
            Position::Subject => {
                let message = "アームの中の型の値が、引数の型に当てはまらない";
                self.mistake(Rule::MatchReq4, at(), message);
            }
            Position::Return => {
                let message = "`return` の式が、返す型に当てはまらない";
                self.mistake(Rule::TypeReq3, at(), message);
            }
            Position::Arg | Position::Body if scalar && plain => {
                let message = "scalar の位置に、scalar でない型の値を書いている";
                self.mistake(Rule::TypeReq1, at(), message);
            }
            Position::Entry => {
                let message = "式が、入れる先の型に当てはまらない";
                self.mistake(Rule::TypeReq16, at(), message);
            }
            Position::Fallback => {
                let message = "`??` の右が、左の型に当てはまらない";
                self.mistake(Rule::TypeReq22, at(), message);
            }
            Position::Body => {
                let message = "アームの本体が、受ける側の型に当てはまらない";
                self.mistake(Rule::TypeReq8, at(), message);
            }
            Position::Arg => {
                let message = "値が、受ける側の型に当てはまらない";
                self.mistake(Rule::TypeReq4, at(), message);
            }
        }
        false
    }

    /// 型 `to` の位置に置いた値 `atom` の、欠けている道を、`found` に足す。`path` は、その値までの道。
    pub(super) fn lacking(
        &self,
        atom: &Atom,
        to: &Type,
        path: &[String],
        bound: &[BoundPosition],
        found: &mut Vec<String>,
    ) {
        let target = match self.slot(&Put::Atom(atom), Some(to)) {
            Some((_, arm)) => &arm.type_,
            None => to,
        };
        match atom {
            Atom::Record(record) => {
                self.lacking_fields(&record.fields, target, path, bound, found);
            }
            Atom::List(list) => {
                let Type::Array(inner) = bare(target) else {
                    return;
                };
                for (at, item) in list.items.iter().enumerate() {
                    let mut path = path.to_vec();
                    if let Some(last) = path.last_mut() {
                        last.push_str(&format!("[{at}]"));
                    }
                    self.lacking(&item.value, &inner.of, &path, bound, found);
                }
            }
            _ => {}
        }
    }

    /// 型 `to` の model の、項目 `given` を書いたレコードの、欠けている道を、`found` に足す。
    pub(super) fn lacking_fields(
        &self,
        given: &[RecordField],
        to: &Type,
        path: &[String],
        bound: &[BoundPosition],
        found: &mut Vec<String>,
    ) {
        let Some(model) = self.model(to) else {
            return;
        };
        for field in &model.fields {
            let mut path = path.to_vec();
            path.push(field.name.clone());
            match given.iter().find(|each| each.name == field.name) {
                Some(given) => self.lacking(&given.value, &field.type_, &path, bound, found),
                None => self.unwritten(&field.type_, &path, bound, found),
            }
        }
    }

    /// 書いていない、型 `to` の引数か項目の、欠けている道を、`found` に足す。中を `bind` が埋める、省略可能なものは、
    /// 配線が値を作るので、空のレコードとして見る。
    pub(super) fn unwritten(
        &self,
        to: &Type,
        path: &[String],
        bound: &[BoundPosition],
        found: &mut Vec<String>,
    ) {
        if bound.iter().any(|position| position.path == path) || missing(to) {
            return;
        }
        if !matches!(to, Type::Optional(_)) {
            found.push(path.join("."));
        } else if bound.iter().any(|position| position.path.starts_with(path)) {
            self.lacking_fields(&[], to, path, bound, found);
        }
    }

    /// 呼び出しの引数の外の値 `written`（IR は `atom`）の中の、最も外のレコードごとの、BIND_REQ4。
    pub(super) fn filled(&self, written: &tree::Atom, atom: &Atom, to: Option<&Type>) {
        let Some(to) = to else { return };
        match (written.terms.as_slice(), atom) {
            ([tree::Primary::Record(_)], Atom::Record(_)) => {
                let mut found = Vec::new();
                self.lacking(atom, to, &[], &[], &mut found);
                if !found.is_empty() {
                    let message = format!("レコードの、必須の項目 {} が、ない", found.join("、"));
                    self.mistake(Rule::BindReq4, value_token(written), &message);
                }
            }
            ([tree::Primary::List(written)], Atom::List(list)) => {
                let target = match self.slot(&Put::Atom(atom), Some(to)) {
                    Some((_, arm)) => &arm.type_,
                    None => to,
                };
                let Type::Array(inner) = bare(target) else {
                    return;
                };
                for (written, item) in written.items.iter().zip(&list.items) {
                    self.filled(written, &item.value, Some(&inner.of));
                }
            }
            _ => {}
        }
    }

    /// 相手の引数 `params`（型は `taken`）のうち、`args` でも `bound` でも埋まっていないものの、BIND_REQ4。
    pub(super) fn unfilled(
        &self,
        params: &[String],
        taken: &dyn Fn(&str) -> Option<Type>,
        args: &[CallArg],
        bound: &[BoundPosition],
        at: Token,
    ) {
        let mut found = Vec::new();
        for param in params {
            let Some(type_) = taken(param) else { continue };
            let path = [param.clone()];
            match args.iter().find(|arg| &arg.param == param) {
                Some(arg) => self.lacking(&arg.value, &type_, &path, bound, &mut found),
                None => self.unwritten(&type_, &path, bound, &mut found),
            }
        }
        if !found.is_empty() {
            let message = format!(
                "必須の入力 {} が、明示でも `bind` でも、埋まっていない",
                found.join("、")
            );
            self.mistake(Rule::BindReq4, at, &message);
        }
    }

    /// 受ける側の型 `to` の位置 `position` に書いた値 `written`（IR は `atom`）と、その中の、型の誤り。
    pub(super) fn check(
        &self,
        written: &tree::Atom,
        atom: &Atom,
        to: Option<&Type>,
        position: Position,
    ) {
        let Some(to) = to else { return };
        let put = Put::Atom(atom);
        if !self.judged(&put, to, position, &|| value_token(written)) {
            return;
        }
        let target = match self.slot(&put, Some(to)) {
            Some((_, arm)) => &arm.type_,
            None => to,
        };
        match (written.terms.as_slice(), atom) {
            ([tree::Primary::Record(written)], Atom::Record(record)) => {
                let Some(model) = self.model(target) else {
                    return;
                };
                let fields = written.fields.iter().zip(&record.fields);
                for (at, (written, field)) in fields.enumerate() {
                    let name = &field.name;
                    let earlier = record.fields[..at].iter().any(|each| &each.name == name);
                    let found = model.fields.iter().find(|each| &each.name == name);
                    match (earlier, found, &written.value) {
                        (true, ..) => {
                            let message = format!("項目 `{name}` を、二度書いている");
                            self.mistake(Rule::TypeReq6, written.name.clone(), &message);
                        }
                        (false, None, _) if self.open(model) => {}
                        (false, None, _) => {
                            let message =
                                format!("model `{}` に、項目 `{name}` がない", model.name);
                            self.mistake(Rule::TypeReq5, written.name.clone(), &message);
                        }
                        (false, Some(found), Some(value)) => {
                            self.check(value, &field.value, Some(&found.type_), Position::Arg);
                        }
                        (false, Some(found), None) => {
                            let at = || written.name.clone();
                            let put = Put::Atom(&field.value);
                            self.judged(&put, &found.type_, Position::Arg, &at);
                        }
                    }
                }
            }
            ([tree::Primary::List(written)], Atom::List(list)) => {
                let Type::Array(inner) = bare(target) else {
                    return;
                };
                for (written, item) in written.items.iter().zip(&list.items) {
                    self.check(written, &item.value, Some(&inner.of), Position::Arg);
                }
            }
            _ => {}
        }
    }

    /// `put` が、型 `to` に当てはまるか。`nested` は、`to` の union のアームに、入れてよいか: アームの型そのものに
    /// 当てはめるときだけ、偽（union の中の union へは、`ArmRef` 一つで、入り方を書けない）。
    pub(crate) fn fits(&self, put: &Put<'_>, to: &Type, nested: bool) -> bool {
        if missing(to) {
            return true;
        }
        let entering = || nested && self.slot(put, Some(to)).is_some();
        match put {
            Put::Atom(Atom::None(_)) => matches!(to, Type::Optional(_)),
            Put::Atom(Atom::Record(record)) => match self.model(to) {
                Some(model) => record.fields.iter().all(|field| {
                    let found = model.fields.iter().find(|each| each.name == field.name);
                    match found {
                        Some(found) => self.fits(&Put::Atom(&field.value), &found.type_, true),
                        None => self.open(model),
                    }
                }),
                None => entering(),
            },
            Put::Atom(Atom::List(list)) => match bare(to) {
                Type::Array(inner) => list
                    .items
                    .iter()
                    .all(|item| self.fits(&Put::Atom(&item.value), &inner.of, true)),
                _ => entering(),
            },
            _ => match self.known(put) {
                // union の中の union へは、入らない: アームの型が union なら、等しい型の値だけが、当てはまる。
                Some(type_) if !nested && self.united(to) => {
                    same(widened(&type_), to) || same(widened(&type_), bare(to))
                }
                Some(type_) => self.subset(&type_, to) || entering(),
                None => true,
            },
        }
    }

    pub(super) fn arm_ref(found: Option<(&Union, &UnionArm)>) -> Option<ArmRef> {
        found.map(|(union, arm)| ArmRef {
            union: union.name.clone(),
            arm: arm.name.clone(),
        })
    }

    /// 書いた順に、最初の、ほかのどの型も、その部分集合になる型。なければ、絞り込みを外して、同じ探し方。
    pub(super) fn widest(&self, types: &[Type]) -> Option<Type> {
        let widest = |types: &[Type]| {
            let mut each = types.iter().enumerate();
            let found = each.find(|(at, whole)| {
                let mut others = types.iter().enumerate();
                others.all(|(other, part)| other == *at || self.subset(part, whole))
            });
            found.map(|(_, type_)| type_.clone())
        };
        let plain: Vec<Type> = types.iter().map(unnarrowed).collect();
        widest(types).or_else(|| widest(&plain))
    }

    /// `none` と並べた型 `found`。
    pub(super) fn with_none(found: Type) -> Type {
        match &found {
            Type::Optional(_) => found,
            Type::Case(narrowed) if matches!(narrowed.of, Type::Optional(_)) => narrowed.of.clone(),
            _ => optional(found),
        }
    }

    /// 並びの要素の、そろえた型。
    pub(super) fn aligned(&self, parts: Vec<Part>) -> Option<Type> {
        let mut absent = false;
        let mut types = Vec::new();
        for part in parts {
            match part {
                Part::Typed(type_) | Part::Plain(type_) => types.push(type_),
                Part::Absent => absent = true,
                Part::Record | Part::Loose(_) | Part::Void | Part::Untyped | Part::Skipped => {
                    return None
                }
            }
        }
        let found = self.widest(&types)?;
        Some(if absent {
            Self::with_none(found)
        } else {
            found
        })
    }

    /// 値の `match` の、アームの本体の型が、そろわないか。`placed` は、その `match` の位置が、受ける側の型を持つか。
    pub(super) fn uneven(&self, parts: &[Part], placed: bool) -> bool {
        let (mut void, mut valued) = (false, false);
        let (mut typed, mut plain) = (Vec::new(), Vec::new());
        for part in parts {
            match part {
                Part::Untyped => return false,
                Part::Skipped => continue,
                Part::Void => void = true,
                Part::Typed(type_) => typed.push(type_.clone()),
                Part::Plain(type_) => plain.push(type_),
                Part::Record | Part::Loose(_) | Part::Absent => {}
            }
            valued |= !matches!(part, Part::Void);
        }
        if void || placed {
            return void && valued;
        }
        match (typed.is_empty(), plain.first()) {
            (false, _) => self.widest(&typed).is_none(),
            (true, Some(first)) => plain.iter().any(|each| !same(each, first)),
            (true, None) => false,
        }
    }

    /// 値の `match` の、アームの本体から決めた型。
    pub(super) fn settled(&self, parts: Vec<Part>) -> Option<Type> {
        let (mut absent, mut records) = (false, false);
        let (mut typed, mut plain, mut loose) = (Vec::new(), Vec::new(), Vec::new());
        for part in parts {
            match part {
                Part::Typed(type_) => typed.push(type_),
                Part::Plain(type_) => plain.push(type_),
                Part::Record => records = true,
                Part::Loose(atom) => loose.push(atom),
                Part::Absent => absent = true,
                Part::Skipped => {}
                Part::Void | Part::Untyped => return None,
            }
        }
        let found = match (typed.is_empty(), plain.first()) {
            (false, _) => {
                let found = self.widest(&typed)?;
                let fit = |atom: &Atom| self.fits(&Put::Atom(atom), &found, true);
                if plain.is_empty() && !records && loose.iter().all(fit) {
                    found
                } else {
                    unnarrowed(&found)
                }
            }
            (true, Some(first)) => {
                if plain.iter().any(|each| !same(each, first)) {
                    return None;
                }
                first.clone()
            }
            (true, None) => return None,
        };
        Some(if absent {
            Self::with_none(found)
        } else {
            found
        })
    }

    /// 受ける側の型 `to` の位置の値に、並びの型と、中の `arm` を入れる。返すのは、その位置の、入るアーム。
    pub(super) fn place(&self, atom: &mut Atom, to: Option<&Type>) -> Option<ArmRef> {
        let slot = self.slot(&Put::Atom(atom), to);
        let target = match slot {
            Some((_, arm)) => Some(&arm.type_),
            None => to,
        };
        match atom {
            Atom::Record(record) => {
                let model = target.and_then(|target| self.model(target));
                for field in &mut record.fields {
                    let found = model
                        .and_then(|model| model.fields.iter().find(|each| each.name == field.name));
                    field.arm = self.place(&mut field.value, found.map(|found| &found.type_));
                }
            }
            Atom::List(list) => match target.map(bare) {
                Some(array @ Type::Array(inner)) => {
                    for item in &mut list.items {
                        item.arm = self.place(&mut item.value, Some(&inner.of));
                    }
                    list.type_ = array.clone();
                }
                _ => {
                    // 要素の型をそろえる前に、中の並びの型を決める。
                    for item in &mut list.items {
                        self.place(&mut item.value, None);
                    }
                    let parts = list
                        .items
                        .iter()
                        .map(|item| Self::part(&item.value, self.atom_type(&item.value)));
                    let of = self.aligned(parts.collect());
                    let array = of.map(|of| Type::Array(Box::new(ArrayType { of })));
                    list.type_ = array.unwrap_or_else(missing_type);
                }
            },
            _ => {}
        }
        Self::arm_ref(slot)
    }

    /// `??` の左の、省略できる型の、中の型。
    pub(super) fn present(&self, value: &Atom) -> Option<Type> {
        match self.atom_type(value).as_ref().map(widened) {
            Some(Type::Optional(inner)) => Some(inner.of.clone()),
            _ => None,
        }
    }

    /// `??` の型。`inner` は、左の、中の型。
    pub(super) fn coalesced(&self, inner: Option<Type>, fallback: &Atom) -> Type {
        let Some(inner) = inner else {
            return missing_type();
        };
        let absent = matches!(fallback, Atom::None(_))
            || matches!(
                self.atom_type(fallback).as_ref().map(widened),
                Some(Type::Optional(_))
            );
        if absent {
            optional(inner)
        } else {
            inner
        }
    }

    /// アームの中の型を持つ対象ごとの、state と、絞り込める値と、アームの中の型。
    pub(super) fn arm_types(
        &self,
        classify: &str,
        cases: &[String],
        else_: bool,
        over: &Over,
    ) -> Vec<(Option<String>, Option<Key>, Type)> {
        if cases.is_empty() {
            return Vec::new();
        }
        if classify == "nullable" {
            let (Over::Value(key, Some(outer)), [case]) = (over, cases) else {
                return Vec::new();
            };
            return match (case.as_str(), widened(outer)) {
                ("Some", Type::Optional(inner)) => vec![(None, key.clone(), inner.of.clone())],
                _ => Vec::new(),
            };
        }
        let Some(Decl::Classify(declared)) = self.firsts.get(classify) else {
            return Vec::new();
        };
        let received: Option<Vec<&ClassifyCase>> = cases
            .iter()
            .map(|case| declared.cases.iter().find(|each| &each.name == case))
            .collect();
        // どのケースも持つ、同じ型。`state` は、状態の分類の、その state。
        let aligned = |state: Option<&String>| -> Option<Type> {
            if else_ && cases.len() > 1 {
                return None;
            }
            let mut found: Option<&Type> = None;
            for case in received.as_ref()? {
                let mut typings = case.as_.iter().filter(|each| each.state.as_ref() == state);
                let first = typings.next()?;
                let all = std::iter::once(first).chain(typings);
                for typing in all {
                    if found.is_some_and(|found| !same(found, &typing.type_)) {
                        return None;
                    }
                    found = Some(&typing.type_);
                }
            }
            found.cloned()
        };
        match (&declared.subject, over) {
            (ClassifySubject::States(subject), Over::Owned) => {
                let mut found = Vec::new();
                for state in &subject.states {
                    let Some(Decl::State(decl)) = self.firsts.get(state) else {
                        continue;
                    };
                    let root = Root::State(state.clone());
                    let Some(outer) = self.rooted(&root, Some(held(&decl.type_)), &[]) else {
                        continue;
                    };
                    let Some(type_) = aligned(Some(state)) else {
                        continue;
                    };
                    if same(&outer, &type_) || self.subset(&outer, &type_) {
                        continue;
                    }
                    found.push((Some(state.clone()), Some((root, Vec::new())), type_));
                }
                found
            }
            (ClassifySubject::Type(_) | ClassifySubject::Op(_), Over::Value(key, Some(outer))) => {
                let wide = widened(outer);
                let cased = |of: Type| {
                    Type::Case(Box::new(CaseType {
                        classify: classify.to_string(),
                        cases: cases.to_vec(),
                        of,
                    }))
                };
                let inner = match aligned(None) {
                    Some(type_ @ Type::Case(_)) => type_,
                    Some(type_) if missing(&type_) => cased(type_),
                    Some(type_) if self.subset(wide, &type_) => cased(wide.clone()),
                    Some(type_) => cased(type_),
                    None => cased(wide.clone()),
                };
                if same(outer, &inner) {
                    Vec::new()
                } else {
                    vec![(None, key.clone(), inner)]
                }
            }
            _ => Vec::new(),
        }
    }
}
