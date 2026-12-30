#![allow(dead_code)]

use super::*;

impl Shown {
    pub(super) fn stmt(&mut self, stmt: &Stmt) {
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
    pub(super) fn decl_body(&mut self, body: Option<&Block>) {
        if let Some(body) = body {
            self.put(" ");
            self.body(body);
        }
    }

    pub(super) fn assert_ordered(&self, tokens: &[Token], source: &str) {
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

    pub(super) fn type_or_keyword(&mut self, value: &TypeOrKeyword) {
        match value {
            TypeOrKeyword::Keyword(word) => {
                self.put("kw(");
                self.token(word);
                self.put(")");
            }
            TypeOrKeyword::Typed(expr) => self.type_expr(expr),
        }
    }

    pub(super) fn arg_value(&mut self, value: &ArgValue) {
        match value {
            ArgValue::Terms(terms) => self.tokens(terms, " | "),
            ArgValue::List(list) => {
                self.put("[");
                self.each(&list.items, ", ", Shown::arg_value);
                self.put("]");
            }
            ArgValue::Record(record) => {
                self.put("{");
                self.each(&record.fields, ", ", |shown, field| {
                    shown.token(&field.name);
                    shown.put(": ");
                    shown.arg_value(&field.value);
                });
                self.put("}");
            }
        }
    }

    pub(super) fn arg(&mut self, arg: &Arg) {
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
    pub(super) fn marks(&mut self, marks: &[Token]) {
        let names: Vec<&str> = marks.iter().map(|mark| mark.text.as_str()).collect();
        self.put(&format!("marks=[{}] ", names.join(", ")));
        self.marks.extend(marks.iter().cloned());
    }

    pub(super) fn modifiers(&mut self, modifiers: &Modifiers) {
        self.modifiers_with(modifiers, None);
    }

    /// 修飾。`location` は、op の核の印 `@extern` の引数で、デコレータの適用と `export` の間に書く。
    pub(super) fn modifiers_with(&mut self, modifiers: &Modifiers, location: Option<&Token>) {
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

    pub(super) fn member(&mut self, member: &Member) {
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
    pub(super) fn block<T>(&mut self, items: &[T], show: impl Fn(&mut Shown, &T)) {
        self.put("{ ");
        for item in items {
            show(self, item);
            self.put(" ");
        }
        self.put("}");
    }

    pub(super) fn union_member(&mut self, member: &UnionMember) {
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
}
