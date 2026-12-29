//! `Requirement.CLI_REQ16` のケース。

use super::*;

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
