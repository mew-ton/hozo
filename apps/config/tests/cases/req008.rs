//! `Requirement.CONFIG_REQ8` のケース。

use super::*;

pub(super) fn config_req8(t: &mut Suite) {
    t.case(
        "設定も、プラグインもなければ、ファイルも、診断も、ない",
        || {
            let empty = Loaded {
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
            };
            assert_selected(&empty, &[], &[]);
        },
    );
    t.case(
        "入っているだけのプラグインの語彙は、選ばない",
        || {
            assert_selected(&loaded(&[], &[]), &plugins(), &[]);
        },
    );
    t.case(
        "使うプラグイン: 単位の transpilers の名前のトランスパイラを、提供するプラグイン",
        || {
            assert_selected(
                &loaded(&[], &["go"]),
                &plugins(),
                &[file("go", "spec/go.hozo")],
            );
        },
    );
    t.case(
        "使うトランスパイラが、requires に名前を書いたプラグイン",
        || {
            assert_selected(
                &loaded(&[], &["go-http-server"]),
                &plugins(),
                &[file("go", "spec/go.hozo"), file("http", "spec/http.hozo")],
            );
        },
    );
    t.case(
        "requires に書かれたプラグインのトランスパイラの requires は、たどらない",
        || {
            // go-http-server は go-valid を requires に書くが、go-valid は、単位の transpilers にないので、その requires の valid は、選ばない。
            let got = vocabulary(&loaded(&[], &["go-http-server"]), &plugins());
            assert!(
                !got.files.contains(&file("valid", "spec/valid.hozo")),
                "files: {:?}",
                got.files
            );
        },
    );
    t.case(
        "単位に並べたトランスパイラごとに、requires を見る",
        || {
            assert_selected(
                &loaded(&[], &["go", "go-http-server", "go-valid"]),
                &plugins(),
                &[
                    file("go", "spec/go.hozo"),
                    file("http", "spec/http.hozo"),
                    file("valid", "spec/valid.hozo"),
                ],
            );
        },
    );
    t.case("vocabularies に名前を書いたプラグイン", || {
        assert_selected(
            &loaded(&["valid"], &[]),
            &plugins(),
            &[file("valid", "spec/valid.hozo")],
        );
    });
    t.case(
        "並びは、診断に書くパスの辞書順: プラグインをまたぎ、マニフェストに書いた順に、よらない",
        || {
            assert_selected(
                &loaded(&["valid", "http", "design"], &["go"]),
                &plugins(),
                &[
                    file("design", "spec/adr.hozo"),
                    file("design", "spec/prd.hozo"),
                    file("go", "spec/go.hozo"),
                    file("http", "spec/http.hozo"),
                    file("valid", "spec/valid.hozo"),
                ],
            );
        },
    );
    t.case(
        "三つの道で、同じプラグインに当たっても、語彙は、一度",
        || {
            // go は、使うプラグインで、go-http-server の requires にあり、vocabularies にも書いてある。
            assert_selected(
                &loaded(&["go", "http"], &["go", "go-http-server", "go"]),
                &plugins(),
                &[file("go", "spec/go.hozo"), file("http", "spec/http.hozo")],
            );
        },
    );
    t.case(
        "どのプラグインも提供しない、単位のトランスパイラの名前は、飛ばし、診断にしない",
        || {
            assert_selected(
                &loaded(&[], &["nope", "go"]),
                &plugins(),
                &[file("go", "spec/go.hozo")],
            );
        },
    );
    t.case(
            "語彙のファイルの場所は、マニフェストのディレクトリからの相対パスを、そのディレクトリにつないだもの",
            || {
                let nested = Loaded {
                    plugin_dirs: strings(&["vendor/hozo"]),
                    ..loaded(&["browser"], &[])
                };
                assert_selected(
                    &nested,
                    &[manifest_in(
                        "vendor/hozo/browser",
                        "vocabulary = [\"spec/page/browser.hozo\"]\n",
                    )],
                    &[VocabularyFile {
                        location: "vendor/hozo/browser/spec/page/browser.hozo".to_string(),
                        path: "hozo:plugin/browser/spec/page/browser.hozo".to_string(),
                        manifest: "vendor/hozo/browser/hozo-plugin.toml".to_string(),
                    }],
                );
            },
        );
}
