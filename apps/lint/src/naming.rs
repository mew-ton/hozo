//! 名前の書き方（NAME_REQ1）。

use hozo_ir::generated::{Decl, Program};

use crate::generated::{LintError, Rule};
use crate::{error, find};

/// 名前の頭の文字の決まり。
enum Head {
    Upper,
    Lower,
    Free,
}

/// 宣言の名前と、分類のケースの名前のうち、書き方が、種類に合わないもの。
///
/// 見ないのは、語彙の宣言と、その場で書いた model と、同じ FQN の宣言のうち、IR で二つ目からのもの（名前一つに、一度）。
pub(crate) fn misnamed(program: &Program, unit: &Decl) -> Vec<LintError> {
    let first = find::decl(program, find::name(unit));
    if find::vocabulary(unit) || first.is_some_and(|first| find::span(first) != find::span(unit)) {
        return Vec::new();
    }
    let head = match unit {
        Decl::Model(model) if model.synthesized_from.is_some() => return Vec::new(),
        Decl::Model(_)
        | Decl::Scalar(_)
        | Decl::Exception(_)
        | Decl::Union(_)
        | Decl::Classify(_) => Head::Upper,
        Decl::State(_) | Decl::Op(_) | Decl::Effect(_) | Decl::Read(_) | Decl::Decorator(_) => {
            Head::Lower
        }
        Decl::Ambient(_) => Head::Free,
    };
    let fqn = find::name(unit);
    let local = fqn.rsplit('.').next().unwrap_or(fqn);
    let mut errors = Vec::new();
    if let Some(message) = mistake(find::kind(unit), local, &head) {
        errors.push(error(Rule::NameReq1, find::span(unit), message));
    }
    if let Decl::Classify(classify) = unit {
        for case in &classify.cases {
            if let Some(message) = mistake("classify のケース", &case.name, &Head::Upper) {
                errors.push(error(Rule::NameReq1, &case.span, message));
            }
        }
    }
    errors
}

/// 名前 `name` の書き方の誤りの文。合っていれば `None`。
fn mistake(what: &str, name: &str, head: &Head) -> Option<String> {
    let first = name.chars().next()?;
    if first == '_' {
        return Some(format!("{what} の名前 {name} は _ で始めない"));
    }
    match head {
        Head::Upper if !first.is_uppercase() => {
            Some(format!("{what} の名前 {name} は UpperCamelCase で書く"))
        }
        Head::Lower if !first.is_lowercase() => {
            Some(format!("{what} の名前 {name} は lowerCamelCase で書く"))
        }
        _ => None,
    }
}
