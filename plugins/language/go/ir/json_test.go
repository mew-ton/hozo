package ir

import (
	"bytes"
	"reflect"
	"testing"
	"time"
)

// roundTrip は v を書き、同じ型の新しい値に読み、もう一度書く。
// 読んだ値が元と等しく（nil の列の規約で）、二度目のバイト列が一度目と同じことを確かめる。
func roundTrip(t *testing.T, v any) []byte {
	t.Helper()
	b, err := Marshal(v)
	if err != nil {
		t.Fatalf("marshal %T: %v", v, err)
	}
	got := reflect.New(reflect.TypeOf(v)).Interface()
	if err := Unmarshal(b, got); err != nil {
		t.Fatalf("unmarshal %T: %v\n%s", v, err, b)
	}
	gotV := reflect.ValueOf(got).Elem().Interface()
	if !sameValue(reflect.ValueOf(gotV), reflect.ValueOf(v)) {
		t.Errorf("%T: round trip differs\nwant %#v\ngot  %#v\njson %s", v, v, gotV, b)
	}
	b2, err := Marshal(gotV)
	if err != nil {
		t.Fatal(err)
	}
	if !bytes.Equal(b, b2) {
		t.Errorf("%T: second marshal differs\n1: %s\n2: %s", v, b, b2)
	}
	return b
}

// unionRoundTrip は union（インターフェースの型 I）の値を単独で書き、読み戻す。
func unionRoundTrip[I any](t *testing.T, v I, wantJSON string) {
	t.Helper()
	b, err := Marshal(v)
	if err != nil {
		t.Fatalf("marshal %T: %v", v, err)
	}
	if string(b) != wantJSON {
		t.Errorf("%T: json\nwant %s\ngot  %s", v, wantJSON, b)
	}
	var got I
	if err := Unmarshal(b, &got); err != nil {
		t.Fatalf("decode %T: %v", v, err)
	}
	if !sameValue(reflect.ValueOf(got), reflect.ValueOf(v)) {
		t.Errorf("%T: round trip differs\nwant %#v\ngot  %#v", v, v, got)
	}
}

// sameValue は、二つの値が、同じか。reflect.DeepEqual と違い、空の列と、ない列（nil）、空の写像と、ない写像を、同じとする
// （plugins/language/spec/ir-spec.hozo「JSON」: 空の列は、いつも [] で書く。読んだ側で、nil か空かは、決まっていない）。
func sameValue(a, b reflect.Value) bool {
	if a.IsValid() != b.IsValid() {
		return false
	}
	if !a.IsValid() {
		return true
	}
	if a.Type() != b.Type() {
		return false
	}
	switch a.Kind() {
	case reflect.Slice, reflect.Array:
		if a.Len() != b.Len() {
			return false
		}
		for i := 0; i < a.Len(); i++ {
			if !sameValue(a.Index(i), b.Index(i)) {
				return false
			}
		}
		return true
	case reflect.Map:
		if a.Len() != b.Len() {
			return false
		}
		for it := a.MapRange(); it.Next(); {
			other := b.MapIndex(it.Key())
			if !other.IsValid() || !sameValue(it.Value(), other) {
				return false
			}
		}
		return true
	case reflect.Interface, reflect.Pointer:
		if a.IsNil() || b.IsNil() {
			return a.IsNil() == b.IsNil()
		}
		return sameValue(a.Elem(), b.Elem())
	case reflect.Struct:
		for i := 0; i < a.NumField(); i++ {
			if !sameValue(a.Field(i), b.Field(i)) {
				return false
			}
		}
		return true
	}
	return reflect.DeepEqual(a.Interface(), b.Interface())
}

// decodeAs は、JSON の data を、union（インターフェースの型 I）の値として読む。
func decodeAs[I any](data []byte) (I, error) {
	var v I
	err := Unmarshal(data, &v)
	return v, err
}

func sp() Span { return span("a.hozo", 1, 2, 3, 4) }

const spJSON = `"span":{"file":"a.hozo","start":{"line":1,"col":2},"end":{"line":3,"col":4}}`

