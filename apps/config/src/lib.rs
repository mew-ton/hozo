//! 設定。設計は `spec/config.hozo`。

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use hozo_common::generated::{Diagnostic, Severity, SourceFile};
use hozo_runtime::Error;

#[rustfmt::skip]
pub mod generated;

use generated::{Loaded, Manifest, Transpiler, VocabularyFile};

/// 葉の実装。
pub struct Config;

impl generated::Leaves for Config {
    /// 設定のファイルを読む（`spec/config.hozo` の `Requirement.CONFIG_REQ1`〜`CONFIG_REQ6`）。
    fn load(&self, file: &Option<SourceFile>) -> Result<Loaded, Error> {
        let Some(file) = file else {
            return Ok(defaults(None, vec![]));
        };
        let path = Some(file.path.clone());
        let root: toml::Table = match file.content.parse() {
            Ok(root) => root,
            Err(error) => {
                let error: toml::de::Error = error;
                let message = format!("TOML として読めない: {}", error.message());
                return Ok(defaults(path, vec![rejected(&file.path, message)]));
            }
        };
        let transpilers = transpilers(&root);
        let hozo = match root.get("hozo") {
            None => None,
            Some(toml::Value::Table(hozo)) => Some(hozo),
            Some(_) => {
                let message = "`hozo` が、テーブルでない".to_string();
                let mut loaded = defaults(path, vec![rejected(&file.path, message)]);
                loaded.transpilers = transpilers;
                return Ok(loaded);
            }
        };
        let mut diagnostics = Vec::new();
        let mut key = |name: &str| -> Option<Vec<String>> {
            let value = hozo?.get(name)?;
            let found = strings(value);
            if found.is_none() {
                let message = format!("`hozo.{name}` が、文字列の配列でない");
                diagnostics.push(rejected(&file.path, message));
            }
            found
        };
        // 診断の並びは、`Loaded` のフィールドの順
        let sources = key("sources").unwrap_or_else(default_sources);
        let plugin_dirs = key("plugin_dirs").unwrap_or_default();
        let vocabularies = key("vocabularies").unwrap_or_default();
        Ok(Loaded {
            file: path,
            sources,
            plugin_dirs,
            vocabularies,
            transpilers,
            diagnostics,
        })
    }

    fn nearest(
        &self,
        dirs: &Vec<String>,
        manifests: &Vec<SourceFile>,
    ) -> Result<Vec<SourceFile>, Error> {
        // 探すディレクトリの中での順。`dirs` にないディレクトリは、どのディレクトリよりも後ろ
        let rank = |file: &SourceFile| {
            let dir = parent(parent(&file.path));
            dirs.iter()
                .position(|each| each == dir)
                .unwrap_or(dirs.len())
        };
        let name = |file: &SourceFile| name_of(parent(&file.path)).to_string();
        let mut best: HashMap<String, usize> = HashMap::new();
        for (at, file) in manifests.iter().enumerate() {
            let first = best.entry(name(file)).or_insert(at);
            if rank(file) < rank(&manifests[*first]) {
                *first = at;
            }
        }
        Ok(manifests
            .iter()
            .enumerate()
            .filter(|(at, file)| best.get(&name(file)) == Some(at))
            .map(|(_, file)| file.clone())
            .collect())
    }

    fn manifest(&self, file: &SourceFile) -> Result<Option<Manifest>, Error> {
        Ok(manifest(file))
    }

    fn unreadable_message(&self, file: &SourceFile) -> Result<String, Error> {
        Ok(format!(
            "プラグインのマニフェストを読めない: {}（TOML として読めないか、`vocabulary`、`transpiler` の値の型が違う）",
            file.path
        ))
    }

    fn used(
        &self,
        transpilers: &Vec<String>,
        plugins: &Vec<Manifest>,
    ) -> Result<Vec<Manifest>, Error> {
        Ok(plugins
            .iter()
            .filter(|plugin| {
                plugin
                    .transpilers
                    .iter()
                    .any(|each| transpilers.contains(&each.name))
            })
            .cloned()
            .collect())
    }

