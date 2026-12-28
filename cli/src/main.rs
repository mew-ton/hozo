//! 実行ファイル `hozoc`。

use std::cell::RefCell;
use std::io::Write;
use std::path::Path;
use std::rc::Rc;

fn sandbox(cwd: &Path, env: &dyn Fn(&str) -> Option<String>) -> hozoc::Sandbox {
    let stderr = Rc::new(RefCell::new(std::io::stderr()));
    hozoc::Sandbox::new(cwd, hozoc::cache_dir(env), stderr)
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
        Ok(cwd) => hozoc::run(
            &cwd,
            hozoc::Tools {
                analyzer: Rc::new(hozo_analyzer::ops()),
                linter: Rc::new(hozo_lint::ops()),
                host: Rc::new(hozo_plugin_host::ops(Rc::new(sandbox(&cwd, &env)))),
                channel: hozoc::Channel {
                    input: Box::new(std::io::stdin()),
                    output: Box::new(std::io::stdout()),
                },
            },
            &args,
            &env,
            &mut stdout,
            &mut stderr,
        ),
        Err(e) => {
            let _ = writeln!(stderr, "hozoc: {e}");
            70
        }
    };
    let _ = stdout.flush();
    std::process::exit(code);
}