func TestRoundTripTypes(t *testing.T) {
	unionRoundTrip(t, String(), `{"kind":"core","name":"string"}`)
	unionRoundTrip(t, Boolean(), `{"kind":"core","name":"boolean"}`)
	unionRoundTrip(t, Int(), `{"kind":"core","name":"int"}`)
	unionRoundTrip(t, Float(), `{"kind":"core","name":"float"}`)
	unionRoundTrip(t, Datetime(), `{"kind":"core","name":"datetime"}`)
	unionRoundTrip(t, Duration(), `{"kind":"core","name":"duration"}`)
	unionRoundTrip(t, Ref("server.User"), `{"kind":"ref","target":"server.User"}`)
	unionRoundTrip(t, Optional(Int()), `{"kind":"optional","of":{"kind":"core","name":"int"}}`)
	unionRoundTrip(t, Array(Optional(Int())), `{"kind":"array","of":{"kind":"optional","of":{"kind":"core","name":"int"}}}`)
	unionRoundTrip(t, Case("s.C", []string{"B", "A"}, Ref("s.T")),
		`{"kind":"case","classify":"s.C","cases":["B","A"],"of":{"kind":"ref","target":"s.T"}}`)
	// cases は空でも [] で出す。
	unionRoundTrip(t, Case("s.C", nil, Int()), `{"kind":"case","classify":"s.C","cases":[],"of":{"kind":"core","name":"int"}}`)
	// never は Op.returns にだけ現れる（plugins/language/spec/ir-spec.hozo「型」）。
	unionRoundTrip(t, Never(), `{"kind":"never"}`)
	if !IsNever(Never()) || IsNever(Int()) || IsNever(nil) || Text(Never()) != "never" {
		t.Errorf("IsNever / String of never")
	}
	if !TypeEqual(Never(), Never()) || TypeEqual(Never(), Int()) {
		t.Errorf("TypeEqual of never")
	}
}

func TestRoundTripParamTypes(t *testing.T) {
	unionRoundTrip(t, ParamType(TypeParam{Types: []Type{Int(), Float()}}),
		`{"kind":"type","types":[{"kind":"core","name":"int"},{"kind":"core","name":"float"}]}`)
	unionRoundTrip(t, ParamType(AnyParam{Of: AnyState}), `{"kind":"any","of":"state"}`)
	// 分類のケースの絞り（plugins/language/spec/ir-spec.hozo「decorator」の CaseKind）: 絞りなし（case of any）、分類の名前、対象の型（never を含む）
	unionRoundTrip(t, ParamType(AnyParam{Of: AnyClassifyCase, Case: &CaseKind{}}), `{"kind":"any","of":"case","case":{}}`)
	unionRoundTrip(t, ParamType(AnyParam{Of: AnyClassifyCase, Case: &CaseKind{Classify: Opt("a.Actor")}}), `{"kind":"any","of":"case","case":{"classify":"a.Actor"}}`)
	unionRoundTrip(t, ParamType(AnyParam{Of: AnyClassifyCase, Case: &CaseKind{Subject: Never()}}), `{"kind":"any","of":"case","case":{"subject":{"kind":"never"}}}`)
	unionRoundTrip(t, ParamType(AnyParam{Of: AnyClassifyCase, Case: &CaseKind{Subject: Optional(Ref("a.Order"))}}),
		`{"kind":"any","of":"case","case":{"subject":{"kind":"optional","of":{"kind":"ref","target":"a.Order"}}}}`)
	unionRoundTrip(t, ParamType(AnyParam{Of: AnyEffect, On: &EffectOn{State: "db", Operation: OpDelete}}),
		`{"kind":"any","of":"effect","on":{"state":"db","operation":"delete"}}`)
}

