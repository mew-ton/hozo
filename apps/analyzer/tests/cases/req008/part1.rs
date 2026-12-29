use super::*;

pub(super) fn cases(t: &mut Suite) {
    tree_cases(
            t,
            &[
                ("ModelDecl は、アーム Model", "model A { x: int; }", &["Model: A { x: int; }"]),
                (
                    "ScalarDecl は、アーム Scalar",
                    "scalar Email extends string;",
                    &["Scalar: Email extends string"],
                ),
                ("UnionDecl は、アーム Union", "union U { A: M; }", &["Union: U { A: M; }"]),
                (
                    "StateDecl は、アーム State",
                    "state users: list<User>;",
                    &["State: users: list<User>"],
                ),
                (
                    "AmbientDecl は、アーム Ambient",
                    "ambient fallback: string;",
                    &["Ambient: fallback: string"],
                ),
                (
                    "ambient で始まる ScalarDecl も、アーム Scalar",
                    "ambient scalar Tree;",
                    &["Scalar: ambient Tree"],
                ),
                ("OpDecl は、アーム Op", "fn f();", &["Op: f()"]),
                (
                    "ReadDecl は、アーム Read",
                    "read fn all(): Order[] reads orders;",
                    &["Read: all() : Order[] reads orders"],
                ),
                (
                    "EffectDecl は、アーム Effect",
                    "effect fn add(): effects users.post;",
                    &["Effect: add() : effects users.post"],
                ),
                ("ExceptionDecl は、アーム Exception", "exception Gone;", &["Exception: Gone()"]),
                (
                    "ClassifyDecl は、アーム Classify",
                    "classify K of M { A; }",
                    &["Classify: K of M { A; }"],
                ),
                (
                    "DecoratorDecl は、アーム Decorator",
                    "decorator mark for model;",
                    &["DecoratorFor: marks=[] mark() for model"],
                ),
                (
                    "BindDecl は、アーム Bind",
                    "bind orders to store.*;",
                    &["Bind: orders to store.*"],
                ),
                ("空のファイルは、木がない", "", &[]),
                ("空の名前空間は、木にならない", "namespace a {\n}\n", &[]),
                (
                    "並びは、名前空間の始まりの順、その中で、書いた順",
                    "namespace a {\n  model First { x: int; }\n  namespace b {\n    model Inner { x: int; }\n  }\n  model Second { x: int; }\n}\nmodel Global { x: int; }\nnamespace c {\n  model Third { x: int; }\n}\n",
                    &[
                        "Model: Global { x: int; }",
                        "Model: First { x: int; }",
                        "Model: Second { x: int; }",
                        "Model: Inner { x: int; }",
                        "Model: Third { x: int; }",
                    ],
                ),
                (
                    "頭に誤りのある宣言は、並びに入らない",
                    "model A extends { x: int; }\nmodel B { y: int; }\n",
                    &["Model: B { y: int; }"],
                ),
                (
                    "頭に誤りのある名前空間の中の宣言は、並びに入らない",
                    "namespace a.namespace {\n  model X { x: int; }\n}\nnamespace b {\n  model Y { y: int; }\n}\n",
                    &["Model: Y { y: int; }"],
                ),
                (
                    "model の本体の、誤りのある要素だけが、欠ける",
                    "model A { first second: int; ok: string; third: ; last: int; }\n",
                    &["Model: A { ok: string; last: int; }"],
                ),
                (
                    "model の本体の、要素の並びの誤りは、頭の誤り",
                    "model A { [key: string]: int; x: int; }\nmodel B { y: int; }\n",
                    &["Model: B { y: int; }"],
                ),
                (
                    "union の、誤りのあるメンバーだけが、欠ける",
                    "union U { A: M; B C: M; D: M; }\n",
                    &["Union: U { A: M; D: M; }"],
                ),
                (
                    "その場で書く model の、誤りのある要素だけが、欠ける",
                    "union U { A: { x: int; y z: int; w: string; }; }\n",
                    &["Union: U { A: { x: int; w: string; }; }"],
                ),
                (
                    "classify の、誤りのあるケースだけが、欠ける",
                    "classify K of M {\n  A;\n  default;\n  B;\n}\n",
                    &["Classify: K of M { A; B; }"],
                ),
                (
                    "op の、配線の本体は、OpDecl.body",
                    "fn f(): User {\n  val x = g();\n  return x;\n}\n",
                    &["Op: f() : User { val x = g(); return x; }"],
                ),
                (
                    "配線の本体の中の、誤りのある文は、木から欠ける",
                    "fn f() {\n  val = g();\n}\n",
                    &["Op: f() { unread[val] }"],
                ),
                (
                    "exception の本体は、ExceptionDecl.body",
                    "exception NotFound(message: string?): HttpError {\n  return { status: Status.NotFound, message: message };\n}\n",
                    &["Exception: NotFound(message: string?): HttpError { return rec{status: Status.NotFound, message: message}; }"],
                ),
                (
                    "decorator fn の本体は、FnDecorator.body",
                    "decorator fn audited(next: fn) {\n  next();\n}\n",
                    &["DecoratorFn: marks=[] audited(next: fn) { next(); }"],
                ),
                (
                    "説明のコメントの中の、タグの誤りは、木に出ない",
                    "/**\n * 説明\n * @note.mark\n */\nmodel M { id: string; }\n",
                    &["Model: /**\n * 説明\n * @note.mark\n */ M { id: string; }"],
                ),
                (
                    "戻り値の型の void は、Keyword",
                    "fn f(): void;\nread fn r(): void reads s;\n",
                    &["Op: f() : kw(void)", "Read: r() : kw(void) reads s"],
                ),
                (
                    "戻り値の型の never は、Keyword",
                    "fn gone(): never throws Gone;\n",
                    &["Op: gone() : kw(never) throws Gone"],
                ),
                (
                    "Override の型の never は、Keyword",
                    "model B extends A { override x: never; }\n",
                    &["Model: B extends A { override x: kw(never); }"],
                ),
                (
                    "ケースの as の後ろの else と none は、Keyword",
                    "classify K of users, guests {\n  A: users as else, guests as none;\n}\n",
                    &["Classify: K of users, guests { A: users as kw(else), guests as kw(none); }"],
                ),
                (
                    "for の形のデコレータの宣言の export は、修飾",
                    "export decorator m for model;\n",
                    &["DecoratorFor: marks=[] export m() for model"],
                ),
                (
                    "CaseKind の of の後ろの any と never は、Keyword",
                    "decorator d for case of any, case of never;\n",
                    &["DecoratorFor: marks=[] d() for case of kw(any), case of kw(never)"],
                ),
                (
                    "型の式は、Typed",
                    "fn f(): Order;\n",
                    &["Op: f() : Order"],
                ),
                (
                    "calls の節は、Clause.Calls",
                    "fn f(): Order calls g, h;\n",
                    &["Op: f() : Order calls g, h"],
                ),
                (
                    "op の核の印 @extern の引数は、OpDecl.location",
                    "@m @extern(\"legacy/a.go:F\") export fn f();\n",
                    &["Op: @m @extern(\"legacy/a.go:F\") export f()"],
                ),
                (
                    "implicit fn、implicit read fn、implicit effect fn の implicit は、宣言の implicit",
                    "implicit fn note(text: string): throws Gone;\nimplicit read fn list(): Order[];\nimplicit effect fn put(row: unknown);\n",
                    &[
                        "Op: implicit note(text: string) : throws Gone",
                        "Read: implicit list() : Order[]",
                        "Effect: implicit put(row: unknown) :",
                    ],
                ),
                (
                    "引数に付けたデコレータは、Param.decorators",
                    "fn f(@where(\"id\") id: string, @raw body: string);\n",
                    &["Op: f(@where(\"id\") id: string, @raw body: string)"],
                ),
                (
                    "for の形の implicit calls の節は、ForDecorator.clauses。read fn は、KindRef.Function",
                    "decorator list for read fn, param: implicit calls internal.list, internal.page;\n",
                    &["DecoratorFor: marks=[] list() for read fn, param: implicit calls internal.list, internal.page"],
                ),
                (
                    "implicit decorator fn の implicit は、FnDecorator.implicit",
                    "implicit decorator fn traced(): implicit calls internal.trace;\n",
                    &["DecoratorFn: marks=[] implicit traced(): implicit calls internal.trace"],
                ),
            ],
        );
}
