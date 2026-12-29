use super::*;

impl OwnerConfigsCalls for Owners {
    fn config_at(&self, dir: &String) -> Got<Option<SourceFile>> {
        OwnersCalls::config_at(self, dir)
    }
    fn manifest_files(&self, dirs: &Vec<String>) -> Got<Vec<SourceFile>> {
        OwnersCalls::manifest_files(self, dirs)
    }
    fn load(&self, file: &Option<SourceFile>) -> Got<Loaded> {
        OwnersCalls::load(self, file)
    }
    fn units(&self, loaded: &Loaded, manifests: &Vec<SourceFile>) -> Got<Units> {
        OwnersCalls::units(self, loaded, manifests)
    }
    fn outputs(
        &self,
        loaded: &Loaded,
        manifests: &Vec<SourceFile>,
        scoped: &Vec<Scoped>,
        declared: &Vec<Declared>,
    ) -> Got<Outputs> {
        Owners::outputs(self, loaded, manifests, scoped, declared)
    }
}

impl ProjectHomesCalls for Owners {
    fn manifest_files(&self, dirs: &Vec<String>) -> Got<Vec<SourceFile>> {
        OwnersCalls::manifest_files(self, dirs)
    }
    fn units(&self, loaded: &Loaded, manifests: &Vec<SourceFile>) -> Got<Units> {
        OwnersCalls::units(self, loaded, manifests)
    }
    fn homes(&self, scoped: &Vec<Scoped>, declared: &Vec<Declared>) -> Got<Vec<Home>> {
        OwnersCalls::homes(self, scoped, declared)
    }
}

impl ProjectConfigsCalls for Owners {
    fn manifest_files(&self, dirs: &Vec<String>) -> Got<Vec<SourceFile>> {
        OwnersCalls::manifest_files(self, dirs)
    }
    fn units(&self, loaded: &Loaded, manifests: &Vec<SourceFile>) -> Got<Units> {
        OwnersCalls::units(self, loaded, manifests)
    }
    fn outputs(
        &self,
        loaded: &Loaded,
        manifests: &Vec<SourceFile>,
        scoped: &Vec<Scoped>,
        declared: &Vec<Declared>,
    ) -> Got<Outputs> {
        Owners::outputs(self, loaded, manifests, scoped, declared)
    }
}

/// 単位 `index` での、名前空間 `namespace` の設定の、`out` と `dir` を、`from` からのパスにしたもの。
pub(super) fn moved(index: i64, namespace: &str, from: &str) -> NamespaceConfig {
    let config = config(index, namespace);
    NamespaceConfig {
        out: format!("{from}/{}", config.out),
        dir: format!("{from}/{}", config.dir),
        ..config
    }
}

pub(super) fn home(namespace: &str) -> Home {
    Home {
        namespace: namespace.to_string(),
        base: "go".to_string(),
    }
}

pub(super) fn abroad(namespace: &str) -> Abroad {
    Abroad {
        project: None,
        dir: None,
        homes: vec![home(namespace)],
    }
}

pub(super) fn declared(namespace: &str, file: &str) -> Declared {
    Declared {
        namespace: namespace.to_string(),
        file: file.to_string(),
        op: false,
        uses: vec![],
    }
}

/// OS の、パスの並びの区切りで、つないだもの。
pub(super) fn joined(dirs: &[&str]) -> Option<String> {
    let joined = std::env::join_paths(dirs).unwrap();
    Some(joined.into_string().unwrap())
}

pub(super) struct Cases;

impl InOrderCases for Cases {
    fn ok(&self) -> InOrderCase {
        InOrderCase {
            first: vec![error("CFG_REQ4", Some("hozo.toml"), None)],
            second: vec![error("CFG_REQ20", None, None)],
            third: vec![
                error("RES_REQ1", Some("hozo:plugin/http/http.hozo"), Some((1, 1))),
                error("RES_REQ1", Some("b.hozo"), Some((1, 1))),
                error("RES_REQ1", Some("spec/z.hozo"), Some((1, 1))),
                error("RES_REQ1", Some("a.hozo"), Some((2, 1))),
                error("RES_REQ1", Some("a.hozo"), Some((1, 5))),
            ],
            then: then(|got: &Got<Vec<Diagnostic>>| {
                let want = vec![
                    (None, None, "CFG_REQ20", "m"),
                    (Some("a.hozo"), Some((1, 5)), "RES_REQ1", "m"),
                    (Some("a.hozo"), Some((2, 1)), "RES_REQ1", "m"),
                    (Some("b.hozo"), Some((1, 1)), "RES_REQ1", "m"),
                    (Some("hozo.toml"), None, "CFG_REQ4", "m"),
                    (Some("spec/z.hozo"), Some((1, 1)), "RES_REQ1", "m"),
                    (
                        Some("hozo:plugin/http/http.hozo"),
                        Some((1, 1)),
                        "RES_REQ1",
                        "m",
                    ),
                ];
                assert_eq!(keys(value(got)), want);
            }),
        }
    }
}

