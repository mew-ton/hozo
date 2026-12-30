use super::*;

/// ANALYZER_REQ98
pub(crate) fn valid_never_ops(names: &Names) -> Vec<ParseError> {
    let decls = declared(names);
    let known = carried::Known::new(&decls);
    let trees: HashMap<usize, Written<'_, OpDecl>> = written(names, ops::op_of)
        .into_iter()
        .map(|written| (written.order, written))
        .collect();
    let parameterized = |name: &str| {
        let first = decls.iter().find_map(|(_, _, decl)| match decl {
            Decl::Exception(decl) if decl.name == name => Some(decl),
            _ => None,
        });
        first.is_some_and(|decl| !decl.params.is_empty())
    };
    let mut found = Vec::new();
    for (order, _, decl) in &decls {
        let (Decl::Op(op), Some(written)) = (decl, trees.get(order)) else {
            continue;
        };
        if !matches!(op.returns, Some(Type::Never(_))) {
            continue;
        }
        let tree = written.decl;
        let mut report = |at: Token, reason: String| {
            let message = format!("never を返す op {} は、{reason}", op.name);
            found.push(error(Rule::ThrowsReq1, written.file, at, message));
        };
        if tree.body.is_some() {
            report(tree.name.clone(), "本体を持てない".to_string());
        }
        let clauses = tree.type_.iter().flat_map(|type_| &type_.clauses);
        let thrown = clauses
            .filter_map(|clause| match clause {
                Clause::Throws(clause) => clause.exceptions.first(),
                _ => None,
            })
            .next()
            .unwrap_or(&tree.name);
        let mut exceptions: Vec<&String> = Vec::new();
        for exception in op.throws.iter().flat_map(|clause| &clause.exceptions) {
            ops::once(&mut exceptions, exception);
        }
        if exceptions.len() != 1 {
            let reason = format!(
                "throws の節に、例外を、ちょうど一つ書く（書いた例外は、{} 個）",
                exceptions.len()
            );
            report(thrown.clone(), reason);
        }
        if let Some(exception) = exceptions.iter().find(|name| parameterized(name)) {
            let reason = format!("引数を持つ例外 {exception} を、投げられない");
            report(thrown.clone(), reason);
        }
        if let Some(param) = tree.params.first() {
            report(param.name.clone(), "引数を持てない".to_string());
        }
        let applications = op.decorators.iter();
        if let Some(carrying) = applications
            .clone()
            .find(|each| carried::brings(&known, each))
        {
            let reason = format!(
                "reads か effects を運ぶデコレータ {} を、付けられない",
                carrying.decorator
            );
            report(spot(&carrying.span), reason);
        }
        let catching = applications.clone().find(|each| {
            let carrier = known.carrier(each, &DecoratorTarget::Op);
            carrier.is_some_and(|carrier| !carrier.catches.is_empty())
        });
        if let Some(catching) = catching {
            let reason = format!(
                "catches を持つデコレータ {} を、付けられない",
                catching.decorator
            );
            report(spot(&catching.span), reason);
        }
    }
    found
}

/// ANALYZER_REQ86
pub(crate) fn valid_application_targets(names: &Names) -> Vec<ParseError> {
    applied::unfit(names)
}

/// ANALYZER_REQ87
pub(crate) fn valid_application_arguments(names: &Names) -> Vec<ParseError> {
    arguments::miscounted_applications(names, &declared(names))
}

/// ANALYZER_REQ88
pub(crate) fn valid_applied_names(
    calls: &dyn ValidAppliedNamesCalls,
    names: &Names,
) -> Result<Vec<ParseError>, Error> {
    let subset = |part: &Type, whole: &Type| calls.subset(names, part, whole);
    arguments::misdirected_applications(&subset, names, &declared(names))
}

/// ANALYZER_REQ89
pub(crate) fn valid_comment_tags(
    calls: &dyn ValidCommentTagsCalls,
    names: &Names,
) -> Result<Vec<ParseError>, Error> {
    let subset = |part: &Type, whole: &Type| calls.subset(names, part, whole);
    let mut decls = declared(names);
    bodies::wire(&subset, names, &decorators::binds(names), &mut decls)?;
    Ok(comments::mistagged(
        names,
        &decls,
        &signed::thrown_outside(&decls),
    ))
}

/// ANALYZER_REQ83
pub(crate) fn valid_applied_values(
    calls: &dyn ValidAppliedValuesCalls,
    names: &Names,
) -> Result<Vec<ParseError>, Error> {
    let subset = |part: &Type, whole: &Type| calls.subset(names, part, whole);
    arguments::wrongly_applied(&subset, names, &declared(names))
}

