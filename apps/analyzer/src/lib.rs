//! IR 生成。設計は `spec/analyzer.hozo`。
//!
//! 葉と、分類の述語の中身は、役目ごとのモジュールが持つ: 字句（`lexeme`）、字句の並びを分ける（`ranges`）、説明のコメントの
//! 中のタグ（`tags`）、字句の順序（`grammar`）、配線の本体（`wiring`）、宣言の表（`table`）、宣言の中の名前（`rivals`）、名前の解決（`resolve`）。[`Analyzer`] は、生成した口（`generated` の trait）を、それらにつなぐ。

use std::rc::Rc;

use hozo_common::generated::SourceFile;
use hozo_runtime::Error;

use generated::{
    Block, Boundary, CaseTyping, Chunk, ClassifySubject, Cursor, Declaration, DecoratorDecl,
    DecoratorsRead, EffectType, Enclosed, Entry, Fault, FnTypeRead, Group, Kind, ModelMember, Role,
    Scope, Scoping, Step, Token, TypeRead, Violation, WiringRead, Word,
};
use lexeme::Lexeme;

#[rustfmt::skip]
pub mod generated;
mod grammar;
mod lexeme;
mod ranges;
mod resolve;
mod rivals;
mod table;
mod tags;
mod wiring;

/// 葉と、分類の述語の実装。
pub struct Analyzer;

impl generated::Leaves for Analyzer {
    fn tokens(&self, file: &SourceFile) -> Result<Cursor, Error> {
        let (rest, end) = lexeme::tokens(&file.content);
        Ok(Cursor {
            rest,
            end: lexeme::empty_token(end),
        })
    }

    fn scopes(&self, tokens: &Cursor) -> Result<Scoping, Error> {
        Ok(ranges::scopes(tokens))
    }

    fn chunks(&self, scope: &Scope) -> Result<Vec<Chunk>, Error> {
        Ok(ranges::chunks(scope))
    }

    fn tag_violations(&self, modifiers: &Cursor) -> Result<Vec<Violation>, Error> {
        Ok(tags::violations(modifiers, false))
    }

    fn plain_tag_violations(&self, modifiers: &Cursor) -> Result<Vec<Violation>, Error> {
        Ok(tags::violations(modifiers, true))
    }

    fn enclosed(&self, at: &Cursor) -> Result<Enclosed, Error> {
        let (inside, next) = grammar::enclosed(at)?;
        Ok(Enclosed { inside, next })
    }

    fn separated(&self, at: &Cursor) -> Result<Vec<Cursor>, Error> {
        Ok(grammar::separated(at))
    }

    fn step(&self, at: &Cursor) -> Result<Step, Error> {
        let (token, next) = match at.rest.split_first() {
            Some((token, rest)) => (
                token.clone(),
                Cursor {
                    rest: rest.to_vec(),
                    end: at.end.clone(),
                },
            ),
            None => (at.end.clone(), at.clone()),
        };
        grammar::lexical(&token)?;
        Ok(Step { token, next })
    }

    fn type_expr(&self, at: &Cursor) -> Result<TypeRead, Error> {
        let (expr, next) = grammar::type_expr_at(at)?;
        Ok(TypeRead { expr, next })
    }

    fn decorators(&self, at: &Cursor) -> Result<DecoratorsRead, Error> {
        let (decorators, next) = grammar::decorators_at(at)?;
        Ok(DecoratorsRead { decorators, next })
    }

    fn order_message(&self, expected: &String, found: &Token) -> Result<String, Error> {
        let came = if found.text.is_empty() {
            "字句の並びの終わり".to_string()
        } else {
            shown(found)
        };
        Ok(format!(
            "字句の順序が、文法と違う。来るはずのもの: {expected}。来たもの: {came}"
        ))
    }

    fn unreadable_message(&self, found: &Token) -> Result<String, Error> {
        Ok(format!("字句として読めない文字の並び: {}", shown(found)))
    }

    fn range_message(&self, found: &Token) -> Result<String, Error> {
        Ok(format!(
            "型の範囲を超えるリテラル: {}（整数は、64 ビット符号付きの範囲。duration は、ナノ秒で同じ範囲）",
            shown(found)
        ))
    }

    fn duplicates(&self, table: &Vec<Entry>, known: &Vec<Entry>) -> Result<Vec<Entry>, Error> {
        Ok(table::duplicates(table, known))
    }

    fn core_named(&self, table: &Vec<Entry>) -> Result<Vec<Entry>, Error> {
        Ok(table::core_named(table))
    }

