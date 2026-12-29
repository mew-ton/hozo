//! `Requirement.ANALYZER_REQ110` のケース。

use super::*;

pub(super) fn analyzer_req110(t: &mut Suite) {
    const DECLS: &str = "model M { id: string; }\nstate rows: list<M>;\nstate cur: M?;\nambient now: string;\nunion U { A: \"a\"; B: M; }\nexception E;\nclassify K of M { One; Two; }\nread fn all(): M[] reads rows;\neffect fn add(m: M): effects rows.post;\nfn g(m: M): M;\n";
    t.case(
            "呼び出しの op、read、効果、直に呼ぶ状態、値の位置の state、ambient、union のアーム、`by` の分類、`throw` の例外。値の `match` のアームの中の名前も、一つずつ",
            || {
                let source = format!("{DECLS}fn f(m: M) {{\n  g(m);\n  all();\n  add(m);\n  rows.post(m);\n  val a = [cur, now, U.A];\n  match (m by K) {{ One => g(m); else => throw E; }};\n  val r = match (cur by nullable) {{ None => g(m); Some => cur; }};\n}}\n");
                assert_eq!(
                    body_references(&[(PATH, &source)], &[], 12),
                    [
                        "12:3 g -> g@10:4",
                        "13:3 all -> all@8:9",
                        "14:3 add -> add@9:11",
                        "15:3 rows -> rows@2:7",
                        "16:12 cur -> cur@3:7",
                        "16:17 now -> now@4:9",
                        "16:22 U -> U@5:7",
                        "17:15 K -> K@7:10",
                        "17:27 g -> g@10:4",
                        "17:47 E -> E@6:11",
                        "18:18 cur -> cur@3:7",
                        "18:45 g -> g@10:4",
                        "18:59 cur -> cur@3:7",
                    ]
                );
            },
        );
    t.case(
            "見えている名前と、宣言を指さない名前、値にならない宣言、リテラルでないアーム、`by list`、受けた例外の `throw` は、参照にならない",
            || {
                let source = format!("{DECLS}fn f(rows: M, g: M, xs: M[]) {{\n  rows.post(rows);\n  g(g);\n  val now = rows;\n  nope(now);\n  M(g);\n  val b = [U.B, U.C, K];\n  match (xs by list) {{ Empty => add(g); else => throw Nope; }};\n  match (g by Nope) {{ One => add(g); else => add(g); }};\n  try {{ add(g); }} catch (e) {{ throw e; }}\n}}\n");
                assert_eq!(
                    body_references(&[(PATH, &source)], &[], 12),
                    [
                        "18:33 add -> add@9:11",
                        "19:30 add -> add@9:11",
                        "19:46 add -> add@9:11",
                        "20:9 add -> add@9:11",
                    ]
                );
            },
        );
    t.case(
            "修飾した名前は、宣言の部分まで。指す宣言は、その名前空間のもの",
            || {
                let source = "namespace a {\n  model M { id: string; }\n  state rows: list<M>;\n  state cur: M;\n  fn g(m: M): void;\n  fn f(m: M) {\n    a.rows.post(m);\n    a.g(a.cur);\n    val i = a.cur.id;\n  }\n}\n";
                assert_eq!(
                    body_references(&[(PATH, source)], &[], 7),
                    [
                        "7:5 a.rows -> a.rows@3:9",
                        "8:5 a.g -> a.g@5:6",
                        "8:9 a.cur -> a.cur@4:9",
                        "9:13 a.cur -> a.cur@4:9",
                    ]
                );
            },
        );
    t.case(
            "木に書いた名前の参照の後ろに、宣言の順、本体の中では、書いた順。例外と `decorator fn` の本体、語彙のファイルの本体も",
            || {
                let got = body_references(
                    &[(
                        PATH,
                        "fn g(): void;\nfn f(m: M) {\n  val x: M = h(m, m);\n}\nmodel M { }\nfn h(a: M, b: M): M;\nfn g2(): M;\nexception E: M { g(); return { }; }\ndecorator fn d(next: fn) { g(); next(); }\n",
                    )],
                    &[(HTTP, "namespace http { fn top(): void { g(); } }\n")],
                    1,
                );
                assert_eq!(
                    got,
                    [
                        "2:9 M -> M@5:7",
                        "3:10 M -> M@5:7",
                        "6:9 M -> M@5:7",
                        "6:15 M -> M@5:7",
                        "6:19 M -> M@5:7",
                        "7:10 M -> M@5:7",
                        "8:14 M -> M@5:7",
                        "3:14 h -> h@6:4",
                        "8:18 g -> g@1:4",
                        "9:28 g -> g@1:4",
                        "hozo:1:35 g -> g@1:4",
                    ]
                );
            },
        );
}
