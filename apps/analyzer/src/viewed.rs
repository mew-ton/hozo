//! 名前空間から見た、op の関数の型と、合成した model（ANALYZER_REQ106）。

use std::collections::HashMap;

use hozo_ir::generated::{
    BoundPosition, Decl, Model, Op, OpParam, OptionalType, Program, RefType, Span, Type,
    ViewedSignature, ViewedSignatures,
};

use crate::binds::Binding;
use crate::bodies::{firsts, spaces};
use crate::generated::Viewed;
use crate::signed;

/// op 一つの引数から、`bound` の位置を除く。
struct Removing<'a> {
    firsts: &'a HashMap<String, Decl>,
    bound: &'a [BoundPosition],
    /// 合成する model の名前の頭: `<viewer>.<op の名前の最後の要素>`。
    prefix: String,
    op: &'a str,
    synthesized: Vec<Decl>,
}

impl Removing<'_> {
    fn is_bound(&self, path: &[String]) -> bool {
        self.bound.iter().any(|position| position.path == path)
    }

    fn bound_below(&self, path: &[String]) -> bool {
        self.bound
            .iter()
            .any(|position| position.path.starts_with(path))
    }

    fn model(&self, type_: &Type) -> Option<&Model> {
        let inner = match type_ {
            Type::Optional(optional) => &optional.of,
            other => other,
        };
        let Type::Ref(pointed) = inner else {
            return None;
        };
        match self.firsts.get(&pointed.target) {
            Some(Decl::Model(model)) => Some(model),
            _ => None,
        }
    }

    fn removed(&mut self, path: &[String], type_: &Type, span: &Span) -> Type {
        let Some(model) = self
            .model(type_)
            .filter(|_| self.bound_below(path))
            .cloned()
        else {
            return type_.clone();
        };
        let name = format!("{}${}", self.prefix, path.join("$"));
        // 親を、中の model の前に並べるために、場所を先に取る。
        let at = self.synthesized.len();
        self.synthesized.push(Decl::Model(model.clone()));
        let mut fields = Vec::new();
        for field in &model.fields {
            let mut below = path.to_vec();
            below.push(field.name.clone());
            if self.is_bound(&below) {
                continue;
            }
            let mut kept = field.clone();
            kept.type_ = self.removed(&below, &field.type_, &field.span);
            fields.push(kept);
        }
        self.synthesized[at] = Decl::Model(Model {
            name: name.clone(),
            description: None,
            decorators: vec![],
            span: span.clone(),
            project: None,
            uses: vec![],
            exported: false,
            fields,
            index: None,
            extends: None,
            synthesized_from: Some(self.op.to_string()),
        });
        let pointed = Type::Ref(RefType { target: name });
        match type_ {
            Type::Optional(_) => Type::Optional(Box::new(OptionalType { of: pointed })),
            _ => pointed,
        }
    }

    fn params(&mut self, op: &Op) -> Vec<OpParam> {
        let mut found = Vec::new();
        for param in &op.params {
            let path = [param.name.clone()];
            if self.is_bound(&path) {
                continue;
            }
            let mut kept = param.clone();
            kept.type_ = self.removed(&path, &param.type_, &param.span);
            found.push(kept);
        }
        found
    }
}

pub(crate) fn viewed(program: &Program, viewer: &str) -> Viewed {
    let mut decls: Vec<(usize, &str, Decl)> = Vec::new();
    for namespace in &program.namespaces {
        for decl in &namespace.decls {
            decls.push((0, &namespace.name, decl.clone()));
        }
    }
    let firsts = firsts(&decls);
    let binding = Binding {
        binds: &program.binds,
        firsts: &firsts,
        spaces: &spaces(&decls),
    };
    let mut signatures = signed::seen_from(&decls, viewer);
    let mut ops = ViewedSignatures(Default::default());
    let mut synthesized = Vec::new();
    for (_, _, decl) in &decls {
        let Decl::Op(op) = decl else { continue };
        let Some(signature) = signatures.remove(&op.name) else {
            continue;
        };
        let bound = binding.seen_from(viewer, &op.name);
        let last = op.name.rsplit('.').next().unwrap_or(&op.name);
        let mut removing = Removing {
            firsts: &firsts,
            bound: &bound,
            prefix: format!("{viewer}.{last}"),
            op: &op.name,
            synthesized: Vec::new(),
        };
        let params = removing.params(op);
        synthesized.append(&mut removing.synthesized);
        let seen = ViewedSignature {
            exceptions: signature.exceptions,
            effects: signature.effects,
            relations: signature.relations,
            success_effects: signature.success_effects,
            reads: signature.reads,
            pure: signature.pure,
            params,
            bound,
        };
        ops.0.insert(op.name.clone(), seen);
    }
    Viewed { ops, synthesized }
}
