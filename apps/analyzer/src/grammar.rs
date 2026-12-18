//! 字句の順序を確かめる読み方: 字句を一つずつ読む位置（[`Reader`]）と、範囲の先端の中の、再帰と繰り返しのある生成規則（型の式、
//! デコレータの適用、op の関数の型、効果の関数の型、分類の対象とケースの型付け、デコレータの宣言の頭）と、model の本体の、要素の
//! 並び。生成規則の持ち主は `main/spec/grammar.hozo`。
//!
//! 順序を外した字句は、[`Failure::Order`]。読んだ字句そのものの誤り（読めない字句、範囲を超えるリテラル）は、順序の違反より先に、
//! [`Failure::Lexical`]、[`Failure::Range`]。

use hozo_common::generated::Range;

use crate::ambient::hozo::analyzer::{
    AliasDecorator, AnyType, Arg, ArgValue, BuiltinEffect, CaseKind, CaseTyping, CatchesClause,
    ClassifySubject, Clause, Decorator, DecoratorDecl, DecoratorParam, EffectTarget, EffectType,
    ExceptionTyping, FnDecorator, FnType, ForDecorator, KindRef, Modifiers, ParamType, ShapedType,
    ThrowsClause, Transition, TypeExpr, TypeOrKeyword, TypePrefix, ValueTyping,
};
use crate::cursor::{Cursor, Step};
use crate::generated::Token;
use crate::lexeme::{elements, is_qualified_name, is_reserved, lexeme, out_of_range, Lexeme};
use crate::ranges::{first_token, model_member, Chunk, ModelMember};

/// 構文の誤り一つ（`spec/analyzer.hozo` の分類 `SyntaxErrorKind` の三つの種類）。ファイルのパスと、メッセージは、まだ持たない。
#[derive(Debug, Clone)]
pub(crate) enum Failure {
    /// 順序の違反: `expected` の来る位置に、`found` が来た
    Order { expected: String, found: Token },
    /// 字句として読めない文字の並び
    Lexical(Token),
    /// 型の範囲を超えるリテラル
    Range(Token),
}

/// 字句 `first` の始まりから、字句 `last` の終わりまで（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ8`「範囲」）。
pub(crate) fn span(first: &Token, last: &Token) -> Range {
    Range {
        start: first.range.start.clone(),
        end: last.range.end.clone(),
    }
}

pub(crate) type Checked<T = ()> = Result<T, Failure>;

/// 字句そのものの誤り。
pub(crate) fn lexical(token: &Token) -> Checked {
    if lexeme(&token.text) == Lexeme::Unreadable {
        return Err(Failure::Lexical(token.clone()));
    }
    if out_of_range(&token.text) {
        return Err(Failure::Range(token.clone()));
    }
    Ok(())
}

/// 順序の違反。来た字句 `found` そのものに誤りがあれば、その誤り。
pub(crate) fn out_of_order(expected: &str, found: &Token) -> Failure {
    lexical(found)
        .err()
        .unwrap_or_else(|| out_of_sequence(expected, found))
}

/// 順序の違反。来た字句 `found` そのものの誤りは、見ない。
pub(crate) fn out_of_sequence(expected: &str, found: &Token) -> Failure {
    Failure::Order {
        expected: expected.to_string(),
        found: found.clone(),
    }
}

/// 木一つを読み始めた位置: その木の、最初の字句。木の範囲（`range`）は、この字句から、最後に読んだ字句まで。
struct Mark<'a> {
    first: &'a Token,
    /// 最初の字句の、並びの中の位置
    at: usize,
}

