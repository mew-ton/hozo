//! `Requirement.CLI_REQ15` から `Requirement.CLI_REQ21` までのケース。

use super::*;

pub(super) fn cli_req15(t: &mut Suite) {
    /// トランスパイラ `go` と `go-b`（どちらも、ベース）を提供するプラグインのマニフェスト。
    const BASES: &str = "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n\n[[transpiler]]\nname = \"go-b\"\nlanguage = \"go\"\n";
    /// `head` の後ろに、`units` の（`namespace`、トランスパイラ）ごとの単位を並べた設定。
    fn config(head: &str, units: &[(&str, &str)]) -> String {
        let mut text = format!("[hozo]\nplugin_dirs = [\"plugins\"]\n{head}");
        for (index, (namespace, transpiler)) in units.iter().enumerate() {
            text += &format!("\n[[emit]]\nnamespace = \"{namespace}\"\ntranspilers = [\"{transpiler}\"]\nout = \"gen/{index}\"\n");
        }
        text
    }
    /// 語彙 `owned` を配るプラグイン。持ち主の設定は、`owner`（`None` なら、`hozo.toml` を置かない）。
    fn owned(p: &Project, owner: Option<&str>) {
        p.manifest("plugins/std/hozo-plugin.toml", BASES)
            .manifest(
                "plugins/owned/hozo-plugin.toml",
                "vocabulary = [\"o.hozo\"]\n",
            )
            .file(
                "plugins/owned/o.hozo",
                "namespace owned {\n  export model Thing { id: string; }\n}\n",
            )
            .file(
                "spec/a.hozo",
                "namespace a {\n  export fn f(id: string): owned.Thing;\n}\n",
            );
        if let Some(text) = owner {
            p.file("plugins/owned/hozo.toml", text);
        }
    }
    const OWNER: &str = "[hozo]\nplugin_dirs = [\"..\"]\n\n[[emit]]\nnamespace = \"owned\"\ntranspilers = [\"go\"]\nout = \"gen\"\n";
    const USING: &str = "namespace a {\n  export model Box { m: b.M; }\n}\nnamespace b {\n  export model M { id: string; }\n}\n";
    t.case(
            "使う宣言の名前空間を、同じベースで出力する単位がなければ、診断 CFG_REQ15: 設定のファイルを指し、終了コードは 2",
            || {
                let p = Project::new();
                p.manifest("plugins/std/hozo-plugin.toml", BASES)
                    .file("spec/a.hozo", USING)
                    .file("hozo.toml", &config("", &[("a", "go")]));
                let got = p.build_whole();
                assert_eq!(got.code, 2, "{got:?}");
                assert_eq!(got.stderr.matches("error[CFG_REQ15]").count(), 1, "{got:?}");
                assert!(got.stderr.contains("hozo.toml: error[CFG_REQ15]: 1 番目の [[emit]]"), "{got:?}");
                assert!(got.stderr.contains("b.M"), "{got:?}");
            },
        );
    t.case(
            "別のプロジェクトの宣言の置き場は、そのプロジェクトの単位",
            || {
                let p = Project::new();
                p.manifest("plugins/std/hozo-plugin.toml", BASES)
                    .file("spec/a.hozo", "namespace a {\n  export model In { token: r.Token; }\n}\n")
                    .file("hozo.toml", &config("projects = [\"../r\"]\n", &[("a", "go")]))
                    .file("../r/spec/r.hozo", "namespace r {\n  export model Token { id: string; }\n}\n")
                    .file("../r/hozo.toml", "[hozo]\n");
                let got = p.build_whole();
                assert_eq!(got.code, 2, "{got:?}");
                assert_eq!(got.stderr.matches("error[CFG_REQ15]").count(), 1, "{got:?}");
                assert!(got.stderr.contains("hozo.toml: error[CFG_REQ15]: 1 番目の [[emit]]"), "{got:?}");
                assert!(got.stderr.contains("r.Token") && got.stderr.contains("../r"), "{got:?}");
                let theirs = |transpiler: &str| {
                    format!("[hozo]\nplugin_dirs = [\"../root/plugins\"]\n\n[[emit]]\nnamespace = \"r\"\ntranspilers = [\"{transpiler}\"]\nout = \"gen\"\n")
                };
                p.file("../r/hozo.toml", &theirs("go-b"));
                assert_eq!(p.build_whole().stderr.matches("error[CFG_REQ15]").count(), 1);
                p.file("../r/hozo.toml", &theirs("go"));
                let got = p.build_whole();
                assert_eq!((got.code, got.stderr.as_str()), (0, ""), "{got:?}");
            },
        );
    t.case(
        "契約の名前空間の宣言は、どの単位の対象にもならない: その名前空間を出力する単位は、ない",
        || {
            let p = Project::new();
            p.manifest(
                "plugins/std/hozo-plugin.toml",
                &format!("contracts = [\"b\"]\n{BASES}"),
            )
            .file("spec/a.hozo", USING)
            .file("hozo.toml", &config("", &[("a", "go"), ("b", "go")]));
            let got = p.build_whole();
            assert_eq!(got.stderr.matches("error[CFG_REQ15]").count(), 1, "{got:?}");
        },
    );
    t.case(
        "同じベースの単位があれば、診断にしない。ベースが違えば、診断",
        || {
            let p = Project::new();
            p.manifest("plugins/std/hozo-plugin.toml", BASES)
                .file("spec/a.hozo", USING)
                .file("hozo.toml", &config("", &[("a", "go"), ("b", "go")]));
            let got = p.build_whole();
            assert_eq!((got.code, got.stderr.as_str()), (0, ""), "{got:?}");
            p.file("hozo.toml", &config("", &[("a", "go"), ("b", "go-b")]));
            let got = p.build_whole();
            assert_eq!(got.stderr.matches("error[CFG_REQ15]").count(), 1, "{got:?}");
        },
    );
    t.case(
            "読む側の単位は、in に依らず、語彙の名前空間の置き場になる",
            || {
                let p = Project::new();
                owned(&p, None);
                let unit = "\n[[emit]]\nnamespace = \"owned\"\ntranspilers = [\"go\"]\nout = \"gen/v\"\nin = [\"spec/*.hozo\"]\n";
                let text = config("vocabularies = [\"owned\"]\n", &[("a", "go")]);
                p.file("hozo.toml", &format!("{text}{unit}"));
                let got = p.build_whole();
                assert_eq!((got.code, got.stderr.as_str()), (0, ""), "{got:?}");
            },
        );
    t.case(
            "op の使う宣言は、単位の対象のファイルにある op のものだけを、確かめる",
            || {
                let p = Project::new();
                let unit = "\n[[emit]]\nnamespace = \"a\"\ntranspilers = [\"go\"]\nout = \"gen\"\nin = [\"spec/a.hozo\"]\n";
                p.manifest("plugins/std/hozo-plugin.toml", BASES)
                    .file("spec/a.hozo", "namespace a {\n  export model Own { id: string; }\n}\n")
                    .file("spec/more.hozo", "namespace a {\n  export fn f(m: b.M);\n}\nnamespace b {\n  export model M { id: string; }\n}\n")
                    .file("hozo.toml", &format!("[hozo]\nplugin_dirs = [\"plugins\"]\n{unit}"));
                let got = p.build_whole();
                assert_eq!((got.code, got.stderr.as_str()), (0, ""), "{got:?}");
            },
        );
    t.case(
            "op でない宣言の使う宣言は、単位の対象のファイルになくても、確かめる",
            || {
                let p = Project::new();
                let units = "\n[[emit]]\nnamespace = \"a\"\ntranspilers = [\"go\"]\nout = \"gen\"\nin = [\"spec/a.hozo\"]\n";
                p.manifest("plugins/std/hozo-plugin.toml", BASES)
                    .file("spec/a.hozo", "namespace a {\n  export model Own { id: string; }\n}\n")
                    .file("spec/more.hozo", "namespace a {\n  export model Box { m: b.M; }\n}\nnamespace b {\n  export model M { id: string; }\n}\n")
                    .file("hozo.toml", &format!("[hozo]\nplugin_dirs = [\"plugins\"]\n{units}"));
                let got = p.build_whole();
                assert_eq!(got.stderr.matches("error[CFG_REQ15]").count(), 1, "{got:?}");
                assert_eq!(got.stderr.lines().count(), 2, "{got:?}");
            },
        );
    t.case(
            "語彙の型は、語彙の持ち主（プラグインのディレクトリの hozo.toml）が、同じベースで出力していれば、読む側に単位がなくてよい",
            || {
                let p = Project::new();
                owned(&p, Some(OWNER));
                p.file("hozo.toml", &config("vocabularies = [\"owned\"]\n", &[("a", "go")]));
                let got = p.build_whole();
                assert_eq!((got.code, got.stderr.as_str()), (0, ""), "{got:?}");
            },
        );
    t.case(
            "持ち主に hozo.toml がないか、ベースが違うか、持ち主の単位が、語彙の名前空間を出力しなければ、診断",
            || {
                let other = OWNER.replace("\"go\"", "\"go-b\"");
                let elsewhere = OWNER.replace("namespace = \"owned\"", "namespace = \"a\"");
                for owner in [None, Some(other.as_str()), Some(elsewhere.as_str())] {
                    let p = Project::new();
                    owned(&p, owner);
                    p.file("hozo.toml", &config("vocabularies = [\"owned\"]\n", &[("a", "go")]));
                    let got = p.build_whole();
                    assert_eq!(got.code, 2, "{owner:?}: {got:?}");
                    assert_eq!(got.stderr.matches("error[CFG_REQ15]").count(), 1, "{owner:?}: {got:?}");
                    assert!(got.stderr.contains("owned.Thing"), "{owner:?}: {got:?}");
                }
            },
        );
    t.case(
            "設定に誤りのある持ち主は、置き場にしない。持ち主の設定の診断は、出さない",
            || {
                let broken = format!("{OWNER}\n[[emit]]\nnamespace = \"owned\"\ntranspilers = [\"nosuch\"]\nout = \"gen/other\"\n");
                let unread = format!("{OWNER}\n[nosuch]\n");
                for owner in [broken, unread] {
                    let p = Project::new();
                    owned(&p, Some(&owner));
                    p.file("hozo.toml", &config("vocabularies = [\"owned\"]\n", &[("a", "go")]));
                    let got = p.build_whole();
                    assert_eq!(got.code, 2, "{got:?}");
                    assert_eq!(got.stderr.lines().count(), 2, "{got:?}");
                    assert!(got.stderr.starts_with("hozo.toml: error[CFG_REQ15]"), "{got:?}");
                }
            },
        );
    t.case(
            "持ち主の単位のトランスパイラは、持ち主の plugin_dirs（持ち主のディレクトリから）と、HOZO_PLUGIN_PATH のディレクトリから探す",
            || {
                let p = Project::new();
                owned(&p, Some(&OWNER.replace("plugin_dirs = [\"..\"]", "plugin_dirs = [\"own\"]")));
                p.file("hozo.toml", &config("vocabularies = [\"owned\"]\n", &[("a", "go")]));
                let got = p.build_whole();
                assert_eq!(got.stderr.matches("error[CFG_REQ15]").count(), 1, "{got:?}");
                p.manifest("plugins/owned/own/std/hozo-plugin.toml", BASES);
                let got = p.build_whole();
                assert_eq!((got.code, got.stderr.as_str()), (0, ""), "{got:?}");
                let q = Project::new();
                q.dir("plugins")
                    .manifest("../env/std/hozo-plugin.toml", BASES)
                    .manifest("../env/owned/hozo-plugin.toml", "vocabulary = [\"o.hozo\"]\n")
                    .file("../env/owned/o.hozo", "namespace owned {\n  export model Thing { id: string; }\n}\n")
                    .file("../env/owned/hozo.toml", &OWNER.replace("plugin_dirs = [\"..\"]", "plugin_dirs = []"))
                    .file("spec/a.hozo", "namespace a {\n  export fn f(id: string): owned.Thing;\n}\n")
                    .file("hozo.toml", &config("vocabularies = [\"owned\"]\n", &[("a", "go")]));
                q.plugin_path(&q.outside("env"));
                let got = q.build_whole();
                assert_eq!((got.code, got.stderr.as_str()), (0, ""), "{got:?}");
            },
        );
    t.case(
            "同じ名前のプラグインは、持ち主の plugin_dirs のものを、HOZO_PLUGIN_PATH のものより先に選ぶ",
            || {
                let p = Project::new();
                owned(&p, Some(&OWNER.replace("plugin_dirs = [\"..\"]", "plugin_dirs = [\"plugins\"]")));
                p.manifest("plugins/owned/plugins/std/hozo-plugin.toml", "[[transpiler]]\nname = \"go-b\"\nlanguage = \"go\"\n")
                    .file("hozo.toml", &config("vocabularies = [\"owned\"]\n", &[("a", "go")]));
                p.plugin_path("plugins");
                let got = p.build_whole();
                assert_eq!(got.stderr.matches("error[CFG_REQ15]").count(), 1, "{got:?}");
            },
        );
    t.case(
        "持ち主の単位の in は、見ない: 対象のファイルは、そのプラグインの語彙のファイル",
        || {
            let p = Project::new();
            owned(&p, Some(&format!("{OWNER}in = [\"nowhere/*.hozo\"]\n")));
            p.file(
                "hozo.toml",
                &config("vocabularies = [\"owned\"]\n", &[("a", "go")]),
            );
            let got = p.build_whole();
            assert_eq!((got.code, got.stderr.as_str()), (0, ""), "{got:?}");
        },
    );
}

