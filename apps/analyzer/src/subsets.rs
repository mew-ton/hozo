//! 型の部分集合（ANALYZER_REQ49）。

use std::collections::HashMap;

use hozo_ir::generated::{CoreName, Literal, Type};

use crate::built::{missing, same, scalar_bases};
use crate::headed::Sort;
use crate::names::Names;
use crate::unions::arm_types;

/// 部分集合を決めるために引く宣言。
struct Sets<'a> {
    names: &'a Names,
    /// scalar の `name` から、その `base` へ。
    bases: HashMap<String, Option<Type>>,
    /// union の `name` から、アームの型へ。名前だけの union は、空。
    arms: HashMap<String, Vec<Type>>,
}

/// リテラルの値が、核の型 `core` の値か。
fn valued(literal: &Literal, core: &CoreName) -> bool {
    matches!(
        (literal, core),
        (Literal::String(_), CoreName::String)
            | (Literal::Int(_), CoreName::Int | CoreName::Float)
            | (Literal::Float(_), CoreName::Float)
            | (Literal::Boolean(_), CoreName::Boolean)
    )
}

impl Sets<'_> {
    fn sort(&self, name: &str) -> Option<Sort> {
        self.names.index().sort(name)
    }

    /// `name` の指す宣言が、アームを持つ union なら、そのアームの型。
    fn arms(&self, name: &str) -> Option<&Vec<Type>> {
        self.arms
            .get(name)
            .filter(|_| self.sort(name) == Some(Sort::Arms))
    }

    /// `name` の指す宣言が、scalar なら、その `base`。
    fn base(&self, name: &str) -> Option<&Type> {
        self.bases
            .get(name)
            .filter(|_| self.sort(name) == Some(Sort::Scalar))?
            .as_ref()
    }

    /// `entering` は、`whole` が union のとき、そのアームの型と比べてよいか（scalar の `base`、`CaseType` の `of`、配列の中の型、`OptionalType` どうしの中の型は、比べない）。
    /// `steps` は、あと何度、scalar の `base` を辿れるか（輪を、回り続けない）。
    fn within(&self, part: &Type, whole: &Type, entering: bool, steps: usize) -> bool {
        if missing(part) || missing(whole) || same(part, whole) {
            return true;
        }
        if let Type::Case(narrowed) = part {
            let kept = matches!(whole, Type::Case(wide)
                if wide.classify == narrowed.classify
                    && narrowed.cases.iter().all(|case| wide.cases.contains(case))
                    && same(&narrowed.of, &wide.of));
            if kept || self.within(&narrowed.of, whole, false, steps) {
                return true;
            }
        }
        if let (Type::Ref(named), true) = (part, steps > 0) {
            let based = self
                .base(&named.target)
                .is_some_and(|base| self.within(base, whole, false, steps - 1));
            if based {
                return true;
            }
        }
        if let (Type::Optional(inner), Type::Optional(outer)) = (part, whole) {
            if self.within(&inner.of, &outer.of, false, steps) {
                return true;
            }
        }
        match whole {
            Type::Literal(wide) => match (part, &wide.literal) {
                (Type::Literal(narrow), Literal::Float(wide)) => {
                    matches!(&narrow.literal, Literal::Int(narrow) if narrow.value as f64 == wide.value)
                }
                _ => false,
            },
            Type::Core(core) if core.name == CoreName::Unknown => match part {
                Type::Core(_) | Type::Literal(_) => true,
                Type::Ref(named) => {
                    matches!(self.sort(&named.target), Some(Sort::Model | Sort::Arms))
                }
                Type::Array(element) => self.within(&element.of, whole, false, steps),
                _ => false,
            },
            Type::Core(core) => {
                matches!(part, Type::Literal(literal) if valued(&literal.literal, &core.name))
            }
            Type::Optional(inner) => self.within(part, &inner.of, entering, steps),
            Type::Array(inner) => {
                matches!(part, Type::Array(element)
                    if self.within(&element.of, &inner.of, false, steps))
            }
            Type::Ref(named) if entering => self
                .arms(&named.target)
                .is_some_and(|arms| arms.iter().any(|arm| missing(arm) || same(arm, part))),
            _ => false,
        }
    }
}

/// ANALYZER_REQ49
pub(crate) fn subset(names: &Names, part: &Type, whole: &Type) -> bool {
    let sets = Sets {
        names,
        bases: scalar_bases(names),
        arms: arm_types(names),
    };
    sets.within(part, whole, true, sets.bases.len())
}
