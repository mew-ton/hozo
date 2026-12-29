use super::*;

pub(super) type Got<T> = Result<T, Error>;
pub(super) type Then<T> = Option<Box<dyn Fn(&Got<T>)>>;

pub(super) fn then<T>(check: impl Fn(&Got<T>) + 'static) -> Then<T> {
    Some(Box::new(check))
}

/// 葉が返した値。誤りなら、落とす。
pub(super) fn value<T>(got: &Got<T>) -> &T {
    match got {
        Ok(value) => value,
        Err(err) => panic!("want a value, got {err}"),
    }
}

pub(super) fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(ToString::to_string).collect()
}

pub(super) fn source(path: &str, content: &str) -> SourceFile {
    SourceFile {
        path: path.to_string(),
        content: content.to_string(),
    }
}

/// 診断: 位置は、始まりだけを決める（終わりは、始まりと同じ）。
pub(super) fn diagnostic(
    severity: Severity,
    code: &str,
    message: &str,
    file: Option<&str>,
    start: Option<(i64, i64)>,
) -> Diagnostic {
    let at = |(line, col)| Position { line, col };
    Diagnostic {
        severity,
        code: code.to_string(),
        message: message.to_string(),
        file: file.map(ToString::to_string),
        range: start.map(|start| Range {
            start: at(start),
            end: at(start),
        }),
    }
}

pub(super) fn error(code: &str, file: Option<&str>, start: Option<(i64, i64)>) -> Diagnostic {
    diagnostic(Severity::Error, code, "m", file, start)
}

pub(super) fn warning(code: &str) -> Diagnostic {
    diagnostic(Severity::Warning, code, "m", Some("a.hozo"), Some((1, 1)))
}

/// 診断の「ファイル、始まり、エラーコード、メッセージ」。
pub(super) type Key<'a> = (Option<&'a str>, Option<(i64, i64)>, &'a str, &'a str);

pub(super) fn key(each: &Diagnostic) -> Key<'_> {
    let start = each.range.as_ref().map(|r| (r.start.line, r.start.col));
    (each.file.as_deref(), start, &each.code, &each.message)
}

pub(super) fn keys(found: &[Diagnostic]) -> Vec<Key<'_>> {
    found.iter().map(key).collect()
}

/// 設定のファイルがないときの、読んだ設定。
pub(super) fn loaded() -> Loaded {
    hozo_config::ops().load(&None).unwrap()
}

/// `projects` が、引数のものの、読んだ設定。
pub(super) fn reading(projects: &[&str]) -> Loaded {
    Loaded {
        projects: strings(projects),
        ..loaded()
    }
}

pub(super) fn target(index: i64, namespace: &str) -> Target {
    Target {
        unit: Unit {
            index,
            namespace: namespace.to_string(),
            transpilers: strings(&["go"]),
            out: format!("gen/{namespace}"),
            options: TranspilerOptions(Default::default()),
            scope: strings(&["nothing/*"]),
            rejected: vec![],
        },
        unsupported: vec![],
        base: Some("go".to_string()),
    }
}

/// 読む語彙のファイル: プラグイン `plugin`（`plugins/<plugin>/`）が配る `name`。
pub(super) fn vocabulary(plugin: &str, name: &str) -> VocabularyFile {
    VocabularyFile {
        location: format!("plugins/{plugin}/{name}"),
        path: format!("hozo:plugin/{plugin}/{name}"),
        manifest: format!("plugins/{plugin}/hozo-plugin.toml"),
    }
}

pub(super) fn paths(files: &[SourceFile]) -> Vec<&str> {
    files.iter().map(|file| file.path.as_str()).collect()
}

/// 葉 `reached` が呼ぶ相手のにせもの。
#[derive(Default)]
pub(super) struct Roads {
    /// 「起点のディレクトリ、書いた綴り」ごとの、たどった先
    pub(super) located: Vec<((&'static str, &'static str), Located)>,
    /// ディレクトリごとの、開いた結果
    pub(super) openings: Vec<(&'static str, Opening)>,
    /// `opened` に渡ったディレクトリ。呼んだ順
    pub(super) opens: Rc<RefCell<Vec<String>>>,
}

impl ReachedCalls for Roads {
    fn project_at(&self, from: &String, written: &String) -> Got<Located> {
        let hit = |((at, name), _): &&((&str, &str), Located)| at == from && name == written;
        let found = self.located.iter().find(hit);
        Ok(found
            .unwrap_or_else(|| panic!("no road from {from} by {written}"))
            .1
            .clone())
    }