pub(super) fn cli_req16(t: &mut Suite) {
    /// 語彙 `http` を読む設定で、プラグイン `http` の `protocol` の行が `protocol` のときの、`MAN_REQ1` の診断の数と、終了コード。
    fn spoken(protocol: &str) -> (usize, i32) {
        let p = Project::new();
        p.file("hozo.toml", &reading(&["http"]))
            .manifest_speaking("plugins/http/hozo-plugin.toml", protocol, SUPPLYING)
            .file("plugins/http/spec/v.hozo", "namespace http {}\n");
        let out = p.build(vec![]);
        let line = "plugins/http/hozo-plugin.toml: error[MAN_REQ1]: ";
        (
            out.stderr
                .lines()
                .filter(|each| each.starts_with(line))
                .count(),
            out.code,
        )
    }
    t.case(
        "protocol が、解析が返した IR の版と同じなら、診断にしない",
        || {
            assert_eq!(
                spoken(&format!("protocol = \"{}\"\n", ir_version())),
                (0, 0)
            );
        },
    );
    t.case(
        "protocol が、IR の版と違うか、なければ、診断 MAN_REQ1 で、終了コード 2",
        || {
            assert_eq!(spoken("protocol = \"0.0\"\n"), (1, 2));
            assert_eq!(spoken(""), (1, 2));
        },
    );
    t.case("渡す版は、解析が返した IR の版", || {
        let built = |protocol: &str| {
            let p = Project::new();
            *p.version.borrow_mut() = Some("9.9".to_string());
            p.file("hozo.toml", &reading(&["http"]))
                .manifest_speaking(
                    "plugins/http/hozo-plugin.toml",
                    &format!("protocol = \"{protocol}\"\n"),
                    SUPPLYING,
                )
                .file("plugins/http/spec/v.hozo", "namespace http {}\n");
            p.build(vec![]).stderr.matches("error[MAN_REQ1]").count()
        };
        assert_eq!(built("9.9"), 0);
        assert_eq!(built(&ir_version()), 1);
    });
    t.case("渡すマニフェストは、配線 selection が読んだもの: HOZO_PLUGIN_PATH のプラグインも、確かめる", || {
            let p = Project::new();
            p.file("hozo.toml", "[hozo]\nvocabularies = [\"http\"]\n")
                .manifest_speaking("../env/http/hozo-plugin.toml", "protocol = \"0.0\"\n", SUPPLYING)
                .file("../env/http/spec/v.hozo", "namespace http {}\n");
            p.plugin_path("../env");
            let out = p.build(vec![]);
            assert_eq!(out.code, 2, "{out:?}");
            assert_eq!(out.stderr.matches("error[MAN_REQ1]").count(), 1, "{out:?}");
        });
}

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

