package runtime

import (
	"reflect"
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
		Data: map[string]any{"n": 1.0},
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
	want.Labels, want.Other, want.Any = jsonTags{"a": "b"}, jsonShapeAny{}, []any{1.0}
	got = jsonOrder{}
	if err := UnmarshalJSON([]byte(full), &got); err != nil || !reflect.DeepEqual(got, want) {
		t.Errorf("読んだ値 = %#v, %v\nwant %#v", got, err, want)
	}
	var e jsonRejected
	if err := UnmarshalJSON([]byte(`{"reason":"r"}`), &e); err != nil || e != (jsonRejected{Reason: "r"}) {
		t.Errorf("例外の引数: 読んだ値 = %#v, %v", e, err)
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

// 知らないキーは無視し、同じキーが二度あれば、後の値。値の後ろに、JSON でないものが続けば、誤り
func TestUnmarshalJSONKeys(t *testing.T) {
	var line jsonLine
	if err := UnmarshalJSON([]byte(`{"future":{"a":[1]},"id":1,"id":7}`), &line); err != nil || line.Id != 7 {
		t.Errorf("読んだ値 = %#v, %v", line, err)
	}
	for _, in := range []string{`{"id":1} x`, `{"id":"1"}`, `{"id":1.5}`, `[]`, `"a"`, ``} {
		var l jsonLine
		if err := UnmarshalJSON([]byte(in), &l); err == nil {
			t.Errorf("読めてしまった（入力 %q）", in)
		}
	}
}
