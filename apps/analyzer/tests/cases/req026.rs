//! `Requirement.ANALYZER_REQ26` のケース。

use super::*;

pub(super) fn analyzer_req26(t: &mut Suite) {
    t.case(
        "誤りのない仕様: IR と、空の診断を返す",
        || {
            let content = "scalar S extends string;\n";
            let got = analyzed(&[(PATH, content)], &[]);
            assert_eq!(got.diagnostics, []);
            assert_eq!(
                scalars(&got.program, ""),
                [&plain_scalar(
                    "S",
                    span_of(PATH, content, "scalar S extends string;"),
                    Some(core_type(CoreName::String)),
                )]
            );
        },
    );
    t.case(
        "構文の誤りのある宣言があっても、IR を返す: ほかの宣言は、IR に入る",
        || {
            let got = analyzed(
                &[(PATH, "scalar A extends ;\nscalar B extends string;\n")],
                &[],
            );
            assert_eq!(codes(&got.diagnostics), [SYN]);
            let program = got.program;
            let names: Vec<&str> = scalars(&program, "")
                .iter()
                .map(|s| s.name.as_str())
                .collect();
            assert_eq!(names, ["B"]);
        },
    );
    t.case(
        "名前の誤りと、型の誤りがあっても、IR を返す: 誤りのある宣言も、IR に入る",
        || {
            let got = analyzed(
                &[(PATH, "scalar A extends Nope;\nscalar B extends string[];\n")],
                &[],
            );
            assert_eq!(codes(&got.diagnostics), [MISSING, BASE]);
            let program = got.program;
            let names: Vec<&str> = scalars(&program, "")
                .iter()
                .map(|s| s.name.as_str())
                .collect();
            assert_eq!(names, ["A", "B"]);
        },
    );
    t.case("診断は、op `parse` が返すものと同じ", || {
            let vocabulary = [(HTTP, "namespace http {\n  scalar V extends Gone;\n}\n")];
            for content in [
                "",
                "scalar S extends string;\n",
                "scalar A extends ;\nmodel M { x: Nope; }\nscalar B extends B;\nexception E;\nmodel T { e: E; }\nmodel T { }\n",
            ] {
                let files = [(PATH, content)];
                assert_eq!(
                    analyzed(&files, &vocabulary).diagnostics,
                    parse_with(&files, &vocabulary),
                    "{content}"
                );
            }
        });
}
