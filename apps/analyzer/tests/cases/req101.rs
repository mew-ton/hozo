//! `Requirement.ANALYZER_REQ101` のケース。

use super::*;

pub(super) fn analyzer_req101(t: &mut Suite) {
    let found = |content: &str| {
        let arms = marked(content).into_iter();
        arms.filter(|(code, _)| code == "MATCH_REQ2" || code == "MATCH_REQ8")
            .collect::<Vec<_>>()
    };
    t.case(
            "名前で並べたケースに、分類のケースでないものか、二度目のものがあれば MATCH_REQ2。`match` 一つに、一つで、位置は、分類の名前。`else` があっても、当たる",
            || {
                let content = "namespace a {\n  model M { id: string; }\n  exception Failed;\n  exception Other;\n  classify Kind of M { A; B; C; }\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  fn send(): throws Failed, Other;\n  fn note();\n  fn f(m: M) {\n    match (m by Kind) { A => note(); B, C => note(); }\n    match (m by Kind) { A, X => note(); B, C => note(); }\n    match (m by Kind) { A => note(); A, B => note(); C => note(); }\n    match (m by Kind) { A, X => note(); A => note(); else => note(); }\n  }\n}\n";
                let wants = marks(&[
                    ("MATCH_REQ2", "Kind"),
                    ("MATCH_REQ2", "Kind"),
                    ("MATCH_REQ2", "Kind"),
                ]);
                assert_eq!(found(content), wants);
            },
        );
    t.case(
            "`else` のアームがなく、並べていないケースがあれば MATCH_REQ2。`else` があれば、当たらない。アームのない `match`（読めない）も、当たらない",
            || {
                let content = "namespace a {\n  model M { id: string; }\n  exception Failed;\n  exception Other;\n  classify Kind of M { A; B; C; }\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  fn send(): throws Failed, Other;\n  fn note();\n  fn f(m: M) {\n    match (m by Kind) { A => note(); B => note(); }\n    match (m by Kind) { A => note(); else => note(); }\n    match (m by Kind) { }\n  }\n}\n";
                let wants = marks(&[
                    ("MATCH_REQ2", "Kind"),
                ]);
                assert_eq!(found(content), wants);
            },
        );
    t.case(
            "読めなかったアームを持つ `match` は、足りないケースでは、当たらない。分類にないケースでは、当たる",
            || {
                let content = "namespace a {\n  model M { id: string; }\n  exception Failed;\n  exception Other;\n  classify Kind of M { A; B; C; }\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  fn send(): throws Failed, Other;\n  fn note();\n  fn f(m: M) {\n    match (m by Kind) { A => note(); default => note(); }\n    match (m by Kind) { X => note(); default => note(); }\n  }\n}\n";
                let wants = marks(&[
                    ("MATCH_REQ2", "Kind"),
                ]);
                assert_eq!(found(content), wants);
            },
        );
    t.case(
            "標準の分類のケースは、`list` が `Empty`、`HasItems`、`nullable` が `None`、`Some`",
            || {
                let content = "namespace a {\n  model M { id: string; }\n  exception Failed;\n  exception Other;\n  classify Kind of M { A; B; C; }\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  fn send(): throws Failed, Other;\n  fn note();\n  fn f(ms: M[], o: M?) {\n    match (ms by list) { Empty => note(); HasItems => note(); }\n    match (o by nullable) { None => note(); Some => note(); }\n    match (ms by list) { Empty => note(); }\n    match (o by nullable) { None => note(); HasItems => note(); }\n  }\n}\n";
                let wants = marks(&[
                    ("MATCH_REQ2", "list"),
                    ("MATCH_REQ2", "nullable"),
                ]);
                assert_eq!(found(content), wants);
            },
        );
    t.case(
            "受けた例外を分ける `catch` と `match` も、同じに確かめる",
            || {
                let content = "namespace a {\n  model M { id: string; }\n  exception Failed;\n  exception Other;\n  classify Kind of M { A; B; C; }\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  fn send(): throws Failed, Other;\n  fn note();\n  fn f() {\n    try {\n      send();\n    } catch (e by Failure) {\n      Soft => note();\n    }\n    try {\n      send();\n    } catch (e) {\n      match (e by Failure) { Soft => note(); Rest => note(); else => note(); }\n    }\n  }\n}\n";
                let wants = marks(&[
                    ("MATCH_REQ2", "Failure"),
                    ("MATCH_REQ8", "else => note();"),
                ]);
                assert_eq!(found(content), wants);
            },
        );
    t.case(
            "受けるケースのない `else` のアームは MATCH_REQ8 で、位置は、そのアーム。分類にないケースや、二度目のケースは、並べたうちに数えない",
            || {
                let content = "namespace a {\n  model M { id: string; }\n  exception Failed;\n  exception Other;\n  classify Kind of M { A; B; C; }\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  fn send(): throws Failed, Other;\n  fn note();\n  fn f(m: M) {\n    match (m by Kind) { A => note(); B, C => note(); else => note(); }\n    match (m by Kind) { A, B => note(); X, A => note(); else => note(); }\n  }\n}\n";
                let wants = marks(&[
                    ("MATCH_REQ8", "else => note();"),
                    ("MATCH_REQ2", "Kind"),
                ]);
                assert_eq!(found(content), wants);
            },
        );
    t.case(
            "代わりの名前の分類の `match` は、当たらない",
            || {
                let content = "namespace a {\n  model M { id: string; }\n  exception Failed;\n  exception Other;\n  classify Kind of M { A; B; C; }\n  classify Failure of any exception {\n    Soft: any exception as Failed;\n    Rest: any exception as else;\n  }\n  fn send(): throws Failed, Other;\n  fn note();\n  fn f(m: M) {\n    match (m by Nowhere) { A => note(); else => note(); }\n    match (m by Nowhere) { A => note(); A => note(); }\n  }\n}\n";
                let wants = marks(&[
                ]);
                assert_eq!(found(content), wants);
            },
        );
}
