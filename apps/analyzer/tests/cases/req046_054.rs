//! `Requirement.ANALYZER_REQ46` から `Requirement.ANALYZER_REQ54` までのケース。

use super::*;

pub(super) fn analyzer_req46(t: &mut Suite) {
    // `CLS_REQ5` の診断の、行と、始まりの桁と、長さ
    fn found(content: &str) -> Vec<(i64, i64, i64)> {
        parse_with(&[(PATH, content)], &[])
            .iter()
            .filter(|d| d.code == STRAY)
            .map(|d| {
                let range = d.range.as_ref().expect("a range");
                (
                    range.start.line,
                    range.start.col,
                    range.end.col - range.start.col,
                )
            })
            .collect()
    }
    type Spots = Vec<(i64, i64, i64)>;
    let cases: Vec<(&str, &str, Spots)> = vec![
            (
                "値の分類: `X` を写した型が、対象の型と等しくなければ、診断。位置は、`X` の最初の字句",
                "classify C of M? { A: M as M; B: M? as M; D: nullable<M> as M; E: find as M; F: list<M> as M; }",
                vec![(19, 25, 1), (19, 69, 4), (19, 83, 4)],
            ),
            (
                "op の分類: `X` が、名前だけで、その op を指さなければ、診断",
                "classify C of find { A: find as M; B: quiet as M; D: M? as M; E: a.find as M; F: find? as M; }",
                vec![(19, 41, 5), (19, 56, 1), (19, 84, 4)],
            ),
            (
                "状態の分類: `X` が、名前だけで、対象の state のどれかを指さなければ、診断",
                "classify C of token, p { A: token as string, p as M; B: other as string; D: string? as string; E: a.p as M; F: token? as string; }",
                vec![(19, 59, 5), (19, 79, 6), (19, 114, 5)],
            ),
            (
                "`X` を写した型と、対象の型の等しさは、`CaseType` の `cases` の順によらない",
                "classify K of M { P; Q; }\n  classify C of M on K.P | K.Q { A: M on K.Q | K.P as M on K.P; B: M on K.P as M on K.P; }",
                vec![(20, 68, 1)],
            ),
            (
                "`as else` と `as none` の `X` も、見る",
                "classify C of find { A: find as M; B: quiet as else; }\n  classify D of M? { A: M? as M; B: M as none; }",
                vec![(19, 41, 5), (20, 37, 1)],
            ),
            (
                "同じケースの、前の、対象である `X` と、同じ対象なら、診断。別のケースは、数えない",
                "classify C of find { A: find as M, find as M, find as else; B: find as M; }\n  classify D of M? { A: M? as M, nullable<M> as none; }",
                vec![(19, 38, 4), (19, 49, 4), (20, 34, 8)],
            ),
            (
                "状態の分類では、同じ state を指す `X` が、同じ対象",
                "classify C of token, p { A: token as string, p as M, token as else, a.p as M; }",
                vec![(19, 56, 5), (19, 71, 3)],
            ),
            (
                "対象でない `X` は、前の `X` に数えない",
                "classify C of find { A: quiet as M, find as M; }",
                vec![(19, 27, 5)],
            ),
            (
                "指す宣言が一つに決まらない名前の `X` は、診断にせず、前の `X` にも数えない",
                "classify C of find { A: Nope as M, find as M; }\n  classify D of M? { A: Nope? as M, nullable<Nope> as M; }\n  classify E of token { A: Nope as string; }",
                vec![],
            ),
            (
                "対象の型が、代わりを含む値の分類の `X` は、診断にしない",
                "classify C of Nope? { A: M as M; }\n  classify D of Failed { A: M as M; }",
                vec![],
            ),
            (
                "対象の state に、代わりのある状態の分類の `X` は、診断にしない",
                "classify C of carts, M { A: M as M, find as M; }",
                vec![],
            ),
            (
                "名前空間を指す名前と、宣言の先を辿る名前の `X` は、対象でない",
                "classify C of carts { A: M.id as M, b as M; }\n  classify D of M? { A: M.id as M; }",
                vec![(19, 28, 4), (19, 39, 1), (20, 25, 4)],
            ),
            (
                "対象が `never` か `any exception` の classify の `X` は、見ない",
                "classify C of never { A: M as M; }\n  classify D of any exception { A: M as M; }",
                vec![],
            ),
        ];
    for (name, written, want) in cases {
        t.case(name, || {
            assert_eq!(found(&classified(written)), want);
        });
    }
    t.case("頭に誤りのある宣言を指す名前の `X` は、診断にしない", || {
            assert_eq!(
                found("state ok: single<string>;\nstate broken single<string>;\nclassify C of ok { A: broken as string; }\n"),
                []
            );
        });
    t.case("診断の並びは、対象の fn の診断の後ろで、宣言の順、書いた順。重さは error で、メッセージを持つ", || {
            let got = parse_with(
                &[(PATH, "fn run();\nmodel M { }\nnamespace a { classify P of M { A: string as M; } }\nclassify A of run { X: M as M, string as M; }\n")],
                &[],
            );
            let found: Vec<(&str, i64, i64)> = got
                .iter()
                .map(|d| {
                    let start = &d.range.as_ref().expect("a range").start;
                    (d.code.as_str(), start.line, start.col)
                })
                .collect();
            assert_eq!(
                found,
                [(VALUELESS, 4, 15), (STRAY, 4, 24), (STRAY, 4, 32), (STRAY, 3, 36)]
            );
            assert!(got.iter().all(|d| d.severity == Severity::Error && !d.message.is_empty()));
        });
}

