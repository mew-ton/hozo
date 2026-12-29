use super::*;

/// ANALYZER_REQ40
pub(crate) fn state(names: &Names, written: &Written<'_, StateDecl>) -> State {
    let decl = written.decl;
    let type_ = lowered(
        names,
        &decl.type_,
        written.namespace,
        Place::Type,
        MISSING_TYPE,
    );
    let (shape, element) = match &type_ {
        Type::Array(list) => match &list.of {
            // 列の行は、値を持つので、optional を外す
            Type::Optional(row) => (StateShape::List, row.of.clone()),
            row => (StateShape::List, row.clone()),
        },
        Type::Optional(row) => (StateShape::Nullable, row.of.clone()),
        row => (StateShape::Single, row.clone()),
    };
    State {
        uses: Vec::new(),
        name: fqn(written.namespace, &decl.name.text),
        description: described(names, written.namespace, &decl.modifiers),
        decorators: applied(
            names,
            (written.file, written.namespace),
            "state",
            &[],
            &decl.modifiers,
        ),
        span: span(written.file, written.start, &decl.range.end),
        project: None,
        type_,
        shape,
        element,
    }
}

pub(super) fn ambient_of(tree: &Tree) -> Option<&AmbientDecl> {
    match tree {
        Tree::Ambient(decl) => Some(decl),
        _ => None,
    }
}

/// ANALYZER_REQ52
pub(super) fn ambient(names: &Names, written: &Written<'_, AmbientDecl>) -> Ambient {
    let decl = written.decl;
    Ambient {
        name: fqn(written.namespace, &decl.name.text),
        description: described(names, written.namespace, &decl.modifiers),
        decorators: applied(
            names,
            (written.file, written.namespace),
            "ambient",
            &[],
            &decl.modifiers,
        ),
        span: span(written.file, written.start, &decl.range.end),
        project: None,
        exported: decl.modifiers.exported.is_some(),
        type_: lowered(
            names,
            &decl.type_,
            written.namespace,
            Place::Type,
            MISSING_TYPE,
        ),
    }
}

/// ブロックに書いた名前空間の名前（グローバルを先頭に、名前の要素の並びが最初に現れた順）。
pub(super) fn namespaces(names: &Names) -> Vec<String> {
    let written: Vec<&str> = names
        .headings()
        .map(|heading| heading.name.as_str())
        .collect();
    let mut seen = vec![String::new()];
    for name in &written {
        let ends = name
            .match_indices('.')
            .map(|(at, _)| at)
            .chain([name.len()]);
        for end in ends {
            if !seen.iter().any(|known| known == &name[..end]) {
                seen.push(name[..end].to_string());
            }
        }
    }
    seen.retain(|name| name.is_empty() || written.contains(&name.as_str()));
    seen
}

/// `pick` が選ぶ宣言（IR の並び）。
pub(crate) fn written<'a, D>(
    names: &'a Names,
    pick: fn(&'a Tree) -> Option<&'a D>,
) -> Vec<Written<'a, D>> {
    let spaces = namespaces(names);
    let mut found: Vec<(usize, Written<'a, D>)> = names
        .trees()
        .enumerate()
        .filter_map(|(order, (file, placed))| {
            let decl = pick(&placed.tree)?;
            let at = spaces.iter().position(|name| name == &placed.namespace)?;
            let written = Written {
                order,
                file,
                namespace: placed.namespace.as_str(),
                start: &placed.start,
                decl,
            };
            Some((at, written))
        })
        .collect();
    found.sort_by_key(|(at, _)| *at);
    found.into_iter().map(|(_, written)| written).collect()
}

pub(super) fn scalar_of(tree: &Tree) -> Option<&ScalarDecl> {
    match tree {
        Tree::Scalar(decl) => Some(decl),
        _ => None,
    }
}

pub(crate) fn scalars(names: &Names) -> Vec<Written<'_, ScalarDecl>> {
    written(names, scalar_of)
}

/// scalar の `name` から `base` へ。同じ名前の scalar は、先頭だけ。
pub(crate) fn scalar_bases(names: &Names) -> HashMap<String, Option<Type>> {
    let mut found = HashMap::new();
    for written in &scalars(names) {
        let scalar = scalar(names, written);
        found.entry(scalar.name).or_insert(scalar.base);
    }
    found
}

