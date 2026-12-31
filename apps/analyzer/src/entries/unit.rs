use super::*;

/// 辿っている出力。
pub(super) struct Unit<'a> {
    pub(super) namespace: &'a str,
    pub(super) config: &'a NamespaceConfig,
    /// 対象のファイルが、すべてか。偽なら、`Output.files`。
    pub(super) all: bool,
    pub(super) via: Vec<String>,
}

/// 差し替えに言うことか、届かない理由。
pub(super) type Way = Result<Vec<EntryStep>, String>;

/// 辿っている場所へ届く条件。`why` が空でなければ、届かない。
#[derive(Clone, Default)]
pub(super) struct Cond {
    pub(super) steps: Vec<EntryStep>,
    pub(super) why: String,
}

impl Cond {
    pub(super) fn with(&self, way: Way) -> Cond {
        if !self.why.is_empty() {
            return self.clone();
        }
        match way {
            Ok(steps) => Cond {
                steps: self.steps.iter().cloned().chain(steps).collect(),
                why: String::new(),
            },
            Err(why) => Cond {
                steps: Vec::new(),
                why,
            },
        }
    }
}

/// 辿っている op 一つ。本体のあるデコレータの中を辿る間は、`wrapped` がある。
#[derive(Clone)]
pub(super) struct Frame<'a> {
    pub(super) unit: Rc<Unit<'a>>,
    pub(super) op: &'a Op,
    pub(super) call: Option<&'a Call>,
    pub(super) parent: Option<usize>,
    pub(super) layers: Rc<Vec<&'a Decorator>>,
    /// 本体のないデコレータが足した例外。
    pub(super) thrown: Rc<RefCell<HashSet<&'a str>>>,
    pub(super) wrapped: Option<Wrapped<'a>>,
    /// 呼び出しの層を辿る `Frame` なら、その呼び出し。`op` は、呼び出しを書いた op。
    pub(super) calling: Option<&'a Call>,
}

#[derive(Clone, Copy)]
pub(super) struct Wrapped<'a> {
    pub(super) decorator: &'a Decorator,
    /// デコレータを持つ op の `Frame`。
    pub(super) base: usize,
    /// 包んだ関数の呼び出しで進む、デコレータの番号。
    pub(super) next: usize,
}

/// `try` のブロックの中で見つけた発生源。
#[derive(Clone)]
pub(super) struct Held {
    pub(super) frame: Option<usize>,
    pub(super) source: EntrySource,
    pub(super) cond: Cond,
    pub(super) own: Vec<EntryStep>,
}

pub(super) struct Catching {
    pub(super) frame: usize,
    pub(super) name: String,
    pub(super) sources: Vec<Held>,
}

pub(super) enum Walked<'a> {
    Call(&'a Call),
    Match(&'a Match),
}

pub(super) fn walked(statement: &Statement) -> Option<Walked<'_>> {
    let expr = match statement {
        Statement::Val(val) => val.expr.as_ref()?,
        Statement::Assign(assign) => &assign.expr,
        Statement::Collect(collect) => &collect.expr,
        Statement::Return(returned) => &returned.expr,
        Statement::Call(call) => return Some(Walked::Call(&call.call)),
        Statement::Match(matched) => return Some(Walked::Match(&matched.match_)),
        _ => return None,
    };
    match expr {
        Expr::Call(call) => Some(Walked::Call(&call.call)),
        Expr::Match(matched) => Some(Walked::Match(&matched.match_)),
        Expr::Atom(_) => None,
    }
}

/// 文と、その中の文のすべて。
pub(super) fn each<'a>(statements: &'a [Statement], see: &mut dyn FnMut(&'a Statement)) {
    for statement in statements {
        see(statement);
        match statement {
            Statement::Disjoint(disjoint) => {
                for arm in &disjoint.arms {
                    each(&arm.statements, see);
                }
            }
            Statement::For(repeated) => each(&repeated.body, see),
            Statement::Try(tried) => {
                each(&tried.body, see);
                each(&tried.catch.body, see);
            }
            other => {
                if let Some(Walked::Match(matched)) = walked(other) {
                    blocks(matched, see);
                }
            }
        }
    }
}

