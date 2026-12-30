//! `Requirement.CONFIG_REQ28` のケース。

use super::*;

pub(super) fn config_req28(t: &mut Suite) {
    t.case(
        "使える単位のトランスパイラから、語彙を選ぶ: どの単位のものも",
        || {
            let loaded = with_units(vec![unit(1, &["go"]), unit(2, &["go-http-server"])]);
            assert_selected(
                &loaded,
                &plugins(),
                &[file("go", "spec/go.hozo"), file("http", "spec/http.hozo")],
            );
        },
    );
    t.case(
        "使わない単位のトランスパイラからは、選ばない",
        || {
            let lacking = Unit {
                out: String::new(),
                ..unit(1, &["go"])
            };
            let outside = Unit {
                out: "..".to_string(),
                ..unit(2, &["go-http-server"])
            };
            let doubled = unit(3, &["go-valid", "go-valid"]);
            assert_selected(
                &with_units(vec![lacking, outside, doubled]),
                &plugins(),
                &[],
            );
        },
    );
}
