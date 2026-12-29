//! `Requirement.ANALYZER_REQ51` のケース。

use super::*;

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
