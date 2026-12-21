//! 規則ごとのテストの例（`apps/lint/tests/rules/<エラーコード>/`）の、集め方と、注釈の読み方。
//!
//! - 例は、ファイル一つ（`ng_1.hozo`）か、ディレクトリ一つ（`ng_1/`）。規則のディレクトリの `plugins/` は、例ではない。
//! - 例の設定は、ディレクトリの例の中の `hozo.toml`、例の隣の `<名前>.toml`、規則のディレクトリの `hozo.toml`、
//!   `apps/lint/tests/rules/hozo.toml` のうち、この順で、最初にあるもの。
//! - 語彙のファイルは、設定のツールが選ぶ: 例の設定を op `hozo.config.load` に、設定の `plugin_dirs` の下のマニフェストを
//!   op `hozo.config.vocabulary` に渡し、選ばれたファイルのうち、読めたものを、選ばれた順に。
//! - 例のプロジェクトの `plugins/` は、三つの置き場を重ねたもの（`plugin_roots`）。
//! - 例の注釈の書き方の持ち主は、`CONTRIBUTING.md`「規則ごとのテスト」。

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use hozo_common::generated::{Diagnostic, Severity, SourceFile};

/// 比べる組: ファイル、行、重さ、エラーコード。ファイルか位置を持たない診断は、その所が `None`。
pub type Found = (Option<String>, Option<i64>, &'static str, String);

/// 規則ごとのテストの例の置き場。
pub fn rules_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../lint/tests/rules")
}

/// リポジトリのルート。
pub fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// 設定のファイルの名前。
pub const CONFIG: &str = "hozo.toml";

/// 例のプロジェクトで、プラグインの fixture を置くディレクトリ。プロジェクトのルートからの相対パス。
pub const PLUGINS: &str = "plugins";

/// 語彙を配るだけのプラグイン: リポジトリの `plugins/<名前>/` を、例のプロジェクトの `plugins/<名前>/` として読む。
pub const VOCABULARY_PLUGINS: &[&str] = &["browser", "db", "design", "fs", "http", "valid"];

/// 例一つ: 名前と、渡すファイル（名前と中身。名前の順）と、設定の中身。
pub struct Example {
    pub name: String,
    pub files: Vec<(String, String)>,
    pub config: Option<String>,
}

/// 例の設定の中身: `candidates` のうち、最初にあるファイル。
pub fn config_of(candidates: &[PathBuf]) -> Option<String> {
    candidates
        .iter()
        .find_map(|path| fs::read_to_string(path).ok())
}

/// エラーコード `code` の例のプロジェクトの `plugins/<名前>/` になるディレクトリ（名前と場所。名前の順）。
///
/// 重ねる順は、既定の fixture（`apps/lint/tests/rules/plugins/`）、語彙を配るだけのプラグイン（`VOCABULARY_PLUGINS`）、
/// 規則のディレクトリの `plugins/`。同じ名前は、後のものが勝つ。
pub fn plugin_roots(code: &str) -> Vec<(String, PathBuf)> {
    let mut roots = BTreeMap::new();
    roots.extend(directories_in(&rules_dir().join(PLUGINS)));
    for name in VOCABULARY_PLUGINS {
        roots.insert(name.to_string(), repository().join("plugins").join(name));
    }
    roots.extend(directories_in(&rules_dir().join(code).join(PLUGINS)));
    roots.into_iter().collect()
}

/// ディレクトリ `dir` の直下の、ディレクトリ（名前と場所）。`dir` がなければ、空。
pub fn directories_in(dir: &Path) -> Vec<(String, PathBuf)> {
    if !dir.is_dir() {
        return Vec::new();
    }
    names_in(dir)
        .into_iter()
        .map(|name| (name.clone(), dir.join(name)))
        .filter(|(_, path)| path.is_dir())
        .collect()
}

