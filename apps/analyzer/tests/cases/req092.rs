//! `Requirement.ANALYZER_REQ92` のケース。

use super::*;

pub(super) fn analyzer_req92(t: &mut Suite) {
    t.case(
            "包む相手の呼び出しに書いた引数は DEC_REQ15。位置は、最初の引数",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  decorator fn d(next: fn) {\n    next(\"x\", \"y\");\n  }\n}\n", "DEC_REQ15"),
                    marks(&[("DEC_REQ15", "\"x\"")]),
                );
            },
        );
    t.case(
            "`for` の本体と、`disjoint` のアームの中の呼び出しは DEC_REQ15。位置は、呼び出し。`match` のアームの中は、当たらない",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  model T { ok: boolean; }\n  fn ticket(): T;\n  classify Gate of T { Open; Closed; }\n  fn ids(): string[];\n  fn note();\n  decorator fn d(next: fn) {\n    val all = ids();\n    for (val id of all) {\n      next();\n    }\n    disjoint {\n      note();\n      next();\n    }\n    val t = ticket();\n    match (t by Gate) {\n      Open => next();\n      Closed => note();\n    }\n  }\n}\n", "DEC_REQ15"),
                    marks(&[("DEC_REQ15", "next()"), ("DEC_REQ15", "next()")]),
                );
            },
        );
    t.case(
            "囲む `try` の、`catch` のブロックの中と、`try` のブロックの最初の文でない呼び出しは DEC_REQ15。外の `try` のブロックの最初の文が、中の `try` なら、中の呼び出しも、当たる",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  fn note();\n  decorator fn first(next: fn) {\n    try {\n      next();\n    } catch (e) {\n      throw e;\n    }\n  }\n  decorator fn late(next: fn) {\n    try {\n      note();\n      next();\n    } catch (e) {\n      next();\n    }\n  }\n  decorator fn nested(next: fn) {\n    try {\n      try {\n        next();\n      } catch (e) {\n        throw e;\n      }\n    } catch (e) {\n      throw e;\n    }\n  }\n}\n", "DEC_REQ15"),
                    marks(&[("DEC_REQ15", "next()"), ("DEC_REQ15", "next()"), ("DEC_REQ15", "next()")]),
                );
            },
        );
    t.case(
            "`try` の中の `for` の中の呼び出しは、`for` の行にだけ当たり、診断は一つ",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  fn ids(): string[];\n  decorator fn d(next: fn) {\n    try {\n      val all = ids();\n      for (val id of all) {\n        next();\n      }\n    } catch (e) {\n      throw e;\n    }\n  }\n}\n", "DEC_REQ15"),
                    marks(&[("DEC_REQ15", "next()")]),
                );
            },
        );
    t.case(
            "引数を書いた呼び出しが、`for` の中にもあれば、診断は二つで、引数の診断が、先",
            || {
                assert_eq!(
                    coded_marks("namespace a {\n  fn ids(): string[];\n  decorator fn d(next: fn) {\n    val all = ids();\n    for (val id of all) {\n      next(id);\n    }\n  }\n}\n", "DEC_REQ15"),
                    marks(&[("DEC_REQ15", "id"), ("DEC_REQ15", "next(id)")]),
                );
            },
        );
}
