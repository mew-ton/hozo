//! `bind` が、呼び出しで埋める位置（ANALYZER_REQ69）。

use std::collections::HashMap;

use hozo_ir::generated::{Atom, Bind, BoundPosition, CallArg, Decl, Model, StateShape, Type};

use crate::built::{missing, same};

/// 位置を決めるのに見る、プログラムの宣言。
pub(crate) struct Binding<'a> {
    pub(crate) binds: &'a [Bind],
    /// 名前から、その名前の宣言へ。
    pub(crate) firsts: &'a HashMap<String, Decl>,
    /// 宣言の名前から、その名前空間へ。
    pub(crate) spaces: &'a HashMap<String, String>,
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
        found: &mut Vec<Vec<String>>,
    ) {
        let inner = bare(type_);
        if !missing(inner) && same(inner, element) {
            found.push(path.clone());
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
    fn positions(&self, bind: &Bind, callee: &str) -> Vec<Vec<String>> {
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

    /// 名前空間 `namespace` の op か `decorator fn` の本体で、引数 `args` を書いて、op `callee` を呼ぶ呼び出しの、`bind` が埋める位置。
    pub(crate) fn bound(
        &self,
        namespace: &str,
        callee: &str,
        args: &[CallArg],
    ) -> Vec<BoundPosition> {
        let mut found: Vec<BoundPosition> = Vec::new();
        for bind in self.binds.iter().filter(|bind| bind.namespace == namespace) {
            for path in self.positions(bind, callee) {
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
}
