//! 解決の前の木（`spec/analyzer.hozo` の `ambient` の型 `Tree` を実装する、クレートの型 `hozo_analyzer::ambient::hozo::analyzer::Tree`
//! と、その中の型）を、テストで比べるための、一行の書き方。
//!
//! 木を、ソースに近い一行の文字列にする（[`Shown`]）。期待は、その文字列を、入力のソースと `plugins/language/spec/grammar.hozo` から、手で書く。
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
//! | `ScalarDecl.ambient` | 修飾の後ろ、名前の前に、`ambient`（`Scalar: export ambient Element extends Node`） |
//! | `Arg` | `名前: 値` か、値。`ArgValue.Terms` は ` \| ` で、`ArgValue.List` は `[値, 値]` |
//! | `Tree` | アームの名前と `: ` の後ろに、宣言（`Model: A extends B { x: int; }`）。本体を持つ宣言は、その後ろに、配線の本体 |
//! | `Override.type`、`OpDecl.type`、`UnionMember.type` などの、ない所 | 書かない |
//! | `ClassifySubject.AnyException` | `any-exception(any)` |
//! | `ExceptionTyping` | `any exception as A \| B` か `any exception as kw(else)` |
//! | 核の印（`marks`） | 宣言の頭に `marks=[印の名前, 印の名前]`。ないときは `marks=[]` |
//! | `KindRef.Case` | `case` か `case of 対象` |
//! | `AnyType` | `any 種類 on-state 状態.操作 ?`。`on-state` は `AnyType.on`。種類の中の型の絞り込み（`TypeExpr.cases`）は ` on A\|B` |
//! | `ThrowsClause.outer` | `outer+throws 例外`。戻り値の型の名前 `outer` は、`outer throws 例外` |
//! | 残りの引数 | `...名前: 型` |
//! | `implicit`（`OpDecl`、`ReadDecl`、`EffectDecl`、`FnDecorator` の `implicit`） | 修飾の後ろ、名前の前に、`implicit`（`Op: implicit note(text: string)`） |
//! | `OpDecl.location` | 修飾のデコレータの適用と `export` の間に、`@extern(リテラル)` |
//! | `Param.decorators` | 引数の名前の前に、`@名前(引数)` を、空白で区切って |
//! | `Clause.Calls`、`Clause.ImplicitCalls` | `calls 名前, 名前`、`implicit calls 名前, 名前` |
//! | `KindRef.Function` | `read fn`、`effect fn` |
//! | `ForDecorator.clauses` | 付ける先の後ろに、`:` と節 |
//! | `ReadType.target`、`EffectType.target` の、ない所 | `reads`、`effects` から、書かない |
//!
//! 配線の本体（`Block` と、その中の型）は、宣言の後ろに、ソースに近い形で書く（`Op: f() { val x = g(a); return x; }`）。
//!
//! | 木 | 書き方 |
//! |---|---|
//! | `Block` | `{ 文; 文; throw E; unread[字句, 字句] }`。文と `Block.closing` の後ろに `;`。`unread` は、空なら、書かない。空のブロックは `{ }` |
//! | `StmtForm.Val` | `val a: T, b` か `val x: T = 式` |
//! | `StmtForm.Assign`、`Collect`、`Return` | `x = 式`、`x collect 式`、`return 式` |
//! | `Call` | `名前(引数, 引数)` |
//! | `Match` | `match (対象 by 分類) { A, B => 本体; else => 本体; unread[字句] }`。対象がなければ `match (by 分類)` |
//! | `Disjoint` | `disjoint { アーム; アーム; unread[字句] }`。`Arm.Block` は、ブロックの書き方。`Arm.Single` は、文の書き方 |
//! | `For` | `for (変数 of 並び) ブロック`。`For.disjoint` があれば、前に `disjoint ` |
//! | `Try` | `try ブロック catch (名前) ブロック`（`Handler.Block`）か `try ブロック catch (名前 by 分類) { アーム; }`（`Handler.Arms`） |
//! | `Throw` | `throw 名前(引数)`。引数がなければ `throw 名前` |
//! | `Atom` | 項を ` ?? ` で区切る |
//! | `Primary.Path` | その字句 |
//! | `Primary.Literal` | `lit(字句)` |
//! | `Primary.None` | `kw(none)` |
//! | `Primary.Record` | `rec{名前: 値, 名前}` |
//! | `Primary.List` | `[値, 値]` |
//!
//! 宣言の木の `range`（`spec/analyzer.hozo` の `Requirement.ANALYZER_REQ8` の「範囲」）も、文字列に書かない。[`Shown::spans`] が、
//! 木を書いた順に、`種類: ソースの、その範囲の文字` の並びで返す。種類は、`Tree` のアームの名前（デコレータの宣言は
//! `DecoratorFn`、`DecoratorFor`、`DecoratorAlias`）、`Field`、`Override`、`Index`、`UnionMember`、`ClassifyCase`、`Decorator`、
//! `ValueTyping`、`ExceptionTyping`、`Param`、`Type`（`TypeExpr`）。
//!
//! 配線の本体の `range` は、文字列に書かない。[`Shown::ranges`] が、木を書いた順に、`種類: ソースの、その範囲の文字` の並びで返す。種類は、
//! `Block`、`Stmt`、`Call`、`Throw`、`Match`、`MatchArm`、`ElseArm`、`Record`、`List`、`Catching`（`Try.catching`）。

