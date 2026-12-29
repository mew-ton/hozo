//! 作業ディレクトリから相対パスで指す通常ファイルの読み書き（状態 `hozo.cli.files`）。

use std::collections::HashMap;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;

use glob::{MatchOptions, Pattern};
use hozo_common::generated::SourceFile;
use hozo_config::generated::{Imported, VocabularyFile};
use hozo_coverage::generated::{Placed, Source};
use hozo_runtime::Error;

use crate::emitting::{beneath, RECORD};
use crate::generated::{FilesState, Located, Record, Stale};

const CONFIG: &str = "hozo.toml";

const MANIFEST: &str = "hozo-plugin.toml";

/// 作業ディレクトリから相対パスで指す通常ファイル（問い合わせごとに読み直す）。
pub(crate) struct Files {
    root: PathBuf,
    /// ディスクの中身より優先する中身（絶対パスの要素の並びごと）。
    overlay: Rc<HashMap<Vec<OsString>, String>>,
}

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
    fn paths(&self) -> io::Result<Vec<String>> {
        let mut paths = Vec::new();
        walk(&self.root, "", None, &mut paths)?;
        paths.sort();
        Ok(paths)
    }

    /// 畳んだ glob `pattern` に一致する通常ファイルのパス（辞書順。`../` で作業ディレクトリの外も指す）。
    fn matching(&self, pattern: &str) -> Result<Vec<String>, Error> {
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

    fn read(&self, path: String) -> io::Result<SourceFile> {
        let place = self.root.join(&path);
        let disk = fs::read_to_string(&place)?;
        let open = self.overlay.get(&collapsed(&std::path::absolute(&place)?));
        let content = open.cloned().unwrap_or(disk);
        Ok(SourceFile { path, content })
    }

    /// シンボリックリンクも、あるものに数える。
    fn exists(&self, path: &str) -> bool {
        fs::symlink_metadata(self.root.join(path)).is_ok()
    }

    fn read_all(&self, paths: Vec<String>) -> Result<Vec<SourceFile>, Error> {
        paths
            .into_iter()
            .map(|path| self.read(path).map_err(Error::other))
            .collect()
    }

    /// glob に一致し `excluded` 配下にない通常ファイル（辞書順・重複なし。パスは起点からの相対）。
    fn sources(&self, patterns: &[String], excluded: &[String]) -> Result<Vec<SourceFile>, Error> {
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
    fn imported(&self, patterns: &[String], excluded: &[String]) -> Result<Vec<Imported>, Error> {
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
    fn rooted(&self, root: &str) -> Files {
        Files {
            root: self.root.join(root),
            overlay: self.overlay.clone(),
        }
    }

    /// 起点の絶対パスを、`.` と `..` を畳んだ要素の並びにする。
    fn absolute(&self) -> io::Result<Vec<OsString>> {
        Ok(collapsed(&std::path::absolute(&self.root)?))
    }
}

/// `.` と `..` を畳んだ、通常の要素の並び（ルートより上には出ない）。
fn collapsed(path: &Path) -> Vec<OsString> {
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
fn anchor(path: &Path) -> PathBuf {
    let head = path.components();
    head.take_while(|part| matches!(part, Component::Prefix(_) | Component::RootDir))
        .collect()
}

/// OS のパスの綴りを、`/` 区切りにする。Windows では、`\` を `/` に替え、頭の `\\?\` を除く。
pub(crate) fn slashed(path: &Path) -> String {
    let text = path.to_string_lossy();
    if !cfg!(windows) {
        return text.into_owned();
    }
    let plain = match text.strip_prefix(r"\\?\UNC\") {
        Some(rest) => format!(r"\\{rest}"),
        None => text.strip_prefix(r"\\?\").unwrap_or(&text).to_string(),
    };
    plain.replace('\\', "/")
}

/// `file` のパス（`root` からの相対パス）を、`root` の起点からの相対パスにする。
fn rebased(root: &str, file: SourceFile) -> SourceFile {
    let path = folded(&format!("{root}/{}", file.path)).unwrap_or_default();
    SourceFile { path, ..file }
}

/// `dir` の下の通常ファイルを集める。`depth` があれば、その段数より深くは下りない（1 は直下だけ）。
fn walk(dir: &Path, prefix: &str, depth: Option<usize>, paths: &mut Vec<String>) -> io::Result<()> {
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
fn reason(e: &io::Error) -> String {
    if e.kind() == io::ErrorKind::NotFound {
        "no such file or directory".to_string()
    } else {
        e.to_string()
    }
}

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

fn failed(path: &str, what: &str, e: io::Error) -> Error {
    Error::other(io::Error::new(e.kind(), format!("{path} を{what}: {e}")))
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

/// シンボリックリンクを除いたディレクトリか。
fn is_dir(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(meta) => Ok(meta.is_dir()),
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
pub(crate) const OPTIONS: MatchOptions = MatchOptions {
    case_sensitive: true,
    require_literal_separator: true,
    require_literal_leading_dot: false,
};

fn has_meta(part: &str) -> bool {
    part.contains(['*', '?', '['])
}

/// `./`・余分な `/`・`a/..` を畳む（先頭の `..` は残す）。`/` 始まりや空になる glob は `None`。
pub(crate) fn folded(pattern: &str) -> Option<String> {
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
