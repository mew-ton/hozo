package ir

import (
	"encoding/json"
	"time"
)

func span(file string, l1, c1, l2, c2 int) Span {
	return Span{File: file, Start: Pos{Line: int64(l1), Col: int64(c1)}, End: Pos{Line: int64(l2), Col: int64(c2)}}
}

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
				Decls: []Decl{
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
					Decorator{
						Name: "server.retry", Span: span(f, 37, 1, 41, 2),
						Params: []Param{
							{Name: "times", Type: TypeParam{Types: []Type{Int(), Float()}}},
							{Name: "on", Type: AnyParam{Of: AnyException}, Optional: true},
							{Name: "after", Type: AnyParam{Of: AnyEffect, On: &EffectOn{State: "db", Operation: OpPost}}, Optional: true},
						},
						Fn:      true,
						Targets: []DecoratorTarget{TargetOp},
						Throws: []ThrowsClause{
							{Exceptions: []string{"server.Unavailable"}, Relations: []Relation{{Kind: Prevents}}},
							{Exceptions: []string{"$param:on"}, Relations: []Relation{{Kind: Keeps}}},
						},
						Catches: []CatchesClause{
							{Exceptions: []string{"server.Unauthorized"}, Mode: Recovers},
							{Exceptions: []string{"$param:on"}, Mode: Halts, Halts: Opt("$param:after")},
							{Exceptions: []string{"server.Unavailable"}, Mode: Ignores},
						},
					},
					Decorator{
						Name: "server.retryThrice", Span: span(f, 43, 1, 43, 50),
						Alias: &DecoratorAlias{
							Target: "server.retry",
							Args: []Arg{
								{Param: "times", Value: LiteralValue{Literal: IntLiteral{Value: 3}}},
								{Param: "on", Value: RefsValue{Targets: []string{"server.Unauthorized", "server.Unavailable"}}},
							},
						},
					},
					Decorator{
						Name: "server.inserts", Span: span(f, 44, 1, 44, 50),
						Params:  []Param{{Name: "table", Type: AnyParam{Of: AnyState}}},
						Targets: []DecoratorTarget{TargetEffect},
					},
					// 何度でも書けるデコレータ（plugins/language/spec/ir-spec.hozo「decorator」の repeatable）
					Decorator{
						Name: "server.only", Span: span(f, 44, 51, 44, 51),
						Params:        []Param{{Name: "column", Type: TypeParam{Types: []Type{String()}}}},
						Targets:       []DecoratorTarget{TargetRead},
						Repeatable:    true,
						ImplicitCalls: []Callee{OpCallee{Op: "server.mark"}},
					},
					// 同じ FQN の、付け先の違う宣言（plugins/language/spec/ir-spec.hozo「デコレータの適用」。決定 LANG_ADR281）
					Decorator{
						Name: "server.only", Span: span(f, 44, 51, 44, 51),
						Params:        []Param{{Name: "column", Type: TypeParam{Types: []Type{String()}}}},
						Targets:       []DecoratorTarget{TargetParam},
						ImplicitCalls: []Callee{OpCallee{Op: "server.mark"}},
					},
					// reads / effects の節と、残りの引数を持つデコレータ
					Decorator{
						Name: "server.stores", Span: span(f, 44, 52, 44, 140),
						Params: []Param{
							{Name: "table", Type: AnyParam{Of: AnyState}, Optional: true},
							{Name: "targets", Type: AnyParam{Of: AnyEffect}, Rest: true},
						},
						Fn:      true,
						Targets: []DecoratorTarget{TargetOp},
						Reads:   StateReads("$param:table", "session"),
						Effects: NamedEffects("$param:targets"),
						// 本体（plugins/language/spec/ir-spec.hozo「decorator」の body）: 包んだ op の中身を、そのまま呼ぶ
						Body: &Wiring{Statements: []Statement{
							CallStmt{Call: Call{Callee: ProceedCallee{}, Span: span(f, 44, 141, 44, 150)}, Span: span(f, 44, 141, 44, 151)},
						}},
					},
					Op{

						Name: "server.findUser",
						Description: &Doc{
							Summary: "Find a user.",
							Body:    "Find a user.",
							Params:  []DocParam{{Name: "id", Text: "The id."}},
							Throws:  []DocThrows{{Exception: "server.Unauthorized", Text: "No token."}},
						},
						Decorators: []Application{
							{
								Decorator: "server.retry",
								Via:       Opt("server.retryThrice"),
								Args: []Arg{
									{Param: "times", Value: LiteralValue{Literal: IntLiteral{Value: 3}}},
									{Param: "on", Value: RefsValue{Targets: []string{"server.Unauthorized", "server.Unavailable"}}},
								},
								Span: span(f, 45, 1, 45, 13),
							},
							{
								Decorator: "server.retry",
								Args: []Arg{
									{Param: "times", Value: LiteralValue{Literal: DurationLiteral{Value: int64(5 * time.Minute)}}},
									{Param: "on", Value: RefValue{Target: "server.ApiError"}},
									{Param: "after", Value: ListValue{Items: []ArgValue{
										VariantValue{Union: "server.OrderPage", Arm: "Ready"},
										LiteralValue{Literal: BooleanLiteral{Value: true}},
									}}},
								},
								Span: span(f, 46, 1, 46, 40),
							},
						},
						Span:     span(f, 47, 1, 47, 60),
						Exported: true,
						Params:   []OpParam{{Name: "id", Type: Int(), Span: span(f, 47, 15, 47, 22)}},
						Returns:  Optional(Ref("server.User")),
						// 節に書いた effects / reads（名前で書いた要素と、直に書いた要素。plugins/language/spec/ir-spec.hozo「op」の EffectRef / ReadRef）
						Effects: []EffectRef{NamedEffect{Effect: "server.UserCreated"}, DirectEffect{State: "session", Operation: OpDelete}},
						Reads:   []ReadRef{NamedRead{Read: "server.userById"}, DirectRead{State: "session"}},
						Throws:  []ThrowsClause{{Exceptions: []string{"server.Unauthorized"}}},
						Body:    nil,
						Signature: Signature{
							Exceptions: []string{"server.Unauthorized", "server.Unavailable"},
							Effects:    []EffectRef{NamedEffect{Effect: "server.UserCreated"}, DirectEffect{State: "session", Operation: OpDelete}},
							Relations: []SignatureRelation{
								{Exception: "server.Unauthorized", Effect: NamedEffect{Effect: "server.UserCreated"}, State: Prevented},
								{Exception: "server.Unauthorized", Effect: DirectEffect{State: "session", Operation: OpDelete}, State: Prevented},
								{Exception: "server.Unavailable", Effect: NamedEffect{Effect: "server.UserCreated"}, State: Unknown},
								{Exception: "server.Unavailable", Effect: DirectEffect{State: "session", Operation: OpDelete}, State: Kept},
							},
							SuccessEffects: []SuccessEffect{
								{Effect: NamedEffect{Effect: "server.UserCreated"}, State: Kept},
								{Effect: DirectEffect{State: "session", Operation: OpDelete}, State: Kept},
							},
							Reads: []string{"db", "session"},
						},
					},
					Op{
						Name: "server.unauthorized", Span: span(f, 48, 1, 48, 50),
						Returns:   Never(),
						Throws:    []ThrowsClause{{Exceptions: []string{"server.Unauthorized"}}},
						Signature: Signature{Exceptions: []string{"server.Unauthorized"}, Pure: true},
					},
					// デコレータが reads と effects を運ぶ葉の op（Op.carried）。残りの引数は一つの list
					Op{

						Name: "server.record",
						Decorators: []Application{{
							Decorator: "server.stores",
							Args: []Arg{
								{Param: "table", Value: RefValue{Target: "db"}},
								{Param: "targets", Value: ListValue{Items: []ArgValue{
									RefValue{Target: "server.UserCreated"},
									RefsValue{Targets: []string{"login", "logout"}},
								}}},
							},
							Span: span(f, 48, 52, 48, 90),
						}},
						Span:   span(f, 48, 52, 48, 130),
						Params: []OpParam{{Name: "in", Type: Ref("server.User"), Span: span(f, 48, 100, 48, 115)}},
						Carried: Carried{
							Reads:   StateReads("db", "session"),
							Effects: NamedEffects("server.UserCreated", "login", "logout"),
						},
						Signature: Signature{
							Effects: NamedEffects("server.UserCreated", "login", "logout"),
							SuccessEffects: []SuccessEffect{
								{Effect: NamedEffect{Effect: "server.UserCreated"}, State: Kept},
								{Effect: NamedEffect{Effect: "login"}, State: Kept},
								{Effect: NamedEffect{Effect: "logout"}, State: Kept},
							},
							Reads: []string{"db", "session"},
						},
					},
					Op{
						Name: "server.notify", Span: span(f, 49, 1, 49, 30),
						Params:  []OpParam{{Name: "in", Type: Ref("server.User"), Span: span(f, 49, 12, 49, 25)}},
						Returns: nil,
					},
					// implicit fn（plugins/language/spec/ir-spec.hozo「op」の implicit。版 0.38）
					Op{
						Name: "server.mark", Span: span(f, 49, 31, 49, 60),
						Implicit: true,
						Params:   []OpParam{{Name: "column", Type: String(), Span: span(f, 49, 45, 49, 59)}},
					},
					// calls の op と、核の印 @extern（plugins/language/spec/ir-spec.hozo「op」の calls と extern。版 0.38）
					Op{
						Name: "server.sync", Span: span(f, 50, 1, 50, 60),
						Extern: Opt("legacy/sync.go:Sync"),
						Calls:  []Callee{OpCallee{Op: "server.notify"}, ReadCallee{Read: "server.userById"}},
					},
					Op{
						Name: "server.page", Span: span(f, 51, 1, 60, 2),
						Params: []OpParam{
							{Name: "id", Type: Int(), Span: span(f, 51, 9, 51, 16)},
							{Name: "kind", Type: Case("server.Status", []string{"Active"}, Ref("server.User")), Span: span(f, 51, 18, 51, 50)},
						},
						Returns: Ref("server.OrderPage"),
						Body: &Wiring{Statements: []Statement{
							ValStmt{
								Name: "user",
								Type: Optional(Ref("server.User")),
								Expr: CallExpr{Call: Call{
									Callee: OpCallee{Op: "server.findUser"},
									Args:   []CallArg{{Param: "id", Value: NameAtom{Path: []string{"id"}, Span: span(f, 52, 32, 52, 34)}}},
									Span:   span(f, 52, 16, 52, 35),
								}},
								Span: span(f, 52, 3, 52, 36),
							},
							CallStmt{
								Call: Call{
									Callee: OpCallee{Op: "server.notify"},
									Args: []CallArg{{Param: "in", Value: RecordAtom{
										Fields: []RecordField{
											{Name: "id", Value: NameAtom{Path: []string{"user", "id"}, Span: span(f, 53, 22, 53, 29)}},
											{Name: "token", Value: NoneAtom{Span: span(f, 53, 38, 53, 42)}},
											{Name: "limit", Value: LiteralAtom{Literal: IntLiteral{Value: 5}, Span: span(f, 53, 51, 53, 52)}},
										},
										Span: span(f, 53, 17, 53, 54),
									}}},
									Bound: []BoundPosition{{Path: []string{"in", "email"}, State: "db"}},
									Span:  span(f, 53, 3, 53, 55),
								},
								Span: span(f, 53, 3, 53, 56),
							},
							MatchStmt{
								Match: Match{
									Subject:  ValueSubject{Atom: NameAtom{Path: []string{"user"}, Span: span(f, 54, 9, 54, 13)}},
									Classify: "server.IsAdmin",
									Arms: []MatchArm{
										{Cases: []string{"IsAdmin"}, Body: CallExpr{Call: Call{Callee: OpCallee{Op: "server.notify"}, Args: []CallArg{{Param: "in", Value: NameAtom{Path: []string{"user"}, Span: span(f, 55, 30, 55, 34)}}}, Span: span(f, 55, 16, 55, 35)}}, Span: span(f, 55, 5, 55, 36)},
										// else のアーム: cases は、それが受けるケース（plugins/language/spec/ir-spec.hozo「配線」）。本体は、アームのブロック（決定 LANG_ADR76）
										{Cases: []string{"NotAdmin"}, Else: true, Body: BlockBody{Statements: []Statement{
											CallStmt{Call: Call{Callee: OpCallee{Op: "server.notify"}, Span: span(f, 56, 15, 56, 30)}, Span: span(f, 56, 15, 56, 31)},
										}}, Span: span(f, 56, 5, 56, 34)},
									},
									Span: span(f, 54, 3, 57, 4),
								},
								Span: span(f, 54, 3, 57, 5),
							},
							ReturnStmt{
								Expr: MatchExpr{Match: Match{
									Subject:  ValueSubject{Atom: NameAtom{Path: []string{"user"}, Span: span(f, 58, 16, 58, 20)}},
									Classify: "server.Status",
									Arms: []MatchArm{
										{Cases: []string{"Active", "Banned"}, Body: CallExpr{Call: Call{Callee: OpCallee{Op: "server.findUser"}, Args: []CallArg{{Param: "id", Value: LiteralAtom{Literal: StringLiteral{Value: "x"}, Span: span(f, 59, 40, 59, 43)}}}, Span: span(f, 59, 24, 59, 44)}}, Span: span(f, 59, 5, 59, 45)},
									},
									Span: span(f, 58, 10, 60, 4),
								}},
								Span: span(f, 58, 3, 60, 5),
							},
							ReturnStmt{
								Expr: AtomExpr{Atom: LiteralAtom{Literal: FloatLiteral{Value: 1.5}, Span: span(f, 61, 10, 61, 13)}},
								Span: span(f, 61, 3, 61, 14),
							},
							MatchStmt{
								Match: Match{
									Subject:  ValueSubject{Atom: StateAtom{State: "session", Span: span(f, 62, 9, 62, 16)}},
									Classify: ClassifyNullable,
									Arms: []MatchArm{
										{Cases: []string{CaseNone}, Body: NoneBody{}, Span: span(f, 63, 5, 63, 19)},
										{
											Cases:    []string{CaseSome},
											Body:     CallExpr{Call: Call{Callee: OpCallee{Op: "server.notify"}, Span: span(f, 64, 17, 64, 32)}},
											Narrowed: []Narrowing{{Type: Ref("server.Token")}},
											Span:     span(f, 64, 5, 64, 33),
										},
									},
									Span: span(f, 62, 3, 65, 4),
								},
								Span: span(f, 62, 3, 65, 5),
							},
							// read と効果の呼び出し（plugins/language/spec/ir-spec.hozo「配線」の Callee）: read、効果の宣言、直に呼ぶ組み込みの効果
							ValStmt{
								Name: "found",
								Type: Optional(Ref("server.User")),
								Expr: CallExpr{Call: Call{
									Callee: ReadCallee{Read: "server.userById"},
									Args:   []CallArg{{Param: "id", Value: NameAtom{Path: []string{"id"}, Span: span(f, 65, 30, 65, 32)}}},
									Span:   span(f, 65, 17, 65, 33),
								}},
								Span: span(f, 65, 3, 65, 34),
							},
							CallStmt{
								Call: Call{
									Callee: EffectCallee{Effect: NamedEffect{Effect: "server.UserCreated"}},
									Args:   []CallArg{{Param: "user", Value: NameAtom{Path: []string{"user"}, Span: span(f, 65, 50, 65, 54)}}},
									Span:   span(f, 65, 36, 65, 55),
								},
								Span: span(f, 65, 36, 65, 56),
							},
							CallStmt{
								Call: Call{
									Callee: EffectCallee{Effect: DirectEffect{State: "session", Operation: OpDelete}},
									Span:   span(f, 65, 58, 65, 74),
								},
								Span: span(f, 65, 58, 65, 75),
							},
							MatchStmt{
								Match: Match{
									Subject:  ClassifyOwnedSubject{},
									Classify: "Login",
									Arms: []MatchArm{
										// 引数を持つ throw（plugins/language/spec/ir-spec.hozo「配線」の MatchArm の body の throw の args）
										{Cases: []string{"Anonymous"}, Body: ThrowBody{
											Exception: "server.Unavailable",
											Args:      []CallArg{{Param: "reason", Value: LiteralAtom{Literal: StringLiteral{Value: "anonymous"}, Span: span(f, 67, 37, 67, 48)}}},
											Span:      span(f, 67, 18, 67, 49),
										}, Span: span(f, 67, 5, 67, 50)},
										{
											Cases:    []string{"LoggedIn"},
											Body:     AtomExpr{Atom: StateAtom{State: "session", Path: []string{"value"}, Span: span(f, 67, 58, 67, 71)}},
											Narrowed: []Narrowing{{State: Opt("session"), Type: Ref("server.Token")}, {State: Opt("db"), Type: Array(Ref("server.User"))}},
											Span:     span(f, 67, 46, 67, 72),
										},
									},
									Span: span(f, 66, 3, 68, 4),
								},
								Span: span(f, 66, 3, 68, 5),
							},
							// 値の入れ物、値を入れる文、disjoint、for、集める文（plugins/language/spec/ir-spec.hozo「配線」の Statement。版 0.10）
							ValStmt{Name: "first", Type: Optional(Ref("server.User")), Span: span(f, 69, 3, 69, 12)},
							ValStmt{Name: "names", Type: Array(String()), Collected: true, Span: span(f, 70, 3, 70, 23)},
							DisjointStmt{
								Arms: []Arm{
									{Statements: []Statement{AssignStmt{
										Name: "first",
										Expr: CallExpr{Call: Call{
											Callee: ReadCallee{Read: "server.userById"},
											Args:   []CallArg{{Param: "id", Value: NameAtom{Path: []string{"id"}, Span: span(f, 72, 26, 72, 28)}}},
											Span:   span(f, 72, 13, 72, 29),
										}},
										Span: span(f, 72, 5, 72, 30),
									}}, Span: span(f, 72, 5, 72, 30)},
									{Statements: []Statement{CallStmt{
										Call: Call{Callee: EffectCallee{Effect: DirectEffect{State: "session", Operation: OpDelete}}, Span: span(f, 73, 5, 73, 21)},
										Span: span(f, 73, 5, 73, 22),
									}}, Span: span(f, 73, 5, 73, 22)},
								},
								Span: span(f, 71, 3, 74, 4),
							},
							ForStmt{
								Var:     "u",
								VarType: Ref("server.User"),
								Of:      StateAtom{State: "db", Span: span(f, 75, 17, 75, 19)},
								Body: []Statement{CollectStmt{
									Name: "names",
									Expr: AtomExpr{Atom: NameAtom{Path: []string{"u", "name"}, Span: span(f, 76, 19, 76, 25)}},
									Span: span(f, 76, 5, 76, 26),
								}},
								Disjoint: true,
								Span:     span(f, 75, 3, 77, 4),
							},
							// 例外を受ける文（plugins/language/spec/check.hozo「例外を受ける」）: 受けた例外の match と、catch のブロックの最後の throw
							TryStmt{
								Body: []Statement{CallStmt{Call: Call{Callee: OpCallee{Op: "server.audit"}, Span: span(f, 79, 5, 79, 12)}, Span: span(f, 79, 5, 79, 13)}},
								Catch: Catch{
									Name: "e",
									Body: []Statement{
										MatchStmt{Match: Match{
											Subject:  CaughtSubject{Name: "e"},
											Classify: "server.Failure",
											Arms: []MatchArm{
												{Cases: []string{"Soft"}, Body: NoneBody{}, Span: span(f, 81, 7, 81, 20)},
												{Cases: []string{"Hard"}, Body: ThrowBody{Caught: Opt("e"), Span: span(f, 82, 15, 82, 22)}, Span: span(f, 82, 7, 82, 23)},
											},
											Span: span(f, 80, 14, 83, 6),
										}, Span: span(f, 80, 5, 83, 6)},
										ThrowStmt{Throw: ThrowBody{Exception: "server.Unauthorized", Span: span(f, 84, 5, 84, 23)}, Span: span(f, 84, 5, 84, 24)},
									},
									Never: true,
									Span:  span(f, 80, 5, 85, 4),
								},
								Span: span(f, 78, 3, 85, 4),
							},
						}},
						Signature: Signature{},
					},
				},
			},
		},
		Binds: []Bind{
			{Namespace: "browser", State: "db", Target: BindTarget{Namespace: "server", Deep: true}, Span: span("browser.hozo", 1, 1, 1, 30)},
			{Namespace: "browser", State: "db", Target: BindTarget{Namespace: "server.admin"}, Span: span("browser.hozo", 2, 1, 2, 30)},
		},
	}
}