pub(super) fn analyzer_req47(t: &mut Suite) {
    type Lines = Vec<i64>;
    let cases: Vec<(&str, &str, Lines)> = vec![
            (
                "書ける classify: ない側、残りのアーム、同じ型の `presence` を二度、`boolean` の片方",
                "classify A of M? { Has: M? as M; Lacks: M? as else; }\n  classify B of find { Has: find as M; Lacks: find as else; }\n  classify D of token { In: token as string; Out: token as else; }\n  classify E of Page { R: Page as M; Rest: Page as else; }\n  classify F of Page { Rest: Page as else; R: Page as M; S: Page as N; }\n  classify G of M? { D1: M? as M; D2: M? as M; Rest: M? as else; }\n  classify H of find { D1: find as M; D2: find as M; Rest: find as else; }\n  classify I of boolean { Yes: boolean as true; Rest: boolean as else; }\n  classify L of boolean { No: boolean as false; Rest: boolean as else; }\n  classify J of boolean? { Yes: boolean? as true; No: boolean? as false; Rest: boolean? as else; }\n  classify K of p { R: p as M; Rest: p as else; }",
                vec![],
            ),
            (
                "対象の型の式が、二つ以上の、状態の分類",
                "classify C of token, other { A: token as string, other as string; B: token as else; }",
                vec![19],
            ),
            (
                "ほかのケースが、一つもない。残りのケースは、ほかのケースに数えない",
                "classify C of M? { Rest: M? as else; }\n  classify D of M? { R1: M? as else; R2: M? as else; }",
                vec![19, 20, 20],
            ),
            (
                "`as none` を書いたケースがある",
                "classify C of M? { Has: M? as M; Gone: M? as none; Rest: M? as else; }",
                vec![19],
            ),
            (
                "ほかのケースに、`as` を一つも持たないものがある",
                "classify C of M? { Has; Rest: M? as else; }\n  classify D of M? { Has: M? as M; Odd; Rest: M? as else; }",
                vec![19, 20],
            ),
            (
                "ほかのケースの `as T` に、`by` が `predicate` のものがある",
                "classify C of M? { A: M? as N; Rest: M? as else; }\n  classify D of M { A: M as M; Rest: M as else; }",
                vec![19, 20],
            ),
            (
                "ほかのケースの二つが、等しい型の `as T` を持つ: `variant` と、状態の分類の `presence`",
                "classify C of Page { A: Page as M; B: Page as M; Rest: Page as else; }\n  classify D of token { A: token as string; B: token as string; Rest: token as else; }",
                vec![19, 20],
            ),
            (
                "union の、どのアームの型も、ほかのケースが書いている",
                "classify C of Page { A: Page as M; B: Page as N; D: Page as O; Rest: Page as else; }\n  classify D of p { A: p as M; B: p as N; D: p as O; Rest: p as else; }",
                vec![19, 20],
            ),
            (
                "`boolean` の対象で、`true` と `false` を、どちらも書いている",
                "classify C of boolean { Y: boolean as true; N: boolean as false; Rest: boolean as else; }",
                vec![19],
            ),
            (
                "見ない classify: 対象が `never` か `any exception`",
                "classify C of never { A: M as else; }\n  classify D of any exception { A: M as else; }",
                vec![],
            ),
            (
                "見ない classify: 対象の型か、`as T` の型が、代わりを含む",
                "classify C of Nope? { Rest: Nope? as else; }\n  classify D of M? { A: M? as Nope; Rest: M? as else; }\n  classify E of quiet { Rest: quiet as else; }\n  classify F of token, M { A: token as else; }",
                vec![],
            ),
            (
                "見ない classify: `as else` の型（残りの型）が、代わりを含む",
                "union U { A: Nope; }\n  classify C of U { Rest: U as else; }\n  classify D of token { Rest: M as else; }",
                vec![],
            ),
            (
                "二つ以上の行に当たっても、診断は一つ",
                "classify C of M? { Gone: M? as none; Rest: M? as else; }",
                vec![19],
            ),
            (
                "見ない classify: 対象を分けられないリテラルの型の `as T` を持つ",
                "classify C of string { A: string as \"abc\"; Rest: string as else; }\n  classify D of boolean { A: boolean as 1; Rest: boolean as else; }",
                vec![],
            ),
        ];
    for (name, written, want) in cases {
        t.case(name, || {
            assert_eq!(lines_of(&classified(written), REST), want);
        });
    }
    t.case("位置は、`else`。重さは error", || {
        let got = parse_with(
            &[(PATH, &classified("classify C of M? { Rest: M? as else; }"))],
            &[],
        );
        let found: Vec<_> = got.iter().filter(|d| d.code == REST).collect();
        assert_eq!(found.len(), 1, "{got:?}");
        let range = found[0].range.as_ref().expect("a range");
        assert_eq!(
            (range.start.line, range.start.col, range.end.col),
            (19, 34, 38)
        );
        assert!(found[0].severity == Severity::Error && !found[0].message.is_empty());
    });
    t.case("語彙のファイルの classify も見る", || {
        let got = parse_with(
            &[],
            &[(
                PATH,
                "model M { }\nclassify C of M? { Rest: M? as else; }\n",
            )],
        );
        assert_eq!(got.iter().filter(|d| d.code == REST).count(), 1, "{got:?}");
    });
    t.case("診断の並び: `CLS_REQ5`、`CLS_REQ6`、`CLS_REQ11` の後ろ。一つの classify の中は、`CLS_REQ8` と合わせて、書いた順", || {
            let got = parse_with(
                &[(PATH, "model M { }\nmodel N { }\nclassify A of M { R: M as else; G: M as none; R2: M as else; }\nclassify B of M? { R: M? as else; X: N as N; }\n")],
                &[],
            );
            let found: Vec<(&str, i64)> = got
                .iter()
                .map(|d| (d.code.as_str(), d.range.as_ref().expect("a range").start.line))
                .collect();
            assert_eq!(
                found,
                [(STRAY, 4), (NARROWED, 4), (REST, 3), (NONE_CASE, 3), (REST, 3), (REST, 4)]
            );
        });
}

