//! 字句の順序検証と構文木の構築。
//!
//! 字句自体の誤り（[`Failure::Lexical`]・[`Failure::Range`]）は順序違反（[`Failure::Order`]）より優先する。

use hozo_common::generated::Range;

use crate::ambient::hozo::analyzer::{
    AliasDecorator, AnyType, Arg, ArgList, ArgValue, BuiltinEffect, CaseKind, CaseTyping,
    CatchesClause, ClassifySubject, Clause, Decorator, DecoratorDecl, DecoratorParam, EffectTarget,
    EffectType, ExceptionTyping, FnDecorator, FnType, ForDecorator, KindRef, Modifiers, ParamType,
    ShapedType, ThrowsClause, Transition, TypeExpr, TypeOrKeyword, TypePrefix, ValueTyping,
};
use crate::cursor::{Cursor, Step};
use crate::generated::Token;
use crate::lexeme::{elements, is_qualified_name, is_reserved, lexeme, out_of_range, Lexeme};
use crate::ranges::{first_token, model_member, Chunk, ModelMember};

/// ファイルパス・メッセージ付与前の構文誤り。
#[derive(Debug, Clone)]
pub(crate) enum Failure {
    Order { expected: String, found: Token },
    Lexical(Token),
    Range(Token),
}

/// `first` の先頭から `last` の末尾までの範囲（ANALYZER_REQ8）。
pub(crate) fn span(first: &Token, last: &Token) -> Range {
    Range {
        start: first.range.start.clone(),
        end: last.range.end.clone(),
    }
}

pub(crate) type Checked<T = ()> = Result<T, Failure>;

pub(crate) fn lexical(token: &Token) -> Checked {
    if lexeme(&token.text) == Lexeme::Unreadable {
        return Err(Failure::Lexical(token.clone()));
    }
    if out_of_range(&token.text) {
        return Err(Failure::Range(token.clone()));
    }
    Ok(())
}

/// 順序違反。`found` 自体に字句誤りがあればそちらを優先する。
pub(crate) fn out_of_order(expected: &str, found: &Token) -> Failure {
    lexical(found)
        .err()
        .unwrap_or_else(|| out_of_sequence(expected, found))
}

/// 順序違反。`found` 自体の字句誤りは見ない。
pub(crate) fn out_of_sequence(expected: &str, found: &Token) -> Failure {
    Failure::Order {
        expected: expected.to_string(),
        found: found.clone(),
    }
}

struct Mark<'a> {
    first: &'a Token,
    at: usize,
}

/// 字句列の読み取り位置。末尾では終端字句（[`Cursor::end`]）を返す。
pub(crate) struct Reader<'a> {
    base: &'a Cursor,
    all: &'a [Token],
    rest: &'a [Token],
    end: &'a Token,
}

impl<'a> Reader<'a> {
    pub(crate) fn new(at: &'a Cursor) -> Reader<'a> {
        Reader {
            base: at,
            all: at.rest(),
            rest: at.rest(),
            end: at.end(),
        }
    }

    fn mark(&self) -> Mark<'a> {
        Mark {
            first: self.peek(),
            at: self.all.len() - self.rest.len(),
        }
    }

    fn after(&self, mark: &Mark<'a>) -> impl DoubleEndedIterator<Item = &'a Token> {
        let read = self.all.len() - self.rest.len();
        self.all[..read].iter().skip(mark.at + 1)
    }

    fn since(&self, mark: &Mark<'a>) -> Range {
        span(
            mark.first,
            self.after(mark).next_back().unwrap_or(mark.first),
        )
    }

    pub(crate) fn ahead(&self, n: usize) -> &'a Token {
        self.rest.get(n).unwrap_or(self.end)
    }