    fn folded(&self, name: &Token) -> Result<String, Error> {
        Ok(table::folded(&name.text))
    }

    fn rivals(&self, tree: &generated::Tree) -> Result<Vec<generated::Rival>, Error> {
        Ok(rivals::rivals(tree))
    }

    fn rival_message(&self, rival: &generated::Rival) -> Result<String, Error> {
        Ok(format!(
            "同じ宣言の中に、同じか、大文字と小文字と `_` だけが違う名前が、前にある: {}",
            shown(&rival.name)
        ))
    }

    fn uses(&self, tree: &generated::Tree) -> Result<Vec<Token>, Error> {
        Ok(resolve::uses(tree))
    }

    fn lookup(
        &self,
        name: &Token,
        placed: &generated::Placed,
        spec: &generated::FileRead,
        vocabulary: &generated::FileRead,
    ) -> Result<generated::Lookup, Error> {
        Ok(resolve::lookup(name, placed, spec, vocabulary))
    }

    fn missing_message(&self, name: &Token) -> Result<String, Error> {
        Ok(format!("{} が見つからない", shown(name)))
    }

    fn ambiguous_message(&self, name: &Token) -> Result<String, Error> {
        Ok(format!(
            "{} は、名前空間の名前でも、宣言でもある所を通り、曖昧",
            shown(name)
        ))
    }

    fn similar(&self, table: &Vec<Entry>, known: &Vec<Entry>) -> Result<Vec<Entry>, Error> {
        Ok(table::similar(table, known))
    }

    fn similar_message(&self, name: &Token) -> Result<String, Error> {
        Ok(format!(
            "同じスコープに、大文字と小文字と `_` だけが違う名前の宣言が、前にある: {}",
            shown(name)
        ))
    }

    fn claimed(
        &self,
        spaces: &Vec<generated::Space>,
        vocabulary: &Vec<generated::Space>,
    ) -> Result<Vec<generated::Space>, Error> {
        Ok(table::claimed(spaces, vocabulary))
    }

    fn outermost(&self, spaces: &Vec<generated::Space>) -> Result<Vec<generated::Space>, Error> {
        Ok(table::outermost(spaces))
    }

    fn claimed_message(&self, space: &generated::Space) -> Result<String, Error> {
        Ok(format!(
            "語彙の名前空間か、その下に、仕様の名前空間のブロックを書いている: {}",
            space.heading.name
        ))
    }

    fn duplicate_message(&self, name: &Token) -> Result<String, Error> {
        Ok(format!(
            "同じスコープに、同じ名前の宣言が、前にある: {}",
            shown(name)
        ))
    }

    fn vocabulary_duplicate_message(&self, name: &Token) -> Result<String, Error> {
        Ok(format!(
            "語彙の、同じスコープに、同じ名前の宣言が、前にある: {}",
            shown(name)
        ))
    }

    fn core_name_message(&self, name: &Token) -> Result<String, Error> {
        Ok(format!(
            "核の型と形の名前は、型と分類の宣言の名前にできない: {}",
            shown(name)
        ))
    }

    fn member_sequence(&self, owner: &Chunk) -> Result<(), Error> {
        grammar::member_sequence(owner)
    }

    fn op_type(&self, at: &Cursor) -> Result<FnTypeRead, Error> {
        let (type_, next) = grammar::op_type_at(at)?;
        Ok(FnTypeRead { type_, next })
    }

    fn effect_type(&self, at: &Cursor) -> Result<EffectType, Error> {
        grammar::effect_type_at(at)
    }

    fn classify_subject(&self, at: &Cursor) -> Result<ClassifySubject, Error> {
        grammar::classify_subject_at(at)
    }

    fn case_typings(&self, at: &Cursor) -> Result<Vec<CaseTyping>, Error> {
        grammar::case_typings_at(at)
    }

    fn decorator_head(
        &self,
        chunk: &Chunk,
        named: &Step,
        body: &Option<Block>,
    ) -> Result<DecoratorDecl, Error> {
        grammar::decorator_head(chunk, named, body.clone())
    }

    fn wiring_body(&self, owner: &Chunk) -> Result<WiringRead, Error> {
        wiring::wiring_body(owner)
    }
}

/// メッセージに出す、字句の文字: 最初の行の、頭の 40 文字まで。
fn shown(token: &Token) -> String {
    let line = token.text.lines().next().unwrap_or("");
    let head: String = line.chars().take(40).collect();
    let cut = if head.len() < token.text.len() {
        "…"
    } else {
        ""
    };
    format!("`{head}{cut}`")
}