/// 例の、語彙のファイル: 設定のツールが選んだもののうち、読めたもの。選ばれた順。
pub fn vocabulary_of(code: &str, example: &Example) -> Vec<SourceFile> {
    let config = example.config.clone().map(|content| SourceFile {
        path: CONFIG.to_string(),
        content,
    });
    let label = format!("{code}/{}", example.name);
    let loaded = hozo_config::ops()
        .load(&config)
        .unwrap_or_else(|err| panic!("{label}: load: want no error, got {err}"));
    let roots = plugin_roots(code);
    let manifests: Vec<SourceFile> = if loaded.plugin_dirs.iter().any(|dir| dir == PLUGINS) {
        roots
            .iter()
            .filter_map(|(name, root)| {
                let content = fs::read_to_string(root.join("hozo-plugin.toml")).ok()?;
                Some(SourceFile {
                    path: format!("{PLUGINS}/{name}/hozo-plugin.toml"),
                    content,
                })
            })
            .collect()
    } else {
        Vec::new()
    };
    let selected = hozo_config::ops()
        .vocabulary(&loaded, &manifests)
        .unwrap_or_else(|err| panic!("{label}: vocabulary: want no error, got {err}"));
    selected
        .files
        .iter()
        .filter_map(|file| {
            let rest = file.location.strip_prefix(&format!("{PLUGINS}/"))?;
            let (name, relative) = rest.split_once('/')?;
            let (_, root) = roots.iter().find(|(known, _)| known == name)?;
            let content = fs::read_to_string(root.join(relative)).ok()?;
            Some(SourceFile {
                path: file.path.clone(),
                content,
            })
        })
        .collect()
}

/// ディレクトリ `dir` の直下の、名前（名前の順）。
pub fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap_or_else(|err| panic!("{}: {err}", dir.display()))
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

/// ディレクトリ `dir` の直下の `.hozo` のファイル（名前と中身。名前の順）。
pub fn hozo_files(dir: &Path) -> Vec<(String, String)> {
    names_in(dir)
        .into_iter()
        .filter(|name| name.ends_with(".hozo") && dir.join(name).is_file())
        .map(|name| {
            let content = fs::read_to_string(dir.join(&name)).unwrap();
            (name, content)
        })
        .collect()
}

/// エラーコード `code` のディレクトリの例: 直下の `.hozo` のファイルと、`plugins` のほかのディレクトリ。
pub fn examples(code: &str) -> Vec<Example> {
    let dir = rules_dir().join(code);
    let shared = [dir.join(CONFIG), rules_dir().join(CONFIG)];
    let mut examples = Vec::new();
    for name in names_in(&dir) {
        let path = dir.join(&name);
        if path.is_dir() && name != "plugins" {
            let files = hozo_files(&path);
            assert!(!files.is_empty(), "{}: no .hozo files", path.display());
            let config = config_of(&[path.join(CONFIG), shared[0].clone(), shared[1].clone()]);
            examples.push(Example {
                name,
                files,
                config,
            });
        } else if path.is_file() && name.ends_with(".hozo") {
            let content = fs::read_to_string(&path).unwrap();
            let own = dir.join(format!("{}.toml", name.trim_end_matches(".hozo")));
            let config = config_of(&[own, shared[0].clone(), shared[1].clone()]);
            examples.push(Example {
                name: name.clone(),
                files: vec![(name, content)],
                config,
            });
        }
    }
    assert!(!examples.is_empty(), "{}: no examples", dir.display());
    examples
}

/// 通る例の、外す鍵: 表 `[hozo]` の、別の場所の定義を読む鍵。テストは、その定義を `parse` に渡さない（#251）。
pub const ELSEWHERE: &[&str] = &["projects", "imports"];