    pub(crate) fn peek(&self) -> &'a Token {
        self.ahead(0)
    }

    pub(crate) fn is(&self, text: &str) -> bool {
        self.peek().text == text
    }

    pub(crate) fn kind(&self) -> Lexeme {
        lexeme(&self.peek().text)
    }

    /// 先頭字句を消費せず返す（字句自体の誤りを優先）。
    pub(crate) fn look(&self) -> Checked<&'a Token> {
        let token = self.peek();
        lexical(token)?;
        Ok(token)
    }

    pub(crate) fn bump(&mut self) -> Checked<&'a Token> {
        let token = self.look()?;
        if !self.rest.is_empty() {
            self.rest = &self.rest[1..];
        }
        Ok(token)
    }

    pub(crate) fn fail(&self, expected: &str) -> Failure {
        out_of_order(expected, self.peek())
    }

    pub(crate) fn eat(&mut self, text: &str) -> Checked<bool> {
        let found = self.is(text);
        if found {
            self.bump()?;
        }
        Ok(found)
    }

    pub(crate) fn expect(&mut self, text: &str) -> Checked {
        if self.eat(text)? {
            Ok(())
        } else {
            Err(self.fail(text))
        }
    }

    pub(crate) fn expect_kind(&mut self, kinds: &[Lexeme], expected: &str) -> Checked<&'a Token> {
        if kinds.contains(&self.kind()) {
            self.bump()
        } else {
            Err(self.fail(expected))
        }
    }

    pub(crate) fn ident(&mut self) -> Checked<&'a Token> {
        self.expect_kind(&[Lexeme::Ident], "名前")
    }

    pub(crate) fn qualified(&mut self) -> Checked<&'a Token> {
        if is_qualified_name(&self.peek().text) {
            self.bump()
        } else {
            Err(self.fail("名前"))
        }
    }

    pub(crate) fn done(&self) -> Checked {
        if self.rest.is_empty() {
            Ok(())
        } else {
            Err(self.fail("ここで終わること"))
        }
    }

    pub(crate) fn cursor(&self) -> Cursor {
        self.base.skip(self.all.len() - self.rest.len())
    }

    pub(crate) fn list(&mut self, mut element: impl FnMut(&mut Reader<'a>) -> Checked) -> Checked {
        element(self)?;
        while self.eat(",")? {
            element(self)?;
        }
        Ok(())
    }
}

fn last_element(token: &Token) -> &str {
    elements(&token.text).next_back().unwrap_or("")
}

/// `(` と対の `)` の内側と `)` の後ろの位置を返す（`(`・`)` 自体の誤りは見ない）。
pub(crate) fn enclosed(at: &Cursor) -> Checked<(Cursor, Cursor)> {
    let rest = at.rest();
    let first = rest.first().unwrap_or(at.end());
    if first.text != "(" {
        return Err(out_of_sequence("(", first));
    }
    let mut depth = 0;
    for (index, token) in rest.iter().enumerate() {
        match token.text.as_str() {
            "(" => depth += 1,
            ")" => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return Ok((at.part(1, index), at.skip(index + 1)));
        }
    }
    Err(out_of_sequence(")", at.end()))
}

/// 丸括弧外の `,` で区切った要素群（各要素の終端は後続の `,` または全体の終端）。
pub(crate) fn separated(at: &Cursor) -> Vec<Cursor> {
    let rest = at.rest();
    let mut items = Vec::new();
    if rest.is_empty() {
        return items;
    }
    let mut depth = 0usize;
    let mut from = 0;
    for (index, token) in rest.iter().enumerate() {
        match token.text.as_str() {
            "(" => depth += 1,
            ")" => depth = depth.saturating_sub(1),
            "," if depth == 0 => {
                items.push(at.part(from, index));
                from = index + 1;
            }
            _ => {}
        }
    }
    items.push(at.skip(from));
    items
}

const FORMS: &[&str] = &["list", "nullable", "single"];

/// `TypePrefix`（`void`・`never` は含まない）。
fn type_prefix(r: &mut Reader<'_>) -> Checked<TypePrefix> {
    let token = r.peek();
    let text = token.text.as_str();
    let prefix = match r.kind() {
        Lexeme::Str | Lexeme::Int | Lexeme::Float => TypePrefix::Literal(token.clone()),
        Lexeme::Word if text == "true" || text == "false" => TypePrefix::Literal(token.clone()),
        Lexeme::Ident if FORMS.contains(&text) => {
            r.bump()?;
            r.expect("<")?;
            let inner = type_expr(r)?;
            r.expect(">")?;
            return Ok(TypePrefix::Shaped(Box::new(ShapedType {
                shape: token.clone(),
                inner,
            })));
        }
        Lexeme::Ident if text != "void" && text != "never" => TypePrefix::Named(token.clone()),
        Lexeme::Name if is_qualified_name(text) => TypePrefix::Named(token.clone()),
        _ => return Err(r.fail("型")),
    };
    r.bump()?;
    Ok(prefix)
}

