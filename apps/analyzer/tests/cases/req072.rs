//! `Requirement.ANALYZER_REQ72` のケース。

use super::*;

pub(super) fn analyzer_req72(t: &mut Suite) {
    const A: &str = "  model M { id: string; }\n  state s1: list<M>;\n  exception X1;\n  decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\n  effect fn add(m: M): effects s1.post;\n  read fn first(): M? reads s1;\n  fn leaf(m: M): M throws X1;\n  @tag fn tagged(): void;\n  fn reading(): void reads s1;\n  fn writing(): void effects add;";
    let pure = |decls: &str, name: &str| {
        let content = format!("namespace a {{\n{A}\n{decls}\n}}\n");
        let found = signed_of(&ir(&content), "a", name);
        found
            .into_iter()
            .map(|(_, _, pure)| pure)
            .collect::<Vec<bool>>()
    };
    let own_pure = |decls: &str, name: &str| {
        let content = format!("namespace a {{\n{A}\n{decls}\n}}\n");
        let found = signed_of(&at_own(&ir(&content)), "a", name);
        found
            .into_iter()
            .map(|(_, _, pure)| pure)
            .collect::<Vec<bool>>()
    };
    t.case(
            "`own.pure` は、デコレータと、運ばれたものを、見ない: `own` の読む state と効果がなく、呼ぶ op が、どれも純粋なら、真",
            || {
                let decls = "  decorator fn rd(): reads s1;\n  @rd fn carried(): void;\n  fn viaTagged(): void { tagged(); }\n  fn viaLeaf(m: M): void { val x = leaf(m); }";
                assert_eq!((pure(decls, "a.tagged"), own_pure(decls, "a.tagged")), (vec![false], vec![true]));
                assert_eq!((pure(decls, "a.carried"), own_pure(decls, "a.carried")), (vec![false], vec![true]));
                assert_eq!(own_pure(decls, "a.reading"), [false]);
                assert_eq!(own_pure(decls, "a.writing"), [false]);
                assert_eq!(own_pure(decls, "a.viaTagged"), [false]);
                assert_eq!(own_pure(decls, "a.viaLeaf"), [true]);
            },
        );
    t.case(
            "本体の中の呼び出しに、層があれば、`pure` も `own.pure` も、偽。層でない適用は、問わない",
            || {
                let decls = "  decorator fn plain();\n  decorator traced for call;\n  fn layered(m: M): void { @plain leaf(m); }\n  fn traced(m: M): void { @traced leaf(m); }";
                assert_eq!((pure(decls, "a.layered"), own_pure(decls, "a.layered")), (vec![false], vec![false]));
                assert_eq!((pure(decls, "a.traced"), own_pure(decls, "a.traced")), (vec![true], vec![true]));
            },
        );
    t.case(
        "デコレータを持たず、読む state も、効果もない op は、純粋。例外は、問わない",
        || {
            assert_eq!(pure("", "a.leaf"), [true]);
            assert_eq!(pure("", "a.tagged"), [false]);
            assert_eq!(pure("", "a.reading"), [false]);
            assert_eq!(pure("", "a.writing"), [false]);
        },
    );
    t.case(
            "本体の中の呼び出し（中のブロックも）と、`calls` の op が、どれも純粋なら、純粋。指す先のない相手は、問わない",
            || {
                let decls = "  fn clean(m: M): M { nope(); return leaf(m); }\n  fn deep(m: M): void { for (val each of [m]) { clean(each); } }\n  fn dirty(m: M): void { for (val each of [m]) { tagged(); } }\n  fn listed(): void calls leaf, nope;\n  fn stained(): void calls leaf, tagged;\n  fn far(m: M): void { deep(m); }\n  fn farDirty(m: M): void { dirty(m); }";
                assert_eq!(pure(decls, "a.clean"), [true]);
                assert_eq!(pure(decls, "a.deep"), [true]);
                assert_eq!(pure(decls, "a.dirty"), [false]);
                assert_eq!(pure(decls, "a.listed"), [true]);
                assert_eq!(pure(decls, "a.stained"), [false]);
                assert_eq!(pure(decls, "a.far"), [true]);
                assert_eq!(pure(decls, "a.farDirty"), [false]);
            },
        );
    t.case(
            "循環の op は、呼ぶ op を、問わない（デコレータ、読む state、効果は、問う）。同じ名前の、後ろの宣言は、循環の op でない",
            || {
                let decls = "  fn p1(): void { p2(); tagged(); }\n  fn p2(): void { p1(); }\n  fn twin(): void { twin(); tagged(); }\n  fn twin(): void { twin(); tagged(); }\n  fn q(): void reads s1 { q(); }";
                assert_eq!(pure(decls, "a.p1"), [true]);
                assert_eq!(pure(decls, "a.p2"), [true]);
                assert_eq!(pure(decls, "a.twin"), [true, false]);
                assert_eq!(pure(decls, "a.q"), [false]);
            },
        );
}
