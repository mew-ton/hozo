//! `Requirement.ANALYZER_REQ73` のケース。

use super::*;

pub(super) fn analyzer_req73(t: &mut Suite) {
    const A: &str = "  model M { id: string; }\n  state s1: list<M>;\n  state s2: list<M>;\n  exception X1;\n  exception X2;\n  exception X3;\n  exception X4;\n  exception X5;\n  classify K of M { A; B; }\n  classify Fail of any exception { Soft: any exception as X1; Hard: any exception as else; }\n  effect fn add(m: M): effects s1.post;\n  effect fn log(m: M): effects s2.post;\n  effect fn mark(): effects s2.post;\n  effect fn note(): throws X3 effects s2.post;\n  fn leafA(): void throws X1, X2;\n  fn leafB(): void throws X2;\n  fn halt(): never throws X4;\n  fn make(m: M): M throws X5;\n  fn both(): void { mark(); leafB(); }
  fn failThenAdd(m: M): void { leafB(); add(m); }
  fn maybe(m: M): void { match (m by K) { A => mark(); B => log(m); }; }";
    // 名前空間 `a` に、宣言 `decls` を書き、名前空間 `b` に、`others` を書いたときの、op `name` の `relations` と `successEffects`。
    let states = |decls: &str, others: &str, name: &str| {
        let content = format!("namespace a {{\n{A}\n{decls}\n}}\nnamespace b {{\n{others}\n}}\n");
        let space = name.split('.').next().unwrap_or_default();
        let mut found = states_of(&ir(&content), space, name);
        assert_eq!(found.len(), 1, "one op {name}");
        found.remove(0)
    };
    let pair = |relations: &str, success: &str| (relations.to_string(), success.to_string());
    // 名前空間 `a` に、宣言 `decls` を書いたときの、op `name` の `own` の `relations` と `successEffects`。
    let before = |decls: &str, name: &str| {
        let content = format!("namespace a {{\n{A}\n{decls}\n}}\n");
        let mut found = states_of(&at_own(&ir(&content)), "a", name);
        assert_eq!(found.len(), 1, "one op {name}");
        found.remove(0)
    };
    t.case(
            "`own` の状態は、デコレータを当てる前の、元の状態。op の状態は、元の状態に、出どころごとの結果を合わせたもの: 組の状態を決めた出どころ（結果の状態が、元の状態と違うか、元に、その組がない）が、どれも同じなら、その状態、違えば、`unknown`。決めた出どころがなければ、元の状態。どの出どころの結果にもない組は、`unknown`（デコレータが運ぶ効果と、同じデコレータの `throws` の節の例外との組も）",
            || {
                let decls = "  decorator fn recover(): catches X2 recovers;\n  decorator fn after(next: fn) { next(); mark(); }\n  decorator fn guard(next: fn): throws X5 prevents effects { next(); }\n  decorator fn guard2(next: fn): throws X5 prevents effects { next(); }\n  decorator fn keeps5(): throws X5 keeps effects;\n  @recover fn order(m: M): void { leafB(); add(m); }\n  @guard @keeps5 fn differ(m: M): void { add(m); }\n  @guard @guard2 fn agree(m: M): void { add(m); }\n  @recover @after fn one(m: M): void { leafB(); add(m); }\n  @after @recover fn one2(m: M): void { leafB(); add(m); }\n  @keeps5 @after fn apart(m: M): void { add(m); }\n  decorator fn before(next: fn) { mark(); next(); }\n  @before fn changed(): void { leafB(); mark(); }\n  decorator fn halting(): catches X2 halts mark;\n  @halting @after fn added(): void { leafB(); }\n  decorator fn carr(): throws X5 prevents effects effects mark;\n  @carr fn cp(m: M): void { add(m); }";
                let others = "";
                assert_eq!(before(decls, "a.order"), pair("a.X2/a.add=prevented", "a.add=kept"), "own of a.order");
                assert_eq!(states(decls, others, "a.order"), pair("", "a.add=unknown"), "a.order");
                assert_eq!(states(decls, others, "a.differ"), pair("a.X5/a.add=unknown", "a.add=kept"), "a.differ");
                assert_eq!(states(decls, others, "a.agree"), pair("a.X5/a.add=prevented", "a.add=kept"), "a.agree");
                assert_eq!(states(decls, others, "a.one"), pair("", "a.add=unknown a.mark=kept"), "a.one");
                assert_eq!(states(decls, others, "a.one2"), pair("", "a.add=unknown a.mark=kept"), "a.one2");
                assert_eq!(states(decls, others, "a.apart"), pair("a.X5/a.add=kept a.X5/a.mark=unknown", "a.add=kept a.mark=kept"), "a.apart");
                assert_eq!(before(decls, "a.changed"), pair("a.X2/a.mark=prevented", "a.mark=kept"), "own of a.changed");
                assert_eq!(states(decls, others, "a.changed"), pair("a.X2/a.mark=kept", "a.mark=kept"), "a.changed");
                assert_eq!(states(decls, others, "a.added"), pair("", "a.mark=unknown"), "a.added");
                assert_eq!(states(decls, others, "a.cp"), pair("a.X5/a.add=prevented a.X5/a.mark=unknown", "a.add=kept a.mark=kept"), "a.cp");
            },
        );
    t.case(
            "本体を持たない op: `calls` の相手の例外と効果の組と、その効果の成功の状態は、`unknown`。`throws` の節で足した例外と、`effects` の節で足した効果は、節の状態（`prevents` だけなら `prevented`、`keeps` だけなら `kept`、ほかは `unknown`）。足した効果の成功の状態は、`kept`。本体から出た例外は、`throws` の節に書いても、本体の文の状態のまま",
            || {
                let decls = "  fn decl(): void throws X1 prevents effects throws X2 keeps effects throws X4 effects mark, note;\n  fn mixedly(): void throws X1 keeps effects prevents effects throws X2 keeps effects throws X2 prevents effects throws X4 keeps effects throws X4, X5 keeps effects effects mark;\n  fn via(): void throws X5 prevents effects effects note calls both;\n  fn written(m: M): void throws X2 prevents effects { add(m); leafB(); }";
                let others = "";
                assert_eq!(states(decls, others, "a.decl"), pair("a.X1/a.mark=prevented a.X1/a.note=prevented a.X2/a.mark=kept a.X2/a.note=kept a.X4/a.mark=unknown a.X4/a.note=unknown", "a.mark=kept a.note=kept"), "a.decl");
                assert_eq!(states(decls, others, "a.mixedly"), pair("a.X1/a.mark=unknown a.X2/a.mark=unknown a.X4/a.mark=kept a.X5/a.mark=kept", "a.mark=kept"), "a.mixedly");
                assert_eq!(states(decls, others, "a.via"), pair("a.X2/a.mark=unknown a.X2/a.note=unknown a.X5/a.mark=prevented a.X5/a.note=prevented", "a.mark=unknown a.note=kept"), "a.via");
                assert_eq!(states(decls, others, "a.written"), pair("a.X2/a.add=kept", "a.add=kept"), "a.written");
            },
        );
    t.case(
            "本体の文: 書いた順に辿る。例外の出どころは、そのときの状態。同じ例外の出どころが、いくつもあれば、合流。成功の状態は、終わりまで進んだときの状態",
            || {
                let decls = "  fn seq(m: M): void { leafA(); add(m); leafB(); log(m); }";
                let others = "";
                assert_eq!(states(decls, others, "a.seq"), pair("a.X1/a.add=prevented a.X1/a.log=prevented a.X2/a.add=unknown a.X2/a.log=prevented", "a.add=kept a.log=kept"), "a.seq");
            },
        );
    t.case(
            "相手の状態: effect は、成功の状態が `kept`、効果の投げる例外との組が `prevented`。op は、その op の状態を、今の状態に続ける。相手の効果でない効果は、今の状態のまま",
            || {
                let decls = "  fn seq(m: M): void { leafA(); add(m); leafB(); log(m); }\n  fn eff(m: M): void { add(m); note(); s2.post(m); leafB(); }\n  fn outerly(m: M): void { log(m); both(); seq(m); }\n  fn mixes(m: M): void { match (m by K) { A => add(m); B => mark(); }; failThenAdd(m); }\n  fn stays(m: M): void { mark(); maybe(m); leafB(); }";
                let others = "";
                assert_eq!(states(decls, others, "a.eff"), pair("a.X3/a.add=kept a.X3/a.note=prevented a.X3/a.s2.post=prevented a.X2/a.add=kept a.X2/a.note=kept a.X2/a.s2.post=kept", "a.add=kept a.note=kept a.s2.post=kept"), "a.eff");
                assert_eq!(states(decls, others, "a.outerly"), pair("a.X2/a.log=kept a.X2/a.mark=kept a.X2/a.add=unknown a.X1/a.log=kept a.X1/a.mark=kept a.X1/a.add=prevented", "a.log=kept a.mark=kept a.add=kept"), "a.outerly");
                assert_eq!(states(decls, others, "a.mixes"), pair("a.X2/a.add=unknown a.X2/a.mark=unknown", "a.add=kept a.mark=unknown"), "a.mixes");
                assert_eq!(states(decls, others, "a.stays"), pair("a.X2/a.mark=kept a.X2/a.log=unknown", "a.mark=kept a.log=unknown"), "a.stays");
            },
        );
    t.case(
            "`throw 例外` は、今の状態で、その例外の出どころになり、進まない。`match` は、アームごとに、今の状態から辿り、進んだアームの状態を、合流。値を持つ文と、ブロックのアームの、最後の値も、辿る",
            || {
                let decls = "  fn arms(m: M): void { match (m by K) { A => add(m); B => throw X4; }; log(m); leafB(); }\n  fn joined(m: M): void { match (m by K) { A => add(m); B => { mark(); log(m); }; }; leafB(); }\n  fn valued(m: M): void {\n    val v = match (m by K) { A => { mark(); return make(m); }; B => m; };\n  }\n  fn held(m: M): void {\n    mark();\n    val x = make(m);\n  }\n  fn put(m: M): void {\n    mark();\n    val q;\n    q = make(m);\n  }\n  fn gathers(ms: M[]): M[] {\n    val all;\n    for (val each of ms) { mark(); all collect make(each); }\n    return all;\n  }\n  fn back(m: M): M {\n    mark();\n    return make(m);\n  }";
                let others = "";
                assert_eq!(states(decls, others, "a.arms"), pair("a.X4/a.add=prevented a.X4/a.log=prevented a.X2/a.add=kept a.X2/a.log=kept", "a.add=kept a.log=kept"), "a.arms");
                assert_eq!(states(decls, others, "a.joined"), pair("a.X2/a.add=unknown a.X2/a.mark=unknown a.X2/a.log=unknown", "a.add=unknown a.mark=unknown a.log=unknown"), "a.joined");
                assert_eq!(states(decls, others, "a.valued"), pair("a.X5/a.mark=kept", "a.mark=unknown"), "a.valued");
                assert_eq!(states(decls, others, "a.held"), pair("a.X5/a.mark=kept", "a.mark=kept"), "a.held");
                assert_eq!(states(decls, others, "a.put"), pair("a.X5/a.mark=kept", "a.mark=kept"), "a.put");
                assert_eq!(states(decls, others, "a.gathers"), pair("a.X5/a.mark=kept", "a.mark=unknown"), "a.gathers");
                assert_eq!(states(decls, others, "a.back"), pair("a.X5/a.mark=kept", "a.mark=kept"), "a.back");
            },
        );
    t.case(
            "進まない本体の、成功の状態は、`prevented`。進むアームのない `match` と、`returns` が `never` の op の呼び出しは、進まない。その後ろに書いた例外の組は、`unknown`",
            || {
                let decls = "  fn always(m: M): void { add(m); match (m by K) { A => throw X4; B => throw X5; }; log(m); }\n  fn dead(m: M): void { add(m); halt(); leafB(); }\n  fn spins(ms: M[]): void { mark(); for (val each of ms) { add(each); halt(); } leafB(); }";
                let others = "";
                assert_eq!(states(decls, others, "a.always"), pair("a.X4/a.add=kept a.X4/a.log=prevented a.X5/a.add=kept a.X5/a.log=prevented", "a.add=prevented a.log=prevented"), "a.always");
                assert_eq!(states(decls, others, "a.dead"), pair("a.X4/a.add=kept a.X2/a.add=unknown", "a.add=prevented"), "a.dead");
                assert_eq!(states(decls, others, "a.spins"), pair("a.X4/a.mark=kept a.X4/a.add=kept a.X2/a.mark=kept a.X2/a.add=prevented", "a.mark=kept a.add=prevented"), "a.spins");
            },
        );
    t.case(
            "`for` の回の初めの状態は、`for` の前の状態と、`body` を進んだ状態の、合流。`for` の後ろも、その状態。`disjoint` は、書いた順",
            || {
                let decls = "  fn early(ms: M[]): void { for (val each of ms) { leafB(); add(each); } }\n  fn late(ms: M[], m: M): void { for (val each of ms) { add(each); leafB(); } val w = make(m); }\n  fn kept(ms: M[]): void { mark(); for (val each of ms) { mark(); leafB(); } }\n  fn apart(m: M): void { disjoint { add(m); leafB(); } }";
                let others = "";
                assert_eq!(states(decls, others, "a.early"), pair("a.X2/a.add=unknown", "a.add=unknown"), "a.early");
                assert_eq!(states(decls, others, "a.late"), pair("a.X2/a.add=kept a.X5/a.add=unknown", "a.add=unknown"), "a.late");
                assert_eq!(states(decls, others, "a.kept"), pair("a.X2/a.mark=kept", "a.mark=kept"), "a.kept");
                assert_eq!(states(decls, others, "a.apart"), pair("a.X2/a.add=kept", "a.add=kept"), "a.apart");
            },
        );
    t.case(
            "try: `body` の中の出どころは、その try の受ける例外の出どころ。受ける例外ごとに、その出どころの状態の合流から、`catch.body` を辿る。先へ進む状態は、`body` を進んだ状態と、`catch.body` を進んだ状態の、合流。受ける例外がなければ、`catch.body` を辿らない。代わりの名前の例外は、出どころにならない",
            || {
                let decls = "  fn tried(m: M): void { try { add(m); leafA(); log(m); } catch (e) { leafB(); } }\n  fn again(m: M): void { try { leafA(); add(m); leafB(); } catch (e) { throw e; } }\n  fn quiet(m: M): void { try { mark(); } catch (e) { add(m); leafB(); } }\n  fn ends(m: M): void { try { add(m); halt(); } catch (e) { throw e; } mark(); }\n  fn lost(m: M): void { try { match (m by K) { A => throw Nope; B => add(m); }; } catch (e) { leafB(); } }";
                let others = "";
                assert_eq!(states(decls, others, "a.tried"), pair("a.X2/a.add=kept a.X2/a.log=prevented", "a.add=kept a.log=unknown"), "a.tried");
                assert_eq!(states(decls, others, "a.again"), pair("a.X1/a.add=prevented a.X2/a.add=unknown", "a.add=kept"), "a.again");
                assert_eq!(states(decls, others, "a.quiet"), pair("a.X2/a.mark=unknown a.X2/a.add=unknown", "a.mark=kept a.add=prevented"), "a.quiet");
                assert_eq!(states(decls, others, "a.ends"), pair("a.X4/a.add=kept a.X4/a.mark=prevented", "a.add=prevented a.mark=prevented"), "a.ends");
                assert_eq!(states(decls, others, "a.lost"), pair("a.X2/a.add=unknown", "a.add=kept"), "a.lost");
            },
        );
    t.case(
            "`catch.body` の中の、受けた例外を対象にする `match` は、その例外の当たるケースを持つアームだけを、辿る。受けた例外の名前は、いちばん内側の、囲む catch",
            || {
                let decls = "  fn only(m: M): void { try { leafB(); } catch (e by Fail) { Soft => add(m); Hard => throw e; } }\n  fn nested(m: M): void {\n    try {\n      try { leafA(); } catch (e) { add(m); throw e; }\n    } catch (f by Fail) {\n      Soft => throw f;\n      Hard => log(m);\n    }\n  }\n  fn shadow(): void {\n    try { leafA(); } catch (e) {\n      try { note(); } catch (e) { throw e; }\n    }\n  }\n  fn shadowed(m: M): void {\n    try { leafA(); } catch (e) {\n      try { note(); } catch (e by Fail) { Soft => add(m); Hard => throw e; }\n    }\n  }";
                let others = "";
                assert_eq!(states(decls, others, "a.only"), pair("a.X2/a.add=prevented", "a.add=prevented"), "a.only");
                assert_eq!(states(decls, others, "a.nested"), pair("a.X1/a.add=kept a.X1/a.log=prevented", "a.add=unknown a.log=unknown"), "a.nested");
                assert_eq!(states(decls, others, "a.shadow"), pair("a.X3/a.note=prevented", "a.note=unknown"), "a.shadow");
                assert_eq!(states(decls, others, "a.shadowed"), pair("a.X3/a.note=prevented a.X3/a.add=prevented", "a.note=unknown a.add=prevented"), "a.shadowed");
            },
        );
    t.case(
            "運ばれた効果: 足した効果は、節の状態と、成功の `kept`。前からある効果は、節の状態と違う組と、`kept` でない成功の状態が、`unknown`。続けて、効果の投げる例外: 自分の効果との組は、`prevented`（前からあり、`prevented` でなければ、`unknown`）、ほかの効果との組は、`unknown`",
            || {
                let decls = "  decorator fn carries(): effects note;\n  @carries fn fresh(): void throws X5 prevents effects effects mark;\n  @carries fn had(): void throws X5 prevents effects { note(); leafB(); }\n  @carries fn gone(): void { note(); halt(); }\n  @carries fn same(): void throws X3 prevents effects;\n  @carries fn clash(): void throws X2 prevents effects { note(); leafB(); }";
                let others = "";
                assert_eq!(states(decls, others, "a.fresh"), pair("a.X5/a.mark=prevented a.X5/a.note=prevented a.X3/a.mark=unknown a.X3/a.note=prevented", "a.mark=kept a.note=kept"), "a.fresh");
                assert_eq!(states(decls, others, "a.had"), pair("a.X3/a.note=unknown a.X2/a.note=unknown a.X5/a.note=prevented", "a.note=kept"), "a.had");
                assert_eq!(states(decls, others, "a.gone"), pair("a.X3/a.note=unknown a.X4/a.note=unknown", "a.note=unknown"), "a.gone");
                assert_eq!(states(decls, others, "a.same"), pair("a.X3/a.note=prevented", "a.note=kept"), "a.same");
                assert_eq!(states(decls, others, "a.clash"), pair("a.X3/a.note=unknown a.X2/a.note=unknown", "a.note=kept"), "a.clash");
            },
        );
    t.case(
            "運ばれた呼び出し: 相手の例外と、今の効果の組、相手の効果と、今の例外の組、相手の効果の成功の状態は、`unknown`",
            || {
                let decls = "  decorator fn calling(): implicit calls both;\n  @calling fn cc(): void { note(); }\n  @calling fn thrown(m: M): void { add(m); leafB(); }\n  @calling fn caused(m: M): void { mark(); val x = make(m); }";
                let others = "";
                assert_eq!(states(decls, others, "a.cc"), pair("a.X3/a.note=prevented a.X3/a.mark=unknown a.X2/a.note=unknown a.X2/a.mark=unknown", "a.note=kept a.mark=unknown"), "a.cc");
                assert_eq!(states(decls, others, "a.thrown"), pair("a.X2/a.add=unknown a.X2/a.mark=unknown", "a.add=kept a.mark=unknown"), "a.thrown");
                assert_eq!(states(decls, others, "a.caused"), pair("a.X5/a.mark=unknown a.X2/a.mark=unknown", "a.mark=unknown"), "a.caused");
            },
        );
    t.case(
            "本体を持つデコレータ: 結果の状態は、その本体の文の状態。包んだ関数の呼び出しの状態は、元の状態。`throws` の節の例外のうち、ここで足したものだけが、節の状態",
            || {
                let decls = "  decorator fn before(next: fn) { mark(); next(); }\n  decorator fn after(next: fn) { next(); mark(); }\n  decorator fn guard(next: fn): throws X5 prevents effects { next(); }\n  @before fn b(): void { leafB(); }\n  @after fn c(m: M): void { add(m); leafB(); }\n  @guard fn g(m: M): void { add(m); leafB(); }\n  @guard fn own(): void throws X5 keeps effects effects mark;\n  decorator fn split(next: fn): throws X4 prevents effects throws X5 keeps effects { next(); }\n  @split fn s(m: M): void { add(m); }";
                let others = "";
                assert_eq!(states(decls, others, "a.b"), pair("a.X2/a.mark=kept", "a.mark=kept"), "a.b");
                assert_eq!(states(decls, others, "a.c"), pair("a.X2/a.add=kept a.X2/a.mark=prevented", "a.add=kept a.mark=kept"), "a.c");
                assert_eq!(states(decls, others, "a.g"), pair("a.X2/a.add=kept a.X5/a.add=prevented", "a.add=kept"), "a.g");
                assert_eq!(states(decls, others, "a.own"), pair("a.X5/a.mark=kept", "a.mark=kept"), "a.own");
                assert_eq!(states(decls, others, "a.s"), pair("a.X4/a.add=prevented a.X5/a.add=kept", "a.add=kept"), "a.s");
            },
        );
    t.case(
            "本体を持たないデコレータの `catches`: `recovers` と `ignores` は、除く例外との組が `kept` でない効果の、成功の状態を、`unknown`。`halts` は、足した効果の組と、成功の状態が、`prevented`。続けて、効果の投げる例外（効果を、ここで足さなければ、どの効果も、ほかの効果）",
            || {
                let decls = "  decorator fn recover(): catches X2 recovers;\n  decorator fn ignore(): catches X2 ignores;\n  decorator fn halting(): catches X2 halts note;\n  @recover fn r(m: M): void { add(m); leafB(); log(m); }\n  @ignore fn i(m: M): void { add(m); leafB(); log(m); }\n  @halting fn h(m: M): void { add(m); leafB(); }\n  @halting fn h2(): void { note(); leafB(); }\n  @halting fn h3(m: M): void throws X1 { add(m); leafB(); }\n  @halting fn h4(m: M): void { leafB(); add(m); }\n  @recover fn ru(m: M): void { leafB(); add(m); leafB(); }";
                let others = "";
                assert_eq!(states(decls, others, "a.r"), pair("", "a.add=kept a.log=unknown"), "a.r");
                assert_eq!(states(decls, others, "a.i"), pair("", "a.add=kept a.log=unknown"), "a.i");
                assert_eq!(states(decls, others, "a.h"), pair("a.X3/a.add=unknown a.X3/a.note=prevented", "a.add=kept a.note=prevented"), "a.h");
                assert_eq!(states(decls, others, "a.h2"), pair("a.X3/a.note=unknown", "a.note=kept"), "a.h2");
                assert_eq!(states(decls, others, "a.h3"), pair("a.X1/a.add=unknown a.X1/a.note=prevented a.X3/a.add=unknown a.X3/a.note=prevented", "a.add=kept a.note=prevented"), "a.h3");
                assert_eq!(states(decls, others, "a.h4"), pair("a.X3/a.add=unknown a.X3/a.note=prevented", "a.add=kept a.note=prevented"), "a.h4");
                assert_eq!(states(decls, others, "a.ru"), pair("", "a.add=unknown"), "a.ru");
            },
        );
    t.case(
            "節を足す（本体を持たないデコレータの `throws` と、外から見るときの `outer throws`）: 節の例外と、今の効果の組を、その節一つの、節の状態にする。前からある例外は、状態が違えば、`unknown`。`$param:名前` は、適用の引数の値の名前",
            || {
                let decls = "  decorator fn limited(): throws X5 prevents effects;\n  decorator fn twice(): throws X5 prevents effects throws X5 keeps effects;\n  decorator fn turn(x: any exception): throws x keeps effects;\n  decorator fn parted(): throws X4 prevents effects throws X5 keeps effects;\n  @parted fn pt(m: M): void { add(m); }\n  decorator fn gate(): outer throws X4 prevents effects;\n  decorator fn inside(next: fn): outer throws X4 keeps effects { next(); }\n  @limited fn l(m: M): void { add(m); leafB(); }\n  @limited fn differs(m: M): void throws X5 keeps effects { add(m); }\n  @limited fn agrees(m: M): void throws X5 prevents effects { add(m); }\n  @twice fn t(m: M): void { add(m); }\n  @turn(X1) fn p(m: M): void { add(m); }\n  @gate export fn open(): void { mark(); leafB(); }\n  @inside export fn held(): void { mark(); leafB(); }\n  fn near(): void { open(); held(); }";
                let others = "  fn far(): void { a.open(); }\n  fn farther(): void { a.held(); }";
                assert_eq!(states(decls, others, "a.l"), pair("a.X2/a.add=kept a.X5/a.add=prevented", "a.add=kept"), "a.l");
                assert_eq!(states(decls, others, "a.differs"), pair("a.X5/a.add=unknown", "a.add=kept"), "a.differs");
                assert_eq!(states(decls, others, "a.agrees"), pair("a.X5/a.add=prevented", "a.add=kept"), "a.agrees");
                assert_eq!(states(decls, others, "a.t"), pair("a.X5/a.add=unknown", "a.add=kept"), "a.t");
                assert_eq!(states(decls, others, "a.p"), pair("a.X1/a.add=kept", "a.add=kept"), "a.p");
                assert_eq!(states(decls, others, "a.pt"), pair("a.X4/a.add=prevented a.X5/a.add=kept", "a.add=kept"), "a.pt");
                assert_eq!(states(decls, others, "a.open"), pair("a.X2/a.mark=kept", "a.mark=kept"), "a.open");
                assert_eq!(states(decls, others, "a.near"), pair("a.X2/a.mark=kept", "a.mark=kept"), "a.near");
                assert_eq!(states(decls, others, "b.far"), pair("a.X2/a.mark=kept a.X4/a.mark=prevented", "a.mark=kept"), "b.far");
                assert_eq!(states(decls, others, "b.farther"), pair("a.X2/a.mark=kept a.X4/a.mark=kept", "a.mark=kept"), "b.farther");
            },
        );
    t.case(
            "循環の op: 中身と、本体を持つデコレータの置き換えを飛ばす。節の状態と、デコレータの `throws` の節の状態は、決まる。運ばれた呼び出しのうち、相手が循環の op のものを、飛ばす",
            || {
                let decls = "  decorator fn guard(next: fn): throws X5 prevents effects { next(); mark(); }\n  @guard fn ping(): void throws X1 keeps effects effects note calls pong;\n  fn pong(): void { ping(); }\n  decorator fn toMe(): implicit calls me, both;\n  @toMe fn me(): void throws X5 keeps effects effects note;";
                let others = "";
                assert_eq!(states(decls, others, "a.ping"), pair("a.X1/a.note=kept a.X5/a.note=prevented", "a.note=kept"), "a.ping");
                assert_eq!(states(decls, others, "a.me"), pair("a.X5/a.note=kept a.X5/a.mark=unknown a.X2/a.note=unknown a.X2/a.mark=unknown", "a.note=kept a.mark=unknown"), "a.me");
            },
        );
    t.case(
            "同じ名前の op: 後ろの宣言は、その宣言の中身から",
            || {
                let content = format!("namespace a {{\n{A}\n  fn twin(m: M): void {{ add(m); leafB(); }}\n  fn twin(m: M): void {{ leafB(); add(m); }}\n}}\n");
                let pairs = [pair("a.X2/a.add=kept", "a.add=kept"), pair("a.X2/a.add=prevented", "a.add=kept")];
                assert_eq!(states_of(&ir(&content), "a", "a.twin"), pairs);
            },
        );
}
