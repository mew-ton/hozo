//! 規則のテスト: 規則ごとのテストの例（`apps/lint/tests/rules/<規則のディレクトリ>/`）を、例ごとに、一時のディレクトリに
//! プロジェクトとして組み、そこを作業ディレクトリにして、`build --no-emit` を、`hozoc::run` で走らせる。IR 生成と、
//! リンターは、本物を渡す。
//!
//! - 例の集め方、例の設定、プラグインの置き場、`.hozo` の注釈の読み方は、IR 生成のクレートのテストのモジュール `examples`。
//! - プロジェクトは、例のファイル（ディレクトリの例は、その中のすべて）、例の設定（`hozo.toml`）、`plugins/<名前>/`
//!   （`examples::plugin_roots`）。
//! - 表示した診断を、例の注釈と、「ファイル、行、重さ、エラーコード」の組の並びで、件数も含めて比べる。
//! - 終了コードが、表示した診断から決まる値（CLI_REQ12）と同じことも、確かめる。
//! - まだ通らない例の一覧は、`PENDING`。

use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

#[path = "../../apps/analyzer/tests/examples/mod.rs"]
#[allow(dead_code)]
mod examples;

use examples::{
    annotation, annotations, names_in, plugin_roots, rules_dir, Found, Target, CONFIG, PLUGINS,
    VOCABULARY_PLUGINS,
};

/// プラグインのマニフェストの名前。
const MANIFEST: &str = "hozo-plugin.toml";

/// まだ通らない例（`Sample.label`）: 注釈のうち、設定の規則（`CFG_REQ*`）の診断だけが、出ない。
const PENDING: &[&str] = &[
    "CFG_REQ10/ng_1",
    "CFG_REQ10/ng_2",
    "CFG_REQ11/ng_1",
    "CFG_REQ12/ng_1",
    "CFG_REQ12/ng_2",
    "CFG_REQ13/ng_1",
    "CFG_REQ13/ng_2",
    "CFG_REQ14/ng_1",
    "CFG_REQ14/ng_2",
    "CFG_REQ15/ng_1",
    "CFG_REQ15/ng_2",
    "CFG_REQ15/ng_3",
    "CFG_REQ15/ng_4",
    "CFG_REQ16/ng_1",
    "CFG_REQ17/ng_1",
    "CFG_REQ17/ng_2",
    "CFG_REQ18/ng_1",
    "CFG_REQ19/ng_1",
    "CFG_REQ19/ng_2",
    "CFG_REQ2/ng_1",
    "CFG_REQ2/ng_2",
    "CFG_REQ21/ng_1",
    "CFG_REQ3/ng_1",
    "CFG_REQ3/ng_4",
    "CFG_REQ3/ng_5",
    "CFG_REQ3/ng_6",
    "CFG_REQ3/ng_7",
    "CFG_REQ3/ng_8",
    "CFG_REQ4/ng_1",
    "CFG_REQ5/ng_1",
    "CFG_REQ5/ng_2",
    "CFG_REQ5/ng_3",
    "CFG_REQ7/ng_1",
    "CFG_REQ7/ng_2",
    "CFG_REQ8/ng_1",
    "CFG_REQ9/ng_1",
    "NS_REQ6/ng_7",
    "RES_REQ8/ng_1",
];

/// 例一つ。
struct Sample {
    /// `<規則のディレクトリの名前>/<例の名前>`。例の名前は、ファイルの例なら、`.hozo` を除いたもの
    label: String,
    /// 規則のディレクトリの名前（`DOC_REQ1.external` のように、エラーコードの後ろに、補足が付くものもある）
    rule: String,
    /// 規則のディレクトリの直下の、例のファイルか、ディレクトリの名前
    entry: String,
    /// 例の設定の中身
    config: Option<String>,
}

/// 規則のディレクトリのすべての例。
fn samples() -> Vec<Sample> {
    let mut found = Vec::new();
    for rule in names_in(&rules_dir()) {
        if rule == PLUGINS || !rules_dir().join(&rule).is_dir() {
            continue;
        }
        for example in examples::examples(&rule) {
            found.push(Sample {
                label: format!("{rule}/{}", example.name.trim_end_matches(".hozo")),
                rule: rule.clone(),
                entry: example.name,
                config: example.config,
            });
        }
    }
    found
}

