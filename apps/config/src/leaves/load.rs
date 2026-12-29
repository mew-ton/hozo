use super::*;

#[allow(clippy::too_many_lines)]
pub(super) fn load(file: &Option<SourceFile>) -> Result<Loaded, Error> {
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
