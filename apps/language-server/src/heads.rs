//! 宣言の見出し: IR から、Hozo の構文で書いた宣言の頭の一行を組み立てる。

use hozo_ir::generated::{
    ArgValue, CaseKind, CaseSet, Classify, ClassifyCase, ClassifySubject, Decl, Decorator, Effect,
    EffectRef, EffectTarget, Literal, NarrowBy, OpParam, Param, ParamType, Program, ReadRef,
    ThrowsClause, Type,
};
use hozo_runtime::Json;

/// 見ている名前空間 `viewer` から見た名前で、`program` の宣言を書く。
pub(crate) struct Heads<'a> {
    pub program: &'a Program,
    pub viewer: &'a str,
}

impl Heads<'_> {
    /// 宣言の名前 `full`（名前空間からの名前）を、見ている名前空間から見た名前にする: 宣言の名前空間が見ている名前空間なら、
    /// 名前空間を除く。宣言が `program` になければ、最後の `.` の前を名前空間とみなす。
    pub fn name(&self, full: &str) -> String {
        let declared = self.program.namespaces.iter().find(|space| {
            let named = |decl: &Decl| decl_name(decl) == full;
            space.decls.iter().any(named)
        });
        let namespace = match declared {
            Some(space) => space.name.as_str(),
            None => full.rsplit_once('.').map_or("", |(namespace, _)| namespace),
        };
        match full
            .strip_prefix(namespace)
            .and_then(|rest| rest.strip_prefix('.'))
        {
            Some(short) if namespace == self.viewer => short.to_string(),
            _ => full.to_string(),
        }
    }

    fn names(&self, all: &[String]) -> String {
        let named: Vec<String> = all.iter().map(|each| self.name(each)).collect();
        named.join(", ")
    }

    /// 宣言の見出し。`export` を書いた宣言は、宣言の語の前に `export`。
    pub fn head(&self, decl: &Decl) -> String {
        let name = self.name(decl_name(decl));
        let exported = |exported: bool, head: String| match exported {
            true => format!("export {head}"),
            false => head,
        };
        match decl {
            Decl::Model(model) => {
                let mut head = format!("model {name}");
                if let Some(extends) = &model.extends {
                    head.push_str(&format!(" extends {}", self.name(&extends.base)));
                }
                if let Some(index) = &model.index {
                    let (key, value) = (self.typ(&index.key), self.typ(&index.value));
                    head.push_str(&format!(" {{ [{}: {key}]: {value} }}", index.name));
                }
                exported(model.exported, head)
            }
            Decl::Scalar(scalar) => {
                let mut head = format!("scalar {name}");
                if scalar.ambient == Some(true) {
                    head.insert_str(0, "ambient ");
                }
                if let Some(base) = &scalar.base {
                    head.push_str(&format!(" extends {}", self.typ(base)));
                }
                exported(scalar.exported, head)
            }
            Decl::Union(union) => exported(union.exported, format!("union {name}")),
            Decl::State(state) => format!(
                "state {name}: {}<{}>",
                spelled(&state.shape),
                self.typ(&state.element)
            ),
            Decl::Exception(exception) => {
                let params = match exception.params.is_empty() {
                    true => String::new(),
                    false => self.params(&exception.params),
                };
                exported(exception.exported, format!("exception {name}{params}"))
            }
            Decl::Effect(effect) => format!(
                "effect fn {name}{}{}",
                self.params(&effect.params),
                self.effect_target(effect)
            ),
            Decl::Read(read) => {
                let mut head = format!(
                    "read fn {name}{}: {}",
                    self.params(&read.params),
                    self.typ(&read.returns)
                );
                if let Some(state) = &read.state {
                    head.push_str(&format!(" reads {}", self.name(state)));
                }
                head
            }
            Decl::Classify(classify) => exported(
                classify.exported,
                format!("classify {name} of {}", self.subject(&classify.subject)),
            ),
            Decl::Decorator(decorator) => self.decorator(&name, decorator),
            Decl::Op(op) => {
                let mut head = format!("fn {name}{}", self.params(&op.params));
                if let Some(returns) = &op.returns {
                    head.push_str(&format!(": {}", self.typ(returns)));
                }
                exported(op.exported, head)
            }
            Decl::Ambient(ambient) => format!("ambient {name}: {}", self.typ(&ambient.type_)),
        }
    }

    /// 型。`T?` と `T[]` で書く。ケースで絞った型を包むときだけ、`nullable<…>` と `list<…>`（`on` の後ろに `?` と `[]`
    /// を続けられない）。リテラルの型は、仕様の綴り。
    pub fn typ(&self, typ: &Type) -> String {
        match typ {
            Type::Core(core) => spelled(&core.name),
            Type::Ref(reference) => self.name(&reference.target),
            Type::Optional(optional) => match &optional.of {
                Type::Case(_) => format!("nullable<{}>", self.typ(&optional.of)),
                of => format!("{}?", self.typ(of)),
            },
            Type::Array(array) => match &array.of {
                Type::Case(_) => format!("list<{}>", self.typ(&array.of)),
                of => format!("{}[]", self.typ(of)),
            },
            Type::Case(narrowed) => {
                let classify = self.name(&narrowed.classify);
                let cases: Vec<String> = narrowed
                    .cases
                    .iter()
                    .map(|case| format!("{classify}.{case}"))
                    .collect();
                format!("{} on {}", self.typ(&narrowed.of), cases.join(" | "))
            }
            Type::Literal(literal) => literal_text(&literal.literal),
            Type::Never(_) => "never".to_string(),
        }
    }

    /// 引数の並び `(名前: 型, …)`。
    pub fn params(&self, params: &[OpParam]) -> String {
        let each: Vec<String> = params.iter().map(|param| self.param_line(param)).collect();
        format!("({})", each.join(", "))
    }

    /// 引数一つ `名前: 型`。
    pub fn param_line(&self, param: &OpParam) -> String {
        format!("{}: {}", param.name, self.typ(&param.type_))
    }

    /// デコレータの引数一つ。残りの引数は `...名前: 型`。
    pub fn decorator_param(&self, param: &Param) -> String {
        let mut typ = match &param.type_ {
            ParamType::Type(types) => {
                let each: Vec<String> = types.types.iter().map(|typ| self.typ(typ)).collect();
                each.join(" | ")
            }
            ParamType::Any(any) => {
                let mut typ = match &any.case {
                    Some(case) => format!("any {}", self.case_kind(case)),
                    None => format!("any {}", spelled(&any.of)),
                };
                if let Some(on) = &any.on {
                    let operation = spelled(&on.operation);
                    typ.push_str(&format!(" on {}.{operation}", self.name(&on.state)));
                }
                typ
            }
        };
        if param.optional {
            typ.push('?');
        }
        let line = format!("{}: {typ}", param.name);
        match param.rest {
            true => format!("...{line}"),
            false => line,
        }
    }

    /// 分類のケース一つの行: `名前`、`名前: 対象 as 型`、`名前: 対象 as else`、例外の分類なら `名前: any exception as E | F`。
    pub fn case_line(&self, classify: &Classify, case: &ClassifyCase) -> String {
        if let ClassifySubject::Exception(_) = classify.subject {
            if case.rest == Some(true) {
                return format!("{}: any exception as else", case.name);
            }
            let exceptions = case.exceptions.iter().flatten();
            let named: Vec<String> = exceptions.map(|each| self.name(each)).collect();
            return format!("{}: any exception as {}", case.name, named.join(" | "));
        }
        if case.as_.is_empty() {
            return case.name.clone();
        }
        let parts: Vec<String> = case
            .as_
            .iter()
            .map(|typing| {
                let subject = match &classify.subject {
                    ClassifySubject::Type(subject) => self.typ(&subject.type_),
                    ClassifySubject::Op(subject) => self.name(&subject.op),
                    ClassifySubject::States(_) => typing
                        .state
                        .as_deref()
                        .map_or("?".to_string(), |s| self.name(s)),
                    ClassifySubject::Exception(_) => "any exception".to_string(),
                };
                match typing.by {
                    NarrowBy::Else | NarrowBy::None => {
                        format!("{subject} as {}", spelled(&typing.by))
                    }
                    _ => format!("{subject} as {}", self.typ(&typing.type_)),
                }
            })
            .collect();
        format!("{}: {}", case.name, parts.join(", "))
    }

    /// 効果の名前: `NamedEffect` なら効果の名前、`DirectEffect` なら `状態.操作`。
    pub fn effect_name(&self, effect: &EffectRef) -> String {
        match effect {
            EffectRef::Named(named) => self.name(&named.effect),
            EffectRef::Direct(direct) => {
                format!(
                    "{}.{}",
                    self.name(&direct.state),
                    spelled(&direct.operation)
                )
            }
        }
    }

    fn subject(&self, subject: &ClassifySubject) -> String {
        match subject {
            ClassifySubject::Exception(_) => "any exception".to_string(),
            ClassifySubject::Type(subject) => self.typ(&subject.type_),
            ClassifySubject::Op(subject) => self.name(&subject.op),
            ClassifySubject::States(subject) => self.names(&subject.states),
        }
    }

    fn effect_target(&self, effect: &Effect) -> String {
        let Some(target) = &effect.target else {
            return String::new();
        };
        let mut head = String::from(": ");
        if !effect.throws.is_empty() {
            head.push_str(&format!("throws {} ", self.names(&effect.throws)));
        }
        match target {
            EffectTarget::Builtin(builtin) => {
                let state = self.name(&builtin.state);
                head.push_str(&format!("effects {state}.{}", spelled(&builtin.operation)));
                if let Some(row) = &effect.row {
                    match (&row.classify, &row.to) {
                        (Some(classify), Some(to)) => {
                            head.push_str(&format!(" as {}.{to}", self.name(classify)))
                        }
                        _ => head.push_str(" as else"),
                    }
                }
            }
            EffectTarget::Transition(transition) => head.push_str(&format!(
                "effects {} as {} -> {}",
                self.name(&transition.of),
                case_set(&transition.from),
                case_set(&transition.to)
            )),
        }
        head
    }

    fn decorator(&self, name: &str, decorator: &Decorator) -> String {
        let export = if decorator.exported { "export " } else { "" };
        if let Some(alias) = &decorator.alias {
            let args: Vec<String> = alias
                .args
                .iter()
                .map(|arg| format!("{}: {}", arg.param, self.arg_value(&arg.value)))
                .collect();
            let target = self.name(&alias.target);
            return format!("{export}decorator {name} = {target}({})", args.join(", "));
        }
        let mut head = String::new();
        let markers = [
            (decorator.repeatable, "@repeatable "),
            (decorator.entry, "@entry "),
            (decorator.hint, "@hint "),
        ];
        for (marked, marker) in markers {
            if marked {
                head.push_str(marker);
            }
        }
        let params: Vec<String> = decorator
            .params
            .iter()
            .map(|param| self.decorator_param(param))
            .collect();
        if decorator.fn_ {
            head.push_str(&format!(
                "{export}decorator fn {name}({})",
                params.join(", ")
            ));
            let clauses = self.clauses(decorator);
            if !clauses.is_empty() {
                head.push_str(&format!(":{clauses}"));
            }
            return head;
        }
        head.push_str(&format!("{export}decorator {name}"));
        if !params.is_empty() {
            head.push_str(&format!("({})", params.join(", ")));
        }
        if !decorator.targets.is_empty() {
            let mut cases = decorator.case_targets.iter();
            let targets: Vec<String> = decorator
                .targets
                .iter()
                .map(|target| match spelled(target).as_str() {
                    "case" => cases
                        .next()
                        .map_or("case".to_string(), |kind| self.case_kind(kind)),
                    word => word.to_string(),
                })
                .collect();
            head.push_str(&format!(" for {}", targets.join(", ")));
        }
        head
    }

    /// 関数に付けるデコレータの節: `throws`、`outer throws`、`catches`、`reads`、`effects` の順。
    fn clauses(&self, decorator: &Decorator) -> String {
        let mut said = String::new();
        let throws = |clause: &ThrowsClause| {
            let mut said = format!("throws {}", self.names(&clause.exceptions));
            for relation in &clause.relations {
                said.push_str(&format!(" {} effects", spelled(&relation.kind)));
            }
            said
        };
        for clause in &decorator.throws {
            said.push_str(&format!(" {}", throws(clause)));
        }
        for clause in &decorator.outer_throws {
            said.push_str(&format!(" outer {}", throws(clause)));
        }
        for clause in &decorator.catches {
            let exceptions = self.names(&clause.exceptions);
            said.push_str(&format!(" catches {exceptions} {}", spelled(&clause.mode)));
            if let Some(halts) = &clause.halts {
                said.push_str(&format!(" {}", self.name(halts)));
            }
        }
        if !decorator.reads.is_empty() {
            let reads: Vec<String> = decorator
                .reads
                .iter()
                .map(|read| match read {
                    ReadRef::Named(named) => self.name(&named.read),
                    ReadRef::Direct(direct) => self.name(&direct.state),
                })
                .collect();
            said.push_str(&format!(" reads {}", reads.join(", ")));
        }
        if !decorator.effects.is_empty() {
            let effects: Vec<String> = decorator
                .effects
                .iter()
                .map(|effect| self.effect_name(effect))
                .collect();
            said.push_str(&format!(" effects {}", effects.join(", ")));
        }
        said
    }

    fn case_kind(&self, kind: &CaseKind) -> String {
        match (&kind.classify, &kind.subject) {
            (Some(classify), _) => format!("case of {}", self.name(classify)),
            (None, Some(subject)) => format!("case of {}", self.typ(subject)),
            (None, None) => "case of any".to_string(),
        }
    }

    fn arg_value(&self, value: &ArgValue) -> String {
        match value {
            ArgValue::Literal(literal) => literal_text(&literal.literal),
            ArgValue::Ref(reference) => self.name(&reference.target),
            ArgValue::Case(case) => format!("{}.{}", self.name(&case.classify), case.case),
            ArgValue::Refs(refs) => {
                let named: Vec<String> = refs.targets.iter().map(|t| self.name(t)).collect();
                named.join(" | ")
            }
            ArgValue::Variant(variant) => format!("{}.{}", self.name(&variant.union), variant.arm),
            ArgValue::List(list) => {
                let items: Vec<String> = list.items.iter().map(|i| self.arg_value(i)).collect();
                format!("[{}]", items.join(", "))
            }
            ArgValue::Record(record) => {
                let fields: Vec<String> = record
                    .fields
                    .iter()
                    .map(|f| format!("{}: {}", f.name, self.arg_value(&f.value)))
                    .collect();
                format!("{{ {} }}", fields.join(", "))
            }
        }
    }
}

