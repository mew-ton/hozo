#![allow(dead_code)]

use super::*;

impl Shown {
    pub fn tree(&mut self, tree: &Tree) {
        match tree {
            Tree::Model(decl) => {
                self.span("Model", &decl.range);
                self.put("Model: ");
                self.modifiers(&decl.modifiers);
                self.token(&decl.name);
                if let Some(base) = &decl.base {
                    self.put(" extends ");
                    self.token(base);
                }
                self.put(" ");
                self.block(&decl.members, Shown::member);
            }
            Tree::Scalar(decl) => {
                self.span("Scalar", &decl.range);
                self.put("Scalar: ");
                self.modifiers(&decl.modifiers);
                if let Some(ambient) = &decl.ambient {
                    self.token(ambient);
                    self.put(" ");
                }
                self.token(&decl.name);
                if let Some(base) = &decl.base {
                    self.put(" extends ");
                    self.type_expr(base);
                }
            }
            Tree::Union(decl) => {
                self.span("Union", &decl.range);
                self.put("Union: ");
                self.modifiers(&decl.modifiers);
                self.token(&decl.name);
                self.put(" ");
                self.block(&decl.members, Shown::union_member);
            }
            Tree::State(decl) => {
                self.span("State", &decl.range);
                self.put("State: ");
                self.modifiers(&decl.modifiers);
                self.token(&decl.name);
                self.put(": ");
                self.type_expr(&decl.type_);
            }
            Tree::Ambient(decl) => {
                self.span("Ambient", &decl.range);
                self.put("Ambient: ");
                self.modifiers(&decl.modifiers);
                self.token(&decl.name);
                self.put(": ");
                self.type_expr(&decl.type_);
            }
            Tree::Op(decl) => {
                self.span("Op", &decl.range);
                self.put("Op: ");
                self.modifiers_with(&decl.modifiers, decl.location.as_ref());
                self.implicit(decl.implicit.as_ref());
                self.token(&decl.name);
                self.params(&decl.params);
                if let Some(type_) = &decl.type_ {
                    self.put(" ");
                    self.fn_type(type_);
                }
                self.decl_body(decl.body.as_ref());
            }
            Tree::Read(decl) => {
                self.span("Read", &decl.range);
                self.put("Read: ");
                self.modifiers(&decl.modifiers);
                self.implicit(decl.implicit.as_ref());
                self.token(&decl.name);
                self.params(&decl.params);
                self.put(" :");
                if let Some(returns) = &decl.type_.returns {
                    self.put(" ");
                    self.type_or_keyword(returns);
                }
                if let Some(target) = &decl.type_.target {
                    self.put(" reads ");
                    self.token(target);
                }
            }
            Tree::Effect(decl) => {
                self.span("Effect", &decl.range);
                self.put("Effect: ");
                self.modifiers(&decl.modifiers);
                self.implicit(decl.implicit.as_ref());
                self.token(&decl.name);
                self.params(&decl.params);
                self.put(" ");
                self.effect_type(&decl.type_);
            }
            Tree::Exception(decl) => {
                self.span("Exception", &decl.range);
                self.put("Exception: ");
                self.modifiers(&decl.modifiers);
                self.token(&decl.name);
                self.params(&decl.params);
                if let Some(shape) = &decl.shape {
                    self.put(": ");
                    self.type_expr(shape);
                }
                self.decl_body(decl.body.as_ref());
            }
            Tree::Classify(decl) => {
                self.span("Classify", &decl.range);
                self.put("Classify: ");
                self.modifiers(&decl.modifiers);
                self.token(&decl.name);
                self.put(" of ");
                self.classify_subject(&decl.subject);
                self.put(" ");
                self.block(&decl.cases, Shown::classify_case);
            }
            Tree::Decorator(decl) => self.decorator_decl(decl),
            Tree::Bind(decl) => {
                self.span("Bind", &decl.range);
                self.put("Bind: ");
                self.token(&decl.name);
                self.put(" to ");
                self.token(&decl.target);
                self.put(".");
                self.token(&decl.wildcard);
            }
        }
    }
}
