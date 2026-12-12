//! 字句の順序を確かめる葉: 生成規則の名前を持つ葉（`typeExpr`、`decorators`、`opType`）と、範囲を受け取る葉（決定
//! ANALYZER_ADR3 の表）。生成規則の持ち主は `main/docs/grammar.md`。
//! 葉 `typeExpr` は、読んだ型の式を、解決の前の木（`TypeExpr`）にして返す。
//!
//! どの葉も、字句を [`Reader`] で一つずつ読む。順序を外した字句は、例外 `OutOfOrder`。読んだ字句そのものの誤りは、葉 `step` と
//! 同じ例外（`Unreadable`、`OutOfRange`）で、順序の違反より先に投げる。

use hozo_runtime::Error;

use crate::generated::{
    Chunk, Cursor, OutOfOrder, OutOfRange, ShapedType, Token, TypeExpr, TypePrefix, Unreadable,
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

/// `Type`。戻り値は、解決の前の木（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ7`）。
fn type_expr(r: &mut Reader<'_>) -> Checked<TypeExpr> {
    let prefix = type_prefix(r)?;
    let suffixes = type_suffixes(r)?.into_iter().cloned().collect();
    let mut cases = Vec::new();
    if r.eat("on")? {
        cases.push(case_ref(r)?.clone());
        while r.eat("|")? {
            cases.push(case_ref(r)?.clone());
        }
    }
    Ok(TypeExpr {
        prefix,
        suffixes,
        cases,
    })
}

/// `Type` が来る。木は、使わない。
fn typed(r: &mut Reader<'_>) -> Checked {
    type_expr(r).map(drop)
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
fn return_type(r: &mut Reader<'_>) -> Checked {
    if r.is("void") || r.is("never") {
        r.bump()?;
        Ok(())
    } else {
        typed(r)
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
fn decorator_ref(r: &mut Reader<'_>) -> Checked {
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
    r.bump()?;
    Ok(())
}

/// `ArgTerm`。
fn arg_term(r: &mut Reader<'_>) -> Checked {
    let text = r.peek().text.as_str();
    let literal = match r.kind() {
        Lexeme::Str | Lexeme::Int | Lexeme::Float | Lexeme::Duration => true,
        Lexeme::Word => text == "true" || text == "false",
        _ => false,
    };
    if literal || is_qualified_name(text) {
        r.bump()?;
        Ok(())
    } else {
        Err(r.fail("引数の値"))
    }
}

/// `ArgValue`。
fn arg_value(r: &mut Reader<'_>) -> Checked {
    if r.eat("[")? {
        if !r.is("]") {
            r.list(arg_value)?;
        }
        return r.expect("]");
    }
    arg_term(r)?;
    while r.eat("|")? {
        arg_term(r)?;
    }
    Ok(())
}

/// `Args`。名前で渡す引数の後ろに、位置で渡す引数は、書けない。
fn args(r: &mut Reader<'_>) -> Checked {
    r.expect("(")?;
    if !r.is(")") {
        let mut named = false;
        r.list(|r| {
            if r.kind() == Lexeme::Ident && r.ahead(1).text == ":" {
                named = true;
                r.bump()?;
                r.bump()?;
            } else if named {
                return Err(r.fail("名前で渡す引数"));
            }
            arg_value(r)
        })?;
    }
    r.expect(")")
}

/// `Decorator` 一つ。核の印は、デコレータの宣言の前にだけ書けるので、ここでは、順序の違反。
fn decorator(r: &mut Reader<'_>) -> Checked {
    r.expect("@")?;
    if CORE_MARKS.contains(&r.peek().text.as_str()) {
        return Err(r.fail("デコレータの名前（核の印は、デコレータの宣言の前にだけ書ける）"));
    }
    decorator_ref(r)?;
    if r.is("(") {
        args(r)?;
    }
    Ok(())
}

/// 葉 `decorators`。
pub(crate) fn decorators_at(at: &Cursor) -> Checked<Cursor> {
    let mut r = Reader::new(at);
    while r.is("@") {
        decorator(&mut r)?;
    }
    Ok(r.cursor())
}

// ---- 範囲の、修飾と終端 ----

/// 修飾: 説明のコメント、デコレータの適用、`export`（`exportable` のときだけ）の順。
fn modifiers(chunk: &Chunk, exportable: bool) -> Checked {
    let mut r = Reader::new(&chunk.modifiers);
    if r.kind() == Lexeme::DocComment {
        r.bump()?;
    }
    while r.is("@") {
        decorator(&mut r)?;
    }
    if exportable {
        r.eat("export")?;
    }
    r.done()
}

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

/// `ThrowsClause` の、`throws` の後ろ: 例外の並びと、関係（`Relation`）の並び。
fn throws_rest(r: &mut Reader<'_>) -> Checked {
    r.list(|r| r.qualified().map(drop))?;
    while r.is("prevents") || r.is("keeps") {
        r.bump()?;
        r.expect("effects")?;
    }
    Ok(())
}

/// 節一つ。節の頭でなければ、読まずに、偽を返す。`decorator` は、デコレータの宣言の節（`DecoratorClause`）か。
fn clause(r: &mut Reader<'_>, decorator: bool) -> Checked<bool> {
    let outer = decorator && r.is("outer") && r.ahead(1).text == "throws";
    if outer {
        r.bump()?;
    }
    if r.eat("throws")? {
        throws_rest(r)?;
    } else if r.eat("reads")? || r.eat("effects")? {
        r.list(|r| r.qualified().map(drop))?;
    } else if decorator && r.eat("catches")? {
        r.list(|r| r.qualified().map(drop))?;
        if r.eat("halts")? {
            r.qualified()?;
        } else if !(r.eat("recovers")? || r.eat("ignores")?) {
            return Err(r.fail("recovers か halts か ignores"));
        }
    } else {
        return Ok(false);
    }
    Ok(true)
}

/// 葉 `opType`: 戻り値と節の、少なくとも一つ。
pub(crate) fn op_type_at(at: &Cursor) -> Checked<Cursor> {
    let mut r = Reader::new(at);
    if !clause(&mut r, false)? {
        return_type(&mut r)?;
    }
    while clause(&mut r, false)? {}
    Ok(r.cursor())
}

/// `OpParams`。
fn op_params(r: &mut Reader<'_>) -> Checked {
    r.expect("(")?;
    if !r.is(")") {
        r.list(|r| {
            r.ident()?;
            r.expect(":")?;
            typed(r)
        })?;
    }
    r.expect(")")
}

// ---- effect（`main/docs/grammar.md`「exception / effect / read」） ----

/// 状態の操作（`StateOp`）。
const STATE_OPS: &[&str] = &["post", "put", "delete"];

/// `CaseSet`。
fn case_set(r: &mut Reader<'_>) -> Checked {
    if r.eat("any")? {
        Ok(())
    } else {
        r.list(|r| r.ident().map(drop))
    }
}

/// 葉 `effectDecl`。
pub(crate) fn effect_decl(chunk: &Chunk) -> Checked {
    modifiers(chunk, false)?;
    let mut r = Reader::new(&chunk.head);
    r.expect("effect")?;
    r.expect("fn")?;
    r.ident()?;
    op_params(&mut r)?;
    r.expect(":")?;
    if !r.is("throws") && !r.is("effects") {
        return_type(&mut r)?;
    }
    if r.eat("throws")? {
        r.list(|r| r.qualified().map(drop))?;
    }
    r.expect("effects")?;
    let target = r.qualified()?;
    if lexeme(&target.text) == Lexeme::Name && STATE_OPS.contains(&last_element(target)) {
        // 行の遷移（`RowClause`）
        if r.eat("as")? && !r.eat("else")? {
            case_ref(&mut r)?;
        }
    } else {
        r.expect("as")?;
        case_set(&mut r)?;
        r.expect("->")?;
        case_set(&mut r)?;
    }
    r.done()?;
    tail(chunk, &[";"])
}

// ---- classify（`main/docs/grammar.md`「classify」） ----

/// 葉 `classifyHead`。
pub(crate) fn classify_head(chunk: &Chunk) -> Checked {
    modifiers(chunk, true)?;
    let mut r = Reader::new(&chunk.head);
    r.expect("classify")?;
    r.ident()?;
    r.expect("of")?;
    if r.eat("any")? {
        r.expect("exception")?;
    } else if !r.eat("never")? {
        r.list(typed)?;
    }
    r.expect("{")?;
    r.done()?;
    tail(chunk, &["}"])
}

/// `CaseTyping`。
fn case_typing(r: &mut Reader<'_>) -> Checked {
    if r.eat("any")? {
        r.expect("exception")?;
        r.expect("as")?;
        if !r.eat("else")? {
            r.qualified()?;
            while r.eat("|")? {
                r.qualified()?;
            }
        }
        return Ok(());
    }
    type_expr(r)?;
    r.expect("as")?;
    if r.eat("else")? || r.eat("none")? {
        Ok(())
    } else {
        typed(r)
    }
}

/// 葉 `caseDecl`。
pub(crate) fn case_decl(chunk: &Chunk) -> Checked {
    modifiers(chunk, false)?;
    let mut r = Reader::new(&chunk.head);
    r.ident()?;
    if r.eat(":")? {
        r.list(case_typing)?;
    }
    r.done()?;
    tail(chunk, &[";"])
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
fn decorator_name(r: &mut Reader<'_>) -> Checked {
    if r.kind() == Lexeme::Ident || (r.kind() == Lexeme::Word && !r.is("fn")) {
        r.bump()?;
        Ok(())
    } else {
        Err(r.fail("デコレータの名前"))
    }
}

/// `CaseKind`。型で絞る形の対象に、省略可能な型（いちばん外が `?` か、`nullable<…>`）は、書けない。
fn case_kind(r: &mut Reader<'_>, at: CaseTypeAt) -> Checked {
    r.expect("case")?;
    if !r.eat("of")? {
        return optional_mark(r, at);
    }
    if r.eat("any")? || r.eat("never")? {
        return optional_mark(r, at);
    }
    let subject = r.peek();
    let nullable = subject.text == "nullable";
    type_prefix(r)?;
    let mut suffixes = type_suffixes(r)?;
    // 引数を省ける印の位置では、最後の `?` 一つは、その印。`??` は、`?` 二つなので、一つが、型に残る
    if at == CaseTypeAt::Optional && suffixes.last().is_some_and(|mark| mark.text == "?") {
        suffixes.pop();
    }
    let expected = "省略可能でない型（省略可能な型を対象にする分類のケースは、case of 分類の名前）";
    match suffixes.last() {
        Some(mark) if mark.text != "[" => Err(out_of_order(expected, mark)),
        None if nullable => Err(out_of_order(expected, subject)),
        _ => Ok(()),
    }
}

/// 引数を省ける印 `?` が、あれば、来る。
fn optional_mark(r: &mut Reader<'_>, at: CaseTypeAt) -> Checked {
    if at == CaseTypeAt::Optional {
        r.eat("?")?;
    }
    Ok(())
}

/// `AnyType` の、`any` の後ろ。
fn any_kind(r: &mut Reader<'_>, at: CaseTypeAt) -> Checked {
    if r.is("case") {
        return case_kind(r, at);
    }
    let kinds = ["exception", "effect", "state", "op", "model", "variant"];
    if !kinds.contains(&r.peek().text.as_str()) {
        return Err(r.fail("any の種類"));
    }
    r.bump()?;
    if r.eat("on")? {
        let target = r.peek();
        if lexeme(&target.text) != Lexeme::Name || !STATE_OPS.contains(&last_element(target)) {
            return Err(r.fail("状態.操作"));
        }
        r.qualified()?;
    }
    optional_mark(r, at)
}

/// `ParamType`（`rest` が偽）と `RestType`（真）。`RestType` は、`?` も `[]` も付けない。
fn param_type(r: &mut Reader<'_>, rest: bool) -> Checked {
    if r.eat("any")? {
        let at = if rest {
            CaseTypeAt::Plain
        } else {
            CaseTypeAt::Optional
        };
        return any_kind(r, at);
    }
    let one = |r: &mut Reader<'_>| {
        if rest {
            type_prefix(r).map(drop)
        } else {
            typed(r)
        }
    };
    one(r)?;
    while r.eat("|")? {
        one(r)?;
    }
    Ok(())
}

/// `Params` と `FnParams` の、丸括弧と中身。`wrapped` は、最初の引数に、包んだ関数の引数（`WrappedParam`）を書けるか。
fn decorator_params(r: &mut Reader<'_>, wrapped: bool) -> Checked {
    r.expect("(")?;
    let mut first = true;
    while !r.is(")") {
        if !first {
            r.expect(",")?;
        }
        let rest = r.eat("...")?;
        r.ident()?;
        r.expect(":")?;
        if wrapped && first && !rest && r.is("fn") {
            r.bump()?;
        } else {
            param_type(r, rest)?;
        }
        if rest {
            break;
        }
        first = false;
    }
    r.expect(")")
}

/// `Target`。
fn target(r: &mut Reader<'_>) -> Checked {
    if r.is("case") {
        return case_kind(r, CaseTypeAt::Plain);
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
    r.bump()?;
    Ok(())
}

/// デコレータの宣言の修飾: 説明のコメント、デコレータの適用、核の印、`export` の順。
///
/// 核の印は、それぞれ一度まで。別名の形には、付けられない。`@entry` は、`decorator fn` にだけ。`@external` は、書けない。
fn decorator_modifiers(chunk: &Chunk, form: DecoratorForm) -> Checked {
    let mut r = Reader::new(&chunk.modifiers);
    if r.kind() == Lexeme::DocComment {
        r.bump()?;
    }
    let mut marks: Vec<&str> = Vec::new();
    while r.is("@") {
        let name = r.ahead(1).text.as_str();
        if CORE_MARKS.contains(&name) {
            let allowed = match form {
                DecoratorForm::Function => true,
                DecoratorForm::Targets => name != "entry",
                DecoratorForm::Alias => false,
            };
            if !allowed || marks.contains(&name) || r.ahead(2).text == "(" {
                return Err(r.fail("この宣言に書ける、引数のない核の印を、一度ずつ"));
            }
            marks.push(name);
            r.bump()?;
            r.bump()?;
        } else if !marks.is_empty() {
            return Err(r.fail("核の印か、export か、decorator"));
        } else if name == "external" {
            return Err(r.fail("節 outer throws（@external は、書けない）"));
        } else {
            decorator(&mut r)?;
        }
    }
    r.eat("export")?;
    r.done()
}

/// 葉 `decoratorHead`。
pub(crate) fn decorator_head(chunk: &Chunk) -> Checked {
    let head = &chunk.head.rest;
    let text = |at: usize| head.get(at).map_or("", |token| token.text.as_str());
    let form = if text(1) == "fn" {
        DecoratorForm::Function
    } else if text(2) == "=" {
        DecoratorForm::Alias
    } else {
        DecoratorForm::Targets
    };
    decorator_modifiers(chunk, form)?;
    let mut r = Reader::new(&chunk.head);
    r.expect("decorator")?;
    match form {
        DecoratorForm::Function => {
            r.bump()?;
            decorator_name(&mut r)?;
            decorator_params(&mut r, true)?;
            if r.eat(":")? {
                if !clause(&mut r, true)? {
                    return Err(r.fail("節"));
                }
                while clause(&mut r, true)? {}
            }
            if r.eat("{")? {
                r.done()?;
                return tail(chunk, &["}"]);
            }
        }
        DecoratorForm::Targets => {
            decorator_name(&mut r)?;
            if r.is("(") {
                decorator_params(&mut r, false)?;
            }
            r.expect("for")?;
            let first = r.peek();
            let mut targets = 0;
            r.list(|r| {
                targets += 1;
                target(r)
            })?;
            // 付ける先が `op` だけの形は、書けない。来た字句は、その `op`
            if targets == 1 && first.text == "op" {
                return Err(out_of_order(
                    "op のほかの、付ける先（op だけに付けるデコレータは、decorator fn 名前(…) と書く）",
                    first,
                ));
            }
        }
        DecoratorForm::Alias => {
            decorator_name(&mut r)?;
            r.expect("=")?;
            decorator_ref(&mut r)?;
            args(&mut r)?;
        }
    }
    r.done()?;
    tail(chunk, &[";"])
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
