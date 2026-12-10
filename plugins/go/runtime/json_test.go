package runtime

import (
	"encoding/json"
	"math"
	"reflect"
	"strings"
	"testing"
	"time"
)

// 値の JSON を読む決まり（plugins/go/spec/go.hozo の Requirement.GO_REQ5 の「読む側の決まり」。約束は plugins/language/spec/language.hozo の
// language.contracts.Base.JSON）。型は、基底が出す形を、手で写したもの: 省略可能なフィールドだけが、タグに omitempty を持つ。

// model Line { id: int; note: string?; }
type jsonLine struct {
	Id   int64   `json:"id"`
	Note *string `json:"note,omitempty"`
}

// model Tags { [name: string]: string; }（インデックスの model）
type jsonTags map[string]string

// union Shape { Line: Line; Point: { x: int; y: int; }; Any: "any"; }
type jsonShape interface{ isJSONShape() }

type jsonPoint struct {
	X int64 `json:"x"`
	Y int64 `json:"y"`
}

type jsonShapeAny struct{}

func (jsonLine) isJSONShape()     {}
func (jsonPoint) isJSONShape()    {}
func (jsonShapeAny) isJSONShape() {}

// union Tagged { Line: { kind: "line"; id: int; }; List: { kind: "list"; id: int; }; }（印 kind で見分ける）
type jsonTagged interface{ isJSONTagged() }

type jsonTagLine struct {
	Id int64 `json:"id"`
}

type jsonTagList struct {
	Id int64 `json:"id"`
}

func (jsonTagLine) isJSONTagged() {}
func (jsonTagList) isJSONTagged() {}

// scalar Stamp extends datetime;
type jsonStamp time.Time

// model Order { kind: "order"; id: string; count: int; rate: float; paid: boolean; at: datetime; day: date; stamp: Stamp;
//
//	line: Line; lines: Line[]; tags: Tags; shape: Shape; data: unknown;
//	note: string?; extra: Line?; more: Line[]?; labels: Tags?; other: Shape?; any: unknown?; }
type jsonOrder struct {
	Id     string     `json:"id"`
	Count  int64      `json:"count"`
	Rate   float64    `json:"rate"`
	Paid   bool       `json:"paid"`
	At     time.Time  `json:"at"`
	Day    Date       `json:"day"`
	Stamp  jsonStamp  `json:"stamp"`
	Line   jsonLine   `json:"line"`
	Lines  []jsonLine `json:"lines"`
	Tags   jsonTags   `json:"tags"`
	Shape  jsonShape  `json:"shape"`
	Data   any        `json:"data"`
	Note   *string    `json:"note,omitempty"`
	Extra  *jsonLine  `json:"extra,omitempty"`
	More   []jsonLine `json:"more,omitempty"`
	Labels jsonTags   `json:"labels,omitempty"`
	Other  jsonShape  `json:"other,omitempty"`
	Any    any        `json:"any,omitempty"`
}

// exception Rejected(reason: string, retry: int?);
type jsonRejected struct {
	Reason string `json:"reason"`
	Retry  *int64 `json:"retry,omitempty"`
}

// union も、リテラルの型のフィールドも、日時の scalar も持たない model（encoding/json が、そのまま読める形）
type jsonPlain struct {
	Name  string     `json:"name"`
	Lines []jsonLine `json:"lines"`
	Note  *string    `json:"note,omitempty"`
}

func init() {
	RegisterJSONUnion(reflect.TypeFor[jsonShape](), []JSONArm{
		{Type: reflect.TypeFor[jsonLine](), Keys: []string{"id"}},
		{Type: reflect.TypeFor[jsonPoint](), Keys: []string{"x", "y"}},
		{Type: reflect.TypeFor[jsonShapeAny](), Value: `"any"`},
	})
	RegisterJSONUnion(reflect.TypeFor[jsonTagged](), []JSONArm{
		{Type: reflect.TypeFor[jsonTagLine](), Tag: "kind", Value: `"line"`},
		{Type: reflect.TypeFor[jsonTagList](), Tag: "kind", Value: `"list"`},
	})
	RegisterJSONConsts(reflect.TypeFor[jsonTagLine](), []JSONConst{{At: 0, Key: "kind", Value: `"line"`}})
	RegisterJSONConsts(reflect.TypeFor[jsonTagList](), []JSONConst{{At: 0, Key: "kind", Value: `"list"`}})
	RegisterJSONConsts(reflect.TypeFor[jsonOrder](), []JSONConst{{At: 0, Key: "kind", Value: `"order"`}})
	RegisterJSONScalar(reflect.TypeFor[jsonStamp](), reflect.TypeFor[time.Time]())
}

// jsonOrderFields は、jsonOrder の、省略可能でないフィールドのキーと、読める値の JSON（フィールドの順）。
var jsonOrderFields = [][2]string{
	{"kind", `"order"`}, {"id", `"a"`}, {"count", `1`}, {"rate", `1.5`}, {"paid", `true`},
	{"at", `"2026-01-02T03:04:05Z"`}, {"day", `"2026-11-21"`}, {"stamp", `"2026-01-02T03:04:05Z"`},
	{"line", `{"id":1}`}, {"lines", `[{"id":2}]`}, {"tags", `{"k":"v"}`}, {"shape", `{"x":3,"y":4}`}, {"data", `{"n":1}`},
}

