//! `bind` が、呼び出しで埋める位置（ANALYZER_REQ69）と、その位置の判定（ANALYZER_REQ95）。

use std::collections::HashMap;

use hozo_ir::generated::{Atom, Bind, BoundPosition, CallArg, Decl, Model, StateShape, Type};

use crate::built::{missing, same};
use crate::generated::{ParseError, Rule, Token};
use crate::message::error;

/// 位置を決めるのに見る、プログラムの宣言。
pub(crate) struct Binding<'a> {
    pub(crate) binds: &'a [Bind],
    /// 名前から、その名前の宣言へ。
    pub(crate) firsts: &'a HashMap<String, Decl>,
    /// 宣言の名前から、その名前空間へ。
    pub(crate) spaces: &'a HashMap<String, String>,
}

/// `bind` が、op に当たる位置一つ。
struct Position {
    path: Vec<String>,
    /// 位置の型が、省略できるか。
    optional: bool,
}

fn bare(type_: &Type) -> &Type {
    match type_ {
        Type::Optional(inner) => &inner.of,
        other => other,
    }
}

/// 値が、残りの `path` を明示するか。
fn explicit(value: &Atom, rest: &[String]) -> bool {
    match (rest.split_first(), value) {
        (None, _) => true,
        (Some((first, rest)), Atom::Record(record)) => record
            .fields
            .iter()
            .find(|field| field.name == *first)
            .is_some_and(|field| explicit(&field.value, rest)),
        (Some(_), _) => true,
    }
}

impl Binding<'_> {
    fn model(&self, type_: &Type) -> Option<&Model> {
        let Type::Ref(pointed) = type_ else {
            return None;
        };
        match self.firsts.get(&pointed.target) {
            Some(Decl::Model(model)) => Some(model),
            _ => None,
        }
    }

    /// `path` と、型 `type_` から、型 `element` の位置を集める。`visiting` は、いま辿っている最中の model。
    fn collect(
        &self,
        path: &mut Vec<String>,
        type_: &Type,
        element: &Type,
        visiting: &mut Vec<String>,
        found: &mut Vec<Position>,
    ) {
        let inner = bare(type_);
        if !missing(inner) && same(inner, element) {
            found.push(Position {
                path: path.clone(),
                optional: matches!(type_, Type::Optional(_)),
            });
            return;
        }
        let Some(model) = self.model(inner) else {
            return;
        };
        if visiting.contains(&model.name) {
            return;
        }
        visiting.push(model.name.clone());
        for field in &model.fields {
            path.push(field.name.clone());
            self.collect(path, &field.type_, element, visiting, found);
            path.pop();
        }
        visiting.pop();
    }

    /// `bind` が、op `callee` に当たる位置。
    fn positions(&self, bind: &Bind, callee: &str) -> Vec<Position> {
        let mut found = Vec::new();
        let (Some(Decl::Op(op)), Some(space)) = (self.firsts.get(callee), self.spaces.get(callee))
        else {
            return found;
        };
        let target = &bind.target.namespace;
        let below = || {
            space
                .strip_prefix(target.as_str())
                .is_some_and(|rest| rest.starts_with('.'))
        };
        if space != target && !(bind.target.deep && below()) {
            return found;
        }
        if *space != bind.namespace && !op.exported {
            return found;
        }
        let Some(Decl::State(state)) = self.firsts.get(&bind.state) else {
            return found;
        };
        if state.shape == StateShape::List {
            return found;
        }
        for param in &op.params {
            let mut path = vec![param.name.clone()];
            self.collect(
                &mut path,
                &param.type_,
                &state.element,
                &mut Vec::new(),
                &mut found,
            );
        }
        found
    }

    /// 名前空間 `viewer` の `bind` すべてが、op `callee` に当たる位置（ANALYZER_REQ106）。
    pub(crate) fn seen_from(&self, viewer: &str, callee: &str) -> Vec<BoundPosition> {
        self.bound(viewer, callee, &[])
    }

    /// 名前空間 `namespace` の宣言の、配線の本体で、引数 `args` を書いて、op `callee` を呼ぶ呼び出しの、`bind` が埋める位置。
    pub(crate) fn bound(
        &self,
        namespace: &str,
        callee: &str,
        args: &[CallArg],
    ) -> Vec<BoundPosition> {
        let mut found: Vec<BoundPosition> = Vec::new();
        for bind in self.binds.iter().filter(|bind| bind.namespace == namespace) {
            for Position { path, .. } in self.positions(bind, callee) {
                let given = args.iter().find(|arg| arg.param == path[0]);
                if given.is_some_and(|arg| explicit(&arg.value, &path[1..])) {
                    continue;
                }
                if found.iter().any(|before| before.path == path) {
                    continue;
                }
                found.push(BoundPosition {
                    path,
                    state: bind.state.clone(),
                });
            }
        }
        found
    }

    /// ANALYZER_REQ95。`ops` は、見る op の名前、`sites` は、`binds` と同じ並びの、ファイルと、状態の名前の字句。
    pub(crate) fn mistaken(&self, ops: &[&str], sites: &[(&str, &Token)]) -> Vec<ParseError> {
        let joined = |paths: &[&Position]| {
            let paths: Vec<String> = paths.iter().map(|each| each.path.join(".")).collect();
            paths.join("、")
        };
        let mut found = Vec::new();
        for (at, bind) in self.binds.iter().enumerate() {
            let (file, name) = sites[at];
            let nullable = matches!(
                self.firsts.get(&bind.state),
                Some(Decl::State(state)) if state.shape == StateShape::Nullable
            );
            for op in ops {
                let positions = self.positions(bind, op);
                let all: Vec<&Position> = positions.iter().collect();
                if positions.len() >= 2 {
                    let message = format!(
                        "bind {} は、{op} の二つ以上の位置に当たる（{}）。意味の違う値には、別の型を付ける",
                        bind.state,
                        joined(&all)
                    );
                    found.push(error(Rule::BindReq1, file, name.clone(), message));
                } else if nullable && positions.iter().any(|each| !each.optional) {
                    let message = format!(
                        "bind {} は、nullable で、空になりうるが、{op} の位置 {} は、省略できない",
                        bind.state,
                        joined(&all)
                    );
                    found.push(error(Rule::BindReq2, file, name.clone(), message));
                }
                let same_space = |before: &&Bind| before.namespace == bind.namespace;
                for before in self.binds[..at].iter().filter(same_space) {
                    let theirs = self.positions(before, op);
                    let taken = |each: &&Position| theirs.iter().any(|one| one.path == each.path);
                    let shared: Vec<&Position> = positions.iter().filter(taken).collect();
                    if shared.is_empty() {
                        continue;
                    }
                    let message = format!(
                        "bind {} と、bind {} が、{op} の同じ位置 {} に当たる",
                        bind.state,
                        before.state,
                        joined(&shared)
                    );
                    found.push(error(Rule::BindReq5, file, name.clone(), message));
                }
            }
        }
        found
    }
}