/// 本体と `signature` を入れる前の、IR の宣言（書いた順）。
pub(super) fn declared(names: &Names) -> Vec<(usize, &str, Decl)> {
    let mut decls: Vec<(usize, &str, Decl)> = scalars(names)
        .iter()
        .map(|written| {
            let decl = Decl::Scalar(scalar(names, written));
            (written.order, written.namespace, decl)
        })
        .collect();
    let states = written(names, state_of);
    decls.extend(states.iter().map(|written| {
        let decl = Decl::State(state(names, written));
        (written.order, written.namespace, decl)
    }));
    let ambients = written(names, ambient_of);
    decls.extend(ambients.iter().map(|written| {
        let decl = Decl::Ambient(ambient(names, written));
        (written.order, written.namespace, decl)
    }));
    decls.extend(exceptions::built(names));
    decls.extend(reads::built(names));
    decls.extend(effects::built(names));
    decls.extend(ops::built(names));
    decls.extend(decorators::built(names));
    decls.extend(classifies::built(names));
    decls.extend(models::built(names));
    decls.extend(unions::built(names));
    decls.sort_by_key(|(order, ..)| *order);
    carried::carry(&mut decls);
    decls
}

/// 配線の本体の、引数と `return` の、型の誤り（ANALYZER_REQ74）。
pub(crate) fn valid_placed_values(
    calls: &dyn ValidPlacedValuesCalls,
    names: &Names,
) -> Result<Vec<ParseError>, Error> {
    let subset = |part: &Type, whole: &Type| calls.subset(names, part, whole);
    bodies::wire(
        &subset,
        names,
        &decorators::binds(names),
        &mut declared(names),
    )
}

/// ANALYZER_REQ95
pub(crate) fn valid_binds(names: &Names) -> Vec<ParseError> {
    let decls = declared(names);
    let binds = decorators::binds(names);
    let binding = Binding {
        binds: &binds,
        firsts: &bodies::firsts(&decls),
        spaces: &bodies::spaces(&decls),
    };
    let mut seen = HashSet::new();
    let ops: Vec<&str> = decls
        .iter()
        .filter_map(|(_, _, decl)| match decl {
            Decl::Op(op) if seen.insert(&op.name) => Some(op.name.as_str()),
            _ => None,
        })
        .collect();
    binding.mistaken(&ops, &decorators::bind_sites(names))
}

/// ANALYZER_REQ97
pub(crate) fn valid_relations(
    calls: &dyn ValidRelationsCalls,
    names: &Names,
) -> Result<Vec<ParseError>, Error> {
    let subset = |part: &Type, whole: &Type| calls.subset(names, part, whole);
    let mut decls = declared(names);
    bodies::wire(&subset, names, &decorators::binds(names), &mut decls)?;
    signed::sign(&mut decls);
    let starts: HashMap<usize, (&str, &Position)> = written(names, ops::op_of)
        .into_iter()
        .map(|written| (written.order, (written.file, written.start)))
        .collect();
    let mut found = Vec::new();
    for (order, _, decl) in &decls {
        let Decl::Op(op) = decl else {
            continue;
        };
        if op.body.is_none() {
            continue;
        }
        let (Some((exception, effect, said, state)), Some((file, start))) =
            (signed::contradicted(op), starts.get(order))
        else {
            continue;
        };
        let at = Token {
            text: String::new(),
            range: Range {
                start: (*start).clone(),
                end: (*start).clone(),
            },
        };
        let message = format!(
            "op {} の throws の節は、例外 {exception} のとき、効果 {} を、{} と書いているが、本体では、{}",
            op.name,
            signed::effect_name(effect),
            signed::state_word(&said),
            signed::state_word(state),
        );
        found.push(error(Rule::RelReq3, file, at, message));
    }
    Ok(found)
}

/// 範囲 `span` を指す、文字を持たない字句。
pub(super) fn spot(span: &Span) -> Token {
    let position = |at: &Pos| Position {
        line: at.line,
        col: at.col,
    };
    Token {
        text: String::new(),
        range: Range {
            start: position(&span.start),
            end: position(&span.end),
        },
    }
}