pub(super) fn blocks<'a>(matched: &'a Match, see: &mut dyn FnMut(&'a Statement)) {
    for arm in &matched.arms {
        let ArmBody::Block(block) = &arm.body else {
            continue;
        };
        each(&block.statements, see);
        if let Some(Expr::Match(inner)) = &block.value {
            blocks(&inner.match_, see);
        }
    }
}

pub(super) fn noneable(returns: Option<&Type>) -> bool {
    matches!(returns, Some(Type::Optional(_) | Type::Array(_)))
}

pub(super) fn never(op: &Op) -> bool {
    matches!(op.returns, Some(Type::Never(_)))
}

pub(super) fn case_of<'a>(classify: &'a Classify, exception: &str) -> Option<&'a str> {
    let mut rest = None;
    for case in &classify.cases {
        if case.exceptions.iter().flatten().any(|x| x == exception) {
            return Some(&case.name);
        }
        if case.rest == Some(true) {
            rest = Some(case.name.as_str());
        }
    }
    rest
}

pub(super) fn source(
    exception: &str,
    kind: EntrySourceKind,
    label: String,
    name: &str,
) -> EntrySource {
    EntrySource {
        exception: exception.to_string(),
        kind,
        label,
        name: name.to_string(),
        decorator: String::new(),
        cases: Vec::new(),
        catch: false,
        steps: Vec::new(),
        why: String::new(),
    }
}

pub(super) fn step(
    unit: &Unit,
    verb: EntryStepVerb,
    kind: EntryTargetKind,
    name: &str,
) -> EntryStep {
    EntryStep {
        via: unit.via.clone(),
        verb,
        kind,
        name: name.to_string(),
        decorator: String::new(),
        exception: String::new(),
        case: String::new(),
    }
}

pub(super) fn throws(
    unit: &Unit,
    kind: EntryTargetKind,
    name: &str,
    exception: &str,
) -> Vec<EntryStep> {
    let mut said = step(unit, EntryStepVerb::Throws, kind, name);
    said.exception = exception.to_string();
    vec![said]
}

pub(super) fn key(source: &EntrySource) -> (String, String) {
    (source.exception.clone(), source.label.clone())
}

pub(super) type Keep<'k> = Option<&'k dyn Fn(&str) -> bool>;

/// `catch` の中へ届く条件: 理由のない、最初の発生源に、投げさせる。
pub(super) fn catch_cond(held: &[Held], keep: Keep) -> Cond {
    for found in held {
        if keep.is_some_and(|keep| !keep(&found.source.exception)) {
            continue;
        }
        let cond = found.cond.with(Ok(found.own.clone()));
        if cond.why.is_empty() {
            return cond;
        }
    }
    Cond {
        steps: Vec::new(),
        why: "例外を受けた後の道にあり、そこへ入らせる出どころを、差し替えで、起こせない"
            .to_string(),
    }
}

pub(super) struct Walker<'a> {
    pub(super) decls: &'a HashMap<&'a str, (&'a str, &'a Decl)>,
    pub(super) namespaces: &'a NamespaceConfigs,
    pub(super) output: &'a Output,
    pub(super) frames: Vec<Frame<'a>>,
    pub(super) found: Vec<EntrySource>,
    pub(super) index: HashMap<(String, String), usize>,
    pub(super) caught: Vec<EntrySource>,
    pub(super) walking: HashSet<&'a str>,
    pub(super) blocked: String,
    /// `try` のブロックを辿る間、発生源は、ここに持つ。
    pub(super) capture: Option<Vec<Held>>,
    pub(super) catches: Vec<Catching>,
}
