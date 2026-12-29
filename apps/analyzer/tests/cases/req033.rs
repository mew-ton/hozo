//! `Requirement.ANALYZER_REQ33` のケース。

use super::*;

pub(super) fn analyzer_req33(t: &mut Suite) {
    t.case(
            "元の model の `fields` にある名前のフィールド: 位置は、フィールドの名前。元が受け継いだフィールドも、元のフィールド",
            || {
                assert_diagnostics(
                    "model User { id: string; name: string; hash: string; }\nmodel P extends User {\n  hash: string;\n}\nmodel Q extends User {\n  name: int;\n  extra: string;\n}\nmodel R extends Q {\n  id: string;\n  extra: string;\n}\n",
                    &[
                        spans(ADDED, 3, 3, 4),
                        spans(ADDED, 6, 3, 4),
                        spans(ADDED, 10, 3, 2),
                        spans(ADDED, 11, 3, 5),
                    ],
                );
            },
        );
    t.case("同じ本体の `override` でなくした名前でも、誤り", || {
            assert_diagnostics(
                "model User { id: string; hash: string; }\nmodel S extends User {\n  override hash: never;\n  hash: int;\n}\n",
                &[spans(ADDED, 4, 3, 4)],
            );
        });
    t.case(
            "元の model がなくしたフィールドと同じ名前、元にない名前は、誤りでない",
            || {
                assert_diagnostics(
                    "model User { id: string; hash: string; }\nmodel Q extends User { override hash: never; }\nmodel Again extends Q { hash: int; other: int; }\n",
                    &[],
                );
            },
        );
    t.case(
            "受け継ぐフィールドと、畳んだ名前の同じフィールド: RES_REQ12。位置は、フィールドの名前。元が受け継いだフィールドと、元が足したフィールドも、受け継ぐ。フィールド一つに、一つ",
            || {
                assert_eq!(
                    marked("model Base { createdAt: string; id: string; }\nmodel D extends Base {\n  created_at: string;\n  ID: int;\n  other: int;\n}\nmodel Root { rootKey: int; }\nmodel Mid extends Root { }\nmodel Leaf extends Mid {\n  root_key: int;\n}\nmodel E extends D {\n  CREATEDAT: string;\n  Other: int;\n}\n"),
                    marks(&[("RES_REQ12", "created_at"), ("RES_REQ12", "ID"), ("RES_REQ12", "root_key"), ("RES_REQ12", "CREATEDAT"), ("RES_REQ12", "Other")]),
                );
            },
        );
    t.case(
            "同じ本体の `override … : never` でなくした名前とは、重ならない。型を変えた `override` の名前とは、重なる。元の model がなくした名前とも、重ならない",
            || {
                assert_eq!(
                    marked("model Base { createdAt: string; id: string; hash: string; tag: int; }\nmodel D extends Base {\n  override createdAt: never;\n  override tag: never;\n  created_at: string;\n  @x override id: string;\n  Id: int;\n}\nmodel E extends D { CreatedAt: int; HASH: int; TAG: int; }\ndecorator x() for field;\n"),
                    marks(&[("RES_REQ12", "Id"), ("RES_REQ12", "CreatedAt"), ("RES_REQ12", "HASH")]),
                );
            },
        );
    t.case(
            "元の model の `fields` にある名前は、TYPE_REQ13 だけ。同じ本体のフィールドどうしの重なり（ANALYZER_REQ20）とは、別に出る",
            || {
                assert_eq!(
                    marked("model Base { id: string; name: string; }\nmodel D extends Base {\n  id: int;\n  Name: int;\n  NAME: int;\n}\n"),
                    marks(&[("RES_REQ12", "NAME"), ("TYPE_REQ13", "id"), ("RES_REQ12", "Name"), ("RES_REQ12", "NAME")]),
                );
            },
        );
    t.case(
            "元のフィールドを受け継がない model のフィールドは、診断にしない",
            || {
                let got = parse_with(
                    &[(PATH, "model S extends T { id: int; }\nmodel T extends S { id: int; }\nmodel Attrs { [k: string]: int; }\nmodel More extends Attrs { k: int; }\nmodel A extends Nope { id: int; }\n")],
                    &[],
                );
                assert_eq!(codes(&got), [MISSING, INHERIT, INHERIT, INHERIT]);
            },
        );
    t.case(
            "語彙のファイルの model も、見る。診断の並びは、インデックスのキーの診断の後ろ",
            || {
                let got = parse_with(
                    &[(PATH, "model B { id: int; }\nmodel D extends B { id: int; }\nmodel K { [k: int]: int; }\n")],
                    &[(HTTP, "namespace http { model V { v: int; } model W extends V { v: int; } }\n")],
                );
                let found: Vec<(&str, Option<&str>)> =
                    got.iter().map(|d| (d.code.as_str(), d.file.as_deref())).collect();
                assert_eq!(found, [(KEY, Some(PATH)), (ADDED, Some(PATH)), (ADDED, Some(HTTP))]);
                assert_eq!(got[1].severity, Severity::Error);
                assert!(!got[1].message.is_empty());
            },
        );
}
