//! 出力の置き場を扱う葉 `aimed` と `outputDirs` のケース。

use hozo_ir::generated::{NamespaceConfig, NamespaceConfigs, OutputView};
use hozo_transpile::generated::Written;
use hozoc::generated::testkit::{AimedCase, AimedCases, OutputDirsCase, OutputDirsCases};

use super::{config, strings, then, value, Cases};

impl AimedCases for Cases {
    fn ok(&self) -> AimedCase {
        let view = |viewer: &str, dir: &str| OutputView {
            viewer: viewer.to_string(),
            config: NamespaceConfig {
                dir: dir.to_string(),
                ..config(1, viewer)
            },
            files: vec![],
            ops: hozo_ir::generated::ViewedSignatures(Default::default()),
            synthesized: vec![],
            entries: vec![],
        };
        let file = |path: &str, dir: &str| Written {
            path: path.to_string(),
            content: String::new(),
            dir: dir.to_string(),
        };
        AimedCase {
            arguments: strings(&["b"]),
            plan: hozoc::generated::Plan {
                namespaces: NamespaceConfigs(Default::default()),
                plugins: vec![],
                views: vec![view("a", "gen/a"), view("b", "gen/b")],
                declared: vec![],
            },
            files: vec![file("gen/a/x.go", "gen/a"), file("gen/b/y.go", "gen/b")],
            targets: vec![],
            then: then(|got| {
                let got: &hozoc::generated::Aimed = value(got);
                let viewers: Vec<&str> = got.views.iter().map(|v| v.viewer.as_str()).collect();
                let paths: Vec<&str> = got.files.iter().map(|f| f.path.as_str()).collect();
                assert_eq!((viewers, paths), (vec!["b"], vec!["gen/b/y.go"]));
                assert_eq!(got.unknown, strings(&["b"]));
            }),
        }
    }
}

impl OutputDirsCases for Cases {
    fn ok(&self) -> OutputDirsCase {
        let view = |dir: &str| OutputView {
            viewer: "a".to_string(),
            config: NamespaceConfig {
                dir: dir.to_string(),
                ..config(1, "a")
            },
            files: vec![],
            ops: hozo_ir::generated::ViewedSignatures(Default::default()),
            synthesized: vec![],
            entries: vec![],
        };
        OutputDirsCase {
            views: vec![view("gen/b"), view("gen/a"), view("gen/b")],
            then: then(|got| assert_eq!(value(got), &strings(&["gen/b", "gen/a"]))),
        }
    }
}
