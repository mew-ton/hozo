//! 規則のテスト: 規則ごとのテストの例（`apps/lint/tests/rules/<エラーコード>/`）を、例ごとに、一時のディレクトリに
//! プロジェクトとして組み、そこを作業ディレクトリにして、`hozoc build --no-emit` で確かめる。IR 生成と、リンターは、本物を渡す。
//!
//! - 例の集め方、例の設定、プラグインの置き場、`.hozo` の注釈の読み方は、IR 生成のクレートのテストのモジュール `examples`。
//! - プロジェクトは、例のファイル（ディレクトリの例は、その中のすべて）、例の設定（`hozo.toml`）、`plugins/<名前>/`
//!   （`examples::plugin_roots`。語彙を配るだけのプラグインは、マニフェストと、そこに書いた語彙のファイルだけを写す）。
//! - 表示した診断を、例の注釈と、「ファイル、行、重さ、エラーコード」の組の集合で比べる。`hozo.toml` の注釈は、
//!   `# ERROR: <コード>` で、行を持たない。
//! - 終了コードは、表示した error のうち、コードが `CFG_REQ` か `MAN_REQ` で始まるものがあれば 2、ほかの error があれば 1、
//!   なければ 0。
//! - まだ通らない例の一覧は、`PENDING`。一覧の例が、通るようになれば、`pending_examples_fail` が落ちる。

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

#[path = "../../apps/analyzer/tests/examples/mod.rs"]
#[allow(dead_code)]
mod examples;

use examples::{
    annotation, annotations, names_in, plugin_roots, rules_dir, Found, CONFIG, PLUGINS,
    VOCABULARY_PLUGINS,
};

/// プラグインのマニフェストの名前。
const MANIFEST: &str = "hozo-plugin.toml";

/// まだ通らない例（`<エラーコード>/<例の名前>`）: 注釈のうち、設定の規則（`CFG_REQ*`）の診断が、まだ出ない。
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

