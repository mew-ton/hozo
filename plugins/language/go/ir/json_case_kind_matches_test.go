package ir

import (
	"bytes"
	"reflect"
	"strings"
	"testing"
)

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
	want := `{"version":"0.44","namespaces":[],"binds":[],"projects":[],"vocabularyOwners":[]}`
	if string(b) != want {
		t.Errorf("want %s\ngot  %s", want, b)
	}
	b, err = Marshal(View{Version: Version, Program: Program{Version: Version}})
	if err != nil {
		t.Fatal(err)
	}
	want = `{"version":"0.44","viewer":"","config":{"index":0,"language":"","base":"","out":"","dir":"","transpilers":[],"options":{},"seams":{},"languageOptions":{}},"files":[],"namespaces":{},"program":{"version":"0.44","namespaces":[],"binds":[],"projects":[],"vocabularyOwners":[]},"entries":[],"ops":{}}`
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
