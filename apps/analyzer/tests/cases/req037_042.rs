//! `Requirement.ANALYZER_REQ37` から `Requirement.ANALYZER_REQ42` までのケース。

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

pub(super) fn analyzer_req39(t: &mut Suite) {
    t.case(
            "作れない model の循環: 位置は、循環の宣言のうち、先頭に来るものの名前。循環ごとに、一つ（回り道が、いくつあっても）。循環の宣言を持つだけの宣言は、診断にしない。別の循環の宣言を持つ循環も、診断にする",
            || {
                assert_diagnostics(
                    "model A { a: A; }\nmodel B { c: C; n: int; }\nmodel C { b: B; }\nmodel D { a: A; label: string; }\nmodel E { next: E; prev: E?; all: E[]; }\nclassify Kind of G { Odd; Even; }\nmodel F { g: G on Kind.Odd; }\nmodel G { f: single<F>; }\nmodel H { d: D; }\nmodel I { i: I; a: A; }\nmodel J { k: K; l: L; }\nmodel K { j: J; }\nmodel L { j: J; }\n",
                    &[
                        spans(FINITE, 1, 7, 1),
                        spans(FINITE, 2, 7, 1),
                        spans(FINITE, 5, 7, 1),
                        spans(FINITE, 7, 7, 1),
                        spans(NARROWED_CYCLE, 7, 7, 1),
                        spans(FINITE, 10, 7, 1),
                        spans(FINITE, 11, 7, 1),
                    ],
                );
            },
        );
    t.case(
            "union は、どのアームも作れなければ、作れない。その場で書いた model も、辿る",
            || {
                assert_diagnostics(
                    "union Loop {\n  One: Loop;\n  Two: { again: Loop; };\n}\nmodel Pair { either: Either; }\nunion Either {\n  Left: Pair;\n  Right: { pair: Pair; note: string?; };\n}\nunion First { Only: Second; }\nmodel Second { first: First; }\n",
                    &[
                        spans(FINITE, 1, 7, 4),
                        spans(FINITE, 5, 7, 4),
                        spans(FINITE, 10, 7, 5),
                    ],
                );
            },
        );
    t.case(
            "作れる宣言: 省略できる型、並びの型、インデックスの model、フィールドのない model、作れるアームのある union、切れている循環、循環のない入れ子、`of` が作れる `CaseType`",
            || {
                assert_diagnostics(
                    "model Comment { body: string; replyTo: Comment?; }\nmodel Category { name: string; children: Category[]; }\nmodel Folder { name: string; entries: Entries; }\nmodel Entries { [name: string]: Folder; }\nunion Tree {\n  Leaf: {};\n  Fork: { left: Tree; right: Tree; };\n}\nmodel Forest { root: Tree; }\nmodel Parent { child: Child; }\nmodel Child { parent: Parent?; }\nmodel Outer { inner: Inner; }\nmodel Inner { leaf: Leaf; }\nmodel Leaf { n: int; }\nunion Lit { A: \"a\"; B: Lit; }\nmodel Self2 { me: nullable<Self2>; all: list<Self2>; }\nclassify Stage of Outer? { Early; Late; }\nmodel Step { before: Outer? on Stage.Early; }\n",
                    &[],
                );
            },
        );
    t.case(
        "作れる union は、循環に入らない: 作れない宣言を指すアームがあっても、辿らない",
        || {
            assert_diagnostics(
                "union U {\n  A: M;\n  B: int;\n}\nmodel M { u: U; m: M2; }\nmodel M2 { m: M; }\n",
                &[spans(FINITE, 5, 7, 1)],
            );
        },
    );
    t.case(
            "model の `fields` は、受け継いだフィールドを含む。なくしたフィールドと、`override` で替える前の型は、辿らない",
            || {
                let got = parse_with(
                    &[(PATH, "model Base { next: Kept; }\nmodel Kept extends Base { }\nmodel Cut extends Base { override next: never; }\nmodel Opt extends Base { override next: Opts; }\nunion Opts { A: Kept; B: int; }\n")],
                    &[],
                );
                let found: Vec<(&str, i64)> = got
                    .iter()
                    .map(|d| (d.code.as_str(), d.range.as_ref().expect("a range").start.line))
                    .collect();
                assert_eq!(found, [(FINITE, 2)]);
            },
        );
    t.case(
            "scalar を指す型と、代わりは、作れる。同じ名前の宣言は、先頭でないものを、見ない",
            || {
                let got = parse_with(
                    &[(PATH, "scalar S extends string;\nmodel M { s: S; gone: Nope; }\nmodel X { }\nmodel X { x: X; }\nscalar Y extends string;\nmodel Y { y: Y; }\nmodel Z { z: Z; }\nmodel Z { }\n")],
                    &[],
                );
                let found: Vec<(&str, i64)> = got
                    .iter()
                    .filter(|d| d.code == FINITE)
                    .map(|d| (d.code.as_str(), d.range.as_ref().expect("a range").start.line))
                    .collect();
                assert_eq!(found, [(FINITE, 7)]);
            },
        );
    t.case(
            "その場で書いた model を指すのは、それを書いたアームだけ: IR の名前が同じ宣言があっても、取り違えない。名前だけのメンバーは、作れるアームに数えない",
            || {
                let got = parse_with(
                    &[(PATH, "union Loop {\n  One: Loop;\n  Two: { again: Loop; };\n}\nunion Fine {\n  One: int;\n  Two: { n: int; };\n}\nnamespace Loop { scalar Two extends string; }\nnamespace Fine { model Two { me: Fine.Two; } }\nexception Bad;\nunion Mixed {\n  Again: Mixed;\n  Bad;\n}\n")],
                    &[],
                );
                let found: Vec<(&str, i64)> = got
                    .iter()
                    .filter(|d| d.code == FINITE)
                    .map(|d| (d.code.as_str(), d.range.as_ref().expect("a range").start.line))
                    .collect();
                assert_eq!(found, [(FINITE, 1), (FINITE, 12), (FINITE, 10)]);
            },
        );
    t.case(
            "名前空間を、またぐ循環も、見る。語彙のファイルの宣言も、見る。診断の並びは、`override` の診断の後ろで、循環の先頭の宣言の順: ファイルの直下の宣言が、名前空間の中の宣言より、先",
            || {
                let got = parse_with(
                    &[(PATH, "namespace a {\n  model X { y: b.Y; }\n}\nnamespace b {\n  model Y { x: a.X; }\n  model Z { top: Top; }\n}\nmodel Late { late: Late; }\nmodel Top { z: b.Z; }\nmodel U { a: string; }\nmodel D extends U { override a; }\n")],
                    &[(HTTP, "namespace http { model V { v: V; } }\n")],
                );
                let found: Vec<(&str, Option<&str>, i64)> = got
                    .iter()
                    .map(|d| (d.code.as_str(), d.file.as_deref(), d.range.as_ref().expect("a range").start.line))
                    .collect();
                assert_eq!(
                    found,
                    [
                        (SHAPE, Some(PATH), 11),
                        (FINITE, Some(PATH), 8),
                        (FINITE, Some(PATH), 9),
                        (FINITE, Some(PATH), 2),
                        (FINITE, Some(HTTP), 1),
                    ]
                );
            },
        );
    t.case(
        "診断は、重さが error で、メッセージを持つ",
        || {
            let got = parse_with(&[(PATH, "model A { a: A; }\n")], &[]);
            assert_eq!(got.len(), 1, "{got:?}");
            assert_eq!(got[0].severity, Severity::Error);
            assert_eq!(got[0].code, FINITE);
            assert!(!got[0].message.is_empty());
        },
    );
}

