//! `Requirement.ANALYZER_REQ104` のケース。

use super::*;

pub(super) fn analyzer_req104(t: &mut Suite) {
    t.case(
            "絞り込んだ型から、自分に戻る宣言: フィールド、インデックスの値、アームの型。`?` と `[]` を通っても、同じ。位置は、宣言の名前",
            || {
                assert_diagnostics(
                    "classify K of A { X; Y; }\nmodel A { a: nullable<A on K.X>; b: list<A on K.X>; }\nclassify L of I { X; Y; }\nmodel I { [name: string]: I on L.X; }\nclassify N of U { X; Y; }\nunion U { One: U on N.X; Two: string; }\n",
                    &[
                        spans(NARROWED_CYCLE, 2, 7, 1),
                        spans(NARROWED_CYCLE, 4, 7, 1),
                        spans(NARROWED_CYCLE, 6, 7, 1),
                    ],
                );
            },
        );
    t.case(
            "いくつの宣言を経て戻っても、診断は、絞り込んだ型を持つ宣言に出る。輪に入らない宣言と、絞り込んだ型のない輪は、診断にしない",
            || {
                assert_diagnostics(
                    "classify K of A { X; Y; }\nmodel A { b: B?; }\nmodel B { c: C[]; }\nmodel C { a: A on K.X; }\nmodel Out { a: A on K.X; next: Out?; }\nmodel Self2 { me: Self2?; out: Out; }\n",
                    &[spans(NARROWED_CYCLE, 4, 7, 1)],
                );
            },
        );
    t.case(
            "その場で書いた model は、それを書いた union に出る。union のアームからも戻っても、一つ",
            || {
                assert_diagnostics(
                    "classify K of U { X; Y; }\nunion U { One: { back: U on K.X; }; Two: U on K.Y; Three: string; }\n",
                    &[spans(NARROWED_CYCLE, 2, 7, 1)],
                );
            },
        );
    t.case(
            "受け継いだフィールドから戻る model にも出る。代わりを含む型は、どの宣言も指さない",
            || {
                let got = parse_with(
                    &[(PATH, "classify K of D { X; Y; }\nmodel B { next: nullable<D on K.X>; }\nmodel D extends B { }\nmodel Gone { me: nullable<Gone on Nope.X>; }\n")],
                    &[],
                );
                let found: Vec<i64> = got
                    .iter()
                    .filter(|d| d.code == NARROWED_CYCLE)
                    .map(|d| d.range.as_ref().expect("a range").start.line)
                    .collect();
                assert_eq!(found, [3]);
            },
        );
    t.case(
            "語彙のファイルの宣言も見る。並びは、宣言の順で、`TYPE_REQ18` の後ろ。重さは error",
            || {
                let got = parse_with(
                    &[(PATH, "namespace a {\n  classify K of A { X; Y; }\n  model A { a: nullable<A on K.X>; }\n}\nclassify L of T { X; Y; }\nmodel T { t: T on L.X; }\n")],
                    &[(HTTP, "namespace http { classify K of V { X; Y; } model V { v: nullable<V on K.X>; } }\n")],
                );
                let found: Vec<(&str, Option<&str>, i64)> = got
                    .iter()
                    .map(|d| (d.code.as_str(), d.file.as_deref(), d.range.as_ref().expect("a range").start.line))
                    .collect();
                assert_eq!(
                    found,
                    [
                        (FINITE, Some(PATH), 6),
                        (NARROWED_CYCLE, Some(PATH), 6),
                        (NARROWED_CYCLE, Some(PATH), 3),
                        (NARROWED_CYCLE, Some(HTTP), 1),
                    ]
                );
                assert!(got.iter().all(|d| d.severity == Severity::Error && !d.message.is_empty()));
            },
        );
}