// テストのクレートごとに、使う書き方が違う。
#![allow(dead_code)]

use hozo_analyzer::ambient::hozo::analyzer::{
    AnyType, Arg, ArgValue, Arm, ArmBody, ArmType, Atom, Block, Call, CaseTyping, ClassifyCase,
    ClassifySubject, Clause, Decorator, DecoratorDecl, DecoratorParam, EffectTarget, EffectType,
    Expr, FnType, Handler, KindRef, Match, MatchArms, Member, Modifiers, Param, ParamType, Primary,
    ShapedType, Stmt, StmtForm, Throw, Tree, TypeExpr, TypeOrKeyword, TypePrefix, UnionMember,
};
use hozo_analyzer::generated::Token;
use hozo_common::generated::{Position, Range};

/// 木が持つ `range` 一つ: 種類、範囲、その木の中に書いた字句（`Shown.tokens` の、どこからどこまでか）。
struct Ranged {
    kind: &'static str,
    range: Range,
    from: usize,
    to: usize,
}

/// 木を、一行にしたもの: 文字列と、そこに書いた字句（書いた順）。
#[derive(Default)]
pub struct Shown {
    pub text: String,
    tokens: Vec<Token>,
    /// 核の印の字句（書いた順）。ほかの修飾との前後は、設計が決めていないので、`tokens` とは別に持つ。
    marks: Vec<Token>,
    /// 木に入らなかった要素の印（`unread`）の字句。書く所が、ブロックの終わりなので、`tokens` とは別に持つ。
    unread: Vec<Token>,
    /// 木が持つ `range`（木を書いた順）。
    ranges: Vec<Ranged>,
    /// 宣言の木が持つ `range`（木を書いた順）: 種類と、範囲。
    spans: Vec<(&'static str, Range)>,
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
    ///
    /// `unread` の字句は、位置だけを確かめる。`range` は、その木の中に書いた字句を、どれも含むことを確かめる
    /// （どこからどこまでかは、[`Shown::ranges`] で比べる）。
    pub fn assert_in(&self, source: &str) {
        self.assert_ordered(&self.tokens, source);
        self.assert_ordered(&self.marks, source);
        for token in &self.unread {
            self.assert_ordered(std::slice::from_ref(token), source);
        }
        for ranged in &self.ranges {
            let start = offset_of(source, &ranged.range.start);
            let end = offset_of(source, &ranged.range.end);
            assert!(
                start <= end,
                "the range of {} ends before it starts\ntree: {}",
                ranged.kind,
                self.text
            );
            for token in &self.tokens[ranged.from..ranged.to] {
                let at = offset_of(source, &token.range.start);
                assert!(
                    start <= at && offset_of(source, &token.range.end) <= end,
                    "{token:?} is outside the range of its {} ({:?})\ntree: {}",
                    ranged.kind,
                    source.get(start..end),
                    self.text
                );
            }
        }
    }

    /// 木が持つ `range` を、木を書いた順に、`種類: ソースの、その範囲の文字` で返す。
    pub fn ranges(&self, source: &str) -> Vec<String> {
        self.ranges
            .iter()
            .map(|ranged| {
                let start = offset_of(source, &ranged.range.start);
                let end = offset_of(source, &ranged.range.end);
                let text = source.get(start..end).unwrap_or("<outside the source>");
                format!("{}: {text}", ranged.kind)
            })
            .collect()
    }

    /// 宣言の木が持つ `range` を、木を書いた順に、`種類: ソースの、その範囲の文字` で返す。
    pub fn spans(&self, source: &str) -> Vec<String> {
        self.spans
            .iter()
            .map(|(kind, range)| {
                let inside = |at: &Position| at.line >= 1 && at.col >= 1;
                let text = if inside(&range.start) && inside(&range.end) {
                    let start = offset_of(source, &range.start);
                    let end = offset_of(source, &range.end);
                    source.get(start..end).filter(|_| start < end)
                } else {
                    None
                };
                format!("{kind}: {}", text.unwrap_or("<outside the source>"))
            })
            .collect()
    }

    /// 宣言の木が持つ `range` を、覚える。
    fn span(&mut self, kind: &'static str, range: &Range) {
        self.spans.push((kind, range.clone()));
    }

    /// `range` を持つ木を書く: `show` が書いた字句を、その `range` の中の字句として覚える。
    fn ranged(&mut self, kind: &'static str, range: &Range, show: impl FnOnce(&mut Shown)) {
        let at = self.ranges.len();
        self.ranges.push(Ranged {
            kind,
            range: range.clone(),
            from: self.tokens.len(),
            to: self.tokens.len(),
        });
        show(self);
        self.ranges[at].to = self.tokens.len();
    }

    /// 木に入らなかった要素の印を、` unread[字句, 字句]` と書く。空なら、書かない。
    fn unread(&mut self, unread: &[Token]) {
        if unread.is_empty() {
            return;
        }
        let texts: Vec<&str> = unread.iter().map(|token| token.text.as_str()).collect();
        self.put(&format!(" unread[{}]", texts.join(", ")));
        self.unread.extend(unread.iter().cloned());
    }

    fn primary(&mut self, primary: &Primary) {
        match primary {
            Primary::Path(path) => self.token(path),
            Primary::Literal(value) => {
                self.put("lit(");
                self.token(value);
                self.put(")");
            }
            Primary::None(word) => {
                self.put("kw(");
                self.token(word);
                self.put(")");
            }
            Primary::Record(record) => self.ranged("Record", &record.range, |s| {
                s.put("rec{");
                s.each(&record.fields, ", ", |s, field| {
                    s.token(&field.name);
                    if let Some(value) = &field.value {
                        s.put(": ");
                        s.atom(value);
                    }
                });
                s.put("}");
            }),
            Primary::List(list) => self.ranged("List", &list.range, |s| {
                s.put("[");
                s.each(&list.items, ", ", Shown::atom);
                s.put("]");
            }),
        }
    }

    fn atom(&mut self, atom: &Atom) {
        self.each(&atom.terms, " ?? ", Shown::primary);
    }

    fn call(&mut self, call: &Call) {
        self.ranged("Call", &call.range, |s| {
            s.token(&call.name);
            s.put("(");
            s.each(&call.args, ", ", Shown::atom);
            s.put(")");
        });
    }

    fn throw(&mut self, throw: &Throw) {
        self.ranged("Throw", &throw.range, |s| {
            s.put("throw ");
            s.token(&throw.exception);
            if !throw.args.is_empty() {
                s.put("(");
                s.each(&throw.args, ", ", Shown::atom);
                s.put(")");
            }
        });
    }

    fn arm_body(&mut self, body: &ArmBody) {
        match body {
            ArmBody::Call(call) => self.call(call),
            ArmBody::Atom(atom) => self.atom(atom),
            ArmBody::Throw(throw) => self.throw(throw),
            ArmBody::Block(block) => self.body(block),
        }
    }

    fn match_arms(&mut self, arms: &MatchArms) {
        self.put("{");
        for arm in &arms.arms {
            self.put(" ");
            self.ranged("MatchArm", &arm.range, |s| {
                s.tokens(&arm.cases, ", ");
                s.put(" => ");
                s.arm_body(&arm.body);
            });
            self.put(";");
        }
        if let Some(rest) = &arms.rest {
            self.put(" ");
            self.ranged("ElseArm", &rest.range, |s| {
                s.put("else => ");
                s.arm_body(&rest.body);
            });
            self.put(";");
        }
        self.unread(&arms.unread);
        self.put(" }");
    }

    fn matching(&mut self, matching: &Match) {
        self.ranged("Match", &matching.range, |s| {
            s.put("match (");
            if let Some(subject) = &matching.subject {
                s.atom(subject);
                s.put(" ");
            }
            s.put("by ");
            s.token(&matching.classifier);
            s.put(") ");
            s.match_arms(&matching.body);
        });
    }

    fn expr(&mut self, expr: &Expr) {
        match expr {
            Expr::Call(call) => self.call(call),
            Expr::Match(matching) => self.matching(matching),
            Expr::Atom(atom) => self.atom(atom),
        }
    }

    fn stmt(&mut self, stmt: &Stmt) {
        self.ranged("Stmt", &stmt.range, |s| match &stmt.form {
            StmtForm::Val(decl) => {
                s.put("val ");
                s.each(&decl.names, ", ", |s, name| {
                    s.token(&name.name);
                    if let Some(type_) = &name.type_ {
                        s.put(": ");
                        s.type_expr(type_);
                    }
                });
                if let Some(value) = &decl.value {
                    s.put(" = ");
                    s.expr(value);
                }
            }
            StmtForm::Assign(assign) => {
                s.token(&assign.name);
                s.put(" = ");
                s.expr(&assign.value);
            }
            StmtForm::Collect(collect) => {
                s.token(&collect.name);
                s.put(" collect ");
                s.expr(&collect.value);
            }
            StmtForm::Return(value) => {
                s.put("return ");
                s.expr(value);
            }
            StmtForm::Call(call) => s.call(call),
            StmtForm::Match(matching) => s.matching(matching),
            StmtForm::Disjoint(disjoint) => {
                s.put("disjoint {");
                for arm in &disjoint.arms {
                    s.put(" ");
                    match arm {
                        Arm::Block(block) => s.body(block),
                        Arm::Single(stmt) => s.stmt(stmt),
                    }
                    s.put(";");
                }
                s.unread(&disjoint.unread);
                s.put(" }");
            }
            StmtForm::For(looping) => {
                if let Some(disjoint) = &looping.disjoint {
                    s.token(disjoint);
                    s.put(" ");
                }
                s.put("for (");
                s.token(&looping.variable);
                s.put(" of ");
                s.atom(&looping.source);
                s.put(") ");
                s.body(&looping.body);
            }
            StmtForm::Try(trying) => {
                s.put("try ");
                s.body(&trying.body);
                s.put(" ");
                s.ranged("Catching", &trying.catching, |s| {
                    s.put("catch (");
                    s.token(&trying.caught);
                    match &trying.handler {
                        Handler::Block(block) => {
                            s.put(") ");
                            s.body(block);
                        }
                        Handler::Arms(arms) => {
                            s.put(" by ");
                            s.token(&arms.classifier);
                            s.put(") ");
                            s.match_arms(&arms.body);
                        }
                    }
                });
            }
        });
    }

    /// 配線のブロック（`Block`）。
    pub fn body(&mut self, block: &Block) {
        self.ranged("Block", &block.range, |s| {
            s.put("{");
            for stmt in &block.statements {
                s.put(" ");
                s.stmt(stmt);
                s.put(";");
            }
            if let Some(closing) = &block.closing {
                s.put(" ");
                s.throw(closing);
                s.put(";");
            }
            s.unread(&block.unread);
            s.put(" }");
        });
    }

    /// 宣言の本体。なければ、書かない。
    fn decl_body(&mut self, body: Option<&Block>) {
        if let Some(body) = body {
            self.put(" ");
            self.body(body);
        }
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
        self.span("Type", &expr.range);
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
            ArgValue::List(list) => {
                self.put("[");
                self.each(&list.items, ", ", Shown::arg_value);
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
        self.span("Decorator", &decorator.range);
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
        self.modifiers_with(modifiers, None);
    }

    /// 修飾。`location` は、op の核の印 `@extern` の引数で、デコレータの適用と `export` の間に書く。
    fn modifiers_with(&mut self, modifiers: &Modifiers, location: Option<&Token>) {
        if let Some(doc) = &modifiers.doc {
            self.token(doc);
            self.put(" ");
        }
        for decorator in &modifiers.decorators {
            self.decorator(decorator);
            self.put(" ");
        }
        if let Some(location) = location {
            self.put("@extern(");
            self.token(location);
            self.put(") ");
        }
        if let Some(exported) = &modifiers.exported {
            self.token(exported);
            self.put(" ");
        }
    }

    fn member(&mut self, member: &Member) {
        match member {
            Member::Field(field) => {
                self.span("Field", &field.range);
                self.modifiers(&field.modifiers);
                self.token(&field.name);
                self.put(": ");
                self.type_expr(&field.type_);
            }
            Member::Override(overridden) => {
                self.span("Override", &overridden.range);
                self.modifiers(&overridden.modifiers);
                self.token(&overridden.keyword);
                self.put(" ");
                self.token(&overridden.name);
                if let Some(type_) = &overridden.type_ {
                    self.put(": ");
                    self.type_or_keyword(type_);
                }
            }
            Member::Index(index) => {
                self.span("Index", &index.range);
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
        self.span("UnionMember", &member.range);
        self.modifiers(&member.modifiers);
        self.token(&member.name);
        match &member.type_ {
            Some(ArmType::Typed(expr)) => {
                self.put(": ");
                self.type_expr(expr);
            }
            Some(ArmType::Inline(inline)) => {
                self.put(": ");
                self.block(&inline.members, Shown::member);
            }
            None => {}
        }
        self.put(";");
    }

    /// `implicit` を、あれば、後ろに空白を置いて書く。
    fn implicit(&mut self, implicit: Option<&Token>) {
        if let Some(implicit) = implicit {
            self.token(implicit);
            self.put(" ");
        }
    }

    fn param(&mut self, param: &Param) {
        for decorator in &param.decorators {
            self.decorator(decorator);
            self.put(" ");
        }
        self.span("Param", &param.range);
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
            Clause::Calls(elements) => {
                self.put("calls ");
                self.tokens(elements, ", ");
            }
            Clause::ImplicitCalls(_, elements) => {
                self.put("implicit calls ");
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
        let Some(target) = &type_.target else {
            return;
        };
        self.put(" effects ");
        match target {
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
                self.span("ValueTyping", &value.range);
                self.type_expr(&value.subject);
                self.put(" as ");
                self.type_or_keyword(&value.type_);
            }
            CaseTyping::Exception(exception) => {
                self.span("ExceptionTyping", &exception.range);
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
        self.span("ClassifyCase", &case.range);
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
            KindRef::Function(word, fn_word) => {
                self.token(word);
                self.put(" ");
                self.token(fn_word);
            }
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
                self.span("DecoratorFn", &decl.range);
                self.put("DecoratorFn: ");
                self.marks(&decl.marks);
                self.modifiers(&decl.modifiers);
                self.implicit(decl.implicit.as_ref());
                self.token(&decl.name);
                self.decorator_params(decl.wrapped.as_ref(), &decl.params, decl.rest.as_ref());
                if !decl.clauses.is_empty() {
                    self.put(":");
                    self.returns_and_clauses(None, &decl.clauses);
                }
                self.decl_body(decl.body.as_ref());
            }
            DecoratorDecl::For(decl) => {
                self.span("DecoratorFor", &decl.range);
                self.put("DecoratorFor: ");
                self.marks(&decl.marks);
                self.modifiers(&decl.modifiers);
                self.token(&decl.name);
                self.decorator_params(None, &decl.params, decl.rest.as_ref());
                self.put(" for ");
                self.each(&decl.targets, ", ", Shown::kind_ref);
                if !decl.clauses.is_empty() {
                    self.put(":");
                    self.returns_and_clauses(None, &decl.clauses);
                }
            }
            DecoratorDecl::Alias(decl) => {
                self.span("DecoratorAlias", &decl.range);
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
                self.span("Model", &decl.range);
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
                self.span("Scalar", &decl.range);
                self.put("Scalar: ");
                self.modifiers(&decl.modifiers);
                if let Some(ambient) = &decl.ambient {
                    self.token(ambient);
                    self.put(" ");
                }
                self.token(&decl.name);
                if let Some(base) = &decl.base {
                    self.put(" extends ");
                    self.type_expr(base);
                }
            }
            Tree::Union(decl) => {
                self.span("Union", &decl.range);
                self.put("Union: ");
                self.modifiers(&decl.modifiers);
                self.token(&decl.name);
                self.put(" ");
                self.block(&decl.members, Shown::union_member);
            }
            Tree::State(decl) => {
                self.span("State", &decl.range);
                self.put("State: ");
                self.modifiers(&decl.modifiers);
                self.token(&decl.name);
                self.put(": ");
                self.type_expr(&decl.type_);
            }
            Tree::Ambient(decl) => {
                self.span("Ambient", &decl.range);
                self.put("Ambient: ");
                self.modifiers(&decl.modifiers);
                self.token(&decl.name);
                self.put(": ");
                self.type_expr(&decl.type_);
            }
            Tree::Op(decl) => {
                self.span("Op", &decl.range);
                self.put("Op: ");
                self.modifiers_with(&decl.modifiers, decl.location.as_ref());
                self.implicit(decl.implicit.as_ref());
                self.token(&decl.name);
                self.params(&decl.params);
                if let Some(type_) = &decl.type_ {
                    self.put(" ");
                    self.fn_type(type_);
                }
                self.decl_body(decl.body.as_ref());
            }
            Tree::Read(decl) => {
                self.span("Read", &decl.range);
                self.put("Read: ");
                self.modifiers(&decl.modifiers);
                self.implicit(decl.implicit.as_ref());
                self.token(&decl.name);
                self.params(&decl.params);
                self.put(" :");
                if let Some(returns) = &decl.type_.returns {
                    self.put(" ");
                    self.type_or_keyword(returns);
                }
                if let Some(target) = &decl.type_.target {
                    self.put(" reads ");
                    self.token(target);
                }
            }
            Tree::Effect(decl) => {
                self.span("Effect", &decl.range);
                self.put("Effect: ");
                self.modifiers(&decl.modifiers);
                self.implicit(decl.implicit.as_ref());
                self.token(&decl.name);
                self.params(&decl.params);
                self.put(" ");
                self.effect_type(&decl.type_);
            }
            Tree::Exception(decl) => {
                self.span("Exception", &decl.range);
                self.put("Exception: ");
                self.modifiers(&decl.modifiers);
                self.token(&decl.name);
                self.params(&decl.params);
                if let Some(shape) = &decl.shape {
                    self.put(": ");
                    self.type_expr(shape);
                }
                self.decl_body(decl.body.as_ref());
            }
            Tree::Classify(decl) => {
                self.span("Classify", &decl.range);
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
                self.span("Bind", &decl.range);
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

/// 行も列も 0 の範囲: `range` を比べない木の、`range` に入れる。
pub fn no_range() -> Range {
    Range {
        start: Position { line: 0, col: 0 },
        end: Position { line: 0, col: 0 },
    }
}

/// 型の式 `expr` の、`range`（中の型の式のものも）を、[`no_range`] に替えたもの。
pub fn unranged(expr: &TypeExpr) -> TypeExpr {
    let prefix = match &expr.prefix {
        TypePrefix::Shaped(shaped) => TypePrefix::Shaped(Box::new(ShapedType {
            shape: shaped.shape.clone(),
            inner: unranged(&shaped.inner),
        })),
        prefix => prefix.clone(),
    };
    TypeExpr {
        prefix,
        suffixes: expr.suffixes.clone(),
        cases: expr.cases.clone(),
        range: no_range(),
    }
}
