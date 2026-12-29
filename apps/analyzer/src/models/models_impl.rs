use super::*;

impl<'a> Models<'a> {
    /// `extends` を辿った先に、代わりがある model か。
    pub(super) fn open(&self, at: usize) -> bool {
        let mut at = at;
        while !self.cyclic[at] {
            match self.bases[at] {
                Base::Unwritten => return false,
                Base::Missing => return true,
                Base::Model(base) => at = base,
            }
        }
        false
    }

    pub(super) fn new(names: &'a Names) -> Models<'a> {
        let decls = written(names, model_of);
        let first = firsts(&decls, |decl| &decl.name);
        let bases: Vec<Base> = decls
            .iter()
            .map(|written| {
                let Some(name) = &written.decl.base else {
                    return Base::Unwritten;
                };
                target(names, name, written.namespace, Place::ModelBase)
                    .and_then(|entry| first.get(&fqn(&entry.namespace, &entry.name.text)))
                    .map_or(Base::Missing, |at| Base::Model(*at))
            })
            .collect();
        let cyclic = (0..decls.len())
            .map(|start| {
                let mut at = start;
                // 輪の長さは宣言の数を超えない
                for _ in 0..decls.len() {
                    match bases[at] {
                        Base::Model(next) if next == start => return true,
                        Base::Model(next) => at = next,
                        _ => return false,
                    }
                }
                false
            })
            .collect();
        let mut models = Models {
            names,
            decls,
            first,
            bases,
            cyclic,
            expanded: Vec::new(),
        };
        let mut done: Vec<Option<Expanded>> = vec![None; models.decls.len()];
        for at in 0..models.decls.len() {
            models.expand(at, &mut done);
        }
        models.expanded = done.into_iter().map(Option::unwrap_or_default).collect();
        models
    }

    /// フィールドを受け継ぐ元の model。
    pub(super) fn inherited(&self, at: usize) -> Option<usize> {
        match self.bases[at] {
            Base::Model(base)
                if !self.cyclic[at] && index(&self.decls[base].decl.members).is_none() =>
            {
                Some(base)
            }
            _ => None,
        }
    }

    /// 元の model の `fields` にある名前への `override`（書いた順）。
    pub(super) fn touched(&self, at: usize) -> Vec<Touched<'_>> {
        let Some(at_base) = self.inherited(at) else {
            return Vec::new();
        };
        let mut seen: Vec<&str> = Vec::new();
        let mut found = Vec::new();
        for tree in overrides(&self.decls[at].decl.members) {
            let name = tree.name.text.as_str();
            let known = self.expanded[at_base]
                .fields
                .iter()
                .find(|field| field.name == name);
            if let Some(base) = known {
                found.push(Touched {
                    tree,
                    base,
                    first: !seen.contains(&name),
                });
                seen.push(name);
            }
        }
        found
    }

    /// model `new` から、フィールドを受け継ぐ元を、一つ以上辿ると、model `old` に着くか。
    pub(super) fn descends(&self, new: &str, old: &str) -> Change {
        let (Some(&start), Some(&goal)) = (self.first.get(new), self.first.get(old)) else {
            return Change::Refused;
        };
        let mut at = start;
        while let Some(base) = self.inherited(at) {
            if base == goal {
                return Change::Allowed;
            }
            at = base;
        }
        match self.bases[at] {
            Base::Missing => Change::Undecided,
            _ => Change::Refused,
        }
    }

    pub(super) fn body(&self, at: usize) -> Body<'a> {
        Body {
            names: self.names,
            file: self.decls[at].file,
            namespace: self.decls[at].namespace,
            members: &self.decls[at].decl.members,
        }
    }

    pub(super) fn expand(&self, at: usize, done: &mut Vec<Option<Expanded>>) {
        if done[at].is_some() {
            return;
        }
        let decl = self.decls[at].decl;
        let body = self.body(at);
        let own = body.fields().into_iter();
        let Some(base) = self.inherited(at) else {
            done[at] = Some(Expanded {
                fields: own.collect(),
                ..Expanded::default()
            });
            return;
        };
        self.expand(base, done);
        let inherited = done[base].clone().unwrap_or_default().fields;
        let mut found = Expanded {
            fields: inherited.clone(),
            ..Expanded::default()
        };
        for overridden in overrides(&decl.members) {
            let name = &overridden.name.text;
            // なくした名前は、並びにないので、下で飛ばす
            if found.overridden.contains(name) {
                continue;
            }
            let Some(target) = found.fields.iter().position(|field| &field.name == name) else {
                continue;
            };
            let start = match overridden.modifiers.decorators.first() {
                Some(decorator) => &decorator.range.start,
                None => &overridden.keyword.range.start,
            };
            match &overridden.type_ {
                Some(TypeOrKeyword::Keyword(_)) => {
                    found.fields.remove(target);
                    found.removed.push(name.clone());
                }
                written => {
                    let field = &mut found.fields[target];
                    field.span = span(self.decls[at].file, start, &overridden.range.end);
                    field.decorators.extend(applied(
                        self.names,
                        (body.file, body.namespace),
                        "field",
                        &[],
                        &overridden.modifiers,
                    ));
                    if let Some(doc) = described(self.names, body.namespace, &overridden.modifiers)
                    {
                        field.description = Some(doc);
                    }
                    if let Some(TypeOrKeyword::Typed(expr)) = written {
                        field.type_ = body.typed(expr);
                    }
                    found.overridden.push(name.clone());
                }
            }
        }
        let added = own.filter(|field| !inherited.iter().any(|base| base.name == field.name));
        found.fields.extend(added);
        done[at] = Some(found);
    }

    pub(super) fn model(&self, at: usize) -> Model {
        let Written {
            file,
            namespace,
            start,
            decl,
            ..
        } = &self.decls[at];
        let expanded = &self.expanded[at];
        let index = self.body(at).index();
        let extends = decl.base.as_ref().map(|_| ModelExtends {
            base: match self.bases[at] {
                Base::Model(base) => {
                    let base = &self.decls[base];
                    fqn(base.namespace, &base.decl.name.text)
                }
                _ => MISSING_MODEL.to_string(),
            },
            removed: expanded.removed.clone(),
            overridden: expanded.overridden.clone(),
        });
        Model {
            uses: Vec::new(),
            name: fqn(namespace, &decl.name.text),
            description: described(self.names, namespace, &decl.modifiers),
            decorators: applied(self.names, (file, namespace), "model", &[], &decl.modifiers),
            span: span(file, start, &decl.range.end),
            project: None,
            exported: decl.modifiers.exported.is_some(),
            fields: expanded.fields.clone(),
            index,
            extends,
            synthesized_from: None,
        }
    }
}

pub(super) fn type_req10(file: &str, at: &Token, message: String) -> ParseError {
    error(Rule::TypeReq10, file, at.clone(), message)
}

/// `override` で、元の型から変えられるか。
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Change {
    Allowed,
    Refused,
    /// 代わりに触れたので、決めない。
    Undecided,
}

/// 型どうしの関係を引く表。
pub(super) struct Kinship<'a> {
    pub(super) models: &'a Models<'a>,
    pub(super) scalars: HashMap<String, Option<Type>>,
    pub(super) unions: HashMap<String, Vec<Type>>,
}