// jsonObject は、fields から、キー drop を除き、キー replace の値を with にした、オブジェクトの JSON。
func jsonObject(fields [][2]string, drop, replace, with string) string {
	out, first := "{", true
	for _, f := range fields {
		if f[0] == drop {
			continue
		}
		value := f[1]
		if f[0] == replace {
			value = with
		}
		if !first {
			out += ","
		}
		first = false
		out += `"` + f[0] + `":` + value
	}
	return out + "}"
}

func TestUnmarshalJSONReadsWholeValue(t *testing.T) {
	var got jsonOrder
	in := jsonObject(jsonOrderFields, "", "", "")
	if err := UnmarshalJSON([]byte(in), &got); err != nil {
		t.Fatalf("UnmarshalJSON(%s): %v", in, err)
	}
	at := time.Date(2026, 1, 2, 3, 4, 5, 0, time.UTC)
	want := jsonOrder{
		Id: "a", Count: 1, Rate: 1.5, Paid: true, At: at, Day: NewDate(2026, 11, 21), Stamp: jsonStamp(at),
		Line: jsonLine{Id: 1}, Lines: []jsonLine{{Id: 2}}, Tags: jsonTags{"k": "v"}, Shape: jsonPoint{X: 3, Y: 4},
		Data: map[string]any{"n": json.Number("1")},
	}
	if !reflect.DeepEqual(got, want) {
		t.Errorf("読んだ値 = %#v\nwant %#v", got, want)
	}
}

// 省略可能でないフィールドのキーがなければ、読めない値。型によらない（零値を持つ型でも）
func TestUnmarshalJSONMissingKey(t *testing.T) {
	for _, f := range jsonOrderFields {
		in := jsonObject(jsonOrderFields, f[0], "", "")
		var got jsonOrder
		if err := UnmarshalJSON([]byte(in), &got); err == nil {
			t.Errorf("キー %s がないのに、読めた（入力 %s）", f[0], in)
		}
	}
	for name, c := range map[string]struct {
		in   string
		into any
	}{
		"union も表も持たない model":     {`{"lines":[]}`, new(jsonPlain)},
		"union も表も持たない model の配列": {`{"name":"n"}`, new(jsonPlain)},
		"空のオブジェクト":                {`{}`, new(jsonLine)},
		"入れ子の model":              {jsonObject(jsonOrderFields, "", "line", `{"note":"n"}`), new(jsonOrder)},
		"配列の要素":                   {jsonObject(jsonOrderFields, "", "lines", `[{"id":1},{}]`), new(jsonOrder)},
		"省略可能な model の中": {`{"name":"n","lines":[],"extra":{}}`, new(struct {
			Name  string     `json:"name"`
			Lines []jsonLine `json:"lines"`
			Extra *jsonLine  `json:"extra,omitempty"`
		})},
		"省略可能な配列の要素":        {jsonObject(append(jsonOrderFields[:len(jsonOrderFields):len(jsonOrderFields)], [2]string{"more", `[{"note":"n"}]`}), "", "", ""), new(jsonOrder)},
		"読む先が配列":            {`[{"id":1},{"note":"n"}]`, new([]jsonLine)},
		"読む先がインデックスの model": {`{"a":{"id":1},"b":{}}`, new(map[string]jsonLine)},
		"union のアームの中":      {`{"x":3}`, new(jsonShape)},
		"例外の引数":             {`{"retry":3}`, new(jsonRejected)},
		"キーの大文字と小文字が違う":     {`{"Id":1}`, new(jsonLine)},
	} {
		if err := UnmarshalJSON([]byte(c.in), c.into); err == nil {
			t.Errorf("%s: 読めてしまった（入力 %s）: %#v", name, c.in, reflect.ValueOf(c.into).Elem().Interface())
		}
	}
}

// 省略可能なフィールドは、キーがなくても、null でも、値がない
func TestUnmarshalJSONOptional(t *testing.T) {
	base := jsonObject(jsonOrderFields, "", "", "")
	var want jsonOrder
	if err := UnmarshalJSON([]byte(base), &want); err != nil {
		t.Fatal(err)
	}
	nulls := base[:len(base)-1] + `,"note":null,"extra":null,"more":null,"labels":null,"other":null,"any":null}`
	var got jsonOrder
	if err := UnmarshalJSON([]byte(nulls), &got); err != nil || !reflect.DeepEqual(got, want) {
		t.Errorf("読んだ値 = %#v, %v\nwant %#v", got, err, want)
	}
	full := base[:len(base)-1] + `,"note":"n","extra":{"id":4,"note":null},"more":[{"id":5}],"labels":{"a":"b"},"other":"any","any":[1]}`
	note := "n"
	want.Note, want.Extra, want.More = &note, &jsonLine{Id: 4}, []jsonLine{{Id: 5}}
	want.Labels, want.Other, want.Any = jsonTags{"a": "b"}, jsonShapeAny{}, []any{json.Number("1")}
	got = jsonOrder{}
	if err := UnmarshalJSON([]byte(full), &got); err != nil || !reflect.DeepEqual(got, want) {
		t.Errorf("読んだ値 = %#v, %v\nwant %#v", got, err, want)
	}
	var e jsonRejected
	if err := UnmarshalJSON([]byte(`{"reason":"r"}`), &e); err != nil || e != (jsonRejected{Reason: "r"}) {
		t.Errorf("例外の引数: 読んだ値 = %#v, %v", e, err)
	}
}