/// `[]`（`[` の字句）と `?`（`?` または `??`）の並び。
fn type_suffixes<'a>(r: &mut Reader<'a>) -> Checked<Vec<&'a Token>> {
    let mut suffixes = Vec::new();
    loop {
        let token = r.peek();
        match token.text.as_str() {
            "[" => {
                r.bump()?;
                r.expect("]")?;
            }
            "?" | "??" => {
                r.bump()?;
            }
            _ => return Ok(suffixes),
        }
        suffixes.push(token);
    }
}

fn on_cases(r: &mut Reader<'_>) -> Checked<Vec<Token>> {
    let mut cases = Vec::new();
    if r.eat("on")? {
        cases.push(case_ref(r)?.clone());
        while r.eat("|")? {
            cases.push(case_ref(r)?.clone());
        }
    }
    Ok(cases)
}

pub(crate) fn type_expr(r: &mut Reader<'_>) -> Checked<TypeExpr> {
    let mark = r.mark();
    let prefix = type_prefix(r)?;
    let suffixes = type_suffixes(r)?.into_iter().cloned().collect();
    let cases = on_cases(r)?;
    Ok(TypeExpr {
        range: r.since(&mark),
        prefix,
        suffixes,
        cases,
    })
}

/// 分類名とケース名を `.` でつないだ名前。
fn case_ref<'a>(r: &mut Reader<'a>) -> Checked<&'a Token> {
    if r.kind() == Lexeme::Name && is_qualified_name(&r.peek().text) {
        r.bump()
    } else {
        Err(r.fail("分類の名前.ケースの名前"))
    }
}

pub(crate) fn return_type(r: &mut Reader<'_>) -> Checked<TypeOrKeyword> {
    if r.is("void") || r.is("never") {
        Ok(TypeOrKeyword::Keyword(r.bump()?.clone()))
    } else {
        Ok(TypeOrKeyword::Typed(type_expr(r)?))
    }
}

const CORE_MARKS: &[&str] = &["repeatable", "entry", "hint", "fakeable"];

/// 最後の要素のみ予約語を許すデコレータ名。
fn decorator_ref<'a>(r: &mut Reader<'a>) -> Checked<&'a Token> {
    let text = r.peek().text.as_str();
    let readable = match r.kind() {
        Lexeme::Ident | Lexeme::Word => true,
        Lexeme::Name => {
            let mut leading = elements(text);
            leading.next_back();
            leading.all(|element| !is_reserved(element))
        }
        _ => false,
    };
    if !readable {
        return Err(r.fail("デコレータの名前"));
    }
    r.bump()
}

fn arg_term<'a>(r: &mut Reader<'a>) -> Checked<&'a Token> {
    let text = r.peek().text.as_str();
    let literal = match r.kind() {
        Lexeme::Str | Lexeme::Int | Lexeme::Float | Lexeme::Duration => true,
        Lexeme::Word => text == "true" || text == "false",
        _ => false,
    };
    if literal || is_qualified_name(text) {
        r.bump()
    } else {
        Err(r.fail("引数の値"))
    }
}

fn arg_value(r: &mut Reader<'_>) -> Checked<ArgValue> {
    let mark = r.mark();
    if r.eat("[")? {
        let mut items = Vec::new();
        if !r.is("]") {
            r.list(|r| {
                items.push(arg_value(r)?);
                Ok(())
            })?;
        }
        r.expect("]")?;
        return Ok(ArgValue::List(ArgList {
            items,
            range: r.since(&mark),
        }));
    }
    let mut terms = vec![arg_term(r)?.clone()];
    while r.eat("|")? {
        terms.push(arg_term(r)?.clone());
    }
    Ok(ArgValue::Terms(terms))
}

/// 名前付き引数の後ろに位置引数は置けない。
fn args(r: &mut Reader<'_>) -> Checked<Vec<Arg>> {
    r.expect("(")?;
    let mut found = Vec::new();
    if !r.is(")") {
        let mut named = false;
        r.list(|r| {
            let name = if r.kind() == Lexeme::Ident && r.ahead(1).text == ":" {
                named = true;
                let name = r.bump()?;
                r.bump()?;
                Some(name.clone())
            } else if named {
                return Err(r.fail("名前で渡す引数"));
            } else {
                None
            };
            let value = arg_value(r)?;
            found.push(Arg { name, value });
            Ok(())
        })?;
    }
    r.expect(")")?;
    Ok(found)
}