func TestRoundTripLiterals(t *testing.T) {
	unionRoundTrip(t, Literal(StringLiteral{Value: "a\"b"}), `{"kind":"string","value":"a\"b"}`)
	unionRoundTrip(t, Literal(IntLiteral{Value: -9007199254740993}), `{"kind":"int","value":-9007199254740993}`)
	unionRoundTrip(t, Literal(FloatLiteral{Value: 2.5}), `{"kind":"float","value":2.5}`)
	unionRoundTrip(t, Literal(BooleanLiteral{Value: false}), `{"kind":"boolean","value":false}`)
	unionRoundTrip(t, Literal(DurationLiteral{Value: int64(5 * time.Minute)}), `{"kind":"duration","value":300000000000}`)
}

func TestRoundTripAtoms(t *testing.T) {
	unionRoundTrip(t, Atom(NameAtom{Path: []string{"query", "page"}, Span: sp()}),
		`{"kind":"name","path":["query","page"],`+spJSON+`}`)
	// 状態の参照（plugins/language/spec/ir-spec.hozo「配線」の Atom の state）。状態そのものなら path は []。
	unionRoundTrip(t, Atom(StateAtom{State: "browser.token", Span: sp()}),
		`{"kind":"state","state":"browser.token","path":[],`+spJSON+`}`)
	unionRoundTrip(t, Atom(StateAtom{State: "browser.session", Path: []string{"token"}, Span: sp()}),
		`{"kind":"state","state":"browser.session","path":["token"],`+spJSON+`}`)
	unionRoundTrip(t, Atom(LiteralAtom{Literal: IntLiteral{Value: 1}, Span: sp()}),
		`{"kind":"literal","literal":{"kind":"int","value":1},`+spJSON+`}`)
	unionRoundTrip(t, Atom(NoneAtom{Span: sp()}), `{"kind":"none",`+spJSON+`}`)
	unionRoundTrip(t, Atom(RecordAtom{Span: sp()}), `{"kind":"record","fields":[],`+spJSON+`}`)
	unionRoundTrip(t, Atom(RecordAtom{Fields: []RecordField{{Name: "item", Value: NameAtom{Path: []string{"item"}, Span: sp()}}}, Span: sp()}),
		`{"kind":"record","fields":[{"name":"item","value":{"kind":"name","path":["item"],`+spJSON+`}}],`+spJSON+`}`)
}

