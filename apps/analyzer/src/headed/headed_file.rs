use super::*;

pub(super) fn headed_file(
    calls: &dyn HeadedCalls,
    file: &crate::scoped::ScopedFile,
) -> Result<HeadedFile, Error> {
    let path = file.path.as_str();
    let ask = |code: &crate::valid::Code| calls.valid_head(code);
    let mut judge = Calling::new(path, &ask);
    let mut declarations = Vec::new();
    let mut entries = Vec::new();
    for scope in &file.scopes {
        for chunk in chunks(&scope.code) {
            judge_comments(&mut judge, &chunk.modifiers, false);
            let of = kind(&chunk);
            let named = if unclosed_application(&chunk).is_none() {
                declared_name(&chunk, of).ok()
            } else {
                None
            };
            let verdict = judge.judge(Unit::Declaration(chunk.clone()));
            if let Some(mistake) = verdict.clone() {
                judge.record(mistake);
            }
            let tree = match (&named, verdict) {
                (Some(named), None) => declared(&chunk, named, of, &mut judge).ok(),
                _ => None,
            };
            if let Some(named) = named.as_ref().filter(|_| of != Kind::Bind) {
                entries.push(Entry {
                    file: path.to_string(),
                    namespace: scope.name.clone(),
                    name: named.token.clone(),
                    kind: of,
                    targets: tree.as_ref().and_then(targets),
                    sort: tree.as_ref().and_then(sort),
                    implicit: tree.as_ref().is_some_and(implicit),
                    exported: tree.as_ref().is_some_and(exported),
                });
            }
            let Some(tree) = tree else {
                continue;
            };
            let wired = matches!(of, Kind::Op | Kind::Exception | Kind::Decorator);
            let lead = chunk.modifiers.rest().iter().chain(chunk.head.rest());
            let start = lead
                .filter(|token| lexeme(&token.text) != Lexeme::DocComment)
                .map(|token| token.range.start.clone())
                .next()
                .unwrap_or_else(|| chunk.range.start.clone());
            declarations.push(Pending {
                namespace: scope.name.clone(),
                start,
                tree,
                body: wired.then_some(chunk),
            });
        }
    }
    if let Some(error) = judge.error {
        return Err(error);
    }
    Ok(HeadedFile {
        path: file.path.clone(),
        declarations,
        entries,
        mistakes: judge.mistakes,
    })
}
