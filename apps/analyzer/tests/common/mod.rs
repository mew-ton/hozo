//! 解決の前の木（`spec/analyzer.hozo` の `Tree` と、その中の型）を、テストで比べるための、一行の書き方。
//!
//! 木を、ソースに近い一行の文字列にする（[`Shown`]）。期待は、その文字列を、入力のソースと `main/docs/grammar.md` から、手で書く。
//! 文字列は、字句の文字だけを持つので、字句の位置は、[`Shown::assert_in`] が、ソースに照らして確かめる。
//!
//! | 木 | 書き方 |
//! |---|---|
//! | 字句 | その文字 |
//! | `TypePrefix.Named` | 名前 |
//! | `TypePrefix.Literal` | `lit(リテラル)` |
//! | `TypePrefix.Shaped` | `形の語<中の型>` |
//! | `TypeExpr.suffixes` | `[` は `[]`、ほかは、その文字 |
//! | `TypeExpr.cases` | ` on A\|B` |
//! | `TypeOrKeyword.Keyword` | `kw(語)` |
//! | `Modifiers` | 説明のコメント、`@名前(引数)`、`export` を、空白で区切って、宣言や要素の前に |
//! | `Arg` | `名前: 値` か、値。`ArgValue.Terms` は ` \| ` で、`ArgValue.List` は `[値, 値]` |
//! | `Tree` | アームの名前と `: ` の後ろに、宣言（`Model: A extends B { x: int; }`） |
//! | `Override.type`、`OpDecl.type`、`UnionMember.type` などの、ない所 | 書かない |
//! | `ClassifySubject.AnyException` | `any-exception(any)` |
//! | `ExceptionTyping` | `any exception as A \| B` か `any exception as kw(else)` |
//! | 核の印（`marks`） | 宣言の頭に `marks=[印の名前, 印の名前]`。ないときは `marks=[]` |
//! | `KindRef.Case` | `case` か `case of 対象` |
//! | `AnyType` | `any 種類 on-state 状態.操作 ?`。`on-state` は `AnyType.on`。種類の中の型の絞り込み（`TypeExpr.cases`）は ` on A\|B` |
//! | `ThrowsClause.outer` | `outer+throws 例外`。戻り値の型の名前 `outer` は、`outer throws 例外` |
//! | 残りの引数 | `...名前: 型` |

// テストのクレートごとに、使う書き方が違う。
#![allow(dead_code)]

use hozo_analyzer::generated::{
    AnyType, Arg, ArgValue, ArmType, CaseTyping, ClassifyCase, ClassifySubject, Clause, Decorator,
    DecoratorDecl, DecoratorParam, EffectTarget, EffectType, FnType, KindRef, Member, Modifiers,
    Param, ParamType, Token, Tree, TypeExpr, TypeOrKeyword, TypePrefix, UnionMember,
};
use hozo_common::generated::Position;

/// 木を、一行にしたもの: 文字列と、そこに書いた字句（書いた順）。
#[derive(Default)]
pub struct Shown {
    pub text: String,
    tokens: Vec<Token>,
    /// 核の印の字句（書いた順）。ほかの修飾との前後は、設計が決めていないので、`tokens` とは別に持つ。
    marks: Vec<Token>,
}

/// 位置 `at` の、`source` の中の、バイトのオフセット。列は、コードポイントで数える。
fn offset_of(source: &str, at: &Position) -> usize {
    let line = usize::try_from(at.line).unwrap() - 1;
    let col = usize::try_from(at.col).unwrap() - 1;
    let start: usize = source.split('\n').take(line).map(|l| l.len() + 1).sum();
    let rest = &source[start..];
    start + rest.char_indices().nth(col).map_or(rest.len(), |(i, _)| i)
}

impl Shown {
    fn put(&mut self, text: &str) {
        self.text.push_str(text);
    }

    fn token(&mut self, token: &Token) {
        self.text.push_str(&token.text);
        self.tokens.push(token.clone());
    }

