//! `Requirement.CLI_REQ15` のケース。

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
