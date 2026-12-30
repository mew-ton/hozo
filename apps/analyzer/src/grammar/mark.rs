use super::*;

pub(super) struct Mark<'a> {
    pub(super) first: &'a Token,
    pub(super) at: usize,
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

    pub(super) fn mark(&self) -> Mark<'a> {
        Mark {
            first: self.peek(),
            at: self.all.len() - self.rest.len(),
        }
    }

    pub(super) fn after(&self, mark: &Mark<'a>) -> impl DoubleEndedIterator<Item = &'a Token> {
        let read = self.all.len() - self.rest.len();
        self.all[..read].iter().skip(mark.at + 1)
    }

    pub(super) fn since(&self, mark: &Mark<'a>) -> Range {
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

pub(super) fn last_element(token: &Token) -> &str {
    elements(&token.text).next_back().unwrap_or("")
}

pub(super) const FORMS: &[&str] = &["list", "nullable", "single"];

/// `TypePrefix`（`void`・`never` は含まない）。
pub(super) fn type_prefix(r: &mut Reader<'_>) -> Checked<TypePrefix> {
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
pub(super) fn type_suffixes<'a>(r: &mut Reader<'a>) -> Checked<Vec<&'a Token>> {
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

pub(super) fn on_cases(r: &mut Reader<'_>) -> Checked<Vec<Token>> {
    let mut cases = Vec::new();
    if r.eat("on")? {
        cases.push(case_ref(r)?.clone());
        while r.eat("|")? {
            cases.push(case_ref(r)?.clone());
        }
    }
    Ok(cases)
}

/// 分類名とケース名を `.` でつないだ名前。
pub(super) fn case_ref<'a>(r: &mut Reader<'a>) -> Checked<&'a Token> {
    if r.kind() == Lexeme::Name && is_qualified_name(&r.peek().text) {
        r.bump()
    } else {
        Err(r.fail("分類の名前.ケースの名前"))
    }
}

pub(super) const CORE_MARKS: &[&str] = &["repeatable", "entry", "hint", "fakeable"];

/// 最後の要素のみ予約語を許すデコレータ名。
pub(super) fn decorator_ref<'a>(r: &mut Reader<'a>) -> Checked<&'a Token> {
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

pub(super) fn arg_term<'a>(r: &mut Reader<'a>) -> Checked<&'a Token> {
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

pub(super) fn arg_value(r: &mut Reader<'_>) -> Checked<ArgValue> {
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
    if r.eat("{")? {
        let mut fields = Vec::new();
        if !r.is("}") {
            r.list(|r| {
                let name = r
                    .expect_kind(&[Lexeme::Ident, Lexeme::Word], "フィールドの名前")?
                    .clone();
                r.expect(":")?;
                fields.push(ArgField {
                    name,
                    value: arg_value(r)?,
                });
                Ok(())
            })?;
        }
        r.expect("}")?;
        return Ok(ArgValue::Record(ArgRecord {
            fields,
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
pub(super) fn args(r: &mut Reader<'_>) -> Checked<Vec<Arg>> {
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

pub(super) fn tail(chunk: &Chunk, texts: &[&str]) -> Checked {
    let mut r = Reader::new(&chunk.tail);
    for text in texts {
        r.expect(text)?;
    }
    r.done()
}
