use super::*;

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

/// 相対パスの綴りを畳む: 空の要素と `.` を落とし、`<名前>/..` を消す。頭の `..` は残す（CONFIG_REQ5）。
pub(super) fn folded(path: &str) -> String {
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
pub(super) fn strays(path: &str) -> bool {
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

pub(super) const MANIFEST: &str = "hozo-plugin.toml";

pub(super) fn manifest_path(plugin: &Manifest) -> String {
    format!("{}/{MANIFEST}", plugin.dir)
}

pub(super) const ROOT_KEYS: [&str; 4] = ["hozo", "lint", "options", "emit"];

pub(super) const HOZO_KEYS: [&str; 7] = [
    "sources",
    "imports",
    "projects",
    "plugin_dirs",
    "vocabularies",
    "max_bindings",
    "max_nesting",
];

pub(super) fn default_sources() -> Vec<String> {
    vec!["**/*.hozo".to_string()]
}

pub(super) const DEFAULT_LIMITS: Limits = Limits {
    max_bindings: 5,
    max_nesting: 3,
};

pub(super) fn level(text: &str) -> Option<Level> {
    match text {
        "off" => Some(Level::Off),
        "warning" => Some(Level::Warning),
        "error" => Some(Level::Error),
        _ => None,
    }
}

pub(super) fn defaults(file: Option<String>, diagnostics: Vec<Diagnostic>) -> Loaded {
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
pub(super) fn rejected(path: &str, message: String) -> Diagnostic {
    Diagnostic {
        severity: Severity::Error,
        code: "CFG_REQ3".to_string(),
        message,
        file: Some(path.to_string()),
        range: None,
    }
}

pub(super) fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

pub(super) fn name_of(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, name)| name)
}
