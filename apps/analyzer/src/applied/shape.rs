use super::*;

pub(super) enum Shape {
    Plain {
        /// 付け先の種類。
        targets: Vec<String>,
        /// 付け先に書いた、ケースの絞りと、書いた名前空間。
        cases: Vec<tree::CaseKind>,
        namespace: String,
        /// 残りの引数を除く、引数の名前。
        params: Vec<String>,
        rest: Option<String>,
        /// op の呼び出しにも付けられる（`@entry` の印のない `decorator fn`）か。
        calls: bool,
    },
    /// 名前付きデコレータの、`=` の後ろの適用と、書いた名前空間。
    Alias(tree::Decorator, String),
}

pub(super) fn narrowings(decl: &DecoratorDecl) -> Vec<tree::CaseKind> {
    let DecoratorDecl::For(decl) = decl else {
        return Vec::new();
    };
    let cases = decl.targets.iter().filter_map(|target| match target {
        tree::KindRef::Case(kind) => Some(kind.clone()),
        _ => None,
    });
    cases.collect()
}

impl Decorations {
    pub(crate) fn new<'a>(trees: impl Iterator<Item = (&'a str, &'a Tree)>) -> Decorations {
        let mut found: HashMap<String, Vec<Shape>> = HashMap::new();
        for (namespace, tree) in trees {
            let Tree::Decorator(decl) = tree else {
                continue;
            };
            let listed = |params: &[tree::DecoratorParam]| -> Vec<String> {
                params.iter().map(|param| param.name.text.clone()).collect()
            };
            let calls = match decl {
                DecoratorDecl::Fn(decl) => !decl.marks.iter().any(|mark| mark.text == "entry"),
                _ => false,
            };
            let plain = |params: &[tree::DecoratorParam], rest: &Option<tree::DecoratorParam>| {
                Shape::Plain {
                    targets: targets(tree).unwrap_or_default(),
                    cases: narrowings(decl),
                    namespace: namespace.to_string(),
                    params: listed(params),
                    rest: rest.as_ref().map(|param| param.name.text.clone()),
                    calls,
                }
            };
            let (name, shape) = match decl {
                DecoratorDecl::Fn(decl) => (&decl.name, plain(&decl.params, &decl.rest)),
                DecoratorDecl::For(decl) => (&decl.name, plain(&decl.params, &decl.rest)),
                DecoratorDecl::Alias(decl) => (
                    &decl.name,
                    Shape::Alias(decl.target.clone(), namespace.to_string()),
                ),
            };
            found
                .entry(fqn(namespace, &name.text))
                .or_default()
                .push(shape);
        }
        Decorations(found)
    }
}

impl<'a> Classified<'a> {
    pub(crate) fn new(classify: &'a Classify) -> Classified<'a> {
        Classified {
            name: &classify.name,
            subject: match &classify.subject {
                ClassifySubject::Type(subject) => Some(&subject.type_),
                _ => None,
            },
        }
    }

    /// ケースの絞り `kind` が、この classify に当たるか。
    pub(crate) fn taken_by(&self, kind: &CaseKind) -> bool {
        match (&kind.classify, &kind.subject) {
            (Some(classify), _) => classify == self.name,
            (None, Some(subject)) => {
                let same = |type_: &Type| missing(type_) || type_ == subject;
                missing(subject) || self.subject.is_some_and(same)
            }
            (None, None) => true,
        }
    }
}

/// 書いた引数一つの、名前（位置の引数は、`None`）と値。
pub(super) type Written = (Option<String>, ArgValue);

/// 引数の表。`params` と `rest` は、宣言の引数の名前。
pub(super) fn args(written: Vec<Written>, params: &[String], rest: Option<&String>) -> Vec<Arg> {
    let mut found: Vec<Arg> = Vec::new();
    let mut gathered = false;
    for (at, (name, value)) in written.into_iter().enumerate() {
        let param = match (name, params.get(at), rest) {
            (Some(name), ..) => name,
            (None, Some(param), _) => param.clone(),
            (None, None, Some(rest)) => {
                // 位置の引数は、名前を書いた引数より前に並ぶので、まとめる先は、末尾
                if at == params.len() {
                    gathered = true;
                    found.push(Arg {
                        param: rest.clone(),
                        value: ArgValue::List(ListValue { items: Vec::new() }),
                    });
                }
                if let Some(ArgValue::List(list)) = found.last_mut().map(|arg| &mut arg.value) {
                    list.items.push(value);
                }
                continue;
            }
            (None, None, None) => continue,
        };
        found.push(Arg { param, value });
    }
    if let Some(rest) = rest.filter(|_| !gathered) {
        found.push(Arg {
            param: rest.clone(),
            value: ArgValue::List(ListValue { items: Vec::new() }),
        });
    }
    found
}

pub(super) fn named(entry: &Entry) -> String {
    fqn(&entry.namespace, &entry.name.text)
}

pub(super) fn is_literal(token: &Token) -> bool {
    matches!(
        lexeme(&token.text),
        Lexeme::Str | Lexeme::Int | Lexeme::Float
    ) || token.text == "true"
        || token.text == "false"
}
