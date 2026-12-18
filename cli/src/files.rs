//! 作業ディレクトリ配下の通常ファイル読み取り（状態 `hozo.cli.files`）。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use glob::{MatchOptions, Pattern};
use hozo_common::generated::SourceFile;
use hozo_config::generated::VocabularyFile;
use hozo_runtime::Error;

use crate::generated::FilesState;

const CONFIG: &str = "hozo.toml";

const MANIFEST: &str = "hozo-plugin.toml";

/// 作業ディレクトリ配下の通常ファイル（問い合わせごとに読み直す）。
pub(crate) struct Files {
    root: PathBuf,
}

impl Files {
    pub(crate) fn new(root: &Path) -> Files {
        Files {
            root: root.to_path_buf(),
        }
    }

    /// 作業ディレクトリ相対の通常ファイルパス一覧（`/` 区切り・辞書順。シンボリックリンクは除外）。
    fn paths(&self) -> io::Result<Vec<String>> {
        let mut paths = Vec::new();
        walk(&self.root, "", &mut paths)?;
        paths.sort();
        Ok(paths)
    }

    fn read(&self, path: String) -> io::Result<SourceFile> {
        let content = fs::read_to_string(self.root.join(&path))?;
        Ok(SourceFile { path, content })
    }

    fn read_all(&self, paths: Vec<String>) -> Result<Vec<SourceFile>, Error> {
        paths
            .into_iter()
            .map(|path| self.read(path).map_err(Error::other))
            .collect()
    }
}

fn walk(dir: &Path, prefix: &str, paths: &mut Vec<String>) -> io::Result<()> {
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
            walk(&entry.path(), &format!("{prefix}{name}/"), paths)?;
        } else if kind.is_file() {
            paths.push(format!("{prefix}{name}"));
        }
    }
    Ok(())
}

impl FilesState for Files {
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

    /// glob に一致し `excluded` 配下にない通常ファイルを辞書順・重複なしで返す。
    fn source_files(
        &self,
        patterns: &Vec<String>,
        excluded: &Vec<String>,
    ) -> Result<Vec<SourceFile>, Error> {
        let patterns = patterns
            .iter()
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
                files.push(SourceFile {
                    path: file.path.clone(),
                    content: fs::read_to_string(location).map_err(Error::other)?,
                });
            }
        }
        Ok(files)
    }
}

fn under(path: &str, dir: &str) -> bool {
    path.strip_prefix(dir)
        .is_some_and(|rest| rest.starts_with('/'))
}

/// シンボリックリンクを除いた通常ファイルか。
fn is_file(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(meta) => Ok(meta.is_file()),
        Err(e) if absent(&e) => Ok(false),
        Err(e) => Err(e),
    }
}

/// 直下のサブディレクトリ名（辞書順。ディレクトリでなければ空）。
fn children(dir: &Path) -> io::Result<Vec<String>> {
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

fn absent(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
    )
}

/// `*`・`?`・`[...]` は `/` を越えず、`.` 始まりの名前にも一致させる。
const OPTIONS: MatchOptions = MatchOptions {
    case_sensitive: true,
    require_literal_separator: true,
    require_literal_leading_dot: false,
};

/// `./`・余分な `/`・`a/..` を畳む。作業ディレクトリ外や空になる glob は `None`。
fn folded(pattern: &str) -> Option<String> {
    if pattern.starts_with('/') {
        return None;
    }
    let mut parts: Vec<&str> = Vec::new();
    for part in pattern.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("/"))
    }
}
