use super::*;

/// op `trees` が返す、`classify`、`decorator`、`bind` の宣言の木（`plugins/language/spec/grammar.hozo`「classify」「decorator の宣言」「bind」）。木の形の持ち主は、`Tree` を実装する型（決定 ANALYZER_ADR16）。
#[test]
fn classify_decorator_bind_trees() {
    let mut suite = Suite::new();
    let t = &mut suite;
    tree_cases(
        t,
        &[
            (
                "ClassifySubject: never",
                "classify Requirement of never {\n  First;\n  Second;\n}\n",
                &["Classify: Requirement of kw(never) { First; Second; }"],
            ),
            (
                "ClassifySubject: any exception と、ExceptionTyping",
                "classify Failure of any exception {\n  Order: any exception as OutOfOrder | a.Unreadable;\n  Rest: any exception as else;\n}\n",
                &["Classify: Failure of any-exception(any) { Order: any exception as OutOfOrder | a.Unreadable; Rest: any exception as kw(else); }"],
            ),
            (
                "ClassifySubject: 型の並びと、ValueTyping",
                "export classify Stage of carts, a.orders {\n  Open: carts as Cart, a.orders as else;\n  Gone: carts as none;\n  Plain;\n}\n",
                &["Classify: export Stage of carts, a.orders { Open: carts as Cart, a.orders as kw(else); Gone: carts as kw(none); Plain; }"],
            ),
            (
                "ClassifyDecl: ケースがなければ、空",
                "classify K of M { }\n",
                &["Classify: K of M { }"],
            ),
            (
                "decorator fn: 引数がなく、節を持つ",
                "decorator fn limited(): throws LimitExceeded prevents effects;\n",
                &["DecoratorFn: marks=[] limited(): throws LimitExceeded prevents"],
            ),
            (
                "decorator fn: 核の印、包んだ関数の引数、引数、残りの引数、節",
                "@repeatable\nexport decorator fn audited(next: fn, label: string?, ...more: string | int): outer throws Offline catches Gone halts Stop reads counter effects step {\n  next();\n}\n",
                &["DecoratorFn: marks=[repeatable] export audited(next: fn, label: string?, ...more: string | int): outer+throws Offline catches Gone halts Stop reads counter effects step { next(); }"],
            ),
            (
                "CatchesClause: recovers と ignores は、target を持たない",
                "decorator fn safe(): catches A, B recovers catches C ignores;\n",
                &["DecoratorFn: marks=[] safe(): catches A, B recovers catches C ignores"],
            ),
            (
                "AnyType: 種類、on、後ろの「?」",
                "decorator fn opt(table: any state, x: any case of M?, y: any state on orders.put?, z: any case, w: any effect?);\n",
                &["DecoratorFn: marks=[] opt(table: any state, x: any case of M ?, y: any state on-state orders.put ?, z: any case, w: any effect ?)"],
            ),
            (
                "AnyType: いちばん後ろの「?」だけが、引数を省ける印",
                "decorator fn inner(x: any case of M?[], y: any case of M?[]?);\n",
                &["DecoratorFn: marks=[] inner(x: any case of M?[], y: any case of M?[] ?)"],
            ),
            (
                "decorator fn: 残りの引数だけ",
                "decorator fn effects(...targets: any effect): effects targets;\n",
                &["DecoratorFn: marks=[] effects(...targets: any effect): effects targets"],
            ),
            (
                "for の形: 引数、残りの引数、付ける先",
                "decorator tags(first: string, ...more: string | int) for op, effect;\n",
                &["DecoratorFor: marks=[] tags(first: string, ...more: string | int) for op, effect"],
            ),
            (
                "for の形: 核の印と、CaseKind の付ける先",
                "@repeatable\n@hint\ndecorator known for case of Known, case, field;\n",
                &["DecoratorFor: marks=[repeatable, hint] known() for case of Known, case, field"],
            ),
            (
                "decorator fn と for の形: 核の印 fakeable",
                "@entry @fakeable\ndecorator fn viaNetwork(host: string): outer throws Offline;\n@fakeable\ndecorator stored(table: string) for read;\n",
                &[
                    "DecoratorFn: marks=[entry, fakeable] viaNetwork(host: string): outer+throws Offline",
                    "DecoratorFor: marks=[fakeable] stored(table: string) for read",
                ],
            ),
            (
                "名前付きのデコレータ",
                "decorator alias = plain(1, name: \"x\");\nexport decorator short = a.b();\n",
                &[
                    "DecoratorAlias: alias = @plain(1, name: \"x\")",
                    "DecoratorAlias: export short = @a.b",
                ],
            ),
            (
                "BindDecl: 名前、名前空間の名前、「*」か「**」",
                "bind orders to store.*;\nbind all to a.b.**;\n",
                &["Bind: orders to store.*", "Bind: all to a.b.**"],
            ),
            (
                "CaseKind.subject: 絞り込みのケースは、TypeExpr.cases",
                "decorator d for case of M on K.A, case of a.M on K.A | K.B;\n",
                &["DecoratorFor: marks=[] d() for case of M on K.A, case of a.M on K.A|K.B"],
            ),
            (
                "AnyType: any case of の型の絞り込みは、AnyType.on ではなく、TypeExpr.cases",
                "decorator fn d(x: any case of M on K.A);\n",
                &["DecoratorFn: marks=[] d(x: any case of M on K.A)"],
            ),
            (
                "AnyType.optional: nullable の後ろの「?」は、引数を省ける印",
                "decorator fn d(x: any case of M[]?);\n",
                &["DecoratorFn: marks=[] d(x: any case of M[] ?)"],
            ),
            (
                "CaseKind の型の絞り込みの後ろに、「?」は続かない。宣言は、木にならない",
                "decorator fn d(x: any case of M on K.A?);\n",
                &[],
            ),
            (
                "of のない any case の後ろに、on 状態.操作 は書けない。宣言は、木にならない",
                "decorator fn d(x: any case on orders.put);\n",
                &[],
            ),
            (
                "any case of never の後ろに、on 状態.操作 は書けない。宣言は、木にならない",
                "decorator fn d(x: any case of never on orders.put);\n",
                &[],
            ),
            (
                "付ける先の CaseKind の型は、省略可能にできない: 「?」。宣言は、木にならない",
                "decorator d for case of M?;\n",
                &[],
            ),
            (
                "付ける先の CaseKind の型は、省略可能にできない: nullable。宣言は、木にならない",
                "decorator d for case of nullable<M>;\n",
                &[],
            ),
            (
                "any case of の型は、省略可能にできない: 「??」。宣言は、木にならない",
                "decorator fn d(x: any case of M??);\n",
                &[],
            ),
            (
                "any case of の型は、省略可能にできない: nullable。宣言は、木にならない",
                "decorator fn d(x: any case of nullable<M>);\n",
                &[],
            ),
        ],
    );
    t.case(
        "CaseKind の型の絞り込みの後ろに、「?」は続かない。SYN_REQ3",
        || {
            assert_diagnostics(
                "decorator fn d(x: any case of M on K.A?);\n",
                &[on_line(SYN, 1)],
            );
        },
    );
    t.case(
        "of のない any case の後ろに、on 状態.操作 は書けない。SYN_REQ3",
        || {
            assert_diagnostics(
                "decorator fn d(x: any case on orders.put);\n",
                &[on_line(SYN, 1)],
            );
        },
    );
    t.case(
        "any case of never の後ろに、on 状態.操作 は書けない。SYN_REQ3",
        || {
            assert_diagnostics(
                "decorator fn d(x: any case of never on orders.put);\n",
                &[on_line(SYN, 1)],
            );
        },
    );
    t.case(
        "付ける先の CaseKind の型は、省略可能にできない: 「?」。SYN_REQ3",
        || {
            assert_diagnostics("decorator d for case of M?;\n", &[on_line(SYN, 1)]);
        },
    );
    t.case(
        "付ける先の CaseKind の型は、省略可能にできない: nullable。SYN_REQ3",
        || {
            assert_diagnostics("decorator d for case of nullable<M>;\n", &[on_line(SYN, 1)]);
        },
    );
    t.case(
        "any case of の型は、省略可能にできない: 「??」。SYN_REQ3",
        || {
            assert_diagnostics("decorator fn d(x: any case of M??);\n", &[on_line(SYN, 1)]);
        },
    );
    t.case(
        "any case of の型は、省略可能にできない: nullable。SYN_REQ3",
        || {
            assert_diagnostics(
                "decorator fn d(x: any case of nullable<M>);\n",
                &[on_line(SYN, 1)],
            );
        },
    );
    tree_cases(
        t,
        &[
            (
                "ClassifySubject: 後ろの印、形の語、リテラルの型",
                "classify K of Order?, list<Order>, \"x\" { }\n",
                &["Classify: K of Order?, list<Order>, lit(\"x\") { }"],
            ),
            (
                "ValueTyping: 後ろの印と、形の語の型",
                "classify K of User?, list<A> {\n  A: User? as none, list<A> as B[];\n}\n",
                &["Classify: K of User?, list<A> { A: User? as kw(none), list<A> as B[]; }"],
            ),
            (
                "decorator fn: 説明のコメント、核の印、export",
                "/** d */\n@repeatable\nexport decorator fn audited(next: fn) {\n  next();\n}\n",
                &["DecoratorFn: marks=[repeatable] /** d */ export audited(next: fn) { next(); }"],
            ),
            (
                "decorator fn: 核の印でないデコレータの適用は、decorators",
                "@note(\"x\")\ndecorator fn tagged();\n",
                &["DecoratorFn: marks=[] @note(\"x\") tagged()"],
            ),
            (
                "decorator fn: any state と any effect の引数と、それを書いた節",
                "decorator fn limit(counter: any state, step: any effect): reads counter effects step;\n",
                &["DecoratorFn: marks=[] limit(counter: any state, step: any effect): reads counter effects step"],
            ),
            (
                "for の形: 付ける先に、op と、ほかの先",
                "decorator m for op, model;\n",
                &["DecoratorFor: marks=[] m() for op, model"],
            ),
        ],
    );
    suite.finish();
}