/// 宣言の名前（名前空間からの名前）。
pub(crate) fn decl_name(decl: &Decl) -> &str {
    match decl {
        Decl::Model(decl) => &decl.name,
        Decl::Scalar(decl) => &decl.name,
        Decl::Union(decl) => &decl.name,
        Decl::State(decl) => &decl.name,
        Decl::Exception(decl) => &decl.name,
        Decl::Effect(decl) => &decl.name,
        Decl::Read(decl) => &decl.name,
        Decl::Classify(decl) => &decl.name,
        Decl::Decorator(decl) => &decl.name,
        Decl::Op(decl) => &decl.name,
        Decl::Ambient(decl) => &decl.name,
    }
}

/// IR の値の綴り（JSON の文字列のケース。例: `StateShape::List` は `list`）。
fn spelled<T: Json>(value: &T) -> String {
    let text = hozo_runtime::json::to_string(value).unwrap_or_default();
    text.trim_matches('"').to_string()
}

/// リテラルの、仕様の綴り。
fn literal_text(literal: &Literal) -> String {
    match literal {
        Literal::String(string) => format!("{:?}", string.value),
        Literal::Int(int) => int.value.to_string(),
        Literal::Float(float) => {
            let text = float.value.to_string();
            match text.contains(['.', 'e', 'E', 'N', 'n']) {
                true => text,
                false => format!("{text}.0"),
            }
        }
        Literal::Boolean(boolean) => boolean.value.to_string(),
        Literal::Duration(duration) => format!("{}ns", duration.value),
    }
}

fn case_set(set: &CaseSet) -> String {
    match set {
        CaseSet::Any(_) => "any".to_string(),
        CaseSet::Cases(listed) => listed.cases.join(", "),
    }
}
