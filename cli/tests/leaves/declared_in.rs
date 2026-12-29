use super::*;

/// 読む側の、二つ目のファイル: `total` は、別の名前空間の宣言と、別のプロジェクトの宣言を使う。
pub(super) const PRICING: &str = "namespace shop.pricing {
  fn total(cart: shop.Cart, rate: tax.Rate): int;
}
";

/// 別のプロジェクトのファイル。
pub(super) const TAX: &str = "namespace tax {
  export model Rate {
    percent: int;
  }
}
";

impl DeclaredInCases for Cases {
    fn ok(&self) -> DeclaredInCase {
        let files = vec![
            source("spec/shop.hozo", SHOP),
            source("spec/pricing.hozo", PRICING),
        ];
        let other = hozo_analyzer::generated::ProjectFiles {
            dir: "../tax".to_string(),
            direct: true,
            files: vec![source("../tax/spec/tax.hozo", TAX)],
        };
        let analysis = hozo_analyzer::ops().analyze(&files, &vec![], &vec![other]);
        let analysis = analysis.unwrap();
        assert_eq!(analysis.diagnostics, vec![]);
        DeclaredInCase {
            program: analysis.program,
            contracts: vec![],
            then: then(|got| {
                let used = |namespace: &str, decl: &str, project| Used {
                    decl: format!("{namespace}.{decl}"),
                    namespace: namespace.to_string(),
                    project,
                };
                let entry = |namespace: &str, file: &str, op: bool, uses: Vec<Used>| Declared {
                    namespace: namespace.to_string(),
                    file: file.to_string(),
                    op,
                    uses,
                };
                let shop = "spec/shop.hozo";
                let item = || vec![used("catalog", "Item", None)];
                let want = vec![
                    entry("catalog", shop, false, vec![]),
                    entry("catalog", shop, false, vec![]),
                    entry("catalog", shop, false, vec![]),
                    entry("catalog", shop, false, vec![]),
                    entry("shop", shop, false, item()),
                    entry("shop", shop, false, vec![]),
                    entry("shop", shop, false, vec![]),
                    entry("shop", shop, false, vec![]),
                    entry("shop", shop, false, vec![]),
                    entry("shop", shop, true, vec![]),
                    entry(
                        "shop.pricing",
                        "spec/pricing.hozo",
                        true,
                        vec![used("shop", "Cart", None), used("tax", "Rate", Some(0))],
                    ),
                    entry("tax", "../tax/spec/tax.hozo", false, vec![]),
                ];
                assert_eq!(value(got), &want);
            }),
        }
    }
}

impl OwnersCases for Cases {
    fn ok(&self) -> OwnersCase {
        let seen = Rc::new(RefCell::new(Seen::default()));
        let calls = Owners {
            configured: vec!["http"],
            seen: seen.clone(),
            ..Owners::default()
        };
        let chosen = vec![
            vocabulary("http", "http.hozo"),
            vocabulary("db", "db.hozo"),
            vocabulary("http", "status.hozo"),
        ];
        let found = vec![declared("http", "hozo:plugin/http/http.hozo")];
        OwnersCase {
            calls: Box::new(calls),
            chosen,
            declared: found.clone(),
            plugin_path: joined(&["/first", "/second"]),
            then: then(move |got| {
                assert_eq!(value(got), &vec![abroad("http")]);
                let seen = seen.borrow();
                let dirs = strings(&["plugins/http/deps", "/first", "/second"]);
                assert_eq!(seen.dirs, vec![dirs]);
                let manifests = strings(&["plugins/http/deps/found/hozo-plugin.toml"]);
                assert_eq!(seen.units, vec![manifests]);
                let files =
                    strings(&["hozo:plugin/http/http.hozo", "hozo:plugin/http/status.hozo"]);
                let scoped = vec![
                    Scoped {
                        target: target(1, "http"),
                        files: files.clone(),
                    },
                    Scoped {
                        target: target(2, "http.sub"),
                        files,
                    },
                ];
                assert_eq!(seen.homes, vec![(scoped, found.clone())]);
            }),
        }
    }
}

