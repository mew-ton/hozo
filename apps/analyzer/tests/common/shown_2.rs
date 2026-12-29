#![allow(dead_code)]

use super::*;

impl Shown {
    /// `implicit` を、あれば、後ろに空白を置いて書く。
    pub(super) fn implicit(&mut self, implicit: Option<&Token>) {
        if let Some(implicit) = implicit {
            self.token(implicit);
            self.put(" ");
        }
    }

    pub(super) fn param(&mut self, param: &Param) {
        for decorator in &param.decorators {
            self.decorator(decorator);
            self.put(" ");
        }
        self.span("Param", &param.range);
        self.token(&param.name);
        self.put(": ");
        self.type_expr(&param.type_);
    }

    pub(super) fn params(&mut self, params: &[Param]) {
        self.put("(");
        self.each(params, ", ", Shown::param);
        self.put(")");
    }

    pub(super) fn clause(&mut self, clause: &Clause) {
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
    pub(super) fn returns_and_clauses(
        &mut self,
        returns: Option<&TypeOrKeyword>,
        clauses: &[Clause],
    ) {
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

    pub(super) fn case_typing(&mut self, typing: &CaseTyping) {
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

    pub(super) fn classify_case(&mut self, case: &ClassifyCase) {
        self.span("ClassifyCase", &case.range);
        self.modifiers(&case.modifiers);
        self.token(&case.name);
        if !case.typings.is_empty() {
            self.put(": ");
            self.case_typings(&case.typings);
        }
        self.put(";");
    }

    pub(super) fn kind_ref(&mut self, kind: &KindRef) {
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

    pub(super) fn any_type(&mut self, any: &AnyType) {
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

    pub(super) fn decorator_param(&mut self, param: &DecoratorParam) {
        self.token(&param.name);
        self.put(": ");
        match &param.type_ {
            ParamType::Any(any) => self.any_type(any),
            ParamType::Types(types) => self.each(types, " | ", Shown::type_expr),
        }
    }

    /// デコレータの引数の並び: 包んだ関数の引数、引数、残りの引数を、`, ` で区切って、丸括弧の中に書く。
    pub(super) fn decorator_params(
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
}
