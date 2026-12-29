//! `Requirement.CONFIG_REQ33` のケース。

use super::*;

pub(super) fn config_req33(t: &mut Suite) {
    /// マニフェスト `plugins/p/hozo-plugin.toml`（中身は `content` だけ）一つの、診断のコードと、プラグインに数えたか。
    fn judged(content: &str) -> (Vec<String>, bool) {
        let got = vocabulary(&loaded(&["p"], &[]), &[bare_manifest("plugins/p", content)]);
        let manifest = Some("plugins/p/hozo-plugin.toml");
        let about = got
            .diagnostics
            .iter()
            .filter(|each| each.file.as_deref() == manifest);
        (
            about.map(|each| each.code.clone()).collect(),
            !got.files.is_empty(),
        )
    }
    /// 読める、いちばん多くの鍵を持つマニフェスト。
    const FULL: &str = "name = \"p\"\nwasm = \"bin/plugin.wasm\"\nprotocol = \"0.1\"\nvocabulary = [\"v.hozo\"]\ncontracts = [\"c\"]\n\n[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\nrequires = [\"base\"]\nseams = [\"a.s\"]\ninterprets = [\"a.i\"]\nunsupported = [\"a.u\"]\n\n[transpiler.language_options]\nfills = [\"anything\"]\nany = { deep = 1 }\n\n[read]\nnamespaces = [\"a\"]\n\n[import]\nformats = [\"openapi\"]\n\n[coverage]\nenabled = true\n";
    let unreadable = |content: &str| {
        assert_eq!(
            judged(content),
            (vec!["MAN_REQ3".to_string()], false),
            "{content}"
        );
    };
    t.case(
        "知っている鍵だけのマニフェストは、診断にせず、プラグインに数える",
        || {
            assert_eq!(judged(FULL), (vec![], true));
            assert_eq!(
                judged("name = \"p\"\nvocabulary = [\"v.hozo\"]\n"),
                (vec![], true)
            );
        },
    );
    t.case("知らない鍵のあるマニフェストは、読めない: ルート、[[transpiler]]、[read]、[import]、[coverage]", || {
            for (at, with) in [
                ("name = \"p\"\n", "name = \"p\"\nnosuch = 1\n"),
                ("language = \"go\"\n", "language = \"go\"\nnosuch = 1\n"),
                ("namespaces = [\"a\"]\n", "namespaces = [\"a\"]\nnosuch = 1\n"),
                ("formats = [\"openapi\"]\n", "formats = [\"openapi\"]\nnosuch = 1\n"),
                ("enabled = true\n", "enabled = true\nnosuch = 1\n"),
            ] {
                assert_eq!(FULL.matches(at).count(), 1, "{at}");
                unreadable(&FULL.replace(at, with));
            }
        });
    t.case("値の型が違うマニフェストは、読めない", || {
            for (at, with) in [
                ("name = \"p\"\n", "name = 1\n"),
                ("wasm = \"bin/plugin.wasm\"\n", "wasm = [\"bin/plugin.wasm\"]\n"),
                ("protocol = \"0.1\"\n", "protocol = 0.1\n"),
                ("vocabulary = [\"v.hozo\"]\n", "vocabulary = \"v.hozo\"\n"),
                ("contracts = [\"c\"]\n", "contracts = [1]\n"),
                ("language = \"go\"\n", "language = 1\n"),
                ("requires = [\"base\"]\n", "requires = \"base\"\n"),
                ("seams = [\"a.s\"]\n", "seams = [1]\n"),
                ("interprets = [\"a.i\"]\n", "interprets = \"a.i\"\n"),
                ("unsupported = [\"a.u\"]\n", "unsupported = \"a.u\"\n"),
                ("namespaces = [\"a\"]\n", "namespaces = \"a\"\n"),
                ("formats = [\"openapi\"]\n", "formats = \"openapi\"\n"),
                ("enabled = true\n", "enabled = \"yes\"\n"),
            ] {
                assert_eq!(FULL.matches(at).count(), 1, "{at}");
                unreadable(&FULL.replace(at, with));
            }
            unreadable("name = \"p\"\ntranspiler = \"go\"\n");
            unreadable("name = \"p\"\nread = \"a\"\n");
            unreadable("name = \"p\"\nimport = [\"openapi\"]\n");
            unreadable("name = \"p\"\ncoverage = true\n");
            unreadable("name = \"p\"\nwasm = \"w\"\n[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\nlanguage_options = \"x\"\n");
        });
    t.case(
        "language_options に、JSON に写せない値（日時、inf、nan）があるマニフェストは、読めない",
        || {
            for value in ["1979-05-27", "inf", "[{ deep = nan }]"] {
                unreadable(&FULL.replace("fills = [\"anything\"]", &format!("fills = {value}")));
            }
        },
    );
    t.case(
        "name が、ないか、空のマニフェストは、読めない",
        || {
            unreadable("vocabulary = [\"v.hozo\"]\n");
            unreadable("name = \"\"\nvocabulary = [\"v.hozo\"]\n");
        },
    );
    t.case("動かす口（[[transpiler]]、[read]、空でない [import] の formats）があるのに、wasm がなければ、読めない", || {
            unreadable("name = \"p\"\n[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n");
            unreadable("name = \"p\"\n[read]\nnamespaces = [\"a\"]\n");
            unreadable("name = \"p\"\n[import]\nformats = [\"openapi\"]\n");
            assert_eq!(judged("name = \"p\"\nvocabulary = [\"v.hozo\"]\n[import]\nformats = []\n[coverage]\nenabled = true\n"), (vec![], true));
        });
    t.case(
        "wasm が、空か、マニフェストのディレクトリの中を指す相対パスでなければ、読めない",
        || {
            for wasm in [
                "",
                "/abs/plugin.wasm",
                "../plugin.wasm",
                "a/../../plugin.wasm",
            ] {
                unreadable(&format!(
                    "name = \"p\"\nwasm = \"{wasm}\"\nvocabulary = [\"v.hozo\"]\n"
                ));
            }
            assert_eq!(
                judged("name = \"p\"\nwasm = \"a/../plugin.wasm\"\nvocabulary = [\"v.hozo\"]\n"),
                (vec![], true)
            );
        },
    );
    t.case("[[transpiler]] に、name か language がないか、空なら、読めない。同じ name が二つあっても、読めない", || {
            let with = |body: &str| format!("name = \"p\"\nwasm = \"w\"\n[[transpiler]]\n{body}");
            unreadable(&with("language = \"go\"\n"));
            unreadable(&with("name = \"\"\nlanguage = \"go\"\n"));
            unreadable(&with("name = \"go\"\n"));
            unreadable(&with("name = \"go\"\nlanguage = \"\"\n"));
            unreadable(&with("name = \"go\"\nlanguage = \"go\"\n[[transpiler]]\nname = \"go\"\nlanguage = \"ts\"\n"));
        });
    t.case("requires に、空の文字列か、自分の名前か、同じ名前が二度あれば、読めない", || {
            let with = |requires: &str| format!("name = \"p\"\nwasm = \"w\"\n[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\nrequires = {requires}\n");
            unreadable(&with("[\"\"]"));
            unreadable(&with("[\"base\", \"go\"]"));
            unreadable(&with("[\"base\", \"other\", \"base\"]"));
            assert_eq!(judged(&with("[\"base\", \"other\"]")).0, Vec::<String>::new());
        });
    t.case("seams か interprets に、空の文字列か、同じ FQN が二度あれば、読めない。両方にある FQN も、読めない", || {
            let with = |lists: &str| format!("name = \"p\"\nwasm = \"w\"\n[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\n{lists}");
            unreadable(&with("seams = [\"\"]\n"));
            unreadable(&with("seams = [\"a.s\", \"a.s\"]\n"));
            unreadable(&with("interprets = [\"\"]\n"));
            unreadable(&with("interprets = [\"a.i\", \"a.i\"]\n"));
            unreadable(&with("seams = [\"a.s\", \"a.x\"]\ninterprets = [\"a.i\", \"a.x\"]\n"));
            assert_eq!(judged(&with("seams = [\"a.s\"]\ninterprets = [\"a.i\"]\nunsupported = [\"a.s\", \"a.s\", \"\"]\n")).0, Vec::<String>::new());
        });
    t.case(
        "[read] の namespaces が、ないか、空か、空の文字列か、同じ名前を二度持てば、読めない",
        || {
            let with = |body: &str| format!("name = \"p\"\nwasm = \"w\"\n[read]\n{body}");
            unreadable(&with(""));
            unreadable(&with("namespaces = []\n"));
            unreadable(&with("namespaces = [\"\"]\n"));
            unreadable(&with("namespaces = [\"a\", \"a\"]\n"));
        },
    );
    t.case("鍵 command のあるマニフェストは、診断 MAN_REQ5。ほかの誤りがあっても、これ一つ", || {
            let coded = |code: &str| (vec![code.to_string()], false);
            assert_eq!(judged(&format!("command = [\"old\"]\n{FULL}")), coded("MAN_REQ5"));
            assert_eq!(judged("command = \"old\"\nnosuch = 1\n[[transpiler]]\nrequires_vocabulary = [\"http\"]\n"), coded("MAN_REQ5"));
        });
    t.case("[[transpiler]] に requires_vocabulary のあるマニフェストは、診断 MAN_REQ6。読めない中身でも、これ一つ", || {
            let coded = |code: &str| (vec![code.to_string()], false);
            assert_eq!(judged(&FULL.replace("requires = [\"base\"]\n", "requires_vocabulary = [\"http\"]\n")), coded("MAN_REQ6"));
            assert_eq!(judged("nosuch = 1\n[[transpiler]]\nname = \"a\"\n[[transpiler]]\nrequires_vocabulary = 1\n"), coded("MAN_REQ6"));
        });
    t.case("なくした鍵も、置き場が違えば、知らない鍵: [[transpiler]] の command と、ルートの requires_vocabulary", || {
            unreadable("name = \"p\"\nwasm = \"w\"\n[[transpiler]]\nname = \"go\"\nlanguage = \"go\"\ncommand = 1\n");
            unreadable("name = \"p\"\nrequires_vocabulary = []\n");
        });
    t.case(
        "空の transpiler と、formats のない [import] は、wasm を求めない",
        || {
            assert_eq!(
                judged("name = \"p\"\nvocabulary = [\"v.hozo\"]\ntranspiler = []\n[import]\n"),
                (vec![], true)
            );
        },
    );
    t.case(
        "TOML として読めないマニフェストは、なくした鍵の綴りがあっても、MAN_REQ3",
        || {
            unreadable("command = [\"old\"\n");
        },
    );
    t.case(
        "語彙のパスが、ドライブで始まれば、上に出る",
        || {
            let got = judged("name = \"p\"\nvocabulary = [\"C:/v.hozo\"]\n");
            assert_eq!(got, (vec!["MAN_REQ3".to_string()], false));
        },
    );
    t.case(
        "語彙のパスが、ディレクトリの上に出るマニフェストは、name が違っても、MAN_REQ3 一つ",
        || {
            assert_eq!(
                judged("name = \"other\"\nvocabulary = [\"../v.hozo\"]\n"),
                (vec!["MAN_REQ3".to_string()], false)
            );
        },
    );
    t.case("鍵 name が、ディレクトリの名前と違うマニフェストは、診断 MAN_REQ2 で、プラグインに数えない", || {
            assert_eq!(judged("name = \"other\"\nvocabulary = [\"v.hozo\"]\n"), (vec!["MAN_REQ2".to_string()], false));
            assert_eq!(judged("name = \"P\"\nvocabulary = [\"v.hozo\"]\n"), (vec!["MAN_REQ2".to_string()], false));
        });
    t.case(
        "診断は、重さが error で、位置を持たない",
        || {
            for content in [
                "command = 1\n",
                "[[transpiler]]\nrequires_vocabulary = 1\n",
                "nosuch = 1\n",
                "name = \"other\"\n",
            ] {
                let got = vocabulary(&loaded(&[], &[]), &[bare_manifest("plugins/p", content)]);
                assert_eq!(got.diagnostics.len(), 1, "{content}");
                assert_eq!(got.diagnostics[0].severity, Severity::Error);
                assert_eq!(got.diagnostics[0].range, None);
                assert!(!got.diagnostics[0].message.is_empty());
            }
        },
    );
}