/// 読んでいる位置。字句が残っていなければ、並びの終わりを表す字句（[`Cursor::end`]）を読む。
pub(crate) struct Reader<'a> {
    /// 読み始めた位置
    base: &'a Cursor,
    /// 読む並びの全部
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

    /// 木一つを読み始める位置。
    fn mark(&self) -> Mark<'a> {
        Mark {
            first: self.peek(),
            at: self.all.len() - self.rest.len(),
        }
    }

    /// 印 `mark` の最初の字句の後ろで、読んだ字句。
    fn after(&self, mark: &Mark<'a>) -> impl DoubleEndedIterator<Item = &'a Token> {
        let read = self.all.len() - self.rest.len();
        self.all[..read].iter().skip(mark.at + 1)
    }

    /// 印 `mark` の最初の字句から、最後に読んだ字句まで。
    fn since(&self, mark: &Mark<'a>) -> Range {
        span(
            mark.first,
            self.after(mark).next_back().unwrap_or(mark.first),
        )
    }

    /// 先頭から `n` 個後ろの字句。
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

    /// 先頭の字句を、読まずに返す。字句そのものに誤りがあれば、その誤り。
    pub(crate) fn look(&self) -> Checked<&'a Token> {
        let token = self.peek();
        lexical(token)?;
        Ok(token)
    }

    /// 先頭の字句を読んで、進む。
    pub(crate) fn bump(&mut self) -> Checked<&'a Token> {
        let token = self.look()?;
        if !self.rest.is_empty() {
            self.rest = &self.rest[1..];
        }
        Ok(token)
    }

    /// 先頭の字句が、`expected` の来る位置にあるという違反。
    pub(crate) fn fail(&self, expected: &str) -> Failure {
        out_of_order(expected, self.peek())
    }

    /// 先頭が `text` なら、読んで進む。
    pub(crate) fn eat(&mut self, text: &str) -> Checked<bool> {
        let found = self.is(text);
        if found {
            self.bump()?;
        }
        Ok(found)
    }

    /// 先頭に `text` が来る。
    pub(crate) fn expect(&mut self, text: &str) -> Checked {
        if self.eat(text)? {
            Ok(())
        } else {
            Err(self.fail(text))
        }
    }

    /// 先頭に、種類 `kinds` の字句が来る。
    pub(crate) fn expect_kind(&mut self, kinds: &[Lexeme], expected: &str) -> Checked<&'a Token> {
        if kinds.contains(&self.kind()) {
            self.bump()
        } else {
            Err(self.fail(expected))
        }
    }

    /// 命名（`Ident`）が来る。
    pub(crate) fn ident(&mut self) -> Checked<&'a Token> {
        self.expect_kind(&[Lexeme::Ident], "名前")
    }

    /// 名前（`QualifiedName`）が来る。
    pub(crate) fn qualified(&mut self) -> Checked<&'a Token> {
        if is_qualified_name(&self.peek().text) {
            self.bump()
        } else {
            Err(self.fail("名前"))
        }
    }

    /// 並びが、ここで終わる。
    pub(crate) fn done(&self) -> Checked {
        if self.rest.is_empty() {
            Ok(())
        } else {
            Err(self.fail("ここで終わること"))
        }
    }

    /// まだ読んでいない位置。
    pub(crate) fn cursor(&self) -> Cursor {
        self.base.skip(self.all.len() - self.rest.len())
    }

    /// `,` で区切った、一つ以上の要素。
    pub(crate) fn list(&mut self, mut element: impl FnMut(&mut Reader<'a>) -> Checked) -> Checked {
        element(self)?;
        while self.eat(",")? {
            element(self)?;
        }
        Ok(())
    }
}

/// 名前の字句の、最後の要素。
fn last_element(token: &Token) -> &str {
    elements(&token.text).next_back().unwrap_or("")
}

// ---- 丸括弧と区切り ----

/// 丸括弧で囲んだ部分: `(` と、対の `)` の間と、`)` の後ろの位置。`(` と対の `)` の字句そのものの誤りは、見ない。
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

/// 丸括弧の外の `,` で区切った要素。要素の、並びの終わりの位置は、後ろの `,`。最後の要素では、`at` の並びの終わり。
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

// ---- 型（`main/spec/grammar.hozo`「型」） ----

/// 形の語。
const FORMS: &[&str] = &["list", "nullable", "single"];

/// `TypePrefix`。`void` と `never` は、`Type` でない。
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

/// `Type` の、`[]` と `?` の並び。戻り値は、書いた順の字句: `[]` 一つにつき、`[` の字句。`?` は、書いた字句のまま（`?` か、
/// 間を空けない二つの `?` の字句 `??`）。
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

/// `OnType` が、あれば、来る。戻り値は、ケースの名前。書いた順。`on` がなければ、空。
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

/// `Type`。戻り値は、解決の前の木。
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

/// `CaseRef` と `RowCase`: 分類の名前と、ケースの名前を、`.` でつないだ名前。
fn case_ref<'a>(r: &mut Reader<'a>) -> Checked<&'a Token> {
    if r.kind() == Lexeme::Name && is_qualified_name(&r.peek().text) {
        r.bump()
    } else {
        Err(r.fail("分類の名前.ケースの名前"))
    }
}

/// `ReturnType`。
pub(crate) fn return_type(r: &mut Reader<'_>) -> Checked<TypeOrKeyword> {
    if r.is("void") || r.is("never") {
        Ok(TypeOrKeyword::Keyword(r.bump()?.clone()))
    } else {
        Ok(TypeOrKeyword::Typed(type_expr(r)?))
    }
}

// ---- デコレータの適用（`main/spec/grammar.hozo`「デコレータの適用」） ----

/// 核の印（`CoreMark`）の名前。
const CORE_MARKS: &[&str] = &["repeatable", "entry", "hint"];

