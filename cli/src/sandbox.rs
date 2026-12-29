//! プラグインの WASM を、サンドボックスの中で動かす。

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use hozo_plugin_host::generated::{BodiesState, Ended, Plugin};
use hozo_runtime::Error;
use sha2::{Digest, Sha256};
use wasmtime::{Caller, Engine, Extern, Linker, Module, Store};
use wasmtime_wasi::p1::{self, WasiP1Ctx};
use wasmtime_wasi::p2::pipe::{MemoryInputPipe, MemoryOutputPipe};
use wasmtime_wasi::random::Deterministic;
use wasmtime_wasi::{HostMonotonicClock, HostWallClock, I32Exit, WasiCtx};

/// 依存に書いた `wasmtime` の版。
const WASMTIME: &str = "52.0.1";

const CACHE_LIMIT: u64 = 1 << 30;

const WASI: &str = "wasi_snapshot_preview1";

pub fn cache_dir(env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let set = |name: &str| {
        env(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    if let Some(dir) = set("HOZO_CACHE_DIR") {
        return Some(dir);
    }
    let base = if cfg!(windows) {
        set("LocalAppData")
    } else if cfg!(target_os = "macos") {
        set("HOME").map(|home| home.join("Library/Caches"))
    } else {
        match set("XDG_CACHE_HOME") {
            Some(dir) => dir.is_absolute().then_some(dir),
            None => set("HOME").map(|home| home.join(".cache")),
        }
    };
    base.map(|base| base.join("hozo"))
}

pub struct Sandbox {
    root: PathBuf,
    cache: Option<PathBuf>,
    stderr: Rc<RefCell<dyn Write>>,
    engine: Engine,
    /// この実行で使った、キャッシュのディレクトリ。
    used: RefCell<BTreeSet<PathBuf>>,
}

impl Sandbox {
    /// `root` は、`Plugin.wasm` の起点。
    pub fn new(root: &Path, cache: Option<PathBuf>, stderr: Rc<RefCell<dyn Write>>) -> Sandbox {
        Sandbox {
            root: root.to_path_buf(),
            cache: cache.map(|dir| dir.join("wasm")),
            stderr,
            engine: Engine::default(),
            used: RefCell::default(),
        }
    }

    fn module(&self, wasm: &str) -> Result<Module, String> {
        let path = self.root.join(wasm);
        let bytes = fs::read(&path).map_err(|err| format!("{wasm}: {err}"))?;
        let compile = || Module::new(&self.engine, &bytes).map_err(|err| format!("{wasm}: {err}"));
        let Some(cache) = &self.cache else {
            return compile();
        };
        let dir = cache.join(hex(&Sha256::digest(&bytes)));
        let file = dir.join(format!("wasmtime-{WASMTIME}.cwasm"));
        self.used.borrow_mut().insert(dir.clone());
        // 読み込んだ後は、Windows では、ファイルが写像されていて、時刻を書けない。
        let _ = touch(&file);
        // 安全でない理由: 機械語のファイルは、検証されずに動く。キャッシュの置き場に書ける人は、信頼する。
        if let Ok(module) = unsafe { Module::deserialize_file(&self.engine, &file) } {
            return Ok(module);
        }
        let module = compile()?;
        if save(&module, &dir, &file).is_ok() {
            self.evict(cache);
        }
        Ok(module)
    }

    fn evict(&self, cache: &Path) {
        let Ok(dirs) = fs::read_dir(cache) else {
            return;
        };
        let mut entries: Vec<(SystemTime, u64, PathBuf)> = dirs
            .flatten()
            .map(|dir| {
                let (used, size) = usage(&dir.path());
                (used, size, dir.path())
            })
            .collect();
        entries.sort();
        let mut total: u64 = entries.iter().map(|(_, size, _)| size).sum();
        let used = self.used.borrow();
        for (_, size, dir) in entries {
            if total <= CACHE_LIMIT {
                break;
            }
            if !used.contains(&dir) && fs::remove_dir_all(&dir).is_ok() {
                total -= size;
            }
        }
    }

    fn start(&self, module: &Module, input: &str) -> (Result<i64, String>, Vec<u8>, Vec<u8>) {
        let stdout = MemoryOutputPipe::new(usize::MAX);
        let stderr = MemoryOutputPipe::new(usize::MAX);
        let ctx = WasiCtx::builder()
            .stdin(MemoryInputPipe::new(input.as_bytes().to_vec()))
            .stdout(stdout.clone())
            .stderr(stderr.clone())
            .wall_clock(Ticking::default())
            .monotonic_clock(Ticking::default())
            .secure_random(Deterministic::new(vec![0]))
            .insecure_random(Deterministic::new(vec![0]))
            .insecure_random_seed(0)
            .build_p1();
        let mut store = Store::new(&self.engine, ctx);
        let ended = linker(&self.engine)
            .and_then(|linker| linker.instantiate(&mut store, module))
            .and_then(|instance| instance.get_typed_func::<(), ()>(&mut store, "_start"))
            .and_then(|start| start.call(&mut store, ()));
        let code = match ended {
            Ok(()) => Ok(0),
            Err(err) => match err.downcast_ref::<I32Exit>() {
                Some(exit) => Ok(i64::from(exit.0)),
                None => Err(format!("{err:#}")),
            },
        };
        drop(store);
        (code, stdout.contents().to_vec(), stderr.contents().to_vec())
    }

    fn relay(&self, name: &str, stderr: &[u8]) {
        let mut out = self.stderr.borrow_mut();
        for line in stderr.split_inclusive(|byte| *byte == b'\n') {
            let _ = write!(out, "[{name}] ");
            let _ = out.write_all(line);
            if !line.ends_with(b"\n") {
                let _ = out.write_all(b"\n");
            }
        }
    }
}

impl BodiesState for Sandbox {
    fn is_empty(&self) -> Result<bool, Error> {
        Err(unlisted())
    }

    fn get(&self) -> Result<Vec<String>, Error> {
        Err(unlisted())
    }

    fn run(&self, plugin: &Plugin, input: &String) -> Result<Ended, Error> {
        let module = match self.module(&plugin.wasm) {
            Ok(module) => module,
            Err(failure) => {
                return Ok(Ended {
                    code: None,
                    stdout: None,
                    failure: Some(failure),
                })
            }
        };
        let (code, stdout, stderr) = self.start(&module, input);
        self.relay(&plugin.name, &stderr);
        Ok(Ended {
            code: code.as_ref().ok().copied(),
            stdout: String::from_utf8(stdout).ok(),
            failure: code.err(),
        })
    }
}

/// 本体は、`Plugin.wasm` で指されて初めて分かるので、並べられない。
fn unlisted() -> Error {
    Error::other(std::io::Error::from(std::io::ErrorKind::Unsupported))
}

fn linker(engine: &Engine) -> wasmtime::Result<Linker<WasiP1Ctx>> {
    let mut linker = Linker::new(engine);
    p1::add_to_linker_sync(&mut linker, |ctx: &mut WasiP1Ctx| ctx)?;
    linker.allow_shadowing(true);
    linker.func_wrap(WASI, "poll_oneoff", poll_oneoff)?;
    Ok(linker)
}

/// 待たずに、頼まれた出来事のすべてを、起きたものとして返す。`wasmtime-wasi` のものは、時計の出来事を、本当に待つ。
fn poll_oneoff(mut caller: Caller<'_, WasiP1Ctx>, subs: u32, events: u32, n: u32, got: u32) -> u32 {
    const FAULT: u32 = 21;
    const INVAL: u32 = 28;
    const SUBSCRIPTION: usize = 48;
    const EVENT: usize = 32;
    let Some(memory) = caller.get_export("memory").and_then(Extern::into_memory) else {
        return INVAL;
    };
    if n == 0 {
        return INVAL;
    }
    let data = memory.data_mut(&mut caller);
    for i in 0..n as usize {
        let sub = subs as usize + i * SUBSCRIPTION;
        // 頼みの頭: userdata（8 バイト）と、出来事の種類（1 バイト）。
        let Some(head) = data.get(sub..sub + 9).map(<[u8]>::to_vec) else {
            return FAULT;
        };
        let event = events as usize + i * EVENT;
        let Some(out) = data.get_mut(event..event + EVENT) else {
            return FAULT;
        };
        out.fill(0);
        out[..8].copy_from_slice(&head[..8]);
        out[10] = head[8];
    }
    match data.get_mut(got as usize..got as usize + 4) {
        Some(slot) => {
            slot.copy_from_slice(&n.to_le_bytes());
            0
        }
        None => FAULT,
    }
}

#[derive(Default)]
struct Ticking(AtomicU64);

impl Ticking {
    fn tick(&self) -> Duration {
        Duration::from_millis(self.0.fetch_add(1, Ordering::Relaxed))
    }
}

impl HostWallClock for Ticking {
    fn resolution(&self) -> Duration {
        Duration::from_millis(1)
    }

    fn now(&self) -> Duration {
        self.tick()
    }
}

impl HostMonotonicClock for Ticking {
    fn resolution(&self) -> u64 {
        1_000_000
    }

    fn now(&self) -> u64 {
        self.tick().as_nanos() as u64
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn touch(file: &Path) -> std::io::Result<()> {
    fs::File::options()
        .write(true)
        .open(file)?
        .set_modified(SystemTime::now())
}

/// 書きかけのファイルを、ほかの実行に読ませないように、別の名前で書いてから、名前を替える。
fn save(module: &Module, dir: &Path, file: &Path) -> std::io::Result<()> {
    let code = module.serialize().map_err(std::io::Error::other)?;
    fs::create_dir_all(dir)?;
    let partial = dir.join(format!("{}.partial", std::process::id()));
    fs::write(&partial, code)?;
    fs::rename(&partial, file)
}

/// ディレクトリの、最後に使った時刻（ファイルの更新時刻のうち、最も新しいもの）と、大きさ。
fn usage(dir: &Path) -> (SystemTime, u64) {
    let files = fs::read_dir(dir).into_iter().flatten().flatten();
    files.filter_map(|file| file.metadata().ok()).fold(
        (SystemTime::UNIX_EPOCH, 0),
        |(used, size), meta| {
            let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            (used.max(modified), size + meta.len())
        },
    )
}
