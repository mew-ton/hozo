//! op `trees` が返す木のテスト。木の形の持ち主は、`Tree` を実装する型（決定 ANALYZER_ADR16）。

use super::*;

/// op `trees` が返す、型の式の木（`plugins/language/spec/grammar.hozo`「型」）。木の形の持ち主は、`Tree` を実装する型（決定 ANALYZER_ADR16）。
#[test]
fn type_trees() {
    let mut suite = Suite::new();
    let t = &mut suite;
    t.case(
        "Type: 頭、後ろの印、絞り込みを持つ、型 TypeExpr",
        || {
            let source = "state s: Order[]? on Stage.Open;";
            let want = type_expr(
                TypePrefix::Named(token(source, "Order", 0)),
                vec![token(source, "[", 0), token(source, "?", 0)],
                vec![token(source, "Stage.Open", 0)],
            );
            assert_eq!(type_of(source), want);
        },
    );
    for core in [
        "string", "boolean", "int", "float", "datetime", "date", "time", "duration", "unknown",
    ] {
        t.case(&format!("CoreType は、アーム Named: {core}"), || {
            let source = format!("state s: {core};");
            let want = plain(TypePrefix::Named(token(&source, core, 0)));
            assert_eq!(type_of(&source), want);
        });
    }
    t.case("QualifiedName は、アーム Named", || {
        let source = "state s: Order;";
        let want = plain(TypePrefix::Named(token(source, "Order", 0)));
        assert_eq!(type_of(source), want);
    });
    t.case(
        "修飾した名前は、字句一つで、要素に分けない",
        || {
            let source = "state s: shop.orders.Order;";
            let want = plain(TypePrefix::Named(token(source, "shop.orders.Order", 0)));
            assert_eq!(type_of(source), want);
        },
    );
    for value in ["\"error\"", "0", "-1", "1.5", "true", "false"] {
        t.case(
            &format!("LiteralType は、アーム Literal: {value}"),
            || {
                let source = format!("state s: {value};");
                let want = plain(TypePrefix::Literal(token(&source, value, 0)));
                assert_eq!(type_of(&source), want);
            },
        );
    }
    for shape in ["list", "nullable", "single"] {
        t.case(&format!("形の語は、アーム Shaped: {shape}"), || {
            let source = format!("state s: {shape}<Order>;");
            let inner = plain(TypePrefix::Named(token(&source, "Order", 0)));
            let want = plain(shaped(token(&source, shape, 0), inner));
            assert_eq!(type_of(&source), want);
        });
    }
    t.case("形の語の中の型も、TypeExpr", || {
        let source = "state s: list<nullable<Order>[]>?;";
        let innermost = plain(TypePrefix::Named(token(source, "Order", 0)));
        let inner = type_expr(
            shaped(token(source, "nullable", 0), innermost),
            vec![token(source, "[", 0)],
            vec![],
        );
        let want = type_expr(
            shaped(token(source, "list", 0), inner),
            vec![token(source, "?", 0)],
            vec![],
        );
        assert_eq!(type_of(source), want);
    });
    t.case(
        "形の語の中の型も、TypeExpr: リテラルの型",
        || {
            let source = "state s: list<\"a\">;";
            let inner = plain(TypePrefix::Literal(token(source, "\"a\"", 0)));
            let want = plain(shaped(token(source, "list", 0), inner));
            assert_eq!(type_of(source), want);
        },
    );
    t.case("後ろの印は、書いた順: []?", || {
        let source = "state s: string[]?;";
        let want = type_expr(
            TypePrefix::Named(token(source, "string", 0)),
            vec![token(source, "[", 0), token(source, "?", 0)],
            vec![],
        );
        assert_eq!(type_of(source), want);
    });
    t.case("後ろの印は、書いた順: ?[]", || {
        let source = "state s: string?[];";
        let want = type_expr(
            TypePrefix::Named(token(source, "string", 0)),
            vec![token(source, "?", 0), token(source, "[", 0)],
            vec![],
        );
        assert_eq!(type_of(source), want);
    });
    t.case(
        "間を空けない二つの ? は、字句一つ: ??",
        || {
            let source = "state s: string??;";
            let want = type_expr(
                TypePrefix::Named(token(source, "string", 0)),
                vec![token(source, "??", 0)],
                vec![],
            );
            assert_eq!(type_of(source), want);
        },
    );
    t.case(
        "形の語の中の型の絞り込みは、中の型の cases",
        || {
            let source = "state s: list<Order on Stage.Open>;";
            let inner = type_expr(
                TypePrefix::Named(token(source, "Order", 0)),
                vec![],
                vec![token(source, "Stage.Open", 0)],
            );
            let want = plain(shaped(token(source, "list", 0), inner));
            assert_eq!(type_of(source), want);
        },
    );
    t.case("[] 一つにつき、「[」の字句", || {
        let source = "state s: string[][];";
        let want = type_expr(
            TypePrefix::Named(token(source, "string", 0)),
            vec![token(source, "[", 0), token(source, "[", 1)],
            vec![],
        );
        assert_eq!(type_of(source), want);
    });
    t.case("絞り込みのケースは、書いた順", || {
        let source = "state s: Order on Stage.Accepted | Stage.Shipped | Stage.Done;";
        let want = type_expr(
            TypePrefix::Named(token(source, "Order", 0)),
            vec![],
            vec![
                token(source, "Stage.Accepted", 0),
                token(source, "Stage.Shipped", 0),
                token(source, "Stage.Done", 0),
            ],
        );
        assert_eq!(type_of(source), want);
    });
    t.case(
        "on を書いていなければ、ケースは、空",
        || {
            assert!(type_of("state s: Order[];").cases.is_empty());
        },
    );
    for word in ["void", "never"] {
        t.case(&format!("{word} は、TypeExpr にならない"), || {
            let source = format!("state s: {word};");
            assert_diagnostics(&source, &[at(SYN, word)]);
            assert_trees(&source, &[]);
        });
    }
    suite.finish();
}