/// 例の設定が、表 `[hozo]` に、`ELSEWHERE` の鍵のどれかを書く。鍵は、表 `[hozo]` の中の鍵（`projects = …`）か、表の外の、
/// 点でつないだ鍵（`hozo.projects = …`）。鍵と表の名前は、引用符（`"projects"`、`'projects'`）で囲んでもよい。
pub fn reads_elsewhere(example: &Example) -> bool {
    let Some(config) = example.config.as_deref() else {
        return false;
    };
    let unquoted = |part: &str| part.trim().trim_matches(['"', '\'']).to_string();
    let dotted = |text: &str| text.split('.').map(unquoted).collect::<Vec<String>>();
    let mut table: Vec<String> = Vec::new();
    for line in config.lines() {
        let line = line.trim();
        if let Some(header) = line.strip_prefix('[') {
            let name = header
                .trim_start_matches('[')
                .split(']')
                .next()
                .unwrap_or_default();
            table = if line.starts_with("[[") {
                vec!["[[array]]".to_string()]
            } else {
                dotted(name)
            };
            continue;
        }
        let Some((key, _)) = line.split_once('=') else {
            continue;
        };
        let mut path = table.clone();
        path.extend(dotted(key));
        if path.len() == 2 && path[0] == "hozo" && ELSEWHERE.contains(&path[1].as_str()) {
            return true;
        }
    }
    false
}

/// 診断一つの、比べる組。
pub fn found(diagnostic: &Diagnostic) -> Found {
    (
        diagnostic.file.clone(),
        diagnostic.range.as_ref().map(|range| range.start.line),
        severity_name(&diagnostic.severity),
        diagnostic.code.clone(),
    )
}

pub fn severity_name(severity: &Severity) -> &'static str {
    match severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
    }
}

/// 例の注釈が言う、期待する組。`name` は、例のファイルの名前。
///
/// 注釈は、コメントの頭（`//`）に続く `ERROR: A, B` か `WARN: A`。指す行は、注釈のある行。`ERROR(-2): A` は、注釈のある行から
/// 数えた行、`ERROR(<ファイル>:<行>): A` は、別のファイルの行を指す。
pub fn annotations(name: &str, content: &str) -> Vec<Found> {
    let mut found = Vec::new();
    for (index, line) in content.lines().enumerate() {
        let here = i64::try_from(index).unwrap() + 1;
        for (at, _) in line.match_indices("//") {
            if let Some(annotation) = annotation(line[at + 2..].trim_start()) {
                let (file, line_number) = match annotation.target {
                    Target::Here => (name.to_string(), here),
                    Target::Relative(offset) => (name.to_string(), here + offset),
                    Target::Other(file, line_number) => (file, line_number),
                };
                for code in annotation.codes {
                    found.push((
                        Some(file.clone()),
                        Some(line_number),
                        annotation.severity,
                        code,
                    ));
                }
            }
        }
    }
    found
}

/// 注釈一つ。
pub struct Annotation {
    severity: &'static str,
    target: Target,
    codes: Vec<String>,
}

/// 注釈が指す行。
pub enum Target {
    /// 注釈のある行
    Here,
    /// 注釈のある行から数えた行
    Relative(i64),
    /// 別のファイルの行
    Other(String, i64),
}

/// コメントの頭の後ろ `text` を、注釈として読む。注釈でなければ `None`。
pub fn annotation(text: &str) -> Option<Annotation> {
    let (severity, rest) = match text.strip_prefix("ERROR") {
        Some(rest) => ("error", rest),
        None => ("warning", text.strip_prefix("WARN")?),
    };
    let (target, rest) = match rest.strip_prefix('(') {
        Some(inner) => {
            let (target, rest) = inner.split_once(')')?;
            (parse_target(target)?, rest)
        }
        None => (Target::Here, rest),
    };
    let rest = rest.strip_prefix(':')?;
    let mut codes = Vec::new();
    for part in rest.split(',') {
        let part = part.trim_start();
        let end = part
            .find(|c: char| !(c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_' || c == '-'))
            .unwrap_or(part.len());
        if end == 0 {
            break;
        }
        codes.push(part[..end].to_string());
        if !part[end..].trim_start().is_empty() {
            break;
        }
    }
    if codes.is_empty() {
        return None;
    }
    Some(Annotation {
        severity,
        target,
        codes,
    })
}

/// 注釈の丸括弧の中: `-2`、`+1`（注釈のある行から数えた行）か、`<ファイル>:<行>`。
pub fn parse_target(text: &str) -> Option<Target> {
    if text.starts_with(['+', '-']) {
        return text.parse().ok().map(Target::Relative);
    }
    let (file, line) = text.rsplit_once(':')?;
    Some(Target::Other(file.to_string(), line.parse().ok()?))
}
