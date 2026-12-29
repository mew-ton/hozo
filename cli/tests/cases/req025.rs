//! `Requirement.CLI_REQ25` のケース。

use super::*;

pub(super) fn cli_req25(t: &mut Suite) {
    let saved = || notice("textDocument/didSave", r#"{"textDocument":{"uri":"x"}}"#);
    let watched = || notice("workspace/didChangeWatchedFiles", r#"{"changes":[]}"#);
    t.case(
        "hozo.toml がなければ、仕様のファイルごとに LSP_REQ1 を足す",
        || {
            let p = Project::new();
            p.file("a.hozo", BROKEN_SPEC)
                .file("b.hozo", "namespace b {}\n");
            let got = p.serve(&[p.initialize(), INITIALIZED.to_string()]);
            assert_eq!(
                published(&got[1..]),
                vec![
                    publish(&p.uri("a.hozo"), &[("RES_REQ1", 0, 48), ("LSP_REQ1", 0, 0)]),
                    publish(&p.uri("b.hozo"), &[("LSP_REQ1", 0, 0)]),
                ]
            );
        },
    );
    t.case(
        "Initialized で、診断を送る。位置は、選んだ数え方",
        || {
            let p = Project::configured();
            p.file("a.hozo", BROKEN_SPEC);
            let got = p.serve(&[p.initialize(), INITIALIZED.to_string()]);
            assert_eq!(
                published(&got[1..]),
                vec![publish(&p.uri("a.hozo"), &[("RES_REQ1", 0, 48)])]
            );
            let message: serde_json::Value = serde_json::from_str(&got[1]).unwrap();
            let diagnostic = &message["params"]["diagnostics"][0];
            assert_eq!(diagnostic["severity"], 1);
            assert_eq!(diagnostic["source"], "hozoc");
            assert_eq!(diagnostic["range"]["end"]["character"], 52);
        },
    );
    t.case(
        "診断がなければ、何も送らない。同じ診断は、送り直さない",
        || {
            let p = Project::configured();
            p.file("a.hozo", SOUND_SPEC);
            let got = p.serve(&[p.initialize(), INITIALIZED.to_string(), saved(), watched()]);
            assert_eq!(got.len(), 1);
            p.file("a.hozo", BROKEN_SPEC);
            let got = p.serve(&[p.initialize(), INITIALIZED.to_string(), saved(), watched()]);
            assert_eq!(got.len(), 2);
        },
    );
    t.case(
        "開いている文書の中身は、ディスクの中身より、優先する。閉じたら、ディスクの中身に戻る",
        || {
            let p = Project::configured();
            p.file("a.hozo", BROKEN_SPEC);
            let uri = p.uri("a.hozo");
            let got = p.serve(&[
                p.initialize(),
                did_open(&uri, SOUND_SPEC),
                did_change(&uri, &format!("\n{BROKEN_SPEC}")),
                did_close(&uri),
            ]);
            let want = [
                publish(&uri, &[]),
                publish(&uri, &[("RES_REQ1", 1, 48)]),
                publish(&uri, &[("RES_REQ1", 0, 48)]),
            ];
            // 開く前に、送っていないので、誤りのない中身で開いても、空の通知は、送らない。
            assert_eq!(published(&got[1..]), want[1..]);
            let got = p.serve(&[
                p.initialize(),
                INITIALIZED.to_string(),
                did_open(&uri, SOUND_SPEC),
            ]);
            assert_eq!(
                published(&got[1..]),
                vec![publish(&uri, &[("RES_REQ1", 0, 48)]), want[0].clone()]
            );
        },
    );
    t.case(
        "ディスクにないファイルは、開いていても、足さない",
        || {
            let p = Project::configured();
            p.file("a.hozo", SOUND_SPEC);
            let got = p.serve(&[p.initialize(), did_open(&p.uri("b.hozo"), BROKEN_SPEC)]);
            assert_eq!(got.len(), 1);
        },
    );
    t.case(
        "ルートの外の、別のプロジェクトのファイルも、開いている中身で読む",
        || {
            let p = Project::configured();
            p.file("hozo.toml", "[hozo]\nprojects = [\"../lib\"]\n");
            p.file(
                "a.hozo",
                "namespace a { /** m */ model M { /** i */ id: lib.T; } }\n",
            );
            p.file("../lib/hozo.toml", "");
            p.file(
                "../lib/t.hozo",
                "namespace lib { /** t */ export model T { /** i */ id: string; } }\n",
            );
            let got = p.serve(&[p.initialize(), INITIALIZED.to_string()]);
            assert_eq!(got.len(), 1, "{got:?}");
            let outside = file_uri(&p.outside("lib/t.hozo"));
            let got = p.serve(&[p.initialize(), did_open(&outside, "namespace lib { }\n")]);
            let sent = published(&got[1..]);
            assert_eq!(sent.len(), 1, "{got:?}");
            assert_eq!(sent[0].0, p.uri("a.hozo"));
        },
    );
    t.case(
        "設定の診断も、送る。位置のない診断は、0 行 0 文字",
        || {
            let p = Project::configured();
            p.file("hozo.toml", BROKEN_TOML);
            let got = p.serve(&[p.initialize(), INITIALIZED.to_string()]);
            let sent = published(&got[1..]);
            assert_eq!(sent.len(), 1, "{got:?}");
            assert_eq!(sent[0].0, p.uri("hozo.toml"));
            assert_eq!((sent[0].1[0].1, sent[0].1[0].2), (0, 0));
        },
    );
    t.case(
        "開いている hozo.toml の中身も、優先する",
        || {
            let p = Project::configured();
            p.file("hozo.toml", "");
            let got = p.serve(&[p.initialize(), did_open(&p.uri("hozo.toml"), BROKEN_TOML)]);
            assert_eq!(published(&got[1..]).len(), 1, "{got:?}");
        },
    );
    t.case(
        "配線 inspected が、誤りで終われば、出し直さず、続ける",
        || {
            let p = Project::configured();
            fs::write(p.root.join("a.hozo"), [0xff, 0xfe]).unwrap();
            let got = p.serve(&[
                p.initialize(),
                INITIALIZED.to_string(),
                r#"{"jsonrpc":"2.0","id":2,"method":"shutdown"}"#.to_string(),
            ]);
            assert_eq!(got.len(), 2, "{got:?}");
            assert_eq!(got[1], r#"{"jsonrpc":"2.0","id":2,"result":null}"#);
        },
    );
}