pub(super) fn analyzer_req48(t: &mut Suite) {
    type Lines = Vec<i64>;
    let cases: Vec<(&str, &str, Lines)> = vec![
            (
                "書ける classify: 値か op の分類で、ほかのケースが、どれも `presence`",
                "classify A of M? { Has: M? as M; Gone: M? as none; }\n  classify B of find { Gone: find as none; Has: find as M; }\n  classify D of M? { D1: M? as M; D2: M? as M; Gone: M? as none; }",
                vec![],
            ),
            (
                "状態の分類",
                "classify C of token { In: token as string; Out: token as none; }",
                vec![19],
            ),
            (
                "対象の型が、`OptionalType` でなく、ほかのケースが、`presence` にならない",
                "classify C of M { Has: M as M; Gone: M as none; }",
                vec![19],
            ),
            (
                "ほかのケースが、一つもない。残りのケースと、`as none` のケースは、ほかのケースに数えない",
                "classify C of M? { Gone: M? as none; }\n  classify D of M? { Rest: M? as else; Gone: M? as none; }\n  classify E of M? { G1: M? as none; G2: M? as none; }",
                vec![19, 20, 21, 21],
            ),
            (
                "ほかのケースに、`as T` を持たないものか、`by` が `presence` でない `as T` がある",
                "classify C of M? { Has; Gone: M? as none; }\n  classify D of M? { A: M? as N; Gone: M? as none; }\n  classify E of boolean? { Y: boolean? as true; N: boolean? as false; Gone: boolean? as none; }",
                vec![19, 20, 21],
            ),
            (
                "残りのケースがあっても、ほかのケースが、どれも `presence` なら、書ける",
                "classify C of M? { Has: M? as M; Gone: M? as none; Rest: M? as else; }",
                vec![],
            ),
            (
                "見ない classify: 対象が `never` か `any exception`、代わりを含む型、対象を分けられないリテラルの型",
                "classify C of never { A: M as none; }\n  classify D of any exception { A: M as none; }\n  classify E of quiet { Gone: quiet as none; }\n  classify F of M? { A: M? as Nope; Gone: M? as none; }\n  classify G of string? { A: string? as \"abc\"; Gone: string? as none; }\n  union V { A: M; B: Nope; }\n  classify H of V { A: V as M; Gone: V as none; }",
                vec![],
            ),
        ];
    for (name, written, want) in cases {
        t.case(name, || {
            assert_eq!(lines_of(&classified(written), NONE_CASE), want);
        });
    }
    t.case("位置は、`none`。重さは error", || {
        let got = parse_with(
            &[(PATH, &classified("classify C of M? { Gone: M? as none; }"))],
            &[],
        );
        let found: Vec<_> = got.iter().filter(|d| d.code == NONE_CASE).collect();
        assert_eq!(found.len(), 1, "{got:?}");
        let range = found[0].range.as_ref().expect("a range");
        assert_eq!(
            (range.start.line, range.start.col, range.end.col),
            (19, 34, 38)
        );
        assert!(found[0].severity == Severity::Error && !found[0].message.is_empty());
    });
    t.case("語彙のファイルの classify も見る", || {
        let got = parse_with(
            &[],
            &[(PATH, "model M { }\nclassify C of M { Gone: M as none; }\n")],
        );
        assert_eq!(
            got.iter().filter(|d| d.code == NONE_CASE).count(),
            1,
            "{got:?}"
        );
    });
}

