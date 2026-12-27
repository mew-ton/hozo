//! 葉の、単体テスト。

mod common;

use common::{answer, config, coverage, emitted, entry, map, placed, reader, test, view};
use hozo_common::generated::Diagnostic;
use hozo_coverage::generated::testkit::*;
use hozo_coverage::generated::{Asked, Matched, Wanted};
use hozo_coverage::Coverage;
use hozo_runtime::Error;

type Got<T> = Result<T, Error>;

struct Cases;

const FILE: &str = "gen/server/a_test.go";

fn one() -> Vec<Wanted> {
    vec![test(
        "go",
        "a/OK",
        FILE,
        (3, 5),
        &config(1, "go", "gen/server", &["go"]),
    )]
}

impl WantedCases for Cases {
    fn ok(&self) -> WantedCase {
        let content = map(&[entry("a/OK", FILE, 3, 5)]);
        WantedCase {
            views: vec![view(config(1, "go", "gen/server", &["go"]))],
            files: vec![emitted(
                "gen/server/hozo-tests.go.json",
                &content,
                "gen/server",
            )],
            then: Some(Box::new(|got: &Got<Vec<Wanted>>| {
                assert_eq!(*got.as_ref().unwrap(), one());
            })),
        }
    }
}

impl WatchedCases for Cases {
    fn ok(&self) -> WatchedCase {
        WatchedCase {
            wanted: one(),
            then: Some(Box::new(|got: &Got<Vec<String>>| {
                assert_eq!(
                    *got.as_ref().unwrap(),
                    [FILE, "gen/server/hozo-tests.go.json"]
                );
            })),
        }
    }
}

impl StaleCases for Cases {
    fn ok(&self) -> StaleCase {
        StaleCase {
            wanted: one(),
            files: vec![emitted(FILE, "x", "gen/server")],
            placed: vec![placed(FILE, Some("y"))],
            then: Some(Box::new(|got: &Got<Vec<Diagnostic>>| {
                assert_eq!(got.as_ref().unwrap().len(), 1);
            })),
        }
    }
}

impl RequestsCases for Cases {
    fn ok(&self) -> RequestsCase {
        RequestsCase {
            protocol: "9.9".to_string(),
            wanted: one(),
            readers: vec![reader("golang", &["go"], true)],
            coverage: coverage(),
            shown: "cover.out".to_string(),
            then: Some(Box::new(|got: &Got<Asked>| {
                assert_eq!(got.as_ref().unwrap().requests.len(), 1);
            })),
        }
    }
}

impl MatchedCases for Cases {
    fn ok(&self) -> MatchedCase {
        MatchedCase {
            wanted: one(),
            readers: vec![reader("golang", &["go"], true)],
            answers: vec![answer("golang", true, &[(FILE, &[(4, 4)])])],
            shown: "cover.out".to_string(),
            then: Some(Box::new(|got: &Got<Matched>| {
                assert_eq!(got.as_ref().unwrap().ran, ["go: a/OK"]);
            })),
        }
    }
}

impl LeafCases for Cases {
    fn wanted(&self) -> &dyn WantedCases {
        self
    }
    fn watched(&self) -> &dyn WatchedCases {
        self
    }
    fn stale(&self) -> &dyn StaleCases {
        self
    }
    fn requests(&self) -> &dyn RequestsCases {
        self
    }
    fn matched(&self) -> &dyn MatchedCases {
        self
    }
}

#[test]
fn leaves() {
    run_leaves(&Coverage, &Cases);
}