    fn required(
        &self,
        transpilers: &Vec<String>,
        plugins: &Vec<Manifest>,
    ) -> Result<Vec<Manifest>, Error> {
        let names: HashSet<&String> = plugins
            .iter()
            .flat_map(|plugin| &plugin.transpilers)
            .filter(|each| transpilers.contains(&each.name))
            .flat_map(|each| &each.requires)
            .collect();
        Ok(plugins
            .iter()
            .filter(|plugin| names.contains(&plugin.plugin))
            .cloned()
            .collect())
    }

    fn plugin(&self, name: &String, plugins: &Vec<Manifest>) -> Result<Option<Manifest>, Error> {
        Ok(plugins.iter().find(|each| each.plugin == *name).cloned())
    }

    fn named_message(&self, name: &String) -> Result<String, Error> {
        Ok(format!(
            "`hozo.vocabularies` の `{name}` は、語彙を読めない: その名前のプラグインが、入っていないか、語彙を配らない"
        ))
    }

    fn repeated_message(&self, name: &String) -> Result<String, Error> {
        Ok(format!(
            "`hozo.vocabularies` に、`{name}` を、二度書いている"
        ))
    }

    fn repeated(&self, names: &Vec<String>) -> Result<Vec<String>, Error> {
        let mut seen = HashSet::new();
        Ok(names
            .iter()
            .filter(|name| !seen.insert(*name))
            .cloned()
            .collect())
    }

    fn distinct(&self, names: &Vec<String>) -> Result<Vec<String>, Error> {
        let mut seen = HashSet::new();
        Ok(names
            .iter()
            .filter(|name| seen.insert(*name))
            .cloned()
            .collect())
    }

    fn once(&self, plugins: &Vec<Manifest>) -> Result<Vec<Manifest>, Error> {
        let mut found: Vec<Manifest> = Vec::new();
        for plugin in plugins {
            if !found.contains(plugin) {
                found.push(plugin.clone());
            }
        }
        Ok(found)
    }

    fn files_of(&self, plugin: &Manifest) -> Result<Vec<VocabularyFile>, Error> {
        Ok(plugin
            .vocabulary
            .iter()
            .map(|relative| VocabularyFile {
                location: format!("{}/{relative}", plugin.dir),
                path: format!("hozo:plugin/{}/{relative}", plugin.plugin),
                manifest: format!("{}/{MANIFEST}", plugin.dir),
            })
            .collect())
    }

    fn in_path_order(&self, files: &Vec<VocabularyFile>) -> Result<Vec<VocabularyFile>, Error> {
        let mut sorted = files.clone();
        sorted.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(sorted)
    }

    fn unread(
        &self,
        chosen: &Vec<VocabularyFile>,
        files: &Vec<SourceFile>,
    ) -> Result<Vec<VocabularyFile>, Error> {
        let read: HashSet<&String> = files.iter().map(|file| &file.path).collect();
        Ok(chosen
            .iter()
            .filter(|file| !read.contains(&file.path))
            .cloned()
            .collect())
    }

    fn straying_message(&self, plugin: &Manifest) -> Result<String, Error> {
        Ok(format!(
            "マニフェストの `vocabulary` に、プラグインのディレクトリ（{}）の下のファイルを指さないパスがある",
            plugin.dir
        ))
    }

    fn unread_message(&self, file: &VocabularyFile) -> Result<String, Error> {
        Ok(format!(
            "マニフェストの `vocabulary` に書いた、語彙のファイルを読めない: {}",
            file.location
        ))
    }
}

impl generated::NamedCases for Config {
    fn silent(&self, v: &Option<Manifest>) -> Result<bool, Error> {
        Ok(v.as_ref()
            .is_some_and(|plugin| plugin.vocabulary.is_empty()))
    }
    fn supplying(&self, v: &Option<Manifest>) -> Result<bool, Error> {
        Ok(v.as_ref()
            .is_some_and(|plugin| !plugin.vocabulary.is_empty()))
    }
}

