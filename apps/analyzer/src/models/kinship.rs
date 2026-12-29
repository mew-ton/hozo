use super::*;

impl<'a> Kinship<'a> {
    pub(super) fn new(models: &'a Models<'a>) -> Kinship<'a> {
        Kinship {
            models,
            scalars: scalar_bases(models.names),
            unions: arm_types(models.names),
        }
    }

    pub(super) fn change(&self, old: &Type, new: &Type) -> Change {
        if missing(old) || missing(new) {
            Change::Undecided
        } else if same(old, new) {
            Change::Allowed
        } else {
            self.replaced(old, new)
        }
    }

    /// 等しくない型への、広げる・差し替える・中を変える。
    pub(super) fn replaced(&self, old: &Type, new: &Type) -> Change {
        let mut undecided = false;
        let sort = |name: &str| self.models.names.index().sort(name);
        if let Type::Ref(named) = new {
            let sort = sort(&named.target);
            let arms = self
                .unions
                .get(&named.target)
                .filter(|_| sort == Some(Sort::Arms));
            for arm in arms.into_iter().flatten() {
                if missing(arm) {
                    undecided = true;
                } else if same(arm, old) {
                    return Change::Allowed;
                }
            }
            if let (Type::Ref(base), Some(Sort::Model)) = (old, sort) {
                match self.models.descends(&named.target, &base.target) {
                    Change::Allowed => return Change::Allowed,
                    Change::Undecided => undecided = true,
                    Change::Refused => {}
                }
            }
            let mut at = &named.target;
            // 輪の長さは宣言の数を超えない
            let steps = if sort == Some(Sort::Scalar) {
                self.scalars.len()
            } else {
                0
            };
            for _ in 0..steps {
                let Some(Some(base)) = self.scalars.get(at) else {
                    break;
                };
                if missing(base) {
                    undecided = true;
                } else if same(base, old) {
                    return Change::Allowed;
                }
                let Type::Ref(next) = base else {
                    break;
                };
                at = &next.target;
            }
        }
        let inner = match (old, new) {
            (Type::Optional(old), Type::Optional(new)) => self.replaced(&old.of, &new.of),
            (Type::Array(old), Type::Array(new)) => self.replaced(&old.of, &new.of),
            _ => Change::Refused,
        };
        match inner {
            Change::Refused if undecided => Change::Undecided,
            decided => decided,
        }
    }
}

/// キーの型が、`string` か、元を辿ると `string` に着く scalar か。代わりに写る名前に着けば `None`。
pub(super) fn keyed_by_string(
    names: &Names,
    scalars: &Scalars<'_>,
    key: &TypeExpr,
    namespace: &str,
) -> Option<bool> {
    if !bare(key) {
        return Some(false);
    }
    let name = first_token(key);
    if let Some(core) = core(&name.text) {
        return Some(core == hozo_ir::generated::CoreName::String);
    }
    let entry = target(names, name, namespace, Place::Type)?;
    if entry.sort != Some(Sort::Scalar) {
        return Some(false);
    }
    let mut at = scalars.at(entry)?;
    // 輪の長さは宣言の数を超えない
    for _ in 0..scalars.decls.len() {
        let written = &scalars.decls[at];
        let decl = written.decl;
        let base = match &decl.base {
            Some(base) if decl.ambient.is_none() && bare(base) => base,
            _ => return Some(false),
        };
        let name = first_token(base);
        if let Some(core) = core(&name.text) {
            return Some(core == hozo_ir::generated::CoreName::String);
        }
        // 元が scalar を指さなければ、代わりに写る
        at = scalars.parents[at]?;
    }
    Some(false)
}
