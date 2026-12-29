//! コマンドライン `hozoc` の、葉と分類の、単体テスト。
//!
//! 生成した口（`hozoc::generated::testkit`）の、葉ごとのケース（`LeafCases`）と、分類の例（`VerdictExamples`）を実装する。
//! 期待する値は、葉と型の説明から、手で書く。口の例のほかの入力は、葉ごとのテストに置く。

use std::cell::RefCell;
use std::rc::Rc;

use hozo_analyzer::generated::{Output, ProjectFiles};
use hozo_common::generated::{Diagnostic, Position, Range, Severity, SourceFile};
use hozo_config::generated::{
    Abroad, Declared, Home, Imported, Loaded, Opened, Outputs, Reach, Scoped, Target, Unit, Units,
    Used, VocabularyFile,
};
use hozo_ir::generated::{
    Namespace, NamespaceConfig, NamespaceConfigs, Options, OutputView, Program, Project, Seams,
    Spec, TranspilerOptions, VocabularyOwner,
};
use hozo_ir::plugin::{CoverageRequest, EmitRequest, File};
use hozo_plugin_host::generated::{Order, Plugin, Query};
use hozo_runtime::Error;
use hozo_transpile::generated::{Request, Written};
use hozoc::generated::testkit::*;
use hozoc::generated::{
    classify_analysis, classify_verdict, Analysis, Changes, Ended, Leaves, Located, Opening,
    OwnerConfigsCalls, OwnersCalls, ProjectConfigsCalls, ProjectHomesCalls, ReachedCalls, Record,
    Verdict,
};
use hozoc::Cli;

type Got<T> = Result<T, Error>;
type Then<T> = Option<Box<dyn Fn(&Got<T>)>>;

fn then<T>(check: impl Fn(&Got<T>) + 'static) -> Then<T> {
    Some(Box::new(check))
}

/// 葉が返した値。誤りなら、落とす。
fn value<T>(got: &Got<T>) -> &T {
    match got {
        Ok(value) => value,
        Err(err) => panic!("want a value, got {err}"),
    }
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(ToString::to_string).collect()
}

fn source(path: &str, content: &str) -> SourceFile {
    SourceFile {
        path: path.to_string(),
        content: content.to_string(),
    }
}

/// 診断: 位置は、始まりだけを決める（終わりは、始まりと同じ）。
fn diagnostic(
    severity: Severity,
    code: &str,
    message: &str,
    file: Option<&str>,
    start: Option<(i64, i64)>,
) -> Diagnostic {
    let at = |(line, col)| Position { line, col };
    Diagnostic {
        severity,
        code: code.to_string(),
        message: message.to_string(),
        file: file.map(ToString::to_string),
        range: start.map(|start| Range {
            start: at(start),
            end: at(start),
        }),
    }
}

fn error(code: &str, file: Option<&str>, start: Option<(i64, i64)>) -> Diagnostic {
    diagnostic(Severity::Error, code, "m", file, start)
}

fn warning(code: &str) -> Diagnostic {
    diagnostic(Severity::Warning, code, "m", Some("a.hozo"), Some((1, 1)))
}

/// 診断の「ファイル、始まり、エラーコード、メッセージ」。
type Key<'a> = (Option<&'a str>, Option<(i64, i64)>, &'a str, &'a str);

fn key(each: &Diagnostic) -> Key<'_> {
    let start = each.range.as_ref().map(|r| (r.start.line, r.start.col));
    (each.file.as_deref(), start, &each.code, &each.message)
}

fn keys(found: &[Diagnostic]) -> Vec<Key<'_>> {
    found.iter().map(key).collect()
}

/// 設定のファイルがないときの、読んだ設定。
fn loaded() -> Loaded {
    hozo_config::ops().load(&None).unwrap()
}

/// `projects` が、引数のものの、読んだ設定。
fn reading(projects: &[&str]) -> Loaded {
    Loaded {
        projects: strings(projects),
        ..loaded()
    }
}

fn target(index: i64, namespace: &str) -> Target {
    Target {
        unit: Unit {
            index,
            namespace: namespace.to_string(),
            transpilers: strings(&["go"]),
            out: format!("gen/{namespace}"),
            options: TranspilerOptions(Default::default()),
            scope: strings(&["nothing/*"]),
            rejected: vec![],
        },
        unsupported: vec![],
        base: Some("go".to_string()),
    }
}

/// 読む語彙のファイル: プラグイン `plugin`（`plugins/<plugin>/`）が配る `name`。
fn vocabulary(plugin: &str, name: &str) -> VocabularyFile {
    VocabularyFile {
        location: format!("plugins/{plugin}/{name}"),
        path: format!("hozo:plugin/{plugin}/{name}"),
        manifest: format!("plugins/{plugin}/hozo-plugin.toml"),
    }
}

fn paths(files: &[SourceFile]) -> Vec<&str> {
    files.iter().map(|file| file.path.as_str()).collect()
}

/// 葉 `reached` が呼ぶ相手のにせもの。
#[derive(Default)]
struct Roads {
    /// 「起点のディレクトリ、書いた綴り」ごとの、たどった先
    located: Vec<((&'static str, &'static str), Located)>,
    /// ディレクトリごとの、開いた結果
    openings: Vec<(&'static str, Opening)>,
    /// `opened` に渡ったディレクトリ。呼んだ順
    opens: Rc<RefCell<Vec<String>>>,
}

impl ReachedCalls for Roads {
    fn project_at(&self, from: &String, written: &String) -> Got<Located> {
        let hit = |((at, name), _): &&((&str, &str), Located)| at == from && name == written;
        let found = self.located.iter().find(hit);
        Ok(found
            .unwrap_or_else(|| panic!("no road from {from} by {written}"))
            .1
            .clone())
    }

