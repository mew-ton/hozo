//! `Requirement.LINT_REQ4` のケース。

use super::*;

pub(super) fn lint_req4(t: &mut Suite) {
    // 段ごとの、規則に反する仕様と、それを、読む側の仕様として確かめたときの、誤りのコード。
    let wired = |program: &Program| {
        let limits = Limits {
            max_bindings: 5,
            max_nesting: 3,
        };
        Lint.wired(&hozo_lint::ops(), program, &limits)
            .unwrap_or_else(|err| panic!("wired: want no error, got {err}"))
    };
    let branched = |program: &Program| {
        Lint.branched(&hozo_lint::ops(), program)
            .unwrap_or_else(|err| panic!("branched: want no error, got {err}"))
    };
    type Stage<'a> = &'a dyn Fn(&Program) -> Vec<LintError>;
    let stages: [(&str, Stage, &str, &[&str]); 7] = [
            (
                "declared",
                &declared,
                "namespace b {\n  model low { id: string; }\n}\n",
                &["NAME_REQ1"],
            ),
            (
                "classified",
                &classified,
                "namespace b {\n  classify Late of never { }\n}\n",
                &["CLS_REQ2"],
            ),
            (
                "decorated",
                &decorated,
                "namespace b {\n  exception Late;\n  decorator fn late(): catches Late recovers throws Late;\n}\n",
                &["DEC_REQ6"],
            ),
            (
                "stated",
                &stated,
                "namespace b {\n  exception E;\n  state items: list<string?>;\n  state one: single<string>;\n  effect fn all(row: string): throws E, E effects one.delete;\n}\n",
                &["STATE_REQ3", "STATE_REQ1", "REL_REQ1"],
            ),
            (
                "signed",
                &signed,
                "namespace b {\n  state one: single<string>;\n  fn idle(): string reads one {\n    return \"a\";\n  }\n}\n",
                &["READS_REQ2"],
            ),
            (
                "wired",
                &wired,
                "namespace b {\n  fn hidden(): string;\n  model Body { note: string; }\n  exception Odd(note: string): Body {\n    val note = \"a\";\n    return { note: note };\n  }\n  decorator fn late(next: fn) {\n    val unused = hidden();\n    next();\n  }\n  fn last() {\n    val unusedToo = hidden();\n  }\n}\n",
                &["WIRE_REQ4", "WIRE_REQ8", "WIRE_REQ8"],
            ),
            (
                "branched",
                &branched,
                "namespace b {\n  model Order { id: string; }\n  state orders: list<Order>;\n  effect fn touch(order: Order): effects orders.put;\n  fn last(z: Order) {\n    disjoint {\n      touch(z);\n      touch(z);\n    }\n  }\n}\n",
                &["DISJ_REQ3"],
            ),
        ];
    let codes = |errors: Vec<LintError>| -> Vec<String> {
        errors.iter().map(|error| error.code.clone()).collect()
    };
    for (name, stage, content, own) in stages {
        t.case(
            &format!("段 `{name}`: 別のプロジェクトから読んだ宣言は、単位にしない"),
            || {
                assert_eq!(codes(stage(&program_with(content, None, &[]))), own);
                let across = program_across("namespace a {\n  fn f();\n}\n", content);
                assert_eq!(stage(&across), vec![]);
            },
        );
    }
    t.case(
        "段 `stated`: 別のプロジェクトの `bind` は、IR になく、誤りにしない",
        || {
            let content = "namespace b {\n  state items: list<string>;\n  bind items to b.*;\n}\n";
            assert_eq!(
                codes(stated(&program_with(content, None, &[]))),
                ["BIND_REQ6"]
            );
            let across = program_across("namespace a {\n  fn f();\n}\n", content);
            assert_eq!(stated(&across), vec![]);
        },
    );
    t.case(
            "op `lint`: 別のプロジェクトの宣言からは、診断を作らない",
            || {
                let content = "namespace b {\n  model low { id: string; }\n  classify Late of never { }\n  fn hidden(): string;\n  fn last() {\n    val unusedToo = hidden();\n  }\n}\n";
                let limits = Limits {
                    max_bindings: 5,
                    max_nesting: 3,
                };
                let lint = |program: &Program| {
                    hozo_lint::ops()
                        .lint(program, &limits, &vec![], &emitting(vec![], &[]))
                        .unwrap_or_else(|err| panic!("lint: want no error, got {err}"))
                };
                assert_eq!(lint(&program_with(content, None, &[])).len(), 3);
                let across = program_across("namespace a {\n  fn f();\n}\n", content);
                assert_eq!(lint(&across), vec![]);
            },
        );
    t.case(
            "読む側の `export` の宣言が、別のプロジェクトの、`export` のない宣言を見せても、誤りにしない",
            || {
                let own = "namespace a {\n  @b.guard\n  export fn f();\n}\n";
                let other =
                    "namespace b {\n  exception X;\n  export decorator fn guard(): throws X;\n}\n";
                let alone = format!("{other}namespace a {{\n  @b.guard\n  export fn f();\n}}\n");
                assert_eq!(
                    codes(declared(&program_with(&alone, None, &[]))),
                    ["NS_REQ6"]
                );
                assert_eq!(declared(&program_across(own, other)), vec![]);
            },
        );
    t.case(
        "読む側の宣言を確かめるときは、別のプロジェクトの宣言を、名前から引く",
        || {
            let own =
                "namespace a {\n  fn f(): string {\n    b.fail();\n    return \"a\";\n  }\n}\n";
            let other =
                "namespace b {\n  export exception X;\n  export fn fail(): never throws X;\n}\n";
            let across = program_across(own, other);
            assert_errors(wired(&across), own, &[("WIRE_REQ9", "b.fail")]);
        },
    );
}