pub(super) fn analyzer_req49(t: &mut Suite) {
    type Pairs = Vec<(&'static str, &'static str)>;
    let cases: Vec<(&str, Pairs, bool)> = vec![
            ("等しい型", vec![("M", "M"), ("string?", "string?"), ("M[]", "M[]")], true),
            (
                "代わりを含む型は、どちらの側でも、部分集合",
                vec![("Nope", "M"), ("M", "Nope"), ("M?", "Nope[]"), ("Holed", "M"), ("M", "Lost")],
                true,
            ),
            (
                "scalar は、`base` を辿った先の型の部分集合。逆は、言えない",
                vec![("string", "Email"), ("string", "Work"), ("Email", "Work"), ("Element", "Button")],
                true,
            ),
            (
                "scalar の元の型は、その scalar の部分集合でない。別の scalar も",
                vec![("Email", "string"), ("Work", "Email"), ("Button", "Element"), ("Email", "Element")],
                false,
            ),
            (
                "リテラルの型は、その値の核の型の部分集合。整数のリテラルは、`int` と `float`",
                vec![
                    ("string", "\"a\""),
                    ("int", "1"),
                    ("float", "1"),
                    ("float", "1.5"),
                    ("boolean", "true"),
                ],
                true,
            ),
            (
                "整数のリテラルの型は、同じ値の、小数のリテラルの型の部分集合",
                vec![("1.0", "1"), ("-2.0", "-2")],
                true,
            ),
            (
                "リテラルの型どうしの、部分集合でない組: 違う値、小数から整数、別の種類",
                vec![("2.0", "1"), ("1", "1.0"), ("\"1\"", "1"), ("1.5", "1")],
                false,
            ),
            (
                "リテラルの型は、別の核の型と、scalar の部分集合でない",
                vec![("int", "1.5"), ("int", "\"a\""), ("boolean", "1"), ("string", "1"), ("Email", "\"a\"")],
                false,
            ),
            (
                "`unknown` の部分集合: 核の型、リテラルの型、model、アームを持つ union、元を辿って着く scalar、それらの配列",
                vec![
                    ("unknown", "string"),
                    ("unknown", "\"a\""),
                    ("unknown", "M"),
                    ("unknown", "Page"),
                    ("unknown", "M[]"),
                    ("unknown[]", "M[]"),
                    ("unknown", "Email"),
                    ("unknown", "Email[]"),
                    ("unknown", "M[][]"),
                ],
                true,
            ),
            (
                "`unknown` の部分集合でない: 省略できる型、元のない ambient の scalar",
                vec![("unknown", "M?"), ("unknown", "Element"), ("unknown", "Button"), ("unknown", "M?[]"), ("unknown", "Element[]")],
                false,
            ),
            (
                "省略できる型の部分集合: 中の型の部分集合",
                vec![("M?", "M"), ("string?", "Email"), ("Page?", "M")],
                true,
            ),
            (
                "省略できる型どうしは、中の型が部分集合",
                vec![("string?", "Email?"), ("unknown?", "string?"), ("M[]?", "M[]?"), ("string?", "\"a\"?")],
                true,
            ),
            (
                "省略できる型どうしの中では、union の行を使わない。省略できる型は、省略できない型の部分集合でない",
                vec![("M?", "N?"), ("Page?", "M?"), ("M", "M?"), ("Email?", "string?")],
                false,
            ),
            ("配列は、中の型が部分集合", vec![("string[]", "Email[]")], true),
            (
                "`base` が輪になった scalar は、回り続けず、部分集合でない",
                vec![("string", "Ring"), ("M", "Loop")],
                false,
            ),
            (
                "配列の中では、union の行を使わない。配列と、配列でない型は、部分集合にならない",
                vec![("Page[]", "M[]"), ("M[]", "M"), ("M", "M[]"), ("M[]", "N[]")],
                false,
            ),
            (
                "アームを持つ union の部分集合: どれかのアームの型と等しい型。配列のアームも",
                vec![("Page", "M"), ("Word", "\"x\""), ("Sev", "\"error\""), ("Outer", "Page"), ("Mixed", "string[]")],
                true,
            ),
            (
                "アームの型の部分集合でも、アームの型と等しくなければ、union の部分集合でない",
                vec![("Outer", "M"), ("Sev", "\"info\""), ("Page", "Sub"), ("Word", "Email"), ("Word", "\"y\""), ("Mixed", "Email[]")],
                false,
            ),
            (
                "`CaseType` は、`of` が部分集合になる型の部分集合",
                vec![("M", "M on K.A"), ("M?", "M on K.A"), ("unknown", "M on K.A"), ("string", "Email on T.P"), ("M[]", "list<M on K.A>")],
                true,
            ),
            (
                "`CaseType` どうし: `classify` が同じで、`cases` が、どれも、相手にあり、`of` が等しい。アームの型とは、`cases` の順によらず、等しい",
                vec![
                    ("M on K.A | K.B", "M on K.A"),
                    ("M on K.B | K.A", "M on K.A | K.B"),
                    ("string on T.P | T.Q", "string on T.P"),
                    ("Tagged", "M on K.B | K.A"),
                ],
                true,
            ),
            (
                "代わりの `classify` を持つ `CaseType` は、どちらの側でも、部分集合",
                vec![("M on Nope.A", "N"), ("N", "M on Nope.A")],
                true,
            ),
            (
                "`CaseType` の部分集合でない: 絞り込まない型、相手にないケース、別の classify、`of` が等しくない型（部分集合でも）",
                vec![
                    ("M on K.A", "M"),
                    ("M on K.A", "M on K.B"),
                    ("M on K.A", "M on K.A | K.B"),
                    ("M on L.A", "M on K.A"),
                    ("Email on T.P", "string on T.P"),
                    ("string on T.P | T.Q", "Email on T.P"),
                    ("N", "M on K.A"),
                ],
                false,
            ),
            (
                "`CaseType` の `of` には、union の行を使わない。アームの型と、ケースの集まりが違えば、union の部分集合でない",
                vec![("Page", "M on K.A"), ("Tagged", "M on K.A")],
                false,
            ),
            (
                "表にない組: 別の model、継承した model と元の model、`int` と `float`",
                vec![("M", "N"), ("M", "Sub"), ("Sub", "M"), ("float", "int")],
                false,
            ),
        ];
    for (name, pairs, subset) in cases {
        t.case(name, || {
            let want: Vec<usize> = if subset {
                vec![]
            } else {
                (0..pairs.len()).collect()
            };
            assert_eq!(judged(&pairs, NARROWED), want);
        });
    }
    t.case("同じ名前の宣言が、いくつもあれば、先頭に書いたもの", || {
            let content = "namespace a {\n  scalar E extends string;\n  scalar E extends int;\n  classify C of string { A: string as E; }\n  classify D of int { A: int as E; }\n}\n";
            assert_eq!(lines_of(content, NARROWED), vec![5]);
        });
    t.case("先頭の宣言が、scalar でも、アームを持つ union でもない名前は、その行に当たらない", || {
            let content = "namespace a {\n  model M { }\n  model E { }\n  scalar E extends string;\n  model U { }\n  union U { A: M; }\n  classify C of string { A: string as E; }\n  classify D of U { A: U as M; }\n}\n";
            assert_eq!(lines_of(content, NARROWED), vec![7, 8]);
        });
}

