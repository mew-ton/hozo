//! `Requirement.ANALYZER_REQ71` のケース。

use super::*;

pub(super) fn analyzer_req71(t: &mut Suite) {
    const A: &str = "  model M { id: string; }\n  state s1: list<M>;\n  state s2: list<M>;\n  exception X1;\n  exception X2;\n  exception X3;\n  exception X4;\n  exception X5;\n  classify K of M { A; B; }\n  classify Fail of any exception { Soft: any exception as X1; Hard: any exception as else; }\n  effect fn add(m: M): effects s1.post;\n  effect fn risky(m: M): throws X3 effects s2.post;\n  effect fn log(m: M): effects s2.post;\n  read fn first(): M? reads s1;\n  fn leafA(): void throws X1, X2;\n  fn leafB(): void throws X2;\n  fn mixed(m: M): void { leafA(); add(m); }\n  fn make(m: M): M throws X5;\n  classify Twice of any exception { P: any exception as X1; Q: any exception as X1; R: any exception as else; }";
    // 名前空間 `a` に、宣言 `decls` を書き、名前空間 `b` に、`others` を書いたときの、op `name` の例外と効果。
    let signed = |decls: &str, others: &str, name: &str| {
        let content = format!("namespace a {{\n{A}\n{decls}\n}}\nnamespace b {{\n{others}\n}}\n");
        let space = name.split('.').next().unwrap_or_default();
        let mut found = signed_of(&ir(&content), space, name);
        assert_eq!(found.len(), 1, "one op {name}");
        let (exceptions, effects, _) = found.remove(0);
        (exceptions.join(" "), effects.join(" "))
    };
    let inside = |decls: &str, name: &str| signed(decls, "", name);
    let pair = |exceptions: &str, effects: &str| (exceptions.to_string(), effects.to_string());
    // 名前空間 `a` に、宣言 `decls` を書いたときの、op `name` の `own` の例外と効果。
    let before = |decls: &str, name: &str| {
        let content = format!("namespace a {{\n{A}\n{decls}\n}}\n");
        let mut found = signed_of(&at_own(&ir(&content)), "a", name);
        assert_eq!(found.len(), 1, "one op {name}");
        let (exceptions, effects, _) = found.remove(0);
        (exceptions.join(" "), effects.join(" "))
    };
    // 同じく、op `name` の `inferred.effects`。
    let inferred = |decls: &str, name: &str| {
        let content = format!("namespace a {{\n{A}\n{decls}\n}}\n");
        let mut found = inferred_of(&ir(&content), "a", name);
        assert_eq!(found.len(), 1, "one op {name}");
        found.remove(0).0.join(" ")
    };
    t.case(
            "本体を持たない op: `calls` の順に、相手の例外と効果。続けて、`throws` の節の例外と、`effects` の節の効果。同じものは、最初の一つ。代わりの名前は、入らない",
            || {
                assert_eq!(inside("", "a.leafA"), pair("a.X1 a.X2", ""));
                assert_eq!(
                    inside("  fn via(m: M): void throws X4, X1 effects log, add calls leafB, mixed, nope;", "a.via"),
                    pair("a.X2 a.X1 a.X4", "a.add a.log")
                );
                assert_eq!(inside("  fn bad(): void throws Nope, X1 effects nope, log, X1.post;", "a.bad"), pair("a.X1", "a.log"));
            },
        );
    t.case(
            "本体の文: 書いた順に、呼び出しの相手の例外と効果。op は、その op の例外と効果。effect は、その効果と、効果の宣言の `throws`。read と、指す先のない相手は、なし。続けて、`throws` の節の例外",
            || {
                assert_eq!(
                    inside("  fn wired(m: M): void throws X5, X2 {\n    val r = first();\n    risky(m);\n    leafA();\n    s2.post(m);\n    add(m);\n    nope();\n  }", "a.wired"),
                    pair("a.X3 a.X1 a.X2 a.X5", "a.risky a.s2.post a.add")
                );
            },
        );
    t.case(
            "`throw 例外` は、その例外。アームの本体も、ブロックの中の文も、書いた順",
            || {
                assert_eq!(
                    inside("  fn arms(m: M): void {\n    match (m by K) { A => throw X4; B => { leafB(); throw X5; }; };\n    val v = match (m by K) { A => { add(m); return m; }; B => mixed(m); };\n    for (val each of s1) { disjoint { risky(each); log(each); } }\n  }", "a.arms"),
                    pair("a.X4 a.X2 a.X5 a.X1 a.X3", "a.add a.risky a.log")
                );
            },
        );
    t.case(
            "値を持つ文（`val`、代入、`collect`、`return`）の呼び出しと、ブロックのアームの、最後の値の呼び出しも、見る",
            || {
                assert_eq!(inside("  fn held(m: M): void {\n    val x = make(m);\n  }", "a.held"), pair("a.X5", ""));
                assert_eq!(inside("  fn put(m: M): void {\n    val q;\n    q = make(m);\n  }", "a.put"), pair("a.X5", ""));
                assert_eq!(inside("  fn gathers(ms: M[]): M[] {\n    val all;\n    for (val each of ms) { all collect make(each); }\n    return all;\n  }", "a.gathers"), pair("a.X5", ""));
                assert_eq!(inside("  fn back(m: M): M {\n    return make(m);\n  }", "a.back"), pair("a.X5", ""));
                assert_eq!(inside("  fn last(m: M): void {\n    val v = match (m by K) { A => { return make(m); }; B => m; };\n  }", "a.last"), pair("a.X5", ""));
            },
        );
    t.case(
            "try のブロックの中の例外は、文の例外にならず、その try の受ける例外。効果は、残る。catch のブロックの例外は、文の例外",
            || {
                assert_eq!(inside("  fn all(m: M): void {\n    try { leafA(); add(m); } catch (e) { risky(m); }\n  }", "a.all"), pair("a.X3", "a.add a.risky"));
            },
        );
    t.case(
            "`throw e` は、その try の受ける例外。`match (e by C)` のアームの中（ブロックの中も。囲むアームのうち、最も内側のもの）では、当たるケース（例外を持つ、先頭のケース。なければ、残りのケース）を、そのアームが受ける例外だけ。指す先のない classify では、なし",
            || {
                assert_eq!(inside("  fn again(): void {\n    try { leafA(); } catch (e) { leafB(); throw e; }\n  }", "a.again"), pair("a.X2 a.X1", ""));
                assert_eq!(
                    inside("  fn soft(): void throws X3 {\n    try { leafA(); } catch (e by Fail) { Soft => throw e; Hard => leafB(); }\n  }", "a.soft"),
                    pair("a.X1 a.X2 a.X3", "")
                );
                assert_eq!(
                    inside("  fn twice(): void {\n    try { leafA(); } catch (e by Twice) { P => leafB(); Q => throw e; R => leafB(); }\n  }", "a.twice"),
                    pair("a.X2", "")
                );
                assert_eq!(
                    inside("  fn unknown(): void throws X3 {\n    try { leafA(); } catch (e by Nope) { A => throw e; }\n  }", "a.unknown"),
                    pair("a.X3", "")
                );
                assert_eq!(
                    inside("  fn narrow(): void {\n    try { leafA(); } catch (e by Fail) {\n      Hard => { match (e by Twice) { P => throw e; Q => leafB(); R => leafB(); }; };\n      Soft => leafB();\n    }\n  }", "a.narrow"),
                    pair("a.X1 a.X2", "")
                );
                assert_eq!(
                    inside("  fn hard(): void throws X3 {\n    try { leafA(); } catch (e by Fail) { Soft => { throw X4; }; Hard => { throw e; }; }\n  }", "a.hard"),
                    pair("a.X4 a.X2 a.X3", "")
                );
            },
        );
    t.case(
            "中の try の catch のブロックは、外の try のブロックの中: その例外は、外の try の受ける例外。受けた例外の名前は、いちばん内側の、囲む catch",
            || {
                assert_eq!(
                    inside("  fn nested(m: M): void {\n    try {\n      try { leafA(); } catch (e) { risky(m); throw e; }\n    } catch (f by Fail) {\n      Soft => throw f;\n      Hard => add(m);\n    }\n  }", "a.nested"),
                    pair("a.X1", "a.risky a.add")
                );
                assert_eq!(
                    inside("  fn after(m: M): void {\n    try { leafA(); } catch (e) {\n      try { risky(m); } catch (e) { leafB(); }\n      throw e;\n    }\n  }", "a.after"),
                    pair("a.X2 a.X1", "a.risky")
                );
                assert_eq!(
                    inside("  fn inner(m: M): void {\n    try { leafA(); } catch (e by Fail) {\n      Soft => leafB();\n      Hard => { try { risky(m); } catch (e by Fail) { Soft => throw e; Hard => leafB(); } };\n    }\n  }", "a.inner"),
                    pair("a.X2", "a.risky")
                );
                assert_eq!(
                    inside("  fn shadow(m: M): void {\n    try { leafA(); } catch (e by Fail) {\n      Soft => leafB();\n      Hard => { try { risky(m); } catch (e) { throw e; } };\n    }\n  }", "a.shadow"),
                    pair("a.X2 a.X3", "a.risky")
                );
            },
        );
    t.case(
            "運ばれた効果は、その効果と、効果の宣言の `throws`。運ばれた呼び出しは、相手の例外と効果。節の後ろ",
            || {
                let decls = "  decorator fn carries(): effects risky implicit calls mixed;\n  @carries fn c(): void throws X5 effects log;";
                assert_eq!(inside(decls, "a.c"), pair("a.X5 a.X3 a.X1 a.X2", "a.log a.risky a.add"));
            },
        );
    t.case(
            "本体を持たないデコレータの `catches`: 今の例外にある例外を、除く。`halts` は、除いたときだけ、その効果と、効果の宣言の `throws` を足す。足した例外も、後ろの節と、後ろの例外の対象",
            || {
                let decls = "  decorator fn swallow(): catches X1 ignores;\n  decorator fn mend(): catches X2, X5 recovers;\n  decorator fn stop(): catches X2 halts risky;\n  decorator fn chain(): catches X2 halts risky catches X3 ignores;\n  decorator fn again(): catches X2, X3 halts risky;\n  @chain fn ch(): void throws X2;\n  @again fn ag(): void throws X2, X3;\n  @swallow fn sw(): void { leafA(); }\n  @mend fn me(): void { leafA(); }\n  @stop fn st(): void { leafA(); }\n  @stop fn idle(): void throws X1;";
                assert_eq!(inside(decls, "a.sw"), pair("a.X2", ""));
                assert_eq!(inside(decls, "a.me"), pair("a.X1", ""));
                assert_eq!(inside(decls, "a.st"), pair("a.X1 a.X3", "a.risky"));
                assert_eq!(inside(decls, "a.idle"), pair("a.X1", ""));
                assert_eq!(inside(decls, "a.ch"), pair("", "a.risky"));
                assert_eq!(inside(decls, "a.ag"), pair("a.X3", "a.risky"));
            },
        );
    t.case(
            "`own` は、デコレータを当てる前の、例外と効果: 本体か `calls` の相手のものに、`throws` と `effects` の節を足したもの。`inferred.effects` は、節を足す前の効果。運ばれた効果と、デコレータの `catches` は、どちらにも、掛からない。循環の op は、節だけ",
            || {
                let decls = "  decorator fn swallow(): catches X1 ignores;\n  decorator fn carries(): effects log;\n  @swallow @carries fn w(m: M): void throws X4 effects risky { leafA(); add(m); }\n  @swallow fn l(m: M): void throws X1 effects add;\n  fn viaCalls(m: M): void effects log calls mixed;\n  fn loopA(m: M): void throws X4 { loopB(m); add(m); }\n  fn loopB(m: M): void { loopA(m); leafB(); }";
                assert_eq!(inferred(decls, "a.w"), "a.add");
                assert_eq!(before(decls, "a.w"), pair("a.X1 a.X2 a.X4", "a.add a.risky"));
                assert_eq!(inside(decls, "a.w"), pair("a.X2 a.X4", "a.add a.risky a.log"));
                assert_eq!(inferred(decls, "a.l"), "");
                assert_eq!(before(decls, "a.l"), pair("a.X1", "a.add"));
                assert_eq!(inside(decls, "a.l"), pair("", "a.add"));
                assert_eq!(inferred(decls, "a.viaCalls"), "a.add");
                assert_eq!(before(decls, "a.viaCalls"), pair("a.X1 a.X2", "a.add a.log"));
                assert_eq!(inferred(decls, "a.loopA"), "");
                assert_eq!(before(decls, "a.loopA"), pair("a.X4", ""));
            },
        );
    t.case(
            "デコレータは、どれも、元の例外と効果だけを見る: 書く順を入れ替えても、中身は同じ。ほかのデコレータが足した例外は、受けない。どれかが除いた例外は、ほかのデコレータが `throws` に書いても、除く。`catches` の後ろに、`throws` の節の例外を足す",
            || {
                let decls = "  decorator fn swallow(): catches X1 ignores;\n  decorator fn recover(): catches X1 recovers;\n  decorator fn adds(): throws X1;\n  decorator fn both(): throws X1 catches X1 ignores;\n  decorator fn halting(): catches X2 halts risky;\n  decorator fn swallow3(): catches X3 ignores;\n  @swallow @adds fn inner(): void throws X2;\n  @adds @swallow fn outer(): void throws X2;\n  @both fn same(): void throws X1, X2;\n  @nope @swallow fn lost(): void throws X1, X2;\n  @swallow3 @halting fn h(): void throws X2;\n  @halting @swallow3 fn h2(): void throws X2;\n  @swallow @recover fn two(): void throws X1, X2;\n  @swallow @adds fn gone(): void throws X1, X2;\n  @adds @swallow fn gone2(): void throws X1, X2;";
                assert_eq!(inside(decls, "a.inner"), pair("a.X2 a.X1", ""));
                assert_eq!(inside(decls, "a.outer"), pair("a.X2 a.X1", ""));
                assert_eq!(inside(decls, "a.same"), pair("a.X1 a.X2", ""));
                assert_eq!(inside(decls, "a.lost"), pair("a.X2", ""));
                assert_eq!(inside(decls, "a.h"), pair("a.X3", "a.risky"));
                assert_eq!(inside(decls, "a.h2"), pair("a.X3", "a.risky"));
                assert_eq!(inside(decls, "a.two"), pair("a.X2", ""));
                assert_eq!(inside(decls, "a.gone"), pair("a.X2", ""));
                assert_eq!(inside(decls, "a.gone2"), pair("a.X2", ""));
            },
        );
    t.case(
            "並びの順: 元の例外と効果のうち、残るものを、元の順に。続けて、運ぶもの、最後に書いた適用から前への順に、足したもの",
            || {
                let decls = "  decorator fn carries(): effects risky;\n  decorator fn adds4(): throws X4;\n  decorator fn adds5(): throws X5;\n  decorator fn swallow(): catches X1 ignores;\n  @adds5 @carries @swallow @adds4 fn ord(m: M): void throws X2, X1 effects add;";
                assert_eq!(inside(decls, "a.ord"), pair("a.X2 a.X3 a.X4 a.X5", "a.add a.risky"));
            },
        );
    t.case(
            "節の例外と、`halts` の名前の `$param:名前` は、適用の引数の値の名前",
            || {
                let decls = "  decorator fn turn(from: any exception, write: any effect, ...more: any exception):\n    throws more\n    catches from halts write;\n  @turn(X1, risky, X4, X5) fn p(): void throws X1, X2;\n  @turn(X3, add) fn q(): void throws X1;";
                assert_eq!(inside(decls, "a.p"), pair("a.X2 a.X3 a.X4 a.X5", "a.risky"));
                assert_eq!(inside(decls, "a.q"), pair("a.X1", ""));
            },
        );
    t.case(
            "`outer throws` の節の例外は、op の名前空間の外から見るときだけ、足す。`signature` は、op の名前空間から。op の中の相手は、その op の名前空間から見る",
            || {
                let decls = "  decorator fn gate(): outer throws X4;\n  decorator fn inside(next: fn): outer throws X5 { next(); }\n  @gate export fn open(): void throws X1;\n  @inside export fn held(): void throws X2;\n  export fn near(): void { open(); held(); }";
                let others = "  fn far(): void { a.open(); a.held(); }\n  fn listed(): void calls a.open;\n  fn through(): void { a.near(); }";
                assert_eq!(signed(decls, others, "a.open"), pair("a.X1", ""));
                assert_eq!(signed(decls, others, "a.near"), pair("a.X1 a.X2", ""));
                assert_eq!(signed(decls, others, "b.far"), pair("a.X1 a.X4 a.X2 a.X5", ""));
                assert_eq!(signed(decls, others, "b.listed"), pair("a.X1 a.X4", ""));
                assert_eq!(signed(decls, others, "b.through"), pair("a.X1 a.X2", ""));
            },
        );
    t.case(
            "本体を持つデコレータ: 結果は、その本体の文の例外と効果。包んだ関数の呼び出しは、元の例外と効果。続けて、`throws` の節の例外。`catches` は、見ない。二つ付けても、どちらも、元の例外と効果を包む。包んだ関数を呼ばない本体は、元の例外と効果を除く",
            || {
                let decls = "  decorator fn wrap(next: fn): throws X4 { leafB(); next(); }\n  decorator fn guard(next: fn) {\n    try { next(); } catch (e by Fail) { Soft => leafB(); Hard => throw e; }\n  }\n  decorator fn logs(next: fn, m: M) { next(); log(m); }\n  decorator fn keep(next: fn): catches X1 ignores { next(); }\n  decorator fn named(next: fn, x: any exception): throws x { next(); }\n  @logs(m) fn lg(m: M): void effects add;\n  @keep fn kp(): void throws X1;\n  @named(X5) fn nm(): void;\n  @wrap fn wr(m: M): void { leafA(); add(m); }\n  @guard fn g(): void throws X1, X3;\n  @guard @wrap fn gw(m: M): void throws X1 effects add;\n  @wrap @guard fn wg(m: M): void throws X1 effects add;\n  decorator fn skip(next: fn) { leafB(); }\n  @skip @wrap fn sk(m: M): void effects add;\n  @wrap fn bare(): void;";
                assert_eq!(inside(decls, "a.wr"), pair("a.X1 a.X2 a.X4", "a.add"));
                assert_eq!(inside(decls, "a.wg"), pair("a.X2 a.X4", "a.add"));
                assert_eq!(inside(decls, "a.sk"), pair("a.X2 a.X4", ""));
                assert_eq!(inside(decls, "a.g"), pair("a.X3 a.X2", ""));
                assert_eq!(inside(decls, "a.gw"), pair("a.X2 a.X4", "a.add"));
                assert_eq!(inside(decls, "a.bare"), pair("a.X2 a.X4", ""));
                assert_eq!(inside(decls, "a.lg"), pair("", "a.add a.log"));
                assert_eq!(inside(decls, "a.kp"), pair("a.X1", ""));
                assert_eq!(inside(decls, "a.nm"), pair("a.X5", ""));
            },
        );
    t.case(
            "デコレータの本体の中の相手も、付けた op の名前空間から見る",
            || {
                let decls = "  decorator fn gate(): outer throws X4;\n  @gate export fn open(): void throws X1;\n  export decorator fn opens(next: fn) { open(); next(); }\n  @opens fn here(): void;";
                let others = "  @a.opens fn there(): void;";
                assert_eq!(signed(decls, others, "a.here"), pair("a.X1", ""));
                assert_eq!(signed(decls, others, "b.there"), pair("a.X1 a.X4", ""));
            },
        );
    t.case(
            "循環の op: 中身と、本体を持つデコレータの置き換えを飛ばす（その `throws` の節は、足す）。運ばれた呼び出しのうち、相手が循環の op のものを、飛ばす",
            || {
                let decls = "  decorator fn back(next: fn): throws X4 { next(); selfy(); }\n  decorator fn swallow(): catches X1 ignores;\n  decorator fn toMe(): implicit calls me, leafB;\n  fn r1(m: M): void throws X1 effects log { r2(); leafB(); add(m); }\n  fn r2(): void { r1(); }\n  @swallow @back fn selfy(): void throws X1, X3;\n  @toMe fn me(): void throws X5;\n  fn uses(m: M): void { r1(m); }";
                assert_eq!(inside(decls, "a.r1"), pair("a.X1", "a.log"));
                assert_eq!(inside(decls, "a.r2"), pair("", ""));
                assert_eq!(inside(decls, "a.selfy"), pair("a.X3 a.X4", ""));
                assert_eq!(inside(decls, "a.me"), pair("a.X5 a.X2", ""));
                assert_eq!(inside(decls, "a.uses"), pair("a.X1", "a.log"));
            },
        );
    t.case(
            "同じ名前の op: 名前の指す先は、先頭の宣言。後ろの宣言は、循環の op でなく、その宣言の中身から",
            || {
                let content = format!("namespace a {{\n{A}\n  fn twin(): void throws X1 {{ twin(); leafB(); }}\n  fn twin(): void throws X3 {{ twin(); leafB(); }}\n  fn user(): void {{ twin(); }}\n}}\n");
                let got = ir(&content);
                let exceptions = |name: &str| -> Vec<String> {
                    signed_of(&got, "a", name).into_iter().map(|(exceptions, ..)| exceptions.join(" ")).collect()
                };
                assert_eq!(exceptions("a.twin"), ["a.X1", "a.X1 a.X2 a.X3"]);
                assert_eq!(exceptions("a.user"), ["a.X1"]);
            },
        );
}
