//! `Requirement.CLI_REQ13` のケース。

use super::*;

pub(super) fn cli_req13(t: &mut Suite) {
    t.case(
        "成功で、診断がなければ、標準出力に、件数の行だけ",
        || {
            let p = Project::new();
            p.file("a.hozo", "");
            p.build(vec![]).assert_passed("0 errors, 0 warnings\n");
        },
    );

    t.case(
        "成功なら、標準出力に、warning を一行ずつと、件数の行",
        || {
            let got = Project::new().build(vec![
                warning("WIRE_REQ6", "束縛が多い", Some("spec/b.hozo"), at(12, 3)),
                warning(
                    "DOC_REQ1",
                    "説明がない",
                    Some("spec/a.hozo"),
                    span((42, 5), (44, 1)),
                ),
            ]);
            got.assert_passed(
                "spec/a.hozo:42:5: warning[DOC_REQ1]: 説明がない\n\
                 spec/b.hozo:12:3: warning[WIRE_REQ6]: 束縛が多い\n\
                 0 errors, 2 warnings\n",
            );
        },
    );

    t.case("成功で、warning が一つ", || {
        let got = Project::new().build(vec![warning(
            "DOC_REQ1",
            "説明がない",
            Some("a.hozo"),
            at(1, 1),
        )]);
        got.assert_passed("a.hozo:1:1: warning[DOC_REQ1]: 説明がない\n0 errors, 1 warning\n");
    });

    t.case("例外 CheckFailed なら、標準エラーに、warning も含めて、一行ずつと、件数の行", || {
            let got = Project::new().build(vec![
                error("DISJ_REQ3", "disjoint で、二つのアームが、同じ状態 store.orders に、効果を持つ", Some("examples/orders.hozo"), span((42, 5), (42, 13))),
                warning("DOC_REQ1", "説明がない", Some("examples/orders.hozo"), at(7, 1)),
            ]);
            got.assert_failed(
                1,
                "examples/orders.hozo:7:1: warning[DOC_REQ1]: 説明がない\n\
                 examples/orders.hozo:42:5: error[DISJ_REQ3]: disjoint で、二つのアームが、同じ状態 store.orders に、効果を持つ\n\
                 1 error, 1 warning\n",
            );
        });

    t.case("例外 ConfigInvalid なら、標準エラーに、一行ずつと、件数の行", || {
            let got = Project::new().build(vec![
                error("SYN_REQ3", "読めない", Some("a.hozo"), at(2, 4)),
                error("MAN_REQ1", "マニフェストが読めない", Some("plugins/x/hozo-plugin.toml"), None),
                warning("DOC_REQ1", "説明がない", Some("a.hozo"), at(1, 1)),
                error("CFG_REQ5", "2 番目の [[emit]]（namespace = \"server\"）に out がない", Some("hozo.toml"), None),
            ]);
            got.assert_failed(
                2,
                "a.hozo:1:1: warning[DOC_REQ1]: 説明がない\n\
                 a.hozo:2:4: error[SYN_REQ3]: 読めない\n\
                 hozo.toml: error[CFG_REQ5]: 2 番目の [[emit]]（namespace = \"server\"）に out がない\n\
                 plugins/x/hozo-plugin.toml: error[MAN_REQ1]: マニフェストが読めない\n\
                 3 errors, 1 warning\n",
            );
        });

    t.case(
        "位置がなければ「ファイル: 」、ファイルもなければ「hozoc: 」で始まる",
        || {
            let got = Project::new().build(vec![
                warning("DOC_REQ1", "位置がある", Some("a.hozo"), at(3, 14)),
                warning("DOC_REQ2", "位置がない", Some("a.hozo"), None),
                warning("IO_REQ1", "ファイルがない", None, None),
            ]);
            got.assert_passed(
                "hozoc: warning[IO_REQ1]: ファイルがない\n\
                 a.hozo: warning[DOC_REQ2]: 位置がない\n\
                 a.hozo:3:14: warning[DOC_REQ1]: 位置がある\n\
                 0 errors, 3 warnings\n",
            );
        },
    );

    t.case(
        "設定の診断は、標準エラーに、「hozo.toml: error[CFG_REQ3]: メッセージ」の一行",
        || {
            let p = Project::new();
            p.file("hozo.toml", BROKEN_TOML);
            let got = p.build(vec![]);
            assert_eq!((got.code, got.stdout.as_str()), (2, ""), "{got:?}");
            let lines: Vec<&str> = got.stderr.split('\n').collect();
            assert_eq!(lines.len(), 3, "{got:?}");
            assert!(
                lines[0].starts_with(CONFIG_LINE) && lines[0].len() > CONFIG_LINE.len(),
                "{got:?}"
            );
            assert_eq!(lines[1], "1 error, 0 warnings", "{got:?}");
            assert_eq!(lines[2], "", "{got:?}");
        },
    );
}