pub(super) fn analyzer_req40(t: &mut Suite) {
    t.case(
            "state: `name`、`span`、`type`、`shape`、`element`。`project` は、持たない",
            || {
                let state = "@tag()\n  state orders: M[];";
                let content = format!("decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\nnamespace a {{\n  model M {{ id: string; }}\n  /** 説明 */\n  {state}\n}}\n");
                let got = ir(&content);
                assert_eq!(
                    states(&got, "a"),
                    [&State { uses: Vec::new(),
                        name: "a.orders".to_string(),
                        description: Some(prose("説明", "説明")),
                        decorators: vec![tagged("tag", &content, state)],
                        span: span_of(PATH, &content, state),
                        project: None,
                        type_: array_type(ref_type("a.M")),
                        shape: StateShape::List,
                        element: ref_type("a.M"),
                    }]
                );
            },
        );
    t.case(
        "デコレータのない state の `span` は、`state` から、終わりの `;` まで",
        || {
            let content = "model M { }\n/** 説明 */\nstate one: M;\n";
            let got = ir(content);
            assert_eq!(
                states(&got, "")[0].span,
                span_of(PATH, content, "state one: M;")
            );
        },
    );
    let m = || ref_type("M");
    let missing = || ref_type(MISSING_TYPE);
    let shapes: [(&str, Type, StateShape, Type); 19] = [
        ("single<M[]>", array_type(m()), StateShape::List, m()),
        ("single<M?>", optional_type(m()), StateShape::Nullable, m()),
        (
            "nullable<M?>",
            optional_type(m()),
            StateShape::Nullable,
            m(),
        ),
        (
            "M[] on K.A",
            case_type("K", &["A"], array_type(m())),
            StateShape::Single,
            case_type("K", &["A"], array_type(m())),
        ),
        ("E[]", array_type(missing()), StateShape::List, missing()),
        ("M[]", array_type(m()), StateShape::List, m()),
        ("list<M>", array_type(m()), StateShape::List, m()),
        (
            "M?[]",
            array_type(optional_type(m())),
            StateShape::List,
            m(),
        ),
        (
            "list<M?>",
            array_type(optional_type(m())),
            StateShape::List,
            m(),
        ),
        (
            "M[][]",
            array_type(array_type(m())),
            StateShape::List,
            array_type(m()),
        ),
        ("M?", optional_type(m()), StateShape::Nullable, m()),
        ("nullable<M>", optional_type(m()), StateShape::Nullable, m()),
        (
            "M[]?",
            optional_type(array_type(m())),
            StateShape::Nullable,
            array_type(m()),
        ),
        ("M", m(), StateShape::Single, m()),
        ("single<M>", m(), StateShape::Single, m()),
        (
            "string",
            core_type(CoreName::String),
            StateShape::Single,
            core_type(CoreName::String),
        ),
        ("Nope", missing(), StateShape::Single, missing()),
        ("Nope[]", array_type(missing()), StateShape::List, missing()),
        (
            "Nope?",
            optional_type(missing()),
            StateShape::Nullable,
            missing(),
        ),
    ];
    for (written, type_, shape, element) in shapes {
        t.case(&format!("形の表: state s: {written};"), || {
            let got = ir(&format!(
                "model M {{ }}\nexception E;\nclassify K of M {{ A; B; }}\nstate s: {written};\n"
            ));
            let found = states(&got, "");
            assert_eq!(found.len(), 1, "{found:?}");
            assert_eq!(
                (&found[0].type_, &found[0].shape, &found[0].element),
                (&type_, &shape, &element)
            );
        });
    }
    t.case("語彙のファイルの state も、IR に入る", || {
        let got = analyzed(
            &[(PATH, "model M { }\nstate own: M;\n")],
            &[(HTTP, "namespace http { state hits: string[]; }\n")],
        );
        assert_eq!(got.diagnostics, []);
        assert_eq!(decl_names(&got.program, ""), ["M", "own"]);
        assert_eq!(decl_names(&got.program, "http"), ["http.hits"]);
        assert_eq!(states(&got.program, "http")[0].span.file, HTTP);
    });
}

