//! `Requirement.ANALYZER_REQ91` のケース。

use super::*;

pub(super) fn analyzer_req91(t: &mut Suite) {
    t.case(
            "包む相手を受ける引数の名前で始まる、値の位置の名前は DEC_REQ15。位置は、最初の要素。呼び出しの名前は、当たらない",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  fn note(label: string);\n  decorator fn d(next: fn) {\n    note(next);\n    note(next.label);\n    next();\n  }\n}\n", "DEC_REQ15"),
                    marks(&[("DEC_REQ15", "next"), ("DEC_REQ15", "next")]),
                );
            },
        );
    t.case(
            "型を持たない `decorator fn` の引数（`any …`、`|` でつないだ型、残りの引数）で始まる、値の位置と呼び出しの名前は DEC_REQ19。型を一つ書いた引数は、当たらない",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  state log: list<string>;\n  fn note(text: string);\n  decorator fn d(next: fn, target: any state, value: string | int, label: string, ...labels: string) {\n    note(target);\n    note(value);\n    note(label);\n    note(labels);\n    target.post(label);\n    next();\n  }\n}\n", "DEC_REQ19"),
                    marks(&[("DEC_REQ19", "target"), ("DEC_REQ19", "value"), ("DEC_REQ19", "labels"), ("DEC_REQ19", "target")]),
                );
            },
        );
    t.case(
            "診断の並び: ほかの、本体の名前の診断と合わせて、書いた順",
            || {
                assert_eq!(
                    marked("namespace a {\n  fn note(text: string);\n  decorator fn d(next: fn, ...labels: string) {\n    note(nope);\n    note(next);\n    note(labels);\n    next();\n  }\n}\n"),
                    marks(&[("RES_REQ1", "nope"), ("DEC_REQ15", "next"), ("DEC_REQ19", "labels")]),
                );
            },
        );
}
