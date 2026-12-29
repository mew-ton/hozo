use super::*;

/// ANALYZER_REQ29
pub(crate) fn valid_scalar_bases(names: &Names) -> Vec<ParseError> {
    let Scalars { decls, parents, .. } = Scalars::new(names);

    let mut state = vec![Walk::Unseen; decls.len()];
    let mut cyclic = vec![false; decls.len()];
    for start in 0..decls.len() {
        let mut at = start;
        let mut path = Vec::new();
        while state[at] == Walk::Unseen {
            state[at] = Walk::Walking;
            path.push(at);
            match parents[at] {
                Some(next) if state[next] == Walk::Walking => cyclic[at] = true,
                Some(next) => at = next,
                None => {}
            }
        }
        for seen in path {
            state[seen] = Walk::Done;
        }
    }

    let found: Vec<(usize, ParseError)> = decls
        .iter()
        .enumerate()
        .filter_map(|(at, written)| {
            let decl = written.decl;
            let expr = decl.base.as_ref()?;
            let wrong = !bare(expr) || cyclic[at] || {
                let TypePrefix::Named(name) = &expr.prefix else {
                    return None;
                };
                let ambient = decl.ambient.is_some();
                match core(&name.text) {
                    Some(_) => ambient,
                    None => parents[at]
                        .is_some_and(|parent| decls[parent].decl.ambient.is_some() != ambient),
                }
            };
            let at_token = first_token(expr);
            wrong.then(|| {
                let name = &decl.name.text;
                let message = if cyclic[at] {
                    format!("scalar {name} の継承が、循環している")
                } else if decl.ambient.is_some() {
                    format!("scalar {name} の extends の先に書けるのは、別の ambient の scalar だけ")
                } else {
                    format!(
                        "scalar {name} の extends の先に書けるのは、核の型か、ambient でない scalar だけ"
                    )
                };
                let found = error(Rule::TypeReq9, written.file, at_token.clone(), message);
                (written.order, found)
            })
        })
        .collect();
    ordered(found)
}
