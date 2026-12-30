package ir

import (
	"encoding/json"
	"reflect"
	"strings"
	"testing"
)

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
		Transpilers:     []string{"go", "go-http-server"},
		Options:         TranspilerOptions{"go-http-server": {"validate": true, "limits": map[string]any{"b": int64(2), "a": 1.5}}, "go": {}},
		Seams:           map[string]string{"trace.span": "go-trace", "rate.limited": "go-ratelimit"},
		LanguageOptions: TranspilerOptions{"go-http-server": {"fills": []any{"validate"}}}}
	b, err := Marshal(c)
	if err != nil {
		t.Fatal(err)
	}
	want := `{"index":5,"language":"go","base":"go","out":"gen/server","dir":"gen/server/admin","transpilers":["go","go-http-server"],` +
		`"options":{"go":{},"go-http-server":{"limits":{"a":1.5,"b":2},"validate":true}},"seams":{"rate.limited":"go-ratelimit","trace.span":"go-trace"},` +
		`"languageOptions":{"go-http-server":{"fills":["validate"]}}}`
	if string(b) != want {
		t.Errorf("got  %s\nwant %s", b, want)
	}
	var back NamespaceConfig
	if err := Unmarshal(b, &back); err != nil {
		t.Fatal(err)
	}
	if int(back.Index) != 5 || back.Base != "go" || back.Seams["rate.limited"] != "go-ratelimit" || back.Options["go-http-server"]["validate"] != true ||
		len(back.LanguageOptions["go-http-server"]["fills"].([]any)) != 1 {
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
