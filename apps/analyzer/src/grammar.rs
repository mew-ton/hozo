//! 字句の順序を確かめる葉: 生成規則の名前を持つ葉（`typeExpr`、`decorators`、`opType`）と、範囲を受け取る葉（決定
//! ANALYZER_ADR3 の表）。生成規則の持ち主は `main/docs/grammar.md`。
//! 葉 `typeExpr` は、読んだ型の式を、解決の前の木（`TypeExpr`）にして返す。
//!
//! どの葉も、字句を [`Reader`] で一つずつ読む。順序を外した字句は、例外 `OutOfOrder`。読んだ字句そのものの誤りは、葉 `step` と
//! 同じ例外（`Unreadable`、`OutOfRange`）で、順序の違反より先に投げる。

use hozo_runtime::Error;

use crate::generated::{
    AliasDecorator, AnyType, Arg, ArgValue, BuiltinEffect, CaseKind, CaseTyping, CatchesClause,
    Chunk, ClassifySubject, Clause, Cursor, Decorator, DecoratorDecl, DecoratorParam, EffectTarget,
    EffectType, ExceptionTyping, FnDecorator, FnType, ForDecorator, KindRef, Modifiers, OutOfOrder,
    OutOfRange, ParamType, ShapedType, ThrowsClause, Token, Transition, TypeExpr, TypeOrKeyword,
    TypePrefix, Unreadable, ValueTyping,
};
use crate::lexeme::{elements, is_qualified_name, is_reserved, lexeme, out_of_range, Lexeme};
use crate::ranges::has_body;

type Checked<T = ()> = Result<T, Error>;

/// 字句そのものの誤り（葉 `step` が投げる例外）。
pub(crate) fn lexical(token: &Token) -> Checked {
    if lexeme(&token.text) == Lexeme::Unreadable {
        return Err(Unreadable {
            found: token.clone(),
        }
        .into());
    }
    if out_of_range(&token.text) {
        return Err(OutOfRange {
            found: token.clone(),
        }
        .into());
    }
    Ok(())
}

/// 順序の違反。来た字句 `found` そのものに誤りがあれば、その例外。
fn out_of_order(expected: &str, found: &Token) -> Error {
    lexical(found).err().unwrap_or_else(|| {
        OutOfOrder {
            expected: expected.to_string(),
            found: found.clone(),
        }
        .into()
    })
}

/// 読んでいる位置。字句が残っていなければ、並びの終わりを表す字句（`Cursor.end`）を読む。
struct Reader<'a> {
    rest: &'a [Token],
    end: &'a Token,
}

impl<'a> Reader<'a> {
    fn new(at: &'a Cursor) -> Reader<'a> {
        Reader {
            rest: &at.rest,
            end: &at.end,
        }
    }

    /// 先頭から `n` 個後ろの字句。
    fn ahead(&self, n: usize) -> &'a Token {
        self.rest.get(n).unwrap_or(self.end)
    }