// 省略可能な配列とインデックスの model の、値がないこと（nil）と、空の値（長さ 0 の nil でない値）は、別の値（約束
// language.contracts.Base.JSON の「値がないことと、空の値」。決定 GO_ADR95）: MarshalJSON は、nil のキーだけを省き、空の値は、
// キーと [] と {} を書く。読むと、同じ値に戻る
func TestMarshalJSONKeepsEmptyOptional(t *testing.T) {
	base := jsonObject(jsonOrderFields, "", "", "")
	var absent jsonOrder
	if err := UnmarshalJSON([]byte(base), &absent); err != nil {
		t.Fatal(err)
	}
	empty := absent
	empty.More, empty.Labels = []jsonLine{}, jsonTags{}
	for name, c := range map[string]struct {
		v    jsonOrder
		want string
	}{
		"値がない": {absent, base},
		"空の値":  {empty, base[:len(base)-1] + `,"more":[],"labels":{}}`},
	} {
		data, err := MarshalJSON(c.v)
		if err != nil || string(data) != c.want {
			t.Errorf("%s: 書いた JSON = %s, %v\nwant %s", name, data, err, c.want)
			continue
		}
		var back jsonOrder
		if err := UnmarshalJSON(data, &back); err != nil || !reflect.DeepEqual(back, c.v) {
			t.Errorf("%s: 読んだ値 = %#v, %v\nwant %#v", name, back, err, c.v)
		}
	}
}

// PresentList と PresentIndex は、nil を、長さ 0 の nil でない値にし、ほかの値は、そのまま返す
func TestPresent(t *testing.T) {
	if got := PresentList([]int(nil)); got == nil || len(got) != 0 {
		t.Errorf("PresentList(nil) = %#v", got)
	}
	if got := PresentList([]int{1}); !reflect.DeepEqual(got, []int{1}) {
		t.Errorf("PresentList([1]) = %#v", got)
	}
	if got := PresentIndex(jsonTags(nil)); got == nil || len(got) != 0 {
		t.Errorf("PresentIndex(nil) = %#v", got)
	}
	if got := PresentIndex(jsonTags{"a": "b"}); !reflect.DeepEqual(got, jsonTags{"a": "b"}) {
		t.Errorf("PresentIndex = %#v", got)
	}
}

// null は、位置の Go の型で決まる: nil を持てない型（文字列、数、真偽、日時、scalar、model）は、読めない値。配列は、空の配列。
// any（unknown）、union、インデックスの model は、省略可能でないフィールドでも、nil
func TestUnmarshalJSONNull(t *testing.T) {
	for _, f := range jsonOrderFields {
		in := jsonObject(jsonOrderFields, "", f[0], "null")
		var got jsonOrder
		err := UnmarshalJSON([]byte(in), &got)
		switch f[0] {
		case "lines", "tags", "shape", "data":
			if err != nil || len(got.Lines) != 0 && f[0] == "lines" || got.Tags != nil && f[0] == "tags" || got.Shape != nil && f[0] == "shape" || got.Data != nil && f[0] == "data" {
				t.Errorf("キー %s の null は、値がない（配列は、空）: %#v, %v", f[0], got, err)
			}
		default:
			if err == nil {
				t.Errorf("キー %s の値が null なのに、読めた（入力 %s）", f[0], in)
			}
		}
	}
	for name, c := range map[string]struct {
		in   string
		into any
	}{
		"読む先が model":                 {`null`, new(jsonLine)},
		"読む先が文字列":                    {`null`, new(string)},
		"読む先が数":                      {`null`, new(int64)},
		"読む先が日時":                     {`null`, new(time.Time)},
		"読む先が日時の scalar":             {`null`, new(jsonStamp)},
		"配列の要素（model）":               {`[{"id":1},null]`, new([]jsonLine)},
		"配列の要素（文字列）":                 {`["a",null]`, new([]string)},
		"インデックスの model の値":           {`{"a":null}`, new(jsonTags)},
		"union も表も持たない model のフィールド": {`{"name":null,"lines":[]}`, new(jsonPlain)},
		"例外の引数":                      {`{"reason":null}`, new(jsonRejected)},
	} {
		if err := UnmarshalJSON([]byte(c.in), c.into); err == nil {
			t.Errorf("%s: 読めてしまった（入力 %s）: %#v", name, c.in, reflect.ValueOf(c.into).Elem().Interface())
		}
	}
	// 配列の位置の null は、どこでも、空の配列。省略可能な位置（Go のポインタ）の null は、値がない
	var lists [][]int64
	if err := UnmarshalJSON([]byte(`[null,[1]]`), &lists); err != nil || len(lists) != 2 || len(lists[0]) != 0 || len(lists[1]) != 1 {
		t.Errorf("配列の中の配列の null: %#v, %v", lists, err)
	}
	var top []jsonLine
	if err := UnmarshalJSON([]byte(`null`), &top); err != nil || len(top) != 0 {
		t.Errorf("読む先が配列の null: %#v, %v", top, err)
	}
	var optional []*string
	if err := UnmarshalJSON([]byte(`["a",null]`), &optional); err != nil || len(optional) != 2 || optional[1] != nil || *optional[0] != "a" {
		t.Errorf("省略可能な要素の null: %#v, %v", optional, err)
	}
	var line *jsonLine
	if err := UnmarshalJSON([]byte(`null`), &line); err != nil || line != nil {
		t.Errorf("読む先がポインタの null: %#v, %v", line, err)
	}
	// 配列の要素でも、any（unknown）と union の null は、nil
	var anys []any
	if err := UnmarshalJSON([]byte(`[1,null]`), &anys); err != nil || len(anys) != 2 || anys[1] != nil {
		t.Errorf("unknown の要素の null: %#v, %v", anys, err)
	}
	var shapes []jsonShape
	if err := UnmarshalJSON([]byte(`["any",null]`), &shapes); err != nil || len(shapes) != 2 || shapes[1] != nil {
		t.Errorf("union の要素の null: %#v, %v", shapes, err)
	}
}

