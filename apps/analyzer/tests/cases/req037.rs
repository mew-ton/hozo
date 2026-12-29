//! `Requirement.ANALYZER_REQ37` のケース。

use super::*;

pub(super) fn analyzer_req37(t: &mut Suite) {
    t.case(
            "元の型から変えられない型: 位置は、型の式の、最初の字句",
            || {
                assert_diagnostics(
                    "scalar Email extends string;\nscalar Token extends string;\nmodel Other { name: string; }\nmodel Profile { nick: string; }\nmodel Wide extends Profile { }\nunion Status { Active: Profile; Pending: Other; }\nmodel User {\n  id: string;\n  email: Email;\n  profile: Profile;\n  nick: string?;\n  tags: string[];\n  status: Status;\n  wide: Wide;\n}\nmodel D extends User {\n  override id: int;\n  override email: Token;\n  override profile: Profile?;\n  override nick: string;\n  override tags: string;\n  override status: Profile;\n  override wide: Profile;\n}\nmodel D2 extends User {\n  override id: Status;\n  override email: string;\n  override profile: Other;\n  override tags: int[];\n  override nick: Email;\n}\n",
                    &[
                        spans(CHANGE, 17, 16, 3),
                        spans(CHANGE, 18, 19, 5),
                        spans(CHANGE, 19, 21, 7),
                        spans(CHANGE, 20, 18, 6),
                        spans(CHANGE, 21, 18, 6),
                        spans(CHANGE, 22, 20, 7),
                        spans(CHANGE, 23, 18, 7),
                        spans(CHANGE, 26, 16, 6),
                        spans(CHANGE, 27, 19, 6),
                        spans(CHANGE, 28, 21, 5),
                        spans(CHANGE, 29, 18, 3),
                        spans(CHANGE, 30, 18, 5),
                    ],
                );
            },
        );
    t.case(
            "`CaseType` は、`on` の有無か、ケースの集まりが違えば、等しくない。ケースの順だけが違えば、等しい（union のアームの型とも）。代わりの `classify` を持つ型は、診断にしない",
            || {
                assert_diagnostics(
                    "decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\nclassify Stage of Order { Open; Closed; }\nmodel Order { }\nunion Wide { Opened: Order on Stage.Closed | Stage.Open; Other: string; }\nmodel U { a: Order; b: Order on Stage.Open; c: Order on Stage.Open | Stage.Closed; }\nmodel D extends U {\n  override a: Order on Stage.Open;\n  override b: Order;\n  override c: Order on Stage.Open;\n}\nmodel E extends U {\n  override a: Order on Nope.Open;\n  override b: Order on Stage.Closed;\n  override c: Wide;\n}\nmodel F extends U {\n  @tag() override c: Order on Stage.Closed | Stage.Open;\n}\n",
                    &[
                        spans(CHANGE, 7, 15, 5),
                        spans(CHANGE, 8, 15, 5),
                        spans(CHANGE, 9, 15, 5),
                        spans(MISSING, 12, 24, 9),
                        spans(CHANGE, 13, 15, 5),
                    ],
                );
            },
        );
    t.case(
            "変えられる型: 変えない、広げる、差し替える（model と scalar。一つ以上辿る）、中を変える",
            || {
                assert_diagnostics(
                    "decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\nscalar Email extends string;\nscalar WorkEmail extends Email;\nmodel Other { name: string; }\nmodel Profile { nick: string; }\nmodel Wide extends Profile { extra: string; }\nmodel Wider extends Wide { }\nunion Status { Active: Profile; Pending: Other; }\nunion IdOrEmail { Id: string; Mail: Email; }\nunion Maybe { Some: Profile?; None: Other; }\nmodel User { id: string; email: Email; profile: Profile; maybe: Profile?; list1: Profile[]; name: string; nested: Profile[]?; }\nmodel D extends User {\n  override id: IdOrEmail;\n  override profile: Status;\n  override email: WorkEmail;\n  override maybe: Wide?;\n  override list1: Wider[];\n  override name: WorkEmail;\n  override nested: Status[]?;\n}\nmodel E extends User {\n  override maybe: Maybe;\n  override list1: Status[];\n  @tag() override id: string;\n  override profile: Wide;\n}\n",
                    &[],
                );
            },
        );
    t.case(
            "フィールドを受け継がない model（インデックスの model が元、継承が循環）は、差し替えにならない",
            || {
                let got = parse_with(
                    &[(PATH, "model Attrs { [k: string]: int; }\nmodel More extends Attrs { }\nmodel S extends T { }\nmodel T extends S { }\nmodel U { a: Attrs; t: T; }\nmodel D extends U {\n  override a: More;\n  override t: S;\n}\n")],
                    &[],
                );
                assert_eq!(codes(&got), [INHERIT, INHERIT, INHERIT, CHANGE, CHANGE]);
            },
        );
    t.case(
            "見るのは、当てた `override` だけ: 元にない名前、二度目からの `override`、受け継がない model の `override` は、見ない",
            || {
                let got = parse_with(
                    &[(PATH, "decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\nmodel U { a: string; }\nmodel D extends U { override nope: int; @tag() override a; override a: int; }\nmodel P { override a: int; }\nmodel S extends T { s: string; override t: int; }\nmodel T extends S { t: string; override s: int; }\n")],
                    &[],
                );
                assert_eq!(codes(&got), [INHERIT, INHERIT, INHERIT, INHERIT, SHAPE]);
            },
        );
    t.case(
            "元の型か、書いた型か、見たアームの型か、辿った scalar の元が、代わりを含めば、診断にしない",
            || {
                let got = parse_with(
                    &[(PATH, "model U { a: string; b: Nope; c: string; d: string; e: string; }\nscalar Z extends Gone;\nunion W { X: Nope2; Y: int; }\nmodel D extends U {\n  override a: Missing1[];\n  override b: int;\n  override c: Z;\n  override d: W;\n  override e: Missing2?;\n}\n")],
                    &[],
                );
                assert_eq!(codes(&got), [MISSING, MISSING, MISSING, MISSING, MISSING]);
            },
        );
    t.case(
            "同じ名前の宣言が、いくつもあれば、名前の指す宣言は、種類を問わず、先頭に書いたもの",
            || {
                let got = parse_with(
                    &[(PATH, "model X { }\nunion X { A: string; }\nunion Y { A: int; }\nmodel Y extends P { }\nmodel Z { }\nscalar Z extends string;\nmodel P { }\nmodel U { id: string; p: P; n: int; }\nmodel D extends U {\n  override id: X;\n  override p: Y;\n  override n: Y;\n}\nmodel E extends U { override id: Z; }\n")],
                    &[],
                );
                let found: Vec<(&str, i64)> = got
                    .iter()
                    .filter(|d| d.code == CHANGE)
                    .map(|d| (d.code.as_str(), d.range.as_ref().expect("a range").start.line))
                    .collect();
                assert_eq!(found, [(CHANGE, 10), (CHANGE, 11), (CHANGE, 14)]);
            },
        );
    t.case(
            "辿った model の `extends` の先が、代わりに写れば、診断にしない",
            || {
                let got = parse_with(
                    &[(PATH, "model Profile { }\nmodel Mid extends Gone { }\nmodel Wide extends Mid { }\nmodel U { profile: Profile; other: Profile; }\nmodel D extends U {\n  override profile: Wide;\n  override other: Mid;\n}\n")],
                    &[],
                );
                assert_eq!(codes(&got), [MISSING]);
            },
        );
    t.case(
            "広げる: union をアームに持つ union、リテラルをアームに持つ union、名前だけのメンバーの混ざった union のアーム",
            || {
                let got = parse_with(
                    &[(PATH, "exception Bad;\nunion Inner { A: string; B: int; }\nunion Outer { I: Inner; O: boolean; }\nunion Lit { A: \"a\"; B: \"b\"; }\nunion Mixed { A: string; Bad; }\nmodel U { inner: Inner; lit: \"a\"; text: string; }\nmodel D extends U {\n  override inner: Outer;\n  override lit: Lit;\n  override text: Mixed;\n}\n")],
                    &[],
                );
                assert_eq!(codes(&got), [MEMBER]);
            },
        );
    t.case(
            "差し替える（scalar）: `base` が、名前でない型でも、元の型と等しければ、着く。循環する scalar は、着かない",
            || {
                let got = parse_with(
                    &[(PATH, "scalar Tags extends string[];\nscalar Deep extends Tags;\nscalar A extends B;\nscalar B extends A;\nmodel U { tags: string[]; deep: string[]; text: string; other: string; }\nmodel D extends U {\n  override tags: Tags;\n  override deep: Deep;\n  override text: A;\n  override other: Deep;\n}\n")],
                    &[],
                );
                let found: Vec<(&str, i64)> = got
                    .iter()
                    .filter(|d| d.code == CHANGE)
                    .map(|d| (d.code.as_str(), d.range.as_ref().expect("a range").start.line))
                    .collect();
                assert_eq!(found, [(CHANGE, 9), (CHANGE, 10)]);
            },
        );
    t.case(
            "どの変え方にも当たらない型: 元の型のリテラル、形の違う型。位置は、`list` や、リテラルの字句",
            || {
                assert_diagnostics(
                    "model U { text: string; n: int; maybe: string??; items: list<string>; }\nmodel D extends U {\n  override text: \"a\";\n  override n: list<int>;\n  override maybe: nullable<string>;\n  override items: string[];\n}\n",
                    &[
                        spans(CHANGE, 3, 18, 3),
                        spans(CHANGE, 4, 15, 4),
                        spans(SHAPE, 5, 12, 5),
                        spans(SHAPE, 6, 12, 5),
                    ],
                );
            },
        );
    t.case(
            "語彙のファイルの model も、見る。診断の並びは、union の診断の後ろで、ファイルの順と、宣言の順。一つの model の中は、書いた順",
            || {
                let got = parse_with(
                    &[(PATH, "model U { a: string; b: string; }\nunion L { X: 1; Y: 1; }\nmodel D extends U {\n  override a: int;\n  override b: int;\n}\nmodel E extends U { override a; }\n")],
                    &[(HTTP, "namespace http { model V { v: string; } model W extends V { override v: int; } model X extends V { override v; } }\n")],
                );
                let found: Vec<(&str, Option<&str>, i64)> = got
                    .iter()
                    .map(|d| (d.code.as_str(), d.file.as_deref(), d.range.as_ref().expect("a range").start.line))
                    .collect();
                assert_eq!(
                    found,
                    [
                        (LITERAL, Some(PATH), 2),
                        (CHANGE, Some(PATH), 4),
                        (CHANGE, Some(PATH), 5),
                        (CHANGE, Some(HTTP), 1),
                        (SHAPE, Some(PATH), 7),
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
                    "model U { a: string; }\nmodel D extends U { override a: int; }\n",
                )],
                &[],
            );
            assert_eq!(got.len(), 1, "{got:?}");
            assert_eq!(got[0].severity, Severity::Error);
            assert_eq!(got[0].code, CHANGE);
            assert!(!got[0].message.is_empty());
        },
    );
}
