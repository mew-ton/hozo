//! 要求ごとのケース（要求一つを一ファイルに）。

mod req001;
mod req002;
mod req003;
mod req004;
mod req005;
mod req007;
mod req008;
mod req009;
mod req010;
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
mod req028;
mod req029;
mod req030;
mod req031;
mod req032;
mod req033;
mod req034;
mod req035;
mod req036;
mod req037;

use super::*;

/// 要求 `$req` のケースを、ファイル `$module` の同じ名前の関数に任せる。
macro_rules! delegated {
    ($($module:ident: $($req:ident),+;)+) => {
        impl Requirements for Config {
            $($(fn $req(&self, t: &mut Suite) {
                $module::$req(t);
            })+)+
        }
    };
}

delegated! {
    req001: config_req1;
    req002: config_req2;
    req003: config_req3;
    req004: config_req4;
    req005: config_req5;
    req007: config_req7;
    req008: config_req8;
    req009: config_req9;
    req010: config_req10;
    req011: config_req11;
    req012: config_req12;
    req013: config_req13;
    req014: config_req14;
    req015: config_req15;
    req016: config_req16;
    req017: config_req17;
    req018: config_req18;
    req019: config_req19;
    req020: config_req20;
    req021: config_req21;
    req022: config_req22;
    req023: config_req23;
    req024: config_req24;
    req025: config_req25;
    req026: config_req26;
    req027: config_req27;
    req028: config_req28;
    req029: config_req29;
    req030: config_req30;
    req031: config_req31;
    req032: config_req32;
    req033: config_req33;
    req034: config_req34;
    req035: config_req35;
    req036: config_req36;
    req037: config_req37;
}

#[test]
fn requirements() {
    run_requirements(&Config);
}
