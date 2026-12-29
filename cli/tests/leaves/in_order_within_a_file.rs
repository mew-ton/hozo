use super::*;

/// 同じファイルの中は、位置なし、始まり、エラーコード、メッセージの順。エラーコードと、メッセージは、バイトの辞書順。
#[test]
fn in_order_within_a_file() {
    let at = |start, code: &str, message: &str| {
        diagnostic(Severity::Error, code, message, Some("a.hozo"), start)
    };
    let spec = vec![
        at(Some((1, 1)), "SYN_REQ2", "a"),
        at(Some((1, 1)), "SYN_REQ10", "b"),
        at(Some((1, 1)), "SYN_REQ10", "a"),
        at(Some((1, 2)), "DOC_REQ1", "a"),
        at(None, "WIRE_REQ1", "z"),
    ];
    let got = cli().in_order(&vec![], &vec![], &spec).unwrap();
    let file = Some("a.hozo");
    let want = vec![
        (file, None, "WIRE_REQ1", "z"),
        (file, Some((1, 1)), "SYN_REQ10", "a"),
        (file, Some((1, 1)), "SYN_REQ10", "b"),
        (file, Some((1, 1)), "SYN_REQ2", "a"),
        (file, Some((1, 2)), "DOC_REQ1", "a"),
    ];
    assert_eq!(keys(&got), want);
}

/// 順の鍵が同じなら、渡した順（設定、語彙、仕様）: 重さと、終わりの位置は、順に関わらない。
#[test]
fn in_order_keeps_the_given_order_for_equal_keys() {
    let ending = |severity, line| Diagnostic {
        range: Some(Range {
            start: Position { line: 1, col: 1 },
            end: Position { line, col: 1 },
        }),
        ..diagnostic(severity, "X_REQ1", "m", Some("a.hozo"), None)
    };
    let config = vec![ending(Severity::Warning, 9)];
    let plugins = vec![ending(Severity::Error, 5)];
    let spec = vec![ending(Severity::Warning, 1), ending(Severity::Error, 7)];
    let got = cli().in_order(&config, &plugins, &spec).unwrap();
    let ends: Vec<i64> = got
        .iter()
        .map(|each| each.range.as_ref().unwrap().end.line)
        .collect();
    assert_eq!(ends, vec![9, 5, 1, 7]);
}

#[test]
fn search_dirs_without_a_config_file_is_empty() {
    let configured = Loaded {
        plugin_dirs: strings(&["plugins"]),
        ..loaded()
    };
    let got = cli().search_dirs(&None, &configured, &joined(&["/first"]));
    assert_eq!(got.unwrap(), Vec::<String>::new());
}

#[test]
fn search_dirs_without_plugin_path_is_plugin_dirs() {
    let configured = Loaded {
        plugin_dirs: strings(&["plugins"]),
        ..loaded()
    };
    let file = Some(source("hozo.toml", ""));
    let got = cli().search_dirs(&file, &configured, &None);
    assert_eq!(got.unwrap(), strings(&["plugins"]));
    let got = cli().search_dirs(&file, &configured, &Some(String::new()));
    assert_eq!(got.unwrap(), strings(&["plugins"]));
}

#[test]
fn merged_of_nothing_is_empty() {
    assert_eq!(cli().merged(&vec![], &vec![]).unwrap(), vec![]);
}

/// `Reach.projects` の、直接の相手の後ろは、読む側に近い順。同じ近さなら、たどった順。読む側のプロジェクトも、届けば、入る。
#[test]
fn reached_lists_projects_nearest_first() {
    let opening = |projects: &[&str]| Opening {
        loaded: reading(projects),
        files: vec![],
        diagnostics: vec![],
    };
    let calls = Roads {
        located: vec![
            ((".", "a"), located("a", true)),
            ((".", "b"), located("b", true)),
            (("a", "x"), located("a/x", true)),
            (("b", "y"), located("b/y", true)),
            (("b", ".."), located(".", true)),
            (("a/x", "deep"), located("a/x/deep", false)),
        ],
        openings: vec![
            ("a", opening(&["x"])),
            ("b", opening(&["y", ".."])),
            ("a/x", opening(&["deep"])),
            ("b/y", opening(&[])),
            (".", opening(&["a"])),
        ],
        ..Roads::default()
    };
    let got = cli().reached(&calls, &reading(&["a", "b"])).unwrap();
    let dirs: Vec<&str> = got.projects.iter().map(|each| each.dir.as_str()).collect();
    assert_eq!(dirs, vec!["a", "b", "a/x", "b/y", ".", "a/x/deep"]);
    assert_eq!(got.direct, strings(&["a", "b"]));
}

#[test]
fn reached_without_projects_is_empty() {
    let calls = Roads::default();
    let want = Reach {
        own: ".".to_string(),
        direct: vec![],
        projects: vec![],
    };
    assert_eq!(cli().reached(&calls, &reading(&[])).unwrap(), want);
}

pub(super) fn matching(patterns: &[&str]) -> Vec<String> {
    cli().scoped_paths(&specs(), &strings(patterns)).unwrap()
}

#[test]
fn scoped_paths_without_patterns_is_every_file() {
    assert_eq!(matching(&[]), paths(&specs()));
}