impl SearchDirsCases for Cases {
    fn ok(&self) -> SearchDirsCase {
        SearchDirsCase {
            file: Some(source("hozo.toml", "")),
            loaded: Loaded {
                plugin_dirs: strings(&["plugins", "more"]),
                ..loaded()
            },
            plugin_path: joined(&["/first", "", "/second"]),
            then: then(|got| {
                let want = strings(&["plugins", "more", "/first", "/second"]);
                assert_eq!(value(got), &want);
            }),
        }
    }
}

impl MergedCases for Cases {
    fn ok(&self) -> MergedCase {
        MergedCase {
            listed: vec![source("spec/d.hozo", "d"), source("spec/b.hozo", "b")],
            imported: vec![
                Imported {
                    pattern: "api/*.yaml".to_string(),
                    files: vec![source("spec/c.hozo", "c"), source("spec/b.hozo", "b")],
                },
                Imported {
                    pattern: "none/*.yaml".to_string(),
                    files: vec![],
                },
                Imported {
                    pattern: "more/*.yaml".to_string(),
                    files: vec![source("spec/a.hozo", "a")],
                },
            ],
            then: then(|got| {
                let want = vec![
                    source("spec/a.hozo", "a"),
                    source("spec/b.hozo", "b"),
                    source("spec/c.hozo", "c"),
                    source("spec/d.hozo", "d"),
                ];
                assert_eq!(value(got), &want);
            }),
        }
    }
}

/// 口の例の、たどる道: 読む側は、`near`（綴り二つ）と、設定のない `bare` を読み、`near` は、`far` と `bare` を読み、`far` は、`near` を読む。
pub(super) fn roads(opens: Rc<RefCell<Vec<String>>>) -> Roads {
    let opening = |projects: &[&str], file: &str, code: &str| Opening {
        loaded: reading(projects),
        files: vec![source(file, "")],
        diagnostics: vec![warning(code)],
    };
    Roads {
        located: vec![
            ((".", "../near"), located("../near", true)),
            ((".", "bare"), located("bare", false)),
            ((".", "bare/../../near"), located("../near", true)),
            (("../near", "../far"), located("../far", true)),
            (("../near", "../here/bare"), located("bare", false)),
            (("../far", "../near"), located("../near", true)),
        ],
        openings: vec![
            (
                "../near",
                opening(&["../far", "../here/bare"], "../near/n.hozo", "CFG_REQ3"),
            ),
            ("../far", opening(&["../near"], "../far/f.hozo", "CFG_REQ5")),
        ],
        opens,
    }
}

impl ReachedCases for Cases {
    fn ok(&self) -> ReachedCase {
        let opens = Rc::new(RefCell::new(Vec::new()));
        let calls = roads(opens.clone());
        ReachedCase {
            calls: Box::new(calls),
            loaded: reading(&["../near", "bare", "bare/../../near"]),
            then: then(move |got| {
                let want = Reach {
                    own: ".".to_string(),
                    direct: strings(&["../near", "bare"]),
                    projects: vec![
                        Opened {
                            dir: "../near".to_string(),
                            loaded: Some(reading(&["../far", "../here/bare"])),
                            reads: strings(&["../far", "bare"]),
                            files: vec![source("../near/n.hozo", "")],
                            diagnostics: vec![warning("CFG_REQ3")],
                        },
                        Opened {
                            dir: "bare".to_string(),
                            loaded: None,
                            reads: vec![],
                            files: vec![],
                            diagnostics: vec![],
                        },
                        Opened {
                            dir: "../far".to_string(),
                            loaded: Some(reading(&["../near"])),
                            reads: strings(&["../near"]),
                            files: vec![source("../far/f.hozo", "")],
                            diagnostics: vec![warning("CFG_REQ5")],
                        },
                    ],
                };
                assert_eq!(value(got), &want);
                let mut opens = opens.borrow().clone();
                opens.sort();
                assert_eq!(opens, strings(&["../far", "../near"]));
            }),
        }
    }
}

pub(super) fn specs() -> Vec<SourceFile> {
    vec![
        source("spec/a.hozo", ""),
        source("spec/sub/b.hozo", ""),
        source("other/c.hozo", ""),
    ]
}

impl ScopedPathsCases for Cases {
    fn ok(&self) -> ScopedPathsCase {
        ScopedPathsCase {
            files: specs(),
            patterns: strings(&["other/*.hozo", "spec/*.hozo"]),
            then: then(|got| assert_eq!(value(got), &strings(&["spec/a.hozo", "other/c.hozo"]))),
        }
    }
}

/// 読む側の、一つ目のファイル: 宣言の種類ごとに、一つ。`Cart` は、別の名前空間の宣言を使う。
pub(super) const SHOP: &str = "namespace catalog {
  export model Item {
    name: string;
  }
  export decorator marked(name: string) for model;
  export scalar Code extends string;
  export exception Missing;
}
namespace shop {
  export model Cart {
    items: catalog.Item[];
  }
  state carts: list<Cart>;
  read fn open(): Cart[] reads carts;
  effect fn add(cart: Cart): effects carts.post;
  classify Size of Cart {
    Empty;
    Filled;
  }
  fn count(cart: Cart): int;
}
";
