//! 単位（`[[emit]]`）とオプション（`[options]`）の読み込みと判定。

use crate::generated::{Manifest, Overlap, Resolved, Scoped, Transpiler, Unit};
use hozo_ir::generated::{Options, TranspilerOptions};
use std::collections::BTreeMap;

/// `[[emit]]` を読む（CONFIG_REQ18）。受理できない所は `reject` にメッセージを渡す。
pub(crate) fn read(root: &toml::Table, reject: &mut dyn FnMut(String)) -> Vec<Unit> {
    let Some(emit) = root.get("emit") else {
        return vec![];
    };
    let tables: Option<Vec<&toml::Table>> = emit
        .as_array()
        .and_then(|all| all.iter().map(toml::Value::as_table).collect());
    let Some(tables) = tables else {
        reject("`emit` が、テーブルの配列（`[[emit]]`）でない".to_string());
        return vec![];
    };
    let numbered = (1i64..).zip(tables);
    numbered
        .map(|(index, table)| unit(index, table, reject))
        .collect()
}

/// 拒否した鍵は、値を既定のままにして、名前を `rejected` に入れる（一度の実行で、単位の誤りをすべて返すため）。
/// `rejected` の並びは、テーブルが鍵を返す順（バイトの辞書順）。
fn unit(index: i64, table: &toml::Table, reject: &mut dyn FnMut(String)) -> Unit {
    let mut found = Unit {
        index,
        namespace: String::new(),
        transpilers: vec![],
        out: String::new(),
        options: TranspilerOptions(BTreeMap::new()),
        scope: vec![],
        rejected: vec![],
    };
    for (key, value) in table {
        let typed = match key.as_str() {
            "namespace" => text(value).map(|read| found.namespace = read),
            "out" => text(value).map(|read| found.out = read),
            "transpilers" => crate::strings(value).map(|read| found.transpilers = read),
            "in" => crate::strings(value).map(|read| {
                let absolute: Vec<&String> = read
                    .iter()
                    .filter(|glob| crate::is_absolute(glob))
                    .collect();
                for glob in &absolute {
                    let place = format!("{index} 番目の `[[emit]]` の `in`");
                    reject(crate::absolute_message(&place, glob));
                }
                if absolute.is_empty() {
                    found.scope = read;
                } else {
                    found.rejected.push(key.clone());
                }
            }),
            "options" => unit_options(value).map(|read| found.options = read),
            _ => {
                reject(format!(
                    "{index} 番目の `[[emit]]` の `{key}` は、知らない鍵"
                ));
                found.rejected.push(key.clone());
                continue;
            }
        };
        if typed.is_none() {
            reject(format!(
                "{index} 番目の `[[emit]]` の `{key}` の、値の型が違う"
            ));
            found.rejected.push(key.clone());
        }
    }
    found
}

fn refused(unit: &Unit, key: &str) -> bool {
    unit.rejected.iter().any(|each| each == key)
}

fn text(value: &toml::Value) -> Option<String> {
    value.as_str().map(str::to_string)
}

/// 単位の `options`。テーブルのテーブルでないか、JSON に写せない値を含めば `None`。
fn unit_options(value: &toml::Value) -> Option<TranspilerOptions> {
    let table = value.as_table()?;
    let each = table.iter();
    let read = each.map(|(name, options)| Some((name.clone(), option_table(options)?)));
    read.collect::<Option<_>>().map(TranspilerOptions)
}

/// オプションのテーブル一つ。テーブルでないか、JSON に写せない値を含めば `None`。
fn option_table(value: &toml::Value) -> Option<Options> {
    let each = value.as_table()?.iter();
    let read = each.map(|(key, value)| Some((key.clone(), json(value)?)));
    read.collect::<Option<_>>().map(Options)
}

/// JSON に写した値。日時と、`inf`、`nan` は `None`。
pub(crate) fn json(value: &toml::Value) -> Option<serde_json::Value> {
    use serde_json::Value;
    Some(match value {
        toml::Value::String(text) => Value::String(text.clone()),
        toml::Value::Integer(number) => Value::from(*number),
        toml::Value::Float(number) => Value::Number(serde_json::Number::from_f64(*number)?),
        toml::Value::Boolean(flag) => Value::Bool(*flag),
        toml::Value::Datetime(_) => return None,
        toml::Value::Array(items) => Value::Array(items.iter().map(json).collect::<Option<_>>()?),
        toml::Value::Table(table) => {
            let each = table.iter();
            let read = each.map(|(key, value)| Some((key.clone(), json(value)?)));
            Value::Object(read.collect::<Option<_>>()?)
        }
    })
}