impl generated::PathsCases for Config {
    fn confined(&self, v: &Manifest) -> Result<bool, Error> {
        Ok(!v.vocabulary.iter().any(|path| strays(path)))
    }
    fn straying(&self, v: &Manifest) -> Result<bool, Error> {
        Ok(v.vocabulary.iter().any(|path| strays(path)))
    }
}

/// 語彙のパス `path` が、マニフェストのディレクトリの下のファイルを指さない（分類 `Paths` のケース `Straying` の説明）。
fn strays(path: &str) -> bool {
    if path.is_empty() || path.starts_with('/') {
        return true;
    }
    // マニフェストのディレクトリからの深さ
    let mut depth = 0usize;
    for part in path.split('/') {
        match part {
            "." => {}
            ".." => match depth.checked_sub(1) {
                Some(up) => depth = up,
                None => return true,
            },
            _ => depth += 1,
        }
    }
    false
}

/// 名前空間 `hozo.config` の op の実装を組み立てる。
pub fn ops() -> generated::Impl {
    generated::Impl::new(Rc::new(Config), Rc::new(Config), Rc::new(Config))
}

/// マニフェストのファイルの名前。
const MANIFEST: &str = "hozo-plugin.toml";

/// `sources` の既定の値（`main/spec/config.hozo`「形」の鍵 `sources`）。
fn default_sources() -> Vec<String> {
    vec!["**/*.hozo".to_string()]
}

/// 既定の値の設定: `sources` は、既定の値で、ほかは、空。
fn defaults(file: Option<String>, diagnostics: Vec<Diagnostic>) -> Loaded {
    Loaded {
        file,
        sources: default_sources(),
        plugin_dirs: vec![],
        vocabularies: vec![],
        transpilers: vec![],
        diagnostics,
    }
}

/// 断る中身の診断: 重さは error、コードは `CFG_REQ3`、ファイルは、受け取ったファイルのパスで、位置を持たない。
fn rejected(path: &str, message: String) -> Diagnostic {
    Diagnostic {
        severity: Severity::Error,
        code: "CFG_REQ3".to_string(),
        message,
        file: Some(path.to_string()),
        range: None,
    }
}

/// 文字列の配列。文字列でない要素が、一つでもあれば、`None`。
fn strings(value: &toml::Value) -> Option<Vec<String>> {
    value
        .as_array()?
        .iter()
        .map(|item| item.as_str().map(str::to_string))
        .collect()
}

/// すべての単位（`[[emit]]`）の `transpilers` の名前（`Requirement.CONFIG_REQ6`）。単位として読めない所は、飛ばす。
fn transpilers(root: &toml::Table) -> Vec<String> {
    let units = root.get("emit").and_then(toml::Value::as_array);
    units
        .into_iter()
        .flatten()
        .filter_map(|unit| strings(unit.as_table()?.get("transpilers")?))
        .flatten()
        .collect()
}

/// パスの、最後の `/` の前まで。`/` がなければ、空。
fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

/// パスの、最後の `/` の後ろ。
fn name_of(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, name)| name)
}

/// 葉 `manifest`: 読む鍵は、`vocabulary` と、`[[transpiler]]` の `name`、`requires`。値の型が違えば、`None`。
fn manifest(file: &SourceFile) -> Option<Manifest> {
    let root: toml::Table = file.content.parse().ok()?;
    let listed = |table: &toml::Table, key: &str| match table.get(key) {
        Some(value) => strings(value),
        None => Some(Vec::new()),
    };
    let transpilers = match root.get("transpiler") {
        None => Vec::new(),
        Some(value) => value
            .as_array()?
            .iter()
            .map(|each| {
                let table = each.as_table()?;
                Some(Transpiler {
                    name: table.get("name")?.as_str()?.to_string(),
                    requires: listed(table, "requires")?,
                })
            })
            .collect::<Option<Vec<Transpiler>>>()?,
    };
    let dir = parent(&file.path);
    Some(Manifest {
        plugin: name_of(dir).to_string(),
        dir: dir.to_string(),
        vocabulary: listed(&root, "vocabulary")?,
        transpilers,
    })
}
