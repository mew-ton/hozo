package ir

import (
	"bytes"
	"encoding/json"
	"reflect"
	"strings"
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
	callJSON := `{"callee":{"kind":"op","op":"s.f"},"args":[{"param":"x","value":{"kind":"none",` + spJSON + `}}],"bound":[{"path":["x","y"],"state":"db"}],` + spJSON + `}`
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
		`{"callee":{"kind":"op","op":"s.f"},"args":[{"param":"pet","value":`+atomJSON+`,`+armJSON+`}],"bound":[],`+spJSON+`}` {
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
		`"args":[{"param":"value","value":{"kind":"name","path":["order"],`+spJSON+`}}],"bound":[],`+spJSON+`}` {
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

// plugins/language/spec/ir-spec.hozo「配線」の Match の subject の二つの形。状態を名前で書いた対象は、value の atom が state。
func TestRoundTripMatchSubjects(t *testing.T) {
	unionRoundTrip(t, MatchSubject(ValueSubject{Atom: NameAtom{Path: []string{"item"}, Span: sp()}}),
		`{"kind":"value","atom":{"kind":"name","path":["item"],`+spJSON+`}}`)
	stateAtomJSON := `{"kind":"state","state":"browser.token","path":[],` + spJSON + `}`
	unionRoundTrip(t, MatchSubject(ValueSubject{Atom: StateAtom{State: "browser.token", Span: sp()}}), `{"kind":"value","atom":`+stateAtomJSON+`}`)
	if _, err := decodeAs[MatchSubject]([]byte(`{"kind":"state","state":"browser.token"}`)); err == nil {
		t.Error("want error: subject kind \"state\" は 0.3 でなくなった")
	}
	unionRoundTrip(t, MatchSubject(ClassifyOwnedSubject{}), `{"kind":"classify"}`)

	arm := MatchArm{Cases: []string{CaseNone, CaseSome}, Body: NoneBody{}, Span: sp()}
	armJSON := `{"cases":["None","Some"],"else":false,"body":{"kind":"none"},"narrowed":[],` + spJSON + `}`
	// 標準の分類なら classify は "list" か "nullable"。
	b := roundTrip(t, Match{Subject: ValueSubject{Atom: StateAtom{State: "browser.token", Span: sp()}}, Classify: "nullable", Arms: []MatchArm{arm}, Span: sp()})
	if want := `{"subject":{"kind":"value","atom":` + stateAtomJSON + `},"classify":"nullable","arms":[` + armJSON + `],` + spJSON + `}`; string(b) != want {
		t.Errorf("match by nullable\nwant %s\ngot  %s", want, b)
	}
	b = roundTrip(t, Match{Subject: ClassifyOwnedSubject{}, Classify: "shop.Checkout", Arms: []MatchArm{arm}, Span: sp()})
	if want := `{"subject":{"kind":"classify"},"classify":"shop.Checkout","arms":[` + armJSON + `],` + spJSON + `}`; string(b) != want {
		t.Errorf("match by C\nwant %s\ngot  %s", want, b)
	}

	m := Match{Subject: ValueSubject{Atom: NoneAtom{Span: sp()}}}
	if m.SubjectAtom() == nil || m.Builtin() {
		t.Errorf("value match: SubjectAtom = %v, Builtin = %v", m.SubjectAtom(), m.Builtin())
	}
	if _, ok := m.SubjectState(); ok {
		t.Errorf("value match: SubjectState")
	}
	m = Match{Subject: ValueSubject{Atom: StateAtom{State: "s"}}, Classify: "list"}
	if s, ok := m.SubjectState(); m.SubjectAtom() == nil || !m.Builtin() || !ok || s != "s" {
		t.Errorf("state match: SubjectAtom = %v, Builtin = %v, SubjectState = %q %v", m.SubjectAtom(), m.Builtin(), s, ok)
	}
	// パスを持つ状態の参照は、状態そのものではない。
	m = Match{Subject: ValueSubject{Atom: StateAtom{State: "s", Path: []string{"f"}}}, Classify: "nullable"}
	if _, ok := m.SubjectState(); ok || !m.Builtin() {
		t.Errorf("state field match: SubjectState ok = %v, Builtin = %v", ok, m.Builtin())
	}
	m = Match{Subject: ClassifyOwnedSubject{}}
	if m.SubjectAtom() != nil || m.Builtin() {
		t.Errorf("classify match: SubjectAtom = %v, Builtin = %v", m.SubjectAtom(), m.Builtin())
	}
	if _, err := decodeAs[MatchSubject]([]byte(`{"kind":"name","path":["u"]}`)); err == nil {
		t.Error("want error: a bare Atom is not a MatchSubject")
	}
}

// plugins/language/spec/ir-spec.hozo「state / exception / effect」の EffectTarget と CaseSet。
func TestRoundTripEffectTargets(t *testing.T) {
	unionRoundTrip(t, EffectTarget(BuiltinTarget{State: "shop.carts", Operation: OpPost}),
		`{"kind":"builtin","state":"shop.carts","operation":"post"}`)
	unionRoundTrip(t, EffectTarget(TransitionTarget{Of: "shop.Checkout", From: Cases("Shopping"), To: Cases("Ordered")}),
		`{"kind":"transition","of":"shop.Checkout","from":{"kind":"cases","cases":["Shopping"]},"to":{"kind":"cases","cases":["Ordered"]}}`)
	unionRoundTrip(t, EffectTarget(TransitionTarget{Of: "shop.carts", From: AnyCase(), To: Cases("B", "A")}),
		`{"kind":"transition","of":"shop.carts","from":{"kind":"any"},"to":{"kind":"cases","cases":["B","A"]}}`)
	unionRoundTrip(t, EffectTarget(TransitionTarget{Of: "shop.carts", From: Cases("HasItems"), To: AnyCase()}),
		`{"kind":"transition","of":"shop.carts","from":{"kind":"cases","cases":["HasItems"]},"to":{"kind":"any"}}`)

	// params と throws と carried.calls は空でも [] で出す。writes は、値がなければキーごと省く（implicit effect fn は持たない。版 0.38）。
	// implicit は、偽でも出す。target は kind で分かれる。
	b := roundTrip(t, Effect{Name: "e", Span: sp(), Target: BuiltinTarget{State: "s", Operation: OpPut}})
	if want := `{"kind":"effect","name":"e","decorators":[],` + spJSON + `,"uses":[],"implicit":false,"params":[],"throws":[],"target":{"kind":"builtin","state":"s","operation":"put"},"carried":{"calls":[]}}`; string(b) != want {
		t.Errorf("effect\nwant %s\ngot  %s", want, b)
	}
	// throws（版 0.12）: 効果が投げうる例外の FQN の並び
	b = roundTrip(t, Effect{
		Name: "e", Span: sp(),
		Throws: []string{"s.Taken", "t.Full"},
		Target: TransitionTarget{Of: "C", From: Cases("A"), To: AnyCase()},
		Writes: []string{"s1", "s2"},
	})
	if want := `{"kind":"effect","name":"e","decorators":[],` + spJSON + `,"uses":[],"implicit":false,"params":[],"throws":["s.Taken","t.Full"],"target":{"kind":"transition","of":"C","from":{"kind":"cases","cases":["A"]},"to":{"kind":"any"}},"writes":["s1","s2"],"carried":{"calls":[]}}`; string(b) != want {
		t.Errorf("effect\nwant %s\ngot  %s", want, b)
	}
	// 行の遷移（版 0.9。plugins/language/spec/ir-spec.hozo「state / exception / effect」の RowTransition）: 書いていなければ row のキーごと省く（上の二つ）。
	// 後のケースが決まっていない形（`as else`）は、classify と to を、キーごと省く。前のケースは、行の引数の型が言う（版 0.16）
	b = roundTrip(t, Effect{
		Name: "e", Span: sp(),
		Params: []OpParam{{Name: "order", Type: Ref("s.Order"), Span: sp()}},
		Target: BuiltinTarget{State: "s", Operation: OpPut},
		Writes: []string{"s"},
		Row:    &RowTransition{Param: "order", Classify: Opt("s.Stage"), To: Opt("Shipped")},
	})
	if want := `{"kind":"effect","name":"e","decorators":[],` + spJSON + `,"uses":[],"implicit":false,"params":[{"name":"order","type":{"kind":"ref","target":"s.Order"},"decorators":[],` + spJSON +
		`}],"throws":[],"target":{"kind":"builtin","state":"s","operation":"put"},"writes":["s"],"row":{"param":"order","classify":"s.Stage","to":"Shipped"},"carried":{"calls":[]}}`; string(b) != want {
		t.Errorf("effect with row\nwant %s\ngot  %s", want, b)
	}
	if b := roundTrip(t, RowTransition{Param: "order"}); string(b) != `{"param":"order"}` {
		t.Errorf("row to else: %s", b)
	}

	var c CaseSet
	if err := Unmarshal([]byte(`{"kind":"any"}`), &c); err != nil || c != AnyCase() {
		t.Errorf("any: %v %+v", err, c)
	}
	if err := Unmarshal([]byte(`{"kind":"all"}`), &c); err == nil {
		t.Error("want error for unknown case set kind")
	}
	if err := Unmarshal([]byte(`{"kind":"cases","cases":["A","B"]}`), &c); err != nil || !reflect.DeepEqual(c, Cases("A", "B")) {
		t.Errorf("cases: %v %+v", err, c)
	}
	if names, any := CaseNames(Cases("A", "B")); any || !reflect.DeepEqual(names, []string{"A", "B"}) {
		t.Errorf("CaseNames(cases) = %v, %v", names, any)
	}
	if names, any := CaseNames(AnyCase()); !any || names != nil {
		t.Errorf("CaseNames(any) = %v, %v", names, any)
	}
	// 0.29 までの形（文字列 "any" と、ケース名の配列）は、読まない
	for _, old := range []string{`"any"`, `["A","B"]`, `{"any":true}`} {
		if err := Unmarshal([]byte(old), &c); err == nil {
			t.Errorf("want error for %s", old)
		}
	}
	if b, _ := Marshal(AnyCase()); string(b) != `{"kind":"any"}` {
		t.Errorf("any case set: %s", b)
	}
	if b, _ := Marshal(Cases("A", "B")); string(b) != `{"kind":"cases","cases":["A","B"]}` {
		t.Errorf("listed case set: %s", b)
	}
	if b, _ := Marshal(Cases()); string(b) != `{"kind":"cases","cases":[]}` {
		t.Errorf("empty case set: %s", b)
	}
	if _, err := decodeAs[EffectTarget]([]byte(`{"kind":"state","state":"s"}`)); err == nil {
		t.Error("want error for unknown effect target kind")
	}
}

// plugins/language/spec/ir-spec.hozo「classify」の subject の三つの形。
func TestRoundTripClassifySubjects(t *testing.T) {
	unionRoundTrip(t, ClassifySubject(TypeSubject{Type: Ref("server.Item")}),
		`{"kind":"type","type":{"kind":"ref","target":"server.Item"}}`)
	unionRoundTrip(t, ClassifySubject(StatesSubject{States: []string{"shop.carts", "shop.orders"}}),
		`{"kind":"states","states":["shop.carts","shop.orders"]}`)
	unionRoundTrip(t, ClassifySubject(StatesSubject{}), `{"kind":"states","states":[]}`)
	unionRoundTrip(t, ClassifySubject(ExceptionSubject{}), `{"kind":"exception"}`)
	unionRoundTrip(t, ClassifySubject(OpSubject{Op: "store.findUser", Type: Optional(Ref("type.User"))}),
		`{"kind":"op","op":"store.findUser","type":{"kind":"optional","of":{"kind":"ref","target":"type.User"}}}`)
	oc := &Classify{Subject: OpSubject{Op: "store.findUser", Type: Optional(Ref("type.User"))}, Cases: []ClassifyCase{{Name: "Registered"}}}
	if op, ok := oc.SubjectOp(); !ok || op != "store.findUser" || !TypeEqual(oc.SubjectType(), Optional(Ref("type.User"))) {
		t.Errorf("SubjectOp = %q %v, SubjectType = %v", op, ok, oc.SubjectType())
	}
	if _, ok := oc.SubjectStates(); ok {
		t.Error("SubjectStates of an op classify")
	}
	if oc.Case("Registered") == nil || oc.Case("X") != nil {
		t.Error("Classify.Case")
	}
	// ケースの `対象 as T`（plugins/language/spec/ir-spec.hozo「classify」の CaseTyping）。as は空でも [] で出す。
	cs := ClassifyCase{Name: "Registered", As: []CaseTyping{{Type: Ref("type.User"), By: NarrowPresence, Span: sp()}}, Span: sp()}
	if b := roundTrip(t, cs); string(b) != `{"name":"Registered","decorators":[],"as":[{"type":{"kind":"ref","target":"type.User"},"by":"presence",`+spJSON+`}],`+spJSON+`}` {
		t.Errorf("case with as: %s", b)
	}
	if b := roundTrip(t, ClassifyCase{Name: "A", Span: sp()}); string(b) != `{"name":"A","decorators":[],"as":[],`+spJSON+`}` {
		t.Errorf("case without as: %s", b)
	}
	if b := roundTrip(t, CaseTyping{State: Opt("s.token"), Type: Int(), By: NarrowPredicate, Span: sp()}); string(b) != `{"state":"s.token","type":{"kind":"core","name":"int"},"by":"predicate",`+spJSON+`}` {
		t.Errorf("case typing with state: %s", b)
	}
	// 残りのケース `対象 as else`（版 0.7）: by は else、type は、そのケースでの対象の型。IsElse / ElseCase で引ける
	rest := ClassifyCase{Name: "Unregistered", As: []CaseTyping{{Type: Optional(Ref("type.User")), By: NarrowElse, Span: sp()}}, Span: sp()}
	if b := roundTrip(t, rest); string(b) != `{"name":"Unregistered","decorators":[],"as":[{"type":{"kind":"optional","of":{"kind":"ref","target":"type.User"}},"by":"else",`+spJSON+`}],`+spJSON+`}` {
		t.Errorf("else case: %s", b)
	}
	// ない側のケース `対象 as none`（版 0.9）: by は none、type は対象の型のまま。分類は、その名前を absent に持つ（なければ、キーごと省く）
	gone := ClassifyCase{Name: "Absent", As: []CaseTyping{{Type: Optional(Ref("type.User")), By: NarrowNone, Span: sp()}}, Span: sp()}
	if b := roundTrip(t, gone); string(b) != `{"name":"Absent","decorators":[],"as":[{"type":{"kind":"optional","of":{"kind":"ref","target":"type.User"}},"by":"none",`+spJSON+`}],`+spJSON+`}` {
		t.Errorf("none case: %s", b)
	}
	if gone.IsElse() {
		t.Error("IsElse: as none のケースは、残りのケースではない")
	}
	withAbsent := roundTrip(t, Classify{Name: "c", Span: sp(), Subject: TypeSubject{Type: Optional(Ref("type.User"))}, Cases: []ClassifyCase{gone}, DecidedBy: DecidedPredicate, Absent: Opt("Absent")})
	if !strings.HasSuffix(string(withAbsent), `"decidedBy":"predicate","absent":"Absent"}`) {
		t.Errorf("classify with absent: %s", withAbsent)
	}
	if b := roundTrip(t, Classify{Name: "c", Span: sp(), Subject: TypeSubject{Type: Int()}, DecidedBy: DecidedPredicate}); strings.Contains(string(b), "absent") {
		t.Errorf("classify without absent: %s", b)
	}
	if !rest.IsElse() || cs.IsElse() {
		t.Errorf("IsElse: 残りのケース = %v、型を書いたケース = %v", rest.IsElse(), cs.IsElse())
	}
	oc.Cases = []ClassifyCase{cs, rest}
	if got := oc.ElseCase(); got == nil || got.Name != "Unregistered" {
		t.Errorf("ElseCase = %+v", got)
	}
	if (&Classify{Cases: []ClassifyCase{cs}}).ElseCase() != nil {
		t.Error("ElseCase of a classify without an else case")
	}

	c := &Classify{Subject: TypeSubject{Type: Int()}}
	if c.SubjectType() == nil {
		t.Error("SubjectType of a value classify")
	}
	if _, ok := c.SubjectStates(); ok {
		t.Error("SubjectStates of a value classify")
	}
	if _, ok := c.SubjectOp(); ok {
		t.Error("SubjectOp of a value classify")
	}
	c = &Classify{Subject: StatesSubject{States: []string{"a.s"}}}
	if c.SubjectType() != nil {
		t.Error("SubjectType of a state classify")
	}
	if states, ok := c.SubjectStates(); !ok || !reflect.DeepEqual(states, []string{"a.s"}) {
		t.Errorf("SubjectStates = %v, %v", states, ok)
	}
	if (&Classify{}).SubjectType() != nil {
		t.Error("SubjectType of an unresolved classify")
	}
	if _, err := decodeAs[ClassifySubject]([]byte(`{"kind":"ref","target":"server.Item"}`)); err == nil {
		t.Error("want error: a bare Type is not a ClassifySubject")
	}
}

func TestStateShapes(t *testing.T) {
	for shape, want := range map[StateShape]bool{StateList: true, StateNullable: true, StateSingle: false} {
		if HasBuiltinClassify(shape) != want {
			t.Errorf("%s.HasBuiltinClassify() = %v, want %v", shape, !want, want)
		}
	}
	// 標準の分類のケース名は、形ごとに違う（plugins/language/spec/check.hozo「標準の分類」）。single は、組み込みの分類を持たない
	for shape, want := range map[StateShape][]string{StateList: {"Empty", "HasItems"}, StateNullable: {"None", "Some"}, StateSingle: nil} {
		if got := BuiltinCases(shape); !reflect.DeepEqual(got, want) {
			t.Errorf("%s.BuiltinCases() = %v, want %v", shape, got, want)
		}
		if got := StandardCases(Text(shape)); !reflect.DeepEqual(got, want) {
			t.Errorf("StandardCases(%q) = %v, want %v", shape, got, want)
		}
	}
	b := roundTrip(t, State{Name: "token", Span: sp(), Type: Optional(Ref("Token")), Shape: StateNullable, Element: Ref("Token")})
	if want := `{"kind":"state","name":"token","decorators":[],` + spJSON + `,"uses":[],"type":{"kind":"optional","of":{"kind":"ref","target":"Token"}},"shape":"nullable","element":{"kind":"ref","target":"Token"}}`; string(b) != want {
		t.Errorf("state\nwant %s\ngot  %s", want, b)
	}
	// 形は型の最も外側から決まる（plugins/language/spec/check.hozo「状態の形」の表）。
	shapes := []struct {
		t     Type
		shape StateShape
		elem  Type
	}{
		{Array(Ref("U")), StateList, Ref("U")},
		{Optional(Ref("U")), StateNullable, Ref("U")},
		{Ref("U"), StateSingle, Ref("U")},
		{Optional(Array(Ref("U"))), StateNullable, Array(Ref("U"))},
		{Array(Optional(Ref("U"))), StateList, Optional(Ref("U"))},
	}
	for _, tt := range shapes {
		shape, elem := ShapeOf(tt.t)
		if shape != tt.shape || !TypeEqual(elem, tt.elem) {
			t.Errorf("ShapeOf(%s) = %s, %s; want %s, %s", tt.t, shape, elem, tt.shape, tt.elem)
		}
	}
	if !IsStandardClassify("list") || !IsStandardClassify("nullable") || IsStandardClassify("single") || IsStandardClassify("a.C") {
		t.Error("IsStandardClassify")
	}
}

// TestCaseKindMatches は、分類のケースの絞りの当たり方（plugins/language/spec/types.hozo「デコレータの引数」）: 絞りなしは、どの分類でも。
// 分類の名前は、その分類。対象の型は、値の分類で、対象の型が、等しいもの（op や状態の分類には、当たらない）。
func TestCaseKindMatches(t *testing.T) {
	value := &Classify{Name: "a.Size", Subject: TypeSubject{Type: Ref("a.Order")}}
	optional := &Classify{Name: "a.Known", Subject: TypeSubject{Type: Optional(Ref("a.Order"))}}
	never := &Classify{Name: "a.Actor", Subject: TypeSubject{Type: Never()}, DecidedBy: DecidedNone}
	ofOp := &Classify{Name: "a.Arrival", Subject: OpSubject{Op: "a.find", Type: Ref("a.Order")}}
	ofState := &Classify{Name: "a.Load", Subject: StatesSubject{States: []string{"a.rows"}}}
	all := []*Classify{value, optional, never, ofOp, ofState}
	for _, tt := range []struct {
		name string
		kind CaseKind
		want []*Classify
	}{
		{"case of any", CaseKind{}, all},
		{"case of Size", CaseKind{Classify: Opt("a.Size")}, []*Classify{value}},
		{"case of Order", CaseKind{Subject: Ref("a.Order")}, []*Classify{value}},
		// 省略可能な型の絞りは、仕様には書けない（決定 LANG_ADR281）。IR の上では、等しい型に当たる
		{"対象が Order? の絞り", CaseKind{Subject: Optional(Ref("a.Order"))}, []*Classify{optional}},
		{"case of never", CaseKind{Subject: Never()}, []*Classify{never}},
	} {
		for _, c := range all {
			want := false
			for _, w := range tt.want {
				want = want || w == c
			}
			if got := tt.kind.Matches(c); got != want {
				t.Errorf("%s が %s に当たるか = %v, want %v", tt.name, c.Name, got, want)
			}
		}
	}
	if (CaseKind{}).Matches(nil) {
		t.Error("分類のないケースに当たった")
	}
}

func TestRoundTripArgValues(t *testing.T) {
	unionRoundTrip(t, ArgValue(LiteralValue{Literal: BooleanLiteral{Value: true}}), `{"kind":"literal","literal":{"kind":"boolean","value":true}}`)
	unionRoundTrip(t, ArgValue(RefValue{Target: "$param:to"}), `{"kind":"ref","target":"$param:to"}`)
	unionRoundTrip(t, ArgValue(RefsValue{Targets: []string{"a.X", "a.Y"}}), `{"kind":"refs","targets":["a.X","a.Y"]}`)
	unionRoundTrip(t, ArgValue(CaseValue{Classify: "a.Actor", Case: "Customer"}), `{"kind":"case","classify":"a.Actor","case":"Customer"}`)
	unionRoundTrip(t, ArgValue(VariantValue{Union: "s.Page", Arm: "Ready"}), `{"kind":"variant","union":"s.Page","arm":"Ready"}`)
	unionRoundTrip(t, ArgValue(ListValue{}), `{"kind":"list","items":[]}`)
	unionRoundTrip(t, ArgValue(ListValue{Items: []ArgValue{RefValue{Target: "a"}, ListValue{Items: []ArgValue{LiteralValue{Literal: IntLiteral{Value: 1}}}}}}),
		`{"kind":"list","items":[{"kind":"ref","target":"a"},{"kind":"list","items":[{"kind":"literal","literal":{"kind":"int","value":1}}]}]}`)
}

func TestRoundTripDecls(t *testing.T) {
	// サンプルの Program のすべての宣言を、単独でも往復させる。
	p := sampleProgram()
	kinds := map[string]bool{}
	for _, ns := range p.Namespaces {
		for _, d := range ns.Decls {
			kinds[KindOf(d)] = true
			b, err := Marshal(d)
			if err != nil {
				t.Fatal(err)
			}
			if !bytes.HasPrefix(b, []byte(`{"kind":"`+KindOf(d)+`"`)) {
				t.Errorf("%s: kind must come first: %.60s", Base(d).Name, b)
			}
			got, err := decodeAs[Decl](b)
			if err != nil {
				t.Fatalf("%s: %v", Base(d).Name, err)
			}
			if !sameValue(reflect.ValueOf(got), reflect.ValueOf(d)) {
				t.Errorf("%s: round trip differs\nwant %#v\ngot  %#v", Base(d).Name, d, got)
			}
			// 具体型への直接の読み込みも効く。
			roundTrip(t, d)
		}
	}
	for _, k := range []string{"model", "scalar", "union", "state", "exception", "effect", "classify", "decorator", "op"} {
		if !kinds[k] {
			t.Errorf("sample program lacks a %q decl", k)
		}
	}
}

func TestRoundTripProgramAndView(t *testing.T) {
	roundTrip(t, *sampleProgram())
	roundTrip(t, *sampleView())
	roundTrip(t, Doc{})
	roundTrip(t, Signature{})
	roundTrip(t, ViewedSignature{})
	roundTrip(t, Application{Decorator: "d", Span: sp()})
	roundTrip(t, Bind{Namespace: "a", State: "s", Target: BindTarget{Namespace: "b", Deep: true}, Span: sp()})
}

func TestEmptyProgramJSON(t *testing.T) {
	b, err := Marshal(Program{Version: Version})
	if err != nil {
		t.Fatal(err)
	}
	want := `{"version":"0.43","namespaces":[],"binds":[],"projects":[],"vocabularyOwners":[]}`
	if string(b) != want {
		t.Errorf("want %s\ngot  %s", want, b)
	}
	b, err = Marshal(View{Version: Version, Program: Program{Version: Version}})
	if err != nil {
		t.Fatal(err)
	}
	want = `{"version":"0.43","viewer":"","config":{"index":0,"language":"","base":"","out":"","dir":"","transpilers":[],"options":{},"seams":{},"languageOptions":{}},"files":[],"namespaces":{},"program":{"version":"0.43","namespaces":[],"binds":[],"projects":[],"vocabularyOwners":[]},"entries":[],"ops":{}}`
	if string(b) != want {
		t.Errorf("want %s\ngot  %s", want, b)
	}
}

func TestEmptySlicesAndOptionals(t *testing.T) {
	b, err := Marshal(&Op{Name: "f", Span: sp()})
	if err != nil {
		t.Fatal(err)
	}
	want := `{"kind":"op","name":"f","decorators":[],` + spJSON + `,"uses":[],"exported":false,"implicit":false,"params":[],"effects":[],"reads":[],"calls":[],"carried":{"reads":[],"effects":[],"calls":[]},"throws":[],` +
		`"inferred":{"effects":[],"reads":[]},"own":{"exceptions":[],"effects":[],"relations":[],"successEffects":[],"reads":[],"pure":false},` +
		`"signature":{"exceptions":[],"effects":[],"relations":[],"successEffects":[],"reads":[],"pure":false}}`
	if string(b) != want {
		t.Errorf("want %s\ngot  %s", want, b)
	}
	// 省略可能なフィールドは、値がなければキーごと省く。
	b, _ = Marshal(&Model{Name: "m", Span: sp()})
	for _, key := range []string{"description", "extends", "synthesizedFrom", "null"} {
		if strings.Contains(string(b), key) {
			t.Errorf("model without %s must not mention it: %s", key, b)
		}
	}
	// 継承した model の記録は、空の列も [] で出す。
	b, _ = Marshal(&Model{Name: "m", Span: sp(), Extends: &ModelExtends{Base: "b"}})
	if !strings.Contains(string(b), `"extends":{"base":"b","removed":[],"overridden":[]}`) {
		t.Errorf("model with extends: %s", b)
	}
	b, _ = Marshal(Field{Name: "f", Type: Int(), Span: sp()})
	if strings.Contains(string(b), "default") || strings.Contains(string(b), "description") {
		t.Errorf("field: %s", b)
	}
	b, _ = Marshal(&Exception{Name: "e", Span: sp()})
	if !strings.Contains(string(b), `"params":[]`) || strings.Contains(string(b), "value") {
		t.Errorf("exception without params: %s", b)
	}
	b, _ = Marshal(&Effect{Name: "e", Span: sp()})
	if !strings.Contains(string(b), `"params":[]`) {
		t.Errorf("effect without params: %s", b)
	}
	b, _ = Marshal(&Read{Name: "r", Span: sp(), Returns: Optional(Ref("s.User")), State: strp("s.users")})
	if !strings.Contains(string(b), `"kind":"read"`) || !strings.Contains(string(b), `"params":[]`) ||
		!strings.Contains(string(b), `"returns":{"kind":"optional","of":{"kind":"ref","target":"s.User"}}`) || !strings.Contains(string(b), `"state":"s.users"`) {
		t.Errorf("read: %s", b)
	}
	b, _ = Marshal(&Decorator{Name: "d", Span: sp(), Repeatable: true})
	if !strings.Contains(string(b), `"repeatable":true`) || !strings.Contains(string(b), `"entry":false,"hint":false`) || !strings.Contains(string(b), `"outerThrows":[]`) {
		t.Errorf("repeatable decorator: %s", b)
	}
	b, _ = Marshal(Application{Decorator: "d", Span: sp()})
	if strings.Contains(string(b), "via") {
		t.Errorf("application without via: %s", b)
	}
	b, _ = Marshal(CatchesClause{Mode: Recovers})
	if string(b) != `{"exceptions":[],"mode":"recovers"}` {
		t.Errorf("catches: %s", b)
	}
}

// TestNoNull は、IR の JSON が null を出さないこと（plugins/language/spec/ir-spec.hozo「JSON」、決定 LANG_ADR80）: void の returns も、葉の body も、キーごと省く。
func TestNoNull(t *testing.T) {
	b, err := Marshal(sampleView())
	if err != nil {
		t.Fatal(err)
	}
	// 値としての null だけを数える（"nullable" の中の null は数えない）。
	if n := strings.Count(string(b), ":null"); n != 0 {
		t.Errorf("found %d nulls, want none", n)
	}
}

func TestOpsKeysSorted(t *testing.T) {
	v := &View{Ops: ViewedSignatures{"z.op": {}, "a.op": {}, "m.op": {}, "a.aa": {}}}
	b, err := Marshal(v)
	if err != nil {
		t.Fatal(err)
	}
	s := string(b)
	order := []string{`"a.aa"`, `"a.op"`, `"m.op"`, `"z.op"`}
	last := -1
	for _, k := range order {
		i := strings.Index(s, k)
		if i < 0 || i < last {
			t.Fatalf("keys not in lexicographic order: %s", b)
		}
		last = i
	}
	// 何度書いても同じ。
	for i := 0; i < 20; i++ {
		b2, _ := Marshal(v)
		if !bytes.Equal(b, b2) {
			t.Fatal("non-deterministic output")
		}
	}
}

func TestNamespacesKeysSorted(t *testing.T) {
	v := &View{Program: *(&Program{}), Namespaces: map[string][]NamespaceConfig{
		"z": {{Language: "go", Out: "gen", Dir: "gen/z"}}, "a.b": {{Language: "go", Out: "gen", Dir: "gen/a/b"}},
		"a": {{Language: "go", Out: "gen", Dir: "gen/a"}, {Language: "go", Out: "cmd", Dir: "cmd", Transpilers: []string{"t"}}},
	}}
	b, err := Marshal(v)
	if err != nil {
		t.Fatal(err)
	}
	s := string(b)
	i := strings.Index(s, `"namespaces":{`)
	if i < 0 {
		t.Fatalf("no namespaces: %s", b)
	}
	last := i
	for _, k := range []string{`"a":[`, `"a.b":[`, `"z":[`} {
		j := strings.Index(s, k)
		if j < 0 || j < last {
			t.Fatalf("namespaces keys not in lexicographic order: %s", b)
		}
		last = j
	}
	if !strings.Contains(s, `"a":[{"index":0,"language":"go","base":"","out":"gen","dir":"gen/a","transpilers":[],"options":{},"seams":{},"languageOptions":{}},{"index":0,"language":"go","base":"","out":"cmd","dir":"cmd","transpilers":["t"],"options":{},"seams":{},"languageOptions":{}}]`) {
		t.Errorf("namespace config shape: %s", b)
	}
	var back View
	if err := Unmarshal(b, &back); err != nil {
		t.Fatal(err)
	}
	if len(back.Namespaces) != 3 || len(back.Namespaces["a"]) != 2 || back.Namespaces["a.b"][0].Dir != "gen/a/b" || back.Namespaces["a"][1].Transpilers[0] != "t" {
		t.Errorf("namespaces not read back: %+v", back.Namespaces)
	}
}

func TestRelationAndMatchArm(t *testing.T) {
	// アームのケースは、いつもケース名の列（plugins/language/spec/ir-spec.hozo「配線」の MatchArm）。なくても []。0.7 までの "default" は読めない
	b0, _ := Marshal(MatchArm{Else: true, Body: NoneBody{}, Span: sp()})
	if want := `{"cases":[],"else":true,"body":{"kind":"none"},"narrowed":[],` + spJSON + `}`; string(b0) != want {
		t.Errorf("受けるケースのない else のアーム\nwant %s\ngot  %s", want, b0)
	}
	var arm MatchArm
	if err := Unmarshal([]byte(`{"cases":"default","body":{"kind":"none"},"narrowed":[],`+spJSON+`}`), &arm); err == nil {
		t.Error(`want error: cases の "default" は 0.8 でなくなった`)
	}
	if err := Unmarshal([]byte(`{"cases":["A"],"else":true,"body":{"kind":"none"},"narrowed":[],`+spJSON+`}`), &arm); err != nil || !arm.Else || !reflect.DeepEqual(arm.Cases, []string{"A"}) {
		t.Errorf("else のアーム: %v %+v", err, arm)
	}
	// Relation は kind だけ（plugins/language/spec/ir-spec.hozo「decorator」）。目的語は常にその op のすべての効果。
	b, _ := Marshal(Relation{Kind: Keeps})
	if string(b) != `{"kind":"keeps"}` {
		t.Errorf("relation: %s", b)
	}
	var r Relation
	if err := Unmarshal([]byte(`{"kind":"prevents"}`), &r); err != nil || r.Kind != Prevents {
		t.Errorf("prevents: %v %+v", err, r)
	}
}

func TestUnmarshalErrors(t *testing.T) {
	if _, err := decodeAs[Type]([]byte(`{"name":"string"}`)); err == nil {
		t.Error("want error for missing kind")
	}
	if _, err := decodeAs[Type]([]byte(`{"kind":"tuple"}`)); err == nil {
		t.Error("want error for unknown kind")
	}
	if _, err := decodeAs[Decl]([]byte(`{"kind":"model","name":"m","fields":[{"name":"f","type":{"kind":"nope"}}]}`)); err == nil {
		t.Error("want error for nested unknown kind")
	}
	var p Program
	if err := Unmarshal([]byte(`[]`), &p); err == nil {
		t.Error("want error for non-object")
	}
}

// 省略可能な項目（Op の returns、body）は、null でも、キーがなくても、「ない」。知らないキーは、無視する。省略可能でない項目の
// キーがない JSON は、読めない（plugins/language/spec/language.hozo の language.contracts.Base.JSON）。
func TestUnmarshalNullAndMissing(t *testing.T) {
	full, err := Marshal(Op{Name: "f"})
	if err != nil {
		t.Fatal(err)
	}
	if strings.Contains(string(full), `"returns"`) || strings.Contains(string(full), `"body"`) {
		t.Fatalf("値のない省略可能な項目を書いた: %s", full)
	}
	for _, in := range []string{string(full), strings.Replace(string(full), `{`, `{"returns":null,"body":null,"unknownKey":1,`, 1)} {
		var op Op
		if err := Unmarshal([]byte(in), &op); err != nil {
			t.Fatalf("%v（入力 %s）", err, in)
		}
		if op.Name != "f" || op.Returns != nil || op.Body != nil || len(op.Params) != 0 {
			t.Errorf("want name f, nil returns/body, empty params: %+v", op)
		}
	}
	var op Op
	if err := Unmarshal([]byte(`{"kind":"op","name":"f","returns":null,"body":null}`), &op); err == nil {
		t.Error("省略可能でない項目（decorators、params など）のキーがない Op を、読めてしまった")
	}
	var m Model
	if err := Unmarshal([]byte(`{"kind":"model","name":"m","fields":[],"unknownKey":1}`), &m); err == nil {
		t.Error("省略可能でない項目（decorators、span）のキーがない Model を、読めてしまった")
	}
	model, err := Marshal(Model{Name: "m"})
	if err != nil {
		t.Fatal(err)
	}
	if err := Unmarshal(model, &m); err != nil || m.Name != "m" || len(m.Fields) != 0 {
		t.Errorf("読んだ値 = %+v, %v（入力 %s）", m, err, model)
	}
}

// kindJSON は、値 v を JSON にしたときの、印 kind。
func kindJSON(t *testing.T, v any) string {
	t.Helper()
	b, err := Marshal(v)
	if err != nil {
		t.Fatalf("marshal %T: %v", v, err)
	}
	var obj struct {
		Kind string `json:"kind"`
	}
	if err := json.Unmarshal(b, &obj); err != nil {
		t.Fatalf("%T: %v\n%s", v, err, b)
	}
	return obj.Kind
}

// TestKinds は、union のアームの値を JSON にしたときの、印 kind（plugins/language/spec/ir.hozo の、決まった値の項目）。
func TestKinds(t *testing.T) {
	cases := map[string]any{
		"core": CoreType{}, "ref": RefType{}, "optional": OptionalType{}, "array": ArrayType{}, "case": CaseType{}, "never": NeverType{},
		"throw": ThrowBody{}, "block": BlockBody{},
		"type": TypeParam{}, "any": AnyParam{},
		"val": ValStmt{}, "assign": AssignStmt{}, "collect": CollectStmt{}, "disjoint": DisjointStmt{}, "for": ForStmt{}, "return": ReturnStmt{},
		"try": TryStmt{}, "caught": CaughtSubject{},
		"atom": AtomExpr{},
		"name": NameAtom{}, "literal": LiteralAtom{}, "none": NoneAtom{},
		"string": StringLiteral{}, "int": IntLiteral{}, "float": FloatLiteral{}, "boolean": BooleanLiteral{}, "duration": DurationLiteral{},
		"refs": RefsValue{}, "variant": VariantValue{}, "list": ListValue{},
		"builtin": BuiltinTarget{}, "transition": TransitionTarget{}, "states": StatesSubject{}, "value": ValueSubject{},
		"model": Model{}, "scalar": Scalar{}, "union": Union{}, "state": State{}, "exception": Exception{}, "effect": Effect{}, "read": Read{}, "classify": Classify{}, "decorator": Decorator{}, "op": Op{},
		"ambient": Ambient{}, "coalesce": CoalesceAtom{},
	}
	// 同じ印を、別の union のアームが持つもの（並びのリテラルと ListValue、ambient の参照と宣言、受けた例外の値と CaughtSubject）
	for want, v := range map[string]any{"list": ListAtom{}, "ambient": AmbientAtom{}, "caught": CaughtAtom{}} {
		if kindJSON(t, v) != want {
			t.Errorf("%T の kind = %q, want %q", v, kindJSON(t, v), want)
		}
	}
	for want, v := range cases {
		if kindJSON(t, v) != want {
			t.Errorf("%T の kind = %q, want %q", v, kindJSON(t, v), want)
		}
	}
	for _, v := range []any{CallStmt{}, CallExpr{}, RecordAtom{}, LiteralValue{}, RefValue{}, MatchStmt{}, MatchExpr{}, NoneBody{},
		TypeSubject{}, OpSubject{}, StateAtom{}, ClassifyOwnedSubject{}} {
		switch v.(type) {
		case TypeSubject:
			if kindJSON(t, v) != "type" {
				t.Errorf("%T: %q", v, kindJSON(t, v))
			}
		case OpSubject:
			if kindJSON(t, v) != "op" {
				t.Errorf("%T: %q", v, kindJSON(t, v))
			}
		case StateAtom:
			if kindJSON(t, v) != "state" {
				t.Errorf("%T: %q", v, kindJSON(t, v))
			}
		case ClassifyOwnedSubject:
			if kindJSON(t, v) != "classify" {
				t.Errorf("%T: %q", v, kindJSON(t, v))
			}
		case CallStmt, CallExpr:
			if kindJSON(t, v) != "call" {
				t.Errorf("%T: %q", v, kindJSON(t, v))
			}
		case MatchStmt, MatchExpr:
			if kindJSON(t, v) != "match" {
				t.Errorf("%T: %q", v, kindJSON(t, v))
			}
		case RecordAtom:
			if kindJSON(t, v) != "record" {
				t.Errorf("%T: %q", v, kindJSON(t, v))
			}
		case LiteralValue:
			if kindJSON(t, v) != "literal" {
				t.Errorf("%T: %q", v, kindJSON(t, v))
			}
		case RefValue:
			if kindJSON(t, v) != "ref" {
				t.Errorf("%T: %q", v, kindJSON(t, v))
			}
		case NoneBody:
			if kindJSON(t, v) != "none" {
				t.Errorf("%T: %q", v, kindJSON(t, v))
			}
		}
	}
}

// TestNamespaceConfigJSON は NamespaceConfig の JSON（plugins/language/spec/ir-spec.hozo「その名前空間から見た IR」）: 項目の並び、options と seams の
// キーの辞書順（入れ子のテーブルも）、なければ {}。
func TestNamespaceConfigJSON(t *testing.T) {
	c := NamespaceConfig{Index: 5, Language: "go", Base: "go", Out: "gen/server", Dir: "gen/server/admin",
		Transpilers:     []string{"go", "go-http"},
		Options:         TranspilerOptions{"go-http": {"validate": true, "limits": map[string]any{"b": int64(2), "a": 1.5}}, "go": {}},
		Seams:           map[string]string{"trace.span": "go-trace", "rate.limited": "go-ratelimit"},
		LanguageOptions: TranspilerOptions{"go-http": {"fills": []any{"validate"}}}}
	b, err := Marshal(c)
	if err != nil {
		t.Fatal(err)
	}
	want := `{"index":5,"language":"go","base":"go","out":"gen/server","dir":"gen/server/admin","transpilers":["go","go-http"],` +
		`"options":{"go":{},"go-http":{"limits":{"a":1.5,"b":2},"validate":true}},"seams":{"rate.limited":"go-ratelimit","trace.span":"go-trace"},` +
		`"languageOptions":{"go-http":{"fills":["validate"]}}}`
	if string(b) != want {
		t.Errorf("got  %s\nwant %s", b, want)
	}
	var back NamespaceConfig
	if err := Unmarshal(b, &back); err != nil {
		t.Fatal(err)
	}
	if int(back.Index) != 5 || back.Base != "go" || back.Seams["rate.limited"] != "go-ratelimit" || back.Options["go-http"]["validate"] != true ||
		len(back.LanguageOptions["go-http"]["fills"].([]any)) != 1 {
		t.Errorf("読み戻した値が違う: %+v", back)
	}
	empty, _ := Marshal(NamespaceConfig{})
	if want := `{"index":0,"language":"","base":"","out":"","dir":"","transpilers":[],"options":{},"seams":{},"languageOptions":{}}`; string(empty) != want {
		t.Errorf("got  %s\nwant %s", empty, want)
	}
}

// TestVersion05Fields は版 0.5 で足した項目（plugins/language/spec/ir-spec.hozo「版」）の JSON の形: Decorator.targets の effect、
// Decorator.reads / effects、Param.rest、Op.carried。空の列は [] で出し、読み戻すと同じ値になる。
// 要素の形は、版 0.6 の ReadRef / EffectRef（TestVersion06Refs）。
func TestVersion05Fields(t *testing.T) {
	dec := &Decorator{
		Name: "db.effects", Span: sp(),
		Params:  []Param{{Name: "targets", Type: AnyParam{Of: AnyEffect}, Rest: true}},
		Targets: []DecoratorTarget{TargetOp, TargetEffect},
		Effects: NamedEffects("$param:targets"),
	}
	b := roundTrip(t, *dec)
	for _, want := range []string{
		`"params":[{"name":"targets","type":{"kind":"any","of":"effect"},"optional":false,"rest":true}]`,
		`"targets":["op","effect"]`,
		`"reads":[]`,
		`"effects":[{"kind":"named","effect":"$param:targets"}]`,
	} {
		if !strings.Contains(string(b), want) {
			t.Errorf("decorator の JSON に %s がない: %s", want, b)
		}
	}
	// 節を持たない宣言も、reads と effects を [] で出す。
	b, _ = Marshal(&Decorator{Name: "d", Span: sp()})
	if !strings.Contains(string(b), `"catches":[],"reads":[],"effects":[]`) {
		t.Errorf("節のない decorator: %s", b)
	}
	// 残りの引数でない Param は rest: false を出す（省かない）。
	b, _ = Marshal(Param{Name: "p", Type: AnyParam{Of: AnyState}})
	if string(b) != `{"name":"p","type":{"kind":"any","of":"state"},"optional":false,"rest":false}` {
		t.Errorf("param: %s", b)
	}
	op := &Op{
		Name: "store.placeOrder", Span: sp(),
		Reads:   StateReads("store.users"),
		Effects: NamedEffects("store.e1"),
		Carried: Carried{Reads: StateReads("store.orders", "store.users"), Effects: NamedEffects("store.e1", "store.e2")},
	}
	b = roundTrip(t, *op)
	if want := `"effects":[{"kind":"named","effect":"store.e1"}],"reads":[{"kind":"direct","state":"store.users"}],"calls":[],` +
		`"carried":{"reads":[{"kind":"direct","state":"store.orders"},{"kind":"direct","state":"store.users"}],` +
		`"effects":[{"kind":"named","effect":"store.e1"},{"kind":"named","effect":"store.e2"}],"calls":[]}`; !strings.Contains(string(b), want) {
		t.Errorf("op の JSON に %s がない: %s", want, b)
	}
	// 直に読むものと直に持つ効果は、書いたものの後ろに運ばれたものを並べ、重複を最初の出現に寄せる。
	if got := op.DirectReads(); !reflect.DeepEqual(got, StateReads("store.users", "store.orders")) {
		t.Errorf("DirectReads = %v", got)
	}
	if got := op.DirectEffects(); !reflect.DeepEqual(got, NamedEffects("store.e1", "store.e2")) {
		t.Errorf("DirectEffects = %v", got)
	}
	if got := (&Op{}).DirectReads(); got != nil {
		t.Errorf("何も読まない op の DirectReads = %v", got)
	}
	// carried は単独でも、空の列を [] で出す。
	b, _ = Marshal(Carried{})
	if string(b) != `{"reads":[],"effects":[],"calls":[]}` {
		t.Errorf("carried: %s", b)
	}
}

// TestVersion06Refs は版 0.6 の reads / effects の要素（plugins/language/spec/ir-spec.hozo「op」の ReadRef / EffectRef）と、その引き方
// （plugins/language/go/ir）。名前で書いた要素と直に書いた要素は kind で分かれ、== で比べられる。
func TestVersion06Refs(t *testing.T) {
	unionRoundTrip(t, ReadRef(NamedRead{Read: "s.userByEmail"}), `{"kind":"named","read":"s.userByEmail"}`)
	unionRoundTrip(t, ReadRef(DirectRead{State: "s.users"}), `{"kind":"direct","state":"s.users"}`)
	unionRoundTrip(t, EffectRef(NamedEffect{Effect: "s.addUser"}), `{"kind":"named","effect":"s.addUser"}`)
	unionRoundTrip(t, EffectRef(DirectEffect{State: "s.users", Operation: OpPost}),
		`{"kind":"direct","state":"s.users","operation":"post"}`)
	if EffectRef(DirectEffect{State: "s.users", Operation: OpPost}) == EffectRef(NamedEffect{Effect: "s.users.post"}) {
		t.Error("直に書いた効果と、同じ名前の宣言は、別の効果")
	}
	if got := (DirectEffect{State: "s.users", Operation: OpPut}).String(); got != "s.users.put" {
		t.Errorf("DirectEffect.String = %q", got)
	}
	p := &Program{Namespaces: []Namespace{{Name: "s", Decls: []Decl{
		State{Name: "s.users"},
		Read{Name: "s.userByEmail", State: strp("s.users")},
		Effect{Name: "s.addUser", Writes: []string{"s.users", "s.log"}},
	}}}}
	if got := p.ReadState(NamedRead{Read: "s.userByEmail"}); got != "s.users" {
		t.Errorf("ReadState(named) = %q", got)
	}
	if got := p.ReadState(DirectRead{State: "s.users"}); got != "s.users" {
		t.Errorf("ReadState(direct) = %q", got)
	}
	if got := p.ReadState(NamedRead{Read: "s.nothing"}); got != "" {
		t.Errorf("ReadState(宣言のない read) = %q", got)
	}
	// 読む状態は、書き方によらない: read の宣言は、その宛先の状態として数え、重複は最初の出現に寄せる
	if got := p.ReadStates([]ReadRef{NamedRead{Read: "s.userByEmail"}, DirectRead{State: "s.users"}, DirectRead{State: "s.log"}}); !reflect.DeepEqual(got, []string{"s.users", "s.log"}) {
		t.Errorf("ReadStates = %v", got)
	}
	if got := p.EffectWrites(NamedEffect{Effect: "s.addUser"}); !reflect.DeepEqual(got, []string{"s.users", "s.log"}) {
		t.Errorf("EffectWrites(named) = %v", got)
	}
	if got := p.EffectWrites(DirectEffect{State: "s.users", Operation: OpDelete}); !reflect.DeepEqual(got, []string{"s.users"}) {
		t.Errorf("EffectWrites(direct) = %v", got)
	}
}

// TestAmbientScalarJSON は版 0.38 の Scalar（plugins/language/spec/ir-spec.hozo「model / scalar / union」）: ambient の型は ambient: true を
// 持ち、元のない ambient の型は、キー base を持たない。ほかの scalar は、キー ambient を持たない。どれも、往復で変わらない。
func TestAmbientScalarJSON(t *testing.T) {
	yes := true
	b := roundTrip(t, Scalar{Name: "html.Element", Span: sp(), Exported: true, Ambient: &yes})
	if want := `{"kind":"scalar","name":"html.Element","decorators":[],` + spJSON + `,"uses":[],"exported":true,"ambient":true}`; string(b) != want {
		t.Errorf("元のない ambient の型\nwant %s\ngot  %s", want, b)
	}
	b = roundTrip(t, Scalar{Name: "html.Anchor", Span: sp(), Ambient: &yes, Base: Ref("html.Element")})
	if want := `{"kind":"scalar","name":"html.Anchor","decorators":[],` + spJSON + `,"uses":[],"exported":false,"ambient":true,"base":{"kind":"ref","target":"html.Element"}}`; string(b) != want {
		t.Errorf("extends を書いた ambient の型\nwant %s\ngot  %s", want, b)
	}
	b = roundTrip(t, Scalar{Name: "html.Url", Span: sp(), Base: String()})
	if want := `{"kind":"scalar","name":"html.Url","decorators":[],` + spJSON + `,"uses":[],"exported":false,"base":{"kind":"core","name":"string"}}`; string(b) != want {
		t.Errorf("ambient でない scalar\nwant %s\ngot  %s", want, b)
	}
	var back Scalar
	if err := Unmarshal([]byte(`{"kind":"scalar","name":"html.Element","decorators":[],`+spJSON+`,"uses":[],"exported":true,"ambient":true}`), &back); err != nil {
		t.Fatal(err)
	}
	if back.Base != nil || back.Ambient == nil || !*back.Ambient {
		t.Errorf("元のない ambient の型を読んだ: %#v", back)
	}
}

// strp は、文字列 s を指すポインタ（省ける文字列のフィールドに書く値）。
func strp(s string) *string { return &s }