pub(super) fn cli_req18(t: &mut Suite) {
    t.case("渡す IR の vocabularyOwners と、projects の namespaces を、埋める", || {
            let unit = |namespace: &str, out: &str| {
                format!("\n[[emit]]\nnamespace = \"{namespace}\"\ntranspilers = [\"go\"]\nout = \"{out}\"\n")
            };
            let p = emitting(&[("a", "gen/a")]);
            p.file(
                "hozo.toml",
                &format!("[hozo]\nplugin_dirs = [\"plugins\"]\nprojects = [\"../lib\"]\n{}", unit("a", "gen/a")),
            )
            .file("plugins/golang/spec/v.hozo", "namespace go {\n  /** m */\n  export model V { x: string; }\n}\n")
            .file(
                "plugins/golang/hozo.toml",
                &format!("[hozo]\nplugin_dirs = [\"..\"]\n{}", unit("go", "out")),
            )
            .file(
                "../lib/hozo.toml",
                &format!("[hozo]\nplugin_dirs = [\"../root/plugins\"]\n{}", unit("lib", "gen")),
            )
            .file("../lib/lib.hozo", "namespace lib {\n  /** m */\n  export model L { x: string; }\n}\nnamespace lib.sub {\n  /** m */\n  export model S { x: string; }\n}\n")
            .file("a.hozo", "namespace a {\n  /** m */\n  export model M { x: lib.L; }\n}\n");
            let got = p.build_whole();
            got.assert_passed("0 errors, 0 warnings\n");
            let program = &got.asked[0].1.program;
            let dirs = |configs: &NamespaceConfigs| -> Vec<(String, i64, String, String)> {
                let each = configs.0.iter().flat_map(|(name, list)| {
                    list.iter().map(move |one| (name.clone(), one.index, one.out.clone(), one.dir.clone()))
                });
                each.collect()
            };
            let owners: Vec<_> = program.vocabulary_owners.iter().map(|owner| {
                (owner.plugin.as_str(), owner.dir.as_str(), dirs(&owner.namespaces))
            }).collect();
            let s = ToString::to_string;
            assert_eq!(
                owners,
                [("golang", "plugins/golang", vec![(s("go"), 1, s("plugins/golang/out"), s("plugins/golang/out"))])]
            );
            let projects: Vec<_> = program.projects.iter().map(|project| {
                (project.dir.as_str(), project.direct, dirs(&project.namespaces))
            }).collect();
            assert_eq!(
                projects,
                [("../lib", true, vec![
                    (s("lib"), 1, s("../lib/gen"), s("../lib/gen")),
                    (s("lib.sub"), 1, s("../lib/gen"), s("../lib/gen/sub")),
                ])]
            );
        });
}

