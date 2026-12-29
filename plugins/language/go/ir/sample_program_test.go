package ir

// sampleProgram は plugins/language/spec/ir-spec.hozo「構造」のすべての種類の節を一つずつ以上含む小さな Program。
// 空の列は nil で書く（読むと nil になるので、往復の比較が成り立つ）。
func sampleProgram() *Program {
	const f = "server.hozo"
	return &Program{
		Version: Version,
		Namespaces: []Namespace{
			{
				Name: "",
				Decls: []Decl{
					State{
						Name: "db", Span: span("global.hozo", 1, 1, 1, 20),
						Type:    Array(Ref("server.User")),
						Shape:   StateList,
						Element: Ref("server.User"),
					},
					State{
						Name: "session", Span: span("global.hozo", 2, 1, 2, 40),
						Type:    Optional(Ref("server.Token")),
						Shape:   StateNullable,
						Element: Ref("server.Token"),
					},
					State{
						Name: "clock", Span: span("global.hozo", 3, 1, 3, 30),
						Type:    Datetime(),
						Shape:   StateSingle,
						Element: Datetime(),
					},
					Classify{
						Name: "Login", Span: span("global.hozo", 4, 1, 7, 2),
						Subject: StatesSubject{States: []string{"db", "session"}},
						Cases: []ClassifyCase{
							{Name: "Anonymous", Span: span("global.hozo", 5, 3, 5, 13)},
							{
								Name: "LoggedIn",
								As: []CaseTyping{
									{State: Opt("session"), Type: Ref("server.Token"), By: NarrowPresence, Span: span("global.hozo", 6, 13, 6, 40)},
									{State: Opt("db"), Type: Array(Ref("server.User")), By: NarrowPredicate, Span: span("global.hozo", 6, 42, 6, 60)},
								},
								Span: span("global.hozo", 6, 3, 6, 61),
							},
						},
						DecidedBy: DecidedPredicate,
					},
					Effect{
						Name: "login", Span: span("global.hozo", 8, 1, 8, 50),
						Target: TransitionTarget{Of: "Login", From: Cases("Anonymous"), To: Cases("LoggedIn")},
						Writes: []string{"db", "session"},
					},
					Effect{
						Name: "logout", Span: span("global.hozo", 9, 1, 9, 50),
						Target: TransitionTarget{Of: "session", From: AnyCase(), To: Cases(CaseNone)},
						Writes: []string{"session"},
					},
				},
			},
			{
				Name: "server",
				Description: &Doc{
					Summary: "The server.",
					Body:    "The server.\n\nMore.",
				},
				Decls: append([]Decl{
					Scalar{
						Name: "server.Token", Span: span(f, 3, 1, 3, 30),
						Base: String(),
					},
					Scalar{

						Name: "server.Email",
						Span: span(f, 4, 1, 4, 30),
						Decorators: []Application{{
							Decorator: "valid.pattern",
							Args: []Arg{{
								Param: "pattern",
								Value: LiteralValue{Literal: StringLiteral{Value: ".+@.+"}},
							}},
							Span: span(f, 4, 1, 4, 20),
						}},
						Base: String(),
					},
					Model{

						Name: "server.User",
						Description: &Doc{
							Summary: "A user.",
							Body:    "A user.",
							See:     []string{"server.Token"},
						},
						Span: span(f, 6, 1, 12, 2),
						Fields: []Field{
							{Name: "id", Type: Int(), Span: span(f, 7, 3, 7, 10)},
							{
								Name:        "email",
								Description: &Doc{Summary: "Mail.", Body: "Mail."},
								Type:        Ref("server.Email"),
								Span:        span(f, 8, 3, 8, 16),
							},
							{Name: "token", Type: Optional(Ref("server.Token")), Span: span(f, 9, 3, 9, 16)},
							{Name: "tags", Type: Array(String()), Span: span(f, 10, 3, 10, 17)},
							{
								Name: "limit",
								Type: Int(),
								Decorators: []Application{{
									Decorator: "valid.min",
									Args:      []Arg{{Param: "min", Value: LiteralValue{Literal: FloatLiteral{Value: 0.5}}}},
									Span:      span(f, 11, 3, 11, 20),
								}},
								Span: span(f, 11, 3, 11, 30),
							},
							{Name: "attrs", Type: Ref("server.Attrs"), Span: span(f, 12, 3, 12, 30)},
						},
					},
					Model{
						Name: "server.PublicUser", Span: span(f, 14, 1, 14, 40),
						Fields:  []Field{{Name: "id", Type: Int(), Span: span(f, 14, 3, 14, 20)}, {Name: "nick", Type: String(), Span: span(f, 14, 22, 14, 35)}},
						Extends: &ModelExtends{Base: "server.User", Removed: []string{"email", "token", "tags", "limit", "attrs"}, Overridden: []string{"id"}},
					},
					// インデックスの model（plugins/language/spec/ir-spec.hozo「model / scalar / union」の index）
					Model{
						Name: "server.Attrs", Span: span(f, 15, 1, 15, 40),
						Index: &ModelIndex{Name: "name", Key: String(), Value: String(), Span: span(f, 15, 15, 15, 38)},
					},
					Union{
						Name: "server.OrderPage", Span: span(f, 16, 1, 19, 2),
						Variant: UnionArms,
						Arms: []UnionArm{
							{Name: "Ready", Type: Ref("server.OrderPage.Ready"), Span: span(f, 17, 3, 17, 30)},
							{
								Name:        "Unavailable",
								Type:        Ref("server.Unavailable"),
								Description: &Doc{Summary: "No orders.", Body: "No orders."},
								Span:        span(f, 18, 3, 18, 40),
							},
						},
					},
					Model{
						Name: "server.OrderPage.Ready", Span: span(f, 17, 10, 17, 30),
						Fields:          []Field{{Name: "userName", Type: String(), Span: span(f, 17, 12, 17, 28)}},
						SynthesizedFrom: Opt("server.OrderPage"),
					},
					Exception{
						Name: "server.Unauthorized", Span: span(f, 21, 1, 21, 30),
					},
					// ambient（plugins/language/spec/ir-spec.hozo「state / exception / effect」の Ambient）
					Ambient{Name: "server.defaultMessage", Decorators: []Application{}, Span: span(f, 23, 1, 23, 35), Type: String()},
					// 形と本体を持つ例外（Exception.shape、Exception.body）。本体は、??、ambient、並びのリテラルを使う
					Exception{
						Name: "server.Missing", Span: span(f, 24, 1, 24, 60),
						Params: []OpParam{{Name: "message", Type: Optional(String()), Span: span(f, 24, 19, 24, 35)}},
						Shape:  Opt("server.OrderPage.Ready"),
						Body: &Wiring{Statements: []Statement{
							ReturnStmt{Expr: AtomExpr{Atom: RecordAtom{Fields: []RecordField{{
								Name: "userName",
								Value: CoalesceAtom{
									Value:    NameAtom{Path: []string{"message"}, Span: span(f, 24, 40, 24, 47)},
									Fallback: AmbientAtom{Ambient: "server.defaultMessage", Path: []string{}, Span: span(f, 24, 51, 24, 58)},
									Type:     String(), Span: span(f, 24, 40, 24, 58),
								},
							}}, Span: span(f, 24, 38, 24, 59)}}, Span: span(f, 24, 31, 24, 60)},
						}},
					},
					// 引数を持つ例外（運ぶ値。plugins/language/spec/ir-spec.hozo「state / exception / effect」の Exception.params）
					Exception{
						Name: "server.Unavailable", Span: span(f, 22, 1, 22, 40),
						Params: []OpParam{
							{Name: "reason", Type: String(), Span: span(f, 22, 22, 22, 36)},
							{Name: "wait", Type: Optional(Duration()), Span: span(f, 22, 38, 22, 53)},
						},
					},
					Effect{

						Name: "server.UserCreated",
						// 効果の宣言に付けたデコレータ（Decorator.targets の effect）
						Decorators: []Application{{
							Decorator: "server.inserts",
							Args:      []Arg{{Param: "table", Value: RefValue{Target: "db"}}},
							Span:      span(f, 24, 1, 24, 20),
						}},
						Span:   span(f, 24, 1, 24, 40),
						Params: []OpParam{{Name: "user", Type: Ref("server.User"), Span: span(f, 24, 22, 24, 32)}},
						Target: BuiltinTarget{State: "db", Operation: OpPost},
						Writes: []string{"db"},
					},
					// 行の遷移を持つ効果（plugins/language/spec/ir-spec.hozo「state / exception / effect」の RowTransition）: 前のケースは、行の引数の型（case）、
					// 後のケースは row
					Effect{
						Name: "server.promote", Span: span(f, 25, 1, 25, 90),
						Params: []OpParam{{Name: "user", Type: Case("server.IsAdmin", []string{"NotAdmin"}, Ref("server.User")), Span: span(f, 25, 16, 25, 46)}},
						Target: BuiltinTarget{State: "db", Operation: OpPut},
						Writes: []string{"db"},
						Row:    &RowTransition{Param: "user", Classify: Opt("server.IsAdmin"), To: Opt("IsAdmin")},
					},
					// 後のケースを決めない行の遷移（`as else`）は、classify も to も持たない
					Effect{
						Name: "server.patch", Span: span(f, 26, 1, 26, 60),
						Params: []OpParam{{Name: "user", Type: Ref("server.User"), Span: span(f, 26, 14, 26, 24)}},
						Target: BuiltinTarget{State: "db", Operation: OpPut},
						Writes: []string{"db"},
						Row:    &RowTransition{Param: "user"},
					},
					// read の宣言（plugins/language/spec/ir-spec.hozo「read」）
					Read{

						Name: "server.userById",
						// 何度でも書けるデコレータ（Decorator.repeatable）を、二度付けた read（Decorator.targets の read）
						Decorators: []Application{
							{
								Decorator: "server.only",
								Args:      []Arg{{Param: "column", Value: LiteralValue{Literal: StringLiteral{Value: "active"}}}},
								Span:      span(f, 25, 1, 25, 16),
							},
							{
								Decorator: "server.only",
								Args:      []Arg{{Param: "column", Value: LiteralValue{Literal: StringLiteral{Value: "verified"}}}},
								Span:      span(f, 25, 18, 25, 35),
							},
						},
						Span: span(f, 25, 1, 25, 90),
						// 引数に付けたデコレータ（OpParam.decorators。付け先 param の宣言を選ぶ。版 0.38）
						Params: []OpParam{{Name: "id", Type: String(), Span: span(f, 25, 15, 25, 25), Decorators: []Application{
							{
								Decorator: "server.only",
								Args:      []Arg{{Param: "column", Value: LiteralValue{Literal: StringLiteral{Value: "id"}}}},
								Span:      span(f, 25, 15, 25, 25),
							},
						}}},
						Returns: Optional(Ref("server.User")),
						State:   strp("db"),
						// デコレータの implicit calls が運ぶ呼び出し（plugins/language/spec/ir-spec.hozo「op」の CarriedCall。宣言のデコレータが先、引数のデコレータが後ろ）
						Carried: CarriedCalls{Calls: []CarriedCall{
							{Callee: OpCallee{Op: "server.mark"}, From: DeclOrigin{Index: 0}},
							{Callee: OpCallee{Op: "server.mark"}, From: DeclOrigin{Index: 1}},
							{Callee: OpCallee{Op: "server.mark"}, From: ParamOrigin{Param: "id", Index: 0}},
						}},
					},
					Union{
						Name: "server.ApiError", Span: span(f, 26, 1, 28, 2),
						Variant: UnionSet,
						Members: []UnionMember{
							{Target: "server.Unauthorized", Span: span(f, 27, 3, 27, 22)},
							{Target: "server.Unavailable", Span: span(f, 27, 25, 27, 44)},
						},
					},
					Classify{
						Name: "server.Status", Span: span(f, 30, 1, 33, 2),
						Subject: TypeSubject{Type: Ref("server.User")},
						Cases: []ClassifyCase{
							{Name: "Active", Span: span(f, 31, 3, 31, 10)},
							{Name: "Banned", Description: &Doc{Summary: "Banned.", Body: "Banned."}, Span: span(f, 32, 3, 32, 10)},
						},
						DecidedBy: DecidedPredicate,
					},
					Classify{
						Name: "server.Registration", Span: span(f, 34, 1, 34, 105),
						Subject: OpSubject{Op: "server.findUser", Type: Optional(Ref("server.User"))},
						// 残りのケース（`対象 as else`）も、ほかのケースと同じに cases に入る（plugins/language/spec/ir-spec.hozo「classify」）
						Cases: []ClassifyCase{{
							Name: "Registered",
							As:   []CaseTyping{{Type: Ref("server.User"), By: NarrowPresence, Span: span(f, 34, 50, 34, 70)}},
							Span: span(f, 34, 38, 34, 71),
						}, {
							Name: "Unregistered",
							As:   []CaseTyping{{Type: Optional(Ref("server.User")), By: NarrowElse, Span: span(f, 34, 86, 34, 102)}},
							Span: span(f, 34, 72, 34, 103),
						}},
						DecidedBy: DecidedType,
						// 残りが「値がない」の残りのケースは、ない側のケース（plugins/language/spec/ir-spec.hozo「classify」の absent）
						Absent: Opt("Unregistered"),
					},
					// ない側のケース（`対象 as none`）を持つ、述語で決まる分類: Fresh と Stale は述語、Gone は、値がないことで決まる
					Classify{
						Name: "server.Freshness", Span: span(f, 36, 1, 36, 110),
						Subject: TypeSubject{Type: Optional(Ref("server.User"))},
						Cases: []ClassifyCase{{
							Name: "Fresh",
							As:   []CaseTyping{{Type: Ref("server.User"), By: NarrowPresence, Span: span(f, 36, 40, 36, 60)}},
							Span: span(f, 36, 33, 36, 61),
						}, {
							Name: "Stale",
							As:   []CaseTyping{{Type: Ref("server.User"), By: NarrowPresence, Span: span(f, 36, 69, 36, 89)}},
							Span: span(f, 36, 62, 36, 90),
						}, {
							Name: "Gone",
							As:   []CaseTyping{{Type: Optional(Ref("server.User")), By: NarrowNone, Span: span(f, 36, 97, 36, 107)}},
							Span: span(f, 36, 91, 36, 108),
						}},
						DecidedBy: DecidedPredicate,
						Absent:    Opt("Gone"),
					},
					Classify{
						// 例外の分類（plugins/language/spec/check.hozo「例外の分類」）
						Name: "server.Failure", Span: span(f, 36, 1, 36, 80),
						Subject: ExceptionSubject{},
						Cases: []ClassifyCase{
							{Name: "Soft", Exceptions: []string{"server.Unauthorized"}, Span: span(f, 36, 40, 36, 60)},
							{Name: "Hard", Rest: yes(), Span: span(f, 36, 61, 36, 78)},
						},
						DecidedBy: DecidedType,
					},
					Classify{
						Name: "server.IsAdmin", Span: span(f, 35, 1, 35, 51),
						Subject: TypeSubject{Type: Ref("server.User")},
						Cases: []ClassifyCase{
							{Name: "IsAdmin", Span: span(f, 35, 29, 35, 37)},
							{Name: "NotAdmin", Span: span(f, 35, 38, 35, 47)},
						},
						DecidedBy: DecidedPredicate,
					},
				}, sampleServerCalls()...),
			},
		},
		Binds: []Bind{
			{Namespace: "browser", State: "db", Target: BindTarget{Namespace: "server", Deep: true}, Span: span("browser.hozo", 1, 1, 1, 30)},
			{Namespace: "browser", State: "db", Target: BindTarget{Namespace: "server.admin"}, Span: span("browser.hozo", 2, 1, 2, 30)},
		},
	}
}