pub(super) fn analyzer_req50(t: &mut Suite) {
    type Lines = Vec<i64>;
    let cases: Vec<(&str, &str, Lines)> = vec![
            (
                "値の分類: `S` は、対象の型",
                "classify A of M? { Has: M? as M; }\n  classify B of M { Other: M as N; }",
                vec![20],
            ),
            (
                "op の分類: `S` は、戻り値の型",
                "classify A of find { Hit: find as M; }\n  classify B of find { Hit: find as N; }",
                vec![20],
            ),
            (
                "状態の分類: `S` は、`X` の指す state の型",
                "classify A of token { In: token as string; }\n  classify B of token { In: token as int; }\n  classify C of p, token { A: p as M, token as string; B: p as string, token as M; }",
                vec![20, 21, 21],
            ),
            (
                "対象でない `X` でも、値の分類の `S` は、対象の型",
                "classify A of M { X: N as N; }",
                vec![19],
            ),
            (
                "`S` が代わり: 状態の分類の、state を指さない `X`。値を返さない `fn` が対象の、op の分類",
                "classify A of p, token { X: M as N; }\n  classify B of quiet { X: quiet as N; }",
                vec![],
            ),
            (
                "見ない classify: 対象が `never` か `any exception`。`as else` と `as none` は、型を持たない",
                "classify A of never { X: M as N; }\n  classify B of any exception { X: any exception as Failed; }\n  classify C of M? { Has: M? as M; Rest: M? as else; }\n  classify D of M? { Has: M? as M; Gone: M? as none; }",
                vec![],
            ),
        ];
    for (name, written, want) in cases {
        t.case(name, || {
            assert_eq!(lines_of(&classified(written), NARROWED), want);
        });
    }
    t.case(
        "位置は、`T` の型の式の、最初の字句。重さは error",
        || {
            let got = parse_with(
                &[(
                    PATH,
                    &classified("classify C of M { Other: M as string[]; }"),
                )],
                &[],
            );
            let found: Vec<_> = got.iter().filter(|d| d.code == NARROWED).collect();
            assert_eq!(found.len(), 1, "{got:?}");
            let range = found[0].range.as_ref().expect("a range");
            assert_eq!(
                (range.start.line, range.start.col, range.end.col),
                (19, 33, 39)
            );
            assert!(found[0].severity == Severity::Error && !found[0].message.is_empty());
        },
    );
    t.case("語彙のファイルの classify も見る", || {
        let got = parse_with(
            &[],
            &[(
                PATH,
                "model M { }\nmodel N { }\nclassify C of M { Other: M as N; }\n",
            )],
        );
        assert_eq!(
            got.iter().filter(|d| d.code == NARROWED).count(),
            1,
            "{got:?}"
        );
    });
    t.case("並び: `CLS_REQ5` の後ろ、`CLS_REQ7` の前。一つの classify の中は、`CLS_REQ11` と合わせて、書いた順", || {
            let got = parse_with(
                &[(
                    PATH,
                    &classified("classify R of M { B; Rest: M as else; }\n  classify C of string { A: N as \"abc\", string as 1; B: string as \"x\"; }"),
                )],
                &[],
            );
            let codes: Vec<(&str, i64)> = got
                .iter()
                .map(|d| (d.code.as_str(), d.range.as_ref().expect("a range").start.line))
                .collect();
            assert_eq!(
                codes,
                [(STRAY, 20), (UNDIVIDED, 20), (NARROWED, 20), (UNDIVIDED, 20), (REST, 19)]
            );
        });
}