/// op `trees` が返す、修飾と、デコレータの適用の木（`plugins/language/spec/grammar.hozo`「デコレータの適用」）。木の形の持ち主は、`Tree` を実装する型（決定 ANALYZER_ADR16）。
#[test]
fn modifier_trees() {
    let mut suite = Suite::new();
    let t = &mut suite;
    tree_cases(
        t,
        &[
            (
                "宣言の、説明のコメント、デコレータの適用、export",
                "/** 注文 */\n@db.table(\"orders\")\n@audited\nexport model Order { id: string; }\n",
                &["Model: /** 注文 */ @db.table(\"orders\") @audited export Order { id: string; }"],
            ),
            (
                "修飾を書いていない宣言",
                "model Order { id: string; }\n",
                &["Model: Order { id: string; }"],
            ),
            (
                "export だけの宣言",
                "export fn login();\n",
                &["Op: export login()"],
            ),
            (
                "Field と Override の修飾",
                "model B extends A {\n  /** 番号 */\n  @db.key id: string;\n  /** 作った時 */ @db.index override created;\n}\n",
                &["Model: B extends A { /** 番号 */ @db.key id: string; /** 作った時 */ @db.index override created; }"],
            ),
            (
                "UnionMember の修飾は、説明のコメント",
                "union U {\n  /** 用意できた */\n  Ready: M;\n  Failed: N;\n}\n",
                &["Union: U { /** 用意できた */ Ready: M; Failed: N; }"],
            ),
            (
                "ClassifyCase の修飾",
                "classify K of M {\n  /** 見つかった */\n  @http.status(200) Found;\n}\n",
                &["Classify: K of M { /** 見つかった */ @http.status(200) Found; }"],
            ),
            (
                "Decorator の名前は、DecoratorRef の字句",
                "@a.b.mark\n@effects\nfn f();\n",
                &["Op: @a.b.mark @effects f()"],
            ),
            (
                "Args: 括弧を書いていなければ、空。空の括弧も、空",
                "@m\n@n()\nfn f();\n",
                &["Op: @m @n f()"],
            ),
            (
                "Arg: 位置で渡す引数と、名前を付けた引数",
                "@m(1, name: \"x\", flag: true)\nfn f();\n",
                &["Op: @m(1, name: \"x\", flag: true) f()"],
            ),
            (
                "ArgValue.Terms: リテラルか、名前を、「|」で並べる",
                "@m(A | b.C | \"d\", -1, 1.5, 5m)\nfn f();\n",
                &["Op: @m(A | b.C | \"d\", -1, 1.5, 5m) f()"],
            ),
            (
                "ArgValue.List: 角括弧の中の値",
                "@m([1, 2], keys: [A | B, [\"x\"], []])\nfn f();\n",
                &["Op: @m([1, 2], keys: [A | B, [\"x\"], []]) f()"],
            ),
            (
                "デコレータの宣言の、核の印は、decorators に入らない",
                "@repeatable\ndecorator filter(column: string) for read;\n@note(\"x\")\ndecorator sort(column: string) for read;\n",
                &[
                    "DecoratorFor: marks=[repeatable] filter(column: string) for read",
                    "DecoratorFor: marks=[] @note(\"x\") sort(column: string) for read",
                ],
            ),
            (
                "UnionMember の修飾は、説明のコメントだけ: デコレータの適用を書いたメンバーは、木に入らない",
                "union U { @m C: M; D: M; /** e */ E: N; }\n",
                &["Union: U { D: M; /** e */ E: N; }"],
            ),
        ],
    );
    t.case(
        "UnionMember の前のデコレータの適用は、SYN_REQ3",
        || {
            assert_diagnostics(
                "union U { @m C: M; D: M; }\n",
                &[on_line(SYN, 1), spans(MISSING, 1, 23, 1)],
            );
        },
    );
    tree_cases(
        t,
        &[
            (
                "ArgValue.Terms: 空白を含む文字列、0、true、修飾した名前も、字句一つ",
                "@m(\"a b\", \"s\", 0, -1, 1.5, true, 5m, a.b.C)\nfn f();\n",
                &["Op: @m(\"a b\", \"s\", 0, -1, 1.5, true, 5m, a.b.C) f()"],
            ),
            (
                "ArgValue.Terms: 複数行の文字列も、字句一つ",
                "@m(\"\"\"\n  a\n  \"\"\")\nfn f();\n",
                &["Op: @m(\"\"\"\n  a\n  \"\"\") f()"],
            ),
        ],
    );
    suite.finish();
}

