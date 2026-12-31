use super::*;

pub(super) fn decorator(
    names: &Names,
    opened: &Opened<'_>,
    written: &Written<'_, DecoratorDecl>,
) -> Decorator {
    let site = |own: Vec<String>| Site {
        names,
        clauses: Clauses {
            names,
            opened,
            namespace: written.namespace,
        },
        own,
    };
    let own = |params: &[DecoratorParam], rest: Option<&DecoratorParam>| -> Vec<String> {
        let listed = params.iter().chain(rest);
        listed.map(|param| param.name.text.clone()).collect()
    };
    let (name, modifiers, end) = match written.decl {
        DecoratorDecl::Fn(decl) => (&decl.name, &decl.modifiers, &decl.range.end),
        DecoratorDecl::For(decl) => (&decl.name, &decl.modifiers, &decl.range.end),
        DecoratorDecl::Alias(decl) => (&decl.name, &decl.modifiers, &decl.range.end),
    };
    let place = (written.file, written.namespace);
    let mut found = Decorator {
        name: fqn(written.namespace, &name.text),
        description: described(names, written.namespace, modifiers),
        decorators: applied(names, place, "decorator", &[], modifiers),
        span: span(written.file, written.start, end),
        project: None,
        exported: modifiers.exported.is_some(),
        params: Vec::new(),
        fn_: false,
        targets: Vec::new(),
        case_targets: Vec::new(),
        entry: false,
        hint: false,
        repeatable: false,
        fakeable: false,
        deprecated: None,
        throws: Vec::new(),
        outer_throws: Vec::new(),
        catches: Vec::new(),
        reads: Vec::new(),
        effects: Vec::new(),
        implicit_calls: Vec::new(),
        body: None,
        alias: None,
    };
    let (marks, params, rest, clauses) = match written.decl {
        DecoratorDecl::Alias(decl) => {
            let applying = Applying {
                names,
                file: written.file,
                namespace: written.namespace,
                kind: "decorator",
                own: &[],
                of: None,
                wraps: false,
            };
            let (target, args) = applying.alias_target(&decl.target);
            found.alias = Some(DecoratorAlias { target, args });
            return found;
        }
        DecoratorDecl::Fn(decl) => {
            found.fn_ = true;
            found.targets = vec![DecoratorTarget::Op];
            found.deprecated = decl.deprecated.as_ref().map(reason);
            (&decl.marks, &decl.params, decl.rest.as_ref(), &decl.clauses)
        }
        DecoratorDecl::For(decl) => {
            for target in &decl.targets {
                found.targets.push(match target {
                    KindRef::Word(word) | KindRef::Function(word, _) => {
                        decorator_target(&word.text)
                    }
                    KindRef::Case(kind) => {
                        found
                            .case_targets
                            .push(case_kind(names, written.namespace, kind));
                        DecoratorTarget::Case
                    }
                });
            }
            found.deprecated = decl.deprecated.as_ref().map(reason);
            (&decl.marks, &decl.params, decl.rest.as_ref(), &decl.clauses)
        }
    };
    let own = own(params, rest);
    let site = site(own);
    let marked = |mark: &str| marks.iter().any(|each| each.text == mark);
    found.entry = marked("entry");
    found.hint = marked("hint");
    found.repeatable = marked("repeatable");
    found.fakeable = marked("fakeable");
    found.params = site.params(params, rest);
    let carried = carried(&site, clauses);
    found.throws = carried.throws;
    found.outer_throws = carried.outer_throws;
    found.catches = carried.catches;
    found.reads = carried.reads;
    found.effects = carried.effects;
    found.implicit_calls = carried.implicit_calls;
    found
}

/// `bind` の宣言（`Program.binds` の並び）。
pub(super) fn bound(names: &Names) -> Vec<Written<'_, BindDecl>> {
    let mut found = written(names, bind_of);
    found.sort_by_key(|written| written.order);
    found
}

