//! `Requirement.CONFIG_REQ10` のケース。

use super::*;

pub(super) fn config_req10(t: &mut Suite) {
    let chosen = || {
        vec![
            file("design", "spec/adr.hozo"),
            file("design", "spec/prd.hozo"),
            file("http", "spec/http.hozo"),
        ]
    };
    t.case(
        "選んだファイルが、すべて読めていれば、診断はない",
        || {
            let files = [
                read("hozo:plugin/design/spec/adr.hozo"),
                read("hozo:plugin/design/spec/prd.hozo"),
                read("hozo:plugin/http/spec/http.hozo"),
            ];
            assert_eq!(missing(&chosen(), &files), vec![]);
        },
    );
    t.case(
        "選んだファイルがなければ、診断はない",
        || {
            assert_eq!(missing(&[], &[]), vec![]);
        },
    );
    t.case(
        "読めなかったファイルは、MAN_REQ3 一つ。ファイルは、そのファイルを挙げたマニフェスト",
        || {
            let files = [
                read("hozo:plugin/design/spec/adr.hozo"),
                read("hozo:plugin/design/spec/prd.hozo"),
            ];
            assert_diagnostics(
                &missing(&chosen(), &files),
                &[("MAN_REQ3", "plugins/http/hozo-plugin.toml")],
            );
        },
    );
    t.case(
        "診断のファイルは、VocabularyFile.manifest: 場所からも、パスからも、作らない",
        || {
            let lost = VocabularyFile {
                location: "vendor/hozo/http/spec/http.hozo".to_string(),
                path: "hozo:plugin/http/spec/http.hozo".to_string(),
                manifest: "elsewhere/manifest.toml".to_string(),
            };
            assert_diagnostics(
                &missing(&[lost], &[]),
                &[("MAN_REQ3", "elsewhere/manifest.toml")],
            );
        },
    );
    t.case(
        "同じマニフェストのファイルが、二つ読めなければ、診断は、ファイルごとに一つで、二つ",
        || {
            let files = [read("hozo:plugin/http/spec/http.hozo")];
            assert_diagnostics(
                &missing(&chosen(), &files),
                &[
                    ("MAN_REQ3", "plugins/design/hozo-plugin.toml"),
                    ("MAN_REQ3", "plugins/design/hozo-plugin.toml"),
                ],
            );
        },
    );
    t.case(
        "一つも読めなければ、選んだファイルごとに一つ",
        || {
            let chosen = [
                file("valid", "spec/valid.hozo"),
                file("db", "spec/db.hozo"),
                file("http", "spec/http.hozo"),
            ];
            assert_diagnostics(
                &missing(&chosen, &[]),
                &[
                    ("MAN_REQ3", "plugins/valid/hozo-plugin.toml"),
                    ("MAN_REQ3", "plugins/db/hozo-plugin.toml"),
                    ("MAN_REQ3", "plugins/http/hozo-plugin.toml"),
                ],
            );
        },
    );
    t.case(
        "読めたファイルの並びの順は、関わらない",
        || {
            let files = [
                read("hozo:plugin/http/spec/http.hozo"),
                read("hozo:plugin/design/spec/adr.hozo"),
            ];
            assert_diagnostics(
                &missing(&chosen(), &files),
                &[("MAN_REQ3", "plugins/design/hozo-plugin.toml")],
            );
        },
    );
    t.case(
        "比べるのは、パス（VocabularyFile.path）: 場所のパスのファイルは、読めたことにならない",
        || {
            let files = [read("plugins/http/spec/http.hozo")];
            assert_diagnostics(
                &missing(&[file("http", "spec/http.hozo")], &files),
                &[("MAN_REQ3", "plugins/http/hozo-plugin.toml")],
            );
        },
    );
}
