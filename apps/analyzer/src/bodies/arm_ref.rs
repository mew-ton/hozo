use super::*;

impl Body<'_> {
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
