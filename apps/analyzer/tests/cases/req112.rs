//! `Requirement.ANALYZER_REQ112` のケース。

use super::*;

pub(super) fn analyzer_req112(t: &mut Suite) {
    const A: &str = "  model M { id: string; }\n  state s1: list<M>;\n  state s2: list<M>;\n  exception X1;\n  exception X2;\n  exception X3;\n  exception X5;\n  effect fn add(m: M): effects s1.post;\n  effect fn mark(): effects s2.post;\n  effect fn note(): throws X3 effects s2.post;\n  read fn first(): M? reads s1;\n  fn leafA(): void throws X1, X2;\n  fn leafB(): void throws X2;\n  fn adding(m: M): void { add(m); }";
    let program = |decls: &str| ir(&format!("namespace a {{\n{A}\n{decls}\n}}\n"));
    // 名前空間 `a` に、宣言 `decls` を書いたときの、op `name` の例外と効果と、その状態。
    let signed = |decls: &str, name: &str| {
        let got = program(decls);
        let mut outcome = signed_of(&got, "a", name);
        let mut states = states_of(&got, "a", name);
        assert_eq!((outcome.len(), states.len()), (1, 1), "one op {name}");
        let (exceptions, effects, _) = outcome.remove(0);
        let (relations, success) = states.remove(0);
        [exceptions.join(" "), effects.join(" "), relations, success]
    };
    let reads = |decls: &str, name: &str| reads_of(&program(decls), "a", name).remove(0).join(" ");
    t.case(
            "層は、相手のものに、最後に書いたものから当てる。本体を持たない層は、`catches` で除き、`throws` で足す",
            || {
                let decls = "  decorator fn recover(): catches X2 recovers;\n  decorator fn raise(): throws X2;\n  decorator fn limited(): throws X5 prevents effects;\n  fn plain(): void { leafA(); }\n  fn caught(): void { @recover leafA(); }\n  fn inner(): void { @recover @raise leafB(); }\n  fn outer(): void { @raise @recover leafB(); }\n  fn limit(m: M): void { @limited adding(m); }";
                assert_eq!(signed(decls, "a.plain")[0], "a.X1 a.X2");
                assert_eq!(signed(decls, "a.caught")[0], "a.X1");
                assert_eq!(signed(decls, "a.inner")[0], "");
                assert_eq!(signed(decls, "a.outer")[0], "a.X2");
                assert_eq!(signed(decls, "a.limit"), ["a.X5", "a.add", "a.X5/a.add=prevented", "a.add=kept"]);
            },
        );
    t.case(
            "read、効果、包んだ関数の呼び出しに付けた `decorator fn`（DEC_REQ1）と、`for` の形のデコレータは、層にならない",
            || {
                let decls = "  decorator fn recover(): catches X3 recovers;\n  decorator noted for op, call: implicit calls note;\n  fn eff(): void { @recover note(); }\n  fn formed(): void { @noted leafB(); }";
                assert_eq!(signed(decls, "a.eff")[0], "a.X3");
                assert_eq!(signed(decls, "a.formed")[0], "a.X2");
            },
        );
    t.case(
            "本体を持つ層は、本体の文のものに置き換える。包んだ関数の呼び出しは、その層を当てる前の呼び出し",
            || {
                let decls = "  decorator fn after(next: fn) { next(); mark(); }\n  decorator fn swallow(next: fn) { try { next(); } catch (e) { } }\n  fn later(): void { @after leafB(); }\n  fn hushed(m: M): void { @after @swallow leafB(); }";
                assert_eq!(signed(decls, "a.later"), ["a.X2", "a.mark", "a.X2/a.mark=prevented", "a.mark=kept"]);
                assert_eq!(signed(decls, "a.hushed"), ["", "a.mark", "", "a.mark=kept"]);
            },
        );
    t.case(
            "`outer throws` は、足さない。運ぶ効果は、今の例外との組を `unknown` にし、その効果の投げる例外も足す",
            || {
                let decls = "  decorator fn remote(): outer throws X5;\n  decorator fn marking(): effects mark;\n  decorator fn noting(): effects note;\n  fn far(): void { @remote leafB(); }\n  fn marked(): void { @marking leafB(); }\n  fn noted(): void { @noting leafB(); }";
                assert_eq!(signed(decls, "a.far")[0], "a.X2");
                assert_eq!(signed(decls, "a.marked"), ["a.X2", "a.mark", "a.X2/a.mark=unknown", "a.mark=kept"]);
                assert_eq!(signed(decls, "a.noted"), ["a.X2 a.X3", "a.note", "a.X2/a.note=unknown a.X3/a.note=prevented", "a.note=kept"]);
            },
        );
    t.case(
            "運ぶ `implicitCalls` の相手の例外と効果は、組と成功の状態を `unknown` にして足す",
            || {
                let decls = "  decorator fn audited(): implicit calls note;\n  fn checked(): void { @audited leafB(); }";
                assert_eq!(
                    signed(decls, "a.checked"),
                    ["a.X2 a.X3", "a.note", "a.X2/a.note=unknown a.X3/a.note=unknown", "a.note=unknown"],
                );
            },
        );
    t.case(
            "読む state は、相手の読む state に続けて、層を前から順に、本体の文、運ぶ `reads`、運ぶ `implicitCalls` の相手のもの",
            || {
                let decls = "  decorator fn rd(): reads s2;\n  decorator fn peek(next: fn) { val x = first(); next(); }\n  decorator fn audited(): implicit calls first;\n  fn r(): void { }\n  fn viaBoth(): void { @peek @rd r(); }\n  fn viaCall(): void { @audited leafB(); }";
                assert_eq!(reads(decls, "a.viaBoth"), "a.s1 a.s2");
                assert_eq!(reads(decls, "a.viaCall"), "a.s1");
            },
        );
    t.case(
            "層の本体の中の op の呼び出しも、循環の辺。層の本体を辿る間に、同じ層に、また会ったら、その本体を辿らない",
            || {
                let decls = "  decorator fn loop(next: fn) { next(); cyc(); }\n  fn cyc(): void { @loop leafB(); }\n  decorator fn again(next: fn) { @again leafB(); next(); }\n  fn twice(): void { @again leafA(); }";
                assert_eq!(signed(decls, "a.cyc")[0], "");
                assert_eq!(signed(decls, "a.twice")[0], "a.X2 a.X1");
            },
        );
    t.case(
            "op の本体の、層を持つ op の呼び出しの `seen` は、呼び出しを書いた op の名前空間から見た、相手の型。ほかの呼び出しは、持たない",
            || {
                let got = ir("namespace a {\n  export exception X1;\n  export exception X5;\n  decorator fn door(): outer throws X5;\n  decorator fn recover(): catches X1 recovers;\n  decorator noted for call;\n  decorator fn peek(next: fn) { @recover leaf(); next(); }\n  @door\n  export fn leaf(): void throws X1;\n  fn near(): void { @recover leaf(); leaf(); @noted leaf(); }\n}\nnamespace b {\n  fn far(): void { @a.recover a.leaf(); }\n}\n");
                let seen = |namespace: &str, name: &str| {
                    let body = op_named(&got, namespace, name).body.as_ref().expect("body");
                    let mut calls = Vec::new();
                    calls_of(&body.statements, &mut calls);
                    let seen = calls.iter().map(|call| call.seen.as_ref().map(|seen| seen.exceptions.join(" ")));
                    seen.collect::<Vec<_>>()
                };
                assert_eq!(seen("a", "a.near"), [Some("a.X1".to_string()), None, None]);
                assert_eq!(seen("b", "b.far"), [Some("a.X1 a.X5".to_string())]);
                let decorators = got.namespaces.iter().flat_map(|namespace| &namespace.decls);
                let peek = decorators.filter_map(|decl| match decl {
                    Decl::Decorator(decorator) if decorator.name == "a.peek" => decorator.body.as_ref(),
                    _ => None,
                });
                let mut calls = Vec::new();
                for body in peek {
                    calls_of(&body.statements, &mut calls);
                }
                assert!(calls.iter().all(|call| call.seen.is_none()), "decorator bodies");
            },
        );
}