/// `DecoratorRef`: 最後の要素にだけ、予約語を書ける名前。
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

/// `ArgTerm`。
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

/// `ArgValue`。
fn arg_value(r: &mut Reader<'_>) -> Checked<ArgValue> {
    if r.eat("[")? {
        let mut items = Vec::new();
        if !r.is("]") {
            r.list(|r| {
                items.push(arg_value(r)?);
                Ok(())
            })?;
        }
        r.expect("]")?;
        return Ok(ArgValue::List(items));
    }
    let mut terms = vec![arg_term(r)?.clone()];
    while r.eat("|")? {
        terms.push(arg_term(r)?.clone());
    }
    Ok(ArgValue::Terms(terms))
}

/// `Args`。名前で渡す引数の後ろに、位置で渡す引数は、書けない。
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

/// `Decorator` 一つ。核の印は、デコレータの宣言の前（`@extern` は、op の宣言の前）にだけ書けるので、ここでは、順序の違反。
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

/// デコレータの適用の並び（`{ Decorator }`）。
pub(crate) fn decorators(r: &mut Reader<'_>) -> Checked<Vec<Decorator>> {
    let mut found = Vec::new();
    while r.is("@") {
        found.push(decorator(r)?);
    }
    Ok(found)
}

// ---- 範囲の、修飾と終端 ----

/// 終端は、`texts` の並び。
fn tail(chunk: &Chunk, texts: &[&str]) -> Checked {
    let mut r = Reader::new(&chunk.tail);
    for text in texts {
        r.expect(text)?;
    }
    r.done()
}

// ---- 関数の型と節（`main/spec/grammar.hozo`「op」「decorator の宣言」） ----

/// `,` で区切った名前（`QualifiedName`）の並び: `ExcRef`、`ReadElem`、`EffectElem`。
fn names(r: &mut Reader<'_>) -> Checked<Vec<Token>> {
    let mut found = Vec::new();
    r.list(|r| {
        found.push(r.qualified()?.clone());
        Ok(())
    })?;
    Ok(found)
}

/// `ThrowsClause` の、`throws` の後ろ: 例外の並びと、関係（`Relation`）の並び。`outer` は、前に書いた `outer` の字句。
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

/// 節を書く所。
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ClauseAt {
    /// op の関数の型（`OpClause`）
    Op,
    /// `implicit fn` の関数の型: `throws` だけ
    ImplicitFn,
    /// デコレータの宣言の節（`DecoratorClause`）: `outer throws`、`catches`、`implicit calls` は、ここにだけ書ける
    Decorator,
}

/// 節一つ。節の頭でなければ、読まずに、`None` を返す。書ける節は、書く所 `at` で決まる。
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
        r.bump()?;
        r.bump()?;
        Clause::ImplicitCalls(names(r)?)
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

/// 節の並び。
fn clauses(r: &mut Reader<'_>, at: ClauseAt) -> Checked<Vec<Clause>> {
    let mut found = Vec::new();
    while let Some(one) = clause(r, at)? {
        found.push(one);
    }
    Ok(found)
}

/// op の関数の型（`OpDecl` の、`:` の後ろ）: 戻り値と節の、少なくとも一つ。`at` は、`ClauseAt::Op` か `ClauseAt::ImplicitFn`。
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

// ---- effect（`main/spec/grammar.hozo`「exception / effect / read」） ----

/// 状態の操作（`StateOp`）。
const STATE_OPS: &[&str] = &["post", "put", "delete"];

/// 字句が、状態の名前と操作（`QualifiedName "." StateOp`）か: 要素が二つ以上の名前で、最後の要素が、操作。
fn is_state_op(token: &Token) -> bool {
    lexeme(&token.text) == Lexeme::Name && STATE_OPS.contains(&last_element(token))
}

/// `CaseSet`: `any` 一つか、`,` で区切った、ケースの名前。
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

/// 効果の宛先: `BuiltinEffect [ RowClause ]` か、`Transition`。名前の最後の要素が、状態の操作なら、`BuiltinEffect`。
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

/// 効果の関数の型（`EffectDecl` の、`:` の後ろ）。並びは、そこで終わる。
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

/// `implicit effect fn` の、引数の並びの後ろ: `:` と、戻り値の型か `throws` の節（省ける）。宛先は、書かない。並びは、そこで
/// 終わる。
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

// ---- classify（`main/spec/grammar.hozo`「classify」） ----

/// 分類の対象（`ClassifyDecl` の、名前の後ろ）: `of`、対象、`{`。並びは、そこで終わる。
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

/// `CaseTyping`。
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

