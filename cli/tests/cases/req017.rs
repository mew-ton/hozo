//! `Requirement.CLI_REQ17` のケース。

use super::*;

pub(super) fn cli_req17(t: &mut Suite) {
    use Severity::{Error, Warning};
    const VOCABULARY: &str = "hozo:plugin/golang/spec/v.hozo";

    /// 送った `emit` の、出力ごとの、トランスパイラ、名前空間、置き場、対象のファイル。
    fn outputs(order: &Order) -> Vec<(Vec<String>, &str, &str, Vec<&str>)> {
        let outputs = order.request.outputs.iter();
        outputs
            .map(|output| {
                let view = &output.view;
                let files = view.files.iter().map(String::as_str).collect();
                (
                    output.transpilers.clone(),
                    view.viewer.as_str(),
                    view.config.dir.as_str(),
                    files,
                )
            })
            .collect()
    }
    /// 一度走らせて、送った `emit` を取り、その応答を `files`（出力ごとの `path` と `content`）にして、もう一度走らせる。
    fn rerun(p: &Project, files: &[&[(&str, &str)]]) -> Outcome {
        let first = p.build_whole();
        let order = &first.asked[0].2[0];
        p.asked.borrow_mut().answers = vec![answered(order, files)];
        p.build_whole()
    }

    t.case("契約の名前空間は、出力にしない", || {
        let p = emitting(&[("b", "gen/b"), ("a", "gen/a")]);
        p.manifest(
            "plugins/golang/hozo-plugin.toml",
            &format!("contracts = [\"b\"]\n{GO}"),
        );
        let got = p.build_whole();
        assert_eq!(got.asked.len(), 1, "{got:?}");
        let (_, spec, orders, _) = &got.asked[0];
        let names: Vec<&str> = spec.namespaces.0.keys().map(String::as_str).collect();
        assert_eq!(names, ["a"]);
        let viewers: Vec<&str> = outputs(&orders[0]).iter().map(|one| one.1).collect();
        assert_eq!(viewers, ["a"]);
    });
    t.case(
        "error がなければ、一度、頼む。渡すもの",
        || {
            let got = emitting(&[("b", "gen/b"), ("a", "gen/a")]).build_whole();
            got.assert_passed("0 errors, 0 warnings\n");
            assert_eq!(got.asked.len(), 1, "{got:?}");
            let (plugins, spec, orders, files) = &got.asked[0];
            let golang = Plugin {
                name: "golang".to_string(),
                manifest: "plugins/golang/hozo-plugin.toml".to_string(),
                wasm: "plugins/golang/plugin.wasm".to_string(),
                namespaces: vec![],
            };
            assert_eq!(plugins, &vec![golang.clone()]);
            assert_eq!(spec.version, ir_version());
            let names: Vec<&str> = spec
                .program
                .namespaces
                .iter()
                .map(|n| n.name.as_str())
                .collect();
            assert_eq!(names, ["", "a", "b", "go"]);
            let dirs = |name: &str| -> Vec<(i64, &str)> {
                let configs = spec.namespaces.0[name].iter();
                configs
                    .map(|config| (config.index, config.dir.as_str()))
                    .collect()
            };
            assert_eq!(spec.namespaces.0.len(), 2);
            assert_eq!(
                (dirs("a"), dirs("b")),
                (vec![(2, "gen/a")], vec![(1, "gen/b")])
            );
            assert_eq!(files, &["a.hozo", "b.hozo", VOCABULARY]);
            assert_eq!(orders.len(), 1);
            assert_eq!(orders[0].plugin, golang);
            assert_eq!(orders[0].request.protocol, ir_version());
            assert_eq!(&orders[0].request.spec, spec);
            let read = vec!["a.hozo", "b.hozo", VOCABULARY];
            let go = vec!["go".to_string()];
            assert_eq!(
                outputs(&orders[0]),
                [
                    (go.clone(), "b", "gen/b", read.clone()),
                    (go, "a", "gen/a", read)
                ]
            );
        },
    );
    t.case("出力は、単位の順に、名前空間を、IR の順に。対象のファイルは、in に合うものと、語彙のファイル", || {
            let p = emitting(&[]);
            p.file("hozo.toml", "[hozo]\nplugin_dirs = [\"plugins\"]\n\n[[emit]]\nnamespace = \"b\"\ntranspilers = [\"go\"]\nout = \"gen/b\"\nin = [\"b.hozo\"]\n\n[[emit]]\nnamespace = \"a\"\ntranspilers = [\"go\"]\nout = \"gen/a\"\n")
                .file("a.hozo", "namespace a.x {\n  /** m */\n  export model M { x: string; }\n}\nnamespace a {\n  /** m */\n  export model M { x: string; }\n}\n");
            let got = p.build_whole();
            got.assert_passed("0 errors, 0 warnings\n");
            let go = vec!["go".to_string()];
            let read = vec!["a.hozo", "b.hozo", VOCABULARY];
            assert_eq!(
                outputs(&got.asked[0].2[0]),
                [
                    (go.clone(), "b", "gen/b", vec!["b.hozo", VOCABULARY]),
                    (go.clone(), "a", "gen/a", read.clone()),
                    (go, "a.x", "gen/a/x", read),
                ]
            );
        });
    t.case("error があれば、頼まない", || {
        let asked = |parsed: Vec<Diagnostic>| {
            let got = emitting(&[("a", "gen/a")]).build(parsed);
            (got.code, got.asked.len())
        };
        assert_eq!(asked(vec![coded(Warning, "SYN_REQ3")]), (0, 1));
        assert_eq!(asked(vec![coded(Error, "SYN_REQ3")]), (1, 0));
        let p = emitting(&[("a", "gen/a")]);
        p.file(
            "hozo.toml",
            "[hozo]\nplugin_dirs = [\"plugins\"]\nunknown = 1\n",
        );
        let got = p.build(vec![]);
        assert_eq!((got.code, got.asked.len()), (2, 0), "{got:?}");
    });
    t.case(
        "プラグインの診断は、設定と仕様の診断と合わせて、並べる",
        || {
            let p = emitting(&[("a", "gen/a")]);
            p.asked.borrow_mut().diagnostics = vec![
                warning("PLG_REQ4", "go: 後", Some("b.hozo"), at(1, 1)),
                warning("GO_REQ1", "前", Some("a.hozo"), at(1, 1)),
            ];
            let got = p.build(vec![warning("DOC_REQ1", "中", Some("a.hozo"), at(2, 1))]);
            got.assert_passed(
                "a.hozo:1:1: warning[GO_REQ1]: 前\n\
                 a.hozo:2:1: warning[DOC_REQ1]: 中\n\
                 b.hozo:1:1: warning[PLG_REQ4]: go: 後\n\
                 0 errors, 3 warnings\n",
            );
            p.asked.borrow_mut().diagnostics =
                vec![error("GO_REQ1", "誤り", Some("a.hozo"), at(1, 1))];
            let got = p.build(vec![]);
            assert_eq!(
                (got.code, got.stderr.as_str()),
                (1, "a.hozo:1:1: error[GO_REQ1]: 誤り\n1 error, 0 warnings\n"),
                "{got:?}"
            );
        },
    );
    t.case(
        "置き場の下のファイルは、通る。--no-emit は、書かない",
        || {
            let p = emitting(&[("a", "gen/a"), ("b", "gen/b")]);
            let got = rerun(&p, &[&[("gen/a/x.go", "1")], &[("gen/b/x.go", "2")]]);
            got.assert_passed("0 errors, 0 warnings\n");
            assert!(!p.root.join("gen").exists());
        },
    );
    t.case("二つのトランスパイラが、同じ path のファイルを返せば、warning の診断 CFG_REQ1 を出して、後のものを書く", || {
            let p = emitting(&[]);
            p.file("hozo.toml", "[hozo]\nplugin_dirs = [\"plugins\"]\n\n[[emit]]\nnamespace = \"a\"\ntranspilers = [\"go\", \"go-more\"]\nout = \"gen/a\"\n")
                .manifest("plugins/golang/hozo-plugin.toml", &format!("{GO}\n[[transpiler]]\nname = \"go-more\"\nlanguage = \"go\"\nrequires = [\"go\"]\n"));
            let first = p.build_whole();
            first.assert_passed("0 errors, 0 warnings\n");
            let mut answer = answered(&first.asked[0].2[0], &[&[("gen/a/x.go", "1")]]);
            let mut twice = answer.response.outputs[0].results[0].clone();
            twice.files[0].content = "2".to_string();
            answer.response.outputs[0].results.push(twice);
            p.asked.borrow_mut().answers = vec![answer];
            let warned = "gen/a/x.go: warning[CFG_REQ1]: gen/a/x.go に二つ以上の出どころが書こうとした: トランスパイラ go（1 番目の [[emit]] の名前空間 a）、トランスパイラ go-more（1 番目の [[emit]] の名前空間 a）\n0 errors, 1 warning\n";
            p.build_whole().assert_passed(warned);
            p.emit_whole().assert_passed(&format!("{warned}written: gen/a/x.go\n"));
            assert_eq!(fs::read_to_string(p.root.join("gen/a/x.go")).unwrap(), "2");
        });
    t.case("例外は、そのまま投げる: 終了コード 70 で、標準エラーに、プラグインと理由", || {
            let p = emitting(&[("a", "gen/a")]);
            *p.crashed.borrow_mut() = Some(Crashed {
                plugin: "golang".to_string(),
                reason: "止まった".to_string(),
            });
            let got = p.build_whole();
            let want = "hozoc: hozo.plugin_host.Crashed: golang: 止まった\n";
            assert_eq!((got.code, got.stdout.as_str(), got.stderr.as_str()), (70, "", want));
            let p = emitting(&[("a", "gen/a")]);
            let q = emitting(&[("a", "gen/a")]);
            *q.malformed.borrow_mut() = Some(MalformedOutput {
                plugin: "golang".to_string(),
                reason: "JSON でない".to_string(),
            });
            let got = q.build_whole();
            let want = "hozoc: hozo.plugin_host.MalformedOutput: golang: JSON でない\n";
            assert_eq!((got.code, got.stdout.as_str(), got.stderr.as_str()), (70, "", want));
            let got = rerun(&p, &[&[("gen/b/x.go", "1")]]);
            let want = "hozoc: hozo.transpile.MalformedOutput: golang: PLG_REQ1: files の path \"gen/b/x.go\" が、1 番目の [[emit]] の名前空間 a の出力先 gen/a の下にない\n";
            assert_eq!((got.code, got.stdout.as_str(), got.stderr.as_str()), (70, "", want));
        });
}
