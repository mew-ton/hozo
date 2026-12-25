//! コマンドライン `hozoc` の、葉と分類の、単体テスト。
//!
//! 生成した口（`hozoc::generated::testkit`）の、葉ごとのケース（`LeafCases`）と、分類の例（`VerdictExamples`）を実装する。
//! 期待する値は、葉と型の説明から、手で書く。口の例のほかの入力は、葉ごとのテストに置く。

use std::cell::RefCell;
use std::rc::Rc;

use hozo_common::generated::{Diagnostic, Position, Range, Severity, SourceFile};
use hozo_config::generated::{
    Abroad, Declared, Home, Imported, Loaded, Opened, Reach, Scoped, Target, Unit, Units, Used,
    VocabularyFile,
};
use hozo_runtime::Error;
use hozoc::generated::testkit::*;
use hozoc::generated::{
    classify_verdict, Leaves, Located, Opening, OwnersCalls, ReachedCalls, Verdict,
};
use hozoc::{ByErrors, Pure};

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
            options: vec![],
            scope: vec![],
        },
        unsupported: vec![],
        base: Some("go".to_string()),
    }
}

/// 読む語彙のファイル: プラグイン `plugin`（`plugins/<plugin>/`）が配る `name`。
fn vocabulary(plugin: &str, name: &str) -> VocabularyFile {
    VocabularyFile {
        location: format!("hozo:plugin/{plugin}/{name}"),
        path: format!("plugins/{plugin}/{name}"),
        manifest: format!("plugins/{plugin}/hozo-plugin.toml"),
    }
}

fn paths(files: &[SourceFile]) -> Vec<&str> {
    files.iter().map(|file| file.path.as_str()).collect()
}

/// 葉 `reached` が呼ぶ相手のにせもの。
struct Roads {
    /// 「起点のディレクトリ、書いた綴り」ごとの、たどった先
    located: Vec<((&'static str, &'static str), Located)>,
    /// ディレクトリごとの、開いた結果
    openings: Vec<(&'static str, Opening)>,
    /// `opened` に渡ったディレクトリ。呼んだ順
    opened: Rc<RefCell<Vec<String>>>,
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

    fn opened(&self, dir: &String, file: &SourceFile) -> Got<Opening> {
        assert_eq!(file.path, format!("{dir}/hozo.toml"));
        self.opened.borrow_mut().push(dir.clone());
        let found = self.openings.iter().find(|(at, _)| at == dir);
        Ok(found
            .unwrap_or_else(|| panic!("nothing to open at {dir}"))
            .1
            .clone())
    }
}

fn located(dir: &str, configured: bool) -> Located {
    Located {
        dir: dir.to_string(),
        file: configured.then(|| source(&format!("{dir}/hozo.toml"), "")),
    }
}

/// 葉 `owners` が呼ぶ相手のにせもの。持ち主の設定のファイルの中身が、その持ち主の名前。
#[derive(Default)]
struct Owners {
    /// `hozo.toml` を持つプラグインのディレクトリ
    configured: Vec<&'static str>,
    /// `load` が error の診断を返す持ち主
    misloaded: Vec<&'static str>,
    /// `units` が error の診断を返す持ち主
    misconfigured: Vec<&'static str>,
    /// `homes` が置き場を返さない持ち主
    homeless: Vec<&'static str>,
    seen: Rc<RefCell<Seen>>,
}

/// にせもの `Owners` に渡ったもの。呼んだ順。
#[derive(Default)]
struct Seen {
    /// `manifest_files` に渡った、探すディレクトリ
    dirs: Vec<Vec<String>>,
    /// `units` に渡った設定の `plugin_dirs` と、マニフェストのパス
    units: Vec<(Vec<String>, Vec<String>)>,
    /// `homes` に渡った、単位ごとの対象のファイルと、宣言
    homes: Vec<(Vec<Scoped>, Vec<Declared>)>,
}

/// 持ち主 `owner` の `plugin_dirs`。
const OWNER_DIRS: &[&str] = &["deps"];

impl OwnersCalls for Owners {
    fn config_at(&self, dir: &String) -> Got<Option<SourceFile>> {
        let name = dir.strip_prefix("plugins/").unwrap();
        let found = self.configured.contains(&name);
        Ok(found.then(|| source(&format!("{dir}/hozo.toml"), name)))
    }