/// 一時のプロジェクト。捨てるときに、消す。
struct Project {
    root: PathBuf,
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// `from` の下を、`to` の下に写す。
fn copy_tree(from: &Path, to: &Path) {
    for name in names_in(from) {
        let (source, target) = (from.join(&name), to.join(&name));
        if source.is_dir() {
            copy_tree(&source, &target);
        } else {
            fs::create_dir_all(to).unwrap();
            fs::copy(&source, &target).unwrap();
        }
    }
}

/// 例を、プロジェクトに組む。
fn project(sample: &Sample) -> Project {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let name = format!("rules-{}-{n}", std::process::id());
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let project = Project { root };
    let root = &project.root;
    let source = rules_dir().join(&sample.rule).join(&sample.entry);
    if source.is_dir() {
        copy_tree(&source, root);
    } else {
        fs::copy(&source, root.join(&sample.entry)).unwrap();
    }
    if let Some(config) = &sample.config {
        fs::write(root.join(CONFIG), config).unwrap();
    }
    for (plugin, from) in plugin_roots(&sample.rule) {
        let to = root.join(PLUGINS).join(&plugin);
        // リポジトリのプラグインのディレクトリは、プラグイン自身の仕様と、テストの `.hozo` も持つ。写すと、設定が
        // `plugin_dirs` を書かない例で、仕様のファイルとして読まれる。
        let shipped =
            VOCABULARY_PLUGINS.contains(&plugin.as_str()) && !from.starts_with(rules_dir());
        if !shipped {
            copy_tree(&from, &to);
            continue;
        }
        let manifest = fs::read_to_string(from.join(MANIFEST)).unwrap();
        let listed = manifest.split('"').filter(|part| part.ends_with(".hozo"));
        for file in std::iter::once(MANIFEST).chain(listed) {
            fs::create_dir_all(to.join(file).parent().unwrap()).unwrap();
            fs::copy(from.join(file), to.join(file)).unwrap();
        }
    }
    project
}

/// プロジェクトの注釈が言う、期待する組: `plugins/` の外の `.hozo` の注釈と、ルートの `hozo.toml` の注釈。
fn expected(root: &Path) -> Vec<Found> {
    fn walk(root: &Path, dir: &Path, found: &mut Vec<Found>) {
        for name in names_in(dir) {
            let path = dir.join(&name);
            let relative = path.strip_prefix(root).unwrap().to_str().unwrap();
            if path.is_dir() {
                if relative != PLUGINS {
                    walk(root, &path, found);
                }
            } else if name.ends_with(".hozo") {
                let content = fs::read_to_string(&path).unwrap();
                found.extend(annotations(relative, &content));
            }
        }
    }
    let mut found = Vec::new();
    walk(root, root, &mut found);
    if let Ok(config) = fs::read_to_string(root.join(CONFIG)) {
        found.extend(config_annotations(&config));
    }
    found.sort();
    found
}

/// `hozo.toml` の注釈（コメントの頭 `#` に続く `ERROR: A, B` か `WARN: A`）が言う、期待する組。行は、持たない。
fn config_annotations(content: &str) -> Vec<Found> {
    let mut found = Vec::new();
    for line in content.lines() {
        for (at, _) in line.match_indices('#') {
            let Some(read) = annotation(line[at + 1..].trim_start()) else {
                continue;
            };
            assert!(
                matches!(read.target, Target::Here),
                "hozo.toml の注釈は、行を指せない: {line}"
            );
            for code in read.codes {
                found.push((Some(CONFIG.to_string()), None, read.severity, code));
            }
        }
    }
    found
}

/// 表示した一行の、比べる組（`a.hozo:1:1: error[RES_REQ1]: …`、`hozo.toml: error[CFG_REQ3]: …`）。位置のない行は、
/// `: <重さ>[` の前のすべてが、ファイル。件数の行は、ない。
fn shown(line: &str) -> Option<Found> {
    let (at, severity) = ["error", "warning"]
        .into_iter()
        .filter_map(|severity| Some((line.find(&format!(": {severity}["))?, severity)))
        .min()?;
    let (place, rest) = (&line[..at], &line[at + severity.len() + 3..]);
    let (code, _) = rest.split_once("]: ")?;
    let mut parts = place.rsplitn(3, ':');
    let (col, row, file) = (parts.next(), parts.next(), parts.next());
    let at = match (file, row.and_then(|row| row.parse::<i64>().ok()), col) {
        (Some(file), Some(row), Some(col)) if col.parse::<i64>().is_ok() => {
            (Some(file.to_string()), Some(row))
        }
        _ => (Some(place.to_string()), None),
    };
    Some((at.0, at.1, severity, code.to_string()))
}

/// 例一つを走らせた結果の、期待と違う所。
struct Mismatch {
    /// 注釈にあって、表示にない組
    missing: Vec<Found>,
    /// 表示にあって、注釈にない組
    unexpected: Vec<Found>,
    /// 終了コードと、表示した診断から決まる値（CLI_REQ12）
    exit: (i32, i32),
    output: String,
}

impl Mismatch {
    fn none(&self) -> bool {
        self.missing.is_empty() && self.unexpected.is_empty() && self.exit.0 == self.exit.1
    }

