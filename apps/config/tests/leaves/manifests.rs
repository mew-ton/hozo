use super::*;

/// 葉 `manifest`: マニフェストを読む。
#[test]
fn manifests() {
    let mut s = Suite::new();
    s.case("TOML として読めなければ、ない", || {
        for content in [
            "vocabulary = [\n",
            "[[transpiler\n",
            "vocabulary = \n",
            "not toml\n",
        ] {
            let got = Config.manifest(&written("x", content));
            assert_eq!(*value(&got), None, "content: {content:?}");
        }
    });
    s.case("読む鍵の値の型が違えば、ない", || {
        for content in [
            "vocabulary = \"spec/x.hozo\"\n",
            "vocabulary = [\"spec/x.hozo\", 1]\n",
            "vocabulary = 5\n",
            "transpiler = \"go\"\n",
            "transpiler = [\"go\"]\n",
            "[transpiler]\nname = \"go\"\n",
            "[[transpiler]]\nname = 5\n",
            "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\nrequires = \"http\"\n",
            "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\nrequires = [\"http\", 1]\n",
            "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n[[transpiler]]\nname = 5\n",
            "[[transpiler]]\nname = \"go\"\nlanguage = 5\n",
            "[[transpiler]]\nname = \"go\"\nlanguage = [\"go\"]\n",
            "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\nseams = \"a.dec\"\n",
            "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\nseams = [\"a.dec\", 1]\n",
            "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\ninterprets = \"a.dec\"\n",
            "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\ninterprets = [1]\n",
            "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\nunsupported = \"a.dec\"\n",
            "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\nunsupported = [1]\n",
            "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n",
            "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n[[transpiler]]\nname = \"ts\"\nlanguage = \"go\"\n[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n",
        ] {
            let got = Config.manifest(&written("x", content));
            assert_eq!(*value(&got), None, "content: {content:?}");
        }
    });
    s.case(
        "なくした鍵も、表にない鍵: あれば、ない",
        || {
            for content in [
                "command = [\"old\"]\n",
                "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\nrequires_vocabulary = []\n",
            ] {
                let got = Config.manifest(&written("x", content));
                assert_eq!(*value(&got), None, "content: {content:?}");
            }
        },
    );
    s.case("[[transpiler]] に name がなければ、ない", || {
        for content in [
            "[[transpiler]]\nlanguage = \"go\"\n",
            "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n[[transpiler]]\nrequires = []\n",
        ] {
            let got = Config.manifest(&written("x", content));
            assert_eq!(*value(&got), None, "content: {content:?}");
        }
    });
    s.case(
        "seams、interprets、unsupported は、書いた順",
        || {
            let got = Config.manifest(&written(
                "go",
                "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\nseams = [\"b.s\", \"a.s\"]\ninterprets = [\"b.i\", \"a.i\"]\nunsupported = [\"b.u\", \"a.u\"]\n",
            ));
            let full = declaring("go", &["b.s", "a.s"], &["b.i", "a.i"], &["b.u", "a.u"]);
            assert_eq!(*value(&got), Some(running(plugin("go", &[], vec![full]))));
        },
    );
    s.case("空のマニフェストは、ない", || {
        let got = Config.manifest(&source("plugins/x/hozo-plugin.toml", ""));
        assert_eq!(*value(&got), None);
    });
    s.case(
        "語彙を配らず、トランスパイラも提供しないマニフェスト",
        || {
            let got = Config.manifest(&source("plugins/x/hozo-plugin.toml", "name = \"x\"\n"));
            assert_eq!(*value(&got), Some(plugin("x", &[], vec![])));
        },
    );
    s.case("語彙を配り、[read] を持つマニフェスト", || {
        let got = Config.manifest(&written(
            "http",
            "vocabulary = [\"spec/http.hozo\"]\ncontracts = [\"http.contracts\"]\n[read]\nnamespaces = [\"http\"]\n",
        ));
        let want = Manifest {
            reads: strings(&["http"]),
            contracts: strings(&["http.contracts"]),
            ..running(http())
        };
        assert_eq!(*value(&got), Some(want));
    });
    s.case(
        "requires、seams、interprets、unsupported がなければ、空",
        || {
            let got = Config.manifest(&written(
                "go",
                "[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n",
            ));
            assert_eq!(*value(&got), Some(running(go())));
        },
    );
    s.case(
        "プラグインの名前は、ディレクトリの名前。鍵 name は、name に入る",
        || {
            let got = Config.manifest(&source(
                "plugins/web/hozo-plugin.toml",
                "name = \"http\"\nvocabulary = [\"spec/http.hozo\"]\n",
            ));
            let want = Manifest {
                plugin: "web".to_string(),
                name: "http".to_string(),
                protocol: None,
                dir: "plugins/web".to_string(),
                vocabulary: strings(&["spec/http.hozo"]),
                transpilers: vec![],
                wasm: None,
                reads: vec![],
                contracts: vec![],
                coverage: false,
            };
            assert_eq!(*value(&got), Some(want));
        },
    );
    s.case(
        "coverage は、[coverage] の enabled。鍵がなければ、偽",
        || {
            let read = |text: &str| {
                value(&Config.manifest(&written("x", text)))
                    .clone()
                    .unwrap()
                    .coverage
            };
            assert!(read("[coverage]\nenabled = true\n"));
            assert!(!read("[coverage]\nenabled = false\n"));
            assert!(!read("[coverage]\n"));
            assert!(!read(""));
        },
    );
    s.case(
        "読んだ protocol は、鍵の値。鍵がなければ、ない",
        || {
            let got = Config.manifest(&written("x", "protocol = \"0.7\"\n"));
            assert_eq!(
                value(&got).as_ref().unwrap().protocol.as_deref(),
                Some("0.7")
            );
            let got = Config.manifest(&written("x", ""));
            assert_eq!(value(&got).as_ref().unwrap().protocol, None);
        },
    );
    s.finish();
}