    fn manifest_files(&self, dirs: &Vec<String>) -> Got<Vec<SourceFile>> {
        self.seen.borrow_mut().dirs.push(dirs.clone());
        Ok(vec![source("found/hozo-plugin.toml", "")])
    }

    fn load(&self, file: &Option<SourceFile>) -> Got<Loaded> {
        let owner = file.as_ref().unwrap().content.clone();
        let broken = self.misloaded.contains(&owner.as_str());
        Ok(Loaded {
            plugin_dirs: strings(OWNER_DIRS),
            options: vec![owner],
            diagnostics: if broken {
                vec![error("CFG_REQ4", None, None)]
            } else {
                vec![warning("CFG_REQ6")]
            },
            ..loaded()
        })
    }

    fn units(&self, loaded: &Loaded, manifests: &Vec<SourceFile>) -> Got<Units> {
        let owner = loaded.options[0].as_str();
        let found = manifests.iter().map(|file| file.path.clone()).collect();
        let mut seen = self.seen.borrow_mut();
        seen.units.push((loaded.plugin_dirs.clone(), found));
        Ok(Units {
            targets: vec![target(1, owner), target(2, &format!("{owner}.sub"))],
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
            config: vec![error("CFG_REQ4", Some("hozo.toml"), None)],
            plugins: vec![error("CFG_REQ20", None, None)],
            spec: vec![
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
            listed: vec![source("spec/b.hozo", "b"), source("spec/a.hozo", "a")],
            imported: vec![
                Imported {
                    pattern: "api/*.yaml".to_string(),
                    files: vec![source("spec/c.hozo", "c"), source("spec/a.hozo", "a")],
                },
                Imported {
                    pattern: "none/*.yaml".to_string(),
                    files: vec![],
                },
            ],
            then: then(|got| {
                let want = vec![
                    source("spec/a.hozo", "a"),
                    source("spec/b.hozo", "b"),
                    source("spec/c.hozo", "c"),
                ];
                assert_eq!(value(got), &want);
            }),
        }
    }
}

/// 口の例の、たどる道: 読む側は、`near`（綴り二つ）と、設定のない `bare` を読み、`near` は、`far` と `bare` を読む。
fn roads(opened: Rc<RefCell<Vec<String>>>) -> Roads {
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
        opened,
    }
}

impl ReachedCases for Cases {
    fn ok(&self) -> ReachedCase {
        let opened = Rc::new(RefCell::new(Vec::new()));
        let calls = roads(opened.clone());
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
                assert_eq!(*opened.borrow(), strings(&["../near", "../far"]));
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

/// 別の名前空間の宣言を使う宣言（`Cart`、`total`）と、使わない宣言（`Item`、`marked`、`count`）。
const DECLARING: &str = "namespace catalog {
  export model Item {
    name: string;
  }
  export decorator marked(name: string) for model;
}
namespace shop {
  export model Cart {
    items: catalog.Item[];
  }
  fn count(cart: Cart): int;
}
namespace shop.pricing {
  fn total(cart: shop.Cart, extra: catalog.Item): int;
}
";

impl DeclaredInCases for Cases {
    fn ok(&self) -> DeclaredInCase {
        let files = vec![source("spec/shop.hozo", DECLARING)];
        let analysis = hozo_analyzer::ops().analyze(&files, &vec![], &vec![]);
        let analysis = analysis.unwrap();
        assert_eq!(analysis.diagnostics, vec![]);
        DeclaredInCase {
            program: analysis.program,
            then: then(|got| {
                let used = |namespace: &str, decl: &str| Used {
                    decl: format!("{namespace}.{decl}"),
                    namespace: namespace.to_string(),
                    project: None,
                };
                let entry = |namespace: &str, op: bool, uses: Vec<Used>| Declared {
                    namespace: namespace.to_string(),
                    file: "spec/shop.hozo".to_string(),
                    op,
                    uses,
                };
                let want = vec![
                    entry("catalog", false, vec![]),
                    entry("catalog", false, vec![]),
                    entry("shop", false, vec![used("catalog", "Item")]),
                    entry("shop", true, vec![]),
                    entry(
                        "shop.pricing",
                        true,
                        vec![used("shop", "Cart"), used("catalog", "Item")],
                    ),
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
        let declared = vec![declared("http", "plugins/http/http.hozo")];
        OwnersCase {
            calls: Box::new(calls),
            chosen,
            declared: declared.clone(),
            plugin_path: joined(&["/first", "/second"]),
            then: then(move |got| {
                assert_eq!(value(got), &vec![abroad("http")]);
                let seen = seen.borrow();
                let dirs = strings(&["plugins/http/deps", "/first", "/second"]);
                assert_eq!(seen.dirs, vec![dirs]);
                let units = (
                    strings(&["plugins/http/deps"]),
                    strings(&["found/hozo-plugin.toml"]),
                );
                assert_eq!(seen.units, vec![units]);
                let files = strings(&["plugins/http/http.hozo", "plugins/http/status.hozo"]);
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
                assert_eq!(seen.homes, vec![(scoped, declared.clone())]);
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
                let vocabulary = ["plugins/http/http.hozo", "plugins/db/db.hozo"];
                let want = vec![
                    scoped(1, "a", &[&["spec/a.hozo"], &vocabulary[..]].concat()),
                    scoped(2, "b", &vocabulary),
                ];
                assert_eq!(value(got), &want);
            }),
        }
    }
}

impl LeafCases for Cases {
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

#[test]
fn leaves() {
    run_leaves(&Pure, &Cases);
}

struct Examples;

impl VerdictExamples for Examples {
    fn misconfigured(&self) -> Vec<Diagnostic> {
        vec![
            error("RES_REQ1", Some("a.hozo"), Some((1, 1))),
            error("CFG_REQ4", Some("hozo.toml"), None),
        ]
    }

    fn failed(&self) -> Vec<Diagnostic> {
        vec![
            warning("WIRE_REQ18"),
            error("RES_REQ1", Some("a.hozo"), Some((1, 1))),
        ]
    }

    fn passed(&self) -> Vec<Diagnostic> {
        vec![warning("WIRE_REQ18")]
    }
}

#[test]
fn verdict() {
    run_verdict(&ByErrors, &Examples);
}

fn judged(found: &[Diagnostic]) -> Verdict {
    classify_verdict(&ByErrors, &found.to_vec()).unwrap()
}

/// 設定の誤りに数えるのは、error の診断だけ。コードは、`CFG_REQ` でも `MAN_REQ` でも。
#[test]
fn verdict_counts_only_errors() {
    let manifest = error("MAN_REQ3", Some("plugins/http/hozo-plugin.toml"), None);
    assert!(matches!(judged(&[manifest]), Verdict::Misconfigured));
    assert!(matches!(judged(&[]), Verdict::Passed));
    assert!(matches!(judged(&[warning("CFG_REQ6")]), Verdict::Passed));
    let spec = error("RES_REQ1", Some("a.hozo"), Some((1, 1)));
    assert!(matches!(
        judged(&[warning("CFG_REQ6"), spec]),
        Verdict::Failed
    ));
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
    let got = Pure.in_order(&vec![], &vec![], &spec).unwrap();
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
    let got = Pure.in_order(&config, &plugins, &spec).unwrap();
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
    let got = Pure.search_dirs(&None, &configured, &joined(&["/first"]));
    assert_eq!(got.unwrap(), Vec::<String>::new());
}

#[test]
fn search_dirs_without_plugin_path_is_plugin_dirs() {
    let configured = Loaded {
        plugin_dirs: strings(&["plugins"]),
        ..loaded()
    };
    let file = Some(source("hozo.toml", ""));
    let got = Pure.search_dirs(&file, &configured, &None);
    assert_eq!(got.unwrap(), strings(&["plugins"]));
    let got = Pure.search_dirs(&file, &configured, &Some(String::new()));
    assert_eq!(got.unwrap(), strings(&["plugins"]));
}

#[test]
fn merged_of_nothing_is_empty() {
    assert_eq!(Pure.merged(&vec![], &vec![]).unwrap(), vec![]);
}

/// 読む側のディレクトリへ戻る道は、たどった先として数えるが、読む側を、別のプロジェクトとしては、開かない道だけを、ここでは確かめる:
/// 直接の相手が、同じ近さなら、たどった順。
#[test]
fn reached_lists_projects_nearest_first() {
    let opened = Rc::new(RefCell::new(Vec::new()));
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
            (("a/x", "deep"), located("a/x/deep", false)),
        ],
        openings: vec![
            ("a", opening(&["x"])),
            ("b", opening(&["y"])),
            ("a/x", opening(&["deep"])),
            ("b/y", opening(&[])),
        ],
        opened,
    };
    let got = Pure.reached(&calls, &reading(&["a", "b"])).unwrap();
    let dirs: Vec<&str> = got.projects.iter().map(|each| each.dir.as_str()).collect();
    assert_eq!(dirs, vec!["a", "b", "a/x", "b/y", "a/x/deep"]);
    assert_eq!(got.direct, strings(&["a", "b"]));
}

#[test]
fn reached_without_projects_is_empty() {
    let calls = Roads {
        located: vec![],
        openings: vec![],
        opened: Rc::new(RefCell::new(Vec::new())),
    };
    let want = Reach {
        own: ".".to_string(),
        direct: vec![],
        projects: vec![],
    };
    assert_eq!(Pure.reached(&calls, &reading(&[])).unwrap(), want);
}

fn scoped(patterns: &[&str]) -> Vec<String> {
    Pure.scoped_paths(&specs(), &strings(patterns)).unwrap()
}

#[test]
fn scoped_paths_without_patterns_is_every_file() {
    assert_eq!(scoped(&[]), paths(&specs()));
}

/// `*` は、`/` を越えない。`**` は、越える。
#[test]
fn scoped_paths_star_stays_in_a_directory() {
    assert_eq!(scoped(&["spec/*"]), vec!["spec/a.hozo"]);
    assert_eq!(scoped(&["*.hozo"]), Vec::<String>::new());
    assert_eq!(
        scoped(&["spec/**/*.hozo"]),
        vec!["spec/a.hozo", "spec/sub/b.hozo"]
    );
}

#[test]
fn scoped_paths_folds_the_pattern() {
    for pattern in ["./spec/*.hozo", "spec//*.hozo", "other/../spec/*.hozo"] {
        assert_eq!(scoped(&[pattern]), vec!["spec/a.hozo"], "{pattern}");
    }
}

/// `/` で始まる glob、畳むと空になる glob、glob として読めない綴りは、どのファイルにも合わない。ほかの glob は、合う。
#[test]
fn scoped_paths_ignores_patterns_that_match_nothing() {
    for pattern in ["/spec/*.hozo", "spec/..", ".", "spec/[a.hozo"] {
        assert_eq!(scoped(&[pattern]), Vec::<String>::new(), "{pattern}");
        assert_eq!(
            scoped(&[pattern, "other/*"]),
            vec!["other/c.hozo"],
            "{pattern}"
        );
    }
}

#[test]
fn declared_in_of_an_empty_program_is_empty() {
    let analysis = hozo_analyzer::ops().analyze(&vec![], &vec![], &vec![]);
    let got = Pure.declared_in(&analysis.unwrap().program).unwrap();
    assert_eq!(got, vec![]);
}

/// 持ち主にならないもの: `hozo.toml` のないプラグイン、設定か単位に error の診断のある持ち主、置き場のない持ち主。
/// 残りは、`chosen` に最初に出た順。
#[test]
fn owners_skips_plugins_without_homes() {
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
    let got = Pure.owners(&calls, &chosen, &vec![], &None).unwrap();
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
    Pure.owners(&calls, &chosen, &vec![], &None).unwrap();
    assert_eq!(seen.borrow().dirs, vec![strings(&["plugins/http/deps"])]);
}

#[test]
fn with_vocabulary_without_vocabulary_changes_nothing() {
    let given = vec![Scoped {
        target: target(1, "a"),
        files: strings(&["spec/a.hozo"]),
    }];
    assert_eq!(Pure.with_vocabulary(&given, &vec![]).unwrap(), given);
}
