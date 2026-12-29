//! OS によって違う、パスの扱い: シンボリックリンクを作る、パスの綴り、ファイルの URI。

use std::io;
use std::path::Path;

/// `at` に、`target` を指すシンボリックリンクを作る。
#[cfg(unix)]
pub fn symlink(target: impl AsRef<Path>, at: impl AsRef<Path>) -> io::Result<()> {
    std::os::unix::fs::symlink(target, at)
}

/// `at` に、`target` を指すシンボリックリンクを作る。先がディレクトリなら、ディレクトリのリンク。
#[cfg(windows)]
pub fn symlink(target: impl AsRef<Path>, at: impl AsRef<Path>) -> io::Result<()> {
    if target.as_ref().is_dir() {
        std::os::windows::fs::symlink_dir(target, at)
    } else {
        std::os::windows::fs::symlink_file(target, at)
    }
}

/// パスの綴りを、`/` 区切りにする（Windows の `\` を `/` に）。
pub fn slashed(path: &Path) -> String {
    let text = path.to_string_lossy();
    if cfg!(windows) {
        text.replace('\\', "/")
    } else {
        text.into_owned()
    }
}

/// `/` 区切りの絶対パス `path` の、スキームが `file` の URI。ドライブの `:` は、パーセントの符号にする（言語サーバーの葉 `uriOf` と同じ）。
pub fn file_uri(path: &str) -> String {
    match path.strip_prefix('/') {
        Some(_) => format!("file://{path}"),
        None => format!("file:///{}", path.replacen(':', "%3A", 1)),
    }
}
