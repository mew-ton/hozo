//! 実行ファイル `hozoc`。

use std::io::Write;
use std::rc::Rc;

fn main() {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let mut stdout = std::io::stdout();
    let mut stderr = std::io::stderr();
    let code = match std::env::current_dir() {
        Ok(cwd) => hozoc::run(
            &cwd,
            Rc::new(hozo_analyzer::ops()),
            Rc::new(hozo_lint::ops()),
            &args,
            &|name| std::env::var(name).ok(),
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