/// ANALYZER_REQ23、ANALYZER_REQ110
pub(crate) fn resolved(calls: &dyn ResolvedCalls, names: &Names) -> Result<Vec<Reference>, Error> {
    let subset = |part: &Type, whole: &Type| calls.subset(names, part, whole);
    let mut found = crate::names::resolved(names);
    let (binds, mut decls) = (decorators::binds(names), declared(names));
    found.append(&mut bodies::referred(&subset, names, &binds, &mut decls)?);
    Ok(found)
}

/// ANALYZER_REQ27
pub(crate) fn built(calls: &dyn BuiltCalls, names: &Names) -> Result<Program, Error> {
    let mut decls = declared(names);
    let binds = decorators::binds(names);
    let subset = |part: &Type, whole: &Type| calls.subset(names, part, whole);
    bodies::wire(&subset, names, &binds, &mut decls)?;
    signed::sign(&mut decls);
    let owners: Vec<Option<usize>> = names
        .trees()
        .map(|(file, _)| names.project_of(file))
        .collect();
    for (order, _, decl) in &mut decls {
        if let Some(project) = owners[*order] {
            mark(decl, project);
        }
    }
    crate::uses::fill(&mut decls);
    let mut spaces: Vec<Namespace> = namespaces(names)
        .into_iter()
        .map(|name| Namespace {
            description: names
                .headings()
                .filter(|heading| heading.name == name)
                .find_map(|heading| Some((heading, heading.doc.as_ref()?)))
                // タグの名前は、ブロックを書いた所から探す
                .map(|(heading, comment)| doc_of(names, &heading.outer, comment)),
            name,
            decls: Vec::new(),
        })
        .collect();
    for (_, namespace, decl) in decls {
        if let Some(space) = spaces.iter_mut().find(|space| space.name == namespace) {
            space.decls.push(decl);
        }
    }
    let projects = names.projects().iter();
    Ok(Program {
        version: VERSION.to_string(),
        namespaces: spaces,
        binds: binds
            .into_iter()
            .filter(|bind| names.project_of(&bind.span.file).is_none())
            .collect(),
        projects: projects
            .map(|(dir, direct)| Project {
                dir: dir.clone(),
                direct: *direct,
                namespaces: NamespaceConfigs(Default::default()),
            })
            .collect(),
        vocabulary_owners: Vec::new(),
    })
}

/// 宣言 `decl` を、別のプロジェクト `project` のものにする（ANALYZER_REQ102）。
pub(super) fn mark(decl: &mut Decl, project: usize) {
    let at = Some(project as i64);
    match decl {
        Decl::Scalar(decl) => decl.project = at,
        Decl::Model(decl) => decl.project = at,
        Decl::Union(decl) => decl.project = at,
        Decl::State(decl) => decl.project = at,
        Decl::Exception(decl) => decl.project = at,
        Decl::Classify(decl) => decl.project = at,
        Decl::Ambient(decl) => decl.project = at,
        Decl::Read(decl) => decl.project = at,
        Decl::Effect(decl) => decl.project = at,
        Decl::Op(decl) => decl.project = at,
        Decl::Decorator(decl) => decl.project = at,
    }
}

/// 名前から、その名前の宣言の番号へ。同じ名前の宣言は、先頭だけが、名前の指す先。
pub(crate) fn firsts<D>(
    decls: &[Written<'_, D>],
    name: fn(&D) -> &Token,
) -> HashMap<String, usize> {
    let mut first = HashMap::new();
    for (at, written) in decls.iter().enumerate() {
        first
            .entry(fqn(written.namespace, &name(written.decl).text))
            .or_insert(at);
    }
    first
}

/// scalar の宣言と、名前だけの元が指す scalar の宣言。
pub(crate) struct Scalars<'a> {
    pub(crate) decls: Vec<Written<'a, ScalarDecl>>,
    /// 同じ名前の宣言は、先頭だけが、名前の指す先。
    pub(super) first: HashMap<String, usize>,
    pub(crate) parents: Vec<Option<usize>>,
}

impl<'a> Scalars<'a> {
    pub(crate) fn new(names: &'a Names) -> Scalars<'a> {
        let decls = scalars(names);
        let first = firsts(&decls, |decl| &decl.name);
        let parents = decls
            .iter()
            .map(|written| {
                let expr = written.decl.base.as_ref().filter(|expr| bare(expr))?;
                let entry = target(
                    names,
                    first_token(expr),
                    written.namespace,
                    Place::ScalarBase,
                )?;
                first.get(&fqn(&entry.namespace, &entry.name.text)).copied()
            })
            .collect();
        Scalars {
            decls,
            first,
            parents,
        }
    }

    /// 宣言の表の scalar が指す、宣言の番号。
    pub(crate) fn at(&self, entry: &Entry) -> Option<usize> {
        self.first
            .get(&fqn(&entry.namespace, &entry.name.text))
            .copied()
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Walk {
    Unseen,
    Walking,
    Done,
}
