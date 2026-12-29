//! `Requirement.CONFIG_REQ35` のケース。

use super::*;

pub(super) fn config_req35(t: &mut Suite) {
    const A: &str = "a.hozo";
    const B: &str = "b.hozo";
    let outputs =
        |loaded: &Loaded, manifests: &[SourceFile], scoped: &[Scoped], all: &[Declared]| {
            let ops = hozo_config::ops();
            let got = ops.outputs(loaded, &manifests.to_vec(), &scoped.to_vec(), &all.to_vec());
            got.unwrap_or_else(|err| panic!("want no error, got {err}"))
        };
    let settled = |scoped: &[Scoped], all: &[Declared]| {
        let each = scoped.iter();
        let loaded = with_units(each.map(|each| each.target.unit.clone()).collect());
        outputs(&loaded, &[standard()], scoped, all).namespaces.0
    };
    let indexes = |configs: &[NamespaceConfig]| -> Vec<i64> {
        configs.iter().map(|config| config.index).collect()
    };
    t.case(
        "出力は、ベースの決まった単位と、その単位が出力する名前空間の組。名前空間ごとに、単位の順",
        || {
            let all = [
                declared("b.c", B, &[]),
                declared("a", A, &[]),
                declared("b", A, &[]),
            ];
            let units = [
                housing(1, "b", "go", &[A, B]),
                housing(2, "a", "go", &[A]),
                housing(3, "b", "go", &[B]),
                scoped(scoping(4, "a", &[]), &[A]),
                housing(5, "a", "go", &[B]),
            ];
            let got = settled(&units, &all);
            let names: Vec<&str> = got.keys().map(String::as_str).collect();
            assert_eq!(names, ["a", "b", "b.c"]);
            assert_eq!(indexes(&got["a"]), [2]);
            assert_eq!(indexes(&got["b"]), [1]);
            assert_eq!(indexes(&got["b.c"]), [1, 3]);
        },
    );
    t.case(
        "設定は、単位の番号、ベースの language、ベース、書いたとおりの out と transpilers",
        || {
            let unit = Unit {
                namespace: "a".to_string(),
                out: "./gen//a/".to_string(),
                ..unit(7, &["go-x", "ts"])
            };
            let mut output = scoped(unit, &[A]);
            output.target.base = Some("ts".to_string());
            let got = settled(&[output], &[declared("a", A, &[])]);
            let config = &got["a"][0];
            assert_eq!(config.index, 7);
            assert_eq!(config.language, "ts");
            assert_eq!(config.base, "ts");
            assert_eq!(config.out, "./gen//a/");
            assert_eq!(config.transpilers, strings(&["go-x", "ts"]));
        },
    );
    t.case(
            "dir は、畳んだ out に、単位の namespace の先を、/ でつないだもの。単位の namespace なら、out",
            || {
                let dirs = |out: &str| -> Vec<String> {
                    let unit = Unit {
                        namespace: "a.b".to_string(),
                        out: out.to_string(),
                        ..unit(1, &["go"])
                    };
                    let mut output = scoped(unit, &[A]);
                    output.target.base = Some("go".to_string());
                    let all = [declared("a.b", A, &[]), declared("a.b.c.d", A, &[]), declared("a.bc", A, &[])];
                    let got = settled(&[output], &all);
                    assert_eq!(got.len(), 2, "{got:?}");
                    vec![got["a.b"][0].dir.clone(), got["a.b.c.d"][0].dir.clone()]
                };
                assert_eq!(dirs("./gen//x/../a/"), strings(&["gen/a", "gen/a/c/d"]));
            },
        );
    t.case(
            "options は、単位のトランスパイラごとに、[options] の値に、単位の値を、鍵ごとに上書きしたもの。どちらにもない名前の鍵は、ない",
            || {
                let unit = Unit {
                    namespace: "a".to_string(),
                    options: valued(&[
                        ("go", json!({"b": {"y": 2}, "c": 3})),
                        ("go-x", json!({"only": true})),
                    ]),
                    ..unit(1, &["go", "go-x", "go-y"])
                };
                let mut output = scoped(unit.clone(), &[A]);
                output.target.base = Some("go".to_string());
                let loaded = Loaded {
                    options: valued(&[
                        ("go", json!({"a": 1, "b": {"x": 1}})),
                        ("ts", json!({"other": 1})),
                    ]),
                    ..with_units(vec![unit])
                };
                let got = outputs(&loaded, &[standard()], &[output], &[declared("a", A, &[])]);
                assert_eq!(
                    got.namespaces.0["a"][0].options,
                    valued(&[
                        ("go", json!({"a": 1, "b": {"y": 2}, "c": 3})),
                        ("go-x", json!({"only": true})),
                    ])
                );
            },
        );
    t.case(
            "seams は、単位のトランスパイラの seams の FQN から、その名前。languageOptions は、language_options を書いたトランスパイラだけ",
            || {
                let plugin = manifest(
                    "std",
                    "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n[transpiler.language_options]\nfills = [\"x\"]\n[[transpiler]]\nname = \"go-x\"\nlanguage = \"go\"\nrequires = [\"go\"]\nseams = [\"a.s\", \"a.t\"]\n[[transpiler]]\nname = \"go-z\"\nlanguage = \"go\"\nrequires = [\"go\"]\nseams = [\"a.u\"]\n",
                );
                let unit = Unit {
                    namespace: "a".to_string(),
                    ..unit(1, &["go", "go-x"])
                };
                let mut output = scoped(unit.clone(), &[A]);
                output.target.base = Some("go".to_string());
                let loaded = with_units(vec![unit]);
                let got = outputs(&loaded, &[plugin], &[output], &[declared("a", A, &[])]);
                let config = &got.namespaces.0["a"][0];
                let seams: Vec<(&str, &str)> = config.seams.0.iter().map(|(fqn, name)| (fqn.as_str(), name.as_str())).collect();
                assert_eq!(seams, [("a.s", "go-x"), ("a.t", "go-x")]);
                assert_eq!(config.language_options, valued(&[("go", json!({"fills": ["x"]}))]));
            },
        );
    t.case(
            "起動できるプラグインは、語彙を読むプラグインのうち、wasm のあるもの。並びは、同じ。coverage は、[coverage] の enabled",
            || {
                let manifests = [
                    bare_manifest("plugins/http", "name = \"http\"\nwasm = \"./bin/../http.wasm\"\nvocabulary = [\"spec/http.hozo\"]\n[read]\nnamespaces = [\"http\", \"web\"]\n"),
                    bare_manifest("plugins/valid", "name = \"valid\"\nvocabulary = [\"spec/valid.hozo\"]\n"),
                    manifest("idle", "[[transpiler]]\nname = \"ts\"\nlanguage = \"ts\"\n"),
                    manifest("go", "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n[[transpiler]]\nname = \"go-x\"\nlanguage = \"go\"\nrequires = [\"go\"]\n[coverage]\nenabled = true\n"),
                ];
                let loaded = loaded(&["valid", "http"], &["go"]);
                let chosen = vocabulary(&loaded, &manifests);
                assert_eq!(chosen.diagnostics, vec![]);
                let got = outputs(&loaded, &manifests, &[], &[]).plugins;
                let launch = |name: &str, wasm: &str, namespaces: &[&str], transpilers: &[&str]| Launchable {
                    name: name.to_string(),
                    manifest: format!("plugins/{name}/hozo-plugin.toml"),
                    wasm: wasm.to_string(),
                    namespaces: strings(namespaces),
                    transpilers: strings(transpilers),
                    coverage: name == "go",
                };
                assert_eq!(
                    got,
                    vec![
                        launch("go", "plugins/go/plugin.wasm", &[], &["go", "go-x"]),
                        launch("http", "plugins/http/http.wasm", &["http", "web"], &[]),
                    ]
                );
            },
        );
}