/// デコレータ適用（核の印や `@extern` はここでは順序違反）。
pub(crate) fn decorator(r: &mut Reader<'_>) -> Checked<Decorator> {
    let mark = r.mark();
    r.expect("@")?;
    if CORE_MARKS.contains(&r.peek().text.as_str()) {
        return Err(r.fail("デコレータの名前（核の印は、デコレータの宣言の前にだけ書ける）"));
    }
    if r.is("extern") {
        return Err(r.fail("デコレータの名前（核の印 @extern は、op の宣言の前にだけ書ける）"));
    }
    let name = decorator_ref(r)?.clone();
    let args = if r.is("(") { args(r)? } else { Vec::new() };
    Ok(Decorator {
        name,
        args,
        range: r.since(&mark),
    })
}

pub(crate) fn decorators(r: &mut Reader<'_>) -> Checked<Vec<Decorator>> {
    let mut found = Vec::new();
    while r.is("@") {
        found.push(decorator(r)?);
    }
    Ok(found)
}

fn tail(chunk: &Chunk, texts: &[&str]) -> Checked {
    let mut r = Reader::new(&chunk.tail);
    for text in texts {
        r.expect(text)?;
    }
    r.done()
}

fn names(r: &mut Reader<'_>) -> Checked<Vec<Token>> {
    let mut found = Vec::new();
    r.list(|r| {
        found.push(r.qualified()?.clone());
        Ok(())
    })?;
    Ok(found)
}

