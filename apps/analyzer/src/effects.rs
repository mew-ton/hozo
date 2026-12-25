//! 効果の宣言の IR（ANALYZER_REQ56、ANALYZER_REQ80）と、宛先の遷移の判定（ANALYZER_REQ57）、行の遷移の判定（ANALYZER_REQ94）。

use std::collections::HashMap;

use hozo_ir::generated::{
    AnyCases, BuiltinTarget, CarriedCalls, CaseSet, ClassifySubject, Decl, Effect, EffectTarget,
    ListedCases, OpParam, Operation, OptionalType, RowTransition, StateShape, TransitionTarget,
    Type,
};

use crate::ambient::hozo::analyzer::{self as tree, EffectDecl, Transition, Tree};
use crate::applied::{applied, owned};
use crate::built::MISSING_TYPE;
use crate::built::{
    fqn, missing, op_param, span, state, state_of, target, written, Written, MISSING_STATE,
};
use crate::classifies;
use crate::docs::described;
use crate::generated::{ParseError, Rule, Token};
use crate::headed::Sort;
use crate::lexeme::{elements, piece};
use crate::message::error;
use crate::names::Names;
use crate::resolve::Place;
use crate::unions::Opened;

pub(crate) const MISSING_CLASSIFY: &str = "$missing:classify";
const MISSING_PARAM: &str = "$missing:param";

pub(crate) fn effect_of(tree: &Tree) -> Option<&EffectDecl> {
    match tree {
        Tree::Effect(decl) => Some(decl),
        _ => None,
    }
}

/// `状態.操作` の名前を、状態の名前と、操作に分ける。最後の要素が、操作でなければ、操作は、ない。
pub(crate) fn operated(at: &Token) -> (Token, Option<Operation>) {
    let mut written = elements(&at.text);
    let operation = match written.next_back() {
        Some("post") => Some(Operation::Post),
        Some("put") => Some(Operation::Put),
        Some("delete") => Some(Operation::Delete),
        _ => None,
    };
    let state = Token {
        text: written.collect::<Vec<_>>().join("."),
        ..at.clone()
    };
    (state, operation)
}

/// 遷移の対象 `X` が指すもの。
enum Subject {
    /// 状態の分類の `name`、`states`、ケースの名前。
    Classify(String, Vec<String>, Vec<String>),
    /// state の `name` と、形。型が、代わりの state は、形を持たない。
    State(String, Option<StateShape>),
    Missing,
}

struct Targets<'a> {
    names: &'a Names,
    /// 状態の分類の `name` から、`states` と、ケースの名前。同じ名前の classify は、先頭だけ。
    classifies: HashMap<String, (Vec<String>, Vec<String>)>,
    /// state の `name` から、形。型が、代わりの state は、形を持たない。同じ名前の state は、先頭だけ。
    shapes: HashMap<String, Option<StateShape>>,
    /// state の `name` から、`element`。同じ名前の state は、先頭だけ。
    stored: HashMap<String, Type>,
    /// 型を対象にする classify の `name` から、対象の型と、ケースの名前。同じ名前のものは、その中の先頭だけ。
    typed: HashMap<String, (Type, Vec<String>)>,
}

/// 行の分類とケースに結びつかない `as C.K` の、診断の位置と、文言。
type Unbound = (Token, String);