    fn report(&self) -> String {
        format!(
            "  missing (annotated, not shown): {:?}\n  unexpected (shown, not annotated): {:?}\n  exit code: {}, want {}\n{}",
            self.missing, self.unexpected, self.exit.0, self.exit.1, self.output
        )
    }
}

/// `all` から、`taken` の組を、一つずつ除いた残り。
fn without(all: &[Found], taken: &[Found]) -> Vec<Found> {
    let mut rest = all.to_vec();
    for found in taken {
        if let Some(at) = rest.iter().position(|each| each == found) {
            rest.remove(at);
        }
    }
    rest
}

/// 例一つを走らせて、注釈と、終了コードの期待に比べる。
fn run(sample: &Sample) -> Mismatch {
    let project = project(sample);
    let want = expected(&project.root);
    let args = ["build".to_string(), "--no-emit".to_string()];
    let mut stdout: Vec<u8> = Vec::new();
    let mut stderr: Vec<u8> = Vec::new();
    let exit = hozoc::run(
        &project.root,
        Rc::new(hozo_analyzer::ops()),
        Rc::new(hozo_lint::ops()),
        &args,
        &mut stdout,
        &mut stderr,
    );
    let output = format!(
        "{}{}",
        String::from_utf8(stdout).unwrap(),
        String::from_utf8(stderr).unwrap()
    );
    let got: Vec<Found> = output.lines().filter_map(shown).collect();
    let errors = || got.iter().filter(|found| found.2 == "error");
    let misconfigured =
        errors().any(|found| found.3.starts_with("CFG_REQ") || found.3.starts_with("MAN_REQ"));
    let want_exit = match (misconfigured, errors().next().is_some()) {
        (true, _) => 2,
        (false, true) => 1,
        (false, false) => 0,
    };
    Mismatch {
        missing: without(&want, &got),
        unexpected: without(&got, &want),
        exit: (exit, want_exit),
        output,
    }
}

#[test]
fn config_annotations_are_read() {
    let toml = |severity: &'static str, code: &str| -> Found {
        (
            Some("hozo.toml".to_string()),
            None,
            severity,
            code.to_string(),
        )
    };
    assert_eq!(
        config_annotations(
            "[hozo]\nprojects = [\"other\"] # ERROR: CFG_REQ22, CFG_REQ23\n# WARN: CFG_REQ5\n"
        ),
        vec![
            toml("error", "CFG_REQ22"),
            toml("error", "CFG_REQ23"),
            toml("warning", "CFG_REQ5")
        ]
    );
    assert_eq!(
        config_annotations(
            "# other/ に hozo.toml がない → CFG_REQ22\nsources = [\"//ERROR: X\"]\n"
        ),
        vec![]
    );
}