fn throws_rest(r: &mut Reader<'_>, outer: Option<Token>) -> Checked<ThrowsClause> {
    let exceptions = names(r)?;
    let mut relations = Vec::new();
    while r.is("prevents") || r.is("keeps") {
        relations.push(r.bump()?.clone());
        r.expect("effects")?;
    }
    Ok(ThrowsClause {
        outer,
        exceptions,
        relations,
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ClauseAt {
    Op,
    ImplicitFn,
    /// デコレータ宣言の節（`outer throws`・`catches`・`implicit calls` を許す）。
    Decorator,
}

/// 節を一つ読む。節の先頭でなければ `None`。
fn clause(r: &mut Reader<'_>, at: ClauseAt) -> Checked<Option<Clause>> {
    let decorator = at == ClauseAt::Decorator;
    let full = at != ClauseAt::ImplicitFn;
    let outer = if decorator && r.is("outer") && r.ahead(1).text == "throws" {
        Some(r.bump()?.clone())
    } else {
        None
    };
    let found = if r.eat("throws")? {
        Clause::Throws(throws_rest(r, outer)?)
    } else if full && r.eat("reads")? {
        Clause::Reads(names(r)?)
    } else if full && r.eat("effects")? {
        Clause::Effects(names(r)?)
    } else if at == ClauseAt::Op && r.eat("calls")? {
        Clause::Calls(names(r)?)
    } else if decorator && r.is("implicit") && r.ahead(1).text == "calls" {
        let implicit = r.bump()?.clone();
        r.bump()?;
        Clause::ImplicitCalls(implicit, names(r)?)
    } else if decorator && r.eat("catches")? {
        let exceptions = names(r)?;
        let handling = r.peek();
        let target = if r.eat("halts")? {
            Some(r.qualified()?.clone())
        } else if r.eat("recovers")? || r.eat("ignores")? {
            None
        } else {
            return Err(r.fail("recovers か halts か ignores"));
        };
        Clause::Catches(CatchesClause {
            exceptions,
            handling: handling.clone(),
            target,
        })
    } else {
        return Ok(None);
    };
    Ok(Some(found))
}

fn clauses(r: &mut Reader<'_>, at: ClauseAt) -> Checked<Vec<Clause>> {
    let mut found = Vec::new();
    while let Some(one) = clause(r, at)? {
        found.push(one);
    }
    Ok(found)
}

/// op の関数型（戻り値または節が 1 つ以上必要）。
pub(crate) fn op_type(r: &mut Reader<'_>, at: ClauseAt) -> Checked<FnType> {
    let (returns, first) = match clause(r, at)? {
        Some(first) => (None, Some(first)),
        None => (Some(return_type(r)?), None),
    };
    let mut found: Vec<Clause> = first.into_iter().collect();
    found.extend(clauses(r, at)?);
    Ok(FnType {
        returns,
        clauses: found,
    })
}

const STATE_OPS: &[&str] = &["post", "put", "delete"];

fn is_state_op(token: &Token) -> bool {
    lexeme(&token.text) == Lexeme::Name && STATE_OPS.contains(&last_element(token))
}

fn case_set(r: &mut Reader<'_>) -> Checked<Vec<Token>> {
    if r.is("any") {
        return Ok(vec![r.bump()?.clone()]);
    }
    let mut found = Vec::new();
    r.list(|r| {
        found.push(r.ident()?.clone());
        Ok(())
    })?;
    Ok(found)
}

/// 効果の宛先（末尾要素が状態操作なら `BuiltinEffect`、それ以外は `Transition`）。
fn effect_target(r: &mut Reader<'_>) -> Checked<EffectTarget> {
    if is_state_op(r.peek()) {
        let target = r.bump()?.clone();
        let row = if r.eat("as")? {
            let row = if r.is("else") {
                r.bump()?
            } else {
                case_ref(r)?
            };
            Some(row.clone())
        } else {
            None
        };
        return Ok(EffectTarget::Builtin(BuiltinEffect { target, row }));
    }
    let subject = match r.qualified() {
        Ok(subject) => subject.clone(),
        Err(_) => return Err(r.fail("状態.操作か、状態の名前")),
    };
    r.expect("as")?;
    let before = case_set(r)?;
    r.expect("->")?;
    let after = case_set(r)?;
    Ok(EffectTarget::Transition(Transition {
        subject,
        before,
        after,
    }))
}

pub(crate) fn effect_type(at: &Cursor) -> Checked<EffectType> {
    let mut r = Reader::new(at);
    let returns = if r.is("throws") || r.is("effects") {
        None
    } else {
        Some(return_type(&mut r)?)
    };
    let throws = if r.eat("throws")? {
        names(&mut r)?
    } else {
        Vec::new()
    };
    r.expect("effects")?;
    let target = Some(effect_target(&mut r)?);
    r.done()?;
    Ok(EffectType {
        returns,
        throws,
        target,
    })
}

/// `implicit effect fn` の型（`:`・戻り値・`throws` は省略可、宛先は不可）。
pub(crate) fn implicit_effect_type(at: &Cursor) -> Checked<EffectType> {
    let mut r = Reader::new(at);
    let mut returns = None;
    let mut throws = Vec::new();
    if r.eat(":")? {
        if !r.is("throws") {
            returns = Some(return_type(&mut r)?);
        }
        if r.eat("throws")? {
            throws = names(&mut r)?;
        }
    }
    r.done()?;
    Ok(EffectType {
        returns,
        throws,
        target: None,
    })
}

pub(crate) fn classify_subject(at: &Cursor) -> Checked<ClassifySubject> {
    let mut r = Reader::new(at);
    r.expect("of")?;
    let subject = if r.is("never") {
        ClassifySubject::Never(r.bump()?.clone())
    } else if r.is("any") {
        let any = r.bump()?.clone();
        r.expect("exception")?;
        ClassifySubject::AnyException(any)
    } else {
        let mut types = Vec::new();
        r.list(|r| {
            types.push(type_expr(r)?);
            Ok(())
        })?;
        ClassifySubject::Types(types)
    };
    r.expect("{")?;
    r.done()?;
    Ok(subject)
}

fn case_typing(r: &mut Reader<'_>) -> Checked<CaseTyping> {
    let mark = r.mark();
    if r.eat("any")? {
        r.expect("exception")?;
        r.expect("as")?;
        if r.is("else") {
            let rest = Some(r.bump()?.clone());
            return Ok(CaseTyping::Exception(ExceptionTyping {
                range: r.since(&mark),
                exceptions: Vec::new(),
                rest,
            }));
        }
        let mut exceptions = vec![r.qualified()?.clone()];
        while r.eat("|")? {
            exceptions.push(r.qualified()?.clone());
        }
        return Ok(CaseTyping::Exception(ExceptionTyping {
            range: r.since(&mark),
            exceptions,
            rest: None,
        }));
    }
    let subject = type_expr(r)?;
    r.expect("as")?;
    let type_ = if r.is("else") || r.is("none") {
        TypeOrKeyword::Keyword(r.bump()?.clone())
    } else {
        TypeOrKeyword::Typed(type_expr(r)?)
    };
    Ok(CaseTyping::Value(ValueTyping {
        subject,
        type_,
        range: r.since(&mark),
    }))
}

pub(crate) fn case_typings(at: &Cursor) -> Checked<Vec<CaseTyping>> {
    let mut r = Reader::new(at);
    let mut found = Vec::new();
    if r.eat(":")? {
        r.list(|r| {
            found.push(case_typing(r)?);
            Ok(())
        })?;
    }
    r.done()?;
    Ok(found)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DecoratorForm {
    Function,
    Targets,
    Alias,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CaseTypeAt {
    /// `Target`・`RestType`（省略可印なし）。
    Plain,
    /// `ParamType`（末尾の `?` を省略可印とする）。
    Optional,
}

/// `CaseKind` と末尾の省略可印（対象型に最外の `?`・`nullable<...>` は不可）。
fn case_kind(r: &mut Reader<'_>, at: CaseTypeAt) -> Checked<(CaseKind, Option<Token>)> {
    r.expect("case")?;
    if !r.eat("of")? {
        return Ok((CaseKind { subject: None }, optional_mark(r, at)?));
    }
    if r.is("any") || r.is("never") {
        let subject = Some(TypeOrKeyword::Keyword(r.bump()?.clone()));
        return Ok((CaseKind { subject }, optional_mark(r, at)?));
    }
    let mark = r.mark();
    let first = mark.first;
    let nullable = first.text == "nullable";
    let prefix = type_prefix(r)?;
    let mut suffixes = type_suffixes(r)?;
    // 省略可印の位置では末尾の `?` 一つを印とし、`??` は一つを型に残す。
    // `on` 付きの型には省略可印が付かないため `on` の前の `?` は型のもの。
    let marked = at == CaseTypeAt::Optional && !r.is("on");
    let optional = if marked && suffixes.last().is_some_and(|mark| mark.text == "?") {
        suffixes.pop().cloned()
    } else {
        None
    };
    let expected = "省略可能でない型（省略可能な型を対象にする分類のケースは、case of 分類の名前）";
    match suffixes.last() {
        Some(mark) if mark.text != "[" => return Err(out_of_order(expected, mark)),
        None if nullable => return Err(out_of_order(expected, first)),
        _ => {}
    }
    // 省略可印は型の式の範囲に含めない。
    let mut typed = r.after(&mark);
    if optional.is_some() {
        typed.next_back();
    }
    let last = typed.next_back().unwrap_or(first);
    let cases = on_cases(r)?;
    let range = if cases.is_empty() {
        span(first, last)
    } else {
        r.since(&mark)
    };
    let subject = TypeExpr {
        range,
        prefix,
        suffixes: suffixes.into_iter().cloned().collect(),
        cases,
    };
    let kind = CaseKind {
        subject: Some(TypeOrKeyword::Typed(subject)),
    };
    Ok((kind, optional))
}

fn optional_mark(r: &mut Reader<'_>, at: CaseTypeAt) -> Checked<Option<Token>> {
    if at == CaseTypeAt::Optional && r.is("?") {
        return Ok(Some(r.bump()?.clone()));
    }
    Ok(None)
}

fn any_type(r: &mut Reader<'_>, at: CaseTypeAt) -> Checked<AnyType> {
    if r.is("case") {
        let (kind, optional) = case_kind(r, at)?;
        return Ok(AnyType {
            kind: KindRef::Case(kind),
            on: None,
            optional,
        });
    }
    let kinds = ["exception", "effect", "state", "op", "model", "variant"];
    if !kinds.contains(&r.peek().text.as_str()) {
        return Err(r.fail("any の種類"));
    }
    let kind = KindRef::Word(r.bump()?.clone());
    let on = if r.eat("on")? {
        if !is_state_op(r.peek()) {
            return Err(r.fail("状態.操作"));
        }
        Some(r.qualified()?.clone())
    } else {
        None
    };
    let optional = optional_mark(r, at)?;
    Ok(AnyType { kind, on, optional })
}

/// `ParamType` / `RestType`（`RestType` では `?`・`[]` 不可）。
fn param_type(r: &mut Reader<'_>, rest: bool) -> Checked<ParamType> {
    if r.eat("any")? {
        let at = if rest {
            CaseTypeAt::Plain
        } else {
            CaseTypeAt::Optional
        };
        return Ok(ParamType::Any(any_type(r, at)?));
    }
    let one = |r: &mut Reader<'_>| -> Checked<TypeExpr> {
        if rest {
            let mark = r.mark();
            let prefix = type_prefix(r)?;
            Ok(TypeExpr {
                range: r.since(&mark),
                prefix,
                suffixes: Vec::new(),
                cases: Vec::new(),
            })
        } else {
            type_expr(r)
        }
    };
    let mut types = vec![one(r)?];
    while r.eat("|")? {
        types.push(one(r)?);
    }
    Ok(ParamType::Types(types))
}

struct DecoratorParams {
    wrapped: Option<Token>,
    params: Vec<DecoratorParam>,
    rest: Option<DecoratorParam>,
}

/// `Params` / `FnParams`（`wrapped` が真なら先頭に `WrappedParam` を許す）。
fn decorator_params(r: &mut Reader<'_>, wrapped: bool) -> Checked<DecoratorParams> {
    let mut found = DecoratorParams {
        wrapped: None,
        params: Vec::new(),
        rest: None,
    };
    r.expect("(")?;
    let mut first = true;
    while !r.is(")") {
        if !first {
            r.expect(",")?;
        }
        let rest = r.eat("...")?;
        let name = r.ident()?.clone();
        r.expect(":")?;
        if wrapped && first && !rest && r.is("fn") {
            r.bump()?;
            found.wrapped = Some(name);
        } else {
            let param = DecoratorParam {
                name,
                type_: param_type(r, rest)?,
            };
            if rest {
                found.rest = Some(param);
                break;
            }
            found.params.push(param);
        }
        first = false;
    }
    r.expect(")")?;
    Ok(found)
}

fn target(r: &mut Reader<'_>) -> Checked<KindRef> {
    if r.is("case") {
        return Ok(KindRef::Case(case_kind(r, CaseTypeAt::Plain)?.0));
    }
    let targets = [
        "op",
        "field",
        "state",
        "exception",
        "scalar",
        "model",
        "union",
        "effect",
        "read",
        "classify",
        "decorator",
        "param",
        "ambient",
    ];
    if !targets.contains(&r.peek().text.as_str()) {
        return Err(r.fail("付ける先の種類"));
    }
    let word = r.bump()?.clone();
    if matches!(word.text.as_str(), "read" | "effect") && r.is("fn") {
        return Ok(KindRef::Function(word, r.bump()?.clone()));
    }
    Ok(KindRef::Word(word))
}

/// デコレータ宣言の修飾と核の印（各印は一度まで、別名形不可、`@entry` は `decorator fn` のみ、`@external` 不可）。
fn decorator_modifiers(chunk: &Chunk, form: DecoratorForm) -> Checked<(Modifiers, Vec<Token>)> {
    let mut r = Reader::new(&chunk.modifiers);
    let doc = if r.kind() == Lexeme::DocComment {
        Some(r.bump()?.clone())
    } else {
        None
    };
    let mut decorators = Vec::new();
    let mut marks: Vec<Token> = Vec::new();
    while r.is("@") {
        let name = r.ahead(1);
        if CORE_MARKS.contains(&name.text.as_str()) {
            let allowed = match form {
                DecoratorForm::Function => true,
                DecoratorForm::Targets => name.text != "entry",
                DecoratorForm::Alias => false,
            };
            let twice = marks.iter().any(|mark| mark.text == name.text);
            if !allowed || twice || r.ahead(2).text == "(" {
                return Err(r.fail("この宣言に書ける、引数のない核の印を、一度ずつ"));
            }
            marks.push(name.clone());
            r.bump()?;
            r.bump()?;
        } else if !marks.is_empty() {
            return Err(r.fail("核の印か、export か、decorator"));
        } else if name.text == "external" {
            return Err(r.fail("節 outer throws（@external は、書けない）"));
        } else {
            decorators.push(decorator(&mut r)?);
        }
    }
    let exported = if r.is("export") {
        Some(r.bump()?.clone())
    } else {
        None
    };
    r.done()?;
    let modifiers = Modifiers {
        doc,
        decorators,
        exported,
    };
    Ok((modifiers, marks))
}

/// デコレータ宣言の頭（`body` は未読）。名前直前が `fn` なら関数形、直後が `=` なら別名形、それ以外は `for` 形。
#[allow(clippy::too_many_lines)]
pub(crate) fn decorator_head(chunk: &Chunk, named: &Step) -> Checked<DecoratorDecl> {
    let head = chunk.head.rest();
    let before = head
        .len()
        .checked_sub(named.next.rest().len() + 2)
        .and_then(|at| head.get(at));
    let mut r = Reader::new(&named.next);
    let form = if before.is_some_and(|token| token.text == "fn") {
        DecoratorForm::Function
    } else if r.is("=") {
        DecoratorForm::Alias
    } else {
        DecoratorForm::Targets
    };
    let (modifiers, marks) = decorator_modifiers(chunk, form)?;
    let implicit = head
        .first()
        .filter(|token| token.text == "implicit")
        .cloned();
    if let Some(implicit) = &implicit {
        if form != DecoratorForm::Function {
            return Err(out_of_sequence(
                "decorator（implicit を付けられるのは、decorator fn の形だけ）",
                implicit,
            ));
        }
    }
    let name = named.token.clone();
    let tree = match form {
        DecoratorForm::Function => {
            let params = decorator_params(&mut r, true)?;
            let found = if r.eat(":")? {
                let found = clauses(&mut r, ClauseAt::Decorator)?;
                if found.is_empty() {
                    return Err(r.fail("節"));
                }
                found
            } else {
                Vec::new()
            };
            let tree = DecoratorDecl::Fn(FnDecorator {
                range: chunk.range.clone(),
                modifiers,
                marks,
                implicit,
                name,
                wrapped: params.wrapped,
                params: params.params,
                rest: params.rest,
                clauses: found,
                body: None,
            });
            if r.eat("{")? {
                r.done()?;
                tail(chunk, &["}"])?;
                return Ok(tree);
            }
            tree
        }
        DecoratorForm::Targets => {
            let params = if r.is("(") {
                decorator_params(&mut r, false)?
            } else {
                DecoratorParams {
                    wrapped: None,
                    params: Vec::new(),
                    rest: None,
                }
            };
            r.expect("for")?;
            let first = r.peek();
            let mut targets = Vec::new();
            r.list(|r| {
                targets.push(target(r)?);
                Ok(())
            })?;
            // 付け先が `op` のみの形は不可。
            if targets.len() == 1 && first.text == "op" {
                return Err(out_of_order(
                    "op のほかの、付ける先（op だけに付けるデコレータは、decorator fn 名前(…) と書く）",
                    first,
                ));
            }
            // `for` 形が持てる節は `implicit calls` のみ。
            let mut found = Vec::new();
            if r.eat(":")? {
                while r.is("implicit") && r.ahead(1).text == "calls" {
                    found.extend(clause(&mut r, ClauseAt::Decorator)?);
                }
                if found.is_empty() {
                    return Err(r.fail(
                        "implicit calls（for の形が持てる節は、implicit calls だけ。throws、catches、reads、effects の節と、本体を書けるのは、decorator fn だけ）",
                    ));
                }
            }
            DecoratorDecl::For(ForDecorator {
                range: chunk.range.clone(),
                modifiers,
                marks,
                name,
                params: params.params,
                rest: params.rest,
                targets,
                clauses: found,
            })
        }
        DecoratorForm::Alias => {
            r.expect("=")?;
            let mark = r.mark();
            let target = Decorator {
                name: decorator_ref(&mut r)?.clone(),
                args: args(&mut r)?,
                range: r.since(&mark),
            };
            DecoratorDecl::Alias(AliasDecorator {
                range: chunk.range.clone(),
                modifiers,
                name,
                target,
            })
        }
    };
    r.done()?;
    tail(chunk, &[";"])?;
    Ok(tree)
}

/// 並びを外した要素の先頭字句で順序違反を作る。
fn misplaced(expected: &str, element: &Chunk) -> Failure {
    out_of_sequence(expected, first_token(element))
}

/// model 本体の要素並び（`Field`・`Override` の並び、または `extends` なし model での `Index` 単体）。
pub(crate) fn member_sequence(owner: &Chunk) -> Checked {
    let is_index = |chunk: &Chunk| model_member(chunk) == ModelMember::Index;
    let head = owner.head.rest();
    let indexable = head.first().is_some_and(|token| token.text == "model")
        && head.iter().all(|token| token.text != "extends");
    if !indexable {
        return match owner.body.iter().find(|element| is_index(element)) {
            Some(element) => Err(misplaced(
                "フィールドか override（インデックスを書けるのは、extends のない model の宣言の本体だけ）",
                element,
            )),
            None => Ok(()),
        };
    }
    let first_is_index = owner.body.first().is_some_and(is_index);
    let offender = owner
        .body
        .iter()
        .skip(1)
        .find(|element| first_is_index || is_index(element));
    match offender {
        Some(element) if first_is_index => {
            Err(misplaced("インデックス一つだけの本体の終わり", element))
        }
        Some(element) => Err(misplaced("フィールドか override", element)),
        None => Ok(()),
    }
}