/// 分類 `Role` の条件: 字句の種類（[`lexeme::lexeme`]）と、記号の文字。
fn role(token: &Token) -> Role {
    let text = token.text.as_str();
    match lexeme::lexeme(text) {
        Lexeme::End => Role::Nothing,
        Lexeme::DocComment => Role::DocComment,
        Lexeme::Word => Role::Word,
        Lexeme::Ident => Role::Naming,
        Lexeme::Name if lexeme::is_qualified_name(text) => Role::Qualified,
        Lexeme::Symbol => match text {
            ":" => Role::Colon,
            "{" => Role::ScopeOpen,
            "}" => Role::ScopeClose,
            ";" => Role::Terminator,
            "[" => Role::BracketOpen,
            "]" => Role::BracketClose,
            "." => Role::Dot,
            "*" | "**" => Role::Wildcard,
            _ => Role::Other,
        },
        _ => Role::Other,
    }
}

impl generated::GroupCases for Analyzer {
    fn typed(&self, v: &Entry) -> Result<bool, Error> {
        Ok(table::group(v) == Some(Group::Typed))
    }
    fn applied(&self, v: &Entry) -> Result<bool, Error> {
        Ok(table::group(v) == Some(Group::Applied))
    }
}

impl generated::RoleCases for Analyzer {
    fn word(&self, v: &Token) -> Result<bool, Error> {
        Ok(role(v) == Role::Word)
    }
    fn naming(&self, v: &Token) -> Result<bool, Error> {
        Ok(role(v) == Role::Naming)
    }
    fn qualified(&self, v: &Token) -> Result<bool, Error> {
        Ok(role(v) == Role::Qualified)
    }
    fn doc_comment(&self, v: &Token) -> Result<bool, Error> {
        Ok(role(v) == Role::DocComment)
    }
    fn colon(&self, v: &Token) -> Result<bool, Error> {
        Ok(role(v) == Role::Colon)
    }
    fn scope_open(&self, v: &Token) -> Result<bool, Error> {
        Ok(role(v) == Role::ScopeOpen)
    }
    fn scope_close(&self, v: &Token) -> Result<bool, Error> {
        Ok(role(v) == Role::ScopeClose)
    }
    fn terminator(&self, v: &Token) -> Result<bool, Error> {
        Ok(role(v) == Role::Terminator)
    }
    fn bracket_open(&self, v: &Token) -> Result<bool, Error> {
        Ok(role(v) == Role::BracketOpen)
    }
    fn bracket_close(&self, v: &Token) -> Result<bool, Error> {
        Ok(role(v) == Role::BracketClose)
    }
    fn dot(&self, v: &Token) -> Result<bool, Error> {
        Ok(role(v) == Role::Dot)
    }
    fn wildcard(&self, v: &Token) -> Result<bool, Error> {
        Ok(role(v) == Role::Wildcard)
    }
    fn nothing(&self, v: &Token) -> Result<bool, Error> {
        Ok(role(v) == Role::Nothing)
    }
    fn other(&self, v: &Token) -> Result<bool, Error> {
        Ok(role(v) == Role::Other)
    }
}

/// 分類 `Word` の条件: 字句の文字。
fn word(token: &Token) -> Word {
    match token.text.as_str() {
        "export" => Word::Export,
        "extends" => Word::Extends,
        "fn" => Word::Fn,
        "reads" => Word::Reads,
        "to" => Word::To,
        "void" => Word::Void,
        "never" => Word::Never,
        _ => Word::Other,
    }
}

impl generated::WordCases for Analyzer {
    fn export(&self, v: &Token) -> Result<bool, Error> {
        Ok(word(v) == Word::Export)
    }
    fn extends(&self, v: &Token) -> Result<bool, Error> {
        Ok(word(v) == Word::Extends)
    }
    fn fn_(&self, v: &Token) -> Result<bool, Error> {
        Ok(word(v) == Word::Fn)
    }
    fn reads(&self, v: &Token) -> Result<bool, Error> {
        Ok(word(v) == Word::Reads)
    }
    fn to(&self, v: &Token) -> Result<bool, Error> {
        Ok(word(v) == Word::To)
    }
    fn void(&self, v: &Token) -> Result<bool, Error> {
        Ok(word(v) == Word::Void)
    }
    fn never(&self, v: &Token) -> Result<bool, Error> {
        Ok(word(v) == Word::Never)
    }
    fn other(&self, v: &Token) -> Result<bool, Error> {
        Ok(word(v) == Word::Other)
    }
}