func TestRoundTripExprsAndStatements(t *testing.T) {
	call := Call{Callee: OpCallee{Op: "s.f"}, Args: []CallArg{{Param: "x", Value: NoneAtom{Span: sp()}}}, Bound: []BoundPosition{{Path: []string{"x", "y"}, State: "db"}}, Span: sp()}
	callJSON := `{"callee":{"kind":"op","op":"s.f"},"args":[{"param":"x","value":{"kind":"none",` + spJSON + `}}],"bound":[{"path":["x","y"],"state":"db"}],"decorators":[],` + spJSON + `}`
	match := Match{
		Subject:  ValueSubject{Atom: NameAtom{Path: []string{"u"}, Span: sp()}},
		Classify: "s.C",
		Arms: []MatchArm{
			{Cases: []string{"A", "B"}, Body: CallExpr{Call: call}, Span: sp()},
			{Cases: []string{"C"}, Else: true, Body: NoneBody{}, Span: sp()},
		},
		Span: sp(),
	}
	matchJSON := `{"subject":{"kind":"value","atom":{"kind":"name","path":["u"],` + spJSON + `}},"classify":"s.C","arms":[` +
		`{"cases":["A","B"],"else":false,"body":{"kind":"call","call":` + callJSON + `},"narrowed":[],` + spJSON + `},` +
		`{"cases":["C"],"else":true,"body":{"kind":"none"},"narrowed":[],` + spJSON + `}],` + spJSON + `}`

	unionRoundTrip(t, Expr(CallExpr{Call: call}), `{"kind":"call","call":`+callJSON+`}`)
	unionRoundTrip(t, Expr(MatchExpr{Match: match}), `{"kind":"match","match":`+matchJSON+`}`)
	unionRoundTrip(t, Expr(AtomExpr{Atom: NoneAtom{Span: sp()}}), `{"kind":"atom","atom":{"kind":"none",`+spJSON+`}}`)

	unionRoundTrip(t, ArmBody(CallExpr{Call: call}), `{"kind":"call","call":`+callJSON+`}`)
	unionRoundTrip(t, ArmBody(NoneBody{}), `{"kind":"none"}`)
	unionRoundTrip(t, ArmBody(AtomExpr{Atom: NameAtom{Path: []string{"session"}, Span: sp()}}),
		`{"kind":"atom","atom":{"kind":"name","path":["session"],`+spJSON+`}}`)
	unionRoundTrip(t, ArmBody(ThrowBody{Exception: "type.Unauthorized", Span: sp()}),
		`{"kind":"throw","exception":"type.Unauthorized","args":[],`+spJSON+`}`)
	// アームのブロック（plugins/language/spec/ir-spec.hozo「配線」の MatchArm の body kind "block"）: value は、値を返すアームのときだけ持つ
	unionRoundTrip(t, ArmBody(BlockBody{Statements: []Statement{CallStmt{Call: call, Span: sp()}}, Value: AtomExpr{Atom: NoneAtom{Span: sp()}}}),
		`{"kind":"block","statements":[{"kind":"call","call":`+callJSON+`,`+spJSON+`}],"value":{"kind":"atom","atom":{"kind":"none",`+spJSON+`}},"never":false}`)
	unionRoundTrip(t, ArmBody(BlockBody{Statements: []Statement{ThrowStmt{Throw: ThrowBody{Exception: "shop.Sold", Span: sp()}, Span: sp()}}, Never: true}),
		`{"kind":"block","statements":[{"kind":"throw","throw":{"kind":"throw","exception":"shop.Sold","args":[],`+spJSON+`},`+spJSON+`}],"never":true}`)
	// 引数を持つ throw（plugins/language/spec/ir-spec.hozo「配線」の MatchArm の body）
	unionRoundTrip(t, ArmBody(ThrowBody{Exception: "rate.LimitExceeded", Args: []CallArg{{Param: "wait", Value: NameAtom{Path: []string{"wait"}, Span: sp()}}}, Span: sp()}),
		`{"kind":"throw","exception":"rate.LimitExceeded","args":[{"param":"wait","value":{"kind":"name","path":["wait"],`+spJSON+`}}],`+spJSON+`}`)

	// union に入れる値（plugins/language/spec/ir-spec.hozo「配線」の ArmRef）: arm は、入れた位置だけが持つ（なければ、キーを出さない）
	into := &ArmRef{Union: "s.Pet", Arm: "D"}
	armJSON := `"arm":{"union":"s.Pet","arm":"D"}`
	atomJSON := `{"kind":"name","path":["d"],` + spJSON + `}`
	dog := NameAtom{Path: []string{"d"}, Span: sp()}
	unionRoundTrip(t, Statement(ValStmt{Name: "p", Type: Ref("s.Pet"), Expr: AtomExpr{Atom: dog}, Arm: into, Span: sp()}),
		`{"kind":"val","name":"p","type":{"kind":"ref","target":"s.Pet"},"expr":{"kind":"atom","atom":`+atomJSON+`},`+armJSON+`,"collected":false,`+spJSON+`}`)
	unionRoundTrip(t, Statement(AssignStmt{Name: "p", Expr: AtomExpr{Atom: dog}, Arm: into, Span: sp()}),
		`{"kind":"assign","name":"p","expr":{"kind":"atom","atom":`+atomJSON+`},`+armJSON+`,`+spJSON+`}`)
	unionRoundTrip(t, Statement(CollectStmt{Name: "ps", Expr: AtomExpr{Atom: dog}, Arm: into, Span: sp()}),
		`{"kind":"collect","name":"ps","expr":{"kind":"atom","atom":`+atomJSON+`},`+armJSON+`,`+spJSON+`}`)
	unionRoundTrip(t, Statement(ReturnStmt{Expr: AtomExpr{Atom: dog}, Arm: into, Span: sp()}),
		`{"kind":"return","expr":{"kind":"atom","atom":`+atomJSON+`},`+armJSON+`,`+spJSON+`}`)
	unionRoundTrip(t, Atom(RecordAtom{Fields: []RecordField{{Name: "pet", Value: dog, Arm: into}, {Name: "id", Value: dog}}, Span: sp()}),
		`{"kind":"record","fields":[{"name":"pet","value":`+atomJSON+`,`+armJSON+`},{"name":"id","value":`+atomJSON+`}],`+spJSON+`}`)
	if b := roundTrip(t, Call{Callee: OpCallee{Op: "s.f"}, Args: []CallArg{{Param: "pet", Value: dog, Arm: into}}, Span: sp()}); string(b) !=
		`{"callee":{"kind":"op","op":"s.f"},"args":[{"param":"pet","value":`+atomJSON+`,`+armJSON+`}],"bound":[],"decorators":[],`+spJSON+`}` {
		t.Errorf("arm を持つ引数: %s", b)
	}

	// 呼び出し先（plugins/language/spec/ir-spec.hozo「配線」の Callee）: op、read、効果（宣言と、直に呼ぶ組み込みの効果）
	unionRoundTrip(t, Callee(OpCallee{Op: "s.f"}), `{"kind":"op","op":"s.f"}`)
	unionRoundTrip(t, Callee(ReadCallee{Read: "s.userByEmail"}), `{"kind":"read","read":"s.userByEmail"}`)
	unionRoundTrip(t, Callee(EffectCallee{Effect: NamedEffect{Effect: "s.createOrder"}}),
		`{"kind":"effect","effect":{"kind":"named","effect":"s.createOrder"}}`)
	unionRoundTrip(t, Callee(EffectCallee{Effect: DirectEffect{State: "s.orders", Operation: OpPost}}),
		`{"kind":"effect","effect":{"kind":"direct","state":"s.orders","operation":"post"}}`)
	direct := Call{Callee: EffectCallee{Effect: DirectEffect{State: "s.orders", Operation: OpPost}},
		Args: []CallArg{{Param: DirectEffectParam, Value: NameAtom{Path: []string{"order"}, Span: sp()}}}, Span: sp()}
	if b := roundTrip(t, direct); string(b) != `{"callee":{"kind":"effect","effect":{"kind":"direct","state":"s.orders","operation":"post"}},`+
		`"args":[{"param":"value","value":{"kind":"name","path":["order"],`+spJSON+`}}],"bound":[],"decorators":[],`+spJSON+`}` {
		t.Errorf("direct effect call: %s", b)
	}
	if call.CalledOp() != "s.f" || direct.CalledOp() != "" || (Call{}).CalledOp() != "" {
		t.Errorf("CalledOp: %q %q", call.CalledOp(), direct.CalledOp())
	}
	// アームの中で絞り込まれた型（plugins/language/spec/ir-spec.hozo「配線」の Narrowing）。状態の分類での match だけが state を持つ。
	narrowed := MatchArm{Cases: []string{"A"}, Body: NoneBody{}, Narrowed: []Narrowing{{Type: Ref("s.T")}, {State: Opt("s.token"), Type: Int()}}, Span: sp()}
	if b := roundTrip(t, narrowed); string(b) != `{"cases":["A"],"else":false,"body":{"kind":"none"},"narrowed":[{"type":{"kind":"ref","target":"s.T"}},{"state":"s.token","type":{"kind":"core","name":"int"}}],`+spJSON+`}` {
		t.Errorf("narrowed arm: %s", b)
	}

	unionRoundTrip(t, Statement(ValStmt{Name: "x", Expr: AtomExpr{Atom: NoneAtom{Span: sp()}}, Span: sp()}),
		`{"kind":"val","name":"x","expr":{"kind":"atom","atom":{"kind":"none",`+spJSON+`}},"collected":false,`+spJSON+`}`)
	unionRoundTrip(t, Statement(ValStmt{Name: "xs", Type: ArrayType{Of: String()}, Collected: true, Span: sp()}),
		`{"kind":"val","name":"xs","type":{"kind":"array","of":{"kind":"core","name":"string"}},"collected":true,`+spJSON+`}`)
	unionRoundTrip(t, Statement(AssignStmt{Name: "x", Expr: AtomExpr{Atom: NoneAtom{Span: sp()}}, Span: sp()}),
		`{"kind":"assign","name":"x","expr":{"kind":"atom","atom":{"kind":"none",`+spJSON+`}},`+spJSON+`}`)
	unionRoundTrip(t, Statement(CollectStmt{Name: "xs", Expr: AtomExpr{Atom: NoneAtom{Span: sp()}}, Span: sp()}),
		`{"kind":"collect","name":"xs","expr":{"kind":"atom","atom":{"kind":"none",`+spJSON+`}},`+spJSON+`}`)
	unionRoundTrip(t, Statement(DisjointStmt{Arms: []Arm{{Block: true, Statements: []Statement{CallStmt{Call: call, Span: sp()}}, Span: sp()}, {Statements: []Statement{CallStmt{Call: call, Span: sp()}}, Span: sp()}}, Span: sp()}),
		`{"kind":"disjoint","arms":[{"block":true,"statements":[{"kind":"call","call":`+callJSON+`,`+spJSON+`}],`+spJSON+`},{"block":false,"statements":[{"kind":"call","call":`+callJSON+`,`+spJSON+`}],`+spJSON+`}],`+spJSON+`}`)
	unionRoundTrip(t, Statement(ForStmt{Var: "x", VarType: String(), Of: NameAtom{Path: []string{"xs"}, Span: sp()}, Body: []Statement{CallStmt{Call: call, Span: sp()}}, Disjoint: true, Span: sp()}),
		`{"kind":"for","var":"x","varType":{"kind":"core","name":"string"},"of":{"kind":"name","path":["xs"],`+spJSON+`},"body":[{"kind":"call","call":`+callJSON+`,`+spJSON+`}],"disjoint":true,`+spJSON+`}`)
	// 例外を受ける文と、catch のブロックの最後の throw（plugins/language/spec/ir-spec.hozo「配線」の Catch、Throw）
	unionRoundTrip(t, Statement(TryStmt{Body: []Statement{CallStmt{Call: call, Span: sp()}},
		Catch: Catch{Name: "e", Body: []Statement{ThrowStmt{Throw: ThrowBody{Caught: Opt("e"), Span: sp()}, Span: sp()}}, Never: true, Span: sp()}, Span: sp()}), `{"kind":"try","body":[{"kind":"call","call":`+callJSON+`,`+spJSON+`}],"catch":{"name":"e","body":[{"kind":"throw","throw":{"kind":"throw","exception":"","args":[],"caught":"e",`+spJSON+`},`+spJSON+`}],"never":true,`+spJSON+`},`+spJSON+`}`)
	unionRoundTrip(t, Statement(TryStmt{Catch: Catch{Name: "e", Span: sp()}, Span: sp()}),
		`{"kind":"try","body":[],"catch":{"name":"e","body":[],"never":false,`+spJSON+`},`+spJSON+`}`)
	unionRoundTrip(t, Statement(ThrowStmt{Throw: ThrowBody{Exception: "shop.Sold", Span: sp()}, Span: sp()}),
		`{"kind":"throw","throw":{"kind":"throw","exception":"shop.Sold","args":[],`+spJSON+`},`+spJSON+`}`)
	unionRoundTrip(t, MatchSubject(CaughtSubject{Name: "e"}), `{"kind":"caught","name":"e"}`)
	unionRoundTrip(t, Statement(ReturnStmt{Expr: CallExpr{Call: call}, Span: sp()}),
		`{"kind":"return","expr":{"kind":"call","call":`+callJSON+`},`+spJSON+`}`)
	unionRoundTrip(t, Statement(CallStmt{Call: call, Span: sp()}), `{"kind":"call","call":`+callJSON+`,`+spJSON+`}`)
	unionRoundTrip(t, Statement(MatchStmt{Match: match, Span: sp()}), `{"kind":"match","match":`+matchJSON+`,`+spJSON+`}`)

	// 空の配線。
	roundTrip(t, Wiring{})
	if b := roundTrip(t, Wiring{}); string(b) != `{"statements":[]}` {
		t.Errorf("empty wiring: %s", b)
	}
}
