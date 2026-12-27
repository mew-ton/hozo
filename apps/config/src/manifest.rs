//! プラグインのマニフェスト（`hozo-plugin.toml`）を読む（CONFIG_REQ7、CONFIG_REQ33、CONFIG_REQ34）。

use std::collections::HashSet;

use hozo_common::generated::SourceFile;
use hozo_ir::generated::Options;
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

/// 読めない理由: 当たった決まりを言う、一つの文。
type Reason = String;

const ROOT_PLACE: &str = "ルート";
const TRANSPILER_PLACE: &str = "`[[transpiler]]` の表";

/// 型の呼び名。
fn called(kind: Kind) -> &'static str {
    match kind {
        Kind::Text => "文字列",
        Kind::Texts => "文字列の配列",
        Kind::Tables => "テーブルの配列",
        Kind::Table => "テーブル",
        Kind::Flag => "真偽値",
    }
}

/// どの鍵も `known` にあり、値の型が合うか。`place` は、表の呼び名。
fn shaped(table: &Table, known: &[(&str, Kind)], place: &str) -> Result<(), Reason> {
    for (key, value) in table {
        match known.iter().find(|(name, _)| name == key) {
            None => return Err(format!("{place}に、知らない鍵 `{key}` がある")),
            Some((_, kind)) if !fits(value, *kind) => {
                return Err(format!("{place}の鍵 `{key}` が、{}でない", called(*kind)));
            }
            Some(_) => {}
        }
    }
    Ok(())
}

/// 空でない文字列の鍵。
fn required<'t>(table: &'t Table, key: &str, place: &str) -> Result<&'t str, Reason> {
    text(table, key).ok_or_else(|| format!("{place}の鍵 `{key}` が、ないか、空"))
}

/// 並びの鍵に、空の文字列も、同じ要素の繰り返しも、ないこと。
fn listed(items: &[String], key: &str, place: &str) -> Result<(), Reason> {
    if distinct(items) {
        Ok(())
    } else {
        Err(format!(
            "{place}の鍵 `{key}` に、空の文字列か、同じ要素の繰り返しがある"
        ))
    }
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

/// `language_options` の値を、JSON に写す。写せない値があれば、読めない理由。
fn options(value: &Value) -> Result<Options, Reason> {
    let each = value.as_table().into_iter().flatten();
    let read = each.map(|(key, value)| Some((key.clone(), crate::units::json(value)?)));
    let read = read.collect::<Option<_>>();
    read.map(Options).ok_or_else(|| {
        format!("{TRANSPILER_PLACE}の鍵 `language_options` に、JSON に写せない値がある")
    })
}

fn transpiler(table: &Table) -> Result<Transpiler, Reason> {
    const PLACE: &str = TRANSPILER_PLACE;
    shaped(table, TRANSPILER, PLACE)?;
    let name = required(table, "name", PLACE)?.to_string();
    let language = required(table, "language", PLACE)?.to_string();
    let requires = texts(table, "requires");
    let seams = texts(table, "seams");
    let interprets = texts(table, "interprets");
    listed(&requires, "requires", PLACE)?;
    if requires.contains(&name) {
        return Err(format!(
            "{PLACE}の鍵 `requires` に、自分の名前 `{name}` がある"
        ));
    }
    listed(&seams, "seams", PLACE)?;
    listed(&interprets, "interprets", PLACE)?;
    if let Some(both) = interprets.iter().find(|fqn| seams.contains(fqn)) {
        return Err(format!(
            "{PLACE}の鍵 `seams` と `interprets` の両方に、`{both}` がある"
        ));
    }
    Ok(Transpiler {
        name,
        requires,
        language,
        seams,
        interprets,
        unsupported: texts(table, "unsupported"),
        language_options: table.get("language_options").map(options).transpose()?,
    })
}

/// 動かす口（`[[transpiler]]`、`[read]`、`[import]` の `formats`）があるか。
fn launched(root: &Table) -> bool {
    let formats = root.get("import").and_then(Value::as_table);
    !tables(root, "transpiler").is_empty()
        || root.contains_key("read")
        || formats.is_some_and(|table| !texts(table, "formats").is_empty())
}

fn sections(root: &Table) -> Result<(), Reason> {
    for (key, known) in [("read", READ), ("import", IMPORT), ("coverage", COVERAGE)] {
        if let Some(table) = root.get(key).and_then(Value::as_table) {
            shaped(table, known, &format!("`[{key}]` の表"))?;
        }
    }
    if let Some(table) = root.get("read").and_then(Value::as_table) {
        let namespaces = texts(table, "namespaces");
        if namespaces.is_empty() {
            return Err("`[read]` の表の鍵 `namespaces` が、ないか、空".to_string());
        }
        listed(&namespaces, "namespaces", "`[read]` の表")?;
    }
    Ok(())
}

/// マニフェストか、読めない理由。
pub(crate) fn read(file: &SourceFile) -> Result<Manifest, Reason> {
    let root: Table = match file.content.parse() {
        Ok(root) => root,
        Err(err) => return Err(format!("TOML として読めない（{}）", err.message())),
    };
    shaped(&root, ROOT, ROOT_PLACE)?;
    sections(&root)?;
    match root.get("wasm").and_then(Value::as_str) {
        Some(path) if strays(path) => {
            return Err(
                "ルートの鍵 `wasm` が、空か、マニフェストのディレクトリの中を指す相対パスでない"
                    .to_string(),
            );
        }
        None if launched(&root) => {
            return Err(
                "動かす口（`[[transpiler]]`、`[read]`、`[import]` の `formats`）があるのに、ルートの鍵 `wasm` がない"
                    .to_string(),
            );
        }
        _ => {}
    }
    let transpilers = tables(&root, "transpiler").into_iter().map(transpiler);
    let transpilers = transpilers.collect::<Result<Vec<Transpiler>, Reason>>()?;
    let mut names = HashSet::new();
    if let Some(twice) = transpilers.iter().find(|each| !names.insert(&each.name)) {
        return Err(format!(
            "同じ名前 `{}` の `[[transpiler]]` が、二つ以上ある",
            twice.name
        ));
    }
    let dir = parent(&file.path);
    Ok(Manifest {
        plugin: name_of(dir).to_string(),
        name: required(&root, "name", ROOT_PLACE)?.to_string(),
        protocol: root
            .get("protocol")
            .and_then(Value::as_str)
            .map(str::to_string),
        dir: dir.to_string(),
        vocabulary: texts(&root, "vocabulary"),
        transpilers,
        wasm: root.get("wasm").and_then(Value::as_str).map(str::to_string),
        reads: root
            .get("read")
            .and_then(Value::as_table)
            .map_or(Vec::new(), |table| texts(table, "namespaces")),
        contracts: texts(&root, "contracts"),
        coverage: root
            .get("coverage")
            .and_then(Value::as_table)
            .and_then(|table| table.get("enabled"))
            .and_then(Value::as_bool)
            .unwrap_or(false),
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
    let digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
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