/// DEC_REQ24: 包む相手を受ける引数が、本体の有無に合わないか、ほかの引数と同じ名前。
pub(super) fn wrapping(decl: &tree::FnDecorator, file: &str) -> Option<ParseError> {
    let name = &decl.name.text;
    match (&decl.body, &decl.wrapped) {
        (Some(_), None) => {
            let message = format!(
                "本体のあるデコレータ {name} は、包んだ関数を、最初の引数で受け取る（decorator fn {name}(next: fn) {{ next(); … }}）"
            );
            Some(error(Rule::DecReq24, file, decl.name.clone(), message))
        }
        (None, Some(wrapped)) => {
            let message = format!(
                "本体のないデコレータ {name} は、包んだ関数の引数 {}: fn を持てない",
                wrapped.text
            );
            Some(error(Rule::DecReq24, file, wrapped.clone(), message))
        }
        (Some(_), Some(wrapped)) => {
            let mut params = decl.params.iter().chain(&decl.rest);
            if !params.any(|param| param.name.text == wrapped.text) {
                return None;
            }
            let message = format!(
                "包んだ関数の引数 {} は、デコレータ {name} の、ほかの引数と同じ名前",
                wrapped.text
            );
            Some(error(Rule::DecReq24, file, wrapped.clone(), message))
        }
        (None, None) => None,
    }
}

/// 本体の道ごとの、包む相手を呼ぶ回数（0、1、2 以上は 2）の集合。
pub(super) type Counts = BTreeSet<u8>;

/// DEC_REQ16: 本体に、包む相手を、ちょうど一度呼ばずに終わる道。包む相手を受ける引数のない宣言は、見ない。
pub(super) fn unproceeded(decl: &tree::FnDecorator, file: &str) -> Option<ParseError> {
    let (Some(body), Some(wrapped)) = (&decl.body, &decl.wrapped) else {
        return None;
    };
    let counts = counts(body, &wrapped.text);
    let why = if counts.contains(&0) {
        "呼ばずに終わる道がある"
    } else if counts.contains(&2) {
        "二度以上呼ぶ道がある"
    } else {
        return None;
    };
    let message = format!(
        "デコレータ {} の本体に、包んだ関数 {}() を{why}。どの道も、ちょうど一度呼ぶか、例外を投げる",
        decl.name.text, wrapped.text
    );
    Some(error(Rule::DecReq16, file, decl.name.clone(), message))
}

/// ブロックの、例外を投げずに終わる道ごとの回数。`try` の文は、`try` のブロックの中で数える。
pub(super) fn counts(block: &tree::Block, wrapped: &str) -> Counts {
    if block.closing.is_some() {
        return Counts::new();
    }
    let mut paths = Counts::from([0]);
    for statement in &block.statements {
        let next = match &statement.form {
            tree::StmtForm::Call(call) => Counts::from([u8::from(call.name.text == wrapped)]),
            tree::StmtForm::Try(tried) => counts(&tried.body, wrapped),
            tree::StmtForm::Match(matched)
            | tree::StmtForm::Val(tree::ValDecl {
                value: Some(tree::Expr::Match(matched)),
                ..
            })
            | tree::StmtForm::Assign(tree::Assign {
                value: tree::Expr::Match(matched),
                ..
            }) => arms(&matched.body, wrapped),
            _ => continue,
        };
        paths = paths
            .iter()
            .flat_map(|have| next.iter().map(move |add| (have + add).min(2)))
            .collect();
    }
    paths
}

/// `match` のアームの、例外を投げずに終わる道ごとの回数の和集合。
pub(super) fn arms(arms: &tree::MatchArms, wrapped: &str) -> Counts {
    let bodies = arms.arms.iter().map(|arm| &arm.body);
    let mut found = Counts::new();
    for body in bodies.chain(arms.rest.iter().map(|rest| &rest.body)) {
        match body {
            tree::ArmBody::Call(call) => found.insert(u8::from(call.name.text == wrapped)),
            tree::ArmBody::Atom(_) => found.insert(0),
            tree::ArmBody::Throw(_) => continue,
            tree::ArmBody::Block(block) => {
                found.extend(counts(block, wrapped));
                continue;
            }
        };
    }
    found
}

/// `@deprecated(…)` に書いた文字列のリテラルの値。
fn reason(written: &Token) -> String {
    match crate::built::literal(written) {
        hozo_ir::generated::Literal::String(literal) => literal.value,
        _ => unreachable!("the grammar takes a string literal"),
    }
}
