//! `Requirement.CONFIG_REQ34` のケース。

use super::*;

pub(super) fn config_req34(t: &mut Suite) {
    /// `protocol` が `protocol` のプラグイン `name`（`None` なら、鍵がない）。後ろに、`content`。
    fn speaking(name: &str, protocol: Option<&str>, content: &str) -> SourceFile {
        let line = protocol.map_or(String::new(), |each| format!("protocol = \"{each}\"\n"));
        manifest(name, &format!("{line}{content}"))
    }
    fn protocols(loaded: &Loaded, manifests: &[SourceFile], version: &str) -> Vec<Diagnostic> {
        let got = hozo_config::ops().protocols(loaded, &manifests.to_vec(), &version.to_string());
        got.unwrap_or_else(|err| panic!("want no error, got {err}"))
    }
    const VOCABULARY: &str = "vocabulary = [\"v.hozo\"]\n";
    const GO: &str = "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n";
    const GO_HTTP: &str =
        "[[transpiler]]\nname = \"go-http-server\"\nlanguage = \"go\"\nrequires = [\"go\", \"http\"]\n";
    t.case(
        "語彙を読むプラグインの protocol が、版と合えば、診断にしない",
        || {
            let manifests = [speaking("http", Some("0.7"), VOCABULARY)];
            assert_eq!(
                protocols(&loaded(&["http"], &[]), &manifests, "0.7"),
                vec![]
            );
        },
    );
    t.case("vocabularies に書いたプラグインの protocol が合わなければ、診断 MAN_REQ1。ファイルは、マニフェスト", || {
            let manifests = [speaking("http", Some("0.6"), VOCABULARY)];
            let got = protocols(&loaded(&["http"], &[]), &manifests, "0.7");
            assert_diagnostics(&got, &[("MAN_REQ1", "plugins/http/hozo-plugin.toml")]);
            assert_eq!(got[0].severity, Severity::Error);
            assert_eq!(got[0].range, None);
        });
    t.case("protocol のないプラグインも、診断", || {
        let manifests = [speaking("http", None, VOCABULARY)];
        let got = protocols(&loaded(&["http"], &[]), &manifests, "0.7");
        assert_diagnostics(&got, &[("MAN_REQ1", "plugins/http/hozo-plugin.toml")]);
    });
    t.case(
        "単位のトランスパイラを提供するプラグインと、その requires のプラグインも、確かめる",
        || {
            let manifests = [
                speaking("go", Some("0.6"), GO),
                speaking("go-http-server", Some("0.5"), GO_HTTP),
                speaking("http", None, VOCABULARY),
            ];
            let got = protocols(&loaded(&[], &["go", "go-http-server"]), &manifests, "0.7");
            assert_diagnostics(
                &got,
                &[
                    ("MAN_REQ1", "plugins/go-http-server/hozo-plugin.toml"),
                    ("MAN_REQ1", "plugins/go/hozo-plugin.toml"),
                    ("MAN_REQ1", "plugins/http/hozo-plugin.toml"),
                ],
            );
        },
    );
    t.case(
        "requires でだけ届くプラグインは、単位に書かなければ、確かめない",
        || {
            let manifests = [
                speaking("go", Some("0.7"), GO),
                speaking("go-http-server", Some("0.7"), GO_HTTP),
                speaking("http", None, VOCABULARY),
            ];
            assert_eq!(protocols(&loaded(&[], &["go"]), &manifests, "0.7"), vec![]);
        },
    );
    t.case(
        "vocabularies にも、requires にもあるプラグインの診断は、一つ",
        || {
            let manifests = [
                speaking("go", Some("0.7"), GO),
                speaking("go-http-server", Some("0.7"), GO_HTTP),
                speaking("http", None, VOCABULARY),
            ];
            let got = protocols(
                &loaded(&["http"], &["go", "go-http-server"]),
                &manifests,
                "0.7",
            );
            assert_diagnostics(&got, &[("MAN_REQ1", "plugins/http/hozo-plugin.toml")]);
        },
    );
    t.case(
        "入っているだけのプラグインの protocol は、診断にしない",
        || {
            let manifests = [
                speaking("go", Some("0.6"), GO),
                speaking("http", None, VOCABULARY),
                speaking("used", Some("0.7"), VOCABULARY),
            ];
            assert_eq!(
                protocols(&loaded(&["used"], &[]), &manifests, "0.7"),
                vec![]
            );
        },
    );
    t.case(
        "protocol の合わないプラグインも、入っているものとして扱う: 語彙を選び、単位を確かめる",
        || {
            let manifests = [speaking("go", Some("0.6"), &format!("{VOCABULARY}{GO}"))];
            let chosen = vocabulary(&loaded(&[], &["go"]), &manifests);
            assert_eq!(chosen.diagnostics, vec![]);
            assert_eq!(chosen.files, vec![file("go", "v.hozo")]);
            assert_eq!(units(&loaded(&[], &["go"]), &manifests).diagnostics, vec![]);
        },
    );
    t.case(
        "診断にしたマニフェスト（MAN_REQ3 など）のプラグインは、確かめない",
        || {
            let manifests = [speaking("http", Some("0.6"), "nosuch = 1\n")];
            assert_eq!(
                protocols(&loaded(&["http"], &[]), &manifests, "0.7"),
                vec![]
            );
        },
    );
}
