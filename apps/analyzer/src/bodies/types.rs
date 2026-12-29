//! 見えている名前と、式の型を求める。

use super::*;

impl Body<'_> {
    pub(crate) fn span(&self, range: &Range) -> Span {
        span(self.file, &range.start, &range.end)
    }

    /// 見えている名前が、`catch` の名前か。見えていなければ、ない。
    pub(super) fn local(&self, name: &str) -> Option<bool> {
        self.at(name).map(|at| self.locals[at].caught)
    }

    /// 見えている名前の型。
    pub(super) fn named(&self, name: &str) -> Option<Type> {
        self.at(name).and_then(|at| self.locals[at].type_.clone())
    }

    /// 見えている名前の、`locals` の番号。
    pub(super) fn at(&self, name: &str) -> Option<usize> {
        self.locals.iter().rposition(|local| local.name == name)
    }

    pub(super) fn subset(&self, part: &Type, whole: &Type) -> bool {
        match (self.subset)(part, whole) {
            Ok(found) => found,
            Err(error) => {
                self.failed.borrow_mut().get_or_insert(error);
                false
            }
        }
    }

    /// 型 `type_` から、要素 `field` を辿った型。
    pub(super) fn step(&self, type_: &Type, field: &str) -> Option<Type> {
        match type_ {
            Type::Ref(pointed) => match self.firsts.get(&pointed.target) {
                Some(Decl::Model(model)) => {
                    let found = model.fields.iter().find(|each| each.name == field);
                    match found {
                        Some(found) => Some(found.type_.clone()),
                        None => self.open(model).then(missing_type),
                    }
                }
                _ => None,
            },
            Type::Case(narrowed) => self.step(&narrowed.of, field),
            Type::Optional(inner) => match self.step(&inner.of, field)? {
                found @ Type::Optional(_) => Some(found),
                found => Some(optional(found)),
            },
            _ => None,
        }
    }

    pub(super) fn walk(&self, type_: Option<Type>, path: &[String]) -> Option<Type> {
        path.iter()
            .try_fold(type_?, |type_, field| self.step(&type_, field))
    }

    /// 根 `root` の型が `base` の、要素 `path` の値の型。囲むアームの絞り込みは、最も長い対象が、先。同じ長さなら、内側が、先。
    pub(super) fn rooted(&self, root: &Root, base: Option<Type>, path: &[String]) -> Option<Type> {
        let mut inner: Option<&Narrowed> = None;
        for each in self.narrowed.iter().rev() {
            let longer = inner.is_none_or(|found| each.path.len() > found.path.len());
            if &each.root == root && path.starts_with(&each.path) && longer {
                inner = Some(each);
            }
        }
        match inner {
            Some(found) => self.walk(Some(found.type_.clone()), &path[found.path.len()..]),
            None => self.walk(base, path),
        }
    }

    /// 絞り込める値の、根と、根の型と、要素。
    pub(super) fn rooting<'b>(&self, atom: &'b Atom) -> Option<(Root, Option<Type>, &'b [String])> {
        match atom {
            Atom::Name(atom) => {
                let at = self.at(&atom.path[0])?;
                let type_ = self.locals[at].type_.clone();
                Some((Root::Local(at), type_, &atom.path[1..]))
            }
            Atom::State(atom) => {
                let type_ = match self.firsts.get(&atom.state) {
                    Some(Decl::State(state)) => Some(held(&state.type_)),
                    _ => None,
                };
                Some((Root::State(atom.state.clone()), type_, &atom.path))
            }
            Atom::Ambient(atom) => {
                let type_ = match self.firsts.get(&atom.ambient) {
                    Some(Decl::Ambient(ambient)) => Some(ambient.type_.clone()),
                    _ => None,
                };
                Some((Root::Ambient(atom.ambient.clone()), type_, &atom.path))
            }
            _ => None,
        }
    }

    /// 受けた例外の値 `atom` の、形の要素 `param` の型: 受ける例外の、どれもが持ち、型が、どれも等しいもの。
    pub(super) fn thrown(&self, atom: &CaughtAtom, param: &str) -> Option<Type> {
        let inner = self
            .caught
            .iter()
            .rev()
            .find(|each| each.name == atom.name)?;
        if inner.rest {
            return None;
        }
        let mut types = atom.exceptions.iter().map(|name| {
            let Some(Decl::Exception(exception)) = self.firsts.get(name) else {
                return None;
            };
            match &exception.shape {
                Some(shape) => {
                    let Some(Decl::Model(model)) = self.firsts.get(shape) else {
                        return None;
                    };
                    let found = model.fields.iter().find(|each| each.name == param)?;
                    Some(&found.type_)
                }
                None => {
                    let found = exception.params.iter().find(|each| each.name == param)?;
                    Some(&found.type_)
                }
            }
        });
        let type_ = types.next()??;
        for other in types {
            if !same(type_, other?) {
                return None;
            }
        }
        Some(type_.clone())
    }

    /// 値の位置に書いた名前 `written`（IR は `atom`）が、受けた例外の名前か、型の決まらない、その値である誤り
    /// （WIRE_REQ16）。
    pub(super) fn unread(&self, written: &Token, atom: &Atom) {
        let atom = match atom {
            Atom::Caught(atom) => atom,
            Atom::Name(name) if self.local(&name.path[0]) == Some(true) => {
                let message = format!(
                    "受けた例外 {} は、型を持たないので、値に書けない",
                    name.path[0]
                );
                self.mistake(Rule::WireReq16, written.clone(), &message);
                return;
            }
            _ => return,
        };
        let Some(first) = atom.path.first() else {
            return;
        };
        let inner = self.caught.iter().rev().find(|each| each.name == atom.name);
        let shapeless = |name: &String| match self.firsts.get(name) {
            Some(Decl::Exception(exception)) => exception
                .shape
                .as_ref()
                .is_some_and(|shape| !matches!(self.firsts.get(shape), Some(Decl::Model(_)))),
            _ => true,
        };
        if inner.is_some_and(|found| found.unsettled) || atom.exceptions.iter().any(shapeless) {
            return;
        }
        if self.thrown(atom, first).is_none() {
            let message = format!(
                "受けた例外 {} の値 {} は、ここでは、型が決まらない",
                atom.name, first
            );
            self.mistake(Rule::WireReq16, written.clone(), &message);
        }
    }

    /// 名前の値 `atom` の、辿れない、最初の要素の誤り（RES_REQ3）。`written` は、その名前の字句。
    pub(super) fn reach(&self, written: &Token, atom: &Atom) {
        let (path, types): (&[String], Vec<Option<Type>>) = match atom {
            Atom::Name(_) | Atom::State(_) | Atom::Ambient(_) => {
                let Some((root, base, path)) = self.rooting(atom) else {
                    return;
                };
                let types = (0..=path.len())
                    .map(|to| self.rooted(&root, base.clone(), &path[..to]))
                    .collect();
                (path, types)
            }
            Atom::Caught(caught) => {
                let Some((first, rest)) = caught.path.split_first() else {
                    return;
                };
                let base = self.thrown(caught, first);
                let types = (0..=rest.len())
                    .map(|to| self.walk(base.clone(), &rest[..to]))
                    .collect();
                (rest, types)
            }
            _ => return,
        };
        let Some(lost) = (0..path.len()).find(|&at| types[at + 1].is_none()) else {
            return;
        };
        if types[lost].as_ref().is_none_or(missing) {
            return;
        }
        let at = written.text.split('.').count() - path.len() + lost;
        let element = piece(written, at, at + 1);
        let message = format!(
            "{} の先に、要素 {} は、辿れない",
            piece(written, 0, at).text,
            element.text
        );
        self.mistake(Rule::ResReq3, element, &message);
    }

    /// 値の型。
    pub(super) fn atom_type(&self, atom: &Atom) -> Option<Type> {
        match atom {
            Atom::Name(_) | Atom::State(_) | Atom::Ambient(_) => {
                let (root, base, path) = self.rooting(atom)?;
                self.rooted(&root, base, path)
            }
            Atom::Caught(atom) => {
                let (first, rest) = atom.path.split_first()?;
                self.walk(self.thrown(atom, first), rest)
            }
            Atom::Literal(atom) => Some(match &atom.literal {
                literal @ Literal::Duration(_) => core(literal),
                literal => Type::Literal(LiteralType {
                    literal: literal.clone(),
                }),
            }),
            Atom::Coalesce(atom) => Some(atom.type_.clone()),
            Atom::List(atom) => (!same(&atom.type_, &missing_type())).then(|| atom.type_.clone()),
            Atom::None(_) | Atom::Record(_) => None,
        }
    }

    /// 呼び出しの型。
    pub(super) fn call_type(&self, call: &Call) -> Option<Type> {
        match &call.callee {
            Callee::Op(callee) => match self.firsts.get(&callee.op) {
                Some(Decl::Op(op)) => match &op.returns {
                    Some(Type::Never(_)) | None => None,
                    Some(returns) => Some(returns.clone()),
                },
                _ => None,
            },
            Callee::Read(callee) => match self.firsts.get(&callee.read) {
                Some(Decl::Read(read)) => Some(read.returns.clone()),
                _ => None,
            },
            Callee::Effect(_) | Callee::Proceed(_) => None,
        }
    }

    /// `extends` を辿った先に、代わりがある model か: どの名前の要素も持つ。
    pub(super) fn open(&self, model: &Model) -> bool {
        let mut passed = vec![&model.name];
        let mut at = model;
        while let Some(extends) = &at.extends {
            if extends.base == MISSING_MODEL {
                return true;
            }
            match self.firsts.get(&extends.base) {
                Some(Decl::Model(base)) if !passed.contains(&&base.name) => {
                    passed.push(&base.name);
                    at = base;
                }
                _ => return false,
            }
        }
        false
    }

    /// 型 `type_` から、宣言の中の型を辿った先に、代わりがあるか。`passed` は、辿った宣言。
    pub(super) fn unsure<'b>(&'b self, type_: &'b Type, passed: &mut Vec<&'b str>) -> bool {
        match type_ {
            _ if missing(type_) => true,
            Type::Optional(inner) => self.unsure(&inner.of, passed),
            Type::Array(inner) => self.unsure(&inner.of, passed),
            Type::Case(narrowed) => self.unsure(&narrowed.of, passed),
            Type::Ref(pointed) if !passed.contains(&pointed.target.as_str()) => {
                passed.push(&pointed.target);
                match self.firsts.get(&pointed.target) {
                    Some(Decl::Model(model)) => {
                        let mut fields = model.fields.iter();
                        let value = model.index.as_ref().map(|index| &index.value);
                        self.open(model)
                            || fields.any(|field| self.unsure(&field.type_, passed))
                            || value.is_some_and(|value| self.unsure(value, passed))
                    }
                    Some(Decl::Union(union)) => {
                        union.arms.iter().any(|arm| self.unsure(&arm.type_, passed))
                    }
                    Some(Decl::Scalar(scalar)) => {
                        let base = scalar.base.as_ref();
                        base.is_some_and(|base| self.unsure(base, passed))
                    }
                    _ => false,
                }
            }
            _ => false,
        }
    }

    /// `put` の型。代わりを含む型は、どの型の部分集合にもなり、アームを選べないので、ないものにする。
    pub(super) fn known(&self, put: &Put<'_>) -> Option<Type> {
        let type_ = match put {
            Put::Atom(atom) => self.atom_type(atom),
            Put::Call(type_) => type_.clone(),
        };
        type_.filter(|type_| !missing(type_))
    }

    /// `val` に入れる式の型。`type_` は、式の型。
    pub(super) fn entered(&self, expr: &Expr, type_: Option<Type>) -> Option<Type> {
        match expr {
            Expr::Atom(AtomExpr {
                atom: Atom::Literal(atom),
            }) => Some(core(&atom.literal)),
            _ => type_,
        }
    }

    /// 型を持つものの、数え方。
    pub(super) fn typed(type_: Option<Type>) -> Part {
        match type_.filter(|type_| !missing(type_)) {
            Some(type_) => Part::Typed(type_),
            None => Part::Untyped,
        }
    }

    /// 型 `type_` の値の、数え方。
    pub(super) fn part(atom: &Atom, type_: Option<Type>) -> Part {
        match atom {
            Atom::None(_) => Part::Absent,
            Atom::Literal(atom) => Part::Plain(core(&atom.literal)),
            Atom::Record(_) => Part::Record,
            _ => Self::typed(type_),
        }
    }

    /// 型のない `val` の名前 `name` に、型を持つ、最初の式を入れたら、その型を、その `val` の型にする。
    pub(super) fn enter(&mut self, name: &str, type_: Option<Type>) {
        let Some(at) = self.at(name) else { return };
        let local = &mut self.locals[at];
        if local.at.is_some() && local.type_.is_none() && !local.mixed {
            local.type_ = type_;
        }
    }

    /// 値の `match` の、アームの本体の値の、数え方。
    pub(super) fn body_part(&self, atom: &Atom, type_: Option<Type>) -> Part {
        if self.unsettled(atom) {
            Part::Loose(atom.clone())
        } else {
            Self::part(atom, type_)
        }
    }

    /// 値を持たない呼び出しか: `returns` を持たない op と、効果。
    pub(super) fn valueless(&self, call: &Call) -> bool {
        match &call.callee {
            Callee::Op(callee) => {
                matches!(self.firsts.get(&callee.op), Some(Decl::Op(op)) if op.returns.is_none())
            }
            Callee::Effect(_) => true,
            Callee::Read(_) | Callee::Proceed(_) => false,
        }
    }

    /// 型の決まらない並びか。
    pub(super) fn unsettled(&self, atom: &Atom) -> bool {
        let Atom::List(list) = atom else {
            return false;
        };
        let counted = |item: &ListItem| match &item.value {
            Atom::None(_) | Atom::Record(_) => true,
            value => self.unsettled(value) || self.known(&Put::Atom(value)).is_some(),
        };
        same(&list.type_, &missing_type()) && list.items.iter().all(counted)
    }

    /// 数えるアームの本体が、レコードの本体と、並びの本体と、`none` の本体だけで、レコードか並びの本体を持つか。
    pub(super) fn recorded(&self, found: &Match) -> bool {
        let mut records = false;
        for arm in &found.arms {
            let value = match &arm.body {
                ArmBody::None(_) | ArmBody::Throw(_) => continue,
                ArmBody::Call(body) if self.never_call(&body.call) => continue,
                ArmBody::Block(body) if body.never => continue,
                ArmBody::Atom(body) => &body.atom,
                ArmBody::Block(BlockBody {
                    value: Some(Expr::Atom(body)),
                    ..
                }) => &body.atom,
                _ => return false,
            };
            match value {
                Atom::Record(_) => records = true,
                Atom::None(_) => {}
                value if self.unsettled(value) => records = true,
                _ => return false,
            }
        }
        records
    }

    /// 型を書かない `val` に入れる式 `placed` の、型の誤り。返すのは、比べる型。`collected` は、集める式か。
    pub(super) fn loose(
        &self,
        written: &tree::Expr,
        placed: &Expr,
        type_: Option<Type>,
        collected: bool,
    ) -> Option<Type> {
        let (rule, message) = match placed {
            Expr::Atom(AtomExpr {
                atom: Atom::None(_),
            }) => (
                Rule::TypeReq23,
                "型を書かない `val` に、`none` を入れている",
            ),
            Expr::Atom(AtomExpr {
                atom: Atom::Record(_),
            }) => (Rule::TypeReq7, "レコードの、当てはめる先が決まらない"),
            Expr::Atom(AtomExpr { atom }) if self.unsettled(atom) => {
                (Rule::TypeReq7, "並びの型が決まらない")
            }
            Expr::Match(found) if self.recorded(&found.match_) => {
                (Rule::TypeReq7, "レコードの、当てはめる先が決まらない")
            }
            _ => {
                let type_ = self.entered(placed, type_).filter(|type_| !missing(type_));
                let boxed = |of| Type::Array(Box::new(ArrayType { of }));
                return match (collected, placed) {
                    (true, _) => type_.map(boxed),
                    (false, Expr::Atom(placed)) => self.known(&Put::Atom(&placed.atom)),
                    (false, _) => type_,
                };
            }
        };
        self.mistake(rule, expr_token(written), message);
        None
    }

    /// 型を書かない `val`（`locals` の番号 `at`）に入れる式の、比べる型 `compared` を、最初のものと比べる。
    pub(super) fn compare(&mut self, at: usize, written: &tree::Expr, compared: Option<Type>) {
        let Some(compared) = compared else { return };
        match &self.locals[at].first {
            None => self.locals[at].first = Some(compared),
            Some(first) if !same(first, &compared) => {
                let message = "式の型が、前に入れた式の型と等しくない";
                self.mistake(Rule::TypeReq16, expr_token(written), message);
            }
            Some(_) => {}
        }
    }

    /// 受ける側の型 `to` を持つ、入れる位置の式の、型の誤り。
    pub(super) fn tight(
        &self,
        written: &tree::Expr,
        placed: &Expr,
        type_: Option<Type>,
        to: &Type,
        position: Position,
    ) {
        match (written, placed) {
            (tree::Expr::Atom(written), Expr::Atom(placed)) => {
                self.check(written, &placed.atom, Some(to), position);
                self.filled(written, &placed.atom, Some(to));
            }
            (tree::Expr::Call(_), _) => {
                let at = || expr_token(written);
                self.judged(&Put::Call(type_), to, position, &at);
            }
            _ => {}
        }
    }

    /// 見えている名前が、型を書かない `val` なら、その `locals` の番号。
    pub(super) fn plain(&self, name: &str) -> Option<usize> {
        let at = self.at(name)?;
        let local = &self.locals[at];
        (local.at.is_some() && !local.written).then_some(at)
    }

    pub(super) fn model(&self, type_: &Type) -> Option<&Model> {
        match bare(type_) {
            Type::Ref(pointed) => match self.firsts.get(&pointed.target) {
                Some(Decl::Model(model)) => Some(model),
                _ => None,
            },
            _ => None,
        }
    }

    /// 型 `to`（省略できる型なら、その中の型）が、アームを持つ union を指すか。
    pub(super) fn united(&self, to: &Type) -> bool {
        match bare(to) {
            Type::Ref(pointed) => matches!(self.firsts.get(&pointed.target), Some(Decl::Union(_))),
            _ => false,
        }
    }

    /// 受ける側の型 `to` の union と、`put` の当てはまるアーム。
    pub(super) fn fitting(&self, put: &Put<'_>, to: Option<&Type>) -> Vec<(&Union, &UnionArm)> {
        let Some(Type::Ref(pointed)) = to.map(bare) else {
            return Vec::new();
        };
        let Some(Decl::Union(union)) = self.firsts.get(&pointed.target) else {
            return Vec::new();
        };
        // 型を持たない値は、どのアームにも当てはまるので、アームが一つの union に、入ってしまう。
        let typed = match put {
            Put::Atom(Atom::None(_)) => false,
            Put::Atom(Atom::Record(_) | Atom::List(_)) => true,
            _ => self.known(put).is_some(),
        };
        if !typed {
            return Vec::new();
        }
        let fitting = union
            .arms
            .iter()
            .filter(|arm| self.fits(put, &arm.type_, false));
        fitting.map(|arm| (union, arm)).collect()
    }

    /// 受ける側の型 `to` の union と、`put` の入るアーム。
    pub(crate) fn slot(&self, put: &Put<'_>, to: Option<&Type>) -> Option<(&Union, &UnionArm)> {
        match self.fitting(put, to).as_slice() {
            [found] => Some(*found),
            _ => None,
        }
    }
}
