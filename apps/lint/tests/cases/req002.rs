//! `Requirement.LINT_REQ2` のケース。

use super::*;

pub(super) fn lint_req2(t: &mut Suite) {
    t.case(
        "設定がなければ、`@configurable` の既定の重さ。`@configurable` のない規則は、error",
        || {
            let rules = rules();
            assert!(rules.iter().any(|(_, configurable)| configurable.is_some()));
            assert!(rules.iter().any(|(_, configurable)| configurable.is_none()));
            for (code, configurable) in rules {
                let want = match &configurable {
                    Some((_, level)) => severity(level),
                    None => Severity::Error,
                };
                assert_eq!(
                    reported(&[error_of(&code)], &[]),
                    vec![diagnostic_of(&code, want)],
                    "{code}"
                );
            }
        },
    );
    t.case(
        "鍵が同じ設定の重さにする。`off` は、診断にしない",
        || {
            for (code, configurable) in rules() {
                let Some((key, _)) = configurable else {
                    continue;
                };
                let errors = [error_of(&code)];
                assert_eq!(
                    reported(&errors, &[(&key, Level::Error)]),
                    vec![diagnostic_of(&code, Severity::Error)],
                    "{code}"
                );
                assert_eq!(
                    reported(&errors, &[("other", Level::Off), (&key, Level::Warning)]),
                    vec![diagnostic_of(&code, Severity::Warning)],
                    "{code}"
                );
                assert_eq!(reported(&errors, &[(&key, Level::Off)]), vec![], "{code}");
            }
        },
    );
    t.case(
        "`@configurable` のない規則は、設定で変わらない。ほかの規則の鍵の設定も、読まない",
        || {
            let rules = rules();
            let keys: Vec<String> = rules
                .iter()
                .filter_map(|(_, configurable)| Some(configurable.as_ref()?.0.clone()))
                .collect();
            let mut settings: Vec<(&str, Level)> =
                keys.iter().map(|key| (key.as_str(), Level::Off)).collect();
            for (code, configurable) in &rules {
                if configurable.is_none() {
                    settings.push((code.as_str(), Level::Off));
                    assert_eq!(
                        reported(&[error_of(code)], &settings),
                        vec![diagnostic_of(code, Severity::Error)],
                        "{code}"
                    );
                    settings.pop();
                }
            }
            let naming = [("unused-val", Level::Off), ("NAME_REQ1", Level::Off)];
            assert_eq!(
                reported(&[error_of("NAME_REQ1")], &naming),
                vec![diagnostic_of("NAME_REQ1", Severity::Warning)]
            );
        },
    );
    t.case(
        "並びは、誤りの並び。捨てた誤りの前後も、そのまま",
        || {
            let errors = [
                error_of("NS_REQ6"),
                error_of("WIRE_REQ8"),
                error_of("NAME_REQ1"),
                error_of("DEC_REQ13"),
            ];
            assert_eq!(
                reported(&errors, &[("unused-val", Level::Off)]),
                vec![
                    diagnostic_of("NS_REQ6", Severity::Error),
                    diagnostic_of("NAME_REQ1", Severity::Warning),
                    diagnostic_of("DEC_REQ13", Severity::Error),
                ]
            );
        },
    );
}
