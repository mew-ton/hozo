//! 状態 `hozo.cli.files`: 作業ディレクトリの下の、普通のファイル。

use std::fs;
use std::path::{Path, PathBuf};

use hozo_common::generated::SourceFile;
use hozo_runtime::Error;

use crate::generated::FilesState;

/// ディレクトリ `root` の下のファイル。
pub struct Files {
    root: PathBuf,
}

impl Files {
    pub fn new(root: &Path) -> Files {
        Files {
            root: root.to_path_buf(),
        }
    }

    /// `root` の下の、普通のファイルのパス（`root` からの相対。区切りは `/`）。辞書順。シンボリックリンクは、たどらず、数えない。
    fn paths(&self) -> Result<Vec<String>, Error> {
        let mut paths = Vec::new();
        let mut dirs = vec![String::new()];
        while let Some(dir) = dirs.pop() {
            for entry in fs::read_dir(self.root.join(&dir)).map_err(Error::other)? {
                let entry = entry.map_err(Error::other)?;
                let name = entry.file_name().to_string_lossy().into_owned();
                let path = if dir.is_empty() {
                    name
                } else {
                    format!("{dir}/{name}")
                };
                let kind = entry.file_type().map_err(Error::other)?;
                if kind.is_dir() {
                    dirs.push(path);
                } else if kind.is_file() {
                    paths.push(path);
                }
            }
        }
        paths.sort();
        Ok(paths)
    }

    fn read(&self, path: String) -> Result<SourceFile, Error> {
        let content = fs::read_to_string(self.root.join(&path)).map_err(Error::other)?;
        Ok(SourceFile { path, content })
    }

    fn read_all(&self, paths: Vec<String>) -> Result<Vec<SourceFile>, Error> {
        paths.into_iter().map(|path| self.read(path)).collect()
    }
}

impl FilesState for Files {
    fn is_empty(&self) -> Result<bool, Error> {
        Ok(self.paths()?.is_empty())
    }

    fn get(&self) -> Result<Vec<SourceFile>, Error> {
        self.read_all(self.paths()?)
    }

    fn config_file(&self) -> Result<Option<SourceFile>, Error> {
        let path = "hozo.toml";
        match fs::symlink_metadata(self.root.join(path)) {
            Ok(found) if found.is_file() => self.read(path.to_string()).map(Some),
            Ok(_) => Ok(None),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(Error::other(e)),
        }
    }

    fn source_files(&self, patterns: &Vec<String>) -> Result<Vec<SourceFile>, Error> {
        let patterns = patterns
            .iter()
            .map(|pattern| glob::Pattern::new(pattern).map_err(Error::other))
            .collect::<Result<Vec<_>, Error>>()?;
        let options = glob::MatchOptions {
            case_sensitive: true,
            require_literal_separator: true,
            require_literal_leading_dot: false,
        };
        let mut paths = self.paths()?;
        paths.retain(|path| patterns.iter().any(|p| p.matches_with(path, options)));
        self.read_all(paths)
    }
}