#[test]
fn shown_lines_are_read() {
    let found = |file: &str, line: Option<i64>, severity: &'static str, code: &str| -> Found {
        (Some(file.to_string()), line, severity, code.to_string())
    };
    assert_eq!(
        shown("hozo.toml: error[CFG_REQ22]: 読めない"),
        Some(found("hozo.toml", None, "error", "CFG_REQ22"))
    );
    assert_eq!(
        shown("sub/a.hozo:3:14: warning[EFF_REQ2]: 多い: error[X]: a"),
        Some(found("sub/a.hozo", Some(3), "warning", "EFF_REQ2"))
    );
    assert_eq!(
        shown("hozo:plugin/v/v.hozo:2:1: error[NS_REQ3]: 重なる: warning[X]: a"),
        Some(found("hozo:plugin/v/v.hozo", Some(2), "error", "NS_REQ3"))
    );
    assert_eq!(
        shown("hozo:plugin/v/v.hozo: error[NS_REQ3]: 重なる"),
        Some(found("hozo:plugin/v/v.hozo", None, "error", "NS_REQ3"))
    );
    assert_eq!(shown("1 error, 0 warnings"), None);
}

#[test]
fn mismatches_count_each_pair() {
    let found = |code: &str| -> Found {
        (
            Some("a.hozo".to_string()),
            Some(1),
            "error",
            code.to_string(),
        )
    };
    let twice = [found("A"), found("A"), found("B")];
    assert_eq!(without(&twice, &[found("A")]), vec![found("A"), found("B")]);
    assert_eq!(without(&[found("A")], &twice), vec![]);
    assert_eq!(without(&twice, &twice), vec![]);
}

/// 例の形: 規則のディレクトリごとに、通る例（`ok_*`）と、落ちる例（`ng_*`）が、少なくとも一つずつ。通る例は、注釈を
/// 持たず、落ちる例は、注釈を持つ。
#[test]
fn examples_are_well_formed() {
    let all = samples();
    let mut rules: Vec<&str> = all.iter().map(|sample| sample.rule.as_str()).collect();
    rules.dedup();
    for rule in rules {
        let starting = |prefix: &'static str| -> Vec<&Sample> {
            let of_rule = all.iter().filter(|sample| sample.rule == rule);
            of_rule
                .filter(|sample| sample.entry.starts_with(prefix))
                .collect()
        };
        assert!(!starting("ok_").is_empty(), "{rule}: no ok_* example");
        assert!(!starting("ng_").is_empty(), "{rule}: no ng_* example");
        for sample in starting("ok_") {
            let annotated = expected(&project(sample).root);
            assert_eq!(
                annotated,
                vec![],
                "{}: an ok example has annotations",
                sample.label
            );
        }
        for sample in starting("ng_") {
            let annotated = expected(&project(sample).root);
            assert!(
                !annotated.is_empty(),
                "{}: an ng example has no annotation",
                sample.label
            );
        }
    }
    let other = all
        .iter()
        .find(|sample| !sample.entry.starts_with("ok_") && !sample.entry.starts_with("ng_"));
    assert!(
        other.is_none(),
        "{}: neither ok_* nor ng_*",
        other.unwrap().label
    );
}

#[test]
fn examples_match_annotations() {
    let mut failures = Vec::new();
    for sample in samples() {
        if PENDING.contains(&sample.label.as_str()) {
            continue;
        }
        let result = run(&sample);
        if !result.none() {
            failures.push(format!("{}\n{}", sample.label, result.report()));
        }
    }
    assert!(
        failures.is_empty(),
        "{} examples differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// `PENDING` の例は、どれも、あって、違う所は、設定の規則の診断が、出ないことだけ。
#[test]
fn pending_examples_lack_only_config_diagnostics() {
    let all = samples();
    for pending in PENDING {
        let sample = all.iter().find(|sample| sample.label == *pending);
        let sample = sample.unwrap_or_else(|| panic!("{pending}: no such example"));
        let result = run(sample);
        assert!(
            !result.missing.is_empty(),
            "{pending}: passes; take it out of PENDING\n{}",
            result.report()
        );
        let config_only = result
            .missing
            .iter()
            .all(|found| found.3.starts_with("CFG_REQ"));
        assert!(
            config_only && result.unexpected.is_empty(),
            "{pending}\n{}",
            result.report()
        );
    }
}