pub(super) fn analyzer_req51(t: &mut Suite) {
    t.case(
        "開いた型は、リテラルの型で分けられない",
        || {
            let pairs = [
                ("string", "\"abc\""),
                ("int", "0"),
                ("float", "0.5"),
                ("string?", "\"abc\""),
                ("unknown", "true"),
            ];
            assert_eq!(judged(&pairs, UNDIVIDED), [0, 1, 2, 3, 4]);
        },
    );
    t.case(
        "`boolean` と、その値のアームを持つ union は、分けられる。リテラルでない型は、見ない",
        || {
            let pairs = [
                ("boolean", "true"),
                ("boolean?", "false"),
                ("Sev", "\"error\""),
                ("Sev?", "\"error\""),
                ("Word", "\"x\""),
                ("string", "Email"),
            ];
            assert_eq!(judged(&pairs, UNDIVIDED), Vec::<usize>::new());
        },
    );
    t.case(
        "`CLS_REQ6` の診断になるリテラルの型は、診断にしない",
        || {
            let pairs = [
                ("boolean", "1"),
                ("Sev", "\"info\""),
                ("M", "\"a\""),
                ("Word", "\"y\""),
            ];
            assert_eq!(judged(&pairs, UNDIVIDED), Vec::<usize>::new());
            assert_eq!(judged(&pairs, NARROWED), [0, 1, 2, 3]);
        },
    );
    t.case(
        "`S` が、代わりを含めば、診断にしない",
        || {
            let pairs = [("Nope", "\"a\""), ("Nope?", "1")];
            assert_eq!(judged(&pairs, UNDIVIDED), Vec::<usize>::new());
        },
    );
    t.case("状態の分類の `S` は、`X` の指す state の型。見ない classify は、`CLS_REQ6` と同じ", || {
            let written = "classify A of token { In: token as \"a\"; }\n  classify B of never { X: M as \"a\"; }";
            assert_eq!(lines_of(&classified(written), UNDIVIDED), vec![19]);
        });
    t.case(
        "位置は、`T` の型の式の、最初の字句。重さは error",
        || {
            let got = parse_with(
                &[(
                    PATH,
                    &classified("classify C of string { Abc: string as \"abc\"; }"),
                )],
                &[],
            );
            let found: Vec<_> = got.iter().filter(|d| d.code == UNDIVIDED).collect();
            assert_eq!(found.len(), 1, "{got:?}");
            let range = found[0].range.as_ref().expect("a range");
            assert_eq!(
                (range.start.line, range.start.col, range.end.col),
                (19, 41, 46)
            );
            assert!(found[0].severity == Severity::Error && !found[0].message.is_empty());
        },
    );
    t.case("語彙のファイルの classify も見る", || {
        let got = parse_with(
            &[],
            &[(PATH, "classify C of string { A: string as \"a\"; }\n")],
        );
        assert_eq!(
            got.iter().filter(|d| d.code == UNDIVIDED).count(),
            1,
            "{got:?}"
        );
    });
}

