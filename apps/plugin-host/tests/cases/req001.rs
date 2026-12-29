//! `Requirement.PLUGINHOST_REQ1` のケース。

use super::*;

pub(super) fn pluginhost_req1(t: &mut Suite) {
    t.case(
        "宣言、フィールド、ケースのデコレータで選ぶ",
        || {
            let plugins = [
                plugin("cli", &["design.cli"]),
                plugin("db", &["design.db"]),
                plugin("http", &["design.http"]),
                plugin("valid", &["design.valid"]),
            ];
            let decls = vec![
                model("shop.Order", 3, &["design.http.get"], &["design.db.id"]),
                classify("shop.Kind", "design.valid.message"),
            ];
            assert_eq!(
                consulted(&plugins, decls),
                ["read db", "read http", "read valid"]
            );
        },
    );
    t.case(
        "名前空間は、最後の名前を除いた全体を比べる",
        || {
            let plugins = [plugin("db", &["design"]), plugin("http", &["design.http"])];
            let deeper = vec![model("shop.Order", 3, &["design.http.v2.get"], &[])];
            assert_eq!(consulted(&plugins, deeper), [""; 0]);
        },
    );
    t.case(
        "どれか一つの名前空間で足り、一度だけ送る",
        || {
            let plugins = [plugin("web", &["design.html", "design.http", "design.db"])];
            let decls = vec![model(
                "shop.Order",
                3,
                &["design.http.get", "design.http.auth"],
                &["design.db.id"],
            )];
            assert_eq!(consulted(&plugins, decls), ["read web"]);
        },
    );
    t.case("名前の辞書順に送る", || {
        let plugins = [http(), plugin("a", &["design.http"])];
        let decls = vec![model("shop.Order", 3, &["design.http.get"], &[])];
        assert_eq!(consulted(&plugins, decls), ["read a", "read http"]);
    });
}