/// 分類のケースの、名前の後ろ: `:` と `CaseTyping` の並びが、あれば、来る。並びは、そこで終わる。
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

// ---- decorator の宣言（`main/spec/grammar.hozo`「decorator の宣言」） ----

/// デコレータの宣言の形。
#[derive(Clone, Copy, PartialEq, Eq)]
enum DecoratorForm {
    /// `decorator fn …`
    Function,
    /// `decorator 名前 … for …`
    Targets,
    /// `decorator 名前 = …`
    Alias,
}

/// 型で絞る形の `CaseKind` の対象を読む位置。
#[derive(Clone, Copy, PartialEq, Eq)]
enum CaseTypeAt {
    /// 付ける先（`Target`）と、残りの引数の型（`RestType`）: 引数を省ける印が、ない
    Plain,
    /// 引数の型（`ParamType`）: いちばん後ろの `?` は、引数を省ける印
    Optional,
}

/// `CaseKind` と、その後ろの、引数を省ける印。型で絞る形の対象に、省略可能な型（いちばん外が `?` か、`nullable<…>`）は、
/// 書けない。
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
    // 引数を省ける印の位置では、最後の `?` 一つは、その印。`??` は、`?` 二つなので、一つが、型に残る。
    // 絞り込みを書いた型は、その印を持たない: `on` の前の `?` は、型のもの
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
    // 引数を省ける印は、型の式に入らない: 型の式の最後の字句は、その印の前の字句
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

/// 引数を省ける印 `?` が、あれば、来る。
fn optional_mark(r: &mut Reader<'_>, at: CaseTypeAt) -> Checked<Option<Token>> {
    if at == CaseTypeAt::Optional && r.is("?") {
        return Ok(Some(r.bump()?.clone()));
    }
    Ok(None)
}

/// `AnyType` の、`any` の後ろ。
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

/// `ParamType`（`rest` が偽）と `RestType`（真）。`RestType` は、`?` も `[]` も付けない。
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

/// `Params` と `FnParams` を読んだ結果。
struct DecoratorParams {
    /// 包んだ関数の引数（`WrappedParam`）の名前
    wrapped: Option<Token>,
    params: Vec<DecoratorParam>,
    /// 残りの引数（`RestParam`）
    rest: Option<DecoratorParam>,
}

/// `Params` と `FnParams` の、丸括弧と中身。`wrapped` は、最初の引数に、包んだ関数の引数（`WrappedParam`）を書けるか。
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

/// `Target`。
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

/// デコレータの宣言の修飾: 説明のコメント、デコレータの適用、核の印、`export` の順。戻り値は、修飾と、核の印の字句
/// （`@` の後ろの、印の名前）。
///
/// 核の印は、それぞれ一度まで。別名の形には、付けられない。`@entry` は、`decorator fn` にだけ。`@external` は、書けない。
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

/// デコレータの宣言の、修飾、先端、終端。名前は、読んである（`named.token`）: 先端の残りを、`named.next` から読む。本体の
/// ブロック（`FnDecorator.body`）は、入れない。
///
/// 形は、名前の前後の字句で分ける: 名前の前の字句が `fn` なら、`decorator fn`。名前の次の字句が `=` なら、名前付きの
/// デコレータ。ほかは、`for` の形。
pub(crate) fn decorator_head(chunk: &Chunk, named: &Step) -> Checked<DecoratorDecl> {
    let head = chunk.head.rest();
    // 名前の前の字句: 先端の字句から、名前と、その後ろの字句を除いた、最後の字句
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
            // 付ける先が `op` だけの形は、書けない。来た字句は、その `op`
            if targets.len() == 1 && first.text == "op" {
                return Err(out_of_order(
                    "op のほかの、付ける先（op だけに付けるデコレータは、decorator fn 名前(…) と書く）",
                    first,
                ));
            }
            // `for` の形が持てる節は、`implicit calls` だけ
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

// ---- 本体の中の、要素の並び ----

/// 並びを外した要素 `element` の違反。来た字句は、その要素の、最初の字句。
fn misplaced(expected: &str, element: &Chunk) -> Failure {
    out_of_sequence(expected, first_token(element))
}

/// model の本体（`ModelBody`）の、要素の並び: `Field` と `Override` の並びか、`Index` 一つだけ。`Index` を書けるのは、`extends`
/// のない `ModelDecl` の本体だけで、本体を持つ範囲 `owner` の先端から決める。
pub(crate) fn member_sequence(owner: &Chunk) -> Checked {
    let is_index = |chunk: &Chunk| model_member(chunk) == ModelMember::Index;
    let head = owner.head.rest();
    // `Index` を書けるのは、`extends` のない `ModelDecl` の本体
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
