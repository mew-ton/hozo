use super::*;

/// 名前 `name` の宣言を持つ名前空間の名前。
pub(super) fn home<'a>(program: &'a Program, name: &str) -> Option<&'a str> {
    find::placed(program, name).map(|(namespace, _)| namespace)
}

/// 適用が運ぶ効果。
pub(super) fn brought_effects(
    program: &Program,
    application: &Application,
    carrier: &Decorator,
) -> Vec<EffectRef> {
    let mut found = Vec::new();
    for effect in &carrier.effects {
        let passed = match effect {
            EffectRef::Named(named) if named.effect.starts_with("$param:") => {
                find::substituted(&named.effect, &application.args)
            }
            _ => {
                found.push(effect.clone());
                continue;
            }
        };
        for name in passed {
            let members = match find::decl(program, name) {
                Some(Decl::Union(union)) if union.variant == UnionVariant::Set => union
                    .members
                    .iter()
                    .map(|each| each.target.as_str())
                    .collect(),
                _ => vec![name],
            };
            found.extend(members.into_iter().map(|effect| {
                EffectRef::Named(NamedEffect {
                    effect: effect.to_string(),
                })
            }));
        }
    }
    found
}

/// 効果の、宣言の名前。直に書いた効果は、その状態の名前。
pub(super) fn effect_name(effect: &EffectRef) -> &str {
    match effect {
        EffectRef::Named(named) => &named.effect,
        EffectRef::Direct(direct) => &direct.state,
    }
}

/// 本体 `statements` が触れるもののうち、名前空間 `own` の配線から、呼べないもの。
pub(super) fn unreachable(program: &Program, own: &str, statements: &[Statement]) -> Vec<String> {
    let seen = walk::seen(statements);
    let mut touched: Vec<String> = Vec::new();
    let mut touch = |what: String| {
        if !touched.contains(&what) {
            touched.push(what);
        }
    };
    for call in &seen.calls {
        match &call.callee {
            Callee::Op(callee) => {
                if let Some((namespace, Decl::Op(op))) = find::placed(program, &callee.op) {
                    if !op.exported && namespace != own {
                        touch(format!("export のない op {}", op.name));
                    }
                }
            }
            Callee::Read(callee) => {
                if home(program, &callee.read) != Some(own) {
                    touch(format!("read {}", callee.read));
                }
            }
            Callee::Effect(callee) => {
                touch(format!("効果 {}", find::effect_text(&callee.effect)));
            }
            Callee::Proceed(_) => {}
        }
    }
    for state in seen.atoms.iter().flat_map(|atom| walk::states(atom)) {
        touch(format!("状態 {state}"));
    }
    for match_ in &seen.matches {
        if matches!(match_.subject, MatchSubject::Classify(_)) {
            touch(format!("状態の分類 {}", match_.classify));
        }
    }
    touched
}

/// 包んだ関数の呼び出しを持つ文の後ろに、文があるか。
pub(super) fn trailing(statements: &[Statement]) -> bool {
    for (index, statement) in statements.iter().enumerate() {
        let (blocks, held) = match statement {
            Statement::Try(x) => (vec![x.body.as_slice()], walk::proceeds(&x.body)),
            _ => (
                walk::arm_blocks(statement),
                walk::proceeds(std::slice::from_ref(statement)),
            ),
        };
        if blocks.into_iter().any(trailing) {
            return true;
        }
        if held {
            return index + 1 < statements.len();
        }
    }
    false
}

/// 包んだ関数の例外を受けて、投げずに終わる `try` が、文の並びの中にあるか。
pub(super) fn quiet_catch(statements: &[Statement]) -> bool {
    let seen = walk::seen(statements);
    seen.statements.iter().any(|statement| {
        let Statement::Try(tried) = statement else {
            return false;
        };
        let wraps = matches!(
            tried.body.first(),
            Some(Statement::Call(first)) if matches!(first.call.callee, Callee::Proceed(_))
        );
        wraps && !tried.catch.never
    })
}

/// 適用一つと、その運ぶ宣言 `carrier` の材料。`own` は、op の名前空間。
pub(super) fn applied(
    program: &Program,
    own: &str,
    application: &Application,
    carrier: &Decorator,
) -> Applied {
    let owned = |text: String, name: &str| {
        let namespace = home(program, name)?.to_string();
        Some(Owned { text, namespace })
    };
    let effects = brought_effects(program, application, carrier).into_iter();
    let halting = carrier.catches.iter();
    let halts = halting
        .filter_map(|clause| clause.halts.as_ref())
        .flat_map(|halts| find::substituted(halts, &application.args));
    let reads = carrier.reads.iter().flat_map(|read| match read {
        ReadRef::Direct(direct) => find::substituted(&direct.state, &application.args),
        ReadRef::Named(named) => vec![named.read.as_str()],
    });
    let read = |name: &str| {
        let (namespace, decl) = find::placed(program, name)?;
        Some(Owned {
            text: format!("{} {name}", find::kind(decl)),
            namespace: namespace.to_string(),
        })
    };
    let mut catches = Vec::new();
    for clause in &carrier.catches {
        let exceptions = clause.exceptions.iter();
        for name in exceptions.flat_map(|each| find::substituted(each, &application.args)) {
            catches.push(CaughtException {
                mode: clause.mode.clone(),
                exception: name.to_string(),
            });
        }
    }
    let short = application.decorator.rsplit('.').next();
    let body = carrier.body.as_ref().map(|body| body.statements.as_slice());
    let foreign = home(program, &carrier.name) != Some(own);
    let outside = body.filter(|_| foreign);
    Applied {
        span: application.span.clone(),
        text: format!("@{}", short.unwrap_or(&application.decorator)),
        decorator: carrier.name.clone(),
        effects: effects
            .filter_map(|effect| owned(find::effect_text(&effect), effect_name(&effect)))
            .collect(),
        halts: halts
            .filter_map(|name| owned(name.to_string(), name))
            .collect(),
        reads: reads.filter_map(read).collect(),
        catches,
        ignoring: carrier
            .catches
            .iter()
            .any(|clause| clause.mode == CatchMode::Ignores),
        unreachable: outside.map_or(Vec::new(), |body| unreachable(program, own, body)),
        trailing: body.is_some_and(trailing),
        quiet: body.is_some_and(quiet_catch),
    }
}

/// 適用のうち、`fits` に当たるものごとに、言葉 `worded` の、規則 `rule` の誤り一つ。位置は、その適用。
pub(super) fn per_applied(
    head: &Head,
    rule: Rule,
    fits: impl Fn(&Applied) -> bool,
    worded: impl Fn(&Applied) -> String,
) -> Vec<LintError> {
    let fitting = head.applied.iter().filter(|applied| fits(applied));
    fitting
        .map(|applied| error(rule, &applied.span, worded(applied)))
        .collect()
}

/// 適用と、それが `catches` で受ける例外の組。
pub(super) fn caught(head: &Head) -> impl Iterator<Item = (&Applied, &CaughtException)> {
    let applied = head.applied.iter();
    applied.flat_map(|applied| applied.catches.iter().map(move |each| (applied, each)))
}
