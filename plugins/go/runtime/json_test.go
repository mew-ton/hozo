package runtime

import (
	"encoding/json"
	"reflect"
	"testing"
	"time"
)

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

func (jsonLine) isJSONShape() {}

func (jsonPoint) isJSONShape() {}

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
// language.contracts.Base.JSON の「値がないことと、空の値」。決定 GO_ADR20）: MarshalJSON は、nil のキーだけを省き、空の値は、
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