    /// 字句の並びを、`separator` で区切って書く。
    fn tokens(&mut self, tokens: &[Token], separator: &str) {
        for (i, token) in tokens.iter().enumerate() {
            if i > 0 {
                self.put(separator);
            }
            self.token(token);
        }
    }

    /// 要素の並びを、`separator` で区切って書く。
    fn each<T>(&mut self, items: &[T], separator: &str, show: impl Fn(&mut Shown, &T)) {
        for (i, item) in items.iter().enumerate() {
            if i > 0 {
                self.put(separator);
            }
            show(self, item);
        }
    }

    /// 書いた字句が、どれも、`source` の、その位置にある文字で、書いた順に、前から後ろへ並ぶことを確かめる。核の印は、
    /// 核の印どうしで、並びを確かめる。
    pub fn assert_in(&self, source: &str) {
        self.assert_ordered(&self.tokens, source);
        self.assert_ordered(&self.marks, source);
    }

    fn assert_ordered(&self, tokens: &[Token], source: &str) {
        let mut last = 0;
        for token in tokens {
            let start = offset_of(source, &token.range.start);
            let end = offset_of(source, &token.range.end);
            assert!(
                start <= end && source.get(start..end) == Some(token.text.as_str()),
                "{token:?} is not at its position in {source:?}\ntree: {}",
                self.text
            );
            assert!(
                last <= start,
                "{token:?} is before the token written before it\ntree: {}",
                self.text
            );
            last = end;
        }
    }

    pub fn type_expr(&mut self, expr: &TypeExpr) {
        match &expr.prefix {
            TypePrefix::Named(name) => self.token(name),
            TypePrefix::Literal(value) => {
                self.put("lit(");
                self.token(value);
                self.put(")");
            }
            TypePrefix::Shaped(shaped) => {
                self.token(&shaped.shape);
                self.put("<");
                self.type_expr(&shaped.inner);
                self.put(">");
            }
        }
        for suffix in &expr.suffixes {
            self.token(suffix);
            if suffix.text == "[" {
                self.put("]");
            }
        }
        if !expr.cases.is_empty() {
            self.put(" on ");
            self.tokens(&expr.cases, "|");
        }
    }

    fn type_or_keyword(&mut self, value: &TypeOrKeyword) {
        match value {
            TypeOrKeyword::Keyword(word) => {
                self.put("kw(");
                self.token(word);
                self.put(")");
            }
            TypeOrKeyword::Typed(expr) => self.type_expr(expr),
        }
    }

    fn arg_value(&mut self, value: &ArgValue) {
        match value {
            ArgValue::Terms(terms) => self.tokens(terms, " | "),
            ArgValue::List(values) => {
                self.put("[");
                self.each(values, ", ", Shown::arg_value);
                self.put("]");
            }
        }
    }

    fn arg(&mut self, arg: &Arg) {
        if let Some(name) = &arg.name {
            self.token(name);
            self.put(": ");
        }
        self.arg_value(&arg.value);
    }

    pub fn decorator(&mut self, decorator: &Decorator) {
        self.put("@");
        self.token(&decorator.name);
        if !decorator.args.is_empty() {
            self.put("(");
            self.each(&decorator.args, ", ", Shown::arg);
            self.put(")");
        }
    }

    /// 核の印の並びを、`marks=[名前, 名前] ` と書く。
    fn marks(&mut self, marks: &[Token]) {
        let names: Vec<&str> = marks.iter().map(|mark| mark.text.as_str()).collect();
        self.put(&format!("marks=[{}] ", names.join(", ")));
        self.marks.extend(marks.iter().cloned());
    }

    fn modifiers(&mut self, modifiers: &Modifiers) {
        if let Some(doc) = &modifiers.doc {
            self.token(doc);
            self.put(" ");
        }
        for decorator in &modifiers.decorators {
            self.decorator(decorator);
            self.put(" ");
        }
        if let Some(exported) = &modifiers.exported {
            self.token(exported);
            self.put(" ");
        }
    }

