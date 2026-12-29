//! 要求ごとのケース（番号の範囲でファイルを分ける）。

mod req011a;
mod req011b;
mod req012_014;
mod req015_021;
mod req022_026;
mod req027;

use super::*;

/// 要求 `$req` のケースを、ファイル `$module` の同じ名前の関数に任せる。
macro_rules! delegated {
    ($($module:ident: $($req:ident),+;)+) => {
        impl Requirements for Cli {
            $($(fn $req(&self, t: &mut Suite) {
                $module::$req(t);
            })+)+
        }
    };
}

delegated! {
    req011a: cli_req11;
    req012_014: cli_req12, cli_req13, cli_req14;
    req015_021: cli_req15, cli_req16, cli_req17, cli_req18, cli_req19, cli_req20, cli_req21;
    req022_026: cli_req22, cli_req23, cli_req24, cli_req25, cli_req26;
    req027: cli_req27;
}

#[test]
fn requirements() {
    run_requirements(&Cli);
}