/// 一時のプロジェクト。捨てるときに、消す。
struct Project {
    root: PathBuf,
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// `from` の下を、`to` の下に写す。`keep` が偽のファイルは、写さない。
fn copy_tree(from: &Path, to: &Path, keep: &dyn Fn(&Path) -> bool) {
    for name in names_in(from) {
        let (source, target) = (from.join(&name), to.join(&name));
        if source.is_dir() {
            copy_tree(&source, &target, keep);
        } else if keep(&source) {
            fs::create_dir_all(to).unwrap();
            fs::copy(&source, &target).unwrap();
        }
    }
}

/// エラーコード `code` の例 `name`（ファイルの例は、`.hozo` を付けた名前）を、プロジェクトに組む。
fn project(code: &str, name: &str, config: Option<&str>) -> Project {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let root =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("rules-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let project = Project { root };
    let root = &project.root;
    let source = rules_dir().join(code).join(name);
    if source.is_dir() {
        copy_tree(&source, root, &|_| true);
    } else {
        fs::copy(&source, root.join(name)).unwrap();
    }
    if let Some(config) = config {
        fs::write(root.join(CONFIG), config).unwrap();
    }
    for (plugin, from) in plugin_roots(code) {
        let to = root.join(PLUGINS).join(&plugin);
        if !VOCABULARY_PLUGINS.contains(&plugin.as_str()) || from.starts_with(rules_dir()) {
            copy_tree(&from, &to, &|_| true);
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
fn expected(root: &Path) -> BTreeSet<Found> {
    fn walk(root: &Path, dir: &Path, found: &mut BTreeSet<Found>) {
        for name in names_in(dir) {
            let path = dir.join(&name);
            let relative = path
                .strip_prefix(root)
                .unwrap()
                .to_str()
                .unwrap()
                .to_string();
            if path.is_dir() {
                if relative != PLUGINS {
                    walk(root, &path, found);
                }
            } else if name.ends_with(".hozo") {
                let content = fs::read_to_string(&path).unwrap();
                found.extend(annotations(&relative, &content));
            }
        }
    }
    let mut found = BTreeSet::new();
    walk(root, root, &mut found);
    if let Ok(config) = fs::read_to_string(root.join(CONFIG)) {
        found.extend(config_annotations(&config));
    }
    found
}

/// `hozo.toml` の注釈（`# ERROR: A, B`、`# WARN: A`）が言う、期待する組。行は、持たない。
fn config_annotations(content: &str) -> Vec<Found> {
    let mut found = Vec::new();
    for line in content.lines() {
        for (at, _) in line.match_indices('#') {
            if let Some((severity, codes)) = severity_and_codes(line[at + 1..].trim_start()) {
                for code in codes {
                    found.push((Some(CONFIG.to_string()), None, severity, code));
                }
            }
        }
    }
    found
}

/// コメントの頭の後ろ `text` の注釈の、重さと、エラーコード。読み方は、`.hozo` の注釈と同じ。
fn severity_and_codes(text: &str) -> Option<(&'static str, Vec<String>)> {
    let line = format!("// {text}");
    let found = annotations(CONFIG, &line);
    annotation(text)?;
    let severity = found.first()?.2;
    Some((severity, found.into_iter().map(|each| each.3).collect()))
}

/// 表示した一行の、比べる組（`a.hozo:1:1: error[RES_REQ1]: …`、`hozo.toml: error[CFG_REQ3]: …`）。件数の行は、ない。
fn shown(line: &str) -> Option<Found> {
    ["error", "warning"].into_iter().find_map(|severity| {
        let (place, rest) = line.split_once(&format!(": {severity}["))?;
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
    })
}

/// 例一つを走らせて、注釈と違う所を返す。同じなら、`None`。
fn mismatch(code: &str, name: &str, config: Option<&str>) -> Option<String> {
    let project = project(code, name, config);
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
    let got: BTreeSet<Found> = output.lines().filter_map(shown).collect();
    let missing: Vec<&Found> = want.difference(&got).collect();
    let unexpected: Vec<&Found> = got.difference(&want).collect();
    let errors = || got.iter().filter(|found| found.2 == "error");
    let misconfigured =
        errors().any(|found| found.3.starts_with("CFG_REQ") || found.3.starts_with("MAN_REQ"));
    let want_exit = match (misconfigured, errors().next().is_some()) {
        (true, _) => 2,
        (false, true) => 1,
        (false, false) => 0,
    };
    if missing.is_empty() && unexpected.is_empty() && exit == want_exit {
        return None;
    }
    Some(format!(
        "  missing (annotated, not shown): {missing:?}\n  unexpected (shown, not annotated): {unexpected:?}\n  exit code: {exit}\n{output}"
    ))
}

/// 規則のディレクトリのすべての例: `<エラーコード>/<例の名前>` と、エラーコード、例の名前（ファイルの例は、`.hozo` を
/// 付けた名前）、設定の中身。
fn all_examples() -> Vec<(String, String, String, Option<String>)> {
    let mut found = Vec::new();
    for code in names_in(&rules_dir()) {
        if code == PLUGINS || !rules_dir().join(&code).is_dir() {
            continue;
        }
        for example in examples::examples(&code) {
            let label = format!("{code}/{}", example.name.trim_end_matches(".hozo"));
            found.push((label, code.clone(), example.name, example.config));
        }
    }
    found
}

#[test]
fn annotations_are_read() {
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
        config_annotations("# other/ に hozo.toml がない → CFG_REQ22\nsources = [\"#ERROR\"]\n"),
        vec![]
    );
    assert_eq!(
        shown("hozo.toml: error[CFG_REQ22]: 読めない"),
        Some(toml("error", "CFG_REQ22"))
    );
    assert_eq!(
        shown("sub/a.hozo:3:14: warning[EFF_REQ2]: 多い: a"),
        Some((
            Some("sub/a.hozo".to_string()),
            Some(3),
            "warning",
            "EFF_REQ2".to_string()
        ))
    );
    assert_eq!(
        shown("hozo:plugin/v/v.hozo:2:1: error[NS_REQ3]: 重なる"),
        Some((
            Some("hozo:plugin/v/v.hozo".to_string()),
            Some(2),
            "error",
            "NS_REQ3".to_string()
        ))
    );
    assert_eq!(shown("1 error, 0 warnings"), None);
}

#[test]
fn examples_match_annotations() {
    let mut failures = Vec::new();
    for (label, code, name, config) in all_examples() {
        if PENDING.contains(&label.as_str()) {
            continue;
        }
        if let Some(why) = mismatch(&code, &name, config.as_deref()) {
            failures.push(format!("{label}\n{why}"));
        }
    }
    assert!(
        failures.is_empty(),
        "{} examples differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// `PENDING` の例は、どれも、あって、まだ通らない。
#[test]
fn pending_examples_fail() {
    let all = all_examples();
    for pending in PENDING {
        let found = all.iter().find(|(label, ..)| label == pending);
        let (_, code, name, config) = found.unwrap_or_else(|| panic!("{pending}: no such example"));
        assert!(
            mismatch(code, name, config.as_deref()).is_some(),
            "{pending}: passes; take it out of PENDING"
        );
    }
}
