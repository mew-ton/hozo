use super::*;

/// 指す宣言のある適用を、書いた順に `visit` に渡す: 適用を付けた要素、書いた適用、指す宣言、名前付きデコレータの宣言の
/// `=` の後ろの適用か。
pub(super) fn applications(
    names: &Names,
    decls: &[(usize, &str, Decl)],
    visit: &mut dyn FnMut(&Site<'_>, &tree::Decorator, &Decorator, bool),
) {
    let decorators = decorators(decls);
    let classified = classified(decls);
    let taking = taking(decls);
    for (order, (file, placed)) in names.trees().enumerate() {
        let params = taking.get(&order).copied().unwrap_or_default();
        let own: Vec<String> = params.iter().map(|param| param.name.clone()).collect();
        let of = classified
            .get(&order)
            .map(|classify| Classified::new(classify));
        let site = |kind| Site {
            names,
            file,
            namespace: placed.namespace.as_str(),
            kind,
            own: if kind == "call" { &[] } else { &own },
            of: of.filter(|_| kind == "case"),
        };
        for (kind, _, written) in sites(&placed.tree) {
            let site = site(kind);
            for applied in written {
                let hit = site.hit(&applied.name);
                let declared = hit.and_then(|(name, at)| decorators.get(name.as_str())?.get(at));
                if let Some(declared) = declared {
                    visit(&site, applied, declared, false);
                }
            }
        }
        if let Tree::Decorator(DecoratorDecl::Alias(alias)) = &placed.tree {
            let site = site("decorator");
            let origin = site.origin(&alias.target.name);
            let declared = origin.and_then(|name| decorators.get(name.as_str())?.first());
            if let Some(declared) = declared {
                visit(&site, &alias.target, declared, true);
            }
        }
    }
}

/// 名前の指す宣言が、宣言の引数の型の受けるものかを、確かめるための表。
pub(super) struct Pointed<'a> {
    /// 名前だけの union の `name` ごとの、メンバーの `target`。
    pub(super) members: HashMap<String, Vec<String>>,
    /// 効果の `name` ごとの、宛先。
    pub(super) effects: HashMap<&'a str, &'a Option<EffectTarget>>,
    /// ケースを持つ classify の `name` ごとの、classify。
    pub(super) classifies: HashMap<&'a str, Classified<'a>>,
}

impl Pointed<'_> {
    /// 宣言の `target` の指す宣言: 名前だけの union は、そのメンバー。代わりを含むなら、なし。
    pub(super) fn opened<'b>(&'b self, target: &'b str) -> Option<Vec<&'b str>> {
        let found = match self.members.get(target) {
            Some(members) => members.iter().map(String::as_str).collect(),
            None => vec![target],
        };
        let known = found.iter().all(|target| !target.starts_with('$'));
        known.then_some(found)
    }

    /// 宣言の引数 `param` が、値 `value` を受けないなら、その文。
    pub(super) fn refused(&self, value: &ArgValue, param: &Param) -> Option<String> {
        match (&param.type_, value) {
            (ParamType::Any(any), ArgValue::Ref(pointed)) => {
                let on = any.on.as_ref().filter(|on| !on.state.starts_with('$'))?;
                let off = |target: &&str| match self.effects.get(target) {
                    Some(Some(EffectTarget::Builtin(to))) => {
                        to.state != on.state || to.operation != on.operation
                    }
                    Some(_) => true,
                    None => false,
                };
                let message = || "効果の宛先が、引数の `on` と違う".to_string();
                self.opened(&pointed.target)?.iter().any(off).then(message)
            }
            (ParamType::Any(any), ArgValue::Case(case)) => {
                let kind = any.case.as_ref()?;
                let subject = self.classifies.get(case.classify.as_str());
                let of = Classified {
                    name: &case.classify,
                    subject: subject.and_then(|classify| classify.subject),
                };
                (!of.taken_by(kind)).then(|| "ケースの絞りに、当たらない".to_string())
            }
            (ParamType::Type(taken), ArgValue::Ref(pointed)) => {
                let mut allowed: Vec<&str> = Vec::new();
                for type_ in &taken.types {
                    let Type::Ref(union) = type_ else { return None };
                    let members = self.members.get(&union.target)?;
                    allowed.extend(members.iter().map(String::as_str));
                }
                let given = self.opened(&pointed.target)?;
                if allowed.iter().any(|target| target.starts_with('$')) {
                    return None;
                }
                let outside = given.iter().any(|target| !allowed.contains(target));
                outside.then(|| "union のメンバーでない".to_string())
            }
            _ => None,
        }
    }
}
