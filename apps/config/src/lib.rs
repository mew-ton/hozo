//! 設定（`hozo.toml`・プラグインマニフェスト）の読み込み。

use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

use hozo_common::generated::{Diagnostic, Severity, SourceFile};
use hozo_runtime::Error;

#[rustfmt::skip]
pub mod generated;
mod homes;
mod manifest;
mod outputs;
mod projects;
mod units;

use generated::{
    Abroad, Blocked, Declared, Home, Homeless, Imported, Launchable, Loaded, Manifest, Other,
    Overlap, Reach, Resolved, Ring, Scoped, Unit, VocabularyFile,
};
use hozo_ir::generated::{NamespaceConfigs, TranspilerOptions};
use hozo_lint::generated::{Level, Limits, Setting};

pub struct Config;

impl generated::Leaves for Config {
    /// 設定ファイルを読む（CONFIG_REQ1〜CONFIG_REQ5、CONFIG_REQ11〜CONFIG_REQ13、CONFIG_REQ15、CONFIG_REQ17〜CONFIG_REQ19）。
    #[allow(clippy::too_many_lines)]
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
        let mut diagnostics = Vec::new();
        let mut reject = |message: String| diagnostics.push(rejected(&file.path, message));
        let hozo = match root.get("hozo") {
            None => None,
            Some(toml::Value::Table(hozo)) => Some(hozo),
            Some(_) => {
                reject("`hozo` が、テーブルでない".to_string());
                None
            }
        };
        let mut key = |name: &str| -> Option<Vec<String>> {
            let value = hozo?.get(name)?;
            let found = strings(value);
            if found.is_none() {
                reject(format!("`hozo.{name}` が、文字列の配列でない"));
            }
            found
        };
        let sources = key("sources").unwrap_or_else(default_sources);
        let imports = key("imports").unwrap_or_default();
        let projects = key("projects").unwrap_or_default();
        let plugin_dirs = key("plugin_dirs").unwrap_or_default();
        let vocabularies = key("vocabularies").unwrap_or_default();
        let mut relative = |name: &str, written: Vec<String>| -> Vec<String> {
            let (absolute, kept): (Vec<String>, Vec<String>) =
                written.into_iter().partition(|each| is_absolute(each));
            for each in absolute {
                reject(absolute_message(&format!("`hozo.{name}`"), &each));
            }
            kept
        };
        let sources = relative("sources", sources);
        let imports = relative("imports", imports);
        let plugin_dirs = relative("plugin_dirs", plugin_dirs);
        let plugin_dirs = plugin_dirs.iter().map(|dir| folded(dir)).collect();
        let mut limit = |name: &str, default: i64| -> i64 {
            let Some(value) = hozo.and_then(|hozo| hozo.get(name)) else {
                return default;
            };
            match value.as_integer() {
                Some(found) if found >= 0 => found,
                _ => {
                    reject(format!("`hozo.{name}` が、0 以上の整数でない"));
                    default
                }
            }
        };
        let limits = Limits {
            max_bindings: limit("max_bindings", DEFAULT_LIMITS.max_bindings),
            max_nesting: limit("max_nesting", DEFAULT_LIMITS.max_nesting),
        };
        for key in hozo.into_iter().flat_map(toml::Table::keys) {
            if !HOZO_KEYS.contains(&key.as_str()) {
                reject(format!("`hozo.{key}` は、知らない鍵"));
            }
        }
        let units = units::read(&root, &mut reject);
        let options = units::read_options(&root, &mut reject);
        let settings = match root.get("lint") {
            None => vec![],
            Some(toml::Value::Table(lint)) => {
                let mut settings = Vec::new();
                // テーブルの反復は鍵のバイト辞書順。
                for (key, value) in lint {
                    match value.as_str().and_then(level) {
                        Some(level) => settings.push(Setting {
                            key: key.clone(),
                            level,
                        }),
                        None => reject(format!(
                            "`lint.{key}` が、重さ（\"off\"、\"warning\"、\"error\"）でない"
                        )),
                    }
                }
                settings
            }
            Some(_) => {
                reject("`lint` が、テーブルでない".to_string());
                vec![]
            }
        };
        for key in root.keys() {
            if !ROOT_KEYS.contains(&key.as_str()) {
                reject(format!("`{key}` は、知らない鍵"));
            }
        }
        Ok(Loaded {
            file: path,
            sources,
            imports,
            projects,
            plugin_dirs,
            vocabularies,
            units,
            options,
            limits,
            settings,
            diagnostics,
        })
    }

    fn nearest(
        &self,
        dirs: &Vec<String>,
        manifests: &Vec<SourceFile>,
    ) -> Result<Vec<SourceFile>, Error> {
        // 探索ディレクトリ順。`dirs` にないディレクトリは末尾。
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
        Ok(manifest::read(file).ok())
    }

    fn unreadable_message(&self, file: &SourceFile) -> Result<String, Error> {
        let reason = manifest::read(file).err().unwrap_or_default();
        Ok(format!(
            "プラグインのマニフェスト {} を読めない: {reason}",
            file.path
        ))
    }

    fn commanded_message(&self, file: &SourceFile) -> Result<String, Error> {
        Ok(format!(
            "プラグインのマニフェスト {} の `command`（子プロセスで起動するコマンド）は、なくなった。プラグインを WASM にビルドして、`wasm` に、そのパスを書く",
            file.path
        ))
    }

    fn outdated_message(&self, file: &SourceFile) -> Result<String, Error> {
        Ok(format!(
            "プラグインのマニフェスト {} の `[[transpiler]]` の `requires_vocabulary` は、なくなった。依存するプラグインの名前も、`requires` に書く",
            file.path
        ))
    }

    fn misnamed_message(&self, plugin: &Manifest) -> Result<String, Error> {
        Ok(format!(
            "プラグインのマニフェストの `name` の `{}` が、ディレクトリの名前 `{}` と違う",
            plugin.name, plugin.plugin
        ))
    }

    fn mismatched(
        &self,
        plugins: &Vec<Manifest>,
        version: &String,
    ) -> Result<Vec<Manifest>, Error> {
        let off = |plugin: &&Manifest| !manifest::accepts(version, plugin.protocol.as_deref());
        Ok(plugins.iter().filter(off).cloned().collect())
    }

    fn mismatched_message(&self, plugin: &Manifest, version: &String) -> Result<String, Error> {
        let written = match &plugin.protocol {
            Some(protocol) => format!("`{protocol}`"),
            None => "ない".to_string(),
        };
        Ok(format!(
            "プラグイン `{}` の `protocol` は、{written}。hozoc の `{version}` と合わない",
            plugin.plugin
        ))
    }

    fn manifest_path(&self, plugin: &Manifest) -> Result<String, Error> {
        Ok(manifest_path(plugin))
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
            .map(|relative| {
                let relative = folded(relative);
                VocabularyFile {
                    location: format!("{}/{relative}", plugin.dir),
                    path: format!("hozo:plugin/{}/{relative}", plugin.plugin),
                    manifest: manifest_path(plugin),
                }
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

    fn unmatched(&self, imported: &Vec<Imported>) -> Result<Vec<String>, Error> {
        Ok(imported
            .iter()
            .filter(|found| found.files.is_empty())
            .map(|found| found.pattern.clone())
            .collect())
    }

    fn rings(&self, reach: &Reach) -> Result<Vec<Ring>, Error> {
        Ok(projects::rings(reach))
    }

    fn faulty(&self, reach: &Reach) -> Result<Vec<String>, Error> {
        Ok(projects::faulty(reach))
    }

    fn blocked(&self, reach: &Reach, faults: &Vec<String>) -> Result<Vec<Blocked>, Error> {
        Ok(projects::blocked(reach, faults))
    }

    fn newly_blocked(&self, reach: &Reach, faults: &Vec<String>) -> Result<Vec<Blocked>, Error> {
        Ok(projects::newly_blocked(reach, faults))
    }

    fn readable(&self, reach: &Reach, faults: &Vec<String>) -> Result<Vec<Other>, Error> {
        Ok(projects::readable(reach, faults))
    }

    fn ring_message(&self, ring: &Ring) -> Result<String, Error> {
        Ok(projects::ring_message(ring))
    }

    fn blocked_message(&self, found: &Blocked, reach: &Reach) -> Result<String, Error> {
        Ok(projects::blocked_message(found, reach))
    }

    fn unmatched_message(&self, pattern: &String) -> Result<String, Error> {
        Ok(format!(
            "`hozo.imports` の {pattern:?} が、どのファイルにも合わない"
        ))
    }

    fn absent_message(&self, file: &String) -> Result<String, Error> {
        Ok(format!("{file} が見つからないので、書き出す単位がない"))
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

    fn lacking_message(&self, unit: &Unit) -> Result<String, Error> {
        Ok(format!(
            "{}に、`namespace`、`transpilers`、`out` のどれかが、ないか、空",
            units::label(unit)
        ))
    }

    fn outside_message(&self, unit: &Unit) -> Result<String, Error> {
        Ok(format!(
            "{}の `out` が、プロジェクトのルートの下のディレクトリでない（ルートからの相対パスで書く）",
            units::label(unit)
        ))
    }

    fn doubled_message(&self, unit: &Unit, name: &String) -> Result<String, Error> {
        Ok(format!(
            "{}の `transpilers` に、`{name}` を、二度書いている",
            units::label(unit)
        ))
    }

    fn transpiler_names(&self, units: &Vec<Unit>) -> Result<Vec<String>, Error> {
        let names = units.iter().flat_map(|unit| &unit.transpilers);
        Ok(names.cloned().collect())
    }

    fn stray_options(&self, unit: &Unit) -> Result<Vec<String>, Error> {
        Ok(units::stray_options(unit))
    }

    fn idle_options(
        &self,
        options: &TranspilerOptions,
        units: &Vec<Unit>,
    ) -> Result<Vec<String>, Error> {
        Ok(units::idle_options(options, units))
    }

    fn stray_option_message(&self, unit: &Unit, name: &String) -> Result<String, Error> {
        Ok(format!(
            "{}の `[emit.options.{name}]` の {name} が、その単位の `transpilers` にない",
            units::label(unit)
        ))
    }

    fn idle_option_message(&self, name: &String) -> Result<String, Error> {
        Ok(format!(
            "`[options.{name}]` の {name} が、どの単位の `transpilers` にもない"
        ))
    }

    fn overlaps(&self, units: &Vec<Unit>) -> Result<Vec<Overlap>, Error> {
        Ok(units::overlaps(units))
    }

    fn overlap_message(&self, found: &Overlap) -> Result<String, Error> {
        Ok(format!(
            "{}と、{}の `out` が、重なっている（同じディレクトリか、一方が、他方の下）",
            units::label(&found.first),
            units::label(&found.second)
        ))
    }

    fn resolved(&self, unit: &Unit, plugins: &Vec<Manifest>) -> Result<Resolved, Error> {
        Ok(units::resolved(unit, plugins))
    }

    fn shared_seams(&self, found: &Resolved) -> Result<Vec<String>, Error> {
        Ok(units::shared_seams(found))
    }

    fn unprovided_message(&self, found: &Resolved, name: &String) -> Result<String, Error> {
        Ok(format!(
            "{}の `transpilers` の {name} を提供するプラグインが、入っていない",
            units::label(&found.unit)
        ))
    }

    fn contested_message(&self, found: &Resolved, name: &String) -> Result<String, Error> {
        Ok(format!(
            "{}の `transpilers` の {name} を、二つ以上のプラグインが提供している",
            units::label(&found.unit)
        ))
    }

    fn mixed_message(&self, found: &Resolved) -> Result<String, Error> {
        Ok(units::mixed_message(found))
    }

    fn unlisted_message(&self, found: &Resolved, name: &String) -> Result<String, Error> {
        Ok(units::unlisted_message(found, name))
    }

    fn ambiguous_message(&self, found: &Resolved, name: &String) -> Result<String, Error> {
        Ok(units::ambiguous_message(found, name))
    }

    fn uninstalled_message(&self, found: &Resolved, name: &String) -> Result<String, Error> {
        Ok(units::uninstalled_message(found, name))
    }

    fn bases_message(&self, found: &Resolved) -> Result<String, Error> {
        Ok(units::bases_message(found))
    }

    fn shared_seam_message(&self, found: &Resolved, seam: &String) -> Result<String, Error> {
        Ok(units::shared_seam_message(found, seam))
    }

    fn sole_base(&self, found: &Resolved) -> Result<Option<String>, Error> {
        Ok(homes::sole_base(found))
    }

    fn settled(
        &self,
        loaded: &Loaded,
        each: &Vec<Resolved>,
        scoped: &Vec<Scoped>,
        declared: &Vec<Declared>,
    ) -> Result<NamespaceConfigs, Error> {
        Ok(outputs::settled(loaded, each, scoped, declared))
    }

    fn launchable(&self, plugins: &Vec<Manifest>) -> Result<Vec<Launchable>, Error> {
        Ok(outputs::launchable(plugins))
    }

    fn homes(&self, scoped: &Vec<Scoped>, declared: &Vec<Declared>) -> Result<Vec<Home>, Error> {
        Ok(homes::homes(scoped, declared))
    }

    fn homeless(
        &self,
        scoped: &Vec<Scoped>,
        declared: &Vec<Declared>,
        own: &Vec<Home>,
        abroad: &Vec<Abroad>,
    ) -> Result<Vec<Homeless>, Error> {
        Ok(homes::homeless(scoped, declared, own, abroad))
    }

    fn homeless_message(&self, found: &Homeless) -> Result<String, Error> {
        Ok(homes::homeless_message(found))
    }

    fn unsupported_by(&self, found: &Resolved) -> Result<Vec<String>, Error> {
        Ok(units::unsupported_by(found))
    }

    fn interpreted_by(&self, each: &Vec<Resolved>) -> Result<Vec<String>, Error> {
        Ok(units::interpreted_by(each))
    }

    fn unmatched_scope_message(&self, found: &Scoped) -> Result<String, Error> {
        let globs: Vec<String> = found
            .target
            .unit
            .scope
            .iter()
            .map(|glob| format!("{glob:?}"))
            .collect();
        Ok(format!(
            "{}の `in`（{}）が、読んだ仕様のファイルの、どれにも合わない",
            units::label(&found.target.unit),
            globs.join("、")
        ))
    }

    fn absent_namespaces(
        &self,
        scoped: &Vec<Scoped>,
        namespaces: &Vec<String>,
    ) -> Result<Vec<String>, Error> {
        Ok(units::absent_namespaces(scoped, namespaces))
    }

    fn absent_namespace_message(&self, name: &String) -> Result<String, Error> {
        Ok(format!(
            "`[[emit]]` の `namespace` の {name} も、その子孫の名前空間も、仕様にない"
        ))
    }
}

impl generated::AimCases for Config {
    fn matched(&self, v: &Scoped) -> Result<bool, Error> {
        Ok(!units::unmatched(v))
    }
    fn unmatched(&self, v: &Scoped) -> Result<bool, Error> {
        Ok(units::unmatched(v))
    }
}

impl generated::FilledCases for Config {
    fn complete(&self, v: &Unit) -> Result<bool, Error> {
        Ok(!units::lacking(v))
    }
    fn lacking(&self, v: &Unit) -> Result<bool, Error> {
        Ok(units::lacking(v))
    }
}

impl generated::PlacedCases for Config {
    fn inside(&self, v: &Unit) -> Result<bool, Error> {
        Ok(!units::outside(v))
    }
    fn outside(&self, v: &Unit) -> Result<bool, Error> {
        Ok(units::outside(v))
    }
}

impl generated::ShapeCases for Config {
    fn sound(&self, v: &Unit) -> Result<bool, Error> {
        Ok(units::sound(v))
    }
    fn flawed(&self, v: &Unit) -> Result<bool, Error> {
        Ok(!units::sound(v))
    }
}

impl generated::LanguagesCases for Config {
    fn uniform(&self, v: &Resolved) -> Result<bool, Error> {
        Ok(!units::mixed(v))
    }
    fn mixed(&self, v: &Resolved) -> Result<bool, Error> {
        Ok(units::mixed(v))
    }
}

impl generated::BasedCases for Config {
    fn unsettled(&self, v: &Resolved) -> Result<bool, Error> {
        Ok(units::unsettled(v))
    }
    fn single(&self, v: &Resolved) -> Result<bool, Error> {
        Ok(!units::unsettled(v) && v.bases.len() == 1)
    }
    fn baseless(&self, v: &Resolved) -> Result<bool, Error> {
        Ok(!units::unsettled(v) && v.bases.is_empty())
    }
    fn crowded(&self, v: &Resolved) -> Result<bool, Error> {
        Ok(!units::unsettled(v) && v.bases.len() >= 2)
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

impl generated::WrittenCases for Config {
    fn commanded(&self, v: &SourceFile) -> Result<bool, Error> {
        Ok(manifest::commanded(v))
    }
    fn outdated(&self, v: &SourceFile) -> Result<bool, Error> {
        Ok(!manifest::commanded(v) && manifest::outdated(v))
    }
    fn current(&self, v: &SourceFile) -> Result<bool, Error> {
        Ok(!manifest::commanded(v) && !manifest::outdated(v))
    }
}

impl generated::TitledCases for Config {
    fn matching(&self, v: &Manifest) -> Result<bool, Error> {
        Ok(v.name == v.plugin)
    }
    fn misnamed(&self, v: &Manifest) -> Result<bool, Error> {
        Ok(v.name != v.plugin)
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

/// `/` か `\\` で始まるか、英字一つと `:` で始まる綴り（Windows のドライブ）。OS によらない（CONFIG_REQ2）。
pub(crate) fn is_absolute(written: &str) -> bool {
    match written.as_bytes() {
        [b'/' | b'\\', ..] => true,
        [letter, b':', ..] => letter.is_ascii_alphabetic(),
        _ => false,
    }
}

/// 絶対パスを書いた鍵 `place` の診断の文（CFG_REQ3）。
pub(crate) fn absolute_message(place: &str, written: &str) -> String {
    format!("{place} の {written:?} が、絶対パス（プロジェクトのルートからの相対パスで書く）")
}

/// 相対パスの綴りを畳む: 空の要素と `.` を落とし、`<名前>/..` を消す。頭の `..` は残す（CONFIG_REQ5）。
fn folded(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    if parts.is_empty() {
        ".".to_string()
    } else {
        parts.join("/")
    }
}

/// パスがマニフェストのディレクトリ配下から外れるか。
fn strays(path: &str) -> bool {
    if path.is_empty() || is_absolute(path) {
        return true;
    }
    let mut depth = 0usize;
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => match depth.checked_sub(1) {
                Some(up) => depth = up,
                None => return true,
            },
            _ => depth += 1,
        }
    }
    false
}

pub fn ops() -> generated::Impl {
    let config = Rc::new(Config);
    generated::Impl::new(
        config.clone(),
        config.clone(),
        config.clone(),
        config.clone(),
        config.clone(),
        config.clone(),
        config.clone(),
        config.clone(),
        config.clone(),
        config.clone(),
        config,
    )
}

const MANIFEST: &str = "hozo-plugin.toml";

fn manifest_path(plugin: &Manifest) -> String {
    format!("{}/{MANIFEST}", plugin.dir)
}

const ROOT_KEYS: [&str; 4] = ["hozo", "lint", "options", "emit"];

const HOZO_KEYS: [&str; 7] = [
    "sources",
    "imports",
    "projects",
    "plugin_dirs",
    "vocabularies",
    "max_bindings",
    "max_nesting",
];

fn default_sources() -> Vec<String> {
    vec!["**/*.hozo".to_string()]
}

const DEFAULT_LIMITS: Limits = Limits {
    max_bindings: 5,
    max_nesting: 3,
};

fn level(text: &str) -> Option<Level> {
    match text {
        "off" => Some(Level::Off),
        "warning" => Some(Level::Warning),
        "error" => Some(Level::Error),
        _ => None,
    }
}

fn defaults(file: Option<String>, diagnostics: Vec<Diagnostic>) -> Loaded {
    Loaded {
        file,
        sources: default_sources(),
        imports: vec![],
        projects: vec![],
        plugin_dirs: vec![],
        vocabularies: vec![],
        units: vec![],
        options: TranspilerOptions(BTreeMap::new()),
        limits: DEFAULT_LIMITS,
        settings: vec![],
        diagnostics,
    }
}

/// 受理できない中身の診断（CFG_REQ3）。
fn rejected(path: &str, message: String) -> Diagnostic {
    Diagnostic {
        severity: Severity::Error,
        code: "CFG_REQ3".to_string(),
        message,
        file: Some(path.to_string()),
        range: None,
    }
}

pub(crate) fn strings(value: &toml::Value) -> Option<Vec<String>> {
    value
        .as_array()?
        .iter()
        .map(|item| item.as_str().map(str::to_string))
        .collect()
}

fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

fn name_of(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, name)| name)
}