impl OwnerConfigsCases for Cases {
    fn ok(&self) -> OwnerConfigsCase {
        let seen = Rc::new(RefCell::new(Seen::default()));
        let calls = Owners {
            configured: vec!["late", "misloaded", "misconfigured", "homeless", "early"],
            misloaded: vec!["misloaded"],
            misconfigured: vec!["misconfigured"],
            homeless: vec!["homeless"],
            seen: seen.clone(),
            ..Owners::default()
        };
        let names = [
            "late",
            "bare",
            "misloaded",
            "misconfigured",
            "homeless",
            "early",
        ];
        let mut chosen: Vec<VocabularyFile> = names
            .iter()
            .map(|name| vocabulary(name, "v.hozo"))
            .collect();
        chosen.push(vocabulary("late", "more.hozo"));
        let found = vec![declared("late", "hozo:plugin/late/v.hozo")];
        OwnerConfigsCase {
            calls: Box::new(calls),
            chosen,
            declared: found.clone(),
            plugin_path: joined(&["/first"]),
            then: then(move |got| {
                let owner = |name: &str| VocabularyOwner {
                    plugin: name.to_string(),
                    dir: format!("plugins/{name}"),
                    namespaces: NamespaceConfigs(
                        [
                            (
                                name.to_string(),
                                vec![moved(1, name, &format!("plugins/{name}"))],
                            ),
                            (
                                format!("{name}.sub"),
                                vec![moved(2, &format!("{name}.sub"), &format!("plugins/{name}"))],
                            ),
                        ]
                        .into(),
                    ),
                };
                assert_eq!(value(got), &vec![owner("early"), owner("late")]);
                let seen = seen.borrow();
                let asked: Vec<&str> = seen.outputs.iter().map(|each| each.0[0].as_str()).collect();
                let dirs = [
                    "plugins/late/deps",
                    "plugins/homeless/deps",
                    "plugins/early/deps",
                ];
                assert_eq!(asked, dirs);
                let (_, manifests, scoped, declared) = &seen.outputs[0];
                assert_eq!(
                    manifests,
                    &strings(&["plugins/late/deps/found/hozo-plugin.toml"])
                );
                assert_eq!(seen.dirs[0], strings(&["plugins/late/deps", "/first"]));
                let files = strings(&["hozo:plugin/late/v.hozo", "hozo:plugin/late/more.hozo"]);
                let want = vec![
                    Scoped {
                        target: target(1, "late"),
                        files: files.clone(),
                    },
                    Scoped {
                        target: target(2, "late.sub"),
                        files,
                    },
                ];
                assert_eq!((scoped, declared), (&want, &found));
            }),
        }
    }
}

/// 別のプロジェクト `lib` のファイル二つ。
pub(super) const LIB: &str =
    "namespace lib {\n  export model M {\n    x: int;\n  }\n  export model More {\n    x: int;\n  }\n}\n";
pub(super) const LIB_SUB: &str = "namespace lib.sub {\n  export model N {\n    x: int;\n  }\n}\n";

/// 別のプロジェクト二つ（設定のない `bare`、設定のある `../lib`）を読んだ IR と、たどった結果と、にせものに渡ったもの。
pub(super) fn two_projects() -> (Owners, Program, Reach, Rc<RefCell<Seen>>) {
    let seen = Rc::new(RefCell::new(Seen::default()));
    let calls = Owners {
        scope: vec!["./spec/*.hozo", "../shared/*.hozo"],
        seen: seen.clone(),
        ..Owners::default()
    };
    let project = |dir: &str, direct, files: Vec<SourceFile>| ProjectFiles {
        dir: dir.to_string(),
        direct,
        files,
    };
    let lib = vec![
        source("../lib/spec/m.hozo", LIB),
        source("../lib/other/n.hozo", LIB_SUB),
        source(
            "../shared/o.hozo",
            "namespace lib.out {\n  export model O {\n    x: int;\n  }\n}\n",
        ),
    ];
    let others = vec![
        project("bare", false, vec![source("bare/t.hozo", TAX)]),
        project("../lib", true, lib),
    ];
    let own = vec![source("spec/shop.hozo", SHOP)];
    let analysis = hozo_analyzer::ops()
        .analyze(&own, &vec![], &others)
        .unwrap();
    assert_eq!(analysis.diagnostics, vec![]);
    let opened = |dir: &str, loaded: Option<Loaded>| Opened {
        dir: dir.to_string(),
        loaded,
        reads: vec![],
        files: vec![],
        diagnostics: vec![],
    };
    let configured = Loaded {
        plugin_dirs: strings(OWNER_DIRS),
        options: TranspilerOptions([("lib".to_string(), Options(Default::default()))].into()),
        ..loaded()
    };
    let reach = Reach {
        own: ".".to_string(),
        direct: strings(&["../lib"]),
        projects: vec![opened("../lib", Some(configured)), opened("bare", None)],
    };
    (calls, analysis.program, reach, seen)
}

impl ProjectHomesCases for Cases {
    fn ok(&self) -> ProjectHomesCase {
        let (calls, program, reach, seen) = two_projects();
        let found = cli().declared_in(&program, &vec![]).unwrap();
        ProjectHomesCase {
            calls: Box::new(calls),
            program,
            reach,
            declared: found.clone(),
            plugin_path: joined(&["/first"]),
            then: then(move |got| {
                let far = |project, dir: &str, homes| Abroad {
                    project: Some(project),
                    dir: Some(dir.to_string()),
                    homes,
                };
                let want = vec![far(0, "bare", vec![]), far(1, "../lib", vec![home("lib")])];
                assert_eq!(value(got), &want);
                let seen = seen.borrow();
                assert_eq!(seen.dirs, vec![strings(&["../lib/deps", "/first"])]);
                assert_eq!(seen.homes.len(), 1);
                let (scoped, declared) = &seen.homes[0];
                let files: Vec<&[String]> = scoped.iter().map(|one| &one.files[..]).collect();
                let narrowed = strings(&["../lib/spec/m.hozo"]);
                let all = strings(&[
                    "../lib/spec/m.hozo",
                    "../lib/other/n.hozo",
                    "../shared/o.hozo",
                ]);
                assert_eq!(files, [&narrowed[..], &all[..]]);
                assert_eq!(declared, &found);
            }),
        }
    }
}
