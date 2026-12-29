//! `Requirement.CLI_REQ18` のケース。

use super::*;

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
