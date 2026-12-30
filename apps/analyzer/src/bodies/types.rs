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
    pub(crate) fn open(&self, model: &Model) -> bool {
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
}
