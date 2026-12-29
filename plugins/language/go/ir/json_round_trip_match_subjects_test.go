package ir

import (
	"reflect"
	"strings"
	"testing"
)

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