pub(super) fn cli_req19(t: &mut Suite) {
    /// 一度走らせて、送った `emit` を取り、その応答を `files`（出力ごとの `path` と `content`）にして、`hozoc build` を走らせる。
    fn emit(p: &Project, files: &[&[(&str, &str)]]) -> Outcome {
        let first = p.build_whole();
        let order = &first.asked[0].2[0];
        p.asked.borrow_mut().answers = vec![answered(order, files)];
        p.emit_whole()
    }
    fn read(p: &Project, path: &str) -> Option<String> {
        fs::read_to_string(p.root.join(path)).ok()
    }
    const COUNT: &str = "0 errors, 0 warnings\n";
    t.case(
            "返ったファイルを書き、置き場ごとに、記録を残す。written は、パスの辞書順で、記録は、入らない",
            || {
                let p = emitting(&[("b", "gen/b"), ("a", "gen/a")]);
                let got = emit(&p, &[&[("gen/b/z.go", "1"), ("gen/b/in/y.go", "2")], &[("gen/a/x.go", "3")]]);
                got.assert_passed(&format!(
                    "{COUNT}written: gen/a/x.go\nwritten: gen/b/in/y.go\nwritten: gen/b/z.go\n"
                ));
                assert_eq!(read(&p, "gen/b/z.go").as_deref(), Some("1"));
                assert_eq!(read(&p, "gen/b/in/y.go").as_deref(), Some("2"));
                assert_eq!(read(&p, "gen/a/x.go").as_deref(), Some("3"));
                assert_eq!(
                    read(&p, "gen/b/.hozoc-outputs.json").as_deref(),
                    Some("[\n  \"gen/b/in/y.go\",\n  \"gen/b/z.go\"\n]\n")
                );
                assert_eq!(
                    read(&p, "gen/a/.hozoc-outputs.json").as_deref(),
                    Some("[\n  \"gen/a/x.go\"\n]\n")
                );
            },
        );
    t.case(
            "前の記録にあって、今は書かないファイルを消す。空になったディレクトリも、置き場の下の範囲で消す。removed は、written の後ろ",
            || {
                let p = emitting(&[("a", "gen/a")]);
                emit(&p, &[&[("gen/a/x.go", "1"), ("gen/a/in/deep/y.go", "2"), ("gen/a/kept/z.go", "3")]]);
                p.file("gen/a/kept/mine.txt", "手で置いた");
                let got = emit(&p, &[&[("gen/a/x.go", "1")]]);
                got.assert_passed(&format!(
                    "{COUNT}written: gen/a/x.go\nremoved: gen/a/in/deep/y.go\nremoved: gen/a/kept/z.go\n"
                ));
                assert!(!p.root.join("gen/a/in").exists());
                assert_eq!(read(&p, "gen/a/kept/z.go"), None);
                assert_eq!(read(&p, "gen/a/kept/mine.txt").as_deref(), Some("手で置いた"));
                assert_eq!(
                    read(&p, "gen/a/.hozoc-outputs.json").as_deref(),
                    Some("[\n  \"gen/a/x.go\"\n]\n")
                );
            },
        );
    t.case(
        "ファイルが一つもない置き場は、記録を作らず、前の記録を消す。置き場そのものは、消さない",
        || {
            let p = emitting(&[("a", "gen/a")]);
            let got = emit(&p, &[&[]]);
            got.assert_passed(COUNT);
            assert!(!p.root.join("gen").exists());
            emit(&p, &[&[("gen/a/in/x.go", "1")]]);
            let got = emit(&p, &[&[]]);
            got.assert_passed(&format!("{COUNT}removed: gen/a/in/x.go\n"));
            let left: Vec<_> = fs::read_dir(p.root.join("gen/a")).unwrap().collect();
            assert!(left.is_empty(), "{left:?}");
        },
    );
    t.case(
            "記録のパスのうち、置き場の下にないものと、ファイルのないものは、消さず、removed にも出さない。畳んでから比べる",
            || {
                let p = emitting(&[("a", "gen/a"), ("b", "gen/b")]);
                p.file("gen/b/x.go", "b")
                    .file("gen/ab/x.go", "ab")
                    .file("../out.go", "out")
                    .file("gen/a/old.go", "old")
                    .file(
                        "gen/a/.hozoc-outputs.json",
                        &format!(
                            "[\"gen/b/x.go\", \"gen/ab/x.go\", \"../out.go\", \"{}\", \"gen/a/gone.go\", \"gen/a\", \"gen/a/./old.go\"]",
                            p.outside("out.go")
                        ),
                    );
                let got = emit(&p, &[&[("gen/a/x.go", "1")], &[]]);
                got.assert_passed(&format!("{COUNT}written: gen/a/x.go\nremoved: gen/a/old.go\n"));
                assert_eq!(read(&p, "gen/b/x.go").as_deref(), Some("b"));
                assert_eq!(read(&p, "gen/ab/x.go").as_deref(), Some("ab"));
                assert_eq!(read(&p, "../out.go").as_deref(), Some("out"));
                assert!(p.root.join("gen/a").is_dir());
            },
        );
    t.case(
        "文字列の JSON の配列でない記録は、ないものとして扱う",
        || {
            for broken in ["{", "[1]", "{\"a\": \"gen/a/old.go\"}"] {
                let p = emitting(&[("a", "gen/a")]);
                p.file("gen/a/old.go", "old")
                    .file("gen/a/.hozoc-outputs.json", broken);
                let got = emit(&p, &[&[("gen/a/x.go", "1")]]);
                got.assert_passed(&format!("{COUNT}written: gen/a/x.go\n"));
                assert_eq!(read(&p, "gen/a/old.go").as_deref(), Some("old"), "{broken}");
            }
        },
    );
    t.case(
        "中身が同じファイルは、書き直さない（written には、入る）。違えば、書き直す",
        || {
            let p = emitting(&[("a", "gen/a")]);
            emit(&p, &[&[("gen/a/x.go", "1"), ("gen/a/y.go", "2")]]);
            let long_ago =
                std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
            let stamp = |path: &str| {
                let file = fs::File::options()
                    .write(true)
                    .open(p.root.join(path))
                    .unwrap();
                file.set_modified(long_ago).unwrap();
            };
            let modified =
                |path: &str| fs::metadata(p.root.join(path)).unwrap().modified().unwrap();
            for path in ["gen/a/x.go", "gen/a/y.go", "gen/a/.hozoc-outputs.json"] {
                stamp(path);
            }
            let got = emit(&p, &[&[("gen/a/x.go", "1"), ("gen/a/y.go", "changed")]]);
            got.assert_passed(&format!(
                "{COUNT}written: gen/a/x.go\nwritten: gen/a/y.go\n"
            ));
            assert_eq!(modified("gen/a/x.go"), long_ago);
            assert_eq!(modified("gen/a/.hozoc-outputs.json"), long_ago);
            assert_ne!(modified("gen/a/y.go"), long_ago);
            assert_eq!(read(&p, "gen/a/y.go").as_deref(), Some("changed"));
        },
    );
    t.case(
        "例外で終わる実行は、ファイルに触れない",
        || {
            let p = emitting(&[("a", "gen/a")]);
            emit(&p, &[&[("gen/a/x.go", "1")]]);
            let got = emit(&p, &[&[("gen/elsewhere/y.go", "2")]]);
            assert_eq!(got.code, 70, "{got:?}");
            assert_eq!(read(&p, "gen/a/x.go").as_deref(), Some("1"));
            assert!(!p.root.join("gen/elsewhere").exists());
            p.file("a.hozo", "namespace a {\n  model M { x: Nope; }\n}\n");
            let got = p.emit_whole();
            assert_eq!(got.code, 1, "{got:?}");
            assert_eq!(read(&p, "gen/a/x.go").as_deref(), Some("1"));
        },
    );
    t.case(
        "--no-emit は、前に書いたファイルにも、触れない",
        || {
            let p = emitting(&[("a", "gen/a")]);
            emit(&p, &[&[("gen/a/x.go", "1")]]);
            let order = &p.build_whole().asked[0].2[0];
            p.asked.borrow_mut().answers = vec![answered(order, &[&[("gen/a/y.go", "2")]])];
            p.build_whole().assert_passed(COUNT);
            assert_eq!(read(&p, "gen/a/x.go").as_deref(), Some("1"));
            assert_eq!(read(&p, "gen/a/y.go"), None);
        },
    );
}