    fn member(&mut self, member: &Member) {
        match member {
            Member::Field(field) => {
                self.modifiers(&field.modifiers);
                self.token(&field.name);
                self.put(": ");
                self.type_expr(&field.type_);
            }
            Member::Override(overridden) => {
                self.modifiers(&overridden.modifiers);
                self.put("override ");
                self.token(&overridden.name);
                if let Some(type_) = &overridden.type_ {
                    self.put(": ");
                    self.type_or_keyword(type_);
                }
            }
            Member::Index(index) => {
                self.put("[");
                self.token(&index.name);
                self.put(": ");
                self.type_expr(&index.key);
                self.put("]: ");
                self.type_expr(&index.value);
            }
        }
        self.put(";");
    }

    /// 本体の要素の並び: `{ 要素 要素 }`。
    fn block<T>(&mut self, items: &[T], show: impl Fn(&mut Shown, &T)) {
        self.put("{ ");
        for item in items {
            show(self, item);
            self.put(" ");
        }
        self.put("}");
    }

    fn union_member(&mut self, member: &UnionMember) {
        self.modifiers(&member.modifiers);
        self.token(&member.name);
        match &member.type_ {
            Some(ArmType::Typed(expr)) => {
                self.put(": ");
                self.type_expr(expr);
            }
            Some(ArmType::Inline(members)) => {
                self.put(": ");
                self.block(members, Shown::member);
            }
            None => {}
        }
        self.put(";");
    }

    fn param(&mut self, param: &Param) {
        self.token(&param.name);
        self.put(": ");
        self.type_expr(&param.type_);
    }

    fn params(&mut self, params: &[Param]) {
        self.put("(");
        self.each(params, ", ", Shown::param);
        self.put(")");
    }

    fn clause(&mut self, clause: &Clause) {
        match clause {
            Clause::Throws(throws) => {
                if let Some(outer) = &throws.outer {
                    self.token(outer);
                    self.put("+");
                }
                self.put("throws ");
                self.tokens(&throws.exceptions, ", ");
                for relation in &throws.relations {
                    self.put(" ");
                    self.token(relation);
                }
            }
            Clause::Catches(catches) => {
                self.put("catches ");
                self.tokens(&catches.exceptions, ", ");
                self.put(" ");
                self.token(&catches.handling);
                if let Some(target) = &catches.target {
                    self.put(" ");
                    self.token(target);
                }
            }
            Clause::Reads(elements) => {
                self.put("reads ");
                self.tokens(elements, ", ");
            }
            Clause::Effects(elements) => {
                self.put("effects ");
                self.tokens(elements, ", ");
            }
        }
    }

    /// 戻り値の型（あれば）と、節を、どれも、前に空白を置いて書く。
    fn returns_and_clauses(&mut self, returns: Option<&TypeOrKeyword>, clauses: &[Clause]) {
        if let Some(returns) = returns {
            self.put(" ");
            self.type_or_keyword(returns);
        }
        for clause in clauses {
            self.put(" ");
            self.clause(clause);
        }
    }

    pub fn fn_type(&mut self, type_: &FnType) {
        self.put(":");
        self.returns_and_clauses(type_.returns.as_ref(), &type_.clauses);
    }

    pub fn effect_type(&mut self, type_: &EffectType) {
        self.put(":");
        if let Some(returns) = &type_.returns {
            self.put(" ");
            self.type_or_keyword(returns);
        }
        if !type_.throws.is_empty() {
            self.put(" throws ");
            self.tokens(&type_.throws, ", ");
        }
        self.put(" effects ");
        match &type_.target {
            EffectTarget::Builtin(builtin) => {
                self.token(&builtin.target);
                if let Some(row) = &builtin.row {
                    self.put(" as ");
                    self.token(row);
                }
            }
            EffectTarget::Transition(transition) => {
                self.token(&transition.subject);
                self.put(" as ");
                self.tokens(&transition.before, ", ");
                self.put(" -> ");
                self.tokens(&transition.after, ", ");
            }
        }
    }

