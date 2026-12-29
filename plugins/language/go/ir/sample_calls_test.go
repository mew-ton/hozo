package ir

import "time"

// sampleServerCalls は sampleProgram の名前空間 server の、デコレータと op。
func sampleServerCalls() []Decl {
	const f = "server.hozo"
	return []Decl{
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
	}
}