pub(super) fn analyzer_req52(t: &mut Suite) {
    t.case(
            "`name`、`span`（説明のコメントは、入らない）、`type`。`decorators` は、空で、`project` は、持たない",
            || {
                let ambient = "ambient limit: M?;";
                let content = format!(
                    "namespace a {{\n  model M {{ id: string; }}\n  /** 説明 */\n  {ambient}\n}}\n"
                );
                let got = ir(&content);
                assert_eq!(
                    ambients(&got, "a"),
                    [&Ambient {
                        name: "a.limit".to_string(),
                        description: Some(prose("説明", "説明")),
                        decorators: vec![],
                        span: span_of(PATH, &content, ambient),
                        project: None,
                        type_: optional_type(ref_type("a.M")),
                    }]
                );
            },
        );
    t.case(
        "デコレータを付けた宣言の `span` は、最初のデコレータから。`decorators` に適用が入る",
        || {
            let ambient = "@tag()\nambient label: string;";
            let content = format!("decorator tag for ambient;\n/** 説明 */\n{ambient}\n");
            let got = ir(&content);
            let found = ambients(&got, "");
            assert_eq!(found[0].span, span_of(PATH, &content, ambient));
            assert_eq!(found[0].decorators.len(), 1);
            assert_eq!(found[0].decorators[0].decorator, "tag");
        },
    );
    t.case("宣言のない名前の型は、代わり", || {
        let got = ir("ambient label: Nope[];\n");
        assert_eq!(
            ambients(&got, "")[0].type_,
            array_type(ref_type(MISSING_TYPE))
        );
    });
    t.case("IR の並びは、ほかの種類の宣言と合わせて、書いた順。`ambient` の scalar は、scalar", || {
            let got = ir("state s: single<string>;\nambient x: string;\nscalar S extends string;\nambient scalar E;\nambient y: E;\n");
            assert_eq!(decl_names(&got, ""), ["s", "x", "S", "E", "y"]);
            assert_eq!(ambients(&got, "").len(), 2);
        });
    t.case(
        "語彙のファイルの宣言も入る。頭に誤りのある宣言は、入らない",
        || {
            let got = analyzed(
                &[(PATH, "ambient x string;\nambient y: string;\n")],
                &[(HTTP, "ambient z: string;\n")],
            )
            .program;
            assert_eq!(decl_names(&got, ""), ["y", "z"]);
        },
    );
}

pub(super) fn analyzer_req53(t: &mut Suite) {
    t.case(
            "`name`、`span`（説明のコメントは、入らない）、`params`、`returns`、`state`。`carried.calls` と `decorators` は、空で、`project` は、持たない",
            || {
                let read = "read fn byId(key: string, @tag() row: M): M? reads rows;";
                let content = format!(
                    "namespace a {{\n  decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\n  model M {{ id: string; }}\n  state rows: list<M>;\n  /** 説明 */\n  {read}\n}}\n"
                );
                let got = ir(&content);
                assert_eq!(
                    reads(&got, "a"),
                    [&Read { uses: Vec::new(),
                        name: "a.byId".to_string(),
                        description: Some(prose("説明", "説明")),
                        decorators: vec![],
                        span: span_of(PATH, &content, read),
                        project: None,
                        implicit: false,
                        params: vec![
                            OpParam {
                                name: "key".to_string(),
                                type_: core_type(CoreName::String),
                                decorators: vec![],
                                span: span_of(PATH, &content, "key: string"),
                            },
                            OpParam {
                                name: "row".to_string(),
                                type_: ref_type("a.M"),
                                decorators: vec![tagged("a.tag", &content, "@tag() row: M")],
                                span: span_of(PATH, &content, "@tag() row: M"),
                            },
                        ],
                        returns: optional_type(ref_type("a.M")),
                        state: Some("a.rows".to_string()),
                        carried: CarriedCalls { calls: vec![] },
                    }]
                );
            },
        );
    t.case(
            "`implicit` を書いた read は、`implicit` が真で、`state` を持たない。`span` は、`implicit` から",
            || {
                let read = "implicit read fn current(): string;";
                let content = format!("/** 説明 */\n{read}\n");
                let got = ir(&content);
                let found = reads(&got, "");
                assert!(found[0].implicit);
                assert_eq!(found[0].state, None);
                assert_eq!(found[0].span, span_of(PATH, &content, read));
            },
        );
    t.case(
            "デコレータを付けた宣言の `span` は、最初のデコレータから",
            || {
                let read = "@tag()\nread fn all(): string[] reads rows;";
                let content = format!("decorator tag for op, field, param, case, model, scalar, union, state, exception, effect, read, classify, decorator;\nstate rows: list<string>;\n{read}\n");
                let got = ir(&content);
                assert_eq!(reads(&got, "")[0].span, span_of(PATH, &content, read));
            },
        );
    t.case(
            "戻り値を書かないか、`void` か `never` を書いた read の `returns` は、代わり。宣言のない名前の型も、代わり",
            || {
                let got = ir("state rows: list<string>;\nread fn a(): reads rows;\nread fn b(): void reads rows;\nread fn c(): never reads rows;\nimplicit read fn d(): void;\nread fn e(): Nope[] reads rows;\n");
                let returns: Vec<&Type> = reads(&got, "").iter().map(|read| &read.returns).collect();
                assert_eq!(
                    returns,
                    [
                        &ref_type(MISSING_TYPE),
                        &ref_type(MISSING_TYPE),
                        &ref_type(MISSING_TYPE),
                        &ref_type(MISSING_TYPE),
                        &array_type(ref_type(MISSING_TYPE)),
                    ]
                );
            },
        );
    t.case(
            "`reads` の先が、state を指さなければ、`state` は、代わり: 宣言のない名前、state でない宣言、宣言の先を辿る名前、頭に誤りのある state",
            || {
                let got = ir("model M { }\nstate rows: list<M>;\nstate broken list<M>;\nread fn a(): M reads nope;\nread fn b(): M reads M;\nread fn c(): M reads rows.put;\nread fn d(): M reads broken;\n");
                let found: Vec<Option<&str>> =
                    reads(&got, "").iter().map(|read| read.state.as_deref()).collect();
                assert_eq!(found, [Some(MISSING_STATE); 4]);
            },
        );
    t.case(
            "修飾した名前は、その名前空間の state。同じ名前の宣言が、いくつもあれば、先頭に書いたもの",
            || {
                let got = ir("namespace b { state rows: list<string>; }\nnamespace a {\n  model twice { }\n  state twice: list<string>;\n  state once: list<string>;\n  state once: nullable<string>;\n  read fn r(): string reads b.rows;\n  read fn s(): string reads twice;\n  read fn t(): string reads once;\n}\n");
                let found: Vec<Option<&str>> =
                    reads(&got, "a").iter().map(|read| read.state.as_deref()).collect();
                assert_eq!(found, [Some("b.rows"), Some(MISSING_STATE), Some("a.once")]);
            },
        );
    t.case("IR の並びは、ほかの種類の宣言と合わせて、書いた順", || {
            let got = ir("state s: list<string>;\nread fn r(): string[] reads s;\nscalar S extends string;\nimplicit read fn q(): S;\n");
            assert_eq!(decl_names(&got, ""), ["s", "r", "S", "q"]);
        });
    t.case(
            "語彙のファイルの宣言も入る。頭に誤りのある宣言は、入らない",
            || {
                let got = analyzed(
                    &[(PATH, "state s: list<string>;\nread fn x() string reads s;\nread fn y(): string reads s;\n")],
                    &[(HTTP, "implicit read fn z(): string;\n")],
                )
                .program;
                assert_eq!(decl_names(&got, ""), ["s", "y", "z"]);
            },
        );
}

