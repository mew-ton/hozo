//! `Requirement.ANALYZER_REQ49` のケース。

use super::*;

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