    fn opened(&self, dir: &String, _file: &SourceFile) -> Got<Opening> {
        self.opens.borrow_mut().push(dir.clone());
        let found = self.openings.iter().find(|(at, _)| at == dir);
        Ok(found
            .unwrap_or_else(|| panic!("nothing to open at {dir}"))
            .1
            .clone())
    }
}

fn located(dir: &str, configured: bool) -> Located {
    let path = match dir {
        "." => "hozo.toml".to_string(),
        dir => format!("{dir}/hozo.toml"),
    };
    Located {
        dir: dir.to_string(),
        file: configured.then(|| source(&path, "")),
    }
}

/// 葉 `owners` が呼ぶ相手のにせもの。
///
/// 持ち主の名前を、呼び出しの間で運ぶ: 設定のファイルの中身、`load` が返す設定の `options`、`units` が返す単位の名前空間。
#[derive(Default)]
struct Owners {
    /// `hozo.toml` を持つプラグインのディレクトリ
    configured: Vec<&'static str>,
    /// `load` が error の診断を返す持ち主
    misloaded: Vec<&'static str>,
    /// `units` が error の診断を返す持ち主
    misconfigured: Vec<&'static str>,
    /// `homes` が置き場を返さず、`outputs` が設定を返さない持ち主
    homeless: Vec<&'static str>,
    /// `units` が返す、一つ目の単位の `in`。二つ目の単位の `in` は、空
    scope: Vec<&'static str>,
    seen: Rc<RefCell<Seen>>,
}

/// にせもの `Owners` に渡ったもの。呼んだ順。
#[derive(Default)]
struct Seen {
    /// `manifest_files` に渡った、探すディレクトリ
    dirs: Vec<Vec<String>>,
    /// `units` に渡った、マニフェストのパス
    units: Vec<Vec<String>>,
    /// `homes` に渡った、単位ごとの対象のファイルと、宣言
    homes: Vec<(Vec<Scoped>, Vec<Declared>)>,
    /// `outputs` に渡った、設定の `plugin_dirs`、マニフェストのパス、単位ごとの対象のファイル、宣言
    outputs: Vec<Configured>,
}

type Configured = (Vec<String>, Vec<String>, Vec<Scoped>, Vec<Declared>);

/// どの持ち主の設定も、`plugin_dirs` は、これ。
const OWNER_DIRS: &[&str] = &["deps"];

impl OwnersCalls for Owners {
    fn config_at(&self, dir: &String) -> Got<Option<SourceFile>> {
        let name = dir.rsplit('/').next().unwrap();
        let found = self.configured.contains(&name);
        Ok(found.then(|| source(&format!("{dir}/hozo.toml"), name)))
    }

    fn manifest_files(&self, dirs: &Vec<String>) -> Got<Vec<SourceFile>> {
        self.seen.borrow_mut().dirs.push(dirs.clone());
        let found = format!("{}/found/hozo-plugin.toml", dirs[0]);
        Ok(vec![source(&found, "")])
    }

    fn load(&self, file: &Option<SourceFile>) -> Got<Loaded> {
        let owner = file.as_ref().unwrap().content.clone();
        let broken = self.misloaded.contains(&owner.as_str());
        Ok(Loaded {
            plugin_dirs: strings(OWNER_DIRS),
            options: TranspilerOptions([(owner, Options(Default::default()))].into()),
            diagnostics: if broken {
                vec![error("CFG_REQ4", None, None)]
            } else {
                vec![warning("CFG_REQ6")]
            },
            ..loaded()
        })
    }

    fn units(&self, loaded: &Loaded, manifests: &Vec<SourceFile>) -> Got<Units> {
        let owner = loaded.options.0.keys().next().unwrap().as_str();
        let found = manifests.iter().map(|file| file.path.clone()).collect();
        let mut seen = self.seen.borrow_mut();
        seen.units.push(found);
        let mut first = target(1, owner);
        let mut second = target(2, &format!("{owner}.sub"));
        if !self.scope.is_empty() {
            first.unit.scope = strings(&self.scope);
            second.unit.scope = vec![];
        }
        Ok(Units {
            targets: vec![first, second],
            interpreted: vec![],
            diagnostics: if self.misconfigured.contains(&owner) {
                vec![error("CFG_REQ7", None, None)]
            } else {
                vec![warning("CFG_REQ6")]
            },
        })
    }