pub(super) fn cli_req20(t: &mut Suite) {
    /// 一度走らせて、送った `emit` を取り、その応答を `files`（出力ごとの `path` と `content`）にして、`hozoc <args>` を走らせる。
    fn emit(p: &Project, files: &[&[(&str, &str)]], args: &[&str]) -> Outcome {
        let first = p.build_whole();
        let order = &first.asked[0].2[0];
        p.asked.borrow_mut().answers = vec![answered(order, files)];
        p.run_whole(args)
    }
    const COUNT: &str = "0 errors, 0 warnings\n";
    const BOTH: &[&[(&str, &str)]] = &[&[("gen/a/x.go", "1")], &[("gen/b/y.go", "2")]];
    let unknown = |names: &str| {
        format!("hozoc: 名前空間 {names} も、その子孫も、hozo.toml のどの単位の対象でもない（仕様にない名前空間も同じ）\n")
    };
    t.case(
            "引数の名前空間の出力だけを、書いて消す。ほかの出力の置き場は、記録も読まない。プラグインには、すべての出力を頼む",
            || {
                let p = emitting(&[("a", "gen/a"), ("b", "gen/b")]);
                p.file("gen/a/old.go", "old")
                    .file("gen/a/.hozoc-outputs.json", "[\"gen/a/old.go\"]")
                    .file("gen/b/old.go", "old")
                    .file("gen/b/.hozoc-outputs.json", "[\"gen/b/old.go\"]");
                let got = emit(&p, BOTH, &["build", "b"]);
                got.assert_passed(&format!("{COUNT}written: gen/b/y.go\nremoved: gen/b/old.go\n"));
                assert!(!p.root.join("gen/a/x.go").exists());
                assert!(p.root.join("gen/a/old.go").exists());
                assert_eq!(got.asked[0].2[0].request.outputs.len(), 2);
            },
        );
    t.case(
        "引数は、いくつも書ける。引数の子孫の名前空間の出力も、選ぶ",
        || {
            let p = emitting(&[("a", "gen/a"), ("b", "gen/b")]);
            p.file(
                "sub.hozo",
                "namespace a.sub {\n  /** m */\n  export model M { x: string; }\n}\n",
            );
            let files: &[&[(&str, &str)]] = &[
                &[("gen/a/x.go", "1")],
                &[("gen/a/sub/z.go", "3")],
                &[("gen/b/y.go", "2")],
            ];
            let got = emit(&p, files, &["build", "a"]);
            got.assert_passed(&format!(
                "{COUNT}written: gen/a/sub/z.go\nwritten: gen/a/x.go\n"
            ));
            let got = emit(&p, files, &["build", "b", "a.sub"]);
            got.assert_passed(&format!(
                "{COUNT}written: gen/a/sub/z.go\nwritten: gen/b/y.go\n"
            ));
        },
    );
    t.case(
            "出力を選ばない引数があれば、UnknownNamespace（64）。names は、書いた順。ファイルに、触れない",
            || {
                let p = emitting(&[("a", "gen/a"), ("b", "gen/b")]);
                for args in [&["build", "y", "a", "x"][..], &["build", "--no-emit", "y", "a", "x"], &["build", "--dry-run", "y", "a", "x"]] {
                    emit(&p, BOTH, args).assert_failed(64, &unknown("y、x"));
                }
                assert!(!p.root.join("gen").exists());
            },
        );
    t.case(
            "名前の前が同じだけの名前空間と、単位の対象でない名前空間は、選ばない。対象の名前空間の上の名前は、選ぶ",
            || {
                let p = emitting(&[("a.sub", "gen/sub"), ("b", "gen/b")]);
                p.file("sub.hozo", "namespace a.sub {\n  /** m */\n  export model M { x: string; }\n}\n");
                let files: &[&[(&str, &str)]] = &[&[("gen/sub/z.go", "3")], &[("gen/b/y.go", "2")]];
                emit(&p, files, &["build", "a.su"]).assert_failed(64, &unknown("a.su"));
                emit(&p, files, &["build", "bb"]).assert_failed(64, &unknown("bb"));
                p.file("c.hozo", "namespace c {\n  /** m */\n  export model M { x: string; }\n}\n");
                emit(&p, files, &["build", "c"]).assert_failed(64, &unknown("c"));
                let got = emit(&p, files, &["build", "a"]);
                got.assert_passed(&format!("{COUNT}written: gen/sub/z.go\n"));
            },
        );
    t.case("仕様の誤りが、先（CheckFailed）", || {
        let p = emitting(&[("a", "gen/a")]);
        p.file("a.hozo", "namespace a {\n  model M { x: Nope; }\n}\n");
        assert_eq!(p.run_whole(&["build", "x"]).code, 1);
    });
    t.case("単位の in のせいで出力でない名前空間だけを選ぶ引数は、何も書かない", || {
            let p = emitting(&[("b", "gen/b")]);
            let scoped = "\n[[emit]]\nnamespace = \"a\"\ntranspilers = [\"go\"]\nout = \"gen/a\"\nin = [\"b.hozo\"]\n";
            let unit = "\n[[emit]]\nnamespace = \"b\"\ntranspilers = [\"go\"]\nout = \"gen/b\"\n";
            p.file("hozo.toml", &format!("[hozo]\nplugin_dirs = [\"plugins\"]\n{scoped}{unit}"));
            let got = emit(&p, &[&[("gen/b/y.go", "2")]], &["build", "a"]);
            got.assert_passed(COUNT);
            assert!(!p.root.join("gen").exists());
        });
}