    pub fn classify_subject(&mut self, subject: &ClassifySubject) {
        match subject {
            ClassifySubject::Never(word) => {
                self.put("kw(");
                self.token(word);
                self.put(")");
            }
            ClassifySubject::AnyException(any) => {
                self.put("any-exception(");
                self.token(any);
                self.put(")");
            }
            ClassifySubject::Types(types) => self.each(types, ", ", Shown::type_expr),
        }
    }

    fn case_typing(&mut self, typing: &CaseTyping) {
        match typing {
            CaseTyping::Value(value) => {
                self.type_expr(&value.subject);
                self.put(" as ");
                self.type_or_keyword(&value.type_);
            }
            CaseTyping::Exception(exception) => {
                self.put("any exception as ");
                self.tokens(&exception.exceptions, " | ");
                if let Some(rest) = &exception.rest {
                    self.put("kw(");
                    self.token(rest);
                    self.put(")");
                }
            }
        }
    }

    pub fn case_typings(&mut self, typings: &[CaseTyping]) {
        self.each(typings, ", ", Shown::case_typing);
    }

    fn classify_case(&mut self, case: &ClassifyCase) {
        self.modifiers(&case.modifiers);
        self.token(&case.name);
        if !case.typings.is_empty() {
            self.put(": ");
            self.case_typings(&case.typings);
        }
        self.put(";");
    }

    fn kind_ref(&mut self, kind: &KindRef) {
        match kind {
            KindRef::Word(word) => self.token(word),
            KindRef::Case(case) => {
                self.put("case");
                if let Some(subject) = &case.subject {
                    self.put(" of ");
                    self.type_or_keyword(subject);
                }
            }
        }
    }

    fn any_type(&mut self, any: &AnyType) {
        self.put("any ");
        self.kind_ref(&any.kind);
        if let Some(on) = &any.on {
            self.put(" on-state ");
            self.token(on);
        }
        if let Some(optional) = &any.optional {
            self.put(" ");
            self.token(optional);
        }
    }

    fn decorator_param(&mut self, param: &DecoratorParam) {
        self.token(&param.name);
        self.put(": ");
        match &param.type_ {
            ParamType::Any(any) => self.any_type(any),
            ParamType::Types(types) => self.each(types, " | ", Shown::type_expr),
        }
    }

    /// デコレータの引数の並び: 包んだ関数の引数、引数、残りの引数を、`, ` で区切って、丸括弧の中に書く。
    fn decorator_params(
        &mut self,
        wrapped: Option<&Token>,
        params: &[DecoratorParam],
        rest: Option<&DecoratorParam>,
    ) {
        self.put("(");
        let mut first = true;
        let mut separate = |shown: &mut Shown| {
            if !first {
                shown.put(", ");
            }
            first = false;
        };
        if let Some(wrapped) = wrapped {
            separate(self);
            self.token(wrapped);
            self.put(": fn");
        }
        for param in params {
            separate(self);
            self.decorator_param(param);
        }
        if let Some(rest) = rest {
            separate(self);
            self.put("...");
            self.decorator_param(rest);
        }
        self.put(")");
    }

