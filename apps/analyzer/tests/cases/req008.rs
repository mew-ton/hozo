//! `Requirement.ANALYZER_REQ8` のケース。

use super::*;

pub(super) fn analyzer_req8(t: &mut Suite) {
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
    span_cases(
            t,
            &[
                (
                    "修飾のない宣言は、最初の語から、終わりの ; まで",
                    "state users: list<User>;\n",
                    &[
                        "State: state users: list<User>;",
                        "Type: list<User>",
                        "Type: User",
                    ],
                ),
                (
                    "前後の空白、改行、隣の宣言は、入らない",
                    "\n  fn f();   fn g();\n\n",
                    &[
                        "Op: fn f();",
                        "Op: fn g();",
                    ],
                ),
                (
                    "説明のコメント、デコレータの適用、export を持つ宣言は、説明のコメントから、本体を閉じる } まで",
                    "/** d */\n@m(1)\n@k\nexport model A extends B {\n  x: int;\n}\nmodel Z { y: int; }\n",
                    &[
                        "Model: /** d */\n@m(1)\n@k\nexport model A extends B {\n  x: int;\n}",
                        "Decorator: @m(1)",
                        "Decorator: @k",
                        "Field: x: int;",
                        "Type: int",
                        "Model: model Z { y: int; }",
                        "Field: y: int;",
                        "Type: int",
                    ],
                ),
                (
                    "デコレータの適用で始まる宣言は、@ から",
                    "@k\nambient fallback: string;\n",
                    &[
                        "Ambient: @k\nambient fallback: string;",
                        "Decorator: @k",
                        "Type: string",
                    ],
                ),
                (
                    "export で始まる宣言は、export から",
                    "export scalar Email extends string;\n",
                    &[
                        "Scalar: export scalar Email extends string;",
                        "Type: string",
                    ],
                ),
                (
                    "ambient の scalar は、export か ambient から、終わりの ; まで",
                    "export ambient scalar Anchor extends Element;\nambient scalar Element;\n",
                    &[
                        "Scalar: export ambient scalar Anchor extends Element;",
                        "Type: Element",
                        "Scalar: ambient scalar Element;",
                    ],
                ),
                (
                    "核の印で始まる宣言は、核の印の @ から",
                    "@repeatable\ndecorator filter(column: string) for read;\n",
                    &[
                        "DecoratorFor: @repeatable\ndecorator filter(column: string) for read;",
                        "Type: string",
                    ],
                ),
                (
                    "説明のコメントの中の、ASCII でない文字は、一文字で一列",
                    "/** 説明 */ state s: int;\n",
                    &[
                        "State: /** 説明 */ state s: int;",
                        "Type: int",
                    ],
                ),
                (
                    "名前空間の中の宣言に、名前空間の字句は、入らない",
                    "namespace a {\n  model First { x: int; }\n  fn f();\n}\n",
                    &[
                        "Model: model First { x: int; }",
                        "Field: x: int;",
                        "Type: int",
                        "Op: fn f();",
                    ],
                ),
                (
                    "Field と Override は、修飾の最初の字句から、; まで",
                    "model A extends B {\n  /** f */\n  @k id: string?;\n  tags: list<string>[];\n  override hash: never;\n  @k override name: Text;\n}\n",
                    &[
                        "Model: model A extends B {\n  /** f */\n  @k id: string?;\n  tags: list<string>[];\n  override hash: never;\n  @k override name: Text;\n}",
                        "Field: /** f */\n  @k id: string?;",
                        "Decorator: @k",
                        "Type: string?",
                        "Field: tags: list<string>[];",
                        "Type: list<string>[]",
                        "Type: string",
                        "Override: override hash: never;",
                        "Override: @k override name: Text;",
                        "Decorator: @k",
                        "Type: Text",
                    ],
                ),
                (
                    "Index は、[ から、; まで",
                    "model A {\n  [key: string]: int;\n}\n",
                    &[
                        "Model: model A {\n  [key: string]: int;\n}",
                        "Index: [key: string]: int;",
                        "Type: string",
                        "Type: int",
                    ],
                ),
                (
                    "UnionMember は、説明のコメントか、名前から、; まで。その場で書く model の要素も、同じ",
                    "union U {\n  A: M;\n  /** b */ B;\n  C: { x: int; @k y: Text?; };\n}\n",
                    &[
                        "Union: union U {\n  A: M;\n  /** b */ B;\n  C: { x: int; @k y: Text?; };\n}",
                        "UnionMember: A: M;",
                        "Type: M",
                        "UnionMember: /** b */ B;",
                        "UnionMember: C: { x: int; @k y: Text?; };",
                        "Field: x: int;",
                        "Type: int",
                        "Field: @k y: Text?;",
                        "Decorator: @k",
                        "Type: Text?",
                    ],
                ),
                (
                    "ClassifyCase は、修飾の最初の字句から、; まで。ValueTyping は、最初の字句から、as の後ろの最後の字句まで",
                    "classify K of users, guests {\n  /** a */ @k A: users as Active, guests as none;\n  B: users as else;\n  C;\n}\n",
                    &[
                        "Classify: classify K of users, guests {\n  /** a */ @k A: users as Active, guests as none;\n  B: users as else;\n  C;\n}",
                        "Type: users",
                        "Type: guests",
                        "ClassifyCase: /** a */ @k A: users as Active, guests as none;",
                        "Decorator: @k",
                        "ValueTyping: users as Active",
                        "Type: users",
                        "Type: Active",
                        "ValueTyping: guests as none",
                        "Type: guests",
                        "ClassifyCase: B: users as else;",
                        "ValueTyping: users as else",
                        "Type: users",
                        "ClassifyCase: C;",
                    ],
                ),
                (
                    "ExceptionTyping は、any から、as の後ろの最後の字句まで",
                    "classify Failure of any exception {\n  Order: any exception as OutOfOrder | a.Unreadable;\n  Rest: any exception as else;\n}\n",
                    &[
                        "Classify: classify Failure of any exception {\n  Order: any exception as OutOfOrder | a.Unreadable;\n  Rest: any exception as else;\n}",
                        "ClassifyCase: Order: any exception as OutOfOrder | a.Unreadable;",
                        "ExceptionTyping: any exception as OutOfOrder | a.Unreadable",
                        "ClassifyCase: Rest: any exception as else;",
                        "ExceptionTyping: any exception as else",
                    ],
                ),
                (
                    "BindDecl は、範囲に入る字句のすべて",
                    "bind orders to store.*;\n",
                    &[
                        "Bind: bind orders to store.*;",
                    ],
                ),
                (
                    "複数行の op: 説明のコメントから、本体を閉じる } まで。Param は、名前から、型の最後の字句まで",
                    "/** d */\nexport fn find(\n  id: string,\n  stages: list<Stage>,\n  first: Order on Stage.Open,\n  rest: Order[]?\n): Order? throws NotFound {\n  return g(id);\n}\n",
                    &[
                        "Op: /** d */\nexport fn find(\n  id: string,\n  stages: list<Stage>,\n  first: Order on Stage.Open,\n  rest: Order[]?\n): Order? throws NotFound {\n  return g(id);\n}",
                        "Param: id: string",
                        "Type: string",
                        "Param: stages: list<Stage>",
                        "Type: list<Stage>",
                        "Type: Stage",
                        "Param: first: Order on Stage.Open",
                        "Type: Order on Stage.Open",
                        "Param: rest: Order[]?",
                        "Type: Order[]?",
                        "Type: Order?",
                    ],
                ),
                (
                    "本体のない op は、; まで",
                    "fn f(): void;\n",
                    &[
                        "Op: fn f(): void;",
                    ],
                ),
                (
                    "ReadDecl",
                    "read fn all(limit: int): Order[] reads orders;\n",
                    &[
                        "Read: read fn all(limit: int): Order[] reads orders;",
                        "Param: limit: int",
                        "Type: int",
                        "Type: Order[]",
                    ],
                ),
                (
                    "EffectDecl",
                    "effect fn add(order: Order): Receipt throws Full effects orders.post;\n",
                    &[
                        "Effect: effect fn add(order: Order): Receipt throws Full effects orders.post;",
                        "Param: order: Order",
                        "Type: Order",
                        "Type: Receipt",
                    ],
                ),
                (
                    "ExceptionDecl: 本体がなければ ; まで、あれば } まで",
                    "exception Gone;\nexception NotFound(message: string?): HttpError {\n  return { status: Status.NotFound, message: message };\n}\n",
                    &[
                        "Exception: exception Gone;",
                        "Exception: exception NotFound(message: string?): HttpError {\n  return { status: Status.NotFound, message: message };\n}",
                        "Param: message: string?",
                        "Type: string?",
                        "Type: HttpError",
                    ],
                ),
                (
                    "Decorator は、@ から、引数がなければ名前まで、あれば ) まで",
                    "@m\n@a.b(1, name: \"x\")\n@c(\n  [1, 2],\n  A | B\n)\nmodel M { @k() id: string; }\n",
                    &[
                        "Model: @m\n@a.b(1, name: \"x\")\n@c(\n  [1, 2],\n  A | B\n)\nmodel M { @k() id: string; }",
                        "Decorator: @m",
                        "Decorator: @a.b(1, name: \"x\")",
                        "Decorator: @c(\n  [1, 2],\n  A | B\n)",
                        "Field: @k() id: string;",
                        "Decorator: @k()",
                        "Type: string",
                    ],
                ),
                (
                    "decorator fn: 本体があれば } まで、なければ ; まで",
                    "@repeatable\nexport decorator fn audited(next: fn, label: string?, ...more: string | int): outer throws Offline catches Gone halts Stop reads counter effects step {\n  next();\n}\ndecorator fn limited(): throws LimitExceeded prevents effects;\n",
                    &[
                        "DecoratorFn: @repeatable\nexport decorator fn audited(next: fn, label: string?, ...more: string | int): outer throws Offline catches Gone halts Stop reads counter effects step {\n  next();\n}",
                        "Type: string?",
                        "Type: string",
                        "Type: int",
                        "DecoratorFn: decorator fn limited(): throws LimitExceeded prevents effects;",
                    ],
                ),
                (
                    "decorator for",
                    "decorator known() for case of Known, case, field;\n/** d */\nexport decorator tags(first: string, ...more: string | int) for op, effect;\n",
                    &[
                        "DecoratorFor: decorator known() for case of Known, case, field;",
                        "Type: Known",
                        "DecoratorFor: /** d */\nexport decorator tags(first: string, ...more: string | int) for op, effect;",
                        "Type: string",
                        "Type: string",
                        "Type: int",
                    ],
                ),
                (
                    "名前付きのデコレータ。AliasDecorator.target は、名前から、) まで",
                    "decorator alias = plain(1, name: \"x\");\n/** d */\nexport decorator short = a.b();\n",
                    &[
                        "DecoratorAlias: decorator alias = plain(1, name: \"x\");",
                        "Decorator: plain(1, name: \"x\")",
                        "DecoratorAlias: /** d */\nexport decorator short = a.b();",
                        "Decorator: a.b()",
                    ],
                ),
                (
                    "TypeExpr は、頭の最初の字句から、後ろに付く []、?、絞り込みの、最後の字句まで。形の語は、> まで",
                    "model M {\n  a: Order;\n  b: \"open\";\n  c: Order?;\n  d: Order??;\n  e: Order[];\n  f: list<Order>;\n  g: list<Order on Stage.Open>[]?;\n  h: Order on Stage.Accepted | Stage.Shipped;\n  i: nullable<list<Order>?>;\n}\n",
                    &[
                        "Model: model M {\n  a: Order;\n  b: \"open\";\n  c: Order?;\n  d: Order??;\n  e: Order[];\n  f: list<Order>;\n  g: list<Order on Stage.Open>[]?;\n  h: Order on Stage.Accepted | Stage.Shipped;\n  i: nullable<list<Order>?>;\n}",
                        "Field: a: Order;",
                        "Type: Order",
                        "Field: b: \"open\";",
                        "Type: \"open\"",
                        "Field: c: Order?;",
                        "Type: Order?",
                        "Field: d: Order??;",
                        "Type: Order??",
                        "Field: e: Order[];",
                        "Type: Order[]",
                        "Field: f: list<Order>;",
                        "Type: list<Order>",
                        "Type: Order",
                        "Field: g: list<Order on Stage.Open>[]?;",
                        "Type: list<Order on Stage.Open>[]?",
                        "Type: Order on Stage.Open",
                        "Field: h: Order on Stage.Accepted | Stage.Shipped;",
                        "Type: Order on Stage.Accepted | Stage.Shipped",
                        "Field: i: nullable<list<Order>?>;",
                        "Type: nullable<list<Order>?>",
                        "Type: list<Order>?",
                        "Type: Order",
                    ],
                ),
                (
                    "複数行の型の式",
                    "state orders:\n  list<\n    Order on Stage.Open\n  >[];\n",
                    &[
                        "State: state orders:\n  list<\n    Order on Stage.Open\n  >[];",
                        "Type: list<\n    Order on Stage.Open\n  >[]",
                        "Type: Order on Stage.Open",
                    ],
                ),
                (
                    "行の終わりのコメント（//）は、宣言の範囲にも、要素の範囲にも、入らない",
                    "// 前\n/** d */\n@m export model M { a: T; } // c\nmodel N { // 中\n  b: T; // 後ろ\n} // 終わり\n",
                    &[
                        "Model: /** d */\n@m export model M { a: T; }",
                        "Decorator: @m",
                        "Field: a: T;",
                        "Type: T",
                        "Model: model N { // 中\n  b: T; // 後ろ\n}",
                        "Field: b: T;",
                        "Type: T",
                    ],
                ),
                (
                    "木から欠けた要素を持つ宣言の範囲は、欠けた要素の字句を含む",
                    "model A { first second: int; ok: string; third: ; }\nunion U { A: M; B C: M; }\n",
                    &[
                        "Model: model A { first second: int; ok: string; third: ; }",
                        "Field: ok: string;",
                        "Type: string",
                        "Union: union U { A: M; B C: M; }",
                        "UnionMember: A: M;",
                        "Type: M",
                    ],
                ),
                (
                    "any case of M? の M の範囲に、? は入らない",
                    "decorator fn opt(x: any case of M?);\n",
                    &[
                        "DecoratorFn: decorator fn opt(x: any case of M?);",
                        "Type: M",
                    ],
                ),
                (
                    "any case of と case of の後ろの型の式は、絞り込みの、最後のケースまで",
                    "decorator fn d(x: any case of M on K.A);\ndecorator e for case of a.M on K.A | K.B;\n",
                    &[
                        "DecoratorFn: decorator fn d(x: any case of M on K.A);",
                        "Type: M on K.A",
                        "DecoratorFor: decorator e for case of a.M on K.A | K.B;",
                        "Type: a.M on K.A | K.B",
                    ],
                ),
                (
                    "残りの引数の型の式は、形の語の > まで",
                    "decorator d(...more: list<A>) for model;\n",
                    &[
                        "DecoratorFor: decorator d(...more: list<A>) for model;",
                        "Type: list<A>",
                        "Type: A",
                    ],
                ),
                (
                    "any case of M[]? の型の式に、[] は入り、? は入らない",
                    "decorator fn d(x: any case of M[]?);\n",
                    &["DecoratorFn: decorator fn d(x: any case of M[]?);", "Type: M[]"],
                ),
            ],
        );
    tree_cases(
            t,
            &[
                (
                    "捨てるコメント（// と /* */）は、木に入らない。説明のコメントは、宣言の修飾",
                    "// 行のコメント\nnamespace a.b {\n  /* 捨てる */\n  /** 説明 */\n  model M { x: string[]; }\n}\n",
                    &["Model: /** 説明 */ M { x: string[]; }"],
                ),
                (
                    "捨てるコメントは、宣言と宣言の間でも、木に入らない",
                    "state a: int; // b\n/* c */ state d: int; /** e */ state e: int;\n",
                    &["State: a: int", "State: d: int", "State: /** e */ e: int"],
                ),
                (
                    "対の「}」のない名前空間の中の宣言は、並びに入らない",
                    "model Top { x: int; }\nnamespace a {\n  fn f();\n  namespace inner { }\n",
                    &["Model: Top { x: int; }"],
                ),
            ],
        );
    t.case(
            "名前空間の中の宣言ごとに、木一つ: 修飾と本体を持つ宣言、本体のない宣言、名前の位置が予約語の宣言、try の文とレコードリテラルを持つ op",
            || {
                let source = "namespace a {\n  /** d */ @m.k export model M extends B { x: string; }\n  fn f();\n  model else { }\n  fn g() { try { h(); } catch (e) { k({ a: 1 }); }; }\n}\n";
                assert_trees(
                    source,
                    &["Model: /** d */ @m.k export M extends B { x: string; }", "Op: f()", "Op: g() { try { h(); } catch (e) { k(rec{a: lit(1)}); }; }"],
                );
                assert_diagnostics(
                    source,
                    &[
                        spans(MISSING, 2, 13, 3),
                        spans(MISSING, 2, 40, 1),
                        at(SYN, "else"),
                        spans(MISSING, 5, 18, 1),
                        spans(MISSING, 5, 37, 1),
                    ],
                );
            },
        );
    span_cases(
            t,
            &[
                (
                    "ValueTyping は、as の前の型の「?」と、as の後ろの型の「[]」も含む",
                    "classify K of User?, list<A> {\n  A: User? as none, list<A> as B[];\n}\n",
                    &[
                        "Classify: classify K of User?, list<A> {\n  A: User? as none, list<A> as B[];\n}",
                        "Type: User?",
                        "Type: list<A>",
                        "Type: A",
                        "ClassifyCase: A: User? as none, list<A> as B[];",
                        "ValueTyping: User? as none",
                        "Type: User?",
                        "ValueTyping: list<A> as B[]",
                        "Type: list<A>",
                        "Type: A",
                        "Type: B[]",
                    ],
                ),
                (
                    "「[]」と「?」が続く型の式は、最後の「]」まで",
                    "state s: Order[]?[];\n",
                    &["State: state s: Order[]?[];", "Type: Order[]?[]"],
                ),
                (
                    "後ろの印の後ろに、絞り込みのある型の式は、最後のケースまで",
                    "state s: Order[]? on Stage.Open;\n",
                    &[
                        "State: state s: Order[]? on Stage.Open;",
                        "Type: Order[]? on Stage.Open",
                    ],
                ),
                (
                    "形の語の中の絞り込み: 型の式ごとに、範囲一つ",
                    "state s: list<nullable<Order on Stage.Open>?>[];\n",
                    &[
                        "State: state s: list<nullable<Order on Stage.Open>?>[];",
                        "Type: list<nullable<Order on Stage.Open>?>[]",
                        "Type: nullable<Order on Stage.Open>?",
                        "Type: Order on Stage.Open",
                    ],
                ),
                (
                    "引数のない、修飾した名前のデコレータの適用は、名前まで",
                    "@a.b\nmodel M { id: string; }\n",
                    &[
                        "Model: @a.b\nmodel M { id: string; }",
                        "Decorator: @a.b",
                        "Field: id: string;",
                        "Type: string",
                    ],
                ),
                (
                    "AliasDecorator.target: 空の丸括弧と、角括弧を持つ引数も、名前から、) まで",
                    "decorator empty = plain();\ndecorator listed = plain([1, 2]);\n",
                    &[
                        "DecoratorAlias: decorator empty = plain();",
                        "Decorator: plain()",
                        "DecoratorAlias: decorator listed = plain([1, 2]);",
                        "Decorator: plain([1, 2])",
                    ],
                ),
            ],
        );
}
