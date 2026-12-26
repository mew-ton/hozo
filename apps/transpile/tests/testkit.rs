//! 葉の、単体テスト。

mod common;

use common::{answer, carrier, spec, view};
use hozo_runtime::Error;
use hozo_transpile::generated::testkit::*;
use hozo_transpile::generated::{Answer, Collected, Request};
use hozo_transpile::{ops, Transpile};

type Got<T> = Result<T, Error>;

struct Cases;

fn answers(path: &str) -> Vec<Answer> {
    let views = vec![view(1, "server", "gen/server", &["go"])];
    let requests = ops()
        .requests(&spec(), &views, &vec![carrier("p", &["go"])])
        .unwrap();
    vec![answer(&requests[0], &[&[&[(path, "x")]]])]
}

impl RequestsCases for Cases {
    fn ok(&self) -> RequestsCase {
        RequestsCase {
            spec: spec(),
            views: vec![view(1, "server", "gen/server", &["go"])],
            carriers: vec![carrier("p", &["go"])],
            then: Some(Box::new(|got: &Got<Vec<Request>>| {
                assert_eq!(got.as_ref().unwrap().len(), 1);
            })),
        }
    }
}

impl CollectedCases for Cases {
    fn ok(&self) -> CollectedCase {
        CollectedCase {
            views: vec![view(1, "server", "gen/server", &["go"])],
            answers: answers("gen/server/a.go"),
            then: Some(Box::new(|got: &Got<Collected>| {
                assert_eq!(got.as_ref().unwrap().files[0].path, "gen/server/a.go");
            })),
        }
    }
    fn malformed_output(&self) -> CollectedCase {
        CollectedCase {
            views: vec![view(1, "server", "gen/server", &["go"])],
            answers: answers("gen/a.go"),
            then: None,
        }
    }
}

impl LeafCases for Cases {
    fn requests(&self) -> &dyn RequestsCases {
        self
    }
    fn collected(&self) -> &dyn CollectedCases {
        self
    }
}

#[test]
fn leaves() {
    run_leaves(&Transpile, &Cases);
}
