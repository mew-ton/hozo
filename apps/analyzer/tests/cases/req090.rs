//! `Requirement.ANALYZER_REQ90` のケース。

use super::*;

pub(super) fn analyzer_req90(t: &mut Suite) {
    t.case(
            "例外の分類: `any exception as …` を持たないケースと、二つ持つケースと、`X as …` を持つケースは CLS_REQ10。位置は、ケースの名前",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  exception Failed;\n  exception Broken;\n  model M { id: string; }\n  classify C of any exception {\n    None;\n    Twice: any exception as Failed, any exception as Broken;\n    Value: M as M;\n    Mixed: any exception as Failed, M as M;\n    Rest: any exception as else;\n  }\n}\n", "CLS_REQ10"),
                    marks(&[("CLS_REQ10", "None"), ("CLS_REQ10", "Twice"), ("CLS_REQ10", "Value"), ("CLS_REQ10", "Mixed")]),
                );
            },
        );
    t.case(
            "例外の分類: 前に書いた名前と、同じ例外を指す名前は CLS_REQ10。位置は、その名前。前のケースの名前も、同じケースの前の名前も数え、例外の union は、メンバーの例外に開く",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  exception Failed;\n  exception Broken;\n  exception Lost;\n  union Transport { Broken; Lost; }\n  classify C of any exception {\n    Soft: any exception as Failed | Failed;\n    Hard: any exception as Transport;\n    Late: any exception as Lost | Failed;\n    Other: any exception as else;\n  }\n}\n", "CLS_REQ10"),
                    marks(&[("CLS_REQ10", "Failed"), ("CLS_REQ10", "Lost"), ("CLS_REQ10", "Failed")]),
                );
            },
        );
    t.case(
            "例外の分類: 同じ例外は、別の classify の名前と比べない。union の名前が、前の名前と同じ例外を指せば、その union の名前が CLS_REQ10",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  exception Failed;\n  exception Broken;\n  union Transport { Broken; Failed; }\n  classify C of any exception {\n    Soft: any exception as Failed;\n  }\n  classify D of any exception {\n    Soft: any exception as Failed;\n    Hard: any exception as Transport;\n  }\n}\n", "CLS_REQ10"),
                    marks(&[("CLS_REQ10", "Transport")]),
                );
            },
        );
    t.case(
            "例外の分類: 指す例外が代わり `$missing:exception` の名前は、診断にせず、前に書いた名前にも数えない。数が合わないケースの名前は、前に書いた名前に数えない",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  exception Failed;\n  model M { id: string; }\n  union Odd { M; }\n  classify C of any exception {\n    Soft: any exception as Nope | Nope;\n    Hard: any exception as Odd | Odd;\n    Twice: any exception as Failed, any exception as Failed;\n    Once: any exception as Failed;\n  }\n}\n", "CLS_REQ10"),
                    marks(&[("CLS_REQ10", "Twice")]),
                );
            },
        );
    t.case(
            "例外の分類: union の指す例外の一部が代わり `$missing:exception` でも、残りの例外は、前に書いた名前と比べる",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  exception Failed;\n  model M { id: string; }\n  union Part { M; Failed; }\n  classify C of any exception {\n    Soft: any exception as Failed;\n    Hard: any exception as Part;\n  }\n}\n", "CLS_REQ10"),
                    marks(&[("CLS_REQ10", "Part")]),
                );
            },
        );
    t.case(
            "例外の分類でない classify の `any exception as …` は CLS_REQ10。位置は、その `any`。対象が `never` の classify も",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  exception Failed;\n  model M { id: string; }\n  classify C of M {\n    A: any exception as Failed, any exception as else;\n    B;\n  }\n  classify N of never {\n    A: any exception as Failed;\n  }\n}\n", "CLS_REQ10"),
                    marks(&[("CLS_REQ10", "any"), ("CLS_REQ10", "any"), ("CLS_REQ10", "any")]),
                );
            },
        );
    t.case(
            "診断の並び: CLS_REQ10 は、どの classify の `as else`（CLS_REQ7）と `as none`（CLS_REQ8）の診断よりも後ろで、classify を書いた順",
            || {
                assert_eq!(
                    marked("namespace a {\n  exception Failed;\n  model M { id: string; }\n  classify C of any exception {\n    A;\n  }\n  classify D of M {\n    A: M as else;\n  }\n  classify E of M {\n    A: any exception as Failed;\n  }\n}\n"),
                    marks(&[("CLS_REQ7", "else"), ("CLS_REQ10", "A"), ("CLS_REQ10", "any")]),
                );
            },
        );
}
