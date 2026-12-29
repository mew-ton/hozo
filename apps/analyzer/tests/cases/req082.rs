//! `Requirement.ANALYZER_REQ82` のケース。

use super::*;

pub(super) fn analyzer_req82(t: &mut Suite) {
    t.case(
            "配線の本体の `val` の型の式の、宣言の先を辿る名前と、`on` の後ろのケースも、同じ",
            || {
                assert_diagnostics(
                    "model M { id: string; }\nclassify K of M { A; B; }\nunion U { X: M; Y: string; }\nfn f() {\n  val q: M.id;\n  val r: M on K.Q;\n  val t: U.X;\n  val v: M on K.A;\n}\n",
                    &[spans(REACH, 5, 12, 2), spans(REACH, 6, 17, 1), at(REJECTED, "U.X")],
                );
            },
        );
    t.case(
            "型の式、節、`extends` の先、名前だけの union のメンバー、デコレータの適用: 辿れない要素は RES_REQ3（位置は、辿れない、最初の要素。二つ目から後ろの要素は、辿れない）。辿れる要素一つは RES_REQ4（位置は、名前の全体）",
            || {
                assert_eq!(
                    marked("namespace o {\n  model P { id: string; }\n  state os: list<P>;\n  classify OPhase of os { Idle; Busy; }\n  fn og(): void;\n}\nnamespace a {\n  model M { x: string; }\n  scalar S extends string;\n  exception E;\n  union V { Ready: M; }\n  state s: list<M>;\n  classify C of M { A; B; }\n  classify Stock of s { None; Some; }\n  classify Failure of any exception { Soft: any exception as E; Rest: any exception as else; }\n  fn plain(): void;\n  fn t1(): S.foo;\n  fn t2(): M.x;\n  fn t3(): V.Ready;\n  fn t4(): E.x;\n  fn t5(): s.post;\n  fn t6(): C.A;\n  fn t7(): o.P.id;\n  fn t8(): M.x.y;\n  fn t9(): V.Ready.x;\n  fn t10(): V.Nope;\n  fn k1(): void reads M.x { }\n  fn k2(): void reads s.post { }\n  fn k3(): void throws E.x;\n  model X extends M.x { }\n  union W { E.x; }\n  @M.x\n  fn k4(): void;\n}\n"),
                    marks(&[("RES_REQ3", "foo"), ("RES_REQ3", "x"), ("RES_REQ4", "V.Ready"), ("RES_REQ3", "x"), ("RES_REQ4", "s.post"), ("RES_REQ4", "C.A"), ("RES_REQ3", "id"), ("RES_REQ3", "x"), ("RES_REQ3", "x"), ("RES_REQ3", "Nope"), ("RES_REQ3", "x"), ("RES_REQ4", "s.post"), ("RES_REQ3", "x"), ("RES_REQ3", "x"), ("RES_REQ3", "x"), ("RES_REQ3", "x")])
                );
            },
        );
    t.case(
            "`on` の後ろのケース: 値か op を対象にした classify のケースは、診断にしない。classify にないケースと、ケースの先は RES_REQ3。状態の分類、例外の分類、union のアームは RES_REQ4",
            || {
                assert_eq!(
                    marked("namespace o {\n  model P { id: string; }\n  state os: list<P>;\n  classify OPhase of os { Idle; Busy; }\n  fn og(): void;\n}\nnamespace a {\n  model M { x: string; }\n  scalar S extends string;\n  exception E;\n  union V { Ready: M; }\n  state s: list<M>;\n  classify C of M { A; B; }\n  classify Stock of s { None; Some; }\n  classify Failure of any exception { Soft: any exception as E; Rest: any exception as else; }\n  fn plain(): void;\n  fn n0(m: M on C.A | C.B): void;\n  fn n1(m: M on C.Z): void;\n  fn n2(m: M on V.Ready): void;\n  fn n3(m: M on Stock.Some): void;\n  fn n4(m: M on Failure.Soft): void;\n  fn n5(m: M on M.x): void;\n  fn n6(m: M on C.A.B): void;\n  fn n7(m: M on Stock.Zzz): void;\n  fn n8(m: M on C.A | C.Z): void;\n}\n"),
                    marks(&[("RES_REQ3", "Z"), ("RES_REQ4", "V.Ready"), ("RES_REQ4", "Stock.Some"), ("RES_REQ4", "Failure.Soft"), ("RES_REQ3", "x"), ("RES_REQ3", "B"), ("RES_REQ3", "Zzz"), ("RES_REQ3", "Z")])
                );
            },
        );
    t.case(
            "効果の宛先 `effects S.op`: 別の名前空間の state は RES_REQ5（位置は、宣言の部分）。同じ名前空間の state は、診断にしない。state でない宣言の先は RES_REQ3。op の `effects` の節の state は、別の名前空間でも、診断にしない",
            || {
                assert_eq!(
                    marked("namespace o {\n  model P { id: string; }\n  state os: list<P>;\n  classify OPhase of os { Idle; Busy; }\n  fn og(): void;\n}\nnamespace a {\n  model M { x: string; }\n  scalar S extends string;\n  exception E;\n  union V { Ready: M; }\n  state s: list<M>;\n  classify C of M { A; B; }\n  classify Stock of s { None; Some; }\n  classify Failure of any exception { Soft: any exception as E; Rest: any exception as else; }\n  fn plain(): void;\n  effect fn e0(): effects s.post;\n  effect fn e1(): effects o.os.post;\n  effect fn e2(): effects M.put;\n  effect fn e3(): effects plain.post;\n  fn k1(): void effects s.post { e0(); }\n  fn k2(): void effects o.os.post { e0(); }\n  fn k3(): void effects M.put { e0(); }\n}\n"),
                    marks(&[("RES_REQ5", "o.os"), ("RES_REQ3", "put"), ("RES_REQ3", "post"), ("RES_REQ3", "put")])
                );
            },
        );
    t.case(
            "遷移の宛先 `effects X as A -> B`: 別の名前空間の state と、状態の分類は RES_REQ5（位置は、その名前）。同じ名前空間のものは、診断にしない。state の先は RES_REQ3",
            || {
                assert_eq!(
                    marked("namespace o {\n  model P { id: string; }\n  state os: list<P>;\n  classify OPhase of os { Idle; Busy; }\n  fn og(): void;\n}\nnamespace a {\n  model M { x: string; }\n  scalar S extends string;\n  exception E;\n  union V { Ready: M; }\n  state s: list<M>;\n  classify C of M { A; B; }\n  classify Stock of s { None; Some; }\n  classify Failure of any exception { Soft: any exception as E; Rest: any exception as else; }\n  fn plain(): void;\n  effect fn r0(): effects Stock as None -> Some;\n  effect fn r1(): effects s as Empty -> HasItems;\n  effect fn r2(): effects o.os as Empty -> HasItems;\n  effect fn r3(): effects o.OPhase as Idle -> Busy;\n  effect fn r4(): effects s.x as A -> B;\n}\n"),
                    marks(&[("RES_REQ5", "o.os"), ("RES_REQ5", "o.OPhase"), ("RES_REQ3", "x")])
                );
            },
        );
    t.case(
            "op の `calls` の節: 同じ名前空間の state の操作は、診断にしない。別の名前空間の state の操作は RES_REQ5（位置は、名前の全体）。辿れない要素は RES_REQ3。ケースとアームは RES_REQ4。`implicit calls` の節の state の操作は RES_REQ4",
            || {
                assert_eq!(
                    marked("namespace o {\n  model P { id: string; }\n  state os: list<P>;\n  classify OPhase of os { Idle; Busy; }\n  fn og(): void;\n}\nnamespace a {\n  model M { x: string; }\n  scalar S extends string;\n  exception E;\n  union V { Ready: M; }\n  state s: list<M>;\n  classify C of M { A; B; }\n  classify Stock of s { None; Some; }\n  classify Failure of any exception { Soft: any exception as E; Rest: any exception as else; }\n  fn plain(): void;\n  fn c0(): calls s.post, o.og;\n  fn c1(): calls o.os.post;\n  fn c2(): calls s.patch;\n  fn c3(): calls plain.x;\n  fn c4(): calls C.A, V.Ready;\n  decorator fn d1(): implicit calls s.post;\n}\n"),
                    marks(&[("RES_REQ5", "o.os.post"), ("RES_REQ3", "patch"), ("RES_REQ3", "x"), ("RES_REQ4", "C.A"), ("RES_REQ4", "V.Ready"), ("RES_REQ4", "s.post")])
                );
            },
        );
    t.case(
            "行の遷移の `as` の後ろの名前: classify の先の要素一つは、対象を問わず、その classify のケースでなくても、RES_REQ3 にも RES_REQ4 にもしない（STATE_REQ7 は、行の分類とケースの診断）。残りが、二つ以上なら RES_REQ3（位置は、辿れない、最初の要素: `C.A.B` の `B`、`C.Z.B` の `Z`）。classify でない宣言の、辿れない要素は RES_REQ3、辿れる要素は RES_REQ4",
            || {
                assert_eq!(
                    marked("namespace o {\n  model P { id: string; }\n  state os: list<P>;\n  classify OPhase of os { Idle; Busy; }\n  fn og(): void;\n}\nnamespace a {\n  model M { x: string; }\n  scalar S extends string;\n  exception E;\n  union V { Ready: M; }\n  state s: list<M>;\n  classify C of M { A; B; }\n  classify Stock of s { None; Some; }\n  classify Failure of any exception { Soft: any exception as E; Rest: any exception as else; }\n  fn plain(): void;\n  effect fn w1(m: M): effects s.post as C.A;\n  effect fn w2(m: M): effects s.post as Stock.Some;\n  effect fn w3(m: M): effects s.post as Failure.Soft;\n  effect fn w4(m: M): effects s.post as else;\n  effect fn w5(m: M): effects s.post as C.Z;\n  effect fn w9(m: M): effects s.post as C.Z.B;\n  effect fn w6(m: M): effects s.post as M.x;\n  effect fn w7(m: M): effects s.post as V.Ready;\n  effect fn w8(m: M): effects s.post as C.A.B;\n}\n"),
                    marks(&[("RES_REQ3", "Z"), ("RES_REQ3", "x"), ("RES_REQ4", "V.Ready"), ("RES_REQ3", "B"), ("STATE_REQ7", "Stock"), ("STATE_REQ7", "Failure"), ("STATE_REQ7", "Z")])
                );
            },
        );
    t.case(
            "宣言の部分が、頭に誤りのある宣言を指す名前は、診断にしない",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  classify Broken M { A; }\n  fn Odd(: void;\n  fn f(m: M on Broken.A): Broken.A;\n  fn g(): calls Odd.x;\n  effect fn e(): effects Odd.post;\n}\n")
                        .into_iter()
                        .filter(|(code, _)| code.starts_with("RES_"))
                        .collect::<Vec<_>>(),
                    marks(&[])
                );
            },
        );
    t.case(
            "名前空間の名前でもある、先頭の要素一つは、宣言の部分に、しない: 同じ名前の model の先を辿る RES_REQ3 に、ならない",
            || {
                assert_eq!(
                    marked("namespace c {\n  model T { id: string; }\n}\nnamespace a {\n  model c { id: string; }\n  fn f(): c.T;\n  fn g(): c.T.id;\n  fn h(): c.id;\n}\n"),
                    marks(&[("RES_REQ1", "c.id"), ("RES_REQ3", "id")])
                );
            },
        );
    t.case(
        "語彙のファイルに書いた名前も、診断にする",
        || {
            assert_with(
                &[],
                &[(
                    HTTP,
                    "namespace http {\n  model M { id: string; }\n  fn f(): M.id;\n}\n",
                )],
                &[in_file(spans(REACH, 3, 13, 2), HTTP)],
            );
        },
    );
    t.case(
            "見ない位置の名前は、診断にしない: `any effect on` の後ろ、デコレータの宣言の引数の型。その位置の型の式の、`on` の後ろのケースは、見る",
            || {
                assert_eq!(
                    marked("namespace a {\n  model M { id: string; }\n  state s: list<M>;\n  classify C of M { A; B; }\n  decorator fn d1(e: any effect on s.put);\n  decorator fn d2(m: M.id);\n  decorator fn d3(m: M on C.Z);\n}\n"),
                    marks(&[("RES_REQ3", "Z")])
                );
            },
        );
    t.case(
            "辿れる要素は、宣言の部分が指す宣言（同じ名前の宣言のうち、先頭に書いたもの）の、アームと、ケース: 名前だけのメンバーと、後ろに書いた宣言のものは、辿れない",
            || {
                let found = marked("namespace a {\n  model M { id: string; }\n  exception E;\n  union V { Ready: M; E; }\n  union V { Late: M; }\n  classify C of M { A; }\n  classify C of M { Z; }\n  fn f(a: V.E, b: V.Late, c: M on C.Z, d: M on C.A): void;\n}\n");
                let reached: Vec<_> = found
                    .into_iter()
                    .filter(|(code, _)| code == REACH)
                    .collect();
                assert_eq!(
                    reached,
                    marks(&[("RES_REQ3", "E"), ("RES_REQ3", "Late"), ("RES_REQ3", "Z")])
                );
            },
        );
    t.case(
        "仕様と語彙に、同じ名前の宣言があれば、辿れる要素は、仕様の宣言のもの",
        || {
            let found = parse_with(
                &[(
                    PATH,
                    "classify C of M { A; }\nmodel M { id: string; }\nfn f(m: M on C.Z): void;\n",
                )],
                &[(HTTP, "classify C of M { Z; }\n")],
            );
            let reached: Vec<_> = found.into_iter().filter(|d| d.code == REACH).collect();
            assert_matches("", reached, &[spans(REACH, 3, 16, 1)]);
        },
    );
    t.case(
            "ファイルの直下の state は、名前空間の中から見て、別の名前空間のもの",
            || {
                assert_eq!(
                    marked("state rows: list<string>;\neffect fn top(): effects rows.post;\nnamespace b {\n  effect fn e(): effects rows.post;\n  fn c(): calls rows.post;\n}\n"),
                    marks(&[("RES_REQ5", "rows"), ("RES_REQ5", "rows.post")])
                );
            },
        );
    t.case(
            "診断にしない名前: 効果の戻り値、型の式を二つ以上書いた classify の対象、ケースの `as` の前、scalar の `extends` の先の、形の中、アームと混ざった union の、名前だけのメンバー",
            || {
                let found = marked("namespace a {\n  model M { id: string; }\n  exception E;\n  state s: list<M>;\n  effect fn e(): M.id effects s.post;\n  classify K of M.id, s { A; }\n  classify L of M { A: M.id as M; }\n  scalar S extends M.id[];\n  union W { Ready: M; E.x; }\n}\n");
                let named: Vec<_> = found
                    .into_iter()
                    .filter(|(code, _)| code.starts_with("RES_"))
                    .collect();
                assert_eq!(named, marks(&[]));
            },
        );
}
