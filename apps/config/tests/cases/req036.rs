//! `Requirement.CONFIG_REQ36` のケース。

use super::*;

pub(super) fn config_req36(t: &mut Suite) {
    fn contracts(loaded: &Loaded, manifests: &[SourceFile]) -> Vec<String> {
        let got = hozo_config::ops().contracts(loaded, &manifests.to_vec());
        got.unwrap_or_else(|err| panic!("want no error, got {err}"))
    }
    const GO: &str = "contracts = [\"go.c\"]\n[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n";
    t.case(
        "語彙を読むプラグインの contracts を、プラグインの順、書いた順に",
        || {
            let manifests = [
                manifest("go", GO),
                manifest(
                    "http",
                    "vocabulary = [\"v.hozo\"]\ncontracts = [\"http.b\", \"http.a\"]\n",
                ),
            ];
            let got = contracts(&loaded(&["http"], &["go"]), &manifests);
            assert_eq!(got, ["go.c", "http.b", "http.a"]);
        },
    );
    t.case(
        "入っているだけのプラグインの contracts は、入らない",
        || {
            let manifests = [manifest("go", GO)];
            assert_eq!(
                contracts(&loaded(&[], &[]), &manifests),
                Vec::<String>::new()
            );
        },
    );
}