// 知らないキーは無視する。値の後ろに、JSON でないものが続けば、誤り
func TestUnmarshalJSONKeys(t *testing.T) {
	var line jsonLine
	if err := UnmarshalJSON([]byte(` {"future":{"a":[1]}, "id" : 7 } `), &line); err != nil || line.Id != 7 {
		t.Errorf("読んだ値 = %#v, %v", line, err)
	}
	for _, in := range []string{`{"id":1} x`, `{"id":"1"}`, `{"id":1.5}`, `[]`, `"a"`, ``, `{"id":1,}`, `{"id":1,"future":tru}`} {
		var l jsonLine
		if err := UnmarshalJSON([]byte(in), &l); err == nil {
			t.Errorf("読めてしまった（入力 %q）", in)
		}
	}
}

// 同じキーを二度持つオブジェクトは、読めない値（Base.JSON。決定 LANG_ADR143）: 型に照らして読むオブジェクトの、どれでも
func TestUnmarshalJSONDuplicateKeys(t *testing.T) {
	order := func(replace, with string) string { return jsonObject(jsonOrderFields, "", replace, with) }
	for name, c := range map[string]struct {
		in   string
		into any
	}{
		"model":       {`{"id":1,"id":7}`, new(jsonLine)},
		"model（値が同じ）": {`{"id":7,"id":7}`, new(jsonLine)},
		"model（前の値が、型に合わない）":           {`{"id":"x","id":7}`, new(jsonLine)},
		"model（省略可能なフィールド）":            {`{"id":1,"note":"a","note":null}`, new(jsonLine)},
		"model（リテラルの型のフィールド）":          {`{"kind":"order",` + order("", "")[1:], new(jsonOrder)},
		"逃がした字のキー":                     {`{"id":1,"\u0069d":7}`, new(jsonLine)},
		"逃がした字のキーどうし":                  {`{"id":1,"n\u006fte":"a","\u006eote":"b"}`, new(jsonLine)},
		"知らないキーが二度":                    {`{"id":1,"future":1,"future":2}`, new(jsonLine)},
		"知らないキーが二度（逃がした字）":             {`{"id":1,"a\"b":1,"a\u0022b":2}`, new(jsonLine)},
		"union も表も持たない model":          {`{"name":"n","name":"m","lines":[]}`, new(jsonPlain)},
		"入れ子の model":                   {order("line", `{"id":1,"id":1}`), new(jsonOrder)},
		"省略可能な model の中":               {order("", "")[:len(order("", ""))-1] + `,"extra":{"id":1,"id":2}}`, new(jsonOrder)},
		"配列の要素の model":                 {order("lines", `[{"id":1},{"id":2,"id":3}]`), new(jsonOrder)},
		"インデックスの model":                {`{"k":"v","k":"w"}`, new(jsonTags)},
		"インデックスの model（逃がした字）":         {`{"k":"v","\u006b":"w"}`, new(jsonTags)},
		"フィールドのインデックスの model":          {order("tags", `{"k":"v","k":"v"}`), new(jsonOrder)},
		"インデックスの model の値の model":      {`{"a":{"id":1,"id":2}}`, new(map[string]jsonLine)},
		"union のアーム（決め手のキー）":           {`{"x":3,"y":4,"x":5}`, new(jsonShape)},
		"union のアーム（決め手でないキー）":         {`{"id":1,"note":"a","note":"b"}`, new(jsonShape)},
		"union のアーム（知らないキー）":           {`{"x":3,"y":4,"z":1,"z":2}`, new(jsonShape)},
		"フィールドの union のアーム":            {order("shape", `{"x":3,"y":4,"y":4}`), new(jsonOrder)},
		"印のキーが二度（後の値が、どのアームの値でもない）":    {`{"kind":"line","kind":"zzz","id":7}`, new(jsonTagged)},
		"印のキーが二度（前の値が、どのアームの値でもない）":    {`{"kind":"zzz","kind":"line","id":7}`, new(jsonTagged)},
		"印のキーが二度（別のアームの値）":             {`{"kind":"line","kind":"list","id":7}`, new(jsonTagged)},
		"印のキーが二度（同じ値）":                 {`{"kind":"line","id":7,"kind":"line"}`, new(jsonTagged)},
		"印で見分ける union のアームの、印でないキーが二度": {`{"kind":"list","id":7,"id":7}`, new(jsonTagged)},
		"unknown":         {`{"n":1,"n":2}`, new(any)},
		"unknown の中の配列の中": {`[1,{"a":[{"n":1,"n":2}]}]`, new(any)},
		"unknown の中のオブジェクトの中":      {`{"a":{"b":{"n":1,"\u006e":2}}}`, new(any)},
		"フィールドの unknown":           {order("data", `{"n":1,"n":2}`), new(jsonOrder)},
		"省略可能なフィールドの unknown の入れ子": {order("", "")[:len(order("", ""))-1] + `,"any":[{"n":{"m":1,"m":1}}]}`, new(jsonOrder)},
		"配列の要素の unknown":           {`[1,{"n":1,"n":2}]`, new([]any)},
	} {
		if err := UnmarshalJSON([]byte(c.in), c.into); err == nil {
			t.Errorf("%s: 読めてしまった（入力 %s）: %#v", name, c.in, reflect.ValueOf(c.into).Elem().Interface())
		}
	}
	// 無視するキーの値の中は、見ない。大文字と小文字の違うキー、入れ子の別のオブジェクトの同じ名前のキーは、別のキー。
	// 文字列の値の中の、キーに見える文字も、キーではない
	var line jsonLine
	in := `{"future":{"a":1,"a":2,"b":[{"c":1,"c":2}]},"id":7,"Id":1,"ID":{"id":1,"id":2}}`
	if err := UnmarshalJSON([]byte(in), &line); err != nil || line.Id != 7 {
		t.Errorf("無視するキーの値の中: 読んだ値 = %#v, %v（入力 %s）", line, err, in)
	}
	var shape jsonShape
	in = `{"x":3,"y":4,"z":{"x":1,"x":2}}`
	if err := UnmarshalJSON([]byte(in), &shape); err != nil || shape != (jsonPoint{X: 3, Y: 4}) {
		t.Errorf("union のアームの、無視するキーの値の中: 読んだ値 = %#v, %v（入力 %s）", shape, err, in)
	}
	var tagged jsonTagged
	in = `{"id":7,"kind":"line","Kind":"list","z":{"kind":1,"kind":2}}`
	if err := UnmarshalJSON([]byte(in), &tagged); err != nil || tagged != (jsonTagLine{Id: 7}) {
		t.Errorf("印で見分ける union: 読んだ値 = %#v, %v（入力 %s）", tagged, err, in)
	}
	var lines map[string]jsonLine
	in = `{"a":{"id":1,"note":"{\"id\":1,\"id\":2}"},"b":{"id":1}}`
	if err := UnmarshalJSON([]byte(in), &lines); err != nil || len(lines) != 2 || lines["a"].Id != 1 || lines["b"].Id != 1 {
		t.Errorf("入れ子の別のオブジェクトの、同じ名前のキー: 読んだ値 = %#v, %v（入力 %s）", lines, err, in)
	}
	var data any
	in = `{"a":{"n":1},"b":{"n":2},"c":[{"n":3},{"n":4}],"n":"{\"n\":1,\"n\":2}","N":5}`
	want := map[string]any{"a": map[string]any{"n": json.Number("1")}, "b": map[string]any{"n": json.Number("2")},
		"c": []any{map[string]any{"n": json.Number("3")}, map[string]any{"n": json.Number("4")}}, "n": `{"n":1,"n":2}`, "N": json.Number("5")}
	if err := UnmarshalJSON([]byte(in), &data); err != nil || !reflect.DeepEqual(data, want) {
		t.Errorf("unknown: 読んだ値 = %#v, %v（入力 %s）", data, err, in)
	}
}

