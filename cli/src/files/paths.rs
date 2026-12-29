use super::*;

pub(super) const CONFIG: &str = "hozo.toml";

pub(super) const MANIFEST: &str = "hozo-plugin.toml";

impl Files {
    pub(crate) fn new(root: &Path) -> Files {
        Files::overlaid(root, &[])
    }

    /// `documents`（起点からの相対パスか、絶対パスと、中身）を、ディスクの中身より優先して読む。
    pub(crate) fn overlaid(root: &Path, documents: &[(String, String)]) -> Files {
        let place = |path: &String| std::path::absolute(root.join(path)).ok();
        let overlay = documents
            .iter()
            .filter_map(|(path, content)| Some((collapsed(&place(path)?), content.clone())))
            .collect();
        Files {
            root: root.to_path_buf(),
            overlay: Rc::new(overlay),
        }
    }

    /// 作業ディレクトリ相対の通常ファイルパス一覧（`/` 区切り・辞書順。シンボリックリンクは除外）。
    pub(super) fn paths(&self) -> io::Result<Vec<String>> {
        let mut paths = Vec::new();
        walk(&self.root, "", None, &mut paths)?;
        paths.sort();
        Ok(paths)
    }

    /// 畳んだ glob `pattern` に一致する通常ファイルのパス（辞書順。`../` で作業ディレクトリの外も指す）。
    pub(super) fn matching(&self, pattern: &str) -> Result<Vec<String>, Error> {
        // glob として読めない綴りは、どのファイルにも一致しない。
        let Ok(compiled) = Pattern::new(pattern) else {
            return Ok(Vec::new());
        };
        let parts: Vec<&str> = pattern.split('/').collect();
        let fixed = parts.iter().take_while(|part| !has_meta(part)).count();
        let whole = fixed == parts.len();
        // メタ文字のない先頭のディレクトリは、シンボリックリンクを通らない。
        let dirs = if whole { fixed - 1 } else { fixed };
        for end in 1..=dirs {
            if !is_dir(&self.root.join(parts[..end].join("/"))).map_err(Error::other)? {
                return Ok(Vec::new());
            }
        }
        if whole {
            let found = is_file(&self.root.join(pattern)).map_err(Error::other)?;
            return Ok(found.then(|| pattern.to_string()).into_iter().collect());
        }
        // メタ文字のない先頭のディレクトリだけを歩く。`**` がなければ、glob の要素の数より深くは合わない。
        let base = parts[..fixed].join("/");
        let depth = (!parts.contains(&"**")).then(|| parts.len() - fixed);
        let prefix = if base.is_empty() {
            String::new()
        } else {
            format!("{base}/")
        };
        let mut paths = Vec::new();
        walk(&self.root.join(&base), &prefix, depth, &mut paths).map_err(Error::other)?;
        paths.retain(|path| compiled.matches_with(path, OPTIONS));
        paths.sort();
        Ok(paths)
    }

    pub(super) fn read(&self, path: String) -> io::Result<SourceFile> {
        let place = self.root.join(&path);
        let disk = fs::read_to_string(&place)?;
        let open = self.overlay.get(&collapsed(&std::path::absolute(&place)?));
        let content = open.cloned().unwrap_or(disk);
        Ok(SourceFile { path, content })
    }

    /// シンボリックリンクも、あるものに数える。
    pub(super) fn exists(&self, path: &str) -> bool {
        fs::symlink_metadata(self.root.join(path)).is_ok()
    }

    pub(super) fn read_all(&self, paths: Vec<String>) -> Result<Vec<SourceFile>, Error> {
        paths
            .into_iter()
            .map(|path| self.read(path).map_err(Error::other))
            .collect()
    }