    fn opened(&self, dir: &String, _file: &SourceFile) -> Got<Opening> {
        self.opens.borrow_mut().push(dir.clone());
        let found = self.openings.iter().find(|(at, _)| at == dir);
        Ok(found
            .unwrap_or_else(|| panic!("nothing to open at {dir}"))
            .1
            .clone())
    }
}

pub(super) fn located(dir: &str, configured: bool) -> Located {
    let path = match dir {
        "." => "hozo.toml".to_string(),
        dir => format!("{dir}/hozo.toml"),
    };
    Located {
        dir: dir.to_string(),
        file: configured.then(|| source(&path, "")),
    }
}

/// 葉 `owners` が呼ぶ相手のにせもの。
///
/// 持ち主の名前を、呼び出しの間で運ぶ: 設定のファイルの中身、`load` が返す設定の `options`、`units` が返す単位の名前空間。
#[derive(Default)]
pub(super) struct Owners {
    /// `hozo.toml` を持つプラグインのディレクトリ
    pub(super) configured: Vec<&'static str>,
    /// `load` が error の診断を返す持ち主
    pub(super) misloaded: Vec<&'static str>,
    /// `units` が error の診断を返す持ち主
    pub(super) misconfigured: Vec<&'static str>,
    /// `homes` が置き場を返さず、`outputs` が設定を返さない持ち主
    pub(super) homeless: Vec<&'static str>,
    /// `units` が返す、一つ目の単位の `in`。二つ目の単位の `in` は、空
    pub(super) scope: Vec<&'static str>,
    pub(super) seen: Rc<RefCell<Seen>>,
}

/// にせもの `Owners` に渡ったもの。呼んだ順。
#[derive(Default)]
pub(super) struct Seen {
    /// `manifest_files` に渡った、探すディレクトリ
    pub(super) dirs: Vec<Vec<String>>,
    /// `units` に渡った、マニフェストのパス
    pub(super) units: Vec<Vec<String>>,
    /// `homes` に渡った、単位ごとの対象のファイルと、宣言
    pub(super) homes: Vec<(Vec<Scoped>, Vec<Declared>)>,
    /// `outputs` に渡った、設定の `plugin_dirs`、マニフェストのパス、単位ごとの対象のファイル、宣言
    pub(super) outputs: Vec<Configured>,
}

pub(super) type Configured = (Vec<String>, Vec<String>, Vec<Scoped>, Vec<Declared>);

/// どの持ち主の設定も、`plugin_dirs` は、これ。
pub(super) const OWNER_DIRS: &[&str] = &["deps"];

impl OwnersCalls for Owners {
    fn config_at(&self, dir: &String) -> Got<Option<SourceFile>> {
        let name = dir.rsplit('/').next().unwrap();
        let found = self.configured.contains(&name);
        Ok(found.then(|| source(&format!("{dir}/hozo.toml"), name)))
    }

    fn manifest_files(&self, dirs: &Vec<String>) -> Got<Vec<SourceFile>> {
        self.seen.borrow_mut().dirs.push(dirs.clone());
        let found = format!("{}/found/hozo-plugin.toml", dirs[0]);
        Ok(vec![source(&found, "")])
    }

    fn load(&self, file: &Option<SourceFile>) -> Got<Loaded> {
        let owner = file.as_ref().unwrap().content.clone();
        let broken = self.misloaded.contains(&owner.as_str());
        Ok(Loaded {
            plugin_dirs: strings(OWNER_DIRS),
            options: TranspilerOptions([(owner, Options(Default::default()))].into()),
            diagnostics: if broken {
                vec![error("CFG_REQ4", None, None)]
            } else {
                vec![warning("CFG_REQ6")]
            },
            ..loaded()
        })
    }

    fn units(&self, loaded: &Loaded, manifests: &Vec<SourceFile>) -> Got<Units> {
        let owner = loaded.options.0.keys().next().unwrap().as_str();
        let found = manifests.iter().map(|file| file.path.clone()).collect();
        let mut seen = self.seen.borrow_mut();
        seen.units.push(found);
        let mut first = target(1, owner);
        let mut second = target(2, &format!("{owner}.sub"));
        if !self.scope.is_empty() {
            first.unit.scope = strings(&self.scope);
            second.unit.scope = vec![];
        }
        Ok(Units {
            targets: vec![first, second],
            interpreted: vec![],
            diagnostics: if self.misconfigured.contains(&owner) {
                vec![error("CFG_REQ7", None, None)]
            } else {
                vec![warning("CFG_REQ6")]
            },
        })
    }

    fn homes(&self, scoped: &Vec<Scoped>, declared: &Vec<Declared>) -> Got<Vec<Home>> {
        let owner = scoped[0].target.unit.namespace.clone();
        let mut seen = self.seen.borrow_mut();
        seen.homes.push((scoped.clone(), declared.clone()));
        if self.homeless.contains(&owner.as_str()) {
            return Ok(vec![]);
        }
        Ok(vec![home(&owner)])
    }
}

impl Owners {
    /// `outputs` のにせもの: 単位ごとに、その `namespace` の設定一つ。
    pub(super) fn outputs(
        &self,
        loaded: &Loaded,
        manifests: &[SourceFile],
        scoped: &[Scoped],
        declared: &[Declared],
    ) -> Got<Outputs> {
        let found = manifests.iter().map(|file| file.path.clone()).collect();
        let mut seen = self.seen.borrow_mut();
        let dirs = loaded.plugin_dirs.clone();
        seen.outputs
            .push((dirs, found, scoped.to_vec(), declared.to_vec()));
        let owner = scoped[0].target.unit.namespace.as_str();
        let each = scoped.iter().map(|one| {
            let unit = &one.target.unit;
            let clean = config(unit.index, &unit.namespace);
            let unfolded = NamespaceConfig {
                out: format!("./x/../{}", clean.out),
                dir: clean.dir.replace('/', "//"),
                ..clean
            };
            (unit.namespace.clone(), vec![unfolded])
        });
        let kept = each.filter(|_| !self.homeless.contains(&owner));
        Ok(Outputs {
            namespaces: NamespaceConfigs(kept.collect()),
            plugins: vec![],
        })
    }
}