// オブジェクトを、キーと値に分ける読み方は、同じキーが二度ない JSON では、encoding/json と同じ（空白、逃がした字、
// 文字列の中の括弧と引用符、入れ子）
func TestUnmarshalJSONSplitsLikeEncodingJSON(t *testing.T) {
	for _, in := range []string{
		`{}`, ` { } `, "{\n\t\"a\" : 1 ,\r\n \"b\":[ ] , \"c\" : { } }\n",
		`{"a":"}","b":"]\"{","c":"\\","d":["[","{\"x\":1}",{"e":"\\\"}"}],"f":-1.5e+3,"g":true,"h":null,"i":false}`,
		`{"\u00e9":1,"é2":2,"\ud83d\ude00":3,"a\\b":4,"a\/b":5,"":6,"\"":7,"\\\"":8}`,
		`{"a":{"a":{"a":[{"a":1},{"a":2}]}},"b":[[[]],[{}]]}`,
	} {
		// 比べる相手は、数を json.Number で読む encoding/json（unknown の中の数の読み方。決定 GO_ADR90）
		var want map[string]any
		dec := json.NewDecoder(strings.NewReader(in))
		dec.UseNumber()
		if err := dec.Decode(&want); err != nil {
			t.Fatalf("入力 %s: %v", in, err)
		}
		var got map[string]any
		if err := UnmarshalJSON([]byte(in), &got); err != nil || !reflect.DeepEqual(got, want) {
			t.Errorf("表として読んだ値 = %#v, %v\nwant %#v（入力 %s）", got, err, want, in)
		}
		var whole any
		if err := UnmarshalJSON([]byte(in), &whole); err != nil || !reflect.DeepEqual(whole, any(want)) {
			t.Errorf("unknown として読んだ値 = %#v, %v\nwant %#v（入力 %s）", whole, err, want, in)
		}
	}
}