pub(super) fn analyzer_req41(t: &mut Suite) {
    t.case(
            "exception: `name`、`span`、`exported`、`params`、`shape`。`project` は、持たない",
            || {
                let exception = "@tag()\n  export exception Gone(@tag() id: string, rest: Nope[]): M { return { id: id }; }";
                let content = format!("decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\nnamespace a {{\n  model M {{ id: string; }}\n  /** 説明 */\n  {exception}\n}}\n");
                let got = ir(&content);
                assert_eq!(
                    exceptions(&got, "a"),
                    [&Exception { uses: Vec::new(),
                        name: "a.Gone".to_string(),
                        description: Some(prose("説明", "説明")),
                        decorators: vec![tagged("tag", &content, exception)],
                        span: span_of(PATH, &content, exception),
                        project: None,
                        exported: true,
                        params: vec![
                            OpParam {
                                name: "id".to_string(),
                                type_: core_type(CoreName::String),
                                decorators: vec![tagged("tag", &content, "@tag() id: string")],
                                span: span_of(PATH, &content, "@tag() id: string"),
                            },
                            OpParam {
                                name: "rest".to_string(),
                                type_: array_type(ref_type(MISSING_TYPE)),
                                decorators: vec![],
                                span: span_of(PATH, &content, "rest: Nope[]"),
                            },
                        ],
                        shape: Some("a.M".to_string()),
                        body: exceptions(&got, "a")[0].body.clone(),
                    }]
                );
            },
        );
    t.case(
            "引数も形もない exception: `span` は、`exception` から `;` まで。`params` は、空で、`shape` は、持たない。`exported` は、偽",
            || {
                let content = "/** 説明 */\nexception Plain;\n";
                let got = ir(content);
                let found = exceptions(&got, "");
                assert_eq!(found.len(), 1, "{found:?}");
                assert_eq!(found[0].span, span_of(PATH, content, "exception Plain;"));
                assert!(found[0].params.is_empty());
                assert_eq!(found[0].shape, None);
                assert!(!found[0].exported);
            },
        );
    let shapes: [(&str, &str); 11] = [
        ("M", "M"),
        ("n.M", "n.M"),
        ("S", MISSING_MODEL),
        ("U", MISSING_MODEL),
        ("string", MISSING_MODEL),
        ("Nope", MISSING_MODEL),
        ("M?", MISSING_MODEL),
        ("single<M>", MISSING_MODEL),
        ("M[]", MISSING_MODEL),
        ("\"x\"", MISSING_MODEL),
        ("M on K.A", MISSING_MODEL),
    ];
    for (written, shape) in shapes {
        t.case(&format!("`shape`: exception X: {written}"), || {
                let got = ir(&format!("model M {{ }}\nclassify K of M {{ A; B; }}\nscalar S extends string;\nunion U {{ A: M; }}\nnamespace n {{ model M {{ }} }}\nexception X: {written} {{ return {{ }}; }}\n"));
                let found = exceptions(&got, "");
                assert_eq!(found.len(), 1, "{found:?}");
                assert_eq!(found[0].shape.as_deref(), Some(shape));
            });
    }
    t.case(
            "同じ名前の宣言が、いくつもあれば、形の名前の指す宣言は、先頭に書いたもの",
            || {
                let got = ir("union M { A: int; }\nmodel M { }\nexception X: M { return { }; }\nmodel N { }\nunion N { A: int; }\nexception Y: N { return { }; }\n");
                let found = exceptions(&got, "");
                assert_eq!(found[0].shape.as_deref(), Some(MISSING_MODEL));
                assert_eq!(found[1].shape.as_deref(), Some("N"));
            },
        );
    t.case(
        "語彙のファイルの exception も、IR に入る",
        || {
            let got = analyzed(
                &[(PATH, "exception Own;\n")],
                &[(HTTP, "namespace http { exception Refused(code: int); }\n")],
            );
            assert_eq!(got.diagnostics, []);
            assert_eq!(decl_names(&got.program, ""), ["Own"]);
            assert_eq!(decl_names(&got.program, "http"), ["http.Refused"]);
            assert_eq!(exceptions(&got.program, "http")[0].span.file, HTTP);
        },
    );
}

