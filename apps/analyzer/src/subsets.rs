//! 型の部分集合（ANALYZER_REQ49）。

use std::collections::HashMap;

use hozo_ir::generated::{CoreName, Literal, Type};

use crate::built::{missing, scalar_bases};
use crate::headed::Sort;
use crate::names::Names;
use crate::unions::arm_types;

/// 部分集合を決めるために引く宣言。
struct Sets<'a> {
    names: &'a Names,
    /// scalar の `name` から、その `base` へ。
    bases: HashMap<String, Option<Type>>,
    /// アームを持つ union の `name` から、アームの型へ。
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
            | (Literal::Duration(_), CoreName::Duration)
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

    /// 形を、仕様が知らない値に、なれる型か。
    fn open(&self, part: &Type) -> bool {
        match part {
            Type::Core(_) | Type::Literal(_) => true,
            Type::Ref(named) => matches!(self.sort(&named.target), Some(Sort::Model | Sort::Arms)),
            Type::Array(inner) => self.open(&inner.of),
            _ => false,
        }
    }

    /// `entering` は、union の行を使えるか。`steps` は、あと何度、scalar の `base` を辿れるか（輪を、回り続けない）。
    fn within(&self, part: &Type, whole: &Type, entering: bool, steps: usize) -> bool {
        if missing(part) || missing(whole) || part == whole {
            return true;
        }
        if let (Type::Ref(named), true) = (part, steps > 0) {
            let based = self
                .base(&named.target)
                .is_some_and(|base| self.within(base, whole, entering, steps - 1));
            if based {
                return true;
            }
        }
        match whole {
            Type::Core(core) if core.name == CoreName::Unknown => self.open(part),
            Type::Core(core) => {
                matches!(part, Type::Literal(literal) if valued(&literal.literal, &core.name))
            }
            Type::Optional(inner) => {
                !matches!(part, Type::Optional(_)) && self.within(part, &inner.of, entering, steps)
            }
            Type::Array(inner) => {
                matches!(part, Type::Array(element)
                    if self.within(&element.of, &inner.of, false, steps))
            }
            Type::Ref(named) if entering && !matches!(part, Type::Optional(_) | Type::Array(_)) => {
                self.arms(&named.target)
                    .is_some_and(|arms| arms.iter().any(|arm| self.within(part, arm, false, steps)))
            }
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