// unknown（any）の位置の数は、json.Number で読む（plugins/go/spec/go.hozo の Requirement.GO_REQ5 の「unknown の値の Go の形」。決定
// GO_ADR90）: float64 が正確に持てない数（2^53 を超える整数）も、読んで書くと、同じ字の並びに戻る
func TestUnknownNumbersAreExact(t *testing.T) {
	in := `{"big":9007199254740993,"neg":-9223372036854775808,"wide":123456789012345678901234567890,"dec":0.1000000000000000055,"exp":1e400,"in":[9007199254740993,{"n":9007199254740993}],"s":"9007199254740993","t":true}`
	var data any
	if err := UnmarshalJSON([]byte(in), &data); err != nil {
		t.Fatalf("UnmarshalJSON: %v", err)
	}
	want := map[string]any{
		"big": json.Number("9007199254740993"), "neg": json.Number("-9223372036854775808"),
		"wide": json.Number("123456789012345678901234567890"), "dec": json.Number("0.1000000000000000055"), "exp": json.Number("1e400"),
		"in": []any{json.Number("9007199254740993"), map[string]any{"n": json.Number("9007199254740993")}},
		"s":  "9007199254740993", "t": true,
	}
	if !reflect.DeepEqual(data, want) {
		t.Errorf("読んだ値 = %#v\nwant %#v", data, want)
	}
	if n, err := data.(map[string]any)["big"].(json.Number).Int64(); err != nil || n != 9007199254740993 {
		t.Errorf("Int64() = %d, %v", n, err)
	}
	// 書くと、キーの順（encoding/json は、マップのキーを、辞書順に書く）のほかは、読んだ字の並び
	out, err := MarshalJSON(data)
	wantOut := `{"big":9007199254740993,"dec":0.1000000000000000055,"exp":1e400,"in":[9007199254740993,{"n":9007199254740993}],"neg":-9223372036854775808,"s":"9007199254740993","t":true,"wide":123456789012345678901234567890}`
	if err != nil || string(out) != wantOut {
		t.Errorf("MarshalJSON = %s, %v\nwant %s", out, err, wantOut)
	}
	// フィールドの unknown、省略可能なフィールドの unknown、配列の要素の unknown でも、同じ
	var order jsonOrder
	full := jsonObject(jsonOrderFields, "", "data", "9007199254740993")
	full = full[:len(full)-1] + `,"any":[9007199254740993]}`
	if err := UnmarshalJSON([]byte(full), &order); err != nil || order.Data != json.Number("9007199254740993") ||
		!reflect.DeepEqual(order.Any, []any{json.Number("9007199254740993")}) {
		t.Errorf("フィールドの unknown: Data = %#v、Any = %#v、%v", order.Data, order.Any, err)
	}
	var items []any
	if err := UnmarshalJSON([]byte(`[9007199254740993,1.0]`), &items); err != nil || !reflect.DeepEqual(items, []any{json.Number("9007199254740993"), json.Number("1.0")}) {
		t.Errorf("配列の要素の unknown: %#v, %v", items, err)
	}
	// 人のコードが入れた Go の数は、そのまま書く
	if out, err := MarshalJSON(map[string]any{"i": int64(9007199254740993), "f": 1.5}); err != nil || string(out) != `{"f":1.5,"i":9007199254740993}` {
		t.Errorf("Go の数を書く: %s, %v", out, err)
	}
}

// 人のコードが作った json.Number が、JSON の数の字の並びでなければ、MarshalJSON は、error を返す。空の json.Number は、0 と書く
// （plugins/go/spec/go.hozo の Requirement.GO_REQ5 の「unknown の値の Go の形」）
func TestMarshalJSONOfHandMadeNumber(t *testing.T) {
	for _, n := range []json.Number{"abc", "0x10", "1 2"} {
		if out, err := MarshalJSON(map[string]any{"n": n}); err == nil {
			t.Errorf("MarshalJSON(json.Number(%q)) = %s（error でない）", n, out)
		}
	}
	if out, err := MarshalJSON(map[string]any{"n": json.Number("")}); err != nil || string(out) != `{"n":0}` {
		t.Errorf(`MarshalJSON(json.Number("")) = %s, %v`, out, err)
	}
}

