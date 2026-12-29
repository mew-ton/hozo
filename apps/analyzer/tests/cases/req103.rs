//! `Requirement.ANALYZER_REQ103` のケース。

use super::*;

pub(super) fn analyzer_req103(t: &mut Suite) {
    const TYPES: &str = "namespace b {\n  export model M { id: string; }\n  export model N { id: string; }\n  export exception E(m: N);\n  export exception Gone;\n}\n";
    t.case(
            "型の宣言は、型が指す、別の名前空間の宣言を数える: 例外は、例外ペイロードの model も。並びと、ない値の型は、中を辿る。最初に出た順で、一度だけ。同じ名前空間の宣言は、数えない",
            || {
                let own = "namespace a {\n  model Own { id: string; }\n  model Box { n: b.N[]; own: Own; m: b.M?; again: b.N; text: string; }\n  model Table { [key: string]: b.M; }\n  union Either { Left: b.M; Right: Own; }\n  exception Failed(m: b.M, n: b.N);\n  exception Shaped(n: b.N): b.M {\n    return { id: \"x\" };\n  }\n  exception Local(id: string): Own {\n    return { id: id };\n  }\n  exception Twice(m: b.M): b.M {\n    return { id: \"x\" };\n  }\n  state items: list<b.N>;\n  read fn all(m: b.M): b.N[] reads items;\n  classify Sized of b.M { Small; Large; }\n}\n";
                let program = clean_ir(&format!("{own}{TYPES}"));
                let both = used(&[("b.N", "b"), ("b.M", "b")]);
                assert_eq!(uses_of(&program, "a.Box"), both);
                assert_eq!(uses_of(&program, "a.Table"), used(&[("b.M", "b")]));
                assert_eq!(uses_of(&program, "a.Either"), used(&[("b.M", "b")]));
                assert_eq!(uses_of(&program, "a.Failed"), used(&[("b.M", "b"), ("b.N", "b")]));
                assert_eq!(uses_of(&program, "a.Shaped"), used(&[("b.N", "b"), ("b.M", "b")]));
                assert_eq!(uses_of(&program, "a.Local"), used(&[]));
                assert_eq!(uses_of(&program, "a.Twice"), used(&[("b.M", "b")]));
                assert_eq!(uses_of(&program, "a.items"), used(&[("b.N", "b")]));
                assert_eq!(uses_of(&program, "a.all"), used(&[("b.M", "b"), ("b.N", "b")]));
                assert_eq!(uses_of(&program, "a.Sized"), used(&[("b.M", "b")]));
                assert_eq!(uses_of(&program, "a.Own"), used(&[]));
                assert_eq!(uses_of(&program, "b.E"), used(&[]));
            },
        );
    t.case(
            "指した宣言の中は、辿らない。子の名前空間も、別の名前空間。グローバルの名前空間の宣言の名前空間は、空",
            || {
                let own = "model Top { id: string; }\nnamespace a {\n  model Outer { inner: a.deep.Inner; top: Top; }\n}\nnamespace a.deep {\n  export model Inner { m: b.M; }\n}\n";
                let program = clean_ir(&format!("{own}{TYPES}"));
                assert_eq!(
                    uses_of(&program, "a.Outer"),
                    used(&[("a.deep.Inner", "a.deep"), ("Top", "")])
                );
                assert_eq!(uses_of(&program, "a.deep.Inner"), used(&[("b.M", "b")]));
            },
        );
    t.case(
            "scalar は、元の型。分類は、ケースの as の型も。effect は、引数の型と、投げる例外",
            || {
                let own = "namespace a {\n  scalar Id extends c.Code;\n  classify Which of c.Shape {\n    IsDot: c.Shape as b.M;\n    Rest: c.Shape as else;\n  }\n  state rows: list<b.N>;\n  effect fn add(n: b.N): throws b.Gone effects rows.post;\n}\nnamespace c {\n  export scalar Code extends string;\n  export union Shape { Dot: b.M; Line: b.N; }\n}\n";
                let program = clean_ir(&format!("{own}{TYPES}"));
                assert_eq!(uses_of(&program, "a.Id"), used(&[("c.Code", "c")]));
                assert_eq!(
                    uses_of(&program, "a.Which"),
                    used(&[("c.Shape", "c"), ("b.M", "b"), ("b.N", "b")])
                );
                assert_eq!(
                    uses_of(&program, "a.add"),
                    used(&[("b.N", "b"), ("b.Gone", "b")])
                );
            },
        );
    t.case(
            "op は、引数の型、戻り値の型、デコレータを合わせた後の例外。配線は、呼ぶ op の引数の型と戻り値の型、match に使う、述語で決まる分類も",
            || {
                let own = "namespace a {\n  fn leaf(m: b.M): b.N throws b.Gone;\n  fn f(x: string): string {\n    return match (x by c.Kind) {\n      A => c.g(x);\n      else => c.plain();\n    };\n  }\n  fn h(x: string) {\n    c.take(x);\n  }\n}\nnamespace c {\n  export classify Kind of string { A; Other; }\n  export fn g(x: string): string throws b.E;\n  export fn plain(): string;\n  export fn take(x: string, n: b.N?);\n}\n";
                let program = clean_ir(&format!("{own}{TYPES}"));
                assert_eq!(
                    uses_of(&program, "a.leaf"),
                    used(&[("b.M", "b"), ("b.N", "b"), ("b.Gone", "b")])
                );
                assert_eq!(uses_of(&program, "a.f"), used(&[("b.E", "b"), ("c.Kind", "c"), ("b.N", "b")]));
                assert_eq!(uses_of(&program, "a.h"), used(&[("b.N", "b")]));
            },
        );
    t.case(
            "配線は、最後に、指した型と例外の中の型を、その先まで辿って数える。同じ名前空間の型の中も。本体のない op は、辿らない",
            || {
                let own = "namespace a {\n  model Own { ms: d.In[]; }\n  model Two { table: d.Table; pick: d.Pick?; }\n  fn leaf(own: Own);\n  fn wired(own: Own) {\n    leaf(own);\n  }\n  fn both(two: Two) {\n    d.risky();\n  }\n}\nnamespace d {\n  export model In { m: b.M; more: In?; }\n  export model Table { [key: string]: b.N; }\n  export union Pick { Id: Code; Whole: b.M; }\n  export scalar Code extends Root;\n  export scalar Root extends string;\n  export model Shape { note: string; }\n  export exception Broken(note: string): Shape {\n    return { note: note };\n  }\n  export fn risky(): throws Broken;\n}\n";
                let program = clean_ir(&format!("{own}{TYPES}"));
                assert_eq!(uses_of(&program, "a.leaf"), used(&[]));
                assert_eq!(uses_of(&program, "a.wired"), used(&[("d.In", "d"), ("b.M", "b")]));
                assert_eq!(
                    uses_of(&program, "a.both"),
                    used(&[
                        ("d.Broken", "d"),
                        ("d.Table", "d"),
                        ("d.Pick", "d"),
                        ("d.Shape", "d"),
                        ("b.N", "b"),
                        ("d.Code", "d"),
                        ("b.M", "b"),
                        ("d.Root", "d"),
                    ])
                );
            },
        );
    t.case(
            "配線は、val の型、throw が名指す例外と、その引数の型、例外の分類で分ける match の、アームが受けるケースの例外も、数える",
            || {
                let own = "namespace a {\n  exception Local;\n  classify Kind of string { Bad; Fine; }\n  classify Failure of any exception {\n    Known: any exception as b.Gone;\n    Typed: any exception as b.E;\n    Mine: any exception as Local;\n    Other: any exception as else;\n  }\n  fn keep(x: string);\n  fn thrown(x: string) {\n    try {\n      match (x by Kind) {\n        Bad => throw c.Refused(x);\n        else => none;\n      };\n      c.risky(x);\n    } catch (e) {\n      match (e by Failure) {\n        Typed, Known => none;\n        else => none;\n      };\n    }\n    match (x by c.Size) {\n      Small => none;\n      else => none;\n    }\n  }\n  fn last(x: string) {\n    try {\n      c.risky(x);\n    } catch (e) {\n      throw c.Refused(x);\n    }\n  }\n  fn again(x: string) {\n    try {\n      c.risky(x);\n    } catch (e) {\n      throw e;\n    }\n  }\n  fn caught(x: string) {\n    try {\n      c.risky(x);\n    } catch (e) {\n      match (e by Failure) {\n        Typed => none;\n        Mine => none;\n        else => none;\n      };\n    }\n  }\n  fn typed(x: string) {\n    val m: b.M = { id: x };\n    keep(m.id);\n  }\n}\nnamespace c {\n  export classify Size of string { Small; Large; }\n  export exception Refused(id: string, m: b.M?);\n  export fn risky(x: string, n: b.N?): throws b.Gone;\n}\n";
                let program = clean_ir(&format!("{own}{TYPES}"));
                let found = |op: &str| uses_of(&program, op);
                // 本体の文から（throw、呼ぶ op）、その後に、match から（一つのアームの中は、分類の宣言の順）
                assert_eq!(
                    found("a.thrown"),
                    used(&[("c.Refused", "c"), ("b.M", "b"), ("b.N", "b"), ("b.Gone", "b"), ("b.E", "b"), ("c.Size", "c")])
                );
                assert_eq!(found("a.last"), used(&[("c.Refused", "c"), ("b.N", "b"), ("b.M", "b")]));
                // 受けた例外の投げ直しは、例外を名指さない
                assert_eq!(found("a.again"), used(&[("b.Gone", "b"), ("b.N", "b")]));
                // アームを書いた順。else のアームは、残りのケースを受ける
                assert_eq!(found("a.caught"), used(&[("b.N", "b"), ("b.E", "b"), ("b.Gone", "b")]));
                assert_eq!(found("a.typed"), used(&[("b.M", "b")]));
            },
        );
    t.case(
            "for、try、catch の中の呼び出しと、値を返す match のブロックのアームの中の match も、数える",
            || {
                let own = "namespace a {\n  fn f(xs: string[], x: string): string {\n    for (val each of xs) {\n      c.take(each);\n    }\n    try {\n      c.risky();\n    } catch (e) {\n      c.log(x);\n    }\n    return match (x by c.Kind) {\n      A => {\n        val y = match (x by c.Size) {\n          Small => c.small();\n          else => x;\n        };\n        return y;\n      };\n      else => x;\n    };\n  }\n}\nnamespace c {\n  export classify Kind of string { A; Other; }\n  export classify Size of string { Small; Large; }\n  export fn take(x: string): b.M?;\n  export fn risky(): throws b.Gone;\n  export fn log(x: string, n: b.N?);\n  export fn small(): string;\n}\n";
                let program = clean_ir(&format!("{own}{TYPES}"));
                assert_eq!(
                    uses_of(&program, "a.f"),
                    used(&[("b.M", "b"), ("b.N", "b"), ("c.Kind", "c"), ("c.Size", "c")])
                );
            },
        );
    t.case(
            "数えないもの: デコレータの適用と、その引数。別の名前空間の op そのもの。型で決まる分類。宣言のない名前",
            || {
                let own = "namespace a {\n  @c.mark(b.Gone)\n  fn f() {\n    c.g();\n  }\n  fn h(x: string?): string {\n    return match (x by c.Present) {\n      Some => keep(x);\n      else => keep(\"none\");\n    };\n  }\n  fn keep(x: string): string;\n  model Lost { m: b.Nothing; }\n}\nnamespace c {\n  decorator fn mark(e: any exception);\n  export fn g();\n  export classify Present of string? {\n    Some: string? as string;\n    Other: string? as else;\n  }\n}\n";
                let program = ir(&format!("{own}{TYPES}"));
                assert_eq!(uses_of(&program, "a.f"), used(&[]));
                assert_eq!(uses_of(&program, "a.h"), used(&[]));
                assert_eq!(uses_of(&program, "a.Lost"), used(&[]));
            },
        );
    t.case(
            "絞り込み型の、述語で決まる分類は、effect の引数の型と、葉の op の戻り値の型にあれば、数える。状態を対象にする分類と、配線の op の戻り値の型は、数えない",
            || {
                let own = "namespace a {\n  model Order { id: string; }\n  state orders: list<Order>;\n  effect fn keep(order: Order on c.Paid.Yes): effects orders.post;\n  fn pick(id: string): Order on c.Paid.Yes;\n  fn wired(id: string): Order on c.Paid.Yes {\n    return pick(id);\n  }\n  fn plain(order: Order on c.Paid.Yes);\n}\nnamespace c {\n  export classify Paid of a.Order { Yes; No; }\n}\n";
                let program = clean_ir(own);
                assert_eq!(uses_of(&program, "a.keep"), used(&[("c.Paid", "c")]));
                assert_eq!(uses_of(&program, "a.pick"), used(&[("c.Paid", "c")]));
                assert_eq!(uses_of(&program, "a.wired"), used(&[]));
                assert_eq!(uses_of(&program, "a.plain"), used(&[]));
            },
        );
    t.case(
            "match のアームが、じかに呼ぶ op、ブロックのアームの中の文と、返す式、try の本体、disjoint のアームの、呼ぶ op の型も、数える",
            || {
                let own = "namespace a {\n  fn direct(x: string): string {\n    return match (x by Kind) {\n      A => c.one(x);\n      else => x;\n    };\n  }\n  fn block(x: string) {\n    match (x by Kind) {\n      A => { c.two(x); c.three(x); };\n      else => none;\n    }\n  }\n  fn tried(x: string) {\n    try {\n      c.two(x);\n    } catch (e) {\n      keep(x);\n    }\n  }\n  fn apart(x: string) {\n    disjoint {\n      c.two(x);\n      {\n        c.three(x);\n      }\n    }\n  }\n  fn valued(x: string): string {\n    val y = match (x by Kind) {\n      A => { keep(x); return c.one(x); };\n      else => x;\n    };\n    return y;\n  }\n  fn keep(x: string);\n  classify Kind of string { A; Other; }\n}\nnamespace c {\n  export fn one(x: string, m: b.M?): string;\n  export fn two(x: string, n: b.N?): throws b.Gone;\n  export fn three(x: string, e: c.Extra?);\n  export model Extra { id: string; }\n}\n";
                let program = clean_ir(&format!("{own}{TYPES}"));
                assert_eq!(uses_of(&program, "a.direct"), used(&[("b.M", "b")]));
                assert_eq!(
                    uses_of(&program, "a.block"),
                    used(&[("b.Gone", "b"), ("b.N", "b"), ("c.Extra", "c")])
                );
                assert_eq!(uses_of(&program, "a.tried"), used(&[("b.N", "b")]));
                assert_eq!(uses_of(&program, "a.valued"), used(&[("b.M", "b")]));
                assert_eq!(
                    uses_of(&program, "a.apart"),
                    used(&[("b.Gone", "b"), ("b.N", "b"), ("c.Extra", "c")])
                );
            },
        );
    t.case(
            "絞り込み型は、中の型も数える。状態を対象にする分類は、絞り込み型にあっても、数えない",
            || {
                let own = "namespace a {\n  classify Paid of c.Order { Yes; No; }\n  fn pick(id: string): c.Order on Paid.Yes;\n  fn held(id: string): c.Order on c.Checkout.Ordered;\n}\nnamespace c {\n  export model Order { id: string; }\n  state orders: list<Order>;\n  export classify Checkout of orders { Shopping; Ordered; }\n}\n";
                let program = ir(own);
                assert_eq!(uses_of(&program, "a.pick"), used(&[("c.Order", "c")]));
                assert_eq!(uses_of(&program, "a.held"), used(&[("c.Order", "c")]));
            },
        );
    t.case(
            "match に使う分類も、状態を対象にするものは、数えない",
            || {
                let own = "namespace a {\n  fn g();\n  fn f() {\n    match (by c.Phase) { Idle => g(); Busy => none; };\n  }\n}\nnamespace c {\n  state s: list<string>;\n  classify Phase of s { Idle; Busy; }\n}\n";
                assert_eq!(uses_of(&ir(own), "a.f"), used(&[]));
            },
        );
    t.case(
            "並び: 引数、戻り値、例外、本体の文から数える分、match から数える分の順。呼ぶ op は、本体に書いた順で、ブロックのアームは、中の文の順。同じ宣言は、一度だけ",
            || {
                let own = "namespace a {\n  fn f(n: b.N, x: string): string {\n    val kept = c.keep(x);\n    val all;\n    all = c.wide(kept);\n    match (x by c.Kind) {\n      A => { c.two(x); };\n      else => c.one(x);\n    }\n    return x;\n  }\n  fn gather(xs: string[]): string[] {\n    val out;\n    for (val each of xs) {\n      out collect c.wide(each);\n    }\n    return out;\n  }\n}\nnamespace c {\n  export classify Kind of string { A; Other; }\n  export model Extra { id: string; }\n  export model Wide { id: string; }\n  export fn keep(x: string, e: Extra?): string;\n  export fn one(x: string, m: b.M?);\n  export fn two(x: string, n: b.N?, m: b.M?): throws b.Gone;\n  export fn wide(x: string, w: Wide?): string;\n}\n";
                let program = clean_ir(&format!("{own}{TYPES}"));
                assert_eq!(
                    uses_of(&program, "a.f"),
                    used(&[("b.N", "b"), ("b.Gone", "b"), ("c.Extra", "c"), ("c.Wide", "c"), ("b.M", "b"), ("c.Kind", "c")])
                );
                assert_eq!(uses_of(&program, "a.gather"), used(&[("c.Wide", "c")]));
            },
        );
    t.case(
            "文の match、for、try、catch、disjoint の中の match の分類も、数える",
            || {
                let own = "namespace a {\n  fn f(xs: string[], x: string) {\n    match (x by c.K1) {\n      A => keep(x);\n      else => none;\n    }\n    for (val each of xs) {\n      match (each by c.K2) {\n        A => keep(each);\n        else => none;\n      }\n    }\n    try {\n      match (x by c.K3) {\n        A => risky(x);\n        else => none;\n      }\n    } catch (e) {\n      match (x by c.K4) {\n        A => keep(x);\n        else => none;\n      }\n    }\n    disjoint {\n      keep(x);\n      {\n        match (x by c.K5) {\n          A => other(x);\n          else => none;\n        }\n      }\n    }\n  }\n  fn keep(x: string);\n  fn other(x: string);\n  fn risky(x: string): throws b.Gone;\n}\nnamespace c {\n  export classify K1 of string { A; Other; }\n  export classify K2 of string { A; Other; }\n  export classify K3 of string { A; Other; }\n  export classify K4 of string { A; Other; }\n  export classify K5 of string { A; Other; }\n}\n";
                let program = clean_ir(&format!("{own}{TYPES}"));
                assert_eq!(
                    uses_of(&program, "a.f"),
                    used(&[("c.K1", "c"), ("c.K2", "c"), ("c.K3", "c"), ("c.K4", "c"), ("c.K5", "c")])
                );
            },
        );
    t.case(
            "インデックスのキーの型、op を対象にする分類の、ケースの as の型も、数える。配線が呼ぶ、別の名前空間の read と effect の型と、絞り込み型の、型で決まる分類は、数えない",
            || {
                let own = "namespace a {\n  model Table { [key: c.Key]: string; }\n  fn find(id: string): c.Whole?;\n  classify Hit of find { Found: find as c.Whole; Missing: find as else; }\n  fn wired(x: string) {\n    c.all(x);\n    c.add(x);\n  }\n  fn typed(id: string): string? on c.Present.Some;\n}\nnamespace c {\n  export scalar Key extends string;\n  export model Whole { id: string; }\n  state rows: list<b.N>;\n  read fn all(x: string, m: b.M?): b.N[] reads rows;\n  effect fn add(x: string, n: b.N?): effects rows.post;\n  export classify Present of string? {\n    Some: string? as string;\n    Other: string? as else;\n  }\n}\n";
                let program = clean_ir(&format!("{own}{TYPES}"));
                assert_eq!(uses_of(&program, "a.Table"), used(&[("c.Key", "c")]));
                assert_eq!(uses_of(&program, "a.Hit"), used(&[("c.Whole", "c")]));
                assert_eq!(uses_of(&program, "a.wired"), used(&[]));
                assert_eq!(uses_of(&program, "a.typed"), used(&[]));
            },
        );
    t.case(
            "別のプロジェクトの宣言は、名前空間が同じでも数え、Program.projects の添字を持つ。別のプロジェクトの宣言の uses は、空",
            || {
                const OTHER: &str = "namespace a {\n  export model Shared { item: b.Item; }\n}\nnamespace b {\n  export model Item { id: string; }\n}\n";
                let own = "namespace a {\n  model Box { shared: Shared; item: b.Item; }\n}\n";
                let others: Vec<Other<'static>> = vec![("other", true, &[("other/x.hozo", OTHER)])];
                let got = analyzed_across(&[(PATH, own)], &[], &others);
                assert_eq!(got.diagnostics, vec![]);
                assert_eq!(
                    uses_of(&got.program, "a.Box"),
                    vec![
                        ("a.Shared".to_string(), "a".to_string(), Some(0)),
                        ("b.Item".to_string(), "b".to_string(), Some(0)),
                    ]
                );
                assert_eq!(uses_of(&got.program, "a.Shared"), used(&[]));
            },
        );
}
