//! `Requirement.ANALYZER_REQ39` のケース。

use super::*;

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
