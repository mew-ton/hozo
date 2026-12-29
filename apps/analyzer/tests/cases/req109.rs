//! `Requirement.ANALYZER_REQ109` のケース。

use super::*;

pub(super) fn analyzer_req109(t: &mut Suite) {
    t.case("宣言の種類ごとの kind と、子", || {
            assert_outline(
                "/** d */\nmodel M { a: int; override b; }\nmodel I { [k: string]: int; }\nscalar S extends string;\nunion U { A: M; B: { x: int; }; N; }\nstate s: list<M>;\nfn f();\nexception E;\neffect fn add(): effects s.post;\nread fn all(): M[] reads s;\nclassify K of M { One; Two; }\ndecorator d for state;\nbind s to a.*;\nambient v: string;\n",
                &[
                    "model M <M> /** d */\nmodel M { a: int; override b; }",
                    "  field a <a> a: int;",
                    "  field b <b> override b;",
                    "model I <I> model I { [k: string]: int; }",
                    "scalar S <S> scalar S extends string;",
                    "union U <U> union U { A: M; B: { x: int; }; N; }",
                    "  arm A <A> A: M;",
                    "  arm B <B> B: { x: int; };",
                    "    field x <x> x: int;",
                    "  arm N <N> N;",
                    "state s <s> state s: list<M>;",
                    "op f <f> fn f();",
                    "exception E <E> exception E;",
                    "effect add <add> effect fn add(): effects s.post;",
                    "read all <all> read fn all(): M[] reads s;",
                    "classify K <K> classify K of M { One; Two; }",
                    "  case One <One> One;",
                    "  case Two <Two> Two;",
                    "decorator d <d> decorator d for state;",
                    "bind s <s> bind s to a.*;",
                ],
            );
        });
    t.case("名前空間のブロックは、中の宣言と、中のブロックを、書いた順に持つ", || {
            assert_outline(
                "fn top();\n/** n */\nnamespace a.b {\n  fn f();\n  namespace c { fn g(); }\n  fn h();\n}\nnamespace a.b { }\nfn last();\n",
                &[
                    "op top <top> fn top();",
                    "namespace a.b <a.b> /** n */\nnamespace a.b {\n  fn f();\n  namespace c { fn g(); }\n  fn h();\n}",
                    "  op f <f> fn f();",
                    "  namespace c <c> namespace c { fn g(); }",
                    "    op g <g> fn g();",
                    "  op h <h> fn h();",
                    "namespace a.b <a.b> namespace a.b { }",
                    "op last <last> fn last();",
                ],
            );
        });
    t.case(
        "ブロックの `}` に続けて書いた宣言は、ブロックの外",
        || {
            assert_outline(
                "namespace a { }fn g();\n",
                &["namespace a <a> namespace a { }", "op g <g> fn g();"],
            );
        },
    );
    t.case(
        "頭に誤りのある名前空間のブロックと、その中の宣言は、ない",
        || {
            assert_outline("namespace { fn f(); }\nfn g();\n", &["op g <g> fn g();"]);
        },
    );
}