func sampleView() *View {
	p := sampleProgram()
	return &View{
		Version: Version,
		Viewer:  "browser",
		Config: NamespaceConfig{Index: 1, Language: "go", Base: "go", Out: "gen/browser", Dir: "gen/browser", Transpilers: []string{"go", "go-cli"},
			Options:         TranspilerOptions{"go-cli": {"z": true, "a": json.Number("1"), "nested": map[string]any{"y": "s", "x": json.Number("1.5")}}},
			Seams:           map[string]string{"rate.limited": "go-ratelimit"},
			LanguageOptions: TranspilerOptions{"go-cli": {"fills": []any{"validate"}}}},
		Files: []string{"browser.hozo", "server.hozo", "hozo:plugin/http/spec/http.hozo"},
		// server は二つの単位が出力する（設定の順）。server.admin は server の単位の対象で、Dir(U, server.admin) は
		// <out>/admin（plugins/language/spec/config.hozo「単位の対象」）
		Namespaces: map[string][]NamespaceConfig{
			"browser": {{Index: 1, Language: "go", Base: "go", Out: "gen/browser", Dir: "gen/browser", Transpilers: []string{"go", "go-cli"},
				Options:         TranspilerOptions{"go-cli": {"z": true, "a": json.Number("1"), "nested": map[string]any{"y": "s", "x": json.Number("1.5")}}},
				Seams:           map[string]string{"rate.limited": "go-ratelimit"},
				LanguageOptions: TranspilerOptions{"go-cli": {"fills": []any{"validate"}}}}},
			"server": {
				{Index: 2, Language: "go", Base: "go", Out: "gen/server", Dir: "gen/server", Transpilers: []string{"go", "go-http"}},
				{Index: 3, Language: "go", Base: "go", Out: "cmd/gen", Dir: "cmd/gen", Transpilers: []string{"go", "go-cli"}},
			},
			"server.admin": {
				{Index: 2, Language: "go", Base: "go", Out: "gen/server", Dir: "gen/server/admin", Transpilers: []string{"go", "go-http"}},
				{Index: 3, Language: "go", Base: "go", Out: "cmd/gen", Dir: "cmd/gen/admin", Transpilers: []string{"go", "go-cli"}},
			},
		},
		Program: *p,
		// 入口ごとの、求めるケース（plugins/language/spec/check.hozo「入口ごとの、求めるケース」）: 形を確かめるための、手で組んだもの
		Entries: []Entry{
			{Op: "browser.open", Normal: true,
				Sources: []EntrySource{
					{Exception: "server.Unauthorized", Kind: SourceExternal, Label: "server.page", Name: "server.page",
						Steps: []EntryStep{{Verb: StepThrows, Kind: StepOp, Name: "server.page", Exception: "server.Unauthorized"}}},
					{Exception: "browser.Stale", Kind: SourceArm, Label: "browser.open@browser.guarded.Shut", Name: "browser.open", Decorator: "browser.guarded",
						Cases: []string{"Shut"}, Steps: []EntryStep{
							{Via: []string{"store"}, Verb: StepNone, Kind: StepRead, Name: "store.first"},
							{Verb: StepIs, Kind: StepClassify, Name: "browser.Gate", Case: "Shut"}}},
					{Exception: "browser.Limited", Kind: SourceDecorator, Label: "browser.open@rate.limited", Name: "browser.open", Decorator: "rate.limited",
						Steps: []EntryStep{{Verb: StepThrows, Kind: StepDecorator, Name: "browser.open", Decorator: "rate.limited", Exception: "browser.Limited"}}},
					{Exception: "browser.Lost", Kind: SourceUnknown, Why: "出どころが、流れの中に、見つからない"},
				},
				Caught: []EntrySource{
					{Exception: "store.Missing", Kind: SourceLeaf, Label: "store.pick", Name: "store.pick", Why: "同じ出どころが、受ける文の外でも、呼ばれる"},
				}},
			{Op: "browser.sync", Blocked: "名前空間 store を出力する、基底 go の単位が、二つ以上ある"},
		},
		Ops: ViewedSignatures{
			"server.page": Viewed(Signature{Exceptions: []string{"server.Unauthorized"}},
				[]OpParam{{Name: "id", Type: Int(), Span: span("server.hozo", 51, 9, 51, 16)}}, nil),
			"server.findUser": Viewed(Must[Op](p.Lookup("server.findUser")).Signature,
				[]OpParam{{Name: "in", Type: Ref("browser.findUser$in"), Span: span("server.hozo", 47, 15, 47, 22)}},
				[]BoundPosition{{Path: []string{"in", "token"}, State: "db"}}),
			"server.notify": {},
			"server.record": Viewed(Must[Op](p.Lookup("server.record")).Signature,
				[]OpParam{{Name: "in", Type: Ref("server.User"), Span: span("server.hozo", 48, 100, 48, 115)}}, nil),
		},
	}
}

// yes は、真の、省略可能な真偽の項目の値。
func yes() *bool {
	v := true
	return &v
}