// 約束 Base.JSON の int と duration の行（決定 LANG_ADR158）。plugins/rust/runtime の src/json.rs の
// integers_read_only_the_integer_form と、同じ値
func TestUnmarshalJSONIntegers(t *testing.T) {
	for in, want := range map[string]int64{`-0`: 0, `0`: 0, `7`: 7, `9223372036854775807`: 9223372036854775807, `-9223372036854775808`: -9223372036854775808} {
		var n int64
		if err := UnmarshalJSON([]byte(in), &n); err != nil || n != want {
			t.Errorf("int %s: %d, %v（want %d）", in, n, err, want)
		}
		var d time.Duration
		if err := UnmarshalJSON([]byte(in), &d); err != nil || int64(d) != want {
			t.Errorf("duration %s: %d, %v（want %d）", in, d, err, want)
		}
	}
	for _, in := range []string{`-0.0`, `0.0`, `1.0`, `1e2`, `-0e0`, `9223372036854775808`, `-9223372036854775809`, `"1"`, `01`} {
		var n int64
		if err := UnmarshalJSON([]byte(in), &n); err == nil {
			t.Errorf("int %s: %d（読めない値でない）", in, n)
		}
		var d time.Duration
		if err := UnmarshalJSON([]byte(in), &d); err == nil {
			t.Errorf("duration %s: %d（読めない値でない）", in, d)
		}
	}
}

// 約束 Base.JSON の datetime の行（time.Time と、元が datetime の scalar）。plugins/rust/runtime の src/json.rs の
// datetime_fractions_have_at_most_nine_digits と、同じ値
func TestUnmarshalJSONDatetimeFraction(t *testing.T) {
	for in, want := range map[string]time.Time{
		`"2026-01-02T03:04:05Z"`:           time.Date(2026, 1, 2, 3, 4, 5, 0, time.UTC),
		`"2026-01-02T03:04:05.123456789Z"`: time.Date(2026, 1, 2, 3, 4, 5, 123456789, time.UTC),
		`"2026-01-02T03:04:05.100+09:00"`:  time.Date(2026, 1, 2, 3, 4, 5, 1e8, time.FixedZone("", 9*3600)),
	} {
		var at time.Time
		if err := UnmarshalJSON([]byte(in), &at); err != nil || !at.Equal(want) {
			t.Errorf("datetime %s: %v, %v（want %v）", in, at, err, want)
		}
		var stamp jsonStamp
		if err := UnmarshalJSON([]byte(in), &stamp); err != nil || !time.Time(stamp).Equal(want) {
			t.Errorf("Stamp %s: %v, %v（want %v）", in, time.Time(stamp), err, want)
		}
	}
	for _, in := range []string{`"2026-01-02T03:04:05.1234567890Z"`, `"2026-01-02T03:04:05.1234567891+09:00"`, `"2026-01-02T03:04:05.Z"`} {
		var at time.Time
		if err := UnmarshalJSON([]byte(in), &at); err == nil {
			t.Errorf("datetime %s: %v（読めない値でない）", in, at)
		}
		var stamp jsonStamp
		if err := UnmarshalJSON([]byte(in), &stamp); err == nil {
			t.Errorf("Stamp %s: %v（読めない値でない）", in, time.Time(stamp))
		}
	}
}

// 約束 Base.JSON の datetime の行（決定 LANG_ADR161）: RFC 3339 でない形と、小文字の t、z、秒の 60 は、読めない値
// （time.Time と、元が datetime の scalar）。plugins/rust/runtime の src/json.rs の datetime_outside_the_form_is_unreadable と、同じ値
func TestUnmarshalJSONDatetimeForm(t *testing.T) {
	for _, in := range []string{`"2024-01-02T03:04:05,5Z"`, `"2024-01-02T3:04:05Z"`, `"2024-01-02T03:04:05+09:60"`, `"2024-01-02T03:04:05+24:00"`, `"2024-01-02t03:04:05z"`, `"2024-01-02T03:04:60Z"`} {
		var at time.Time
		if err := UnmarshalJSON([]byte(in), &at); err == nil {
			t.Errorf("datetime %s: %v（読めない値でない）", in, at)
		}
		var stamp jsonStamp
		if err := UnmarshalJSON([]byte(in), &stamp); err == nil {
			t.Errorf("Stamp %s: %v（読めない値でない）", in, time.Time(stamp))
		}
	}
}

// 約束 Base.JSON の float の行（決定 LANG_ADR159）。plugins/rust/runtime の src/json.rs の non_finite_floats_cannot_be_written と、
// 同じ値
func TestJSONNonFiniteFloats(t *testing.T) {
	for _, f := range []float64{math.NaN(), math.Inf(1), math.Inf(-1)} {
		if out, err := MarshalJSON(f); err == nil {
			t.Errorf("MarshalJSON(%v) = %s（失敗しない）", f, out)
		}
		if out, err := MarshalJSON([]float64{1, f}); err == nil {
			t.Errorf("MarshalJSON([1, %v]) = %s（失敗しない）", f, out)
		}
	}
	for _, in := range []string{`1e400`, `-1e400`} {
		var f float64
		if err := UnmarshalJSON([]byte(in), &f); err == nil {
			t.Errorf("float %s: %v（読めない値でない）", in, f)
		}
	}
	var f float64
	if err := UnmarshalJSON([]byte(`1e-400`), &f); err != nil || f != 0 {
		t.Errorf("float 1e-400: %v, %v", f, err)
	}
}