    fn homes(&self, scoped: &Vec<Scoped>, declared: &Vec<Declared>) -> Got<Vec<Home>> {
        let owner = scoped[0].target.unit.namespace.clone();
        let mut seen = self.seen.borrow_mut();
        seen.homes.push((scoped.clone(), declared.clone()));
        if self.homeless.contains(&owner.as_str()) {
            return Ok(vec![]);
        }
        Ok(vec![home(&owner)])
    }
}

impl Owners {
    /// `outputs` のにせもの: 単位ごとに、その `namespace` の設定一つ。
    fn outputs(
        &self,
        loaded: &Loaded,
        manifests: &[SourceFile],
        scoped: &[Scoped],
        declared: &[Declared],
    ) -> Got<Outputs> {
        let found = manifests.iter().map(|file| file.path.clone()).collect();
        let mut seen = self.seen.borrow_mut();
        let dirs = loaded.plugin_dirs.clone();
        seen.outputs
            .push((dirs, found, scoped.to_vec(), declared.to_vec()));
        let owner = scoped[0].target.unit.namespace.as_str();
        let each = scoped.iter().map(|one| {
            let unit = &one.target.unit;
            let clean = config(unit.index, &unit.namespace);
            let unfolded = NamespaceConfig {
                out: format!("./x/../{}", clean.out),
                dir: clean.dir.replace('/', "//"),
                ..clean
            };
            (unit.namespace.clone(), vec![unfolded])
        });
        let kept = each.filter(|_| !self.homeless.contains(&owner));
        Ok(Outputs {
            namespaces: NamespaceConfigs(kept.collect()),
            plugins: vec![],
        })
    }
}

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
fn moved(index: i64, namespace: &str, from: &str) -> NamespaceConfig {
    let config = config(index, namespace);
    NamespaceConfig {
        out: format!("{from}/{}", config.out),
        dir: format!("{from}/{}", config.dir),
        ..config
    }
}

fn home(namespace: &str) -> Home {
    Home {
        namespace: namespace.to_string(),
        base: "go".to_string(),
    }
}

fn abroad(namespace: &str) -> Abroad {
    Abroad {
        project: None,
        dir: None,
        homes: vec![home(namespace)],
    }
}

fn declared(namespace: &str, file: &str) -> Declared {
    Declared {
        namespace: namespace.to_string(),
        file: file.to_string(),
        op: false,
        uses: vec![],
    }
}

/// OS の、パスの並びの区切りで、つないだもの。
fn joined(dirs: &[&str]) -> Option<String> {
    let joined = std::env::join_paths(dirs).unwrap();
    Some(joined.into_string().unwrap())
}

struct Cases;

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
fn roads(opens: Rc<RefCell<Vec<String>>>) -> Roads {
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

fn specs() -> Vec<SourceFile> {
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
const SHOP: &str = "namespace catalog {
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

/// 読む側の、二つ目のファイル: `total` は、別の名前空間の宣言と、別のプロジェクトの宣言を使う。
const PRICING: &str = "namespace shop.pricing {
  fn total(cart: shop.Cart, rate: tax.Rate): int;
}
";

/// 別のプロジェクトのファイル。
const TAX: &str = "namespace tax {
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
const LIB: &str =
    "namespace lib {\n  export model M {\n    x: int;\n  }\n  export model More {\n    x: int;\n  }\n}\n";
const LIB_SUB: &str = "namespace lib.sub {\n  export model N {\n    x: int;\n  }\n}\n";

/// 別のプロジェクト二つ（設定のない `bare`、設定のある `../lib`）を読んだ IR と、たどった結果と、にせものに渡ったもの。
fn two_projects() -> (Owners, Program, Reach, Rc<RefCell<Seen>>) {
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
        let found = Cli::default().declared_in(&program, &vec![]).unwrap();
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

impl ProjectConfigsCases for Cases {
    fn ok(&self) -> ProjectConfigsCase {
        let (calls, program, reach, seen) = two_projects();
        let found = Cli::default().declared_in(&program, &vec![]).unwrap();
        ProjectConfigsCase {
            calls: Box::new(calls),
            program,
            reach,
            declared: found.clone(),
            plugin_path: joined(&["/first"]),
            then: then(move |got| {
                let configs = [
                    ("lib".to_string(), vec![moved(1, "lib", "../lib")]),
                    ("lib.sub".to_string(), vec![moved(2, "lib.sub", "../lib")]),
                ];
                let want = vec![
                    Project {
                        dir: "bare".to_string(),
                        direct: false,
                        namespaces: NamespaceConfigs(Default::default()),
                    },
                    Project {
                        dir: "../lib".to_string(),
                        direct: true,
                        namespaces: NamespaceConfigs(configs.into()),
                    },
                ];
                assert_eq!(value(got), &want);
                let seen = seen.borrow();
                assert_eq!(seen.dirs, vec![strings(&["../lib/deps", "/first"])]);
                assert_eq!(seen.outputs.len(), 1);
                let (dirs, manifests, scoped, declared) = &seen.outputs[0];
                assert_eq!(dirs, &strings(&["../lib/deps"]));
                assert_eq!(manifests, &strings(&["../lib/deps/found/hozo-plugin.toml"]));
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

impl WithVocabularyCases for Cases {
    fn ok(&self) -> WithVocabularyCase {
        let scoped = |index, namespace: &str, files: &[&str]| Scoped {
            target: target(index, namespace),
            files: strings(files),
        };
        WithVocabularyCase {
            scoped: vec![scoped(1, "a", &["spec/a.hozo"]), scoped(2, "b", &[])],
            chosen: vec![vocabulary("http", "http.hozo"), vocabulary("db", "db.hozo")],
            then: then(move |got| {
                let vocabulary = ["hozo:plugin/http/http.hozo", "hozo:plugin/db/db.hozo"];
                let want = vec![
                    scoped(1, "a", &[&["spec/a.hozo"], &vocabulary[..]].concat()),
                    scoped(2, "b", &vocabulary),
                ];
                assert_eq!(value(got), &want);
            }),
        }
    }
}

fn program(namespaces: &[&str]) -> Program {
    let namespace = |name: &&str| Namespace {
        name: name.to_string(),
        description: None,
        decls: vec![],
    };
    Program {
        version: "9.9".to_string(),
        namespaces: namespaces.iter().map(namespace).collect(),
        binds: vec![],
        projects: vec![],
        vocabulary_owners: vec![],
    }
}

/// 単位 `index` での、名前空間 `namespace` の設定。
fn config(index: i64, namespace: &str) -> NamespaceConfig {
    NamespaceConfig {
        index,
        language: "go".to_string(),
        base: "go".to_string(),
        out: "gen".to_string(),
        dir: format!("gen/{index}/{namespace}"),
        transpilers: strings(&["go"]),
        options: TranspilerOptions(Default::default()),
        seams: Seams(Default::default()),
        language_options: TranspilerOptions(Default::default()),
    }
}

impl OutputsOfCases for Cases {
    fn ok(&self) -> OutputsOfCase {
        let configs = |namespace: &str, units: &[i64]| {
            let each = units.iter().map(|index| config(*index, namespace));
            (namespace.to_string(), each.collect::<Vec<_>>())
        };
        let scoped = |index, files: &[&str]| Scoped {
            target: target(index, "a"),
            files: strings(files),
        };
        let settled = [
            configs("a", &[1, 2]),
            configs("a.x", &[1]),
            configs("b", &[2]),
            configs("c", &[3]),
            configs("gone", &[1]),
        ];
        OutputsOfCase {
            program: program(&["b", "a", "a.x", "c", "bare"]),
            namespaces: NamespaceConfigs(settled.into_iter().collect()),
            scoped: vec![scoped(2, &["two.hozo"]), scoped(1, &["one.hozo"])],
            then: then(|got| {
                let output = |viewer: &str, index, file: &str| Output {
                    viewer: viewer.to_string(),
                    config: config(index, viewer),
                    files: strings(&[file]),
                };
                let want = vec![
                    output("b", 2, "two.hozo"),
                    output("a", 2, "two.hozo"),
                    output("a", 1, "one.hozo"),
                    output("a.x", 1, "one.hozo"),
                ];
                assert_eq!(value(got), &want);
            }),
        }
    }
}

impl OrderedCases for Cases {
    fn ok(&self) -> OrderedCase {
        let host = |name: &str| Plugin {
            name: name.to_string(),
            manifest: format!("plugins/{name}/hozo-plugin.toml"),
            wasm: format!("plugins/{name}/plugin.wasm"),
            namespaces: strings(&[name]),
        };
        let request = |protocol: &str| EmitRequest {
            protocol: protocol.to_string(),
            spec: Spec {
                version: "9.9".to_string(),
                namespaces: NamespaceConfigs(Default::default()),
                program: program(&[]),
            },
            outputs: vec![],
        };
        let asked = |plugin: &str, protocol: &str| Request {
            plugin: plugin.to_string(),
            request: request(protocol),
        };
        OrderedCase {
            requests: vec![asked("late", "1"), asked("gone", "3"), asked("early", "2")],
            hosts: vec![host("early"), host("idle"), host("late")],
            then: then(move |got| {
                let order = |plugin: &str, protocol: &str| Order {
                    plugin: host(plugin),
                    request: request(protocol),
                };
                assert_eq!(value(got), &vec![order("late", "1"), order("early", "2")]);
            }),
        }
    }
}

impl QueriesCases for Cases {
    fn ok(&self) -> QueriesCase {
        let host = |name: &str| Plugin {
            name: name.to_string(),
            manifest: format!("plugins/{name}/hozo-plugin.toml"),
            wasm: format!("plugins/{name}/plugin.wasm"),
            namespaces: strings(&[name]),
        };
        let request = |protocol: &str| CoverageRequest {
            protocol: protocol.to_string(),
            coverage: File {
                path: "/work/cover.out".to_string(),
                content: "mode: set\n".to_string(),
            },
            files: strings(&["gen/a_test.go"]),
            outputs: vec![],
        };
        let asked = |plugin: &str, protocol: &str| hozo_coverage::generated::Request {
            plugin: plugin.to_string(),
            request: request(protocol),
        };
        QueriesCase {
            requests: vec![asked("late", "1"), asked("gone", "3"), asked("early", "2")],
            hosts: vec![host("early"), host("idle"), host("late")],
            then: then(move |got| {
                let query = |plugin: &str, protocol: &str| Query {
                    plugin: host(plugin),
                    request: request(protocol),
                };
                assert_eq!(value(got), &vec![query("late", "1"), query("early", "2")]);
            }),
        }
    }
}

impl LspCases for Cases {
    /// 入力が終わっていれば、何も書かずに終わる。
    fn ok(&self) -> LspCase {
        LspCase {
            input: hozoc::generated::LspInput { plugin_path: None },
            then: None,
        }
    }
}

impl LeafCases for Cases {
    fn lsp(&self) -> &dyn LspCases {
        self
    }
    fn queries(&self) -> &dyn QueriesCases {
        self
    }
    fn project_homes(&self) -> &dyn ProjectHomesCases {
        self
    }
    fn outputs_of(&self) -> &dyn OutputsOfCases {
        self
    }
    fn owner_configs(&self) -> &dyn OwnerConfigsCases {
        self
    }
    fn project_configs(&self) -> &dyn ProjectConfigsCases {
        self
    }
    fn ordered(&self) -> &dyn OrderedCases {
        self
    }
    fn in_order(&self) -> &dyn InOrderCases {
        self
    }
    fn search_dirs(&self) -> &dyn SearchDirsCases {
        self
    }
    fn merged(&self) -> &dyn MergedCases {
        self
    }
    fn reached(&self) -> &dyn ReachedCases {
        self
    }
    fn scoped_paths(&self) -> &dyn ScopedPathsCases {
        self
    }
    fn aimed(&self) -> &dyn AimedCases {
        self
    }
    fn output_dirs(&self) -> &dyn OutputDirsCases {
        self
    }

    fn changes(&self) -> &dyn ChangesCases {
        self
    }

    fn declared_in(&self) -> &dyn DeclaredInCases {
        self
    }
    fn owners(&self) -> &dyn OwnersCases {
        self
    }
    fn with_vocabulary(&self) -> &dyn WithVocabularyCases {
        self
    }
}

impl AimedCases for Cases {
    fn ok(&self) -> AimedCase {
        let view = |viewer: &str, dir: &str| OutputView {
            viewer: viewer.to_string(),
            config: NamespaceConfig {
                dir: dir.to_string(),
                ..config(1, viewer)
            },
            files: vec![],
            ops: hozo_ir::generated::ViewedSignatures(Default::default()),
            synthesized: vec![],
            entries: vec![],
        };
        let file = |path: &str, dir: &str| Written {
            path: path.to_string(),
            content: String::new(),
            dir: dir.to_string(),
        };
        AimedCase {
            arguments: strings(&["b"]),
            plan: hozoc::generated::Plan {
                namespaces: NamespaceConfigs(Default::default()),
                plugins: vec![],
                views: vec![view("a", "gen/a"), view("b", "gen/b")],
                declared: vec![],
            },
            files: vec![file("gen/a/x.go", "gen/a"), file("gen/b/y.go", "gen/b")],
            targets: vec![],
            then: then(|got| {
                let got: &hozoc::generated::Aimed = value(got);
                let viewers: Vec<&str> = got.views.iter().map(|v| v.viewer.as_str()).collect();
                let paths: Vec<&str> = got.files.iter().map(|f| f.path.as_str()).collect();
                assert_eq!((viewers, paths), (vec!["b"], vec!["gen/b/y.go"]));
                assert_eq!(got.unknown, strings(&["b"]));
            }),
        }
    }
}

impl OutputDirsCases for Cases {
    fn ok(&self) -> OutputDirsCase {
        let view = |dir: &str| OutputView {
            viewer: "a".to_string(),
            config: NamespaceConfig {
                dir: dir.to_string(),
                ..config(1, "a")
            },
            files: vec![],
            ops: hozo_ir::generated::ViewedSignatures(Default::default()),
            synthesized: vec![],
            entries: vec![],
        };
        OutputDirsCase {
            views: vec![view("gen/b"), view("gen/a"), view("gen/b")],
            then: then(|got| assert_eq!(value(got), &strings(&["gen/b", "gen/a"]))),
        }
    }
}

impl ChangesCases for Cases {
    fn ok(&self) -> ChangesCase {
        let file = |path: &str, dir: &str| Written {
            path: path.to_string(),
            content: format!("{path} の中身"),
            dir: dir.to_string(),
        };
        let record = |dir: &str, paths: &[&str]| Record {
            dir: dir.to_string(),
            paths: strings(paths),
        };
        ChangesCase {
            dirs: strings(&["gen/b", "gen/a", ".", "gen/none"]),
            files: vec![
                file("gen/b/z.go", "gen/b"),
                file("gen/a/x.go", "gen/a"),
                file("gen/b/in/y.go", "gen/b"),
                file("top.go", "."),
            ],
            previous: vec![
                record(
                    "gen/b",
                    &[
                        "gen/b/z.go",
                        "gen/b/old.go",
                        "gen/a/x.go",
                        "gen/bb/x.go",
                        "gen/b",
                        "../gen/b/out.go",
                        "/gen/b/abs.go",
                        "gen/b/old.go",
                    ],
                ),
                record("gen/a", &["gen/b/old.go", "gen/a/in/old.go"]),
                record(".", &["was.go", "../out.go", "/abs.go", ".."]),
                record("gen/none", &[]),
            ],
            then: then(|got: &Got<Changes>| {
                let got = value(got);
                let stale: Vec<(&str, &str)> = got
                    .stale
                    .iter()
                    .map(|one| (one.path.as_str(), one.dir.as_str()))
                    .collect();
                assert_eq!(
                    stale,
                    [
                        ("gen/b/old.go", "gen/b"),
                        ("gen/a/in/old.go", "gen/a"),
                        ("was.go", "."),
                        ("gen/none/.hozoc-outputs.json", "gen/none"),
                    ]
                );
                assert_eq!(got.removed, ["gen/b/old.go", "gen/a/in/old.go", "was.go"]);
                assert_eq!(
                    got.written,
                    ["gen/a/x.go", "gen/b/in/y.go", "gen/b/z.go", "top.go"]
                );
                let files: Vec<(&str, &str)> = got
                    .files
                    .iter()
                    .map(|one| (one.path.as_str(), one.content.as_str()))
                    .collect();
                assert_eq!(
                    files,
                    [
                        ("gen/a/x.go", "gen/a/x.go の中身"),
                        ("gen/b/in/y.go", "gen/b/in/y.go の中身"),
                        ("gen/b/z.go", "gen/b/z.go の中身"),
                        ("top.go", "top.go の中身"),
                        (
                            "gen/b/.hozoc-outputs.json",
                            "[\n  \"gen/b/in/y.go\",\n  \"gen/b/z.go\"\n]\n"
                        ),
                        ("gen/a/.hozoc-outputs.json", "[\n  \"gen/a/x.go\"\n]\n"),
                        (".hozoc-outputs.json", "[\n  \"top.go\"\n]\n"),
                    ]
                );
            }),
        }
    }
}

/// 葉 `lsp` も動く実装。通信は、閉じている。
fn leaf_cli() -> Cli {
    Cli::serving(
        std::path::Path::new("/work"),
        hozoc::Tools::offline(hozoc::Workers {
            analyzer: Rc::new(hozo_analyzer::ops()),
            linter: Rc::new(hozo_lint::ops()),
            host: Rc::new(HozoPluginHostOpsFake::default()),
        }),
    )
}

#[test]
fn leaves() {
    run_leaves(&leaf_cli(), &Cases);
}

struct Examples;

fn ended(diagnostics: Vec<Diagnostic>, no_emit: bool) -> Ended {
    Ended {
        diagnostics,
        config: Some(SourceFile {
            path: "hozo.toml".to_string(),
            content: String::new(),
        }),
        unknown: vec![],
        no_emit,
        dry_run: false,
    }
}

impl VerdictExamples for Examples {
    fn misconfigured(&self) -> Ended {
        let found = vec![
            error("RES_REQ1", Some("a.hozo"), Some((1, 1))),
            error("CFG_REQ4", Some("hozo.toml"), None),
        ];
        ended(found, false)
    }

    fn failed(&self) -> Ended {
        let found = vec![
            warning("WIRE_REQ18"),
            error("RES_REQ1", Some("a.hozo"), Some((1, 1))),
        ];
        ended(found, false)
    }

    fn unconfigured(&self) -> Ended {
        Ended {
            config: None,
            unknown: strings(&["x"]),
            ..ended(vec![warning("WIRE_REQ18")], false)
        }
    }

    fn unknown(&self) -> Ended {
        Ended {
            unknown: strings(&["x"]),
            dry_run: true,
            ..ended(vec![warning("WIRE_REQ18")], true)
        }
    }

    fn checked(&self) -> Ended {
        Ended {
            dry_run: true,
            ..ended(vec![warning("WIRE_REQ18")], true)
        }
    }

    fn previewed(&self) -> Ended {
        Ended {
            dry_run: true,
            ..ended(vec![warning("WIRE_REQ18")], false)
        }
    }

    fn emitted(&self) -> Ended {
        ended(vec![warning("WIRE_REQ18")], false)
    }
}

impl ChecksExamples for Examples {
    fn broken(&self) -> Vec<Diagnostic> {
        vec![
            warning("WIRE_REQ18"),
            error("RES_REQ1", Some("a.hozo"), Some((1, 1))),
        ]
    }

    fn sound(&self) -> Vec<Diagnostic> {
        vec![warning("WIRE_REQ18")]
    }
}

#[test]
fn checks() {
    run_checks(&Cli::default(), &Examples);
}

impl AnalysisExamples for Examples {
    fn misconfigured(&self) -> Vec<Diagnostic> {
        vec![
            error("TESTS_REQ2", Some("gen/a_test.go"), None),
            error("RES_REQ1", Some("a.hozo"), Some((1, 1))),
            error("MAN_REQ3", Some("plugins/go/hozo-plugin.toml"), None),
        ]
    }

    fn failed(&self) -> Vec<Diagnostic> {
        vec![
            error("TESTS_REQ3", Some("cover.out"), None),
            warning("CFG_REQ1"),
            error("RES_REQ1", Some("a.hozo"), Some((1, 1))),
        ]
    }

    fn unusable(&self) -> Vec<Diagnostic> {
        vec![
            error("TESTS_REQ1", Some("gen/a_test.go"), Some((3, 1))),
            error("TESTS_REQ2", Some("gen/a_test.go"), None),
        ]
    }

    fn not_run(&self) -> Vec<Diagnostic> {
        vec![
            warning("TESTS_REQ3"),
            error("TESTS_REQ1", Some("gen/a_test.go"), Some((3, 1))),
        ]
    }

    fn ran(&self) -> Vec<Diagnostic> {
        vec![warning("TESTS_REQ1"), warning("RES_REQ1")]
    }
}

#[test]
fn analysis() {
    run_analysis(&Cli::default(), &Examples);
}

/// `TESTS_REQ3` の error も、突き合わせられない終わり方。
#[test]
fn analysis_counts_unreadable_coverage_as_unusable() {
    let found = vec![
        error("TESTS_REQ1", Some("gen/a_test.go"), Some((3, 1))),
        error("TESTS_REQ3", Some("cover.out"), None),
    ];
    assert!(matches!(
        classify_analysis(&Cli::default(), &found).unwrap(),
        Analysis::Unusable
    ));
}

/// error のある終わり方は、`--no-emit` に依らない。
#[test]
fn verdict_of_errors_ignores_no_emit() {
    let examples: [fn(&Examples) -> Ended; 2] =
        [VerdictExamples::misconfigured, VerdictExamples::failed];
    for example in examples {
        let found = example(&Examples).diagnostics;
        let with = classify_verdict(&Cli::default(), &ended(found.clone(), true)).unwrap();
        let without = classify_verdict(&Cli::default(), &ended(found, false)).unwrap();
        assert_eq!(format!("{with:?}"), format!("{without:?}"));
    }
}

#[test]
fn verdict() {
    run_verdict(&Cli::default(), &Examples);
}

fn judged(found: &[Diagnostic]) -> Verdict {
    classify_verdict(&Cli::default(), &ended(found.to_vec(), true)).unwrap()
}

/// 述語 `unknown` は、error の診断があれば、当たらない。
#[test]
fn verdict_unknown_needs_no_errors() {
    let spec = error("RES_REQ1", Some("a.hozo"), Some((1, 1)));
    let found = Ended {
        unknown: strings(&["x"]),
        ..ended(vec![spec], false)
    };
    assert!(!hozoc::generated::VerdictCases::unknown(&Cli::default(), &found).unwrap());
}

/// warning の診断は、コードが `CFG_REQ` でも、誤りに数えない。
#[test]
fn verdict_ignores_warnings() {
    assert!(matches!(judged(&[]), Verdict::Checked));
    assert!(matches!(judged(&[warning("CFG_REQ6")]), Verdict::Checked));
    let spec = error("RES_REQ1", Some("a.hozo"), Some((1, 1)));
    assert!(matches!(
        judged(&[warning("CFG_REQ6"), spec]),
        Verdict::Failed
    ));
}

/// コードが `MAN_REQ` で始まる error も、`CFG_REQ9` の error も、設定の誤り。
#[test]
fn verdict_counts_manifest_errors_as_misconfigured() {
    for code in ["MAN_REQ3", "CFG_REQ9"] {
        let found = error(code, Some("plugins/http/hozo-plugin.toml"), None);
        assert!(matches!(judged(&[found]), Verdict::Misconfigured), "{code}");
    }
}

/// 同じファイルの中は、位置なし、始まり、エラーコード、メッセージの順。エラーコードと、メッセージは、バイトの辞書順。
#[test]
fn in_order_within_a_file() {
    let at = |start, code: &str, message: &str| {
        diagnostic(Severity::Error, code, message, Some("a.hozo"), start)
    };
    let spec = vec![
        at(Some((1, 1)), "SYN_REQ2", "a"),
        at(Some((1, 1)), "SYN_REQ10", "b"),
        at(Some((1, 1)), "SYN_REQ10", "a"),
        at(Some((1, 2)), "DOC_REQ1", "a"),
        at(None, "WIRE_REQ1", "z"),
    ];
    let got = Cli::default().in_order(&vec![], &vec![], &spec).unwrap();
    let file = Some("a.hozo");
    let want = vec![
        (file, None, "WIRE_REQ1", "z"),
        (file, Some((1, 1)), "SYN_REQ10", "a"),
        (file, Some((1, 1)), "SYN_REQ10", "b"),
        (file, Some((1, 1)), "SYN_REQ2", "a"),
        (file, Some((1, 2)), "DOC_REQ1", "a"),
    ];
    assert_eq!(keys(&got), want);
}

/// 順の鍵が同じなら、渡した順（設定、語彙、仕様）: 重さと、終わりの位置は、順に関わらない。
#[test]
fn in_order_keeps_the_given_order_for_equal_keys() {
    let ending = |severity, line| Diagnostic {
        range: Some(Range {
            start: Position { line: 1, col: 1 },
            end: Position { line, col: 1 },
        }),
        ..diagnostic(severity, "X_REQ1", "m", Some("a.hozo"), None)
    };
    let config = vec![ending(Severity::Warning, 9)];
    let plugins = vec![ending(Severity::Error, 5)];
    let spec = vec![ending(Severity::Warning, 1), ending(Severity::Error, 7)];
    let got = Cli::default().in_order(&config, &plugins, &spec).unwrap();
    let ends: Vec<i64> = got
        .iter()
        .map(|each| each.range.as_ref().unwrap().end.line)
        .collect();
    assert_eq!(ends, vec![9, 5, 1, 7]);
}

#[test]
fn search_dirs_without_a_config_file_is_empty() {
    let configured = Loaded {
        plugin_dirs: strings(&["plugins"]),
        ..loaded()
    };
    let got = Cli::default().search_dirs(&None, &configured, &joined(&["/first"]));
    assert_eq!(got.unwrap(), Vec::<String>::new());
}

#[test]
fn search_dirs_without_plugin_path_is_plugin_dirs() {
    let configured = Loaded {
        plugin_dirs: strings(&["plugins"]),
        ..loaded()
    };
    let file = Some(source("hozo.toml", ""));
    let got = Cli::default().search_dirs(&file, &configured, &None);
    assert_eq!(got.unwrap(), strings(&["plugins"]));
    let got = Cli::default().search_dirs(&file, &configured, &Some(String::new()));
    assert_eq!(got.unwrap(), strings(&["plugins"]));
}

#[test]
fn merged_of_nothing_is_empty() {
    assert_eq!(Cli::default().merged(&vec![], &vec![]).unwrap(), vec![]);
}

/// `Reach.projects` の、直接の相手の後ろは、読む側に近い順。同じ近さなら、たどった順。読む側のプロジェクトも、届けば、入る。
#[test]
fn reached_lists_projects_nearest_first() {
    let opening = |projects: &[&str]| Opening {
        loaded: reading(projects),
        files: vec![],
        diagnostics: vec![],
    };
    let calls = Roads {
        located: vec![
            ((".", "a"), located("a", true)),
            ((".", "b"), located("b", true)),
            (("a", "x"), located("a/x", true)),
            (("b", "y"), located("b/y", true)),
            (("b", ".."), located(".", true)),
            (("a/x", "deep"), located("a/x/deep", false)),
        ],
        openings: vec![
            ("a", opening(&["x"])),
            ("b", opening(&["y", ".."])),
            ("a/x", opening(&["deep"])),
            ("b/y", opening(&[])),
            (".", opening(&["a"])),
        ],
        ..Roads::default()
    };
    let got = Cli::default()
        .reached(&calls, &reading(&["a", "b"]))
        .unwrap();
    let dirs: Vec<&str> = got.projects.iter().map(|each| each.dir.as_str()).collect();
    assert_eq!(dirs, vec!["a", "b", "a/x", "b/y", ".", "a/x/deep"]);
    assert_eq!(got.direct, strings(&["a", "b"]));
}

#[test]
fn reached_without_projects_is_empty() {
    let calls = Roads::default();
    let want = Reach {
        own: ".".to_string(),
        direct: vec![],
        projects: vec![],
    };
    assert_eq!(Cli::default().reached(&calls, &reading(&[])).unwrap(), want);
}

fn matching(patterns: &[&str]) -> Vec<String> {
    Cli::default()
        .scoped_paths(&specs(), &strings(patterns))
        .unwrap()
}

#[test]
fn scoped_paths_without_patterns_is_every_file() {
    assert_eq!(matching(&[]), paths(&specs()));
}

/// `*` は、`/` を越えない。
#[test]
fn scoped_paths_star_stays_in_a_directory() {
    assert_eq!(matching(&["spec/*"]), vec!["spec/a.hozo"]);
    assert_eq!(matching(&["*.hozo"]), Vec::<String>::new());
}

#[test]
fn scoped_paths_folds_the_pattern() {
    for pattern in ["./spec/*.hozo", "spec//*.hozo", "other/../spec/*.hozo"] {
        assert_eq!(matching(&[pattern]), vec!["spec/a.hozo"], "{pattern}");
    }
}

/// `/` で始まる glob、畳むと空になる glob、glob として読めない綴りは、どのファイルにも合わない。同じ並びの、ほかの glob は、合う。
#[test]
fn scoped_paths_ignores_patterns_that_match_nothing() {
    for pattern in ["/spec/*.hozo", "spec/..", ".", "spec/[a.hozo"] {
        assert_eq!(matching(&[pattern]), Vec::<String>::new(), "{pattern}");
        assert_eq!(
            matching(&[pattern, "other/*"]),
            vec!["other/c.hozo"],
            "{pattern}"
        );
    }
}

#[test]
fn declared_in_of_an_empty_program_is_empty() {
    let analysis = hozo_analyzer::ops().analyze(&vec![], &vec![], &vec![]);
    let got = Cli::default()
        .declared_in(&analysis.unwrap().program, &vec![])
        .unwrap();
    assert_eq!(got, vec![]);
}

/// 契約の名前空間と、その下の名前空間の宣言は、入れない。名前が、契約の名前で始まるだけの名前空間は、入れる。
#[test]
fn declared_in_leaves_out_contract_namespaces() {
    let text = "namespace a {\n  model M { x: int; }\n  namespace c {\n    model M { x: int; }\n    namespace d {\n      model M { x: int; }\n    }\n  }\n  namespace cx {\n    model M { x: int; }\n  }\n}\n";
    let analysis = hozo_analyzer::ops().analyze(&vec![source("a.hozo", text)], &vec![], &vec![]);
    let contracts = strings(&["b", "a.c"]);
    let got = Cli::default()
        .declared_in(&analysis.unwrap().program, &contracts)
        .unwrap();
    let names: Vec<&str> = got.iter().map(|one| one.namespace.as_str()).collect();
    assert_eq!(names, ["a", "a.cx"]);
}

/// 返すのは、`hozo.toml` があり、設定にも単位にも error の診断がなく、置き場のある持ち主を、`chosen` に最初に出た順。
#[test]
fn owners_are_the_housed_plugins_in_chosen_order() {
    let calls = Owners {
        configured: vec!["late", "misloaded", "misconfigured", "homeless", "early"],
        misloaded: vec!["misloaded"],
        misconfigured: vec!["misconfigured"],
        homeless: vec!["homeless"],
        ..Owners::default()
    };
    let chosen = vec![
        vocabulary("early", "a.hozo"),
        vocabulary("bare", "a.hozo"),
        vocabulary("misloaded", "a.hozo"),
        vocabulary("misconfigured", "a.hozo"),
        vocabulary("homeless", "a.hozo"),
        vocabulary("late", "a.hozo"),
        vocabulary("early", "b.hozo"),
    ];
    let got = Cli::default()
        .owners(&calls, &chosen, &vec![], &None)
        .unwrap();
    assert_eq!(got, vec![abroad("early"), abroad("late")]);
}

#[test]
fn owners_without_plugin_path_searches_only_the_owner_dirs() {
    let seen = Rc::new(RefCell::new(Seen::default()));
    let calls = Owners {
        configured: vec!["http"],
        seen: seen.clone(),
        ..Owners::default()
    };
    let chosen = vec![vocabulary("http", "http.hozo")];
    Cli::default()
        .owners(&calls, &chosen, &vec![], &None)
        .unwrap();
    assert_eq!(seen.borrow().dirs, vec![strings(&["plugins/http/deps"])]);
}

#[test]
fn with_vocabulary_without_vocabulary_changes_nothing() {
    let given = vec![Scoped {
        target: target(1, "a"),
        files: strings(&["spec/a.hozo"]),
    }];
    assert_eq!(
        Cli::default().with_vocabulary(&given, &vec![]).unwrap(),
        given
    );
}

/// 絶対パスのディレクトリの持ち主の、`out` と `dir` は、絶対パスのまま。
#[test]
fn owner_configs_of_an_absolute_owner_stay_absolute() {
    let calls = Owners {
        configured: vec!["late"],
        ..Owners::default()
    };
    let chosen = vec![VocabularyFile {
        location: "/ext/late/v.hozo".to_string(),
        path: "hozo:plugin/late/v.hozo".to_string(),
        manifest: "/ext/late/hozo-plugin.toml".to_string(),
    }];
    let got = Cli::default()
        .owner_configs(&calls, &chosen, &vec![], &None)
        .unwrap();
    assert_eq!(got[0].dir, "/ext/late");
    let config = &got[0].namespaces.0["late"][0];
    assert_eq!(
        (config.out.as_str(), config.dir.as_str()),
        ("/ext/late/gen", "/ext/late/gen/1/late")
    );
}