impl<'a> Targets<'a> {
    fn new(names: &'a Names) -> Targets<'a> {
        let mut found = HashMap::new();
        let mut typed = HashMap::new();
        for (_, _, decl) in classifies::built(names) {
            let Decl::Classify(classify) = decl else {
                continue;
            };
            let cases = classify.cases.into_iter().map(|case| case.name).collect();
            match classify.subject {
                ClassifySubject::States(of) => {
                    found.entry(classify.name).or_insert((of.states, cases));
                }
                ClassifySubject::Type(of) => {
                    typed.entry(classify.name).or_insert((of.type_, cases));
                }
                ClassifySubject::Op(_) | ClassifySubject::Exception(_) => {}
            }
        }
        let mut shapes = HashMap::new();
        let mut stored = HashMap::new();
        for written in &written(names, state_of) {
            let state = state(names, written);
            let stand_in = matches!(&state.type_, Type::Ref(of) if of.target == MISSING_TYPE);
            let shape = (!stand_in).then_some(state.shape);
            shapes.entry(state.name.clone()).or_insert(shape);
            stored.entry(state.name).or_insert(state.element);
        }
        Targets {
            names,
            classifies: found,
            shapes,
            stored,
            typed,
        }
    }

    /// `as C.K` の、行の分類の `name`。`Err(None)` は、診断にしない食い違い。
    fn classified(
        &self,
        as_: &Token,
        state: &str,
        namespace: &str,
    ) -> Result<String, Option<Unbound>> {
        let count = elements(&as_.text).count();
        let named = piece(as_, 0, count - 1);
        let case = piece(as_, count - 1, count);
        let element = self.stored.get(state).ok_or(None)?;
        let entry = target(self.names, &named, namespace, Place::Unjudged).ok_or(None)?;
        let pointed = fqn(&entry.namespace, &entry.name.text);
        let typed = match entry.sort {
            Some(Sort::Classify) => self.typed.get(&pointed),
            Some(Sort::Raised | Sort::States) => None,
            _ => return Err(None),
        };
        let Some((subject, cases)) = typed else {
            let message = format!(
                "行の遷移の分類 {pointed} は、型を対象にした分類でない（書けるのは、状態 {state} の要素の型を対象にした分類）"
            );
            return Err(Some((named, message)));
        };
        if missing(subject) {
            return Err(None);
        }
        let optional = Type::Optional(Box::new(OptionalType {
            of: element.clone(),
        }));
        if !classifies::equal(subject, element) && !classifies::equal(subject, &optional) {
            let message = format!(
                "行の遷移の分類 {pointed} の対象は、状態 {state} の要素の型でも、その省略できる型でもない"
            );
            return Err(Some((named, message)));
        }
        if !cases.contains(&case.text) {
            let message = format!(
                "行の遷移のケース {} は、分類 {pointed} のケースではない（{}）",
                case.text,
                cases.join(" / ")
            );
            return Err(Some((case, message)));
        }
        Ok(pointed)
    }

    /// 行の引数の名前。ちょうど一つでなければ、ない。
    fn row_param<'p>(&self, state: &str, params: &'p [OpParam]) -> Option<&'p str> {
        let element = self.stored.get(state)?;
        let mut rows = params.iter().filter(|param| {
            classifies::equal(&param.type_, element)
                || matches!(&param.type_, Type::Case(narrowed) if classifies::equal(&narrowed.of, element))
        });
        match (rows.next(), rows.next()) {
            (Some(only), None) => Some(&only.name),
            _ => None,
        }
    }

    fn subject(&self, name: &Token, namespace: &str) -> Subject {
        let Some(entry) = target(self.names, name, namespace, Place::Unjudged) else {
            return Subject::Missing;
        };
        let pointed = fqn(&entry.namespace, &entry.name.text);
        let classify = self.classifies.get(&pointed);
        let shape = self.shapes.get(&pointed);
        match (entry.sort, classify, shape) {
            (Some(Sort::States), Some((states, cases)), _) => {
                Subject::Classify(pointed, states.clone(), cases.clone())
            }
            (Some(Sort::State), _, Some(shape)) => Subject::State(pointed, shape.clone()),
            _ => Subject::Missing,
        }
    }

    /// 組み込みの効果の、`state` と `operation`。
    fn builtin(&self, at: &Token, namespace: &str) -> BuiltinTarget {
        let (state, operation) = operated(at);
        let state = match target(self.names, &state, namespace, Place::State) {
            Some(state) => fqn(&state.namespace, &state.name.text),
            None => MISSING_STATE.to_string(),
        };
        BuiltinTarget {
            state,
            // 文法が、最後の要素を、操作に限る
            operation: operation.unwrap_or(Operation::Delete),
        }
    }

    /// ANALYZER_REQ80
    fn row(&self, as_: &Token, state: &str, params: &[OpParam], namespace: &str) -> RowTransition {
        let param = self.row_param(state, params).unwrap_or(MISSING_PARAM);
        let param = param.to_string();
        if as_.text == "else" {
            return RowTransition {
                param,
                classify: None,
                to: None,
            };
        }
        let to = elements(&as_.text).next_back().unwrap_or_default();
        let classify = self.classified(as_, state, namespace);
        RowTransition {
            param,
            classify: Some(classify.unwrap_or_else(|_| MISSING_CLASSIFY.to_string())),
            to: Some(to.to_string()),
        }
    }

    fn target(&self, written: &tree::EffectTarget, namespace: &str) -> (EffectTarget, Vec<String>) {
        match written {
            tree::EffectTarget::Builtin(builtin) => {
                let target = self.builtin(&builtin.target, namespace);
                let writes = vec![target.state.clone()];
                (EffectTarget::Builtin(target), writes)
            }
            tree::EffectTarget::Transition(transition) => {
                let (of, writes) = match self.subject(&transition.subject, namespace) {
                    Subject::Classify(name, states, _) => (name, states),
                    Subject::State(name, _) => (name.clone(), vec![name]),
                    Subject::Missing => (
                        MISSING_CLASSIFY.to_string(),
                        vec![MISSING_STATE.to_string()],
                    ),
                };
                let target = TransitionTarget {
                    of,
                    from: case_set(&transition.before),
                    to: case_set(&transition.after),
                };
                (EffectTarget::Transition(target), writes)
            }
        }
    }
}