// 約束 Base.JSON の、リテラルの型の行（決定 LANG_ADR160）。plugins/rust/runtime の src/json.rs の
// literal_numbers_are_compared_exactly と、同じ値
func TestJSONSameComparesNumbersExactly(t *testing.T) {
	for _, c := range [][2]string{{`2`, `2`}, {`2.0`, `2`}, {`2e0`, `2`}, {`20e-1`, `2`}, {`0.50`, `0.5`}, {`5E-1`, `0.5`}, {`-0`, `0`}, {`0e99999999999999999999`, `0`}, {`9007199254740993`, `9007199254740993`}, {`123456789012345678901234567890`, `123456789012345678901234567890`}} {
		if !jsonSame([]byte(c[0]), c[1]) {
			t.Errorf("jsonSame(%s, %s) = false, want true", c[0], c[1])
		}
	}
	for _, c := range [][2]string{{`9007199254740993`, `9007199254740992`}, {`9007199254740993.0`, `9007199254740992`}, {`2.0000000000000001`, `2`}, {`0.50000000000000001`, `0.5`}, {`123456789012345678901234567891`, `123456789012345678901234567890`}, {`-2`, `2`}, {`1e99999999999999999999`, `1`}, {`"2"`, `2`}, {`true`, `1`}} {
		if jsonSame([]byte(c[0]), c[1]) {
			t.Errorf("jsonSame(%s, %s) = true, want false", c[0], c[1])
		}
	}
}

// jsonDeep は、配列を n 段に入れ子にした JSON（`[]` が 1 段）。
func jsonDeep(n int) string { return strings.Repeat("[", n) + strings.Repeat("]", n) }

// 約束 Base.JSON の「読めない JSON の字」（決定 LANG_ADR167）: 片方だけのサロゲートと、128 段を超える入れ子は、JSON の全体の
// どこにあっても、読めない値。plugins/rust/runtime の src/json.rs の unreadable_text_is_unreadable_anywhere と、同じ場合（入力は、
// 読む型に合わせて違う）
func TestUnmarshalJSONUnreadableText(t *testing.T) {
	for name, c := range map[string]struct {
		in   string
		into any
	}{
		"上のサロゲートだけ":              {`"\ud800"`, new(string)},
		"下のサロゲートだけ":              {`"\udfff"`, new(string)},
		"上のサロゲートの後に、ほかの字":        {`"\ud800a"`, new(string)},
		"上のサロゲートの後に、逃がしたほかの字":    {`"\ud800\u0041"`, new(string)},
		"上のサロゲートが二つ":             {`"\ud800\ud800"`, new(string)},
		"下のサロゲートが先":              {`"\udc00\ud800"`, new(string)},
		"下のサロゲートが二つ":             {`"\udc00\udc00"`, new(string)},
		"大文字の逃がし方":               {`"\uD800"`, new(string)},
		"フィールドの値":                {`{"id":1,"note":"\ud800"}`, new(jsonLine)},
		"インデックスの model のキー":      {`{"\ud800":"v"}`, new(jsonTags)},
		"unknown の値の中":           {`[1,{"a":"\ud800"}]`, new(any)},
		"unknown の中のキー":          {`{"\udc00":1}`, new(any)},
		"無視するキーの値":               {`{"id":1,"future":"\ud800"}`, new(jsonLine)},
		"無視するキーの値の入れ子の中":         {`{"id":1,"future":[{"a":"\udfff"}]}`, new(jsonLine)},
		"無視するキーの値の、下のサロゲートが二つ":   {`{"id":1,"future":"\udc00\udc00"}`, new(jsonLine)},
		"無視するキーの名前":              {`{"id":1,"\ud800":1}`, new(jsonLine)},
		"unknown が 129 段":        {jsonDeep(129), new(any)},
		"unknown のオブジェクトが 129 段": {strings.Repeat(`{"a":`, 129) + "1" + strings.Repeat("}", 129), new(any)},
		"配列の要素の unknown が 129 段": {jsonDeep(129), new([]any)},
		"無視するキーの値で 129 段":        {`{"id":1,"future":` + jsonDeep(128) + `}`, new(jsonLine)},
	} {
		if err := UnmarshalJSON([]byte(c.in), c.into); err == nil {
			t.Errorf("%s: 読めてしまった（入力 %.80s）", name, c.in)
		}
	}
	// 対のサロゲート、逃がした \ の後の字、文字列の中の括弧は、読める
	for in, want := range map[string]string{`"\ud83d\ude00"`: "😀", `"\uD83D\uDE00"`: "😀", `"\\ud800"`: `\ud800`, `"😀"`: "😀", `"` + strings.Repeat("[", 200) + `"`: strings.Repeat("[", 200)} {
		var s string
		if err := UnmarshalJSON([]byte(in), &s); err != nil || s != want {
			t.Errorf("%s: %q, %v", in, s, err)
		}
	}
	// 128 段までは、読める
	var data any
	if err := UnmarshalJSON([]byte(jsonDeep(128)), &data); err != nil {
		t.Errorf("unknown が 128 段: %v", err)
	}
	in := strings.Repeat(`{"a":`, 128) + "1" + strings.Repeat("}", 128)
	if err := UnmarshalJSON([]byte(in), &data); err != nil {
		t.Errorf("unknown のオブジェクトが 128 段: %v", err)
	}
	var line jsonLine
	in = `{"id":7,"future":` + jsonDeep(127) + `}`
	if err := UnmarshalJSON([]byte(in), &line); err != nil || line.Id != 7 {
		t.Errorf("無視するキーの値で 128 段: %#v, %v", line, err)
	}
}