    /// glob に一致し `excluded` 配下にない通常ファイル（辞書順・重複なし。パスは起点からの相対）。
    pub(super) fn sources(
        &self,
        patterns: &[String],
        excluded: &[String],
    ) -> Result<Vec<SourceFile>, Error> {
        let patterns = patterns
            .iter()
            .filter(|p| !hozo_config::is_absolute(p))
            .filter_map(|p| folded(p))
            .map(|p| Pattern::new(&p).map_err(Error::other))
            .collect::<Result<Vec<Pattern>, Error>>()?;
        let mut paths = self.paths().map_err(Error::other)?;
        paths.retain(|path| {
            patterns.iter().any(|p| p.matches_with(path, OPTIONS))
                && !excluded.iter().any(|dir| under(path, dir))
        });
        self.read_all(paths)
    }

    /// glob ごとに、一致し `excluded` 配下にない通常ファイル（辞書順。パスは起点からの相対）。
    pub(super) fn imported(
        &self,
        patterns: &[String],
        excluded: &[String],
    ) -> Result<Vec<Imported>, Error> {
        let mut imported = Vec::new();
        for pattern in patterns {
            let folded = folded(pattern).filter(|_| !hozo_config::is_absolute(pattern));
            let mut paths = match folded {
                Some(folded) => self.matching(&folded)?,
                None => Vec::new(),
            };
            paths.retain(|path| !excluded.iter().any(|dir| under(path, dir)));
            imported.push(Imported {
                pattern: pattern.clone(),
                files: self.read_all(paths)?,
            });
        }
        Ok(imported)
    }

    /// 起点を、今の起点からの相対パス `root` にした読み取り。
    pub(super) fn rooted(&self, root: &str) -> Files {
        Files {
            root: self.root.join(root),
            overlay: self.overlay.clone(),
        }
    }

    /// 起点の絶対パスを、`.` と `..` を畳んだ要素の並びにする。
    pub(super) fn absolute(&self) -> io::Result<Vec<OsString>> {
        Ok(collapsed(&std::path::absolute(&self.root)?))
    }
}

/// `.` と `..` を畳んだ、通常の要素の並び（ルートより上には出ない）。
pub(super) fn collapsed(path: &Path) -> Vec<OsString> {
    let mut parts = Vec::new();
    for part in path.components() {
        match part {
            Component::Normal(name) => parts.push(name.to_os_string()),
            Component::ParentDir => {
                parts.pop();
            }
            _ => {}
        }
    }
    parts
}

/// 絶対パス `path` の、頭（Windows のドライブと、ルートのディレクトリ）。
pub(super) fn anchor(path: &Path) -> PathBuf {
    let head = path.components();
    head.take_while(|part| matches!(part, Component::Prefix(_) | Component::RootDir))
        .collect()
}

/// `file` のパス（`root` からの相対パス）を、`root` の起点からの相対パスにする。
pub(super) fn rebased(root: &str, file: SourceFile) -> SourceFile {
    let path = folded(&format!("{root}/{}", file.path)).unwrap_or_default();
    SourceFile { path, ..file }
}

/// `dir` の下の通常ファイルを集める。`depth` があれば、その段数より深くは下りない（1 は直下だけ）。
pub(super) fn walk(
    dir: &Path,
    prefix: &str,
    depth: Option<usize>,
    paths: &mut Vec<String>,
) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name().into_string().map_err(|name| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{prefix}{}: 名前が UTF-8 でない", name.to_string_lossy()),
            )
        })?;
        let kind = entry.file_type()?;
        if kind.is_dir() {
            if depth != Some(1) {
                let deeper = depth.map(|depth| depth - 1);
                walk(&entry.path(), &format!("{prefix}{name}/"), deeper, paths)?;
            }
        } else if kind.is_file() {
            paths.push(format!("{prefix}{name}"));
        }
    }
    Ok(())
}

/// 読めなかった理由の綴り。
pub(super) fn reason(e: &io::Error) -> String {
    if e.kind() == io::ErrorKind::NotFound {
        "no such file or directory".to_string()
    } else {
        e.to_string()
    }
}