/// `[options]` を読む（CONFIG_REQ19）。
pub(crate) fn read_options(
    root: &toml::Table,
    reject: &mut dyn FnMut(String),
) -> TranspilerOptions {
    let mut read = BTreeMap::new();
    let table = match root.get("options") {
        None => return TranspilerOptions(read),
        Some(toml::Value::Table(table)) => table,
        Some(_) => {
            reject("`options` が、テーブルでない".to_string());
            return TranspilerOptions(read);
        }
    };
    for (name, value) in table {
        match option_table(value) {
            Some(options) => {
                read.insert(name.clone(), options);
            }
            None => reject(format!(
                "`options.{name}` が、テーブルでないか、JSON に写せない値を含む"
            )),
        }
    }
    TranspilerOptions(read)
}

/// `out` を要素でたどった先。ルートより上に出れば `None`。
fn walked(out: &str) -> Option<Vec<&str>> {
    let mut at = Vec::new();
    for part in out.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                at.pop()?;
            }
            _ => at.push(part),
        }
    }
    Some(at)
}

pub(crate) fn lacking(unit: &Unit) -> bool {
    let missing = |key: &str, empty: bool| empty && !refused(unit, key);
    missing("namespace", unit.namespace.is_empty())
        || missing("out", unit.out.is_empty())
        || missing(
            "transpilers",
            unit.transpilers.is_empty() || unit.transpilers.iter().any(String::is_empty),
        )
}

pub(crate) fn outside(unit: &Unit) -> bool {
    if unit.out.is_empty() {
        return false;
    }
    crate::is_absolute(&unit.out) || walked(&unit.out).is_none_or(|at| at.is_empty())
}

fn doubles(unit: &Unit) -> bool {
    let names = &unit.transpilers;
    (1..names.len()).any(|at| names[..at].contains(&names[at]))
}

pub(crate) fn sound(unit: &Unit) -> bool {
    unit.rejected.is_empty() && !lacking(unit) && !outside(unit) && !doubles(unit)
}

pub(crate) fn label(unit: &Unit) -> String {
    format!(
        "{} 番目の `[[emit]]`（namespace = {:?}、out = {:?}）",
        unit.index, unit.namespace, unit.out
    )
}

pub(crate) fn stray_options(unit: &Unit) -> Vec<String> {
    if refused(unit, "transpilers") {
        return vec![];
    }
    let stray = |name: &&String| !unit.transpilers.contains(name);
    unit.options.0.keys().filter(stray).cloned().collect()
}

pub(crate) fn idle_options(options: &TranspilerOptions, units: &[Unit]) -> Vec<String> {
    let idle = |name: &&String| !units.iter().any(|unit| unit.transpilers.contains(name));
    options.0.keys().filter(idle).cloned().collect()
}

pub(crate) fn overlaps(units: &[Unit]) -> Vec<Overlap> {
    let within = |inner: &[&str], outer: &[&str]| inner.starts_with(outer);
    let mut found = Vec::new();
    for (at, first) in units.iter().enumerate() {
        for second in &units[at + 1..] {
            let (Some(a), Some(b)) = (walked(&first.out), walked(&second.out)) else {
                continue;
            };
            if within(&a, &b) || within(&b, &a) {
                found.push(Overlap {
                    first: first.clone(),
                    second: second.clone(),
                });
            }
        }
    }
    found
}

fn provides(plugin: &Manifest, name: &str) -> bool {
    plugin.transpilers.iter().any(|each| each.name == name)
}

fn add(names: &mut Vec<String>, name: &str) {
    if !names.iter().any(|each| each == name) {
        names.push(name.to_string());
    }
}

pub(crate) fn resolved(unit: &Unit, plugins: &[Manifest]) -> Resolved {
    let is_transpiler = |name: &str| plugins.iter().any(|plugin| provides(plugin, name));
    let is_plugin = |name: &str| plugins.iter().any(|plugin| plugin.plugin == name);
    let mut found = Resolved {
        unit: unit.clone(),
        unprovided: vec![],
        contested: vec![],
        certain: vec![],
        unlisted: vec![],
        ambiguous: vec![],
        uninstalled: vec![],
        bases: vec![],
    };
    for name in &unit.transpilers {
        let mut providers = plugins.iter().filter(|plugin| provides(plugin, name));
        match (providers.next(), providers.next()) {
            (None, _) => add(&mut found.unprovided, name),
            (Some(_), Some(_)) => add(&mut found.contested, name),
            (Some(only), None) => {
                let all = only.transpilers.iter();
                found
                    .certain
                    .extend(all.filter(|t| t.name == *name).cloned());
            }
        }
    }
    for transpiler in &found.certain {
        for name in &transpiler.requires {
            if !is_transpiler(name) {
                if !is_plugin(name) {
                    add(&mut found.uninstalled, name);
                }
                continue;
            }
            if !unit.transpilers.contains(name) {
                add(&mut found.unlisted, name);
            }
            let other = |plugin: &Manifest| plugin.plugin == *name && !provides(plugin, name);
            if plugins.iter().any(other) {
                add(&mut found.ambiguous, name);
            }
        }
    }
    let base =
        |transpiler: &&Transpiler| !transpiler.requires.iter().any(|name| is_transpiler(name));
    let bases = found.certain.iter().filter(base);
    found.bases = bases.map(|transpiler| transpiler.name.clone()).collect();
    found
}