/// 葉 `mismatched`: 版が合うか。
#[test]
fn versions() {
    let mut s = Suite::new();
    let off = |protocol: Option<&str>, version: &str| {
        let got = Config.mismatched(&vec![versioned("p", protocol)], &version.to_string());
        !value(&got).is_empty()
    };
    s.case(
        "大きい版が 0 なら、小さい版が同じものだけが、合う",
        || {
            assert!(!off(Some("0.7"), "0.7"));
            assert!(off(Some("0.6"), "0.7"));
            assert!(off(Some("0.8"), "0.7"));
            assert!(off(Some("1.7"), "0.7"));
        },
    );
    s.case(
        "大きい版が 1 以上なら、大きい版が同じで、小さい版が以下のものが、合う",
        || {
            assert!(!off(Some("2.3"), "2.3"));
            assert!(!off(Some("2.0"), "2.3"));
            assert!(off(Some("2.4"), "2.3"));
            assert!(off(Some("1.3"), "2.3"));
            assert!(off(Some("3.0"), "2.3"));
            assert!(!off(Some("2.9"), "2.10"));
            assert!(off(Some("2.10"), "2.9"));
        },
    );
    s.case("版の綴りでない protocol は、合わない", || {
        for protocol in [
            "", "1", "1.", ".1", "1.2.3", "v1.2", "1.x", "+1.2", "1.+2", "1.-2", " 1.2",
        ] {
            assert!(off(Some(protocol), "1.2"), "{protocol:?}");
        }
        assert!(off(None, "1.2"));
    });
    s.case(
        "版は、数として比べる。64 ビットに収まらない数は、版の綴りでない",
        || {
            assert!(!off(Some("0.07"), "0.7"));
            assert!(!off(Some("00.7"), "0.7"));
            assert!(off(Some("0.70"), "0.7"));
            assert!(!off(
                Some("0.18446744073709551615"),
                "0.18446744073709551615"
            ));
            assert!(off(
                Some("0.18446744073709551616"),
                "0.18446744073709551616"
            ));
            assert!(off(Some("１.２"), "1.2"));
            assert!(off(Some("1.2 "), "1.2"));
        },
    );
    s.case(
        "版の綴りでない version には、どれも合わない",
        || {
            assert!(off(Some("1.2"), "1"));
            assert!(off(Some("x"), "x"));
        },
    );
    s.finish();
}