impl generated::BoundaryCases for Analyzer {
    fn namespace(&self, v: &Cursor) -> Result<bool, Error> {
        Ok(ranges::boundary(&v.rest) == Boundary::Namespace)
    }
    fn start(&self, v: &Cursor) -> Result<bool, Error> {
        Ok(ranges::boundary(&v.rest) == Boundary::Start)
    }
    fn inside(&self, v: &Cursor) -> Result<bool, Error> {
        Ok(ranges::boundary(&v.rest) == Boundary::Inside)
    }
}

impl generated::KindCases for Analyzer {
    fn model(&self, v: &Declaration) -> Result<bool, Error> {
        Ok(ranges::kind(v) == Kind::Model)
    }
    fn scalar(&self, v: &Declaration) -> Result<bool, Error> {
        Ok(ranges::kind(v) == Kind::Scalar)
    }
    fn ambient_scalar(&self, v: &Declaration) -> Result<bool, Error> {
        Ok(ranges::kind(v) == Kind::AmbientScalar)
    }
    fn union(&self, v: &Declaration) -> Result<bool, Error> {
        Ok(ranges::kind(v) == Kind::Union)
    }
    fn state(&self, v: &Declaration) -> Result<bool, Error> {
        Ok(ranges::kind(v) == Kind::State)
    }
    fn ambient(&self, v: &Declaration) -> Result<bool, Error> {
        Ok(ranges::kind(v) == Kind::Ambient)
    }
    fn op(&self, v: &Declaration) -> Result<bool, Error> {
        Ok(ranges::kind(v) == Kind::Op)
    }
    fn read(&self, v: &Declaration) -> Result<bool, Error> {
        Ok(ranges::kind(v) == Kind::Read)
    }
    fn effect(&self, v: &Declaration) -> Result<bool, Error> {
        Ok(ranges::kind(v) == Kind::Effect)
    }
    fn exception(&self, v: &Declaration) -> Result<bool, Error> {
        Ok(ranges::kind(v) == Kind::Exception)
    }
    fn classify(&self, v: &Declaration) -> Result<bool, Error> {
        Ok(ranges::kind(v) == Kind::Classify)
    }
    fn decorator(&self, v: &Declaration) -> Result<bool, Error> {
        Ok(ranges::kind(v) == Kind::Decorator)
    }
    fn bind(&self, v: &Declaration) -> Result<bool, Error> {
        Ok(ranges::kind(v) == Kind::Bind)
    }
    fn unknown(&self, v: &Declaration) -> Result<bool, Error> {
        Ok(ranges::kind(v) == Kind::Unknown)
    }
}

impl generated::ModelMemberCases for Analyzer {
    fn override_(&self, v: &Chunk) -> Result<bool, Error> {
        Ok(ranges::model_member(v) == ModelMember::Override)
    }
    fn index(&self, v: &Chunk) -> Result<bool, Error> {
        Ok(ranges::model_member(v) == ModelMember::Index)
    }
    fn field(&self, v: &Chunk) -> Result<bool, Error> {
        Ok(ranges::model_member(v) == ModelMember::Field)
    }
}

impl generated::FaultCases for Analyzer {
    fn lexical(&self, v: &Violation) -> Result<bool, Error> {
        Ok(wiring::fault(v) == Fault::Lexical)
    }
    fn range(&self, v: &Violation) -> Result<bool, Error> {
        Ok(wiring::fault(v) == Fault::Range)
    }
    fn order(&self, v: &Violation) -> Result<bool, Error> {
        Ok(wiring::fault(v) == Fault::Order)
    }
}

impl generated::RivalryCases for Analyzer {
    fn clashing(&self, v: &generated::Rival) -> Result<bool, Error> {
        Ok(rivals::clashing(v))
    }
    fn clear(&self, v: &generated::Rival) -> Result<bool, Error> {
        Ok(!rivals::clashing(v))
    }
}

/// 名前空間 `hozo.analyzer` の op の実装を組み立てる。
pub fn ops() -> generated::Impl {
    let analyzer = Rc::new(Analyzer);
    generated::Impl::new(
        analyzer.clone(),
        analyzer.clone(),
        analyzer.clone(),
        analyzer.clone(),
        analyzer.clone(),
        analyzer.clone(),
        analyzer,
    )
}
