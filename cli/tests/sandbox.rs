//! `hozoc::Sandbox` と `hozoc::cache_dir` のテスト。

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime};

use hozo_plugin_host::generated::{BodiesState, Ended, Plugin};
use hozoc::Sandbox;

const IMPORTS: &str = r#"
  (import "wasi_snapshot_preview1" "fd_read" (func $read (param i32 i32 i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "fd_write" (func $write (param i32 i32 i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "proc_exit" (func $exit (param i32)))
  (import "wasi_snapshot_preview1" "args_sizes_get" (func $args (param i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "environ_sizes_get" (func $environ (param i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "fd_prestat_get" (func $prestat (param i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "clock_time_get" (func $clock (param i32 i64 i32) (result i32)))
  (import "wasi_snapshot_preview1" "random_get" (func $random (param i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "poll_oneoff" (func $poll (param i32 i32 i32 i32) (result i32)))
  (memory (export "memory") 1)
"#;

/// 標準入力を、標準出力に写す。
const ECHO: &str = r#"
  (func (export "_start")
    (loop $again
      (i32.store (i32.const 0) (i32.const 16))
      (i32.store (i32.const 4) (i32.const 1024))
      (drop (call $read (i32.const 0) (i32.const 0) (i32.const 1) (i32.const 8)))
      (if (i32.load (i32.const 8))
        (then
          (i32.store (i32.const 4) (i32.load (i32.const 8)))
          (drop (call $write (i32.const 1) (i32.const 0) (i32.const 1) (i32.const 12)))
          (br $again)))))
"#;

/// 終了コードは、引数の数、環境変数の数、開いてあるディレクトリの数（0 か 1）の和。
const PROBE: &str = r#"
  (func (export "_start")
    (drop (call $args (i32.const 0) (i32.const 4)))
    (drop (call $environ (i32.const 8) (i32.const 12)))
    (call $exit
      (i32.add
        (i32.add (i32.load (i32.const 0)) (i32.load (i32.const 8)))
        (i32.eqz (call $prestat (i32.const 3) (i32.const 16))))))
"#;

/// 二つの時計と乱数の 24 バイトを、一バイトごとに `a`〜`p` にして、標準出力に書く。
const READINGS: &str = r#"
  (func (export "_start") (local $i i32)
    (drop (call $clock (i32.const 0) (i64.const 0) (i32.const 16)))
    (drop (call $clock (i32.const 1) (i64.const 0) (i32.const 24)))
    (drop (call $random (i32.const 32) (i32.const 8)))
    (loop $each
      (i32.store8
        (i32.add (i32.const 16) (local.get $i))
        (i32.add (i32.const 97)
          (i32.and (i32.load8_u (i32.add (i32.const 16) (local.get $i))) (i32.const 15))))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $each (i32.lt_u (local.get $i) (i32.const 24))))
    (i32.store (i32.const 0) (i32.const 16))
    (i32.store (i32.const 4) (i32.const 24))
    (drop (call $write (i32.const 1) (i32.const 0) (i32.const 1) (i32.const 8))))
"#;

/// 20 秒の sleep。終了コードは、返った出来事の数の 10 倍と、その出来事の userdata（7）の和。
const SLEEP: &str = r#"
  (func (export "_start")
    (i64.store (i32.const 0) (i64.const 7))
    (i64.store (i32.const 24) (i64.const 20000000000))
    (drop (call $poll (i32.const 0) (i32.const 64) (i32.const 1) (i32.const 128)))
    (call $exit
      (i32.add
        (i32.mul (i32.load (i32.const 128)) (i32.const 10))
        (i32.load (i32.const 64)))))
"#;

/// `bytes` を `fd` に書いて、終了コード `code` で終わる。`code` がなければ、罠で止まる。
fn says(fd: u32, bytes: &[u8], code: Option<u32>) -> String {
    let data: String = bytes.iter().map(|byte| format!("\\{byte:02x}")).collect();
    let end = match code {
        Some(code) => format!("(call $exit (i32.const {code}))"),
        None => "unreachable".to_string(),
    };
    format!(
        r#"
  (data (i32.const 16) "{data}")
  (func (export "_start")
    (i32.store (i32.const 0) (i32.const 16))
    (i32.store (i32.const 4) (i32.const {len}))
    (drop (call $write (i32.const {fd}) (i32.const 0) (i32.const 1) (i32.const 8)))
    {end})
"#,
        len = bytes.len()
    )
}

struct Bench {
    root: PathBuf,
    cache: PathBuf,
    stderr: Rc<RefCell<Vec<u8>>>,
}

impl Bench {
    fn new() -> Bench {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let top = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("sandbox-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&top);
        let (root, cache) = (top.join("root"), top.join("cache"));
        fs::create_dir_all(&root).unwrap();
        Bench {
            root,
            cache,
            stderr: Rc::default(),
        }
    }

    fn sandbox(&self) -> Sandbox {
        Sandbox::new(&self.root, Some(self.cache.clone()), self.stderr.clone())
    }

    fn plugin(&self, name: &str, body: &str) -> Plugin {
        let wasm = format!("{name}.wasm");
        let bytes = wat::parse_str(format!("(module {IMPORTS} {body})")).unwrap();
        fs::write(self.root.join(&wasm), bytes).unwrap();
        named(name, &wasm)
    }

    fn run(&self, name: &str, body: &str, input: &str) -> Ended {
        run(&self.sandbox(), &self.plugin(name, body), input)
    }

    /// 機械語のファイル。キャッシュに、ちょうど一つある。
    fn compiled(&self) -> PathBuf {
        let mut files: Vec<PathBuf> = fs::read_dir(self.cache.join("wasm"))
            .unwrap()
            .flat_map(|dir| fs::read_dir(dir.unwrap().path()).unwrap())
            .map(|file| file.unwrap().path())
            .collect();
        assert_eq!(files.len(), 1, "{files:?}");
        files.remove(0)
    }
}

fn named(name: &str, wasm: &str) -> Plugin {
    Plugin {
        name: name.to_string(),
        manifest: format!("{name}/hozo-plugin.toml"),
        wasm: wasm.to_string(),
        namespaces: Vec::new(),
    }
}

fn run(sandbox: &Sandbox, plugin: &Plugin, input: &str) -> Ended {
    sandbox.run(plugin, &input.to_string()).unwrap()
}

fn exited(code: i64, stdout: &str) -> Ended {
    Ended {
        code: Some(code),
        stdout: Some(stdout.to_string()),
        failure: None,
    }
}

fn assert_failed(ended: &Ended) {
    assert_eq!(ended.code, None);
    assert!(!ended.failure.as_deref().unwrap_or_default().is_empty());
}

#[test]
fn passes_stdin_and_returns_stdout() {
    let bench = Bench::new();
    let input = r#"{"direction":"read","text":"日本語"}"#;
    assert_eq!(bench.run("echo", ECHO, input), exited(0, input));
}

#[test]
fn returns_the_exit_code() {
    let bench = Bench::new();
    let ended = bench.run("refuse", &says(1, b"{}", Some(2)), "");
    assert_eq!(ended, exited(2, "{}"));
}

#[test]
fn a_trap_has_no_exit_code() {
    let bench = Bench::new();
    assert_failed(&bench.run("trap", &says(1, b"{}", None), ""));
}

#[test]
fn a_body_that_cannot_be_loaded_has_no_exit_code() {
    let bench = Bench::new();
    fs::create_dir(bench.root.join("dir")).unwrap();
    fs::write(bench.root.join("text.wasm"), "not wasm").unwrap();
    for wasm in ["missing.wasm", "dir", ".", "text.wasm"] {
        assert_failed(&run(&bench.sandbox(), &named("broken", wasm), ""));
    }
}

#[test]
fn stdout_that_is_not_utf8_is_absent() {
    let bench = Bench::new();
    let ended = bench.run("binary", &says(1, &[0xff, 0xfe], Some(0)), "");
    assert_eq!((ended.code, ended.stdout), (Some(0), None));
}

#[test]
fn stderr_is_passed_through_with_the_plugin_name() {
    let bench = Bench::new();
    bench.run("loud", &says(2, b"one\ntwo", Some(0)), "");
    let stderr = String::from_utf8(bench.stderr.borrow().clone()).unwrap();
    assert_eq!(stderr, "[loud] one\n[loud] two\n");
}

#[test]
fn sees_no_arguments_environment_or_files() {
    let bench = Bench::new();
    assert_eq!(bench.run("probe", PROBE, "").code, Some(0));
}

#[test]
fn clocks_and_randomness_are_the_same_every_run() {
    let bench = Bench::new();
    let first = bench.run("readings", READINGS, "");
    assert_eq!(first.stdout.as_deref().map(str::len), Some(24));
    std::thread::sleep(Duration::from_millis(5));
    assert_eq!(bench.run("readings", READINGS, ""), first);
}

#[test]
fn sleep_does_not_wait() {
    let bench = Bench::new();
    let started = Instant::now();
    assert_eq!(bench.run("sleep", SLEEP, "").code, Some(17));
    assert!(started.elapsed() < Duration::from_secs(10));
}

#[test]
fn machine_code_is_cached_by_content_and_wasmtime_version() {
    let bench = Bench::new();
    bench.run("echo", ECHO, "a");
    let lock = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../Cargo.lock")).unwrap();
    let version = lock
        .split("name = \"wasmtime\"\nversion = \"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .unwrap();
    let file = bench.compiled();
    assert_eq!(
        file.file_name().unwrap().to_str().unwrap(),
        format!("wasmtime-{version}.cwasm")
    );
    let dir = file
        .parent()
        .unwrap()
        .file_name()
        .unwrap()
        .to_str()
        .unwrap();
    assert_eq!(dir.len(), 64, "{dir}");

    assert_eq!(bench.run("copy", ECHO, "b"), exited(0, "b"));
    assert_eq!(bench.compiled(), file);
}

#[test]
fn unreadable_machine_code_is_replaced() {
    let bench = Bench::new();
    bench.run("echo", ECHO, "a");
    let file = bench.compiled();
    fs::write(&file, "broken").unwrap();
    assert_eq!(bench.run("echo", ECHO, "b"), exited(0, "b"));
    assert_ne!(fs::read(&file).unwrap(), b"broken");
}

#[test]
fn loading_machine_code_renews_its_last_use() {
    let bench = Bench::new();
    bench.run("echo", ECHO, "a");
    let file = bench.compiled();
    let old = SystemTime::now() - Duration::from_secs(3600);
    let modified = || fs::metadata(&file).unwrap().modified().unwrap();
    fs::File::options()
        .write(true)
        .open(&file)
        .unwrap()
        .set_modified(old)
        .unwrap();
    assert_eq!(modified(), old);
    bench.run("echo", ECHO, "b");
    assert!(modified() > old);
}

#[test]
fn runs_when_machine_code_cannot_be_saved() {
    let bench = Bench::new();
    let plugin = bench.plugin("echo", ECHO);
    for cache in [None, Some(bench.root.join("echo.wasm"))] {
        let sandbox = Sandbox::new(&bench.root, cache, bench.stderr.clone());
        assert_eq!(run(&sandbox, &plugin, "a"), exited(0, "a"));
    }
}

#[test]
fn over_one_gibibyte_the_least_recently_used_are_removed() {
    let bench = Bench::new();
    let sandbox = bench.sandbox();
    run(
        &sandbox,
        &bench.plugin("kept", &says(1, b"kept", Some(0))),
        "",
    );
    let used = bench.compiled();
    let old = SystemTime::now() - Duration::from_secs(3600);
    let entry = |name: &str, age: u64| {
        let dir = bench.cache.join("wasm").join(name);
        fs::create_dir_all(&dir).unwrap();
        let file = fs::File::create(dir.join("code")).unwrap();
        file.set_len(600 << 20).unwrap();
        file.set_modified(old - Duration::from_secs(age)).unwrap();
        dir
    };
    let (older, newer) = (entry("older", 60), entry("newer", 0));
    fs::File::options()
        .write(true)
        .open(&used)
        .unwrap()
        .set_modified(old - Duration::from_secs(120))
        .unwrap();

    run(
        &sandbox,
        &bench.plugin("fresh", &says(1, b"fresh", Some(0))),
        "",
    );
    assert!(!older.exists());
    assert!(newer.exists());
    assert!(used.exists());
}

/// 環境変数 `vars` のもとでの、キャッシュのディレクトリ。
#[cfg(any(target_os = "linux", windows))]
fn cache_dir(vars: &[(&str, &str)]) -> Option<PathBuf> {
    let vars: Vec<(String, String)> = vars
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect();
    hozoc::cache_dir(&move |name| {
        vars.iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
    })
}

#[cfg(target_os = "linux")]
#[test]
fn the_cache_is_named_by_the_environment() {
    let home = ("HOME", "/home/u");
    assert_eq!(
        cache_dir(&[("HOZO_CACHE_DIR", "/c"), ("XDG_CACHE_HOME", "/x"), home]),
        Some(PathBuf::from("/c"))
    );
    assert_eq!(
        cache_dir(&[("HOZO_CACHE_DIR", ""), ("XDG_CACHE_HOME", "/x"), home]),
        Some(PathBuf::from("/x/hozo"))
    );
    assert_eq!(
        cache_dir(&[home]),
        Some(PathBuf::from("/home/u/.cache/hozo"))
    );
    assert_eq!(cache_dir(&[("XDG_CACHE_HOME", "relative"), home]), None);
    assert_eq!(cache_dir(&[]), None);
}

#[cfg(windows)]
#[test]
fn the_cache_on_windows_is_under_local_app_data() {
    assert_eq!(
        cache_dir(&[("HOZO_CACHE_DIR", "C:\\c"), ("LocalAppData", "C:\\l")]),
        Some(PathBuf::from("C:\\c"))
    );
    assert_eq!(
        cache_dir(&[("LocalAppData", "C:\\l"), ("HOME", "C:\\h")]),
        Some(PathBuf::from("C:\\l\\hozo"))
    );
    assert_eq!(cache_dir(&[("HOME", "C:\\h")]), None);
}
