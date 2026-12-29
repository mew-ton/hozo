//! `Requirement.CONFIG_REQ1` のケース。

use super::*;

pub(super) fn config_req1(t: &mut Suite) {
    t.case(
        "ファイルがなければ、既定の値で、診断はない",
        || {
            assert_eq!(
                load_file(None),
                Loaded {
                    file: None,
                    sources: default_sources(),
                    imports: vec![],
                    projects: vec![],
                    plugin_dirs: vec![],
                    vocabularies: vec![],
                    units: vec![],
                    options: tables(&[]),
                    limits: default_limits(),
                    settings: vec![],
                    diagnostics: vec![],
                }
            );
        },
    );
    t.case(
        "ファイルがあれば、file は、受け取ったファイルのパス",
        || {
            assert_eq!(load("").file, Some(PATH.to_string()));
        },
    );
    t.case(
        "中身に誤りがあっても、file は、受け取ったファイルのパス",
        || {
            assert_eq!(load("[hozo]\nsources = 1\n").file, Some(PATH.to_string()));
            assert_eq!(load("[hozo\n").file, Some(PATH.to_string()));
            assert_eq!(
                load("[hozo]\nplugin_dirs = 5\n").file,
                Some(PATH.to_string())
            );
        },
    );
}
