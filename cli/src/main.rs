//! 実行ファイル `hozoc`。

use std::cell::RefCell;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

fn workers(cwd: &Path, cache: Option<PathBuf>) -> hozoc::Workers {
    let stderr = Rc::new(RefCell::new(std::io::stderr()));
    let sandbox = hozoc::Sandbox::new(cwd, cache, stderr);
    hozoc::Workers {
        analyzer: Rc::new(hozo_analyzer::ops()),
        linter: Rc::new(hozo_lint::ops()),
        host: Rc::new(hozo_plugin_host::ops(Rc::new(sandbox))),
    }
}

fn main() {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let mut stdout = std::io::stdout();
    let mut stderr = std::io::stderr();
    let env = |name: &str| std::env::var(name).ok();
    let code = match std::env::current_dir() {
        Ok(cwd) => {
            let cache = hozoc::cache_dir(&env);
            let again = (cwd.clone(), cache.clone());
            hozoc::run(
                &cwd,
                hozoc::Tools {
                    workers: workers(&cwd, cache),
                    background: Arc::new(move || workers(&again.0, again.1.clone())),
                    channel: hozoc::Channel {
                        input: Box::new(std::io::stdin()),
                        output: Box::new(std::io::stdout()),
                    },
                },
                &args,
                &env,
                &mut stdout,
                &mut stderr,
            )
        }
        Err(e) => {
            let _ = writeln!(stderr, "hozoc: {e}");
            70
        }
    };
    let _ = stdout.flush();
    std::process::exit(code);
}
