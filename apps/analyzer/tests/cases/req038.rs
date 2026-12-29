//! `Requirement.ANALYZER_REQ38` のケース。

use super::*;

pub(super) fn analyzer_req38(t: &mut Suite) {
    t.case(
            "二度書いた、なくすフィールドに足した、何も変えない: 位置は、`override` したフィールドの名前",
            || {
                assert_diagnostics(
                    "decorator mark for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\nscalar Email extends string;\nmodel User {\n  id: string;\n  email: Email;\n  name: string;\n  hash: string;\n  salt: string;\n}\nmodel D extends User {\n  override id;\n  override email: Email;\n  /** 新しい説明 */\n  override name;\n  @mark()\n  override hash: never;\n  /** もう要らない */\n  override salt: never;\n}\nmodel D2 extends User {\n  /** 説明だけ */\n  override name: string;\n  @mark() override id;\n  override id: Email;\n  override hash: never;\n  override hash: never;\n  override email: single<Email>;\n}\n",
                    &[
                        spans(SHAPE, 11, 12, 2),
                        spans(SHAPE, 12, 12, 5),
                        spans(SHAPE, 14, 12, 4),
                        spans(SHAPE, 16, 12, 4),
                        spans(SHAPE, 18, 12, 4),
                        spans(SHAPE, 22, 12, 4),
                        spans(SHAPE, 24, 12, 2),
                        spans(SHAPE, 26, 12, 4),
                        spans(SHAPE, 27, 12, 5),
                    ],
                );
            },
        );
    t.case(
            "誤りでない形: デコレータを足す、型を変える（説明のコメントを付けてもよい）、何も付けずになくす",
            || {
                assert_diagnostics(
                    "decorator mark for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\nscalar Email extends string;\nmodel User { id: string; email: string; name: string; hash: string; }\nmodel D extends User {\n  @mark() override id;\n  /** 連絡先 */\n  override email: Email;\n  /** 表示名 */\n  @mark() override name: string;\n  override hash: never;\n}\n",
                    &[],
                );
            },
        );
    t.case(
            "見るのは、元のフィールドを受け継ぐ model の、元の model の `fields` にある名前への `override` だけ",
            || {
                let got = parse_with(
                    &[(PATH, "model U { a: string; }\nmodel D extends U { override nope; override nope; }\nmodel P { override a; }\nmodel C extends Gone { override a; }\nmodel Attrs { [k: string]: int; }\nmodel More extends Attrs { override k; }\nmodel S extends T { s: string; override t; }\nmodel T extends S { t: string; override s; }\n")],
                    &[],
                );
                assert_eq!(
                    codes(&got),
                    [MISSING, INHERIT, INHERIT, INHERIT, INHERIT, INHERIT, INHERIT]
                );
            },
        );
    t.case(
        "代わりを含む型は、どの型とも、等しいとしない",
        || {
            let got = parse_with(
                &[(
                    PATH,
                    "model U { a: Nope; }\nmodel D extends U { override a: Nope; }\n",
                )],
                &[],
            );
            assert_eq!(codes(&got), [MISSING, MISSING]);
        },
    );
    t.case(
            "`CaseType` が等しいかは、`cases` の並びの順によらない。代わりの `classify` か、代わりの `of` を持つ型は、どの型とも、等しいとしない",
            || {
                let got = parse_with(
                    &[(PATH, "classify Stage of Order { Open; Closed; }\nmodel Order { }\nmodel U { b: Order on Stage.Open; c: Order on Stage.Open | Stage.Closed; d: list<Order on Stage.Open | Stage.Closed>; e: Order on Nope.Open; f: nullable<Order on Stage.Open | Stage.Closed>; g: Nope on Stage.Open; }\nmodel D extends U {\n  override b: Order on Stage.Open;\n  override c: Order on Stage.Closed | Stage.Open;\n  override d: list<Order on Stage.Closed | Stage.Open>;\n  override e: Order on Nope.Open;\n  override f: nullable<Order on Stage.Closed | Stage.Open>;\n  override g: Nope on Stage.Open;\n}\n")],
                    &[],
                );
                let found: Vec<(&str, i64)> = got
                    .iter()
                    .filter(|d| d.code == SHAPE)
                    .map(|d| (d.code.as_str(), d.range.as_ref().expect("a range").start.line))
                    .collect();
                assert_eq!(found, [(SHAPE, 5), (SHAPE, 6), (SHAPE, 7), (SHAPE, 9)]);
            },
        );
    t.case(
            "語彙のファイルの model も、見る。診断の並びは、TYPE_REQ14 の診断の後ろで、ファイルの順と、宣言の順。一つの model の中は、書いた順",
            || {
                let got = parse_with(
                    &[(PATH, "model U { a: string; b: string; }\nmodel D extends U {\n  override b;\n  override a;\n}\nmodel E extends U { override a: int; }\n")],
                    &[(HTTP, "namespace http { model V { v: string; } model X extends V { override v; } }\n")],
                );
                let found: Vec<(&str, Option<&str>, i64)> = got
                    .iter()
                    .map(|d| (d.code.as_str(), d.file.as_deref(), d.range.as_ref().expect("a range").start.line))
                    .collect();
                assert_eq!(
                    found,
                    [
                        (CHANGE, Some(PATH), 6),
                        (SHAPE, Some(PATH), 3),
                        (SHAPE, Some(PATH), 4),
                        (SHAPE, Some(HTTP), 1),
                    ]
                );
            },
        );
    t.case(
        "診断は、重さが error で、メッセージを持つ",
        || {
            let got = parse_with(
                &[(
                    PATH,
                    "model U { a: string; }\nmodel D extends U { override a; }\n",
                )],
                &[],
            );
            assert_eq!(got.len(), 1, "{got:?}");
            assert_eq!(got[0].severity, Severity::Error);
            assert_eq!(got[0].code, SHAPE);
            assert!(!got[0].message.is_empty());
        },
    );
}
