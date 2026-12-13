//! 状態 `hozo.cli.files` の単位: 作業ディレクトリの下の、普通のファイル（`spec/cli.hozo`。決定 CLI_ADR6）。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use glob::{MatchOptions, Pattern};
use hozo_common::generated::SourceFile;
use hozo_config::generated::VocabularyFile;
use hozo_runtime::Error;

use crate::generated::FilesState;

/// 設定のファイルの名前（決定 CLI_ADR9）。
const CONFIG: &str = "hozo.toml";

/// プラグインのマニフェストのファイルの名前。
const MANIFEST: &str = "hozo-plugin.toml";

/// 作業ディレクトリ `root` の下の、普通のファイル。問い合わせのたびに、ディレクトリを読む。
pub(crate) struct Files {
    root: PathBuf,
}

impl Files {
    pub(crate) fn new(root: &Path) -> Files {
        Files {
            root: root.to_path_buf(),
        }
    }

    /// 作業ディレクトリの下の、普通のファイルのパス（作業ディレクトリからの相対。区切りは `/`）。パスの辞書順。
    /// シンボリックリンクは、ファイルに数えず、リンクのディレクトリの中には入らない（`main/docs/config.md`「形」）。
    fn paths(&self) -> io::Result<Vec<String>> {
        let mut paths = Vec::new();
        walk(&self.root, "", &mut paths)?;
        paths.sort();
        Ok(paths)
    }

    /// パス `path` のファイルを、中身と一緒に読む。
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

/// ディレクトリ `dir`（作業ディレクトリからの相対パスは、`prefix`。`/` で終わるか、空）の下の、普通のファイルのパスを、`paths` に足す。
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

    /// 作業ディレクトリの `hozo.toml`。普通のファイルでなければ、ない。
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

    /// glob のどれかに合うファイルのうち、`excluded` のディレクトリの下にないものを、中身と一緒に返す。パスの辞書順で、
    /// 二つの glob に合うファイルも、一度だけ（`main/docs/config.md`「形」の glob の決まり）。
    /// `excluded` のディレクトリは、書いたとおりに、作業ディレクトリからの相対パスとして読む（揃え方は、未決: #655）。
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

    /// `dirs` の順に、ディレクトリ `d` の直下のディレクトリ `<名前>`（名前の辞書順）にある、普通のファイル
    /// `<d>/<名前>/hozo-plugin.toml`。`d` は、書いたとおりに、作業ディレクトリからの相対パスとして読み、
    /// 場所にディレクトリがなければ、何も返さない（未決: #655）。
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

    /// `chosen` の順に、場所 `location`（作業ディレクトリからの相対パス）の普通のファイルを、パス `path` で返す。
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

/// パス `path` が、ディレクトリ `dir` の下にある。
fn under(path: &str, dir: &str) -> bool {
    path.strip_prefix(dir)
        .is_some_and(|rest| rest.starts_with('/'))
}

/// `path` が、普通のファイル。シンボリックリンクは、数えない。
fn is_file(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(meta) => Ok(meta.is_file()),
        Err(e) if absent(&e) => Ok(false),
        Err(e) => Err(e),
    }
}

/// ディレクトリ `dir` の直下のディレクトリの名前。名前の辞書順。`dir` がディレクトリでなければ、空。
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

/// 場所に、何もないことの誤り。
fn absent(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
    )
}

/// glob の照らし方（`main/docs/config.md`「形」）: `*`、`?`、`[…]` は `/` を越えず、名前が `.` で始まるものにも合う。
const OPTIONS: MatchOptions = MatchOptions {
    case_sensitive: true,
    require_literal_separator: true,
    require_literal_leading_dot: false,
};

/// glob の `./` と、余分な `/` と、`a/..` を畳む（`main/docs/config.md`「形」）。作業ディレクトリの下のファイルに合うことのない
/// glob（`/` で始まるもの、畳んだ後に、何も残らないもの）は、`None`。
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
