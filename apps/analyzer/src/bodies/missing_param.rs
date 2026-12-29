use super::*;

pub(super) const MISSING_PARAM: &str = "$missing:param";

pub(super) fn param_names(params: &[OpParam]) -> Vec<String> {
    params.iter().map(|param| param.name.clone()).collect()
}

/// 絞り込んだ型は、絞り込む前の型。ほかは、その型。
pub(super) fn widened(type_: &Type) -> &Type {
    match type_ {
        Type::Case(narrowed) => widened(&narrowed.of),
        other => other,
    }
}

/// 絞り込みを、どれも外した型（並びの中も）。
pub(super) fn unnarrowed(type_: &Type) -> Type {
    match type_ {
        Type::Case(narrowed) => unnarrowed(&narrowed.of),
        Type::Array(inner) => Type::Array(Box::new(ArrayType {
            of: unnarrowed(&inner.of),
        })),
        other => other.clone(),
    }
}

/// state の型 `type_` の、state の値の型: 並びの中の、省略できる型は、その中の型。
pub(super) fn held(type_: &Type) -> Type {
    match type_ {
        Type::Array(rows) => Type::Array(Box::new(ArrayType {
            of: bare(&rows.of).clone(),
        })),
        other => other.clone(),
    }
}

/// 書いた値の、初めから終わりまでを、字句一つにしたもの。
pub(super) fn value_token(atom: &tree::Atom) -> Token {
    let text = |primary: &tree::Primary| match primary {
        tree::Primary::Path(token) | tree::Primary::Literal(token) | tree::Primary::None(token) => {
            token.text.clone()
        }
        tree::Primary::Record(_) => "{…}".to_string(),
        tree::Primary::List(_) => "[…]".to_string(),
    };
    let texts: Vec<String> = atom.terms.iter().map(text).collect();
    let first = atom.terms.first().map(primary_range);
    let last = atom.terms.last().map(primary_range);
    match (first, last) {
        (Some(first), Some(last)) => Token {
            text: texts.join(" ?? "),
            range: Range {
                start: first.start.clone(),
                end: last.end.clone(),
            },
        },
        _ => unreachable!("an atom has a term"),
    }
}

/// 書いた式の、初めから終わりまでを、字句一つにしたもの。
pub(super) fn expr_token(expr: &tree::Expr) -> Token {
    match expr {
        tree::Expr::Atom(atom) => value_token(atom),
        tree::Expr::Call(call) => Token {
            text: call.name.text.clone(),
            range: call.range.clone(),
        },
        tree::Expr::Match(found) => Token {
            text: "match".to_string(),
            range: found.range.clone(),
        },
    }
}

/// 受ける側の型の位置に書いた式と、その入るアームと、式の型。
pub(super) type Placed = (Expr, Option<ArmRef>, Option<Type>);

/// 式が、値を持つか。
#[derive(PartialEq)]
pub(super) enum Holds {
    Value,
    /// 値がない。
    Void,
    /// 返らない。
    Never,
    /// 決まらない: 代わりの名前の呼び出しと、包む相手の呼び出しと、返るブロック。
    Unsettled,
}

/// 型をそろえるときの、要素か、アームの本体の、数え方。
pub(super) enum Part {
    Typed(Type),
    /// リテラル: その核の型。
    Plain(Type),
    Record,
    /// 型の決まらない並び。
    Loose(Atom),
    /// 値のない本体。
    Void,
    /// `none`: そろえた型を、省略できる型にする。
    Absent,
    /// 数えない。
    Skipped,
    /// 型を持たない: そろわない。
    Untyped,
}

/// リテラルの、核の型。
pub(super) fn core(literal: &Literal) -> Type {
    let name = match literal {
        Literal::String(_) => CoreName::String,
        Literal::Int(_) => CoreName::Int,
        Literal::Float(_) => CoreName::Float,
        Literal::Boolean(_) => CoreName::Boolean,
        Literal::Duration(_) => CoreName::Duration,
    };
    Type::Core(CoreType { name })
}

/// 見えている名前。
#[derive(Clone)]
pub(super) struct Local {
    pub(super) name: String,
    /// `catch` の名前か。
    pub(super) caught: bool,
    pub(super) type_: Option<Type>,
    /// `val` の、そのブロックの文の中の番号。
    pub(super) at: Option<usize>,
    /// 型を、集める文の式から決めたか。
    pub(super) gathered: bool,
    /// 集める文の式の型が、等しくなかったか: そこから後ろでは、型を持たない。
    pub(super) mixed: bool,
    /// 型を書いた `val` か。
    pub(super) written: bool,
    /// 型を書かない `val` に入れる式のうち、比べる型を持つ、最初のものの、比べる型。
    pub(super) first: Option<Type>,
    /// その名前を宣言した字句。
    pub(super) declared: Option<Token>,
}