pub(super) fn analyzer_req54(t: &mut Suite) {
    t.case(
            "read: 戻り値を書かないものは、位置が、宣言の名前。`void` と `never` は、その語",
            || {
                assert_diagnostics(
                    "state rows: list<string>;\nread fn none1(): reads rows;\nread fn void1(): void reads rows;\nread fn never1(): never reads rows;\nimplicit read fn void2(): void;\nread fn fine(): string[] reads rows;\nimplicit read fn fine2(): string;\n",
                    &[
                        spans(RESULT, 2, 9, 5),
                        spans(RESULT, 3, 18, 4),
                        spans(RESULT, 4, 19, 5),
                        spans(RESULT, 5, 27, 4),
                    ],
                );
            },
        );
    t.case(
            "効果: `never` は、その語。型の式は、最初の字句。書かないものと `void` は、診断にしない",
            || {
                assert_diagnostics(
                    "model M { }\nstate rows: list<M>;\neffect fn typed(m: M): M[] effects rows.post;\neffect fn never1(m: M): never effects rows.post;\nimplicit effect fn typed2(): single<M>;\nnamespace n { model N { } }\neffect fn far(m: M): n.N effects rows.post;\neffect fn fine(m: M): effects rows.post;\neffect fn fine2(m: M): void effects rows.post;\nimplicit effect fn fine3();\nimplicit effect fn fine4(): void;\n",
                    &[
                        spans(RESULT, 3, 24, 1),
                        spans(RESULT, 4, 25, 5),
                        spans(RESULT, 5, 30, 6),
                        spans(RESULT, 7, 22, 3),
                    ],
                );
            },
        );
    t.case("`fn` の戻り値は、見ない", || {
        assert_diagnostics(
            "exception Gone;\nfn a();\nfn b(): void;\nfn c(): never throws Gone;\n",
            &[],
        );
    });
    t.case(
            "並びは、仕様のファイル、語彙のファイルの順で、`ANALYZER_REQ47` の診断の後ろ",
            || {
                let got = parse_with(
                    &[(PATH, "state rows: list<string>;\nread fn r(): void reads rows;\nmodel M { }\nclassify K of M { R: M as else; }\neffect fn e(): string effects rows.post;\n")],
                    &[(HTTP, "implicit read fn z(): void;\n")],
                );
                let found: Vec<(&str, &str, i64)> = got
                    .iter()
                    .map(|d| {
                        let range = d.range.as_ref().expect("a range");
                        (d.code.as_str(), d.file.as_deref().unwrap_or(""), range.start.line)
                    })
                    .collect();
                assert_eq!(
                    found,
                    [
                        (REST, PATH, 4),
                        (RESULT, PATH, 2),
                        (RESULT, PATH, 5),
                        (RESULT, HTTP, 1),
                    ]
                );
            },
        );
}
