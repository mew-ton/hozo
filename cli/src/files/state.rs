use super::*;

impl FilesState for Files {
    fn placed(&self, paths: &Vec<String>) -> Result<Vec<Placed>, Error> {
        let place = |path: &String| {
            let at = self.root.join(path);
            let found = fs::symlink_metadata(&at).is_ok_and(|meta| meta.is_file());
            let bytes = if found { fs::read(&at).ok() } else { None };
            Placed {
                path: path.clone(),
                found,
                content: bytes.and_then(|bytes| String::from_utf8(bytes).ok()),
            }
        };
        Ok(paths.iter().map(place).collect())
    }

    fn coverage_source(&self, path: &String) -> Result<Source, Error> {
        let at = self.root.join(path);
        let (content, failure) = match fs::read(&at) {
            Ok(bytes) => (String::from_utf8(bytes).ok(), None),
            Err(e) => (None, Some(reason(&e))),
        };
        Ok(Source {
            shown: path.clone(),
            path: at.to_string_lossy().into_owned(),
            content,
            failure,
        })
    }

    fn recorded(&self, dirs: &Vec<String>) -> Result<Vec<Record>, Error> {
        let record = |dir: &String| {
            let listed = fs::read_to_string(self.root.join(dir).join(RECORD)).ok();
            let paths: Vec<String> = listed
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or_default();
            let kept = paths.iter().filter_map(|path| folded(path));
            Record {
                dir: dir.clone(),
                paths: kept.filter(|path| self.exists(path)).collect(),
            }
        };
        Ok(dirs.iter().map(record).collect())
    }

    fn remove(&self, stale: &Vec<Stale>) -> Result<(), Error> {
        for one in stale {
            match fs::remove_file(self.root.join(&one.path)) {
                Ok(()) => {}
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                Err(e) => return Err(failed(&one.path, "消せない", e)),
            }
            let mut dir = Path::new(&one.path).parent();
            while let Some(parent) =
                dir.filter(|parent| beneath(&parent.to_string_lossy(), &one.dir))
            {
                // 空でないディレクトリは、消せずに残る。
                if fs::remove_dir(self.root.join(parent)).is_err() {
                    break;
                }
                dir = parent.parent();
            }
        }
        Ok(())
    }

