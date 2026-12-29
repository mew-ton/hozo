use super::*;

/// op `trees` が返す、関数の宣言と、例外の宣言の木（`plugins/language/spec/grammar.hozo`「op」「exception / effect / read」）。木の形の持ち主は、`Tree` を実装する型（決定 ANALYZER_ADR16）。
#[test]
fn function_trees() {
    let mut suite = Suite::new();
    let t = &mut suite;
    tree_cases(
        t,
        &[
            (
                "FnHead: 名前と、引数",
                "fn register(input: Input, tags: list<string>[]): User;\n",
                &["Op: register(input: Input, tags: list<string>[]) : User"],
            ),
            (
                "OpDecl: 「:」を書いていなければ、type は、ない",
                "fn f(a: int);\n",
                &["Op: f(a: int)"],
            ),
            (
                "OpDecl: 戻り値を書かず、節だけ",
                "fn f(): throws Taken;\n",
                &["Op: f() : throws Taken"],
            ),
            (
                "OpClause: 節は、書いた順",
                "fn f(): User reads users throws Taken, a.Gone effects add, users.post reads sessions {\n  g();\n}\n",
                &["Op: f() : User reads users throws Taken, a.Gone effects add, users.post reads sessions { g(); }"],
            ),
            (
                "ThrowsClause: 例外の並びと、関係",
                "fn f(): throws A prevents effects throws B throws C, D keeps effects;\n",
                &["Op: f() : throws A prevents throws B throws C, D keeps"],
            ),
            (
                "ReadDecl: 戻り値の型と、reads の後ろの名前",
                "read fn find(id: string): User? reads users;\n",
                &["Read: find(id: string) : User? reads users"],
            ),
            (
                "ReadDecl: 戻り値の型を書いていなければ、returns は、ない",
                "read fn all(): reads a.users;\n",
                &["Read: all() : reads a.users"],
            ),
            (
                "EffectDecl: 戻り値の型、EffectThrows、BuiltinEffect",
                "effect fn add(user: User): User throws Taken, a.Gone effects users.post;\n",
                &["Effect: add(user: User) : User throws Taken, a.Gone effects users.post"],
            ),
            (
                "EffectDecl: 戻り値の型も、throws も、書かない",
                "effect fn drop(): effects a.users.delete;\n",
                &["Effect: drop() : effects a.users.delete"],
            ),
            (
                "EffectDecl: 戻り値の型の void",
                "effect fn put(): void effects users.put;\n",
                &["Effect: put() : kw(void) effects users.put"],
            ),
            (
                "RowClause: ケースの名前と、else",
                "effect fn accept(): effects orders.put as Stage.Accepted;\neffect fn other(): effects orders.put as else;\n",
                &[
                    "Effect: accept() : effects orders.put as Stage.Accepted",
                    "Effect: other() : effects orders.put as else",
                ],
            ),
            (
                "Transition と CaseSet: ケースの名前の並びか、any",
                "effect fn touch(): effects Checkout as Shopping, Ordered -> any;\neffect fn move(): effects Checkout as any -> Ordered, Shipped;\n",
                &[
                    "Effect: touch() : effects Checkout as Shopping, Ordered -> any",
                    "Effect: move() : effects Checkout as any -> Ordered, Shipped",
                ],
            ),
            (
                "Transition: 対象は、修飾した名前でもよい",
                "effect fn pay(): effects shop.Checkout as Ordered -> Paid;\neffect fn ship(): effects a.b.Checkout as any -> Shipped;\n",
                &[
                    "Effect: pay() : effects shop.Checkout as Ordered -> Paid",
                    "Effect: ship() : effects a.b.Checkout as any -> Shipped",
                ],
            ),
            (
                "op の節では、outer は、戻り値の型の名前",
                "fn f(): outer throws E;\n",
                &["Op: f() : outer throws E"],
            ),
            (
                "op の、戻り値の型の後ろの outer は、順序の違反で、宣言は、木にならない",
                "fn f(): User outer throws E;\n",
                &[],
            ),
            (
                "ExceptionDecl: 名前だけ",
                "exception Gone;\n",
                &["Exception: Gone()"],
            ),
            (
                "ExceptionDecl: 引数",
                "export exception Taken(name: string, count: int);\n",
                &["Exception: export Taken(name: string, count: int)"],
            ),
            (
                "ExceptionDecl: 形",
                "exception NotFound: HttpError {\n  return { status: Status.NotFound };\n}\n",
                &["Exception: NotFound(): HttpError { return rec{status: Status.NotFound}; }"],
            ),
        ],
    );
    t.case(
        "op の、戻り値の型の後ろの outer は、SYN_REQ3",
        || {
            assert_diagnostics("fn f(): User outer throws E;\n", &[on_line(SYN, 1)]);
        },
    );
    tree_cases(
        t,
        &[
            (
                "OpDecl: 形の語と「[]」の戻り値の型の後ろの、本体",
                "fn f(): list<User>[] {\n  g();\n}\n",
                &["Op: f() : list<User>[] { g(); }"],
            ),
            (
                "EffectDecl: 戻り値の型の後ろの effects と、never の後ろの throws",
                "effect fn put(): User effects users.put;\neffect fn stop(): never throws Gone effects users.put;\n",
                &[
                    "Effect: put() : User effects users.put",
                    "Effect: stop() : kw(never) throws Gone effects users.put",
                ],
            ),
        ],
    );
    suite.finish();
}