/// 名前の指す宣言。
pub(super) struct Pointed {
    pub(super) sort: Sort,
    pub(super) name: String,
    /// 書いた所と、別の名前空間の宣言か。
    pub(super) foreign: bool,
    /// `export` が付いているか。
    pub(super) exported: bool,
}

/// 名前を探した結果。
pub(super) enum Looked {
    Decl(Pointed),
    /// 頭に誤りのある宣言を指すか、指す宣言が、一つに決まらない。
    Unsettled,
    Nothing,
}

/// 名前の、宣言の部分を探した結果。
pub(super) enum Rooted {
    /// 宣言の部分が指す宣言と、その要素の数。
    Decl(Pointed, usize),
    /// 探す途中に、頭に誤りのある宣言を指すか、指す宣言が、一つに決まらない先頭がある。
    Unsettled,
    Nothing,
}

/// 値の、根: 見えている名前（`locals` の番号）か、state か、ambient。
#[derive(Clone, PartialEq)]
pub(super) enum Root {
    Local(usize),
    State(String),
    Ambient(String),
}

/// 囲むアームが絞り込んだ対象と、アームの中の型。
pub(super) struct Narrowed {
    pub(super) root: Root,
    pub(super) path: Vec<String>,
    pub(super) type_: Type,
}

/// 囲む `catch` か、その名前を対象にした `match` のアームが、受ける例外。
pub(super) struct Caught {
    pub(super) name: String,
    pub(super) exceptions: Vec<String>,
    /// アームが、残りのケースを含むか。
    pub(super) rest: bool,
    /// 受ける例外が、決まらないか: 分類が、見つからないか、アームのケースに、分類にないものがある。
    pub(super) unsettled: bool,
}

/// 絞り込める値の、根と要素。
pub(super) type Key = (Root, Vec<String>);

/// `match` の対象。
pub(super) enum Over {
    Caught(String),
    /// 値の対象の、絞り込める値と、外の型。
    Value(Option<Key>, Option<Type>),
    Owned,
}

pub(super) fn primary_range(primary: &tree::Primary) -> &Range {
    match primary {
        tree::Primary::Path(token) | tree::Primary::Literal(token) | tree::Primary::None(token) => {
            &token.range
        }
        tree::Primary::Record(record) => &record.range,
        tree::Primary::List(list) => &list.range,
    }
}

/// `name` を左に書いた集める文が、文の並びにあるか。同じ名前を宣言し直した後ろは、見ない。
pub(super) fn collects(name: &str, statements: &[tree::Stmt]) -> bool {
    let in_arms = |arms: &tree::MatchArms| {
        let bodies = arms.arms.iter().map(|arm| &arm.body);
        bodies.chain(arms.rest.iter().map(|arm| &arm.body)).any(
            |body| matches!(body, tree::ArmBody::Block(block) if collects(name, &block.statements)),
        )
    };
    let in_expr =
        |expr: &tree::Expr| matches!(expr, tree::Expr::Match(found) if in_arms(&found.body));
    for statement in statements {
        match &statement.form {
            tree::StmtForm::Val(decl) => {
                if decl.value.as_ref().is_some_and(in_expr) {
                    return true;
                }
                if decl.names.iter().any(|each| each.name.text == name) {
                    return false;
                }
            }
            tree::StmtForm::Collect(found) => {
                if found.name.text == name || in_expr(&found.value) {
                    return true;
                }
            }
            tree::StmtForm::Assign(found) => {
                if in_expr(&found.value) {
                    return true;
                }
            }
            tree::StmtForm::Return(expr) => {
                if in_expr(expr) {
                    return true;
                }
            }
            tree::StmtForm::Call(_) => {}
            tree::StmtForm::Match(found) => {
                if in_arms(&found.body) {
                    return true;
                }
            }
            tree::StmtForm::Disjoint(found) => {
                let found = found.arms.iter().any(|arm| match arm {
                    tree::Arm::Block(block) => collects(name, &block.statements),
                    tree::Arm::Single(single) => collects(name, std::slice::from_ref(single)),
                });
                if found {
                    return true;
                }
            }
            tree::StmtForm::For(found) => {
                if found.variable.text != name && collects(name, &found.body.statements) {
                    return true;
                }
            }
            tree::StmtForm::Try(found) => {
                let handled = found.caught.text != name
                    && match &found.handler {
                        tree::Handler::Block(block) => collects(name, &block.statements),
                        tree::Handler::Arms(arms) => in_arms(&arms.body),
                    };
                if collects(name, &found.body.statements) || handled {
                    return true;
                }
            }
        }
    }
    false
}
