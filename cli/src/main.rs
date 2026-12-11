//! 実行ファイル `hozoc` の入口。

use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = hozoc::run(
        Path::new("."),
        hozoc::analyzer(),
        &args,
        &mut std::io::stdout(),
        &mut std::io::stderr(),
    );
    std::process::exit(code);
}
