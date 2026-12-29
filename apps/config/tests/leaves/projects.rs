use super::*;

/// 葉 `rings`、`faulty`、`blocked`、`readable` と、そのメッセージ。
#[test]
fn projects() {
    let rings = |reach: &Reach| value(&Config.rings(reach)).clone();
    let faulty = |reach: &Reach| value(&Config.faulty(reach)).clone();
    let stuck =
        |reach: &Reach, faults: &[&str]| value(&Config.blocked(reach, &strings(faults))).clone();
    let read =
        |reach: &Reach, faults: &[&str]| value(&Config.readable(reach, &strings(faults))).clone();
    let late = |reach: &Reach, faults: &[&str]| {
        value(&Config.newly_blocked(reach, &strings(faults))).clone()
    };
    let mut s = Suite::new();
    s.case(
        "rings: 読む側のプロジェクトが、Reach.projects に入っていても、道は、読む側で終わる",
        || {
            let through = reach(
                &["a"],
                vec![
                    opened("a", &["b"]),
                    opened("b", &["."]),
                    opened(".", &["a"]),
                ],
            );
            assert_eq!(rings(&through), vec![ring(&[".", "a", "b", "."])]);
        },
    );
    s.case(
        "faulty: 読む側のプロジェクトを通って、自分に届くプロジェクトも、当たる",
        || {
            let through = reach(&["a"], vec![opened("a", &["."]), opened(".", &["a"])]);
            assert_eq!(faulty(&through), strings(&["a", "."]));
        },
    );
    s.case(
        "readable: 読む側のプロジェクトは、渡さない",
        || {
            let through = reach(
                &["a", "fine"],
                vec![
                    opened("a", &["."]),
                    opened("fine", &[]),
                    opened(".", &["a", "fine"]),
                ],
            );
            assert_eq!(read(&through, &[]), vec![other("fine", true)]);
        },
    );
    s.case(
        "newlyBlocked: faults に届く相手のうち、葉 faulty のプロジェクトに届く相手は、返さない",
        || {
            let mixed = reach(
                &["early", "late", "fine"],
                vec![
                    opened("early", &["gone", "third"]),
                    opened("late", &["third"]),
                    opened("fine", &[]),
                    absent("gone"),
                    opened("third", &[]),
                ],
            );
            assert_eq!(late(&mixed, &["third"]), vec![blocked("late", "third")]);
            assert_eq!(late(&mixed, &["gone", "early"]), vec![]);
            assert_eq!(late(&mixed, &[]), vec![]);
            assert_eq!(
                late(&mixed, &["fine", "late"]),
                vec![blocked("late", "late"), blocked("fine", "fine")]
            );
        },
    );
    s.case("rings: 読む側に戻らなければ、空", || {
        assert_eq!(rings(&reach(&[], vec![])), vec![]);
        let apart = reach(
            &["a", "b"],
            vec![
                opened("a", &["b"]),
                opened("b", &["c"]),
                opened("c", &["b"]),
            ],
        );
        assert_eq!(rings(&apart), vec![]);
    });
    s.case(
        "rings: 相手が、読む側のプロジェクトなら、読む側を、二つ",
        || {
            assert_eq!(rings(&reach(&["."], vec![])), vec![ring(&[".", "."])]);
        },
    );
    s.case(
        "rings: 読む側のディレクトリは、Reach.own",
        || {
            let mut elsewhere = reach(&["root", "."], vec![opened(".", &["root"])]);
            elsewhere.own = "root".to_string();
            assert_eq!(
                rings(&elsewhere),
                vec![ring(&["root", "root"]), ring(&["root", ".", "root"])]
            );
        },
    );
    s.case("rings: 道は、最も短いもの", || {
        let far = reach(
            &["a"],
            vec![
                opened("a", &["b", "c"]),
                opened("b", &["d"]),
                opened("c", &["."]),
                opened("d", &["."]),
            ],
        );
        assert_eq!(rings(&far), vec![ring(&[".", "a", "c", "."])]);
    });
    s.case(
        "rings: 同じ長さの道は、reads の順で、先のもの",
        || {
            let twice = reach(
                &["a"],
                vec![
                    opened("a", &["c", "b"]),
                    opened("b", &["."]),
                    opened("c", &["."]),
                ],
            );
            assert_eq!(rings(&twice), vec![ring(&[".", "a", "c", "."])]);
        },
    );
    s.case(
        "rings: 直接の相手ごとに一つで、並びは、direct の順",
        || {
            let both = reach(
                &["b", "idle", "a"],
                vec![
                    opened("b", &["."]),
                    opened("idle", &[]),
                    opened("a", &["b"]),
                ],
            );
            assert_eq!(
                rings(&both),
                vec![ring(&[".", "b", "."]), ring(&[".", "a", "b", "."])]
            );
        },
    );
    s.case(
        "rings: 相手を通って、その相手に戻る道があっても、終わる",
        || {
            let looped = reach(&["a"], vec![opened("a", &["b"]), opened("b", &["a", "."])]);
            assert_eq!(rings(&looped), vec![ring(&[".", "a", "b", "."])]);
        },
    );
    s.case("faulty: どれにも当たらなければ、空", || {
        assert_eq!(faulty(&reach(&[], vec![])), strings(&[]));
        let sound = reach(&["a"], vec![opened("a", &["b", "."]), opened("b", &[])]);
        assert_eq!(faulty(&sound), strings(&[]));
    });
    s.case("faulty: hozo.toml がない", || {
        let missing = reach(&["a"], vec![opened("a", &["b"]), absent("b")]);
        assert_eq!(faulty(&missing), strings(&["b"]));
    });
    s.case("faulty: 設定を読むときに、診断がある", || {
        let mut misread = opened("a", &[]);
        misread.loaded = Some(settings(true));
        assert_eq!(faulty(&reach(&["a"], vec![misread])), strings(&["a"]));
    });
    s.case(
        "faulty: 仕様のファイルを選ぶときに、診断がある",
        || {
            let mut barren = opened("a", &[]);
            barren.diagnostics = settings(true).diagnostics;
            assert_eq!(faulty(&reach(&["a"], vec![barren])), strings(&["a"]));
        },
    );
    s.case(
        "faulty: 自分から、自分に届く。届くだけのプロジェクトは、当たらない",
        || {
            let looped = reach(
                &["a"],
                vec![
                    opened("a", &["b"]),
                    opened("b", &["c"]),
                    opened("c", &["b"]),
                ],
            );
            assert_eq!(faulty(&looped), strings(&["b", "c"]));
            let own = reach(&["a"], vec![opened("a", &["a"])]);
            assert_eq!(faulty(&own), strings(&["a"]));
        },
    );
    s.case(
        "faulty: 読む側に届くだけのプロジェクトは、当たらない",
        || {
            let through = reach(&["a"], vec![opened("a", &["."])]);
            assert_eq!(faulty(&through), strings(&[]));
        },
    );
    s.case("faulty: 並びは、Reach.projects の順", || {
        let many = reach(
            &["z", "m", "a"],
            vec![absent("z"), opened("m", &[]), absent("a")],
        );
        assert_eq!(faulty(&many), strings(&["z", "a"]));
    });
    s.case(
        "blocked: faults に、届くものがなければ、空",
        || {
            let sound = reach(
                &["a"],
                vec![opened("a", &["b"]), opened("b", &[]), opened("c", &[])],
            );
            assert_eq!(stuck(&sound, &[]), vec![]);
            assert_eq!(stuck(&sound, &["c", "nowhere"]), vec![]);
        },
    );
    s.case(
        "blocked: その相手が faults にあれば、at は、その相手",
        || {
            let near = reach(&["a"], vec![opened("a", &["b"]), opened("b", &[])]);
            assert_eq!(stuck(&near, &["b", "a"]), vec![blocked("a", "a")]);
        },
    );
    s.case("blocked: at は、最も近いもの", || {
        let far = reach(
            &["a"],
            vec![
                opened("a", &["b", "c"]),
                opened("b", &["d"]),
                opened("c", &[]),
                opened("d", &[]),
            ],
        );
        assert_eq!(stuck(&far, &["d", "c"]), vec![blocked("a", "c")]);
        assert_eq!(stuck(&far, &["d"]), vec![blocked("a", "d")]);
    });
    s.case(
        "blocked: 同じ近さなら、reads の順で、先のもの",
        || {
            let twice = reach(
                &["a"],
                vec![opened("a", &["c", "b"]), opened("b", &[]), opened("c", &[])],
            );
            assert_eq!(stuck(&twice, &["b", "c"]), vec![blocked("a", "c")]);
        },
    );
    s.case("blocked: 輪の上の相手は、返さない", || {
        let ringed = reach(&["a", "."], vec![opened("a", &[".", "b"]), absent("b")]);
        assert_eq!(stuck(&ringed, &["a", "b", "."]), vec![]);
    });
    s.case(
        "blocked: 直接の相手ごとに一つで、並びは、direct の順",
        || {
            let many = reach(
                &["z", "fine", "a"],
                vec![
                    opened("z", &["b"]),
                    opened("fine", &[]),
                    opened("a", &["b"]),
                    opened("b", &[]),
                ],
            );
            assert_eq!(
                stuck(&many, &["b"]),
                vec![blocked("z", "b"), blocked("a", "b")]
            );
        },
    );
    s.case(
        "readable: 輪の上の相手と、読めない相手は、渡さない",
        || {
            let mixed = reach(
                &["ring", "bad", "good"],
                vec![
                    opened("ring", &["."]),
                    opened("bad", &["gone"]),
                    opened("good", &[]),
                    absent("gone"),
                ],
            );
            assert_eq!(read(&mixed, &["gone"]), vec![other("good", true)]);
        },
    );
    s.case("readable: faults がなければ、輪の上にない相手と、そこから届くプロジェクトを、Reach.projects の順に渡す", || {
        let all = reach(
            &["b", "a"],
            vec![opened("b", &["t"]), opened("a", &["b"]), opened("t", &[]), opened("stray", &[])],
        );
        assert_eq!(
            read(&all, &[]),
            vec![other("b", true), other("a", true), other("t", false)]
        );
    });
    s.case(
        "readable: 読めない相手だけから届くプロジェクトは、渡さない",
        || {
            let split = reach(
                &["bad", "good"],
                vec![
                    opened("bad", &["lonely", "shared"]),
                    opened("good", &["shared"]),
                    opened("lonely", &[]),
                    opened("shared", &[]),
                ],
            );
            assert_eq!(
                read(&split, &["bad"]),
                vec![other("good", true), other("shared", false)]
            );
        },
    );
    s.case(
        "ringMessage: 輪の上のディレクトリを、輪の順に含む",
        || {
            let dirs = ring(&["root", "alpha", "beta", "root"]);
            let text = value(&Config.ring_message(&dirs)).clone();
            let at = |dir: &str| text.find(dir).unwrap_or_else(|| panic!("{text}"));
            let last = text.rfind("root").unwrap();
            assert!(
                at("root") < at("alpha") && at("alpha") < at("beta") && at("beta") < last,
                "message: {text}"
            );
        },
    );
    s.case(
        "blockedMessage: 相手と、読めない元のディレクトリを含む。読めない訳ごとに、文が違う",
        || {
            let mut misread = opened("misread", &[]);
            misread.loaded = Some(settings(true));
            let every = reach(
                &["alpha"],
                vec![
                    opened("alpha", &["gone", "misread", "looped", "plain", "/abs"]),
                    absent("gone"),
                    absent("/abs"),
                    misread,
                    opened("looped", &["looped"]),
                    opened("plain", &[]),
                ],
            );
            let mut texts = Vec::new();
            for at in ["gone", "misread", "looped", "plain", "/abs"] {
                let text = value(&Config.blocked_message(&blocked("alpha", at), &every)).clone();
                assert!(text.contains("alpha"), "message: {text}");
                assert!(text.contains(at), "message: {text}");
                texts.push(text.replace(at, ""));
            }
            texts.sort();
            texts.dedup();
            assert_eq!(texts.len(), 5);
        },
    );
    s.finish();
}