/// `*` は、`/` を越えない。
#[test]
fn scoped_paths_star_stays_in_a_directory() {
    assert_eq!(matching(&["spec/*"]), vec!["spec/a.hozo"]);
    assert_eq!(matching(&["*.hozo"]), Vec::<String>::new());
}

#[test]
fn scoped_paths_folds_the_pattern() {
    for pattern in ["./spec/*.hozo", "spec//*.hozo", "other/../spec/*.hozo"] {
        assert_eq!(matching(&[pattern]), vec!["spec/a.hozo"], "{pattern}");
    }
}

/// `/` で始まる glob、畳むと空になる glob、glob として読めない綴りは、どのファイルにも合わない。同じ並びの、ほかの glob は、合う。
#[test]
fn scoped_paths_ignores_patterns_that_match_nothing() {
    for pattern in ["/spec/*.hozo", "spec/..", ".", "spec/[a.hozo"] {
        assert_eq!(matching(&[pattern]), Vec::<String>::new(), "{pattern}");
        assert_eq!(
            matching(&[pattern, "other/*"]),
            vec!["other/c.hozo"],
            "{pattern}"
        );
    }
}

#[test]
fn declared_in_of_an_empty_program_is_empty() {
    let analysis = hozo_analyzer::ops().analyze(&vec![], &vec![], &vec![]);
    let got = cli()
        .declared_in(&analysis.unwrap().program, &vec![])
        .unwrap();
    assert_eq!(got, vec![]);
}

/// 契約の名前空間と、その下の名前空間の宣言は、入れない。名前が、契約の名前で始まるだけの名前空間は、入れる。
#[test]
fn declared_in_leaves_out_contract_namespaces() {
    let text = "namespace a {\n  model M { x: int; }\n  namespace c {\n    model M { x: int; }\n    namespace d {\n      model M { x: int; }\n    }\n  }\n  namespace cx {\n    model M { x: int; }\n  }\n}\n";
    let analysis = hozo_analyzer::ops().analyze(&vec![source("a.hozo", text)], &vec![], &vec![]);
    let contracts = strings(&["b", "a.c"]);
    let got = cli()
        .declared_in(&analysis.unwrap().program, &contracts)
        .unwrap();
    let names: Vec<&str> = got.iter().map(|one| one.namespace.as_str()).collect();
    assert_eq!(names, ["a", "a.cx"]);
}

/// 返すのは、`hozo.toml` があり、設定にも単位にも error の診断がなく、置き場のある持ち主を、`chosen` に最初に出た順。
#[test]
fn owners_are_the_housed_plugins_in_chosen_order() {
    let calls = Owners {
        configured: vec!["late", "misloaded", "misconfigured", "homeless", "early"],
        misloaded: vec!["misloaded"],
        misconfigured: vec!["misconfigured"],
        homeless: vec!["homeless"],
        ..Owners::default()
    };
    let chosen = vec![
        vocabulary("early", "a.hozo"),
        vocabulary("bare", "a.hozo"),
        vocabulary("misloaded", "a.hozo"),
        vocabulary("misconfigured", "a.hozo"),
        vocabulary("homeless", "a.hozo"),
        vocabulary("late", "a.hozo"),
        vocabulary("early", "b.hozo"),
    ];
    let got = cli().owners(&calls, &chosen, &vec![], &None).unwrap();
    assert_eq!(got, vec![abroad("early"), abroad("late")]);
}

#[test]
fn owners_without_plugin_path_searches_only_the_owner_dirs() {
    let seen = Rc::new(RefCell::new(Seen::default()));
    let calls = Owners {
        configured: vec!["http"],
        seen: seen.clone(),
        ..Owners::default()
    };
    let chosen = vec![vocabulary("http", "http.hozo")];
    cli().owners(&calls, &chosen, &vec![], &None).unwrap();
    assert_eq!(seen.borrow().dirs, vec![strings(&["plugins/http/deps"])]);
}

#[test]
fn with_vocabulary_without_vocabulary_changes_nothing() {
    let given = vec![Scoped {
        target: target(1, "a"),
        files: strings(&["spec/a.hozo"]),
    }];
    assert_eq!(cli().with_vocabulary(&given, &vec![]).unwrap(), given);
}

/// 絶対パスのディレクトリの持ち主の、`out` と `dir` は、絶対パスのまま。
#[test]
fn owner_configs_of_an_absolute_owner_stay_absolute() {
    let calls = Owners {
        configured: vec!["late"],
        ..Owners::default()
    };
    let chosen = vec![VocabularyFile {
        location: "/ext/late/v.hozo".to_string(),
        path: "hozo:plugin/late/v.hozo".to_string(),
        manifest: "/ext/late/hozo-plugin.toml".to_string(),
    }];
    let got = cli()
        .owner_configs(&calls, &chosen, &vec![], &None)
        .unwrap();
    assert_eq!(got[0].dir, "/ext/late");
    let config = &got[0].namespaces.0["late"][0];
    assert_eq!(
        (config.out.as_str(), config.dir.as_str()),
        ("/ext/late/gen", "/ext/late/gen/1/late")
    );
}