fn any(written: &[Token]) -> bool {
    written.first().is_some_and(|name| name.text == "any")
}

fn case_set(written: &[Token]) -> CaseSet {
    if any(written) {
        return CaseSet::Any(AnyCases {});
    }
    CaseSet::Cases(ListedCases {
        cases: written.iter().map(|name| name.text.clone()).collect(),
    })
}

/// 効果の宣言の IR と、宣言の並びの番号、名前空間。
pub(crate) fn built(names: &Names) -> Vec<(usize, &str, Decl)> {
    let targets = Targets::new(names);
    let opened = Opened::new(names);
    written(names, effect_of)
        .iter()
        .map(|written| {
            let decl = written.decl;
            let (target, writes) = match &decl.type_.target {
                Some(target) => {
                    let (target, writes) = targets.target(target, written.namespace);
                    (Some(target), Some(writes))
                }
                None => (None, None),
            };
            let place = (written.file, written.namespace);
            let own = owned(&decl.params);
            let params: Vec<OpParam> = decl
                .params
                .iter()
                .map(|each| op_param(names, place, &own, each))
                .collect();
            let row = match (&decl.type_.target, &target) {
                (
                    Some(tree::EffectTarget::Builtin(tree::BuiltinEffect {
                        row: Some(as_), ..
                    })),
                    Some(EffectTarget::Builtin(builtin)),
                ) => Some(targets.row(as_, &builtin.state, &params, written.namespace)),
                _ => None,
            };
            let effect = Effect {
                uses: Vec::new(),
                name: fqn(written.namespace, &decl.name.text),
                description: described(names, written.namespace, &decl.modifiers),
                decorators: applied(names, place, "effect", &own, &decl.modifiers),
                span: span(written.file, written.start, &decl.range.end),
                project: None,
                implicit: decl.implicit.is_some(),
                params,
                throws: decl
                    .type_
                    .throws
                    .iter()
                    .flat_map(|name| opened.exceptions(name, written.namespace))
                    .collect(),
                target,
                writes,
                row,
                carried: CarriedCalls { calls: Vec::new() },
            };
            (written.order, written.namespace, Decl::Effect(effect))
        })
        .collect()
}

