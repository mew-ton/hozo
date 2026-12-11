//! 要求（`spec/cli.hozo` の `hozo.cli.Requirement`）ごとのテスト。コマンドを、一時のディレクトリを作業ディレクトリにして、
//! プロセスの中で走らせる。名前空間 `hozo.analyzer` の op は、にせもの。

use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

use hozo_common::generated::{Diagnostic, Position, Range, Severity, SourceFile};
use hozo_runtime::testing::Suite;
use hozoc::generated::rust_design::{run_requirements, Requirements};
use hozoc::generated::testkit::HozoAnalyzerOpsFake;

/// 一時のディレクトリ。捨てるときに、消す。
struct Dir(PathBuf);

impl Dir {
    fn new(files: &[(&str, &str)]) -> Dir {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let name = format!(
            "hozoc-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let dir = Dir(std::env::temp_dir().join(name));
        fs::create_dir(&dir.0).expect("create the directory");
        for (path, content) in files {
            let path = dir.0.join(path);
            fs::create_dir_all(path.parent().expect("parent")).expect("create the parent");
            fs::write(path, content).expect("write the file");
        }
        dir
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// コマンドを走らせた結果。
struct Ran {
    code: i32,
    stdout: String,
    stderr: String,
    /// にせものの `hozo.analyzer.parse` が受け取ったファイル（呼ばれた順）。
    parsed: Vec<Vec<SourceFile>>,
}

fn run(dir: &Dir, args: &[&str], found: Vec<Diagnostic>) -> Ran {
    let analyzer = Rc::new(HozoAnalyzerOpsFake::default());
    analyzer.parse.returns(found);
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    let code = hozoc::run(
        dir.path(),
        analyzer.clone(),
        &args,
        &mut stdout,
        &mut stderr,
    );
    Ran {
        code,
        stdout: String::from_utf8(stdout).expect("stdout"),
        stderr: String::from_utf8(stderr).expect("stderr"),
        parsed: analyzer.parse.calls().into_iter().map(|c| c.0).collect(),
    }
}

fn check(dir: &Dir, found: Vec<Diagnostic>) -> Ran {
    run(dir, &["build", "--no-emit"], found)
}

fn file(path: &str, content: &str) -> SourceFile {
    SourceFile {
        path: path.to_string(),
        content: content.to_string(),
    }
}

fn diagnostic(
    severity: Severity,
    code: &str,
    file: Option<&str>,
    at: Option<(i64, i64)>,
) -> Diagnostic {
    Diagnostic {
        severity,
        code: code.to_string(),
        message: format!("{code} の文面"),
        file: file.map(str::to_string),
        range: at.map(|(line, col)| Range {
            start: Position { line, col },
            end: Position { line, col: col + 1 },
        }),
    }
}

fn error(code: &str, file: &str, at: (i64, i64)) -> Diagnostic {
    diagnostic(Severity::Error, code, Some(file), Some(at))
}

fn warning(code: &str, file: &str, at: (i64, i64)) -> Diagnostic {
    diagnostic(Severity::Warning, code, Some(file), Some(at))
}

struct Tests;

impl Requirements for Tests {
    fn cli_req11(&self, t: &mut Suite) {
        t.case("sources of the config", || {
            let dir = Dir::new(&[
                ("hozo.toml", "[hozo]\nsources = [\"spec/**/*.hozo\"]\n"),
                ("spec/b.hozo", "b"),
                ("spec/a.hozo", "a"),
                ("spec/sub/c.hozo", "c"),
                ("spec/notes.md", "notes"),
                ("other/d.hozo", "d"),
            ]);
            #[cfg(unix)]
            std::os::unix::fs::symlink(
                dir.path().join("other/d.hozo"),
                dir.path().join("spec/link.hozo"),
            )
            .expect("symlink");
            let ran = check(&dir, vec![]);
            assert_eq!(
                ran.parsed,
                vec![vec![
                    file("spec/a.hozo", "a"),
                    file("spec/b.hozo", "b"),
                    file("spec/sub/c.hozo", "c"),
                ]]
            );
            assert_eq!(
                (ran.code, ran.stdout.as_str()),
                (0, "0 errors, 0 warnings\n")
            );
        });
        t.case("a star stays in one directory", || {
            let dir = Dir::new(&[
                (
                    "hozo.toml",
                    "[hozo]\nsources = [\"spec/*.hozo\", \"top.hozo\"]\n",
                ),
                ("spec/a.hozo", "a"),
                ("spec/sub/c.hozo", "c"),
                ("top.hozo", "top"),
            ]);
            let ran = check(&dir, vec![]);
            assert_eq!(
                ran.parsed,
                vec![vec![file("spec/a.hozo", "a"), file("top.hozo", "top")]]
            );
        });
        t.case("no config", || {
            let dir = Dir::new(&[("spec/a.hozo", "a"), ("b.hozo", "b"), ("b.txt", "text")]);
            let ran = check(&dir, vec![]);
            assert_eq!(
                ran.parsed,
                vec![vec![file("b.hozo", "b"), file("spec/a.hozo", "a")]]
            );
            assert_eq!(ran.code, 0);
        });
        t.case("diagnostics in order", || {
            let dir = Dir::new(&[("hozo.toml", "[hozo\n"), ("a.hozo", "a"), ("b.hozo", "b")]);
            let ran = check(
                &dir,
                vec![
                    error("SYN_REQ3", "b.hozo", (1, 1)),
                    error("SYN_REQ3", "a.hozo", (3, 5)),
                    Diagnostic {
                        message: "z".to_string(),
                        ..error("SYN_REQ1", "a.hozo", (3, 5))
                    },
                    error("SYN_REQ3", "a.hozo", (1, 9)),
                    diagnostic(Severity::Error, "SYN_REQ3", None, None),
                ],
            );
            assert_eq!(
                ran.parsed,
                vec![vec![file("a.hozo", "a"), file("b.hozo", "b")]]
            );
            let places: Vec<&str> = ran
                .stderr
                .lines()
                .map(|line| line.split(" error[").next().expect("place"))
                .collect();
            assert_eq!(
                places,
                vec![
                    "hozoc:",
                    "a.hozo:1:9:",
                    "a.hozo:3:5:",
                    "a.hozo:3:5:",
                    "b.hozo:1:1:",
                    "hozo.toml:",
                    "6 errors, 0 warnings",
                ]
            );
            assert!(
                ran.stderr
                    .lines()
                    .nth(2)
                    .expect("line")
                    .contains("[SYN_REQ1]"),
                "want SYN_REQ1 before SYN_REQ3 at the same place, got {}",
                ran.stderr
            );
        });
        t.case("without --no-emit", || {
            let dir = Dir::new(&[("a.hozo", "a")]);
            let ran = run(&dir, &["build"], vec![]);
            assert_eq!(ran.code, 64);
            assert_eq!(ran.parsed, Vec::<Vec<SourceFile>>::new());
        });
    }

    fn cli_req12(&self, t: &mut Suite) {
        let cases: [(&str, Vec<Diagnostic>, i32); 7] = [
            ("no diagnostics", vec![], 0),
            (
                "warning only",
                vec![warning("WARN_REQ1", "a.hozo", (1, 1))],
                0,
            ),
            (
                "warning with a config code",
                vec![warning("CFG_REQ3", "a.hozo", (1, 1))],
                0,
            ),
            ("spec error", vec![error("SYN_REQ3", "a.hozo", (1, 1))], 1),
            ("CFG_REQ1", vec![error("CFG_REQ1", "a.hozo", (1, 1))], 1),
            (
                "config error and spec error",
                vec![
                    error("SYN_REQ3", "a.hozo", (1, 1)),
                    diagnostic(Severity::Error, "CFG_REQ3", Some("hozo.toml"), None),
                ],
                2,
            ),
            (
                "manifest error",
                vec![diagnostic(
                    Severity::Error,
                    "MAN_REQ6",
                    Some("hozo.toml"),
                    None,
                )],
                2,
            ),
        ];
        for (name, found, want) in cases {
            t.case(name, || {
                let dir = Dir::new(&[("a.hozo", "a")]);
                assert_eq!(check(&dir, found).code, want);
            });
        }
        t.case("config error from the config", || {
            let dir = Dir::new(&[("hozo.toml", "[hozo\n")]);
            assert_eq!(check(&dir, vec![]).code, 2);
        });
    }

    fn cli_req13(&self, t: &mut Suite) {
        t.case("success goes to stdout", || {
            let dir = Dir::new(&[("a.hozo", "a")]);
            let ran = check(&dir, vec![warning("WARN_REQ1", "a.hozo", (2, 3))]);
            assert_eq!(
                ran.stdout,
                "a.hozo:2:3: warning[WARN_REQ1]: WARN_REQ1 の文面\n0 errors, 1 warning\n"
            );
            assert_eq!(ran.stderr, "");
        });
        t.case("CheckFailed goes to stderr", || {
            let dir = Dir::new(&[("a.hozo", "a")]);
            let ran = check(
                &dir,
                vec![
                    error("SYN_REQ3", "a.hozo", (42, 5)),
                    warning("WARN_REQ1", "a.hozo", (2, 3)),
                    diagnostic(Severity::Error, "SYN_REQ3", Some("b.hozo"), None),
                    diagnostic(Severity::Warning, "WARN_REQ2", None, None),
                ],
            );
            assert_eq!(ran.stdout, "");
            assert_eq!(
                ran.stderr,
                "hozoc: warning[WARN_REQ2]: WARN_REQ2 の文面\n\
                 a.hozo:2:3: warning[WARN_REQ1]: WARN_REQ1 の文面\n\
                 a.hozo:42:5: error[SYN_REQ3]: SYN_REQ3 の文面\n\
                 b.hozo: error[SYN_REQ3]: SYN_REQ3 の文面\n\
                 2 errors, 2 warnings\n"
            );
        });
        t.case("ConfigInvalid goes to stderr", || {
            let dir = Dir::new(&[("a.hozo", "a")]);
            let ran = check(
                &dir,
                vec![diagnostic(
                    Severity::Error,
                    "CFG_REQ5",
                    Some("hozo.toml"),
                    None,
                )],
            );
            assert_eq!(ran.stdout, "");
            assert_eq!(
                ran.stderr,
                "hozo.toml: error[CFG_REQ5]: CFG_REQ5 の文面\n1 error, 0 warnings\n"
            );
        });
    }
}

#[test]
fn requirements() {
    run_requirements(&Tests);
}
