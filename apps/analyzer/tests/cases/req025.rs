//! `Requirement.ANALYZER_REQ25` のケース。

use super::*;

pub(super) fn analyzer_req25(t: &mut Suite) {
    t.case(
            "配線の本体の `val` の型は、型の式の位置: state を指せば RES_REQ4。model は、受け付ける",
            || {
                assert_diagnostics(
                    "model M { id: string; }\nstate s: M[];\nfn f(m: M) {\n  val a: s = m;\n  val b: M = m;\n}\n",
                    &[spans(REJECTED, 4, 10, 1)],
                );
            },
        );
    t.case("型の式: model、scalar、アームを持つ union でない宣言を指す名前は、RES_REQ4", || {
            assert_diagnostics(&kinds("  model T { a: E; b: sl; c: XU; d: CV; e: op1; f: deco; g: EU; h: FU; i: rd; j: eff; }\n}\n"), &[spans(REJECTED, 16, 16, 1), spans(REJECTED, 16, 22, 2), spans(REJECTED, 16, 29, 2), spans(REJECTED, 16, 36, 2), spans(REJECTED, 16, 43, 3), spans(REJECTED, 16, 51, 4), spans(REJECTED, 16, 60, 2), spans(REJECTED, 16, 67, 2), spans(REJECTED, 16, 74, 2), spans(REJECTED, 16, 81, 3)]);
        });
    t.case(
        "型の式: model、scalar、ambient の scalar、アームを持つ union は、受け付ける",
        || {
            assert_diagnostics(
                &kinds("  model T { a: M; b: S; c: V; }\n  fn t(x: AS): AS;\n}\n"),
                &[],
            );
        },
    );
    t.case(
        "形の中と、`[]`、`?` の付いた型の式でも、位置は、名前",
        || {
            assert_diagnostics(
                &kinds("  model T { a: list<E>; b: E[]; c: E?; }\n}\n"),
                &[
                    spans(REJECTED, 16, 21, 1),
                    spans(REJECTED, 16, 28, 1),
                    spans(REJECTED, 16, 36, 1),
                ],
            );
        },
    );
    t.case("op と read の引数と戻り値、効果の引数、状態の型、union のアーム、index の値、override、例外の引数も、型の式", || {
            assert_diagnostics(&kinds("  fn t(x: E): E;\n  read fn r(x: E): E reads sl;\n  effect fn e2(x: E): effects sl.post;\n  state st: nullable<E>;\n  union W { A: E; B: { x: E; }; }\n  model I { [k: S]: E; }\n  model D extends M { override id: E; }\n  exception X(e: E);\n}\n"), &[spans(REJECTED, 16, 11, 1), spans(REJECTED, 16, 15, 1), spans(REJECTED, 17, 16, 1), spans(REJECTED, 17, 20, 1), spans(REJECTED, 18, 19, 1), spans(REJECTED, 19, 22, 1), spans(REJECTED, 20, 16, 1), spans(REJECTED, 20, 27, 1), spans(REJECTED, 21, 21, 1), spans(REJECTED, 22, 36, 1), spans(REJECTED, 23, 18, 1)]);
        });
    t.case("scalar の extends の先に、名前だけを書いたもの: scalar だけ（ambient の scalar を含む）。ambient の違いは、TYPE_REQ9", || {
            assert_diagnostics(&kinds("  scalar T1 extends M;\n  scalar T2 extends V;\n  scalar T3 extends E;\n  scalar T4 extends S;\n  scalar T5 extends AS;\n  ambient scalar T6 extends M;\n  ambient scalar T7 extends AS;\n}\n"), &[spans(REJECTED, 16, 21, 1), spans(REJECTED, 17, 21, 1), spans(REJECTED, 18, 21, 1), spans(BASE, 20, 21, 2), spans(REJECTED, 21, 29, 1)]);
        });
    t.case("model の extends の先: model だけ", || {
            assert_diagnostics(&kinds("  model T1 extends S { x: string; }\n  model T2 extends V { x: string; }\n  model T3 extends E { x: string; }\n  model T4 extends M { x: string; }\n}\n"), &[spans(REJECTED, 16, 20, 1), spans(REJECTED, 17, 20, 1), spans(REJECTED, 18, 20, 1)]);
        });
    t.case("throws の節、効果の throws、例外の分類のケースの as の先: 例外と、名前だけの union（メンバーのない union を含む）", || {
            assert_diagnostics(&kinds("  fn t1(): void throws M;\n  fn t2(): void throws sl, op1;\n  fn t3(): void throws E, XU, EU;\n  effect fn t4(): throws M effects sl.post;\n  effect fn t5(): throws E effects sl.post;\n  classify CX of any exception { Soft: any exception as M; Hard: any exception as E; Rest: any exception as else; }\n}\n"), &[spans(REJECTED, 16, 24, 1), spans(REJECTED, 17, 24, 2), spans(REJECTED, 17, 28, 3), spans(REJECTED, 19, 26, 1), spans(REJECTED, 21, 57, 1)]);
        });
    t.case("catches の例外は、例外と、名前だけの union。halts の先は、効果", || {
            assert_diagnostics(&kinds("  decorator fn c1(): catches M recovers;\n  decorator fn c2(): catches E halts E;\n  decorator fn c3(): catches E halts eff;\n  decorator fn c4(): throws M;\n}\n"), &[spans(REJECTED, 16, 30, 1), spans(REJECTED, 17, 38, 1), spans(REJECTED, 19, 29, 1)]);
        });
    t.case("effects の節: 効果と、名前だけの union", || {
            assert_diagnostics(&kinds("  fn t1(): void effects M, sl, E { }\n  fn t2(m: M): void effects eff, FU { }\n  decorator fn d1(): effects M, eff, FU;\n}\n"), &[spans(REJECTED, 16, 25, 1), spans(REJECTED, 16, 28, 2), spans(REJECTED, 16, 32, 1), spans(REJECTED, 18, 30, 1)]);
        });
    t.case("reads の節: read と、状態", || {
            assert_diagnostics(&kinds("  fn t1(): void reads M, CV, eff { }\n  fn t2(): void reads rd, sl { }\n  decorator fn d1(): reads M, sl;\n}\n"), &[spans(REJECTED, 16, 23, 1), spans(REJECTED, 16, 26, 2), spans(REJECTED, 16, 30, 3), spans(REJECTED, 18, 28, 1)]);
        });
    t.case("デコレータの適用、説明のコメントのタグ、名前付きデコレータの元: デコレータだけ", || {
            assert_diagnostics(&kinds("  @M fn t1(): void;\n  @deco fn t2(): void;\n  @E model T3 { @sl id: string; }\n  fn t4(@M x: string): void;\n  decorator t5 = M();\n  decorator t6 = deco();\n  /**\n   * 説明\n   * @a.M 文章\n   */\n  fn t7(): void;\n}\n"), &[spans(REJECTED, 16, 4, 1), spans(REJECTED, 18, 4, 1), spans(REJECTED, 18, 18, 2), spans(REJECTED, 19, 10, 1), spans(REJECTED, 20, 18, 1), spans(REJECTED, 24, 7, 3)]);
        });
    t.case("名前だけの union のメンバー: 例外、効果、名前だけの union。アームと混ざった union の、名前だけのメンバーは、見ない", || {
            assert_diagnostics(&kinds("  union T1 { M; sl; op1; V; }\n  union T2 { E; XU; EU; }\n  union T3 { eff; FU; }\n  union T4 { A: M; sl; }\n}\n"), &[spans(REJECTED, 16, 14, 1), spans(REJECTED, 16, 17, 2), spans(REJECTED, 16, 21, 3), spans(REJECTED, 16, 26, 1), spans(MEMBER, 19, 9, 2)]);
        });
    t.case("read の reads の先と、bind の状態: 状態だけ", || {
            assert_diagnostics(&kinds("  read fn t1(): M[] reads M;\n  read fn t2(): M[] reads E;\n  read fn t3(): M[] reads sl;\n  bind M to a.*;\n  bind sl to a.*;\n}\n"), &[spans(REJECTED, 16, 27, 1), spans(REJECTED, 17, 27, 1), spans(REJECTED, 19, 8, 1)]);
        });
    t.case("見ない位置: 効果の戻り値、デコレータの宣言の引数の型と付け先、scalar の extends の先の、形の中（型の式そのものは、TYPE_REQ9）", || {
            assert_diagnostics(&kinds("  effect fn t1(): E effects sl.post;\n  decorator fn t4(x: sl);\n  decorator t5 for case of E;\n  decorator fn t7(x: any case of E);\n  scalar T8 extends M[];\n  scalar T9 extends list<M>;\n  scalar T10 extends M?;\n}\n"), &[spans(RESULT, 16, 19, 1), spans(BASE, 20, 21, 1), spans(BASE, 21, 21, 4), spans(BASE, 22, 22, 1)]);
        });
    t.case("classify の対象に、名前だけを、一つ書いた位置は、model、scalar、アームを持つ union、fn、state、状態の分類を受け付け、ほかは `RES_REQ4`", || {
            assert_diagnostics(
                &kinds("  classify T1 of M { A; }\n  classify T2 of S { A; }\n  classify T3 of V { A; }\n  classify T4 of op1 { A; }\n  classify T5 of sl { A; }\n  classify T6 of E { A; }\n  classify T7 of rd { A; }\n  classify T8 of eff { A; }\n  classify T9 of XU { A; }\n  classify T10 of deco { A; }\n  classify T11 of CV { A; }\n  classify SC of sl { A; }\n  classify T12 of SC { A; }\n}\n"),
                &[
                    spans(REJECTED, 21, 18, 1),
                    spans(REJECTED, 22, 18, 2),
                    spans(REJECTED, 23, 18, 3),
                    spans(REJECTED, 24, 18, 2),
                    spans(REJECTED, 25, 19, 4),
                    spans(REJECTED, 26, 19, 2),
                    spans(SUBJECT, 28, 19, 2),
                ],
            );
        });
    t.case("classify の対象の、名前だけでない型の式と、ケースの `X as T` の `T` は、型の式", || {
            assert_diagnostics(
                &kinds("  classify T1 of sl? { A; }\n  classify T2 of string { A: string as E; B: string as sl[]; D: string as S; }\n}\n"),
                &[spans(REJECTED, 16, 18, 2), spans(REJECTED, 17, 40, 1), spans(REJECTED, 17, 56, 2)],
            );
        });
    t.case(
            "見ない位置: classify の、二つ以上の対象と、ケースの `as` の前の `X`",
            || {
                let got = parse_with(
                    &[(
                        PATH,
                        &kinds(
                            "  classify T1 of sl, E { A; }\n  classify T2 of M { A: E as M; }\n  classify T3 of M { A: E as else; }\n  classify T4 of M { A: E as none; }\n}\n",
                        ),
                    )],
                    &[],
                );
                assert!(got.iter().all(|d| d.code != REJECTED), "{got:?}");
            },
        );
    t.case(
        "index のキー、ambient の型、例外の形も、型の式",
        || {
            assert_diagnostics(
                &kinds(
                    "  model I { [k: E]: string; }\n  ambient label: E;\n  exception X: E { }\n}\n",
                ),
                &[
                    spans(REJECTED, 16, 17, 1),
                    spans(REJECTED, 17, 18, 1),
                    spans(REJECTED, 18, 16, 1),
                ],
            );
        },
    );
    t.case(
        "名前だけの union を受け付ける位置は、メンバーの種類を、見ない",
        || {
            assert_diagnostics(
                &kinds("  fn t1(): void throws FU;\n  fn t2(): void effects XU { }\n}\n"),
                &[],
            );
        },
    );
    t.case("read と効果は、implicit の付いたものを含む", || {
            assert_diagnostics(
                &kinds("  implicit read fn ird(): M[];\n  implicit effect fn ieff(m: M);\n  fn t1(): void reads ird effects ieff { }\n  union T2 { ieff; }\n}\n"),
                &[],
            );
        });
    t.case(
        "ambient の値を指す名前は、型の式でも、reads の節でも、RES_REQ4",
        || {
            assert_diagnostics(
                &kinds(
                    "  ambient amb: M;\n  model T { x: amb; }\n  fn t1(): void reads amb { }\n}\n",
                ),
                &[spans(REJECTED, 17, 16, 3), spans(REJECTED, 18, 23, 3)],
            );
        },
    );
    t.case(
        "頭に誤りがあって欠けたメンバーは、union の種類に、数えない",
        || {
            let got = parse_with(
                &[(
                    PATH,
                    "exception E;\nunion U { A: ; E; }\nmodel T { u: U; }\n",
                )],
                &[],
            );
            let rejected: Vec<_> = got.iter().filter(|found| found.code == REJECTED).collect();
            assert_eq!(rejected.len(), 1, "{got:?}");
            assert_eq!(
                rejected[0].range.as_ref().map(|range| range.start.line),
                Some(3)
            );
        },
    );
    t.case(
        "効果の宛先 `effects S.op` は、名前の全体が、宣言を指せば、`RES_REQ4`",
        || {
            assert_diagnostics(
                "namespace q {\n  model post { id: string; }\n}\neffect fn e(): effects q.post;\n",
                &[spans(REJECTED, 4, 24, 6)],
            );
        },
    );
    t.case("`any effect on` の後ろの名前は、宣言を指していても、見ない", || {
            assert_diagnostics(
                "namespace q {\n  model post { id: string; }\n}\ndecorator fn d(e: any effect on q.post);\n",
                &[],
            );
        });
    t.case(
        "修飾した名前でも、位置は、名前の全体",
        || {
            assert_diagnostics(
                "namespace b {\n  exception BE;\n}\nnamespace c {\n  model T { x: b.BE; }\n}\n",
                &[spans(REJECTED, 5, 16, 4)],
            );
        },
    );
    t.case(
        "語彙のファイルに書いた名前と、語彙の宣言を指す名前も、同じ",
        || {
            assert_with(
                &[(PATH, "model T { x: v.E; }\n")],
                &[(
                    HTTP,
                    "namespace v {\n  exception E;\n  model U { y: E; }\n}\n",
                )],
                &[
                    in_file(spans(REJECTED, 3, 16, 1), HTTP),
                    spans(REJECTED, 1, 14, 3),
                ],
            );
        },
    );
    t.case(
        "scalar の `extends` の先に書いた、`on` の付いた型の式の中の名前は、見ない",
        || {
            let got = parse_with(&[(PATH, &kinds("  scalar K extends M on CV.A;\n}\n"))], &[]);
            assert_eq!(codes(&got), [BASE]);
        },
    );
    t.case(
        "頭に誤りのある宣言を指す名前は、診断にしない",
        || {
            let got = parse_with(&[(PATH, "exception B(;\nmodel T { x: B; }\n")], &[]);
            assert!(!got.is_empty(), "want the syntax diagnostic");
            assert!(got.iter().all(|found| found.code != REJECTED), "{got:?}");
        },
    );
    t.case("診断の並びは、見つからない名前、曖昧な名前の後ろ", || {
            let got = parse_with(
                &[(
                    PATH,
                    "namespace a {\n  fn x(): void;\n  namespace x { model Y { id: string; } }\n}\nexception E;\nmodel T { a: E; b: a.x.Y; c: Nope; }\n",
                )],
                &[],
            );
            let codes: Vec<&str> = got.iter().map(|found| found.code.as_str()).collect();
            assert_eq!(codes, [MISSING, AMBIGUOUS, REJECTED], "{got:?}");
        });
    t.case(
        "診断は、重さが error で、ファイルは、名前を書いたファイル",
        || {
            let got = parse_with(&[(PATH, "exception E;\nmodel T { x: E; }\n")], &[]);
            assert_eq!(got.len(), 1, "{got:?}");
            assert_eq!(got[0].severity, Severity::Error);
            assert_eq!(got[0].code, REJECTED);
            assert_eq!(got[0].file.as_deref(), Some(PATH));
            assert!(!got[0].message.is_empty());
        },
    );
    t.case(
            "遷移の宛先 `X` は、state と、状態の分類を受け付ける。op の `calls` の節は、`implicit` の付かない op、read、効果を受け付ける。`implicit calls` の節は、`implicit` の付いたものも、受け付ける。`on` の後ろのケースと、行の遷移の `as` の後ろの名前は、宣言そのものを、受け付けない",
            || {
                assert_eq!(
                    marked("namespace k {\n  classify C of a.M { A; }\n}\nnamespace a {\n  model M { id: string; }\n  exception E;\n  state s: list<M>;\n  classify Kind of M { A; B; }\n  classify Stock of s { None; Some; }\n  classify Failure of any exception { Soft: any exception as E; Rest: any exception as else; }\n  fn leaf(): void;\n  read fn rd(): M[] reads s;\n  effect fn ef(m: M): effects s.post;\n  implicit fn note(t: string);\n  implicit read fn pick(): M[];\n  implicit effect fn put(m: M);\n  effect fn r1(): effects s as Empty -> HasItems;\n  effect fn r2(): effects Stock as None -> Some;\n  effect fn r3(): effects Kind as A -> B;\n  effect fn r4(): effects M as A -> B;\n  effect fn r5(): effects Failure as Soft -> Rest;\n  fn c1(): calls leaf, rd, ef;\n  fn c2(): calls note, pick, put, M;\n  decorator fn d1(): implicit calls leaf, rd, ef, note;\n  decorator d3 for read fn: implicit calls pick;\n  decorator d4 for effect fn: implicit calls put;\n  decorator fn d2(): implicit calls M;\n  fn o1(m: M on k.C): void;\n  effect fn w1(m: M): effects s.post as k.C;\n}\n"),
                    marks(&[("RES_REQ4", "Kind"), ("RES_REQ4", "M"), ("RES_REQ4", "Failure"), ("RES_REQ4", "note"), ("RES_REQ4", "pick"), ("RES_REQ4", "put"), ("RES_REQ4", "M"), ("RES_REQ4", "M"), ("RES_REQ4", "k.C"), ("RES_REQ4", "k.C")])
                );
            },
        );
}
