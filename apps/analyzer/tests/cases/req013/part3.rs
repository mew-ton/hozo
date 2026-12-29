use super::*;

pub(super) fn cases(t: &mut Suite) {
    fault_cases(
        t,
        &[
            (
                "throw の文だけの Block の診断は、その throw",
                "throw E;",
                &[("throw", 0)],
                &[],
            ),
            (
                "すぐ前が try でない catch の診断は、その catch",
                "g(); catch (e) { h(); }",
                &[("catch", 0)],
                &[("g", 0)],
            ),
            (
                "try のブロックの throw の文の診断",
                "try { throw E; } catch (e) { g(); }",
                &[("throw", 0)],
                &[("g", 0)],
            ),
            (
                "disjoint の、ブロックのアームの throw の文の診断",
                "disjoint { { throw E; } g(); }",
                &[("throw", 0)],
                &[("g", 0)],
            ),
            (
                "ArmBlock の、最後でない throw の文の診断",
                "match (m by K) { A => { throw E; g(); }; }",
                &[("throw", 0)],
                &[("K", 0), ("m", 1), ("g", 0)],
            ),
            (
                "二つ目の else のアームの診断は、その else",
                "match (m by K) { A => g(); else => h(); else => k(); }",
                &[("else", 1)],
                &[("K", 0), ("m", 1), ("g", 0), ("h", 1)],
            ),
            (
                "アームのない disjoint の診断は、ブロックを閉じる「}」",
                "disjoint { }",
                &[("}", 0)],
                &[],
            ),
            (
                "外のブロックと、中のブロックの、頭に誤りのある文の診断は、それぞれ",
                "val = g(); for (val i of xs) { val = h(); k(i); }",
                &[("=", 0), ("=", 1)],
                &[("xs", 0), ("k", 0)],
            ),
        ],
    );
    t.case(
            "並び: 並びを外した throw の後ろの、try のない catch は、同じブロックの、二つ目の並びの誤り",
            || {
                assert_diagnostics(
                    "fn f() {\n  throw E;\n  catch (e) { h(); }\n}\n",
                    &[at(SYN, "throw")],
                );
            },
        );
    t.case(
        "頭に誤りのある、disjoint for の文: 中のブロックは、文の並び",
        || {
            assert_diagnostics(
                "fn f() {\n  disjoint for (x xs) { val y = x; g(); }\n}\n",
                &[spans(SYN, 2, 17, 1)],
            );
        },
    );
}
