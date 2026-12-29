//! `Requirement.ANALYZER_REQ31` のケース。

use super::*;

pub(super) fn analyzer_req31(t: &mut Suite) {
    t.case(
            "`extends` を二つ以上辿った先が、代わりに写る model も、`override` を診断にしない",
            || {
                assert_eq!(marked("namespace a {\n  model D extends Lost { extra: int; }\n  model Deep extends D { override id: string; }\n}\n"), marks(&[("RES_REQ1", "Lost")]));
            },
        );
    t.case(
            "`extends` を辿ると、自分に戻る model: 循環の中の model それぞれが、TYPE_REQ10。位置は、`extends` の先の名前",
            || {
                assert_diagnostics(
                    "namespace a {\n  model S extends T { }\n  model T extends a.S { }\n  model Self extends Self { }\n  model C1 extends C2 { }\n  model C2 extends C3 { }\n  model C3 extends C1 { }\n}\n",
                    &[
                        spans(INHERIT, 2, 19, 1),
                        spans(INHERIT, 3, 19, 3),
                        spans(INHERIT, 4, 22, 4),
                        spans(INHERIT, 5, 20, 2),
                        spans(INHERIT, 6, 20, 2),
                        spans(INHERIT, 7, 20, 2),
                    ],
                );
            },
        );
    t.case(
            "循環の中の model を元にした、循環の外の model は、誤りでない。循環の中の model の `override` は、診断にしない",
            || {
                assert_diagnostics(
                    "model S extends T { override id: never; }\nmodel T extends S { override id: never; }\nmodel Tail extends S { extra: string; }\nmodel Tail2 extends Tail { override extra: never; }\n",
                    &[spans(INHERIT, 1, 17, 1), spans(INHERIT, 2, 17, 1)],
                );
            },
        );
    t.case(
            "`extends` の先が、インデックスを書いた model: 位置は、`extends` の先の名前。その model の `override` は、診断にしない",
            || {
                assert_diagnostics(
                    "model Attrs { [name: string]: string; }\nmodel More extends Attrs { extra: string; override name: never; }\n",
                    &[spans(INHERIT, 2, 20, 5)],
                );
            },
        );
    t.case(
            "`extends` を書かない model の `override`: 位置は、`override` したフィールドの名前",
            || {
                assert_diagnostics(
                    "decorator mark for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\nmodel Plain {\n  id: string;\n  @mark() override id;\n  override nope: never;\n}\n",
                    &[spans(INHERIT, 4, 20, 2), spans(INHERIT, 5, 12, 4)],
                );
            },
        );
    t.case(
            "union のアームに、その場で書いた model の `override`",
            || {
                assert_diagnostics(
                    "union U {\n  Arm: {\n    x: string;\n    override x: never;\n  };\n  Other: { override y: string; };\n  Plain: string;\n}\n",
                    &[spans(INHERIT, 4, 14, 1), spans(INHERIT, 6, 21, 1)],
                );
            },
        );
    t.case(
            "元の model の `fields` にない名前の `override`: 元がなくしたフィールド、本体で足したフィールドを含む",
            || {
                assert_diagnostics(
                    "model User { id: string; hash: string; }\nmodel P extends User { override nope: never; }\nmodel Q extends User { override hash: never; }\nmodel R extends Q { override hash: never; }\nmodel S extends User {\n  extra: string;\n  override extra: never;\n}\n",
                    &[
                        spans(INHERIT, 2, 33, 4),
                        spans(INHERIT, 4, 30, 4),
                        spans(INHERIT, 7, 12, 5),
                    ],
                );
            },
        );
    t.case(
            "元の model の `fields` にある名前の `override` は、TYPE_REQ10 でない: 受け継いだフィールド、二度目の `override`（TYPE_REQ15）を含む",
            || {
                assert_diagnostics(
                    "model User { id: string; hash: string; }\nmodel Q extends User { override hash: never; extra: int; }\nmodel R extends Q { override id: never; override extra: never; override id: never; }\nmodel Admin extends User { }\n",
                    &[spans(SHAPE, 3, 73, 2)],
                );
            },
        );
    t.case(
            "`extends` の先が、代わりに写る model の `override` は、診断にしない",
            || {
                let got = parse_with(
                    &[(PATH, "scalar S extends string;\nmodel A extends Nope { override y: never; }\nmodel C extends S { override y: never; }\n")],
                    &[],
                );
                assert_eq!(codes(&got), [MISSING, REJECTED]);
            },
        );
    t.case(
            "語彙のファイルの model も、見る。診断の並びは、scalar の元の診断の後ろで、ファイルの順と、宣言の順",
            || {
                let got = parse_with(
                    &[
                        (PATH, "namespace a { model X { override x: never; } }\nmodel Y { override y: never; }\nmodel W { override w: never; }\nunion U { Arm: { override u: never; }; }\nscalar L extends string[];\n"),
                        ("spec/b.hozo", "model Z extends Z { }\n"),
                    ],
                    &[(HTTP, "namespace http { model V { override v: never; } }\n")],
                );
                let found: Vec<(&str, Option<&str>, i64)> = got
                    .iter()
                    .map(|d| (d.code.as_str(), d.file.as_deref(), d.range.as_ref().expect("a range").start.line))
                    .collect();
                assert_eq!(
                    found,
                    [
                        (BASE, Some(PATH), 5),
                        (INHERIT, Some(PATH), 2),
                        (INHERIT, Some(PATH), 3),
                        (INHERIT, Some(PATH), 4),
                        (INHERIT, Some(PATH), 1),
                        (INHERIT, Some("spec/b.hozo"), 1),
                        (INHERIT, Some(HTTP), 1),
                    ]
                );
            },
        );
    t.case(
        "診断は、重さが error で、メッセージを持つ",
        || {
            let got = parse_with(&[(PATH, "model M { override x: never; }\n")], &[]);
            assert_eq!(got.len(), 1, "{got:?}");
            assert_eq!(got[0].severity, Severity::Error);
            assert_eq!(got[0].code, INHERIT);
            assert!(!got[0].message.is_empty());
        },
    );
}
