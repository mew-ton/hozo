package runtime

import (
	"encoding/json"
	"reflect"
	"strings"
	"testing"
	"time"
)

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

// 同じキーを二度持つオブジェクトは、後の値を読む（plugins/go/spec/go.hozo の Requirement.GO_REQ5 の「何で読むか」。決定 GO_ADR64）:
// 前の値を消した JSON と、同じ値に読む。型に照らして読むオブジェクトの、どれでも。plugins/rust/runtime の src/json.rs の
// duplicate_keys_read_the_later_value と、同じ場合（入力は、読む型に合わせて違う）。前の値は、型で読まずに捨てるので、前の値が
// 型に合わなくても、読める（基底 rust は、前の値も型で読み、読めない値にする。決定 GO_ADR64、RUST_ADR14）
func TestUnmarshalJSONDuplicateKeys(t *testing.T) {
	order := func(replace, with string) string { return jsonObject(jsonOrderFields, "", replace, with) }
	withExtra := func(extra string) string { o := order("", ""); return o[:len(o)-1] + "," + extra + "}" }
	for name, c := range map[string]struct {
		in, same string
		into     func() any
	}{
		"model": {`{"id":1,"id":7}`, `{"id":7}`, func() any { return new(jsonLine) }},
		"model（前の値が、型に合わない）":        {`{"id":"x","id":7}`, `{"id":7}`, func() any { return new(jsonLine) }},
		"model（省略可能なフィールド）":         {`{"id":1,"note":"a","note":null}`, `{"id":1,"note":null}`, func() any { return new(jsonLine) }},
		"model（リテラルの型のフィールド）":       {`{"kind":"order",` + order("", "")[1:], order("", ""), func() any { return new(jsonOrder) }},
		"逃がした字のキー":                  {`{"id":1,"\u0069d":7}`, `{"id":7}`, func() any { return new(jsonLine) }},
		"知らないキーが二度":                 {`{"id":1,"future":1,"future":2}`, `{"id":1}`, func() any { return new(jsonLine) }},
		"union も表も持たない model":       {`{"name":"n","name":"m","lines":[]}`, `{"name":"m","lines":[]}`, func() any { return new(jsonPlain) }},
		"入れ子の model":                {order("line", `{"id":1,"id":2}`), order("line", `{"id":2}`), func() any { return new(jsonOrder) }},
		"省略可能な model の中":            {withExtra(`"extra":{"id":1,"id":2}`), withExtra(`"extra":{"id":2}`), func() any { return new(jsonOrder) }},
		"配列の要素の model":              {order("lines", `[{"id":1},{"id":2,"id":3}]`), order("lines", `[{"id":1},{"id":3}]`), func() any { return new(jsonOrder) }},
		"インデックスの model":             {`{"k":"v","k":"w"}`, `{"k":"w"}`, func() any { return new(jsonTags) }},
		"インデックスの model（逃がした字）":      {`{"k":"v","\u006b":"w"}`, `{"k":"w"}`, func() any { return new(jsonTags) }},
		"インデックスの model の値の model":   {`{"a":{"id":1,"id":2}}`, `{"a":{"id":2}}`, func() any { return new(map[string]jsonLine) }},
		"union のアーム（決め手のキー）":        {`{"x":3,"y":4,"x":5}`, `{"y":4,"x":5}`, func() any { return new(jsonShape) }},
		"union のアーム（決め手でないキー）":      {`{"id":1,"note":"a","note":"b"}`, `{"id":1,"note":"b"}`, func() any { return new(jsonShape) }},
		"印のキーが二度（別のアームの値）":          {`{"kind":"line","kind":"list","id":7}`, `{"kind":"list","id":7}`, func() any { return new(jsonTagged) }},
		"印のキーが二度（前の値が、どのアームの値でもない）": {`{"kind":"zzz","kind":"line","id":7}`, `{"kind":"line","id":7}`, func() any { return new(jsonTagged) }},
		"印のキーが二度（同じ値）":              {`{"kind":"line","id":7,"kind":"line"}`, `{"id":7,"kind":"line"}`, func() any { return new(jsonTagged) }},
		"unknown":                   {`{"n":1,"n":2}`, `{"n":2}`, func() any { return new(any) }},
		"unknown の中の配列の中":           {`[1,{"a":[{"n":1,"n":2}]}]`, `[1,{"a":[{"n":2}]}]`, func() any { return new(any) }},
		"フィールドの unknown":            {order("data", `{"n":1,"n":2}`), order("data", `{"n":2}`), func() any { return new(jsonOrder) }},
		"配列の要素の unknown":            {`[1,{"n":1,"n":2}]`, `[1,{"n":2}]`, func() any { return new([]any) }},
	} {
		got, want := c.into(), c.into()
		if err := UnmarshalJSON([]byte(c.same), want); err != nil {
			t.Fatalf("%s: 前の値を消した JSON が読めない: %v（入力 %s）", name, err, c.same)
		}
		if err := UnmarshalJSON([]byte(c.in), got); err != nil || !reflect.DeepEqual(got, want) {
			t.Errorf("%s: 読んだ値 = %#v, %v, want %#v（入力 %s）", name, reflect.ValueOf(got).Elem().Interface(), err, reflect.ValueOf(want).Elem().Interface(), c.in)
		}
	}
	// 後の値が、どのアームの値でもなければ、読めない値
	var tagged0 jsonTagged
	if err := UnmarshalJSON([]byte(`{"kind":"line","kind":"zzz","id":7}`), &tagged0); err == nil {
		t.Errorf("印のキーの後の値が、どのアームの値でもない: 読めてしまった: %#v", tagged0)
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
		// 比べる相手は、数を json.Number で読む encoding/json（unknown の中の数の読み方。決定 GO_ADR64）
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
// GO_ADR64）: float64 が正確に持てない数（2^53 を超える整数）も、読んで書くと、同じ字の並びに戻る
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

// 約束 Base.JSON の int と duration の行（決定 LANG_ADR80）。plugins/rust/runtime の src/json.rs の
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
