//! シンボリックリンクを作る。Windows では、先がディレクトリかで、作り方が違う。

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