pub(super) fn cli_req21(t: &mut Suite) {
    const COUNT: &str = "0 errors, 0 warnings\n";
    t.case(
            "--dry-run は、選んだ出力のファイルのパスを、辞書順に written に入れ、ファイルに、触れない。記録は、読まない",
            || {
                let p = emitting(&[("b", "gen/b"), ("a", "gen/a")]);
                p.file("gen/a/old.go", "old")
                    .file("gen/a/.hozoc-outputs.json", "[\"gen/a/old.go\"]");
                let order = &p.build_whole().asked[0].2[0];
                let files: &[&[(&str, &str)]] = &[&[("gen/b/z.go", "1"), ("gen/b/y.go", "2")], &[("gen/a/x.go", "3")]];
                p.asked.borrow_mut().answers = vec![answered(order, files)];
                let got = p.run_whole(&["build", "--dry-run"]);
                got.assert_passed(&format!("{COUNT}written: gen/a/x.go\nwritten: gen/b/y.go\nwritten: gen/b/z.go\n"));
                assert!(!p.root.join("gen/b").exists());
                assert!(!p.root.join("gen/a/x.go").exists());
                assert!(p.root.join("gen/a/old.go").exists());
                let got = p.run_whole(&["build", "--dry-run", "b"]);
                got.assert_passed(&format!("{COUNT}written: gen/b/y.go\nwritten: gen/b/z.go\n"));
                p.run_whole(&["build", "--dry-run", "--no-emit"]).assert_passed(COUNT);
            },
        );
}
