use super::*;

impl Index {
    pub(crate) fn new<'a>(
        entries: impl Iterator<Item = &'a Entry>,
        namespaces: impl Iterator<Item = &'a str>,
    ) -> Index {
        let mut declarations = HashMap::new();
        for entry in entries {
            declarations
                .entry((entry.namespace.clone(), entry.name.text.clone()))
                .or_insert_with(|| entry.clone());
        }
        Index {
            declarations,
            namespaces: namespaces.map(str::to_string).collect(),
        }
    }

    /// classify の宣言が、その名前の先頭の宣言で、状態の分類か。対象が二つ以上なら、対象の中身によらず、状態の分類。
    pub(crate) fn over_states(&self, file: &str, namespace: &str, decl: &ClassifyDecl) -> bool {
        let first = self
            .declared(namespace, &decl.name.text)
            .is_some_and(|entry| {
                entry.file == file && entry.name == decl.name && entry.sort == Some(Sort::Classify)
            });
        let ClassifySubject::Types(exprs) = &decl.subject else {
            return false;
        };
        first
            && match exprs.as_slice() {
                [] => false,
                [only] => match &only.prefix {
                    TypePrefix::Named(name) if bare(only) => matches!(
                        self.lookup(name, namespace),
                        Lookup::Found(entry) if entry.sort == Some(Sort::State)
                    ),
                    _ => false,
                },
                _ => true,
            }
    }

    /// 先頭の宣言の種類を、状態の分類にする。
    pub(crate) fn restate(&mut self, namespace: &str, name: &str) {
        if let Some(entry) = self
            .declarations
            .get_mut(&(namespace.to_string(), name.to_string()))
        {
            entry.sort = Some(Sort::States);
        }
    }

    pub(super) fn declared(&self, namespace: &str, name: &str) -> Option<&Entry> {
        self.declarations
            .get(&(namespace.to_string(), name.to_string()))
    }

    pub(crate) fn is_namespace(&self, name: &str) -> bool {
        self.namespaces.contains(name)
    }

    /// 非修飾名は現名前空間→ファイル直下の順、修飾名は最外側から解決する。
    pub(super) fn target(&self, text: &str, namespace: &str) -> Option<&Entry> {
        match text.rsplit_once('.') {
            None => self
                .declared(namespace, text)
                .or_else(|| self.declared("", text)),
            Some((space, last)) => self.declared(space, last),
        }
    }

    /// 完全な名前の指す宣言の種類。
    pub(crate) fn sort(&self, name: &str) -> Option<Sort> {
        let (namespace, last) = name.rsplit_once('.').unwrap_or(("", name));
        self.declared(namespace, last)?.sort
    }

    /// 宣言を指す先頭のうち、いちばん短いもの。名前空間の名前でもある先頭は、宣言を指すものに、数えない。
    pub(super) fn rooted(&self, text: &str, namespace: &str) -> Option<(&Entry, usize)> {
        let ends = text.match_indices('.').map(|(at, _)| at);
        ends.enumerate().find_map(|(at, end)| {
            let head = &text[..end];
            let entry = self.target(head, namespace)?;
            (!self.is_namespace(head)).then_some((entry, at + 1))
        })
    }

    pub(crate) fn lookup(&self, name: &Token, namespace: &str) -> Lookup<'_> {
        let text = name.text.as_str();
        if !text.contains('.') {
            return match self.target(text, namespace) {
                Some(entry) => Lookup::Found(entry),
                None if self.is_namespace(text) => Lookup::Namespace,
                None => Lookup::Missing,
            };
        };
        // 先頭要素は名前空間として読み、2 要素目以降で名前空間かつ宣言となる箇所を曖昧とする。
        let ends = text
            .match_indices('.')
            .map(|(at, _)| at)
            .skip(1)
            .chain([text.len()]);
        for end in ends {
            let path = &text[..end];
            if self.is_namespace(path) && self.target(path, namespace).is_some() {
                return Lookup::Ambiguous;
            }
        }
        match self.target(text, namespace) {
            Some(entry) => Lookup::Found(entry),
            None if self.is_namespace(text) => Lookup::Namespace,
            None => match self.rooted(text, namespace) {
                Some((entry, taken)) => Lookup::Reached(entry, taken),
                None => Lookup::Missing,
            },
        }
    }
}