/// op `trees` が返す、`model`、`scalar`、`union`、`state`、`ambient` の宣言の木（`plugins/language/spec/grammar.hozo`「ファイルと宣言」）。木の形の持ち主は、`Tree` を実装する型（決定 ANALYZER_ADR16）。
#[test]
fn type_declaration_trees() {
    let mut suite = Suite::new();
    let t = &mut suite;
    tree_cases(
        t,
        &[
            (
                "ModelDecl: 名前と、extends の後ろの名前",
                "model Order extends shop.Base { id: string; }\n",
                &["Model: Order extends shop.Base { id: string; }"],
            ),
            (
                "ModelDecl: extends を書いていなければ、base は、ない",
                "model Order { }\n",
                &["Model: Order { }"],
            ),
            (
                "Field: 名前と、型",
                "model M { id: string; tags: list<string>[]; note: Text? on Kind.Short; state: \"open\"; }\n",
                &["Model: M { id: string; tags: list<string>[]; note: Text? on Kind.Short; state: lit(\"open\"); }"],
            ),
            (
                "Field: フィールドの名前は、予約語でもよい",
                "model M { op: string; override: string; }\n",
                &["Model: M { op: string; override: string; }"],
            ),
            (
                "Override: 型を書かない、型を書く、never",
                "model B extends A { override a; override b: string?; override c: never; override override: never; }\n",
                &["Model: B extends A { override a; override b: string?; override c: kw(never); override override: kw(never); }"],
            ),
            (
                "Index: キーの名前、キーの型、値の型",
                "model Attrs { [name: string]: string[]; }\n",
                &["Model: Attrs { [name: string]: string[]; }"],
            ),
            (
                "ScalarDecl: 名前と、extends の後ろの型",
                "scalar Count extends int;\nexport scalar Email extends string;\n",
                &["Scalar: Count extends int", "Scalar: export Email extends string"],
            ),
            (
                "ScalarDecl: ambient の字句。ambient の形で extends を書いていなければ、base は、ない",
                "ambient scalar Tree;\nexport ambient scalar B extends A;\n/** 木の葉 */\nambient scalar Leaf extends Tree;\n",
                &[
                    "Scalar: ambient Tree",
                    "Scalar: export ambient B extends A",
                    "Scalar: /** 木の葉 */ ambient Leaf extends Tree",
                ],
            ),
            (
                "ambient の次の字句が scalar でなければ、AmbientDecl",
                "ambient tree: Tree;\nambient scalar Tree;\nambient scalars: int;\n",
                &["Ambient: tree: Tree", "Scalar: ambient Tree", "Ambient: scalars: int"],
            ),
            (
                "UnionMember: 型、その場で書く model、名前だけ",
                "union Result {\n  Ready: { count: int; };\n  Failed: Broken[];\n  shop.Offline;\n  Local;\n  Empty: { };\n}\n",
                &["Union: Result { Ready: { count: int; }; Failed: Broken[]; shop.Offline; Local; Empty: { }; }"],
            ),
            (
                "UnionDecl: メンバーがなければ、空",
                "union U { }\n",
                &["Union: U { }"],
            ),
            (
                "StateDecl: 名前と、型",
                "state users: list<User>;\nstate token: Token?;\n",
                &["State: users: list<User>", "State: token: Token?"],
            ),
            (
                "AmbientDecl: 名前と、型",
                "ambient now: datetime;\n",
                &["Ambient: now: datetime"],
            ),
        ],
    );
    suite.finish();
}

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
