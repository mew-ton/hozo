//! `Requirement.ANALYZER_REQ54` のケース。

use super::*;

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
