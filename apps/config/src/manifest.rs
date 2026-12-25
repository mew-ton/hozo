//! プラグインのマニフェスト（`hozo-plugin.toml`）を読む（CONFIG_REQ7、CONFIG_REQ33）。

use std::collections::HashSet;

use hozo_common::generated::SourceFile;
use toml::{Table, Value};

use crate::generated::{Manifest, Transpiler};
use crate::{name_of, parent, strays, strings};

/// 鍵の値の型。
#[derive(Clone, Copy)]
enum Kind {
    Text,
    Texts,
    Tables,
    Table,
    Flag,
}

const ROOT: &[(&str, Kind)] = &[
    ("name", Kind::Text),
    ("wasm", Kind::Text),
    ("protocol", Kind::Text),
    ("vocabulary", Kind::Texts),
    ("contracts", Kind::Texts),
    ("transpiler", Kind::Tables),
    ("read", Kind::Table),
    ("import", Kind::Table),
    ("coverage", Kind::Table),
];

const TRANSPILER: &[(&str, Kind)] = &[
    ("name", Kind::Text),
    ("language", Kind::Text),
    ("requires", Kind::Texts),
    ("seams", Kind::Texts),
    ("interprets", Kind::Texts),
    ("unsupported", Kind::Texts),
    ("language_options", Kind::Table),
];

const READ: &[(&str, Kind)] = &[("namespaces", Kind::Texts)];
const IMPORT: &[(&str, Kind)] = &[("formats", Kind::Texts)];
const COVERAGE: &[(&str, Kind)] = &[("enabled", Kind::Flag)];

/// なくした鍵: ルートの `command`（MAN_REQ5）。
const COMMAND: &str = "command";
/// なくした鍵: `[[transpiler]]` の `requires_vocabulary`（MAN_REQ6）。
const REQUIRES_VOCABULARY: &str = "requires_vocabulary";

fn fits(value: &Value, kind: Kind) -> bool {
    match kind {
        Kind::Text => value.is_str(),
        Kind::Texts => strings(value).is_some(),
        Kind::Tables => value
            .as_array()
            .is_some_and(|items| items.iter().all(Value::is_table)),
        Kind::Table => value.is_table(),
        Kind::Flag => value.is_bool(),
    }
}

/// どの鍵も `known` にあり、値の型が合うか。
fn shaped(table: &Table, known: &[(&str, Kind)]) -> bool {
    table.iter().all(|(key, value)| {
        let kind = known.iter().find(|(name, _)| name == key);
        kind.is_some_and(|(_, kind)| fits(value, *kind))
    })
}

fn texts(table: &Table, key: &str) -> Vec<String> {
    table.get(key).and_then(strings).unwrap_or_default()
}

fn text<'t>(table: &'t Table, key: &str) -> Option<&'t str> {
    table.get(key)?.as_str().filter(|value| !value.is_empty())
}

fn tables<'t>(table: &'t Table, key: &str) -> Vec<&'t Table> {
    let items = table.get(key).and_then(Value::as_array);
    items.map_or(Vec::new(), |items| {
        items.iter().filter_map(Value::as_table).collect()
    })
}

/// 空の文字列も、同じ要素の繰り返しも、ないか。
fn distinct(items: &[String]) -> bool {
    let mut seen = HashSet::new();
    items
        .iter()
        .all(|item| !item.is_empty() && seen.insert(item))
}

fn transpiler(table: &Table) -> Option<Transpiler> {
    if !shaped(table, TRANSPILER) {
        return None;
    }
    let name = text(table, "name")?.to_string();
    let requires = texts(table, "requires");
    let seams = texts(table, "seams");
    let interprets = texts(table, "interprets");
    let sound = distinct(&requires)
        && !requires.contains(&name)
        && distinct(&seams)
        && distinct(&interprets)
        && !interprets.iter().any(|fqn| seams.contains(fqn));
    sound.then_some(Transpiler {
        name,
        requires,
        language: text(table, "language")?.to_string(),
        seams,
        interprets,
        unsupported: texts(table, "unsupported"),
    })
}

/// 動かす口（`[[transpiler]]`、`[read]`、`[import]` の `formats`）があるか。
fn launched(root: &Table) -> bool {
    let formats = root.get("import").and_then(Value::as_table);
    !tables(root, "transpiler").is_empty()
        || root.contains_key("read")
        || formats.is_some_and(|table| !texts(table, "formats").is_empty())
}

fn sections(root: &Table) -> bool {
    let part = |key: &str, known: &[(&str, Kind)]| match root.get(key).and_then(Value::as_table) {
        Some(table) => shaped(table, known),
        None => true,
    };
    let read = match root.get("read").and_then(Value::as_table) {
        Some(table) => {
            let namespaces = texts(table, "namespaces");
            !namespaces.is_empty() && distinct(&namespaces)
        }
        None => true,
    };
    part("read", READ) && part("import", IMPORT) && part("coverage", COVERAGE) && read
}

pub(crate) fn manifest(file: &SourceFile) -> Option<Manifest> {
    let root: Table = file.content.parse().ok()?;
    if !shaped(&root, ROOT) || !sections(&root) {
        return None;
    }
    let wasm = match root.get("wasm").and_then(Value::as_str) {
        Some(path) => !strays(path),
        None => !launched(&root),
    };
    let transpilers = tables(&root, "transpiler").into_iter().map(transpiler);
    let transpilers = transpilers.collect::<Option<Vec<Transpiler>>>()?;
    let mut names = HashSet::new();
    if !wasm || !transpilers.iter().all(|each| names.insert(&each.name)) {
        return None;
    }
    let dir = parent(&file.path);
    Some(Manifest {
        plugin: name_of(dir).to_string(),
        name: text(&root, "name")?.to_string(),
        protocol: root
            .get("protocol")
            .and_then(Value::as_str)
            .map(str::to_string),
        dir: dir.to_string(),
        vocabulary: texts(&root, "vocabulary"),
        transpilers,
    })
}

/// ルートに、鍵 `command` があるか。
pub(crate) fn commanded(file: &SourceFile) -> bool {
    let root = file.content.parse::<Table>();
    root.is_ok_and(|root| root.contains_key(COMMAND))
}

/// `[[transpiler]]` のどれかに、鍵 `requires_vocabulary` があるか。
pub(crate) fn outdated(file: &SourceFile) -> bool {
    let root = file.content.parse::<Table>();
    root.is_ok_and(|root| {
        let each = tables(&root, "transpiler");
        each.iter()
            .any(|table| table.contains_key(REQUIRES_VOCABULARY))
    })
}

/// 版の綴り `<大きい版>.<小さい版>` を、数にする。
fn version(spelled: &str) -> Option<(u64, u64)> {
    let (major, minor) = spelled.split_once('.')?;
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    if !digits(major) || !digits(minor) {
        return None;
    }
    Some((major.parse().ok()?, minor.parse().ok()?))
}

/// プラグインの版 `protocol` が、`host` と合うか（MAN_REQ1）。
pub(crate) fn accepts(host: &str, protocol: Option<&str>) -> bool {
    let (Some(host), Some(plugin)) = (version(host), protocol.and_then(version)) else {
        return false;
    };
    match host.0 {
        0 => plugin == host,
        _ => plugin.0 == host.0 && plugin.1 <= host.1,
    }
}
