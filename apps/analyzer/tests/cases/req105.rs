//! `Requirement.ANALYZER_REQ105` のケース。

use super::*;

pub(super) fn analyzer_req105(t: &mut Suite) {
    t.case(
            "`presence` のケースと、`literal` のケース: 後に書いた方の、`T` の、最初の字句。op の分類、状態の分類も、同じ",
            || {
                assert_diagnostics(
                    "classify A of boolean? { Yes: boolean? as true; Any: boolean? as boolean; }\nclassify B of boolean? { Any: boolean? as boolean; Yes: boolean? as true; No: boolean? as false; }\nfn find(): boolean?;\nclassify C of find { Yes: find as true; Any: find as boolean; }\nstate flag: nullable<boolean>;\nclassify D of flag { Yes: flag as true; Any: flag as boolean; }\n",
                    &[
                        spans(OVERLAP, 1, 66, 7),
                        spans(OVERLAP, 2, 69, 4),
                        spans(OVERLAP, 2, 91, 5),
                        spans(OVERLAP, 4, 54, 7),
                        spans(OVERLAP, 6, 54, 7),
                    ],
                );
            },
        );
    t.case(
            "共通の値のない分類、述語で決まる分類、対象のない分類は、診断にしない",
            || {
                assert_diagnostics(
                    "classify A of boolean? { Yes: boolean? as true; No: boolean? as false; Unset: boolean? as else; }\nclassify B of boolean? { Some: boolean? as boolean; Gone: boolean? as none; }\nclassify C of boolean? { Yes: boolean? as true; Any: boolean? as boolean; Other; }\nclassify D of never { X; Y; }\n",
                    &[],
                );
            },
        );
    t.case(
        "語彙のファイルの classify も見る。並びは、ほかの、ケースの誤りの後ろ",
        || {
            let overlap =
                "classify A of boolean? { Yes: boolean? as true; Any: boolean? as boolean; }\n";
            let content = format!("{overlap}classify B of any exception {{ X; }}\n");
            let got = parse_with(
                &[(PATH, &content)],
                &[(HTTP, &format!("namespace http {{ {overlap} }}"))],
            );
            let found: Vec<(&str, Option<&str>)> = got
                .iter()
                .map(|d| (d.code.as_str(), d.file.as_deref()))
                .collect();
            assert_eq!(
                found,
                [
                    ("CLS_REQ10", Some(PATH)),
                    (OVERLAP, Some(PATH)),
                    (OVERLAP, Some(HTTP)),
                ]
            );
            assert!(got
                .iter()
                .all(|d| d.severity == Severity::Error && !d.message.is_empty()));
        },
    );
}
