//! `Requirement.CONFIG_REQ9` のケース。

use super::*;

pub(super) fn config_req9(t: &mut Suite) {
    t.case(
        "入っていないプラグインの名前は、CFG_REQ20。ファイルは、設定のファイル",
        || {
            let got = vocabulary(&loaded(&["nope"], &[]), &plugins());
            assert_diagnostics(&got.diagnostics, &[("CFG_REQ20", PATH)]);
            assert_eq!(got.files, vec![]);
        },
    );
    t.case(
        "入っているが、語彙を配らないプラグインの名前は、CFG_REQ20",
        || {
            let got = vocabulary(&loaded(&["go-http-server"], &[]), &plugins());
            assert_diagnostics(&got.diagnostics, &[("CFG_REQ20", PATH)]);
            assert_eq!(got.files, vec![]);
        },
    );
    t.case(
        "vocabulary が空の配列のプラグインの名前も、CFG_REQ20",
        || {
            let got = vocabulary(
                &loaded(&["quiet"], &[]),
                &[manifest("quiet", "vocabulary = []\n")],
            );
            assert_diagnostics(&got.diagnostics, &[("CFG_REQ20", PATH)]);
        },
    );
    t.case(
        "語彙を配るプラグインの名前に、診断はない",
        || {
            assert_selected(
                &loaded(&["http", "design"], &[]),
                &plugins(),
                &[
                    file("design", "spec/adr.hozo"),
                    file("design", "spec/prd.hozo"),
                    file("http", "spec/http.hozo"),
                ],
            );
        },
    );
    t.case(
        "読めない名前は、名前ごとに、診断。読める名前の語彙は、選ぶ",
        || {
            let got = vocabulary(&loaded(&["nope", "http", "go-valid"], &[]), &plugins());
            assert_diagnostics(
                &got.diagnostics,
                &[("CFG_REQ20", PATH), ("CFG_REQ20", PATH)],
            );
            assert_eq!(got.files, vec![file("http", "spec/http.hozo")]);
        },
    );
    t.case(
        "使うプラグインでも、語彙を配らなければ、vocabularies の名前は、CFG_REQ20",
        || {
            let got = vocabulary(
                &loaded(&["go-http-server"], &["go-http-server"]),
                &plugins(),
            );
            assert_diagnostics(&got.diagnostics, &[("CFG_REQ20", PATH)]);
        },
    );
    t.case(
        "二度書いた名前は、CFG_REQ3 一つ。語彙は、一度",
        || {
            let got = vocabulary(&loaded(&["design", "http", "design"], &[]), &plugins());
            assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH)]);
            assert_eq!(
                got.files,
                vec![
                    file("design", "spec/adr.hozo"),
                    file("design", "spec/prd.hozo"),
                    file("http", "spec/http.hozo"),
                ]
            );
        },
    );
    t.case(
        "二つの名前を、それぞれ二度書けば、CFG_REQ3 は、二つ",
        || {
            let got = vocabulary(
                &loaded(&["http", "valid", "valid", "http"], &[]),
                &plugins(),
            );
            assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH), ("CFG_REQ3", PATH)]);
        },
    );
    t.case(
        "同じ名前を、三度書けば、CFG_REQ3 は、二つ。語彙は、一度",
        || {
            let got = vocabulary(&loaded(&["http", "http", "http"], &[]), &plugins());
            assert_diagnostics(&got.diagnostics, &[("CFG_REQ3", PATH), ("CFG_REQ3", PATH)]);
            assert_eq!(got.files, vec![file("http", "spec/http.hozo")]);
        },
    );
    t.case(
        "読めない名前を、二度書いても、CFG_REQ20 は、一つ。CFG_REQ3 も、一つ",
        || {
            let got = vocabulary(&loaded(&["nope", "nope"], &[]), &plugins());
            assert_diagnostics(&got.diagnostics, &[("CFG_REQ20", PATH), ("CFG_REQ3", PATH)]);
        },
    );
    t.case(
        "読めない名前を、三度書いても、CFG_REQ20 は、一つ。CFG_REQ3 は、二つ",
        || {
            let got = vocabulary(
                &loaded(
                    &["go-http-server", "nope", "go-http-server", "go-http-server"],
                    &[],
                ),
                &plugins(),
            );
            assert_diagnostics(
                &got.diagnostics,
                &[
                    ("CFG_REQ20", PATH),
                    ("CFG_REQ20", PATH),
                    ("CFG_REQ3", PATH),
                    ("CFG_REQ3", PATH),
                ],
            );
        },
    );
    t.case(
        "読めないマニフェスト、読めない名前、二度書いた名前が、一度にあれば、診断は、それぞれ",
        || {
            let mut manifests = plugins();
            manifests.push(manifest("broken", "vocabulary = [\n"));
            let got = vocabulary(&loaded(&["http", "nope", "http"], &[]), &manifests);
            assert_diagnostics(
                &got.diagnostics,
                &[
                    ("MAN_REQ3", "plugins/broken/hozo-plugin.toml"),
                    ("CFG_REQ20", PATH),
                    ("CFG_REQ3", PATH),
                ],
            );
            assert_eq!(got.files, vec![file("http", "spec/http.hozo")]);
        },
    );
}
