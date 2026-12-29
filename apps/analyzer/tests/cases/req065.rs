//! `Requirement.ANALYZER_REQ65` のケース。

use super::*;

pub(super) fn analyzer_req65(t: &mut Suite) {
    /// 診断の、コードと、始まりの行と列と、長さ（一行の中）。
    fn found(content: &str) -> Vec<(String, i64, i64, i64)> {
        parse_with(&[(PATH, content)], &[])
            .iter()
            .map(|d| {
                let range = d.range.as_ref().expect("a range");
                (
                    d.code.clone(),
                    range.start.line,
                    range.start.col,
                    range.end.col - range.start.col,
                )
            })
            .collect()
    }
    let at = |line, col, len| (NARROWING.to_string(), line, col, len);
    const DECLS: &str = "namespace a {\n  model M { id: string; }\n  model N { id: string; }\n  scalar Id extends string;\n  classify K of M { A; B; }\n  classify L of M { A; X; }\n  classify S of string { P; Q; }\n  fn find(): M?;\n  classify F of find { Hit; Miss; }\n  state rows: list<M>;\n  classify Rows of rows { Empty; Full; }\n  exception Gone;\n  classify Failure of any exception { Soft: any exception as Gone; }\n";
    t.case(
            "`on` の前の型が、classify の対象の型の、部分集合でない: 位置は、その型の式の、最初の字句。op の分類の対象の型は、その op の戻り値の型",
            || {
                let content = format!("{DECLS}  fn f1(a: N on K.A, b: M[] on K.A, c: M? on K.A | K.B);\n  fn f2(a: M[] on F.Hit, b: a.N on F.Hit | F.Miss);\n  fn f3(a: string on S.P, b: list<N on K.A>);\n}}\n");
                assert_eq!(
                    found(&content),
                    [
                        at(14, 12, 1),
                        at(14, 25, 1),
                        at(14, 40, 1),
                        at(15, 12, 1),
                        at(15, 29, 3),
                        at(16, 35, 1),
                    ]
                );
            },
        );
    t.case(
            "部分集合になる型: 等しい型、scalar、リテラルの型、省略できる対象の型の、中の型、`of` が部分集合になる `CaseType`",
            || {
                let content = format!("{DECLS}  fn f(a: M on K.A | K.B, b: Id on S.P, c: \"x\" on S.Q, d: M? on F.Hit, e: M on F.Miss);\n  classify Deep of M {{ X; }}\n  fn g(a: single<M on K.A> on Deep.X);\n}}\n");
                assert_eq!(found(&content), []);
            },
        );
    t.case(
            "最初のケースと、別の classify のケース: 位置は、そのケース。ケースごとに、一つ（前に書いたケースと、同じでも）。`on` の前の型は、見ない",
            || {
                let content = format!("{DECLS}  fn f(a: M on K.A | L.X, b: N on L.A | K.B | a.L.X | F.Hit);\n  fn g(a: M on K.A | L.A | L.A);\n}}\n");
                assert_eq!(
                    found(&content),
                    [at(14, 22, 3), at(14, 41, 3), at(14, 55, 5), at(15, 22, 3), at(15, 28, 3)]
                );
            },
        );
    t.case(
            "前に書いたケースと、classify も、名前も、同じケース: 位置は、そのケース。修飾の書き方が違っても、同じケース。別の classify の、同じ名前のケースは、別の classify の誤り",
            || {
                let content = format!("{DECLS}  fn f(a: M on K.A | K.A, b: N on K.B | K.A | a.K.B | K.B, c: M on K.A | L.A | K.A, d: M on K.B | L.A | K.A);\n}}\n");
                assert_eq!(
                    found(&content),
                    [
                        at(14, 22, 3),
                        at(14, 47, 5),
                        at(14, 55, 3),
                        at(14, 74, 3),
                        at(14, 80, 3),
                        at(14, 99, 3)
                    ]
                );
            },
        );
    t.case(
            "絞り込みの診断にしない型の式（診断は、名前の診断だけ）: ケースのどれかの classify が、代わりになる（何も指さない名前、状態の分類、例外の分類）。ケースのどれかが、その classify にない名前",
            || {
                let content = format!("{DECLS}  fn f(a: N on Nope.A, b: N on K.A | Nope.B | K.A, c: N on Rows.Full, d: N on K.A | Failure.Soft, e: N on K.Zed, g: N on K.A | K.A | L.Zed);\n}}\n");
                let named = |code: &str, col, len| (code.to_string(), 14, col, len);
                assert_eq!(
                    found(&content),
                    [
                        named(MISSING, 16, 6),
                        named(MISSING, 38, 6),
                        named(REJECTED, 60, 9),
                        named(REJECTED, 85, 12),
                        named(REACH, 109, 3),
                        named(REACH, 136, 3),
                    ]
                );
            },
        );
    t.case(
        "中の型の式は、外の型の式と、別に見る: 外が、診断にしない型の式でも、誤りのある型の式でも",
        || {
            let content = format!(
                "{DECLS}  fn f(a: list<N on K.A> on Nope.a, b: list<N on K.A> on K.A | K.A);\n}}\n"
            );
            assert_eq!(
                found(&content),
                [
                    (MISSING.to_string(), 14, 29, 6),
                    at(14, 16, 1),
                    at(14, 45, 1),
                    at(14, 64, 3)
                ]
            );
        },
    );
    t.case(
            "`on` の前の型は、書いた位置の型として写す: デコレータの引数の型では、名前だけの union は、その union",
            || {
                let content = format!("{DECLS}  union Names {{ Gone; }}\n  decorator fn wrap(next: fn, limit: list<Names on K.A>);\n  fn f(a: list<Names on K.A>);\n}}\n");
                let narrowing: Vec<_> =
                    found(&content).into_iter().filter(|(code, ..)| code == NARROWING).collect();
                assert_eq!(narrowing, [at(15, 43, 5)]);
            },
        );
    t.case(
            "対象の型が、代わりを含む classify のケースは、`on` の前の型を、見ない（重なったケースは、診断にする）。`of never` の classify の対象の型は、`never`",
            || {
                assert_eq!(
                    found("model M { }\nclassify D of never { A; }\nstate s: M on C.A;\nstate t: M on D.A;\nstate u: M on C.A | C.A;\nclassify C of Nope { A; }\n"),
                    [
                        ("RES_REQ1".to_string(), 6, 15, 4),
                        at(4, 10, 1),
                        at(5, 21, 3)
                    ]
                );
            },
        );
    t.case(
            "見る型の式: 宣言の木の型の式と、その中の型の式",
            || {
                let content = format!("{DECLS}  decorator fn wrap(next: fn, limit: list<N on K.A>, ...rest: list<N on K.A>);\n  decorator mark(limit: list<N on K.A>) for model;\n  model W {{ f: N on K.A; }}\n  model Ix {{ [key: N on K.A]: nullable<N on K.A>; }}\n  model V extends W {{ override f: N on K.A; }}\n  scalar Sc extends N on K.A;\n  union U {{ One: N on K.A; Two: {{ g: N on K.A; }}; }}\n  state st: N on K.A;\n  ambient amb: N on K.A;\n  fn run(p: N on K.A): N on K.A;\n  read fn rd(p: N on K.A): N on K.A reads st;\n  effect fn ef(p: N on K.A): N on K.A effects st.put;\n  exception Ex(p: N on K.A): N on K.A {{ return p; }}\n  classify Sub of N on K.A {{ Hit: N on K.A as N on K.A; }}\n}}\n");
                let lines: Vec<i64> = found(&content)
                    .iter()
                    .filter(|(code, ..)| code == NARROWING)
                    .map(|(_, line, ..)| *line)
                    .collect();
                assert_eq!(
                    lines,
                    [
                        14, 14, 15, 16, 17, 17, 18, 19, 20, 20, 21, 22, 23, 23, 24, 24, 25, 25, 26, 26, 27,
                        27
                    ]
                );
            },
        );
    t.case(
            "見ない型の式: classify のケースの `as` の前と、デコレータの `any case of` と、付ける先の `case of` の後ろ",
            || {
                let content = format!("{DECLS}  decorator fn wrap(next: fn, c: any case of N on K.A);\n  decorator mark for case of N on K.A;\n  classify Sub of M {{ Hit: N on K.A as M; }}\n}}\n");
                let narrowing = found(&content).into_iter().filter(|(code, ..)| code == NARROWING);
                assert_eq!(narrowing.count(), 0);
            },
        );
    t.case(
            "配線の本体の `val` の型: 入れ子の文の中も（集める文の値と、`disjoint` の文のアームも）。op、例外、`decorator fn` の本体",
            || {
                let content = format!("{DECLS}  fn one(m: M): M;\n  fn run(m: M, ms: M[]): M throws Gone {{\n    val a: N on K.A = one(m);\n    val b: N on K.A, c: N on K.B;\n    for (val each of ms) {{\n      val d: N on K.A = one(each);\n    }}\n    disjoint {{\n      {{ val e: N on K.A = one(m); }}\n      one(m);\n    }}\n    try {{\n      val g: N on K.A = one(m);\n    }} catch (e) {{\n      val h: N on K.A = one(m);\n    }}\n    try {{\n      one(m);\n    }} catch (e by Failure) {{\n      Soft => {{ val i: N on K.A = one(m); }};\n    }}\n    match (m by K) {{\n      A => {{ val j: N on K.A = one(m); }};\n      else => {{ val k: N on K.A = one(m); }};\n    }}\n    val l = match (m by K) {{\n      A => {{ val n: N on K.A = one(m); return n; }};\n      B => m;\n    }};\n    b = match (m by K) {{ A => {{ val o: N on K.A = one(m); return o; }}; B => m; }};\n    val acc: M[];\n    for (val each of ms) {{\n      acc collect match (each by K) {{ A => {{ val s: N on K.A = one(each); return s; }}; B => each; }};\n    }}\n    disjoint {{\n      match (m by K) {{ A => {{ val t: N on K.A = one(m); }}; else => {{ one(m); }}; }}\n      one(m);\n    }}\n    return match (m by K) {{ A => {{ val p: N on K.A = one(m); return p; }}; B => m; }};\n  }}\n  exception Ex(m: M): M {{\n    val q: N on K.A = m;\n    return q;\n  }}\n  decorator fn wrap(next: fn, m: M) {{\n    val r: N on K.A = m;\n    next();\n  }}\n}}\n");
                let lines: Vec<i64> = found(&content)
                    .iter()
                    .filter(|(code, ..)| code == NARROWING)
                    .map(|(_, line, ..)| *line)
                    .collect();
                assert_eq!(lines, [16, 17, 17, 19, 22, 26, 28, 33, 36, 37, 40, 43, 46, 49, 52, 55, 59]);
            },
        );
    t.case(
            "語彙のファイルの型の式も、見る。診断の並びは、classify のケースの診断の後ろで、read と効果の戻り値の診断の前。ファイルの順と、宣言の順。一つの宣言の中は、位置の順",
            || {
                let got = parse_with(
                    &[(PATH, "model M { }\nmodel N { }\nclassify K of M { A; B; }\nread fn r(): void reads s;\nstate s: list<N on K.A | K.A> on K.B | K.B;\nfn f(a: N on K.A): N on K.B;\nclassify Bad of M? { Rest: M? as else; }\n")],
                    &[(HTTP, "namespace http { model P { } model Q { } classify C of P { A; } state t: Q on C.A; }\n")],
                );
                let found: Vec<(&str, Option<&str>, i64, i64)> = got
                    .iter()
                    .map(|d| {
                        let start = &d.range.as_ref().expect("a range").start;
                        (d.code.as_str(), d.file.as_deref(), start.line, start.col)
                    })
                    .collect();
                assert_eq!(
                    found,
                    [
                        ("CLS_REQ7", Some(PATH), 7, 34),
                        (NARROWING, Some(PATH), 5, 26),
                        (NARROWING, Some(PATH), 5, 40),
                        (NARROWING, Some(PATH), 6, 9),
                        (NARROWING, Some(PATH), 6, 20),
                        (NARROWING, Some(HTTP), 1, 74),
                        (RESULT, Some(PATH), 4, 14),
                    ]
                );
            },
        );
}