    fn write(&self, written: &Vec<SourceFile>) -> Result<(), Error> {
        for file in written {
            let path = self.root.join(&file.path);
            if fs::read(&path).is_ok_and(|old| old == file.content.as_bytes()) {
                continue;
            }
            let failed = |e: io::Error| failed(&file.path, "書けない", e);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).map_err(failed)?;
            }
            fs::write(&path, &file.content).map_err(failed)?;
        }
        Ok(())
    }

    fn is_empty(&self) -> Result<bool, Error> {
        Ok(self.paths().map_err(Error::other)?.is_empty())
    }

    fn get(&self) -> Result<Vec<SourceFile>, Error> {
        self.read_all(self.paths().map_err(Error::other)?)
    }

    /// 作業ディレクトリの `hozo.toml`（通常ファイルのみ）。
    fn config_file(&self) -> Result<Option<SourceFile>, Error> {
        match fs::symlink_metadata(self.root.join(CONFIG)) {
            Ok(meta) if meta.is_file() => self
                .read(CONFIG.to_string())
                .map(Some)
                .map_err(Error::other),
            Ok(_) => Ok(None),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(Error::other(e)),
        }
    }

    /// ディレクトリ `dir` の `hozo.toml`（通常ファイルのみ）。
    fn config_at(&self, dir: &String) -> Result<Option<SourceFile>, Error> {
        let path = format!("{dir}/{CONFIG}");
        match fs::symlink_metadata(self.root.join(&path)) {
            Ok(meta) if meta.is_file() => self.read(path).map(Some).map_err(Error::other),
            Ok(_) => Ok(None),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(Error::other(e)),
        }
    }

    /// glob に一致し `excluded` 配下にない通常ファイルを辞書順・重複なしで返す。
    fn source_files(
        &self,
        root: &String,
        patterns: &Vec<String>,
        excluded: &Vec<String>,
    ) -> Result<Vec<SourceFile>, Error> {
        let base = self.rooted(root);
        let found = base.sources(patterns, excluded)?;
        Ok(found.into_iter().map(|file| rebased(root, file)).collect())
    }

    /// glob ごとに、一致し `excluded` 配下にない通常ファイルを辞書順で返す。
    fn imported_files(
        &self,
        root: &String,
        patterns: &Vec<String>,
        excluded: &Vec<String>,
    ) -> Result<Vec<Imported>, Error> {
        let base = self.rooted(root);
        let found = base.imported(patterns, excluded)?;
        Ok(found
            .into_iter()
            .map(|each| Imported {
                pattern: each.pattern,
                files: each
                    .files
                    .into_iter()
                    .map(|file| rebased(root, file))
                    .collect(),
            })
            .collect())
    }

    /// 絶対パスで畳んだ綴りを、作業ディレクトリからの相対パスに戻す（`/` 始まりの `written` は、どこも指さない）。
    fn project_at(&self, from: &String, written: &String) -> Result<Located, Error> {
        if hozo_config::is_absolute(written) {
            return Ok(Located {
                dir: written.clone(),
                file: None,
            });
        }
        let cwd = self.absolute().map_err(Error::other)?;
        let mut target = cwd.clone();
        for part in [from, written].iter().flat_map(|path| path.split('/')) {
            match part {
                "" | "." => {}
                ".." => {
                    target.pop();
                }
                name => target.push(OsString::from(name)),
            }
        }
        let shared = cwd.iter().zip(&target).take_while(|(a, b)| a == b).count();
        let mut parts = vec!["..".to_string(); cwd.len() - shared];
        parts.extend(
            target[shared..]
                .iter()
                .map(|part| part.to_string_lossy().into_owned()),
        );
        let dir = if parts.is_empty() {
            ".".to_string()
        } else {
            parts.join("/")
        };
        let mut real = true;
        let mut at = anchor(&std::path::absolute(&self.root).map_err(Error::other)?);
        at.extend(&target[..shared]);
        for part in &target[shared..] {
            at.push(part);
            real = real && is_dir(&at).map_err(Error::other)?;
        }
        let path = folded(&format!("{dir}/{CONFIG}")).unwrap_or_default();
        let file = if real && is_file(&self.root.join(&path)).map_err(Error::other)? {
            Some(self.read(path).map_err(Error::other)?)
        } else {
            None
        };
        Ok(Located { dir, file })
    }

    /// `dirs` 順に直下サブディレクトリ（辞書順）の `hozo-plugin.toml` を読む。存在しないディレクトリは無視する。
    fn manifest_files(&self, dirs: &Vec<String>) -> Result<Vec<SourceFile>, Error> {
        let mut files = Vec::new();
        for dir in dirs {
            for name in children(&self.root.join(dir)).map_err(Error::other)? {
                let path = format!("{dir}/{name}/{MANIFEST}");
                if is_file(&self.root.join(&path)).map_err(Error::other)? {
                    files.push(self.read(path).map_err(Error::other)?);
                }
            }
        }
        Ok(files)
    }

    /// `chosen` 順に `location` の通常ファイルを読み、`path` を付与して返す。
    fn vocabulary_files(&self, chosen: &Vec<VocabularyFile>) -> Result<Vec<SourceFile>, Error> {
        let mut files = Vec::new();
        for file in chosen {
            let location = self.root.join(&file.location);
            if is_file(&location).map_err(Error::other)? {
                let read = self.read(file.location.clone()).map_err(Error::other)?;
                files.push(SourceFile {
                    path: file.path.clone(),
                    content: read.content,
                });
            }
        }
        Ok(files)
    }
}

pub(super) fn failed(path: &str, what: &str, e: io::Error) -> Error {
    Error::other(io::Error::new(e.kind(), format!("{path} を{what}: {e}")))
}

pub(super) fn under(path: &str, dir: &str) -> bool {
    path.strip_prefix(dir)
        .is_some_and(|rest| rest.starts_with('/'))
}

/// シンボリックリンクを除いた通常ファイルか。
pub(super) fn is_file(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(meta) => Ok(meta.is_file()),
        Err(e) if absent(&e) => Ok(false),
        Err(e) => Err(e),
    }
}

/// シンボリックリンクを除いたディレクトリか。
pub(super) fn is_dir(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(meta) => Ok(meta.is_dir()),
        Err(e) if absent(&e) => Ok(false),
        Err(e) => Err(e),
    }
}

/// 直下のサブディレクトリ名（辞書順。ディレクトリでなければ空）。
pub(super) fn children(dir: &Path) -> io::Result<Vec<String>> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if absent(&e) => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            if let Ok(name) = entry.file_name().into_string() {
                names.push(name);
            }
        }
    }
    names.sort();
    Ok(names)
}

pub(super) fn absent(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
    )
}

pub(super) fn has_meta(part: &str) -> bool {
    part.contains(['*', '?', '['])
}
