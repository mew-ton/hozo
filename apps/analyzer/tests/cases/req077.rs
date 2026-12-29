//! `Requirement.ANALYZER_REQ77` のケース。

use super::*;

pub(super) fn analyzer_req77(t: &mut Suite) {
    t.case(
            "`unknown` を書けない位置は TYPE_REQ20（位置は、型の式の最初の字句）: `ambient` でない scalar の元、型の式一つの classify の対象、union のアームの型。`?` と `nullable`、`single` の付いたものも。並びと、その場で書いた model の中と、ほかの位置は、診断にしない。`ambient` の scalar の元と、名前だけでない元は TYPE_REQ9。対象を二つ以上書いた classify は、見ない",
            || {
                assert_eq!(marked("namespace a {\n  model M { id: string; x: unknown; y: unknown?; }\n  scalar R1 extends unknown;\n  scalar R2 extends string;\n  ambient scalar R3 extends unknown;\n  scalar R5 extends unknown?;\n  classify C1 of unknown { A; B; }\n  classify C2 of unknown? { A; B; }\n  classify C3 of nullable<unknown> { A; B; }\n  classify C4 of single<unknown> { A; B; }\n  classify C5 of unknown[] { A; B; }\n  classify C6 of unknown, s { A; B; }\n  union U1 { T: string; O: unknown; P: unknown?; }\n  union U2 { T: string; O: unknown[]; P: { x: unknown; }; }\n  state s: nullable<unknown>;\n  exception E(x: unknown);\n  fn f(x: unknown): unknown;\n}\nnamespace b {\n  union V { T: string; O: unknown; }\n}\n"), marks(&[("TYPE_REQ9", "unknown"), ("TYPE_REQ9", "unknown"), ("TYPE_REQ20", "unknown"), ("TYPE_REQ20", "unknown"), ("TYPE_REQ20", "unknown"), ("TYPE_REQ20", "nullable"), ("TYPE_REQ20", "single"), ("TYPE_REQ20", "unknown"), ("TYPE_REQ20", "unknown"), ("TYPE_REQ20", "unknown"), ("CLS_REQ3", "unknown")]));
            },
        );
}
