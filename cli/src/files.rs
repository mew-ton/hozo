//! 状態 `hozo.cli.files`: 作業ディレクトリの下の、普通のファイル。

use std::fs;
use std::io;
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

    /// `root` の下の、普通のファイルのパス（`root` からの相対。区切りは `/`）。パスの、バイトごとの辞書順。
    /// シンボリックリンクは、数えず、リンクのディレクトリの中には、入らない。
    fn paths(&self) -> Result<Vec<String>, Error> {
        let mut paths = Vec::new();
        let mut dirs = vec![String::new()];
        while let Some(dir) = dirs.pop() {
            for entry in fs::read_dir(self.root.join(&dir)).map_err(Error::other)? {
                let entry = entry.map_err(Error::other)?;
                let name = entry.file_name().into_string().map_err(|name| {
                    Error::other(io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!("file name is not UTF-8: {}", name.to_string_lossy()),
                    ))
                })?;
                let path = if dir.is_empty() {
                    name
                } else {
                    format!("{dir}/{name}")
                };
                // DirEntry::file_type は、リンクをたどらない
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
        match self.read("hozo.toml".to_string()) {
            Ok(file) => Ok(Some(file)),
            Err(e) if not_found(&e) => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn source_files(&self, patterns: &Vec<String>) -> Result<Vec<SourceFile>, Error> {
        let globs = patterns
            .iter()
            .map(|pattern| Glob::new(pattern))
            .collect::<Result<Vec<Glob>, Error>>()?;
        let mut paths = self.paths()?;
        paths.retain(|path| globs.iter().any(|glob| glob.matches(path)));
        self.read_all(paths)
    }
}

fn not_found(e: &Error) -> bool {
    e.source_other()
        .and_then(|e| e.downcast_ref::<io::Error>())
        .is_some_and(|e| e.kind() == io::ErrorKind::NotFound)
}

/// glob の要素一つ（`/` で区切ったもの）。
enum Segment {
    /// 要素 `**`: 0 個以上のディレクトリ。glob の最後の要素なら、その下の、すべてのファイル。
    Dirs,
    /// ほかの要素: パスの要素一つ。
    One(glob::Pattern),
}

/// glob 一つ（`main/docs/config.md`「形」の glob）: パスを、`/` で区切った要素ごとに照らす。
struct Glob(Vec<Segment>);

impl Glob {
    fn new(pattern: &str) -> Result<Glob, Error> {
        pattern
            .split('/')
            .map(|segment| match segment {
                "**" => Ok(Segment::Dirs),
                _ => glob::Pattern::new(segment)
                    .map(Segment::One)
                    .map_err(Error::other),
            })
            .collect::<Result<Vec<Segment>, Error>>()
            .map(Glob)
    }

    fn matches(&self, path: &str) -> bool {
        let names: Vec<&str> = path.split('/').collect();
        matches(&self.0, &names)
    }
}

/// `segments` が、パスの要素の並び `names`（最後が、ファイルの名前）の全体に合うか。
fn matches(segments: &[Segment], names: &[&str]) -> bool {
    match segments.split_first() {
        None => names.is_empty(),
        // 最後の要素の `**`: その下の、すべてのファイル
        Some((Segment::Dirs, [])) => !names.is_empty(),
        // 途中の `**` は、ディレクトリだけに合う: ファイルの名前（最後の要素）は、残す
        Some((Segment::Dirs, rest)) => {
            (0..names.len()).any(|skipped| matches(rest, &names[skipped..]))
        }
        Some((Segment::One(pattern), rest)) => match names.split_first() {
            Some((name, names)) => pattern.matches_with(name, OPTIONS) && matches(rest, names),
            None => false,
        },
    }
}

/// 大文字と小文字を分け、名前の頭の `.` にも、メタ文字が合う（隠しディレクトリを除かない）。
const OPTIONS: glob::MatchOptions = glob::MatchOptions {
    case_sensitive: true,
    require_literal_separator: true,
    require_literal_leading_dot: false,
};
