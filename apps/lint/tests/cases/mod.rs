//! 要求ごとのケース（要求一つを一ファイルに）。

mod req001;
mod req002;
mod req003;
mod req004;
mod req005;

use super::*;

/// 要求 `$req` のケースを、ファイル `$module` の同じ名前の関数に任せる。
macro_rules! delegated {
    ($($module:ident: $($req:ident),+;)+) => {
        impl Requirements for Cases {
            $($(fn $req(&self, t: &mut Suite) {
                $module::$req(t);
            })+)+
        }
    };
}

delegated! {
    req001: lint_req1;
    req002: lint_req2;
    req003: lint_req3;
    req004: lint_req4;
    req005: lint_req5;
}

#[test]
fn requirements() {
    run_requirements(&Cases);
}