    fn peek(&self) -> &'a Token {
        self.ahead(0)
    }

    fn is(&self, text: &str) -> bool {
        self.peek().text == text
    }

    fn kind(&self) -> Lexeme {
        lexeme(&self.peek().text)
    }

    /// 先頭の字句を読んで、進む。
    fn bump(&mut self) -> Checked<&'a Token> {
        let token = self.peek();
        lexical(token)?;
        if !self.rest.is_empty() {
            self.rest = &self.rest[1..];
        }
        Ok(token)
    }

    /// 先頭の字句が、`expected` の来る位置にあるという違反。
    fn fail(&self, expected: &str) -> Error {
        out_of_order(expected, self.peek())
    }

    /// 先頭が `text` なら、読んで進む。
    fn eat(&mut self, text: &str) -> Checked<bool> {
        let found = self.is(text);
        if found {
            self.bump()?;
        }
        Ok(found)
    }

    /// 先頭に `text` が来る。
    fn expect(&mut self, text: &str) -> Checked {
        if self.eat(text)? {
            Ok(())
        } else {
            Err(self.fail(text))
        }
    }

    /// 先頭に、種類 `kinds` の字句が来る。
    fn expect_kind(&mut self, kinds: &[Lexeme], expected: &str) -> Checked<&'a Token> {
        if kinds.contains(&self.kind()) {
            self.bump()
        } else {
            Err(self.fail(expected))
        }
    }

    /// 命名（`Ident`）が来る。
    fn ident(&mut self) -> Checked<&'a Token> {
        self.expect_kind(&[Lexeme::Ident], "名前")
    }

    /// 名前（`QualifiedName`）が来る。
    fn qualified(&mut self) -> Checked<&'a Token> {
        if is_qualified_name(&self.peek().text) {
            self.bump()
        } else {
            Err(self.fail("名前"))
        }
    }

    /// 並びが、ここで終わる。
    fn done(&self) -> Checked {
        if self.rest.is_empty() {
            Ok(())
        } else {
            Err(self.fail("ここで終わること"))
        }
    }

    fn cursor(&self) -> Cursor {
        Cursor {
            rest: self.rest.to_vec(),
            end: self.end.clone(),
        }
    }

    /// `,` で区切った、一つ以上の要素。
    fn list(&mut self, mut element: impl FnMut(&mut Reader<'a>) -> Checked) -> Checked {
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

/// 葉 `enclosed`。
pub(crate) fn enclosed(at: &Cursor) -> Checked<(Cursor, Cursor)> {
    let wrong = |found: &Token, expected: &str| -> Error {
        OutOfOrder {
            expected: expected.to_string(),
            found: found.clone(),
        }
        .into()
    };
    let first = at.rest.first().unwrap_or(&at.end);
    if first.text != "(" {
        return Err(wrong(first, "("));
    }
    let mut depth = 0;
    for (index, token) in at.rest.iter().enumerate() {
        match token.text.as_str() {
            "(" => depth += 1,
            ")" => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            let inside = Cursor {
                rest: at.rest[1..index].to_vec(),
                end: crate::lexeme::end_before(token),
            };
            let next = Cursor {
                rest: at.rest[index + 1..].to_vec(),
                end: at.end.clone(),
            };
            return Ok((inside, next));
        }
    }
    Err(wrong(&at.end, ")"))
}

/// 葉 `separated`。要素の、並びの終わりの位置は、後ろの `,`。最後の要素では、`at` の並びの終わり。
pub(crate) fn separated(at: &Cursor) -> Vec<Cursor> {
    let mut items = Vec::new();
    if at.rest.is_empty() {
        return items;
    }
    let mut depth = 0usize;
    let mut from = 0;
    for (index, token) in at.rest.iter().enumerate() {
        match token.text.as_str() {
            "(" => depth += 1,
            ")" => depth = depth.saturating_sub(1),
            "," if depth == 0 => {
                items.push(Cursor {
                    rest: at.rest[from..index].to_vec(),
                    end: crate::lexeme::end_before(token),
                });
                from = index + 1;
            }
            _ => {}
        }
    }
    items.push(Cursor {
        rest: at.rest[from..].to_vec(),
        end: at.end.clone(),
    });
    items
}

// ---- 型（`main/docs/grammar.md`「型」） ----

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

/// `Type`。戻り値は、解決の前の木（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ7`）。
fn type_expr(r: &mut Reader<'_>) -> Checked<TypeExpr> {
    let prefix = type_prefix(r)?;
    let suffixes = type_suffixes(r)?.into_iter().cloned().collect();
    let cases = on_cases(r)?;
    Ok(TypeExpr {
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
fn return_type(r: &mut Reader<'_>) -> Checked<TypeOrKeyword> {
    if r.is("void") || r.is("never") {
        Ok(TypeOrKeyword::Keyword(r.bump()?.clone()))
    } else {
        Ok(TypeOrKeyword::Typed(type_expr(r)?))
    }
}

/// 葉 `typeExpr`。戻り値は、読んだ型の式と、その後ろの位置。
pub(crate) fn type_expr_at(at: &Cursor) -> Checked<(TypeExpr, Cursor)> {
    let mut r = Reader::new(at);
    let expr = type_expr(&mut r)?;
    Ok((expr, r.cursor()))
}

// ---- デコレータの適用（`main/docs/grammar.md`「デコレータの適用」） ----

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

/// `Decorator` 一つ。核の印は、デコレータの宣言の前にだけ書けるので、ここでは、順序の違反。
fn decorator(r: &mut Reader<'_>) -> Checked<Decorator> {
    r.expect("@")?;
    if CORE_MARKS.contains(&r.peek().text.as_str()) {
        return Err(r.fail("デコレータの名前（核の印は、デコレータの宣言の前にだけ書ける）"));
    }
    let name = decorator_ref(r)?.clone();
    let args = if r.is("(") { args(r)? } else { Vec::new() };
    Ok(Decorator { name, args })
}

/// 葉 `decorators`。戻り値は、読んだ適用と、その後ろの位置。
pub(crate) fn decorators_at(at: &Cursor) -> Checked<(Vec<Decorator>, Cursor)> {
    let mut r = Reader::new(at);
    let mut found = Vec::new();
    while r.is("@") {
        found.push(decorator(&mut r)?);
    }
    Ok((found, r.cursor()))
}

// ---- 範囲の、修飾と終端 ----

/// 修飾を持たない。
fn no_modifiers(chunk: &Chunk) -> Checked {
    Reader::new(&chunk.modifiers).done()
}

/// 終端は、`texts` の並び。
fn tail(chunk: &Chunk, texts: &[&str]) -> Checked {
    let mut r = Reader::new(&chunk.tail);
    for text in texts {
        r.expect(text)?;
    }
    r.done()
}

// ---- 関数の型と節（`main/docs/grammar.md`「op」「decorator の宣言」） ----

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

/// 節一つ。節の頭でなければ、読まずに、`None` を返す。`decorator` は、デコレータの宣言の節（`DecoratorClause`）か:
/// `outer throws` と `catches` は、そこにだけ書ける。
fn clause(r: &mut Reader<'_>, decorator: bool) -> Checked<Option<Clause>> {
    let outer = if decorator && r.is("outer") && r.ahead(1).text == "throws" {
        Some(r.bump()?.clone())
    } else {
        None
    };
    let found = if r.eat("throws")? {
        Clause::Throws(throws_rest(r, outer)?)
    } else if r.eat("reads")? {
        Clause::Reads(names(r)?)
    } else if r.eat("effects")? {
        Clause::Effects(names(r)?)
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
fn clauses(r: &mut Reader<'_>, decorator: bool) -> Checked<Vec<Clause>> {
    let mut found = Vec::new();
    while let Some(one) = clause(r, decorator)? {
        found.push(one);
    }
    Ok(found)
}

/// 葉 `opType`: 戻り値と節の、少なくとも一つ。戻り値は、読んだ関数の型と、その後ろの位置。
pub(crate) fn op_type_at(at: &Cursor) -> Checked<(FnType, Cursor)> {
    let mut r = Reader::new(at);
    let (returns, first) = match clause(&mut r, false)? {
        Some(first) => (None, Some(first)),
        None => (Some(return_type(&mut r)?), None),
    };
    let mut found: Vec<Clause> = first.into_iter().collect();
    found.extend(clauses(&mut r, false)?);
    let type_ = FnType {
        returns,
        clauses: found,
    };
    Ok((type_, r.cursor()))
}

// ---- effect（`main/docs/grammar.md`「exception / effect / read」） ----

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

/// 葉 `effectType`。
pub(crate) fn effect_type_at(at: &Cursor) -> Checked<EffectType> {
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
    let target = effect_target(&mut r)?;
    r.done()?;
    Ok(EffectType {
        returns,
        throws,
        target,
    })
}

// ---- classify（`main/docs/grammar.md`「classify」） ----

/// 葉 `classifySubject`。
pub(crate) fn classify_subject_at(at: &Cursor) -> Checked<ClassifySubject> {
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
    if r.eat("any")? {
        r.expect("exception")?;
        r.expect("as")?;
        if r.is("else") {
            return Ok(CaseTyping::Exception(ExceptionTyping {
                exceptions: Vec::new(),
                rest: Some(r.bump()?.clone()),
            }));
        }
        let mut exceptions = vec![r.qualified()?.clone()];
        while r.eat("|")? {
            exceptions.push(r.qualified()?.clone());
        }
        return Ok(CaseTyping::Exception(ExceptionTyping {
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
    Ok(CaseTyping::Value(ValueTyping { subject, type_ }))
}

/// 葉 `caseTypings`。
pub(crate) fn case_typings_at(at: &Cursor) -> Checked<Vec<CaseTyping>> {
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

// ---- decorator の宣言（`main/docs/grammar.md`「decorator の宣言」） ----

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

/// `DecoratorName`。
fn decorator_name<'a>(r: &mut Reader<'a>) -> Checked<&'a Token> {
    if r.kind() == Lexeme::Ident || (r.kind() == Lexeme::Word && !r.is("fn")) {
        r.bump()
    } else {
        Err(r.fail("デコレータの名前"))
    }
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
    let first = r.peek();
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
    let subject = TypeExpr {
        prefix,
        suffixes: suffixes.into_iter().cloned().collect(),
        cases: on_cases(r)?,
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
            Ok(TypeExpr {
                prefix: type_prefix(r)?,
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
    ];
    if !targets.contains(&r.peek().text.as_str()) {
        return Err(r.fail("付ける先の種類"));
    }
    Ok(KindRef::Word(r.bump()?.clone()))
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

/// 葉 `decoratorHead`。
pub(crate) fn decorator_head(chunk: &Chunk) -> Checked<DecoratorDecl> {
    let head = &chunk.head.rest;
    let text = |at: usize| head.get(at).map_or("", |token| token.text.as_str());
    let form = if text(1) == "fn" {
        DecoratorForm::Function
    } else if text(2) == "=" {
        DecoratorForm::Alias
    } else {
        DecoratorForm::Targets
    };
    let (modifiers, marks) = decorator_modifiers(chunk, form)?;
    let mut r = Reader::new(&chunk.head);
    r.expect("decorator")?;
    let tree = match form {
        DecoratorForm::Function => {
            r.bump()?;
            let name = decorator_name(&mut r)?.clone();
            let params = decorator_params(&mut r, true)?;
            let found = if r.eat(":")? {
                let found = clauses(&mut r, true)?;
                if found.is_empty() {
                    return Err(r.fail("節"));
                }
                found
            } else {
                Vec::new()
            };
            let tree = DecoratorDecl::Fn(FnDecorator {
                modifiers,
                marks,
                name,
                wrapped: params.wrapped,
                params: params.params,
                rest: params.rest,
                clauses: found,
            });
            if r.eat("{")? {
                r.done()?;
                tail(chunk, &["}"])?;
                return Ok(tree);
            }
            tree
        }
        DecoratorForm::Targets => {
            let name = decorator_name(&mut r)?.clone();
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
            DecoratorDecl::For(ForDecorator {
                modifiers,
                marks,
                name,
                params: params.params,
                rest: params.rest,
                targets,
            })
        }
        DecoratorForm::Alias => {
            let name = decorator_name(&mut r)?.clone();
            r.expect("=")?;
            let target = Decorator {
                name: decorator_ref(&mut r)?.clone(),
                args: args(&mut r)?,
            };
            DecoratorDecl::Alias(AliasDecorator {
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

// ---- 配線（`main/docs/grammar.md`「配線」） ----

/// `Atom`。
fn atom(r: &mut Reader<'_>) -> Checked {
    let text = r.peek().text.as_str();
    match r.kind() {
        // `Path` と `Literal`
        Lexeme::Ident
        | Lexeme::Name
        | Lexeme::Str
        | Lexeme::Int
        | Lexeme::Float
        | Lexeme::Duration => {
            r.bump()?;
        }
        Lexeme::Word if matches!(text, "true" | "false" | "none") => {
            r.bump()?;
        }
        Lexeme::Symbol if text == "{" => {
            r.bump()?;
            while !r.is("}") {
                record_field(r)?;
                if !r.eat(",")? {
                    break;
                }
            }
            r.expect("}")?;
        }
        Lexeme::Symbol if text == "[" => {
            r.bump()?;
            while !r.is("]") {
                atom(r)?;
                if !r.eat(",")? {
                    break;
                }
            }
            r.expect("]")?;
        }
        _ => return Err(r.fail("値")),
    }
    if r.eat("??")? {
        atom(r)?;
    }
    Ok(())
}

/// `RecordField`: フィールドの名前と値か、値を省いた命名。
fn record_field(r: &mut Reader<'_>) -> Checked {
    if r.ahead(1).text == ":" {
        r.expect_kind(&[Lexeme::Ident, Lexeme::Word], "フィールドの名前")?;
        r.bump()?;
        atom(r)
    } else {
        r.ident().map(drop)
    }
}

/// 呼び出しと `throw` の、丸括弧と引数。`empty` は、引数のない丸括弧を書けるか。
fn call_args(r: &mut Reader<'_>, empty: bool) -> Checked {
    r.expect("(")?;
    if !(empty && r.is(")")) {
        r.list(atom)?;
    }
    r.expect(")")
}

/// `Call` か `Atom`。名前の後ろが `(` なら、`Call`。
fn call_or_atom(r: &mut Reader<'_>) -> Checked {
    if matches!(r.kind(), Lexeme::Ident | Lexeme::Name) && r.ahead(1).text == "(" {
        r.qualified()?;
        call_args(r, true)
    } else {
        atom(r)
    }
}

/// `Match` の、本体の `{` まで。
fn match_head(r: &mut Reader<'_>) -> Checked {
    r.expect("match")?;
    r.expect("(")?;
    if !r.is("by") {
        atom(r)?;
    }
    r.expect("by")?;
    if r.is("single") {
        return Err(r.fail("分類の名前"));
    }
    r.qualified()?;
    r.expect(")")?;
    r.expect("{")
}

/// `Expr`。
fn expr(r: &mut Reader<'_>) -> Checked {
    if r.is("match") {
        match_head(r)
    } else {
        call_or_atom(r)
    }
}

/// `Throw`。
fn throw(r: &mut Reader<'_>) -> Checked {
    r.expect("throw")?;
    r.qualified()?;
    if r.is("(") {
        call_args(r, false)?;
    }
    Ok(())
}

/// `For` の、ブロックの `{` まで。
fn for_head(r: &mut Reader<'_>) -> Checked {
    r.expect("for")?;
    r.expect("(")?;
    r.expect("val")?;
    r.ident()?;
    r.expect("of")?;
    atom(r)?;
    r.expect(")")?;
    r.expect("{")
}

/// `ValName`。
fn val_name(r: &mut Reader<'_>) -> Checked {
    r.ident()?;
    if r.eat(":")? {
        type_expr(r)?;
    }
    Ok(())
}

/// 文の先端。`arm` は、`disjoint` の、文の一つのアーム（`ArmStmt`）か: `val`、`return`、`try`、`catch`、`throw` を書けない。
fn statement_head(r: &mut Reader<'_>, arm: bool) -> Checked {
    let text = r.peek().text.as_str();
    match text {
        "val" | "return" | "try" | "catch" | "throw" if arm => return Err(r.fail("アームの文")),
        "val" => {
            r.bump()?;
            val_name(r)?;
            if r.eat("=")? {
                expr(r)?;
            } else {
                while r.eat(",")? {
                    val_name(r)?;
                }
            }
        }
        "return" => {
            r.bump()?;
            expr(r)?;
        }
        "match" => match_head(r)?,
        "disjoint" => {
            r.bump()?;
            if r.is("for") {
                for_head(r)?;
            } else {
                r.expect("{")?;
            }
        }
        "for" => for_head(r)?,
        "try" => {
            r.bump()?;
            r.expect("{")?;
        }
        "catch" => {
            r.bump()?;
            r.expect("(")?;
            r.ident()?;
            if r.eat("by")? {
                r.qualified()?;
            }
            r.expect(")")?;
            r.expect("{")?;
        }
        "throw" => throw(r)?,
        _ if r.kind() == Lexeme::Ident && matches!(r.ahead(1).text.as_str(), "=" | "collect") => {
            r.bump()?;
            r.bump()?;
            expr(r)?;
        }
        _ if matches!(r.kind(), Lexeme::Ident | Lexeme::Name) => {
            r.qualified()?;
            call_args(r, true)?;
        }
        _ => return Err(r.fail("文")),
    }
    r.done()
}

/// 文の終端（`End`）: 本体を持てば、`}` と、省ける `;`。本体がなければ `;` で、先端が `}` で終わるときだけ、省ける。
/// `try` の範囲の終端は、`}` だけ。
fn statement_tail(chunk: &Chunk) -> Checked {
    let head = &chunk.head.rest;
    let mut r = Reader::new(&chunk.tail);
    if has_body(chunk) {
        r.expect("}")?;
        if head.first().is_none_or(|token| token.text != "try") {
            r.eat(";")?;
        }
    } else if head.last().is_some_and(|token| token.text == "}") {
        r.eat(";")?;
    } else {
        r.expect(";")?;
    }
    r.done()
}

/// 葉 `statement`。
pub(crate) fn statement(chunk: &Chunk) -> Checked {
    no_modifiers(chunk)?;
    statement_head(&mut Reader::new(&chunk.head), false)?;
    statement_tail(chunk)
}

/// 葉 `disjointArm`: ブロック（先端が `{` だけ）か、文の一つ。
pub(crate) fn disjoint_arm(chunk: &Chunk) -> Checked {
    no_modifiers(chunk)?;
    let mut r = Reader::new(&chunk.head);
    if r.is("{") {
        r.bump()?;
        r.done()?;
    } else {
        statement_head(&mut r, true)?;
    }
    statement_tail(chunk)
}

/// 葉 `matchArm`。
pub(crate) fn match_arm(chunk: &Chunk) -> Checked {
    no_modifiers(chunk)?;
    let mut r = Reader::new(&chunk.head);
    if !r.eat("else")? {
        r.list(|r| r.ident().map(drop))?;
    }
    r.expect("=>")?;
    if has_body(chunk) {
        r.expect("{")?;
        r.done()?;
        return tail(chunk, &["}", ";"]);
    }
    if r.is("throw") {
        throw(&mut r)?;
    } else {
        call_or_atom(&mut r)?;
    }
    r.done()?;
    tail(chunk, &[";"])
}

// ---- 本体の中の、要素の並び ----

/// 並びを外した要素 `element` の違反。来た字句は、その要素の、最初の字句。
fn misplaced(expected: &str, element: &Chunk) -> Error {
    out_of_sequence(expected, crate::ranges::first_token(element))
}

fn out_of_sequence(expected: &str, found: &Token) -> Error {
    OutOfOrder {
        expected: expected.to_string(),
        found: found.clone(),
    }
    .into()
}

/// 範囲の終端の、最初の字句。終端が空なら、並びの終わりを表す字句。
fn tail_start(chunk: &Chunk) -> &Token {
    chunk.tail.rest.first().unwrap_or(&chunk.tail.end)
}

/// 葉 `memberSequence`。
pub(crate) fn member_sequence(owner: &Chunk) -> Checked {
    use crate::generated::ModelMember;
    let is_index = |chunk: &Chunk| crate::ranges::model_member(chunk) == ModelMember::Index;
    let head = &owner.head.rest;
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

/// 葉 `statementSequence`（`closing` が偽）と `closingSequence`（真）。
///
/// `catch` の範囲のない `try` の範囲の違反で、来た字句は、`catch` の来る位置の字句: 次の要素の、最初の字句。次の要素が
/// なければ、ブロックの終端の、最初の字句。
pub(crate) fn statement_sequence(block: &Chunk, closing: bool) -> Checked {
    let word = crate::ranges::head_word;
    for (index, element) in block.body.iter().enumerate() {
        let last = index + 1 == block.body.len();
        let previous = index.checked_sub(1).map(|before| word(&block.body[before]));
        match word(element) {
            "throw" if !(closing && last) => {
                let expected = if closing {
                    "throw の文は、ブロックの最後"
                } else {
                    "throw でない文"
                };
                return Err(misplaced(expected, element));
            }
            "catch" if previous != Some("try") => {
                return Err(misplaced("try のブロックの後ろの catch", element));
            }
            "try" => match block.body.get(index + 1) {
                Some(next) if word(next) == "catch" => {}
                Some(next) => return Err(misplaced("catch", next)),
                None => return Err(out_of_sequence("catch", tail_start(block))),
            },
            _ => {}
        }
    }
    Ok(())
}

/// 葉 `armSequence`。
pub(crate) fn arm_sequence(block: &Chunk) -> Checked {
    let is_else = |arm: &Chunk| crate::ranges::head_word(arm) == "else";
    let Some(first) = block.body.first() else {
        return Err(out_of_sequence("アーム", tail_start(block)));
    };
    if is_else(first) {
        return Err(misplaced("else でないアーム", first));
    }
    let after_else = block.body.iter().skip_while(|arm| !is_else(arm)).nth(1);
    match after_else {
        Some(arm) => Err(misplaced("else のアームは、最後", arm)),
        None => Ok(()),
    }
}

/// 葉 `disjointSequence`。
pub(crate) fn disjoint_sequence(block: &Chunk) -> Checked {
    if block.body.len() < 2 {
        return Err(out_of_sequence("二つ以上のアーム", tail_start(block)));
    }
    Ok(())
}