    pub fn decorator_decl(&mut self, decl: &DecoratorDecl) {
        match decl {
            DecoratorDecl::Fn(decl) => {
                self.put("DecoratorFn: ");
                self.marks(&decl.marks);
                self.modifiers(&decl.modifiers);
                self.token(&decl.name);
                self.decorator_params(decl.wrapped.as_ref(), &decl.params, decl.rest.as_ref());
                if !decl.clauses.is_empty() {
                    self.put(":");
                    self.returns_and_clauses(None, &decl.clauses);
                }
            }
            DecoratorDecl::For(decl) => {
                self.put("DecoratorFor: ");
                self.marks(&decl.marks);
                self.modifiers(&decl.modifiers);
                self.token(&decl.name);
                self.decorator_params(None, &decl.params, decl.rest.as_ref());
                self.put(" for ");
                self.each(&decl.targets, ", ", Shown::kind_ref);
            }
            DecoratorDecl::Alias(decl) => {
                self.put("DecoratorAlias: ");
                self.modifiers(&decl.modifiers);
                self.token(&decl.name);
                self.put(" = ");
                self.decorator(&decl.target);
            }
        }
    }

    pub fn tree(&mut self, tree: &Tree) {
        match tree {
            Tree::Model(decl) => {
                self.put("Model: ");
                self.modifiers(&decl.modifiers);
                self.token(&decl.name);
                if let Some(base) = &decl.base {
                    self.put(" extends ");
                    self.token(base);
                }
                self.put(" ");
                self.block(&decl.members, Shown::member);
            }
            Tree::Scalar(decl) => {
                self.put("Scalar: ");
                self.modifiers(&decl.modifiers);
                self.token(&decl.name);
                self.put(" extends ");
                self.type_expr(&decl.base);
            }
            Tree::Union(decl) => {
                self.put("Union: ");
                self.modifiers(&decl.modifiers);
                self.token(&decl.name);
                self.put(" ");
                self.block(&decl.members, Shown::union_member);
            }
            Tree::State(decl) => {
                self.put("State: ");
                self.modifiers(&decl.modifiers);
                self.token(&decl.name);
                self.put(": ");
                self.type_expr(&decl.type_);
            }
            Tree::Ambient(decl) => {
                self.put("Ambient: ");
                self.modifiers(&decl.modifiers);
                self.token(&decl.name);
                self.put(": ");
                self.type_expr(&decl.type_);
            }
            Tree::Op(decl) => {
                self.put("Op: ");
                self.modifiers(&decl.modifiers);
                self.token(&decl.name);
                self.params(&decl.params);
                if let Some(type_) = &decl.type_ {
                    self.put(" ");
                    self.fn_type(type_);
                }
            }
            Tree::Read(decl) => {
                self.put("Read: ");
                self.modifiers(&decl.modifiers);
                self.token(&decl.name);
                self.params(&decl.params);
                self.put(" :");
                if let Some(returns) = &decl.type_.returns {
                    self.put(" ");
                    self.type_or_keyword(returns);
                }
                self.put(" reads ");
                self.token(&decl.type_.target);
            }
            Tree::Effect(decl) => {
                self.put("Effect: ");
                self.modifiers(&decl.modifiers);
                self.token(&decl.name);
                self.params(&decl.params);
                self.put(" ");
                self.effect_type(&decl.type_);
            }
            Tree::Exception(decl) => {
                self.put("Exception: ");
                self.modifiers(&decl.modifiers);
                self.token(&decl.name);
                self.params(&decl.params);
                if let Some(shape) = &decl.shape {
                    self.put(": ");
                    self.type_expr(shape);
                }
            }
            Tree::Classify(decl) => {
                self.put("Classify: ");
                self.modifiers(&decl.modifiers);
                self.token(&decl.name);
                self.put(" of ");
                self.classify_subject(&decl.subject);
                self.put(" ");
                self.block(&decl.cases, Shown::classify_case);
            }
            Tree::Decorator(decl) => self.decorator_decl(decl),
            Tree::Bind(decl) => {
                self.put("Bind: ");
                self.token(&decl.name);
                self.put(" to ");
                self.token(&decl.target);
                self.put(".");
                self.token(&decl.wildcard);
            }
        }
    }
}

/// `show` で書いた一行。
pub fn shown(show: impl FnOnce(&mut Shown)) -> Shown {
    let mut shown = Shown::default();
    show(&mut shown);
    shown
}
