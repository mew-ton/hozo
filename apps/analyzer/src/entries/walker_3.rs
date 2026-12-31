use super::*;

impl<'a> Walker<'a> {
    /// 値を「ない」にする条件。
    pub(super) fn none(&mut self, frame: usize, atom: &'a Atom, depth: usize) -> Way {
        if depth > 16 {
            return Err("値の出どころを、辿りきれない".to_string());
        }
        let at = self.frames[frame].clone();
        let name = match atom {
            Atom::State(state) if !state.path.is_empty() => {
                return Err(format!("状態 {} の値の一部で決まる", state.state));
            }
            Atom::State(state) => {
                let said = step(
                    &at.unit,
                    EntryStepVerb::None,
                    EntryTargetKind::State,
                    &state.state,
                );
                return Ok(vec![said]);
            }
            Atom::Name(named) => match named.path.as_slice() {
                [name] => name,
                path => return Err(format!("値の一部（{}）で決まる", path.join("."))),
            },
            _ => return Err("値の出どころを、辿れない".to_string()),
        };
        let body = match at.wrapped {
            Some(wrapped) => {
                if wrapped
                    .decorator
                    .params
                    .iter()
                    .any(|param| &param.name == name)
                {
                    return Err(format!("デコレータの引数（{name}）で決まる"));
                }
                wrapped.decorator.body.as_ref()
            }
            None => {
                if at.op.params.iter().any(|param| &param.name == name) {
                    let (Some(parent), Some(call)) = (at.parent, at.call) else {
                        return Err(format!("入口の入力（{name}）で決まる"));
                    };
                    return match call.args.iter().find(|arg| &arg.param == name) {
                        Some(arg) => self.none(parent, &arg.value, depth + 1),
                        None => Err(format!("引数 {name} の値を、辿れない")),
                    };
                }
                at.op.body.as_ref()
            }
        };
        let mut written = 0;
        let mut bound = None;
        let statements = body
            .map(|body| body.statements.as_slice())
            .unwrap_or_default();
        each(statements, &mut |statement| match statement {
            Statement::Val(val) if &val.name == name => {
                written += 1;
                bound = val.expr.as_ref();
            }
            Statement::Assign(assign) if &assign.name == name => written += 1,
            Statement::Collect(collect) if &collect.name == name => written += 1,
            _ => {}
        });
        match bound {
            Some(expr) if written == 1 => self.none_expr(frame, expr, depth),
            _ => Err(format!("値 {name} の出どころが、一つに決まらない")),
        }
    }

    pub(super) fn none_expr(&mut self, frame: usize, expr: &'a Expr, depth: usize) -> Way {
        let call = match expr {
            Expr::Atom(atom) => return self.none(frame, &atom.atom, depth + 1),
            Expr::Call(call) => &call.call,
            Expr::Match(_) => return Err("値の出どころを、辿れない".to_string()),
        };
        match &call.callee {
            Callee::Read(callee) => match self.decls.get(callee.read.as_str()) {
                Some((_, Decl::Read(read))) if noneable(Some(&read.returns)) => {
                    let unit = &self.frames[frame].unit;
                    Ok(vec![step(
                        unit,
                        EntryStepVerb::None,
                        EntryTargetKind::Read,
                        &read.name,
                    )])
                }
                _ => Err(format!("read {} が、「ない」を返せない", callee.read)),
            },
            Callee::Op(callee) => self.none_op(frame, &callee.op, call, depth),
            _ => Err("値の出どころを、辿れない".to_string()),
        }
    }

    pub(super) fn none_op(
        &mut self,
        frame: usize,
        name: &str,
        call: &'a Call,
        depth: usize,
    ) -> Way {
        let found = self.op_named(name);
        let Some((space, op)) = found.filter(|(_, op)| noneable(op.returns.as_ref())) else {
            return Err(format!("op {name} が、「ない」を返せない"));
        };
        let mut unit = self.frames[frame].unit.clone();
        if space != unit.namespace {
            let (config, candidates) = self.through(&unit, space);
            if candidates > 1 {
                return Err(format!(
                    "op {name} の名前空間を出力する単位が、二つ以上ある"
                ));
            }
            match config {
                Some(config) if !self.is_entry(op) => {
                    unit = Rc::new(self.enter(&unit, space, config))
                }
                _ => {
                    return Ok(vec![step(
                        &unit,
                        EntryStepVerb::None,
                        EntryTargetKind::Op,
                        name,
                    )])
                }
            }
        }
        let Some(body) = op.body.as_ref().filter(|_| self.targets(&unit, op)) else {
            return Ok(vec![step(
                &unit,
                EntryStepVerb::None,
                EntryTargetKind::Leaf,
                name,
            )]);
        };
        let mut returns = Vec::new();
        each(&body.statements, &mut |statement| {
            if let Statement::Return(returned) = statement {
                returns.push(&returned.expr);
            }
        });
        let [returned] = returns.as_slice() else {
            return Err(format!("op {name} の戻り値の出どころが、一つに決まらない"));
        };
        self.frames.push(Frame {
            unit,
            op,
            call: Some(call),
            parent: Some(frame),
            layers: Rc::default(),
            thrown: Rc::default(),
            wrapped: None,
            calling: None,
        });
        self.none_expr(self.frames.len() - 1, returned, depth + 1)
    }
}

pub(super) fn entry(walker: Walker, root: &Op) -> Entry {
    let mut walker = walker;
    let unit = Unit {
        namespace: &walker.output.viewer,
        config: &walker.output.config,
        all: false,
        via: Vec::new(),
    };
    walker.op(None, Rc::new(unit), &root.name, None, &Cond::default());
    let mut entry = Entry {
        op: root.name.clone(),
        normal: !never(root),
        blocked: walker.blocked,
        sources: Vec::new(),
        caught: Vec::new(),
    };
    if !entry.blocked.is_empty() {
        return entry;
    }
    let mut seen: Vec<&String> = Vec::new();
    for exception in &root.signature.exceptions {
        if seen.contains(&exception) {
            continue;
        }
        seen.push(exception);
        let had = entry.sources.len();
        let found = walker
            .found
            .iter()
            .filter(|found| &found.exception == exception);
        entry.sources.extend(found.cloned());
        if entry.sources.len() == had {
            let mut unknown = source(exception, EntrySourceKind::Unknown, String::new(), "");
            unknown.why = "出どころが、流れの中に、見つからない".to_string();
            entry.sources.push(unknown);
        }
    }
    for mut caught in walker.caught {
        if walker.index.contains_key(&key(&caught)) && caught.why.is_empty() {
            caught.steps = Vec::new();
            caught.why = "同じ出どころが、受ける文の外でも、呼ばれる".to_string();
        }
        entry.caught.push(caught);
    }
    entry
}