/// 遷移の、前か後のケースの誤り。`cases` は、対象のケース。
fn stray(
    written: &Written<'_, EffectDecl>,
    listed: &[Token],
    cases: &[String],
    side: &str,
    of: &str,
) -> Vec<ParseError> {
    if any(listed) {
        return Vec::new();
    }
    let mut found = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    for name in listed {
        let message = if !cases.contains(&name.text) {
            format!(
                "遷移の{side}のケース {} は、{of} のケースではない（{}）",
                name.text,
                cases.join(" / ")
            )
        } else if seen.contains(&name.text.as_str()) {
            format!("遷移の{side}のケースに {} が二度ある", name.text)
        } else {
            seen.push(&name.text);
            continue;
        };
        found.push(error(Rule::StateReq4, written.file, name.clone(), message));
    }
    found
}

fn transition_of<'a>(written: &Written<'a, EffectDecl>) -> Option<&'a Transition> {
    match written.decl.type_.target.as_ref()? {
        tree::EffectTarget::Transition(transition) => Some(transition),
        tree::EffectTarget::Builtin(_) => None,
    }
}

/// ANALYZER_REQ57
pub(crate) fn valid_transitions(names: &Names) -> Vec<ParseError> {
    let targets = Targets::new(names);
    let mut found = Vec::new();
    for written in written(names, effect_of) {
        let Some(transition) = transition_of(&written) else {
            continue;
        };
        let (of, cases) = match targets.subject(&transition.subject, written.namespace) {
            Subject::Missing => continue,
            Subject::Classify(name, _, cases) => (format!("classify {name}"), cases),
            Subject::State(name, shape) => {
                let cases = match shape {
                    None => continue,
                    Some(StateShape::List) => ["Empty", "HasItems"],
                    Some(StateShape::Nullable) => ["None", "Some"],
                    Some(StateShape::Single) => {
                        let message = format!(
                            "状態 {name} は single で、組み込みの分類がないので、遷移の宛先にできない"
                        );
                        let at = transition.subject.clone();
                        let error = error(Rule::StateReq4, written.file, at, message);
                        found.push(error);
                        continue;
                    }
                };
                (format!("状態 {name}"), cases.map(str::to_string).to_vec())
            }
        };
        let before = stray(&written, &transition.before, &cases, "前", &of);
        let after = stray(&written, &transition.after, &cases, "後", &of);
        found.extend(before.into_iter().chain(after));
    }
    found
}

/// ANALYZER_REQ94
pub(crate) fn valid_rows(names: &Names) -> Vec<ParseError> {
    let targets = Targets::new(names);
    let mut found = Vec::new();
    for written in written(names, effect_of) {
        let decl = written.decl;
        let Some(tree::EffectTarget::Builtin(builtin)) = &decl.type_.target else {
            continue;
        };
        let Some(as_) = &builtin.row else {
            continue;
        };
        let state = targets.builtin(&builtin.target, written.namespace).state;
        if targets.stored.get(&state).is_none_or(missing) {
            continue;
        }
        if as_.text != "else" {
            match targets.classified(as_, &state, written.namespace) {
                Ok(_) => {}
                Err(None) => continue,
                Err(Some((at, message))) => {
                    found.push(error(Rule::StateReq7, written.file, at, message));
                    continue;
                }
            }
        }
        let place = (written.file, written.namespace);
        let own = owned(&decl.params);
        let params: Vec<OpParam> = decl
            .params
            .iter()
            .map(|each| op_param(names, place, &own, each))
            .collect();
        if params.iter().any(|param| missing(&param.type_)) {
            continue;
        }
        if targets.row_param(&state, &params).is_none() {
            let message = format!(
                "行の遷移を書いた効果は、型が、状態 {state} の要素の型か、それを絞り込んだ型の引数を、ちょうど一つ持つ"
            );
            found.push(error(Rule::StateReq7, written.file, as_.clone(), message));
        }
    }
    found
}