pub(crate) fn mixed(found: &Resolved) -> bool {
    let mut languages = found.certain.iter().map(|each| &each.language);
    let first = languages.next();
    languages.any(|language| Some(language) != first)
}

pub(crate) fn unsettled(found: &Resolved) -> bool {
    !(found.unprovided.is_empty() && found.contested.is_empty() && found.uninstalled.is_empty())
}

pub(crate) fn shared_seams(found: &Resolved) -> Vec<String> {
    let count = |seam: &String| {
        let all = found.certain.iter();
        all.filter(|each| each.seams.contains(seam)).count()
    };
    let mut shared = Vec::new();
    for seam in found.certain.iter().flat_map(|each| &each.seams) {
        if count(seam) >= 2 {
            add(&mut shared, seam);
        }
    }
    shared
}

/// `certain` のうち、`requires` か `seams` に `name` を書いたトランスパイラの名前。
fn writers(found: &Resolved, name: &str) -> String {
    let wrote = |each: &&Transpiler| {
        each.requires.iter().any(|r| r == name) || each.seams.iter().any(|s| s == name)
    };
    let names: Vec<&str> = found
        .certain
        .iter()
        .filter(wrote)
        .map(|each| each.name.as_str())
        .collect();
    names.join("、")
}

pub(crate) fn unlisted_message(found: &Resolved, name: &str) -> String {
    format!(
        "{}の {} は、{name} を要るが、`transpilers` にない（依存するトランスパイラは、すべて `transpilers` に書く）",
        label(&found.unit),
        writers(found, name)
    )
}

pub(crate) fn ambiguous_message(found: &Resolved, name: &str) -> String {
    format!(
        "{}の {} が要る {name} は、トランスパイラの名前で、それを提供しない、別のプラグインの名前でもある（どちらを指すか、決められない）",
        label(&found.unit),
        writers(found, name)
    )
}

pub(crate) fn uninstalled_message(found: &Resolved, name: &str) -> String {
    format!(
        "{}の {} は、{name} を要るが、その名前のトランスパイラも、プラグインも、入っていない",
        label(&found.unit),
        writers(found, name)
    )
}

pub(crate) fn shared_seam_message(found: &Resolved, seam: &str) -> String {
    format!(
        "{}の、二つ以上のトランスパイラが、デコレータ {seam} の継ぎ目を書き出す: {}",
        label(&found.unit),
        writers(found, seam)
    )
}

pub(crate) fn mixed_message(found: &Resolved) -> String {
    let each = found.certain.iter();
    let languages: Vec<String> = each
        .map(|each| format!("{} は {:?}", each.name, each.language))
        .collect();
    format!(
        "{}のトランスパイラの `language` が、そろっていない: {}",
        label(&found.unit),
        languages.join("、")
    )
}

pub(crate) fn bases_message(found: &Resolved) -> String {
    let unit = label(&found.unit);
    if found.bases.is_empty() {
        return format!(
            "{unit}の `transpilers` に、ベース（`requires` に、トランスパイラへの依存がないトランスパイラ）が、一つもない"
        );
    }
    format!(
        "{unit}の `transpilers` に、ベース（`requires` に、トランスパイラへの依存がないトランスパイラ）が、二つ以上ある: {}",
        found.bases.join("、")
    )
}

pub(crate) fn unsupported_by(found: &Resolved) -> Vec<String> {
    let mut names = Vec::new();
    for name in found.certain.iter().flat_map(|each| &each.unsupported) {
        add(&mut names, name);
    }
    names
}

pub(crate) fn interpreted_by(each: &[Resolved]) -> Vec<String> {
    let mut names = Vec::new();
    for transpiler in each.iter().flat_map(|found| &found.certain) {
        for name in transpiler.interprets.iter().chain(&transpiler.seams) {
            add(&mut names, name);
        }
    }
    names
}

pub(crate) fn unmatched(found: &Scoped) -> bool {
    !found.target.unit.scope.is_empty() && found.files.is_empty()
}

pub(crate) fn absent_namespaces(scoped: &[Scoped], namespaces: &[String]) -> Vec<String> {
    let present = |name: &str| {
        let below = format!("{name}.");
        let mut all = namespaces.iter();
        all.any(|each| each == name || each.starts_with(&below))
    };
    let mut absent = Vec::new();
    for name in scoped.iter().map(|each| &each.target.unit.namespace) {
        if !present(name) {
            add(&mut absent, name);
        }
    }
    absent
}
