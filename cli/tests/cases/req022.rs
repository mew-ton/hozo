//! `Requirement.CLI_REQ22` のケース。

use super::*;

pub(super) fn cli_req22(t: &mut Suite) {
    const ANALYZE: [&str; 3] = ["coverage-analyze", "--coverage", "cover.out"];
    const TEST: &str = "gen/a/a_test.go";
    const MAP: &str = "gen/a/hozo-tests.go.json";
    const TESTS: &str =
        r#"{"tests":[{"name":"T","file":"gen/a/a_test.go","lines":{"start":3,"end":5}}]}"#;
    const COUNT: &str = "0 errors, 0 warnings\n";
    /// 名前空間 `a` の出力に、トランスパイラ `go` が、テストのファイルと、テスト `T`（3〜5 行目）の対応表を返すプロジェクト。
    /// プラグイン `golang` は、カバレッジを読める。カバレッジのファイルは、`cover.out`。
    fn tested() -> Project {
        let p = emitting(&[("a", "gen/a")]);
        p.manifest(
            "plugins/golang/hozo-plugin.toml",
            &format!("{GO}\n[coverage]\nenabled = true\n"),
        )
        .file("cover.out", "mode: set\n");
        let first = p.build_whole();
        let order = &first.asked[0].2[0];
        p.asked.borrow_mut().answers =
            vec![answered(order, &[&[(TEST, "package a\n"), (MAP, TESTS)]])];
        p
    }
    /// プラグイン `golang` が、`query` に、`TEST` の `lines` を実行済みと答える。
    fn replied(query: &Query, lines: &[(i64, i64)]) -> Covered {
        let lines = lines.iter().map(|&(start, end)| LineRange { start, end });
        Covered {
            answers: vec![Reply {
                query: query.clone(),
                response: CoverageResponse {
                    recognized: true,
                    files: vec![CoveredFile {
                        path: TEST.to_string(),
                        lines: lines.collect(),
                    }],
                },
            }],
            diagnostics: vec![],
        }
    }
    /// 一度走らせて、送った `coverage` を取り、その応答を `lines` にして、もう一度走らせる。
    fn analyzed(p: &Project, lines: &[(i64, i64)]) -> Outcome {
        let first = p.run_whole(&ANALYZE);
        *p.covered.borrow_mut() = replied(&first.queried[0][0], lines);
        p.run_whole(&ANALYZE)
    }

    t.case(
        "置き場が同じで、テストの行が実行済みなら、成功。ファイルは、書かない",
        || {
            let p = tested();
            p.emit_whole();
            fs::remove_file(p.root.join("gen/a/.hozoc-outputs.json")).unwrap();
            let got = analyzed(&p, &[(5, 9)]);
            got.assert_passed(&format!("{COUNT}ran: go: T\n"));
            assert!(!p.root.join("gen/a/.hozoc-outputs.json").exists());
        },
    );
    t.case("プラグインに渡すもの", || {
        let p = tested();
        p.emit_whole();
        let got = p.run_whole(&ANALYZE);
        assert_eq!(got.queried.len(), 1, "{got:?}");
        let [query] = &got.queried[0][..] else {
            panic!("{got:?}")
        };
        assert_eq!(query.plugin, got.asked[0].0[0]);
        let request = &query.request;
        assert_eq!(request.protocol, ir_version());
        let cover = p.root.join("cover.out").to_string_lossy().into_owned();
        assert_eq!(
            (
                request.coverage.path.as_str(),
                request.coverage.content.as_str()
            ),
            (cover.as_str(), "mode: set\n")
        );
        assert_eq!(request.files, [TEST]);
        let dirs: Vec<&str> = request.outputs.iter().map(|o| o.dir.as_str()).collect();
        assert_eq!(dirs, ["gen/a"]);
    });
    t.case(
        "カバレッジのファイルは、絶対パスでも渡せる",
        || {
            let p = tested();
            p.emit_whole();
            p.file("../far/cover.out", "far\n");
            let far = p.outside("far/cover.out");
            let got = p.run_whole(&["coverage-analyze", "--coverage", &far]);
            let coverage = &got.queried[0][0].request.coverage;
            assert_eq!(
                (coverage.path.as_str(), coverage.content.as_str()),
                (far.as_str(), "far\n")
            );
        },
    );
    t.case("置き場にないファイルと、中身の違うファイルは、TESTS_REQ2", || {
            let p = tested();
            let got = analyzed(&p, &[(3, 3)]);
            let hint = "（hozoc build をやり直して、テストを走らせ直す）";
            got.assert_failed(5, &format!(
                "{TEST}: error[TESTS_REQ2]: {TEST} が、置き場にない{hint}\n{MAP}: error[TESTS_REQ2]: {MAP} が、置き場にない{hint}\n2 errors, 0 warnings\n"
            ));
            assert!(!p.root.join("gen").exists());
            p.emit_whole();
            p.file(TEST, "package b\n");
            analyzed(&p, &[(3, 3)]).assert_failed(5, &format!(
                "{TEST}: error[TESTS_REQ2]: 置き場の {TEST} が、今の仕様から集めたものと違う{hint}\n1 error, 0 warnings\n"
            ));
            let order = p.asked.borrow().answers[0].order.clone();
            p.asked.borrow_mut().answers =
                vec![answered(&order, &[&[(TEST, "\u{fffd}"), (MAP, TESTS)]])];
            fs::write(p.root.join(TEST), [0xff]).unwrap();
            analyzed(&p, &[(3, 3)]).assert_failed(5, &format!(
                "{TEST}: error[TESTS_REQ2]: 置き場の {TEST} が、今の仕様から集めたものと違う{hint}\n1 error, 0 warnings\n"
            ));
            fs::remove_file(p.root.join(TEST)).unwrap();
            p.dir(TEST);
            analyzed(&p, &[(3, 3)]).assert_failed(5, &format!(
                "{TEST}: error[TESTS_REQ2]: {TEST} が、置き場にない{hint}\n1 error, 0 warnings\n"
            ));
        });
    t.case("カバレッジのファイルを読めなければ、TESTS_REQ3 で、プラグインに頼まない", || {
            let p = tested();
            p.emit_whole();
            fs::remove_file(p.root.join("cover.out")).unwrap();
            let got = p.run_whole(&ANALYZE);
            got.assert_failed(5, "cover.out: error[TESTS_REQ3]: カバレッジのファイル cover.out を読めない: no such file or directory\n1 error, 0 warnings\n");
            assert_eq!(got.queried, [vec![]]);
            fs::write(p.root.join("cover.out"), [0xff]).unwrap();
            p.run_whole(&ANALYZE).assert_failed(5, "cover.out: error[TESTS_REQ3]: カバレッジのファイル cover.out が、UTF-8 の文字列でない\n1 error, 0 warnings\n");
        });
    t.case("テストの行が実行済みでなければ、TESTS_REQ1", || {
            let p = tested();
            p.emit_whole();
            analyzed(&p, &[(1, 2), (6, 6)]).assert_failed(4, &format!(
                "{TEST}:3:1: error[TESTS_REQ1]: 求めるテスト go: T が、走っていない（カバレッジが、{TEST} の 3〜5 行目を、実行済みと言っていない）\n1 error, 0 warnings\n"
            ));
        });
    t.case(
        "プラグインの断った診断も、並べて出す",
        || {
            let p = tested();
            p.emit_whole();
            let first = p.run_whole(&ANALYZE);
            *p.covered.borrow_mut() = Covered {
                diagnostics: vec![
                    error("ZZZ", "後", Some("a.hozo"), at(1, 1)),
                    warning("AAA", "前", None, None),
                ],
                ..replied(&first.queried[0][0], &[(3, 3)])
            };
            p.run_whole(&ANALYZE).assert_failed(
                1,
                "hozoc: warning[AAA]: 前\na.hozo:1:1: error[ZZZ]: 後\n1 error, 1 warning\n",
            );
        },
    );
    t.case(
        "build と同じ診断に error があれば、プラグインに頼まず、求めるテストは、ない",
        || {
            let p = tested();
            let found = error("RES_REQ1", "ない", Some("a.hozo"), at(1, 1));
            let got = p.run_linted(&ANALYZE, vec![found], vec![]);
            got.assert_failed(
                1,
                "a.hozo:1:1: error[RES_REQ1]: ない\n1 error, 0 warnings\n",
            );
            assert_eq!((got.asked.len(), &got.queried), (0, &vec![vec![]]));
        },
    );
    t.case(
        "プラグインの例外は、そのまま投げる",
        || {
            let p = tested();
            p.emit_whole();
            *p.uncovered.borrow_mut() = Some(Crashed {
                plugin: "golang".to_string(),
                reason: "止まった".to_string(),
            });
            p.run_whole(&ANALYZE)
                .assert_failed(70, "hozoc: hozo.plugin_host.Crashed: golang: 止まった\n");
        },
    );
}
