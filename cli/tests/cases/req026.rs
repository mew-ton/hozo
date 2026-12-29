//! `Requirement.CLI_REQ26` のケース。

use super::*;

pub(super) fn cli_req26(t: &mut Suite) {
    const DISK: &str = "namespace a {\n  /** m */\n  export model M { x: string; }\n}\n";
    const EDITED: &str = "namespace a {\n  /** m */\n  export model M { y: string; }\n}\n";
    let saved = || notice("textDocument/didSave", r#"{"textDocument":{"uri":"x"}}"#);
    let watched = || notice("workspace/didChangeWatchedFiles", r#"{"changes":[]}"#);
    // プラグインが、a.hozo に、warning PLG を返す。
    let complaining = || {
        let p = emitting(&[("a", "gen/a")]);
        let found = diagnostic(Severity::Warning, "PLG", "p", Some("a.hozo"), None);
        p.asked.borrow_mut().diagnostics = vec![found];
        p
    };
    t.case(
        "Saved は、プラグインに頼む。同じ中身でも、頼む",
        || {
            let p = complaining();
            let (got, asked) = p.serve_asking(&[p.initialize(), saved(), saved()]);
            assert_eq!(asked, 2);
            assert_eq!(
                published(&got[1..]),
                vec![publish(&p.uri("a.hozo"), &[("PLG", 0, 0)])]
            );
        },
    );
    t.case("Initialized は、頼まない", || {
        let p = complaining();
        let (got, asked) = p.serve_asking(&[p.initialize(), INITIALIZED.to_string()]);
        assert_eq!((got.len(), asked), (1, 0));
    });
    t.case(
        "Opened と Watched は、覚えている診断の中身が、今の中身と同じなら、頼まない",
        || {
            let p = complaining();
            let uri = p.uri("a.hozo");
            let (got, asked) = p.serve_asking(&[
                p.initialize(),
                did_open(&uri, DISK),
                watched(),
                did_open(&uri, DISK),
                INITIALIZED.to_string(),
            ]);
            assert_eq!(asked, 1);
            assert_eq!(published(&got[1..]), vec![publish(&uri, &[("PLG", 0, 0)])]);
            let (_, asked) = p.serve_asking(&[p.initialize(), watched(), did_open(&uri, EDITED)]);
            assert_eq!(asked, 2);
        },
    );
    t.case(
        "中身は、hozo.toml と、語彙のファイルも",
        || {
            let p = complaining();
            let config = fs::read_to_string(p.root.join("hozo.toml")).unwrap();
            let (_, asked) = p.serve_asking(&[p.initialize(), watched(), watched()]);
            assert_eq!(asked, 1);
            let (_, asked) = p.serve_asking(&[
                p.initialize(),
                watched(),
                did_open(&p.uri("hozo.toml"), &format!("{config}\n")),
            ]);
            assert_eq!(asked, 2);
            let (_, asked) = p.serve_asking(&[
                p.initialize(),
                watched(),
                did_open(&p.uri("plugins/golang/spec/v.hozo"), "namespace go { }\n"),
            ]);
            assert_eq!(asked, 2);
        },
    );
    t.case("Changed と Closed は、頼まない。中身が変われば、配線 inspected の診断に戻り、中身が戻れば、覚えている診断", || {
            let p = complaining();
            let uri = p.uri("a.hozo");
            let plg = vec![publish(&uri, &[("PLG", 0, 0)])];
            let none = vec![publish(&uri, &[])];
            let gate = Gate::shut();
            let mut live = p.live(gate.clone());
            live.send(&p.initialize());
            live.next();
            live.send(&did_open(&uri, EDITED));
            gate.wait(1);
            gate.pass();
            assert_eq!(published(&[live.next()]), plg);
            live.send(&did_close(&uri));
            assert_eq!(published(&[live.next()]), none);
            live.send(&did_open(&uri, DISK));
            gate.wait(2);
            gate.pass();
            assert_eq!(published(&[live.next()]), plg);
            // 覚えるのは、最後の一つ: 最初の中身（EDITED）の診断は、覚えていない。
            live.send(&did_change(&uri, EDITED));
            assert_eq!(published(&[live.next()]), none);
            live.send(&did_change(&uri, DISK));
            assert_eq!(published(&[live.next()]), plg);
            assert_eq!((live.end(), gate.entered()), (0, 2));
            assert_eq!(live.written, b"");
        });
    t.case(
        "頼んでいる間も、次のメッセージに答える。答えが来たら、出す",
        || {
            let p = complaining();
            let gate = Gate::shut();
            let mut live = p.live(gate.clone());
            live.send(&p.initialize());
            live.next();
            live.send(&saved());
            gate.wait(1);
            assert_eq!(live.settled(2), Vec::<String>::new());
            gate.pass();
            assert_eq!(
                published(&[live.next()]),
                vec![publish(&p.uri("a.hozo"), &[("PLG", 0, 0)])]
            );
            assert_eq!(live.end(), 0);
        },
    );
    t.case(
        "頼んでいる間に、中身が変われば、答えを捨てる",
        || {
            let p = complaining();
            let gate = Gate::shut();
            let mut live = p.live(gate.clone());
            live.send(&p.initialize());
            live.next();
            live.send(&saved());
            gate.wait(1);
            live.send(&did_change(&p.uri("a.hozo"), EDITED));
            assert_eq!(live.settled(2), Vec::<String>::new());
            gate.pass();
            assert_eq!((live.end(), gate.entered()), (0, 1));
            assert_eq!(live.written, b"");
        },
    );
    t.case(
        "頼んでいる間の Saved は、答えが来た後で、もう一度だけ頼む",
        || {
            let p = complaining();
            let gate = Gate::shut();
            let mut live = p.live(gate.clone());
            live.send(&p.initialize());
            live.next();
            live.send(&saved());
            gate.wait(1);
            live.send(&saved());
            live.send(&saved());
            assert_eq!(live.settled(2), Vec::<String>::new());
            gate.pass();
            assert_eq!(
                published(&[live.next()]),
                vec![publish(&p.uri("a.hozo"), &[("PLG", 0, 0)])]
            );
            gate.wait(2);
            gate.pass();
            assert_eq!((live.end(), gate.entered()), (0, 2));
            assert_eq!(live.written, b"");
        },
    );
    t.case(
        "頼んでいる中身が、今の中身と同じなら、Opened と Watched は、頼まない",
        || {
            let p = complaining();
            let uri = p.uri("a.hozo");
            let gate = Gate::shut();
            let mut live = p.live(gate.clone());
            live.send(&p.initialize());
            live.next();
            live.send(&watched());
            gate.wait(1);
            live.send(&watched());
            live.send(&did_open(&uri, DISK));
            assert_eq!(live.settled(2), Vec::<String>::new());
            gate.pass();
            assert_eq!(
                published(&[live.next()]),
                vec![publish(&uri, &[("PLG", 0, 0)])]
            );
            assert_eq!((live.end(), gate.entered()), (0, 1));
        },
    );
    t.case("Exit は、頼んでいる答えを、待たない", || {
        let p = complaining();
        let gate = Gate::shut();
        let mut live = p.live(gate.clone());
        live.send(&p.initialize());
        live.next();
        live.send(&saved());
        gate.wait(1);
        live.send(r#"{"jsonrpc":"2.0","method":"exit"}"#);
        assert_eq!(live.ended(), 0);
    });
    t.case("配線 diagnosed が、誤りで終われば、配線 inspected の診断と、LSP_REQ2。覚えて、続ける", || {
            let p = complaining();
            // 名前の書き方に合わない model: 配線 inspected の診断（warning）が、一つ。
            p.file("a.hozo", "namespace a {\n  /** m */\n  export model bad_name { x: string; }\n}\n");
            *p.crashed.borrow_mut() = Some(Crashed {
                plugin: "golang".to_string(),
                reason: "止まった".to_string(),
            });
            let gate = Gate::shut();
            let mut live = p.live(gate.clone());
            live.send(&p.initialize());
            live.next();
            live.send(&saved());
            assert_eq!(published(&[live.next()])[0].0, p.uri("a.hozo"));
            gate.wait(1);
            gate.pass();
            let body = live.next();
            assert_eq!(
                published(std::slice::from_ref(&body)),
                vec![publish(&p.uri("hozo.toml"), &[("LSP_REQ2", 0, 0)])]
            );
            let message: serde_json::Value = serde_json::from_str(&body).unwrap();
            let last = &message["params"]["diagnostics"][0];
            assert_eq!(last["severity"], 2);
            assert_eq!(
                last["message"],
                "プラグインの check が、最後まで走らなかった（プラグインの診断は、出ていない）: hozo.plugin_host.Crashed: golang: 止まった"
            );
            live.send(&watched());
            assert_eq!(live.settled(2), Vec::<String>::new());
            assert_eq!((live.end(), gate.entered()), (0, 1));
        });
}
