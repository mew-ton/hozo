//! 要求ごとのケース（番号の範囲でファイルを分ける）。

mod req011;
mod req012;
mod req013;
mod req014;
mod req015;
mod req016;
mod req017;
mod req018;
mod req019;
mod req020;
mod req021;
mod req022;
mod req023;
mod req024;
mod req025;
mod req026;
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
    req011: cli_req11;
    req012: cli_req12;
    req013: cli_req13;
    req014: cli_req14;
    req015: cli_req15;
    req016: cli_req16;
    req017: cli_req17;
    req018: cli_req18;
    req019: cli_req19;
    req020: cli_req20;
    req021: cli_req21;
    req022: cli_req22;
    req023: cli_req23;
    req024: cli_req24;
    req025: cli_req25;
    req026: cli_req26;
    req027: cli_req27;
}

#[test]
fn requirements() {
    run_requirements(&Cli);
}