pub(super) fn analyzer_req42(t: &mut Suite) {
    t.case(
            "model への参照でない形: 位置は、形の型の式の、最初の字句",
            || {
                assert_diagnostics(
                    "model M { id: string; }\nscalar S extends string;\nunion U { A: M; }\nexception A(id: string): M { return { id: id }; }\nexception B(id: string): S { return id; }\nexception C(id: string): M? { return none; }\nexception D(id: string): M[] { return []; }\nexception E: string { return \"x\"; }\nexception F: single<M> { return { id: \"x\" }; }\nexception G: U { return { id: \"x\" }; }\nexception H;\nexception I(id: string);\n",
                    &[
                        spans(SHAPED, 5, 26, 1),
                        spans(SHAPED, 6, 26, 1),
                        spans(SHAPED, 7, 26, 1),
                        spans(SHAPED, 8, 14, 6),
                        spans(SHAPED, 9, 14, 6),
                        spans(SHAPED, 10, 14, 1),
                    ],
                );
            },
        );
    t.case(
            "名前だけの型の式が、代わりに写るなら、診断にしない。名前だけでない型の式は、中の名前が見つからなくても、診断にする",
            || {
                let got = parse_with(
                    &[(PATH, "exception Other;\nexception X: Nope { return { }; }\nexception Y: Other { return { }; }\nexception Z: Nope2[] { return []; }\nexception W: single<Nope3> { return { }; }\n")],
                    &[],
                );
                let found: Vec<(&str, i64)> = got
                    .iter()
                    .map(|d| (d.code.as_str(), d.range.as_ref().expect("a range").start.line))
                    .collect();
                assert_eq!(
                    found,
                    [
                        (MISSING, 2),
                        (MISSING, 4),
                        (MISSING, 5),
                        (REJECTED, 3),
                        (SHAPED, 4),
                        (SHAPED, 5),
                    ]
                );
            },
        );
    t.case(
            "`on` の付いた形は、名前だけでない。修飾した名前の形は、位置が、修飾した名前の全体",
            || {
                let got = parse_with(
                    &[(PATH, "model M { }\nclassify K of M { A; B; }\nnamespace n { scalar S extends string; }\nexception X: M on K.A { return { }; }\nexception Y: n.S { return \"x\"; }\n")],
                    &[],
                );
                let found: Vec<(i64, i64, i64)> = got
                    .iter()
                    .filter(|d| d.code == SHAPED)
                    .map(|d| {
                        let range = d.range.as_ref().expect("a range");
                        (range.start.line, range.start.col, range.end.col)
                    })
                    .collect();
                assert_eq!(found, [(4, 14, 15), (5, 14, 17)]);
            },
        );
    t.case(
            "一つのファイルの中の、診断の並びは、ファイルの直下の宣言、名前空間の中の宣言の順",
            || {
                let got = parse_with(
                    &[(PATH, "namespace a { exception P: string { return \"x\"; } }\nexception Q: int { return 1; }\n")],
                    &[],
                );
                let found: Vec<i64> = got
                    .iter()
                    .map(|d| d.range.as_ref().expect("a range").start.line)
                    .collect();
                assert_eq!(found, [2, 1]);
            },
        );
    t.case("同じ名前の宣言が、いくつもあれば、形の名前の指す宣言は、先頭に書いたもの", || {
            let got = parse_with(
                &[(PATH, "union M { A: int; }\nmodel M { }\nexception X: M { return { }; }\nmodel N { }\nunion N { A: int; }\nexception Y: N { return { }; }\n")],
                &[],
            );
            let found: Vec<(&str, i64)> = got
                .iter()
                .filter(|d| d.code == SHAPED)
                .map(|d| (d.code.as_str(), d.range.as_ref().expect("a range").start.line))
                .collect();
            assert_eq!(found, [(SHAPED, 3)]);
        });
    t.case(
            "語彙のファイルの exception も、見る。診断の並びは、値を作れない宣言の診断の後ろで、ファイルの順と、宣言の順",
            || {
                let got = parse_with(
                    &[(PATH, "exception A: string { return \"x\"; }\nmodel Loop { me: Loop; }\nexception B: int { return 1; }\n")],
                    &[(HTTP, "namespace http { exception V: string { return \"x\"; } }\n")],
                );
                let found: Vec<(&str, Option<&str>, i64)> = got
                    .iter()
                    .map(|d| (d.code.as_str(), d.file.as_deref(), d.range.as_ref().expect("a range").start.line))
                    .collect();
                assert_eq!(
                    found,
                    [
                        (FINITE, Some(PATH), 2),
                        (SHAPED, Some(PATH), 1),
                        (SHAPED, Some(PATH), 3),
                        (SHAPED, Some(HTTP), 1),
                    ]
                );
            },
        );
    t.case(
        "仕様のファイルが、いくつもあれば、診断の並びは、渡した順",
        || {
            let got = parse_with(
                &[
                    (
                        PATH,
                        "namespace a { exception P: string { return \"x\"; } }\n",
                    ),
                    ("spec/b.hozo", "exception Q: int { return 1; }\n"),
                ],
                &[],
            );
            let found: Vec<Option<&str>> = got.iter().map(|d| d.file.as_deref()).collect();
            assert_eq!(found, [Some(PATH), Some("spec/b.hozo")]);
        },
    );
    t.case(
        "診断は、重さが error で、メッセージを持つ",
        || {
            let got = parse_with(&[(PATH, "exception A: string { return \"x\"; }\n")], &[]);
            assert_eq!(got.len(), 1, "{got:?}");
            assert_eq!(got[0].severity, Severity::Error);
            assert_eq!(got[0].code, SHAPED);
            assert!(!got[0].message.is_empty());
        },
    );
}
