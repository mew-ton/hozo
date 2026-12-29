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
}
