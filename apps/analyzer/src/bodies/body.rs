use super::*;

impl<'a> Body<'a> {
    /// `typed` を、見えている名前と、その型に持つ、文のない本体。
    pub(crate) fn new(
        names: &'a Names,
        seen: &'a HashMap<String, Seen>,
        (file, namespace): (&'a str, &'a str),
        firsts: &'a HashMap<String, Decl>,
        subset: Subset<'a>,
        typed: Vec<(String, Option<Type>)>,
    ) -> Body<'a> {
        let locals = typed.into_iter().map(|(name, type_)| Local {
            type_,
            name,
            caught: false,
            at: None,
            gathered: false,
            mixed: false,
            written: false,
            first: None,
            declared: None,
        });
        Body {
            names,
            seen,
            file,
            namespace,
            wrapped: None,
            untyped: Vec::new(),
            confined: 0,
            tries: Vec::new(),
            firsts,
            subset,
            failed: RefCell::new(None),
            locals: locals.collect(),
            caught: Vec::new(),
            narrowed: Vec::new(),
            returns: None,
            binding: None,
            subject: None,
            mistakes: RefCell::new(Vec::new()),
            referred: RefCell::new(Vec::new()),
        }
    }

    /// 見つけた型の誤り。`subset` が失敗していれば、その失敗。
    pub(crate) fn finished(self) -> Result<Vec<ParseError>, Error> {
        match self.failed.into_inner() {
            Some(error) => Err(error),
            None => Ok(self.mistakes.into_inner()),
        }
    }
}

impl Body<'_> {}

pub(super) fn named(params: &[tree::Param]) -> Vec<&Token> {
    params.iter().map(|param| &param.name).collect()
}

pub(super) fn wired(
    subset: Subset<'_>,
    names: &Names,
    binds: &[Bind],
    decls: &mut [(usize, &str, Decl)],
) -> Result<(Vec<ParseError>, Vec<Reference>), Error> {
    let mut mistakes = Vec::new();
    let mut referred = Vec::new();
    let seen = seen(decls);
    let firsts = firsts(decls);
    let spaces = spaces(decls);
    let trees: Vec<(&str, &Tree)> = names
        .trees()
        .map(|(file, placed)| (file, &placed.tree))
        .collect();
    for (order, namespace, decl) in decls.iter_mut() {
        let (file, tree) = trees[*order];
        let (block, tokens, wrapped): (_, Vec<&Token>, _) = match tree {
            Tree::Op(written) => (&written.body, named(&written.params), None),
            Tree::Exception(written) => (&written.body, named(&written.params), None),
            Tree::Decorator(DecoratorDecl::Fn(written)) => {
                let params = written.params.iter().chain(&written.rest);
                let own = params.map(|param| &param.name).collect();
                (&written.body, own, written.wrapped.as_ref())
            }
            _ => continue,
        };
        let own: Vec<String> = tokens.iter().map(|token| token.text.clone()).collect();
        let Some(block) = block else { continue };
        let typed = |params: &[OpParam], name: &str| {
            let found = params.iter().find(|param| param.name == name);
            found.map(|param| param.type_.clone())
        };
        let type_of = |name: &str| match &*decl {
            Decl::Op(decl) => typed(&decl.params, name),
            Decl::Exception(decl) => typed(&decl.params, name),
            Decl::Decorator(decl) => {
                let param = decl.params.iter().find(|param| param.name == name)?;
                match (&param.type_, param.rest) {
                    (ParamType::Type(taken), false) => match taken.types.as_slice() {
                        [type_] if param.optional => Some(optional(type_.clone())),
                        [type_] => Some(type_.clone()),
                        _ => None,
                    },
                    _ => None,
                }
            }
            _ => None,
        };
        let typed: Vec<(String, Option<Type>)> = own
            .into_iter()
            .map(|name| {
                let type_ = type_of(&name);
                (name, type_)
            })
            .collect();
        let mut body = Body::new(
            names,
            &seen,
            (file, namespace),
            &firsts,
            subset,
            typed.clone(),
        );
        for (local, token) in body.locals.iter_mut().zip(tokens) {
            local.declared = Some(token.clone());
        }
        body.wrapped = wrapped.map(|name| name.text.as_str());
        if let Decl::Decorator(_) = &*decl {
            body.untyped = typed
                .iter()
                .filter(|(_, type_)| type_.is_none())
                .map(|(name, _)| name.clone())
                .collect();
        }
        body.returns = match &*decl {
            Decl::Op(decl) => decl.returns.clone(),
            Decl::Exception(decl) => decl.shape.as_ref().map(|shape| {
                Type::Ref(RefType {
                    target: shape.clone(),
                })
            }),
            _ => None,
        };
        body.binding = Some(Binding {
            binds,
            firsts: &firsts,
            spaces: &spaces,
        });
        let wiring = Some(Wiring {
            statements: body.statements(block),
        });
        referred.append(&mut body.referred());
        mistakes.append(&mut body.finished()?);
        match decl {
            Decl::Op(decl) => decl.body = wiring,
            Decl::Exception(decl) => decl.body = wiring,
            Decl::Decorator(decl) => decl.body = wiring,
            _ => {}
        }
    }
    Ok((mistakes, referred))
}
