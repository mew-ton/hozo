// 生成したコードの振る舞いのテスト（docs/testing.md「単体テスト」の `plugins/go`）: 言語の基底への約束（plugins/language/spec/language.hozo の
// language.contracts.Base）。基底が出した型の値を、パッケージ runtime の MarshalJSON と UnmarshalJSON で、JSON に書き、JSON から読む。
//
//   - Base.JSON: 値の JSON の形（TestValues。整数は TestIntegers、数でない float は TestNonFiniteFloats）、リテラルの型のフィールド（TestLiteralFields。数のリテラルとの比べは TestLiteralNumbers）、元が日時の scalar（TestScalars。datetime の小数部は TestDatetimeFraction、形は TestDatetimeForm）、
//     unknown（TestUnknown。中の数は TestUnknownNumbers）、省略可能でないフィールドのキーがない JSON と、省略可能でない位置の null（TestRequiredFields）、
//     値のない省略可能な配列とインデックスの model と、空の値の区別（TestEmptyIsNotAbsent）。
//   - Base.UnionJSON: アームの値を、そのまま書き、読むときは、決め手のキー、印、リテラルの値で、アームを決める（TestUnionArms）。
//     省略可能、配列、インデックスの model の中でも（TestUnionInside）。JSON から読めない union は、書けるが、読めない
//     （TestUnreadableUnion）。
//
// plugins/go の要求のテスト（TestRequirements の JSON、UnionJSON）が、生成したコードのモジュールのルートに置いて走らせる。
package behavior

import (
	encjson "encoding/json"
	"math"
	"reflect"
	"strings"
	"testing"
	"time"

	"example.com/app/gen/app"
	"example.com/app/gen/shape"
	"github.com/mew-ton/hozo/plugins/go/runtime"
)

func ptr[T any](v T) *T { return &v }

// drawing は、すべてのフィールドに値を持つ Drawing と、その JSON（フィールドの順。リテラルの型のフィールドは、仕様の位置）。
func drawing() (app.Drawing, string) {
	d := app.Drawing{
		Title:  "t",
		Main:   app.Dot{X: 1, Y: 2},
		Extra:  app.FigureCircle{Value: shape.Circle{Radius: 1.5}},
		All:    []app.Figure{app.FigureBox{Value: shape.Box{Width: 2, Height: 3}}, app.FigureText{Text: "a"}},
		Named:  app.FiguresByName{"dot": app.Dot{X: 3, Y: 4}},
		Type:   app.ListType{Of: app.CoreType{Name: "int"}},
		Amount: app.AmountHalf{},
		At:     app.Stamp(time.Date(2026, 1, 2, 3, 4, 5, 0, time.UTC)),
		Moment: ptr(app.Moment(time.Date(2026, 5, 6, 7, 8, 9, 0, time.UTC))),
		Day:    app.Day(runtime.NewDate(2026, 11, 21)),
		Clock:  app.Clock(runtime.NewTimeOfDay(9, 30, 0, 0)),
		Size:   7,
		Data:   map[string]any{"k": []any{encjson.Number("1"), "a"}},
	}
	json := `{"title":"t","version":2,"main":{"x":1,"y":2},"extra":{"radius":1.5},` +
		`"all":[{"width":2,"height":3},{"text":"a"}],"named":{"dot":{"x":3,"y":4}},` +
		`"type":{"kind":"list","of":{"kind":"core","name":"int"}},"amount":0.5,` +
		`"at":"2026-01-02T03:04:05Z","moment":"2026-05-06T07:08:09Z","day":"2026-11-21","clock":"09:30:00",` +
		`"size":7,"data":{"k":[1,"a"]},"sealed":true}`
	return d, json
}

func marshal(t *testing.T, v any) string {
	t.Helper()
	data, err := runtime.MarshalJSON(v)
	if err != nil {
		t.Fatalf("MarshalJSON(%#v): %v", v, err)
	}
	return string(data)
}

// 値の JSON: model はオブジェクト（キーはフィールド名、並びはフィールドの順）。省略可能で値がなければ、キーを省く。読めば、同じ値に戻る
func TestValues(t *testing.T) {
	want, text := drawing()
	if got := marshal(t, want); got != text {
		t.Errorf("書いた JSON = %s\nwant %s", got, text)
	}
	var got app.Drawing
	if err := runtime.UnmarshalJSON([]byte(text), &got); err != nil {
		t.Fatal(err)
	}
	if !reflect.DeepEqual(got, want) {
		t.Errorf("読んだ値 = %#v\nwant %#v", got, want)
	}

	// unknown の中の数は、json.Number: float64 が正確に持てない整数も、読んで書くと、変わらない（決定 GO_ADR90）
	big := strings.Replace(text, `"data":{"k":[1,"a"]}`, `"data":{"k":[9007199254740993,"a"]}`, 1)
	var exact app.Drawing
	if err := runtime.UnmarshalJSON([]byte(big), &exact); err != nil {
		t.Fatal(err)
	}
	if k := exact.Data.(map[string]any)["k"].([]any)[0]; k != encjson.Number("9007199254740993") {
		t.Errorf("unknown の中の数 = %#v（json.Number の 9007199254740993 のはず）", k)
	}
	if again := marshal(t, exact); again != big {
		t.Errorf("読んで書いた JSON = %s\nwant %s", again, big)
	}

	// 省略可能なフィールドは、値がなければ、キーを省く。読む側は、キーがないことと null を、どちらも「ない」と読む
	want.Extra, want.Moment, want.Data = nil, nil, nil
	short := marshal(t, want)
	for _, key := range []string{`"extra"`, `"moment"`, `"data"`} {
		if strings.Contains(short, key) {
			t.Errorf("値のない省略可能なフィールド %s のキーを書いた: %s", key, short)
		}
	}
	for _, in := range []string{short, strings.Replace(short, `"main"`, `"extra":null,"moment":null,"data":null,"main"`, 1)} {
		var back app.Drawing
		if err := runtime.UnmarshalJSON([]byte(in), &back); err != nil || !reflect.DeepEqual(back, want) {
			t.Errorf("読んだ値 = %#v, %v\nwant %#v（入力 %s）", back, err, want, in)
		}
	}

	// 読む側は、知らないキーを無視する。配列の null は、空の配列
	in := strings.Replace(strings.Replace(short, `"all":[{"width":2,"height":3},{"text":"a"}]`, `"all":null`, 1), `{"title"`, `{"future":1,"title"`, 1)
	var back app.Drawing
	if err := runtime.UnmarshalJSON([]byte(in), &back); err != nil || len(back.All) != 0 || back.Title != "t" {
		t.Errorf("読んだ値 = %#v, %v（入力 %s）", back, err, in)
	}
}

// 値がないことと、空の値（空の配列、空のインデックスの model）は、別の値: 値のない T[]? と、省略可能なインデックスの model は、
// キーを省き、空の値は、キーと [] と {} を書く。どちらも、読むと、同じ値に戻る（値のない Go の値は nil、空の値は、長さ 0 の nil でない値）。
// null は、「ない」
func TestEmptyIsNotAbsent(t *testing.T) {
	for _, c := range []struct {
		name string
		bag  app.Bag
		json string
	}{
		{"値がない", app.Bag{}, `{}`},
		{"空の値", app.Bag{Tags: []string{}, Counts: app.CountsByName{}}, `{"tags":[],"counts":{}}`},
		{"要素がある", app.Bag{Tags: []string{"a"}, Counts: app.CountsByName{"a": 1}}, `{"tags":["a"],"counts":{"a":1}}`},
	} {
		if got := marshal(t, c.bag); got != c.json {
			t.Errorf("%s: 書いた JSON = %s, want %s", c.name, got, c.json)
		}
		var back app.Bag
		if err := runtime.UnmarshalJSON([]byte(c.json), &back); err != nil {
			t.Fatalf("%s: %v", c.name, err)
		}
		if !reflect.DeepEqual(back, c.bag) { // reflect.DeepEqual は、nil と、長さ 0 の nil でない値を、別に見る
			t.Errorf("%s: 読んだ値 = %#v, want %#v", c.name, back, c.bag)
		}
	}
	var back app.Bag
	if err := runtime.UnmarshalJSON([]byte(`{"tags":null,"counts":null}`), &back); err != nil || back.Tags != nil || back.Counts != nil {
		t.Errorf("null の読んだ値 = %#v, %v（値がない、のはず）", back, err)
	}
}

// 省略可能でないフィールドのキーがなければ、読めない値。フィールドの型によらない（核の型、scalar、model、union、インデックスの
// model、配列）。union のアームの model の中でも、同じ。値が null のときは、nil を持てない Go の型（核の型、scalar、model）なら、
// 読めない値で、配列は、空の配列
func TestRequiredFields(t *testing.T) {
	_, text := drawing()
	fields := []struct{ key, value string }{
		{"title", `"t"`},
		{"main", `{"x":1,"y":2}`},
		{"all", `[{"width":2,"height":3},{"text":"a"}]`},
		{"named", `{"dot":{"x":3,"y":4}}`},
		{"type", `{"kind":"list","of":{"kind":"core","name":"int"}}`},
		{"amount", `0.5`},
		{"at", `"2026-01-02T03:04:05Z"`},
		{"day", `"2026-11-21"`},
		{"clock", `"09:30:00"`},
		{"size", `7`},
	}
	for _, f := range fields {
		pair := `"` + f.key + `":` + f.value + `,`
		if !strings.Contains(text, pair) {
			t.Fatalf("テストの入力に %s がない", pair)
		}
		var d app.Drawing
		missing := strings.Replace(text, pair, ``, 1)
		if err := runtime.UnmarshalJSON([]byte(missing), &d); err == nil {
			t.Errorf("キー %s がないのに、読めた（入力 %s）", f.key, missing)
		}
		d = app.Drawing{}
		null := strings.Replace(text, pair, `"`+f.key+`":null,`, 1)
		err := runtime.UnmarshalJSON([]byte(null), &d)
		switch f.key {
		case "all":
			if err != nil || len(d.All) != 0 {
				t.Errorf("配列の null は、空の配列: %#v, %v", d.All, err)
			}
		case "main", "named", "type", "amount":
			// union と、インデックスの model は、Go では、省略可能でなくても nil を持てる型: null は、nil（plugins/go/spec/go.hozo の
			// Requirement.GO_REQ5 の「読む側の決まり」。約束 Base.JSON を、ここだけ、満たしていない）
			if err != nil || d.Main != nil && f.key == "main" || d.Named != nil && f.key == "named" || d.Type != nil && f.key == "type" || d.Amount != nil && f.key == "amount" {
				t.Errorf("キー %s の null は、nil: %#v, %v", f.key, d, err)
			}
		default:
			if err == nil {
				t.Errorf("キー %s の値が null なのに、読めた（入力 %s）", f.key, null)
			}
		}
	}
	// 中の model（union のアーム、配列の要素、インデックスの model の値、印で見分ける union のアーム）でも、同じ
	for name, in := range map[string]string{
		"union のアームの model":        strings.Replace(text, `"main":{"x":1,"y":2}`, `"main":{"x":1}`, 1),
		"包む型のアームの model":           strings.Replace(text, `{"width":2,"height":3}`, `{"width":2}`, 1),
		"インデックスの model の値":         strings.Replace(text, `{"x":3,"y":4}`, `{"y":4}`, 1),
		"印で見分ける union のアームの model": strings.Replace(text, `{"kind":"core","name":"int"}`, `{"kind":"core"}`, 1),
		"model の配列の要素が null":       `[{"x":1,"y":2},null]`,
	} {
		var d app.Drawing
		var dots []app.Dot
		into := any(&d)
		if strings.HasPrefix(in, "[") {
			into = &dots
		}
		if err := runtime.UnmarshalJSON([]byte(in), into); err == nil {
			t.Errorf("%s: 読めてしまった（入力 %s）", name, in)
		}
	}
	// 省略可能なフィールドは、union のアームの model の中でも、キーがなくてよい
	var f app.Figure
	if err := runtime.UnmarshalJSON([]byte(`{"radius":2}`), &f); err != nil || !reflect.DeepEqual(f, app.Figure(app.FigureCircle{Value: shape.Circle{Radius: 2}})) {
		t.Errorf("読んだ値 = %#v, %v", f, err)
	}
	// model を読む先に、null は、読めない値
	var dot app.Dot
	if err := runtime.UnmarshalJSON([]byte(`null`), &dot); err == nil {
		t.Errorf("null を、model として読めてしまった")
	}
}

// リテラルの型のフィールド: 書くときは、仕様の位置に、キーと値。読むときは、キーがないか、値が違えば、読めない値
// （数は、数として比べる: 2 と 2.0 は同じ）
func TestLiteralFields(t *testing.T) {
	_, text := drawing()
	for name, in := range map[string]string{
		"値が違う":   strings.Replace(text, `"version":2`, `"version":3`, 1),
		"キーがない":  strings.Replace(text, `"version":2,`, ``, 1),
		"型が違う":   strings.Replace(text, `"sealed":true`, `"sealed":"true"`, 1),
		"中の印が違う": strings.Replace(text, `"kind":"core"`, `"kind":"map"`, 1),
	} {
		var d app.Drawing
		if err := runtime.UnmarshalJSON([]byte(in), &d); err == nil {
			t.Errorf("%s: 読めてしまった（入力 %s）", name, in)
		}
	}
	var d app.Drawing
	if err := runtime.UnmarshalJSON([]byte(strings.Replace(text, `"version":2`, `"version":2.0`, 1)), &d); err != nil {
		t.Errorf("2.0 は、2 と同じ数: %v", err)
	}
}

// 元が日時の核の型の scalar（一段、二段、date、time）は、元の型の JSON。数の scalar も、元の型の JSON
func TestScalars(t *testing.T) {
	for _, c := range []struct {
		value any
		want  string
		into  func() any
	}{
		{app.Stamp(time.Date(2026, 1, 2, 3, 4, 5, 5e8, time.UTC)), `"2026-01-02T03:04:05.5Z"`, func() any { return new(app.Stamp) }},
		{app.Moment(time.Date(2026, 1, 2, 3, 4, 5, 0, time.UTC)), `"2026-01-02T03:04:05Z"`, func() any { return new(app.Moment) }},
		{app.Day(runtime.NewDate(2026, 11, 21)), `"2026-11-21"`, func() any { return new(app.Day) }},
		{app.Clock(runtime.NewTimeOfDay(9, 30, 0, 25e7)), `"09:30:00.25"`, func() any { return new(app.Clock) }},
		{app.Size(3), `3`, func() any { return new(app.Size) }},
		{[]app.Day{app.Day(runtime.NewDate(2026, 1, 1))}, `["2026-01-01"]`, func() any { return new([]app.Day) }},
	} {
		if got := marshal(t, c.value); got != c.want {
			t.Errorf("MarshalJSON(%#v) = %s, want %s", c.value, got, c.want)
		}
		back := c.into()
		if err := runtime.UnmarshalJSON([]byte(c.want), back); err != nil || !reflect.DeepEqual(reflect.ValueOf(back).Elem().Interface(), c.value) {
			t.Errorf("UnmarshalJSON(%s) = %#v, %v, want %#v", c.want, reflect.ValueOf(back).Elem().Interface(), err, c.value)
		}
	}
}

// 約束 Base.JSON の datetime の行。plugins/rust の入力 types の behavior.rs の datetime_fractions_have_at_most_nine_digits と、同じ値
func TestDatetimeFraction(t *testing.T) {
	_, whole := drawing()
	for in, ok := range map[string]bool{`"2026-01-02T03:04:05.123456789Z"`: true, `"2026-01-02T03:04:05.1234567890Z"`: false,
		`"2026-01-02T03:04:05.1234567891+09:00"`: false} {
		var d app.Drawing
		err := runtime.UnmarshalJSON([]byte(strings.Replace(whole, `"at":"2026-01-02T03:04:05Z"`, `"at":`+in, 1)), &d)
		if (err == nil) != ok {
			t.Errorf("at = %s: %v", in, err)
		}
		var stamp app.Stamp
		if err := runtime.UnmarshalJSON([]byte(in), &stamp); (err == nil) != ok {
			t.Errorf("Stamp %s: %v", in, err)
		}
	}
}

// 約束 Base.JSON の datetime の行（決定 LANG_ADR161）: RFC 3339 でない形と、小文字の t、z、秒の 60 は、読めない値。
// plugins/rust の入力 types の behavior.rs の datetime_outside_the_form_is_unreadable と、同じ値
func TestDatetimeForm(t *testing.T) {
	_, whole := drawing()
	for _, in := range []string{`"2024-01-02T03:04:05,5Z"`, `"2024-01-02T3:04:05Z"`, `"2024-01-02T03:04:05+09:60"`, `"2024-01-02T03:04:05+24:00"`, `"2024-01-02t03:04:05z"`, `"2024-01-02T03:04:60Z"`} {
		var d app.Drawing
		if err := runtime.UnmarshalJSON([]byte(strings.Replace(whole, `"at":"2026-01-02T03:04:05Z"`, `"at":`+in, 1)), &d); err == nil {
			t.Errorf("at = %s: 読めない値でない", in)
		}
		var stamp app.Stamp
		if err := runtime.UnmarshalJSON([]byte(in), &stamp); err == nil {
			t.Errorf("Stamp %s: 読めない値でない", in)
		}
	}
}

// 約束 Base.JSON の float の行（決定 LANG_ADR159）。plugins/rust の入力 types の behavior.rs の non_finite_floats_cannot_be_written
// と、同じ値
func TestNonFiniteFloats(t *testing.T) {
	d, whole := drawing()
	for _, f := range []float64{math.NaN(), math.Inf(1), math.Inf(-1)} {
		d.Extra = app.FigureCircle{Value: shape.Circle{Radius: f}}
		if out, err := runtime.MarshalJSON(d); err == nil {
			t.Errorf("radius = %v を書いた JSON が %s（失敗しない）", f, out)
		}
	}
	for _, in := range []string{`1e400`, `-1e400`} {
		var back app.Drawing
		if err := runtime.UnmarshalJSON([]byte(strings.Replace(whole, `"radius":1.5`, `"radius":`+in, 1)), &back); err == nil {
			t.Errorf("radius = %s: 読めない値でない", in)
		}
	}
}

// unknown は、どんな JSON の値でも、そのまま
func TestUnknown(t *testing.T) {
	d, _ := drawing()
	for _, value := range []string{`"text"`, `1.5`, `true`, `[1,"a"]`, `{"k":{"n":1}}`} {
		var data any
		if err := runtime.UnmarshalJSON([]byte(value), &data); err != nil {
			t.Fatal(err)
		}
		d.Data = data
		if got := marshal(t, d); !strings.Contains(got, `"data":`+value+`,`) {
			t.Errorf("data = %s を書いた JSON が %s", value, got)
		}
	}
}

// 約束 Base.JSON の int の行（決定 LANG_ADR158）。plugins/rust の入力 types の behavior.rs の integers_read_only_the_integer_form と、
// 同じ値
func TestIntegers(t *testing.T) {
	for in, want := range map[string]int64{`-0`: 0, `0`: 0, `9223372036854775807`: 9223372036854775807, `-9223372036854775808`: -9223372036854775808} {
		var d app.Dot
		if err := runtime.UnmarshalJSON([]byte(`{"x":`+in+`,"y":1}`), &d); err != nil || d.X != want {
			t.Errorf("x = %s: %#v, %v", in, d, err)
		}
		var size app.Size
		if err := runtime.UnmarshalJSON([]byte(in), &size); err != nil || int64(size) != want {
			t.Errorf("Size %s: %d, %v", in, size, err)
		}
	}
	for _, in := range []string{`-0.0`, `0.0`, `1.0`, `1e2`, `-0e0`, `9223372036854775808`, `-9223372036854775809`, `"1"`} {
		var d app.Dot
		if err := runtime.UnmarshalJSON([]byte(`{"x":`+in+`,"y":1}`), &d); err == nil {
			t.Errorf("x = %s: %#v（読めない値でない）", in, d)
		}
		var size app.Size
		if err := runtime.UnmarshalJSON([]byte(in), &size); err == nil {
			t.Errorf("Size %s: %d（読めない値でない）", in, size)
		}
	}
}

// unknown の中の数は、読んで書いても、字の並びが変わらない。変わってよいのは、指数の書き方（E と e、指数の前の +）だけ
// （決定 LANG_ADR157）。plugins/rust の入力 types の behavior.rs の unknown_numbers_keep_their_digits と、同じ値
func TestUnknownNumbers(t *testing.T) {
	_, whole := drawing()
	exponent := func(s string) string { return strings.ReplaceAll(strings.ReplaceAll(s, "E", "e"), "e+", "e") }
	for _, value := range []string{`123456789012345678901234567890`, `-9223372036854775809`, `9007199254740993`, `1e400`, `1E+2`,
		`1e-400`, `0.10`, `-0`, `-0.0`, `[2.50,{"n":1.0}]`} {
		in := strings.Replace(whole, `"data":{"k":[1,"a"]}`, `"data":`+value, 1)
		var back app.Drawing
		if err := runtime.UnmarshalJSON([]byte(in), &back); err != nil {
			t.Errorf("data = %s: %v", value, err)
			continue
		}
		if got := marshal(t, back); exponent(got) != exponent(in) {
			t.Errorf("data = %s を読んで書いた JSON が %s", value, got)
		}
	}
}

// 約束 Base.JSON の、リテラルの型の行（決定 LANG_ADR160）。plugins/rust の入力 unions の behavior.rs の
// literal_numbers_are_compared_exactly と、同じ値
func TestLiteralNumbers(t *testing.T) {
	_, whole := drawing()
	for in, ok := range map[string]bool{`0.5`: true, `0.50`: true, `5E-1`: true, `0.50000000000000001`: false, `0.6`: false} {
		var a app.Amount
		if err := runtime.UnmarshalJSON([]byte(in), &a); (err == nil) != ok || ok && a != app.Amount(app.AmountHalf{}) {
			t.Errorf("Amount %s: %#v, %v", in, a, err)
		}
	}
	for in, ok := range map[string]bool{`2`: true, `2.0`: true, `2e0`: true, `20e-1`: true, `2.0000000000000001`: false, `3`: false} {
		var d app.Drawing
		if err := runtime.UnmarshalJSON([]byte(strings.Replace(whole, `"version":2`, `"version":`+in, 1)), &d); (err == nil) != ok {
			t.Errorf("version = %s: %v", in, err)
		}
	}
}

// union: アームの値の JSON を、そのまま書く（どのアームかを言うキーは、足さない）。読むときは、決め手のキー、印、リテラルの値で、アームを決める
func TestUnionArms(t *testing.T) {
	for _, c := range []struct {
		name  string
		value any
		json  string
		into  func() any
	}{
		{"この名前空間の model（包まない）", app.Figure(app.Dot{X: 1, Y: 2}), `{"x":1,"y":2}`, func() any { return new(app.Figure) }},
		{"別の名前空間の model（包む型）", app.Figure(app.FigureCircle{Value: shape.Circle{Radius: 2, Label: ptr("c")}}), `{"radius":2,"label":"c"}`, func() any { return new(app.Figure) }},
		{"その場で書いた model", app.Figure(app.FigureText{Text: "a", Size: ptr(int64(3))}), `{"text":"a","size":3}`, func() any { return new(app.Figure) }},
		{"印（kind）", app.Type(app.CoreType{Name: "int"}), `{"kind":"core","name":"int"}`, func() any { return new(app.Type) }},
		{"印の中の、印", app.Type(app.ListType{Of: app.ListType{Of: app.CoreType{Name: "s"}}}), `{"kind":"list","of":{"kind":"list","of":{"kind":"core","name":"s"}}}`, func() any { return new(app.Type) }},
		{"リテラルの型のアーム（文字列）", app.Amount(app.AmountNone{}), `"none"`, func() any { return new(app.Amount) }},
		{"リテラルの型のアーム（小数）", app.Amount(app.AmountHalf{}), `0.5`, func() any { return new(app.Amount) }},
		{"リテラルの型のアーム（真偽）", app.Amount(app.AmountAll{}), `true`, func() any { return new(app.Amount) }},
		{"リテラルの型のアームを持つ union の、model のアーム", app.Amount(app.Count{N: 4}), `{"n":4}`, func() any { return new(app.Amount) }},
	} {
		t.Run(c.name, func(t *testing.T) {
			if got := marshal(t, c.value); got != c.json {
				t.Errorf("書いた JSON = %s, want %s", got, c.json)
			}
			back := c.into()
			if err := runtime.UnmarshalJSON([]byte(c.json), back); err != nil {
				t.Fatal(err)
			}
			if got := reflect.ValueOf(back).Elem().Interface(); !reflect.DeepEqual(got, c.value) {
				t.Errorf("読んだ値 = %#v, want %#v", got, c.value)
			}
		})
	}
	// アームを決められない JSON は、読めない値
	for name, c := range map[string]struct {
		json string
		into any
	}{
		"どのアームの決め手もない":       {`{"label":"x"}`, new(app.Figure)},
		"二つのアームの決め手がある":      {`{"x":1,"y":2,"radius":3}`, new(app.Figure)},
		"オブジェクトでない":          {`"dot"`, new(app.Figure)},
		"印のキーがない":            {`{"name":"int"}`, new(app.Type)},
		"印が、どのアームの値とも違う":     {`{"kind":"map"}`, new(app.Type)},
		"どのリテラルの型のアームの値でもない": {`"all"`, new(app.Amount)},
		"配列": {`[1]`, new(app.Amount)},
	} {
		if err := runtime.UnmarshalJSON([]byte(c.json), c.into); err == nil {
			t.Errorf("%s: 読めてしまった（入力 %s）", name, c.json)
		}
	}
}

// 省略可能な union、配列の要素、インデックスの model の値でも、同じ
func TestUnionInside(t *testing.T) {
	want, text := drawing()
	var got app.Drawing
	if err := runtime.UnmarshalJSON([]byte(text), &got); err != nil {
		t.Fatal(err)
	}
	if !reflect.DeepEqual(got.Extra, want.Extra) || !reflect.DeepEqual(got.All, want.All) || !reflect.DeepEqual(got.Named, want.Named) {
		t.Errorf("読んだ extra、all、named = %#v、%#v、%#v", got.Extra, got.All, got.Named)
	}
	// 中の union のアームを決められなければ、全体が、読めない値
	for _, in := range []string{
		strings.Replace(text, `{"text":"a"}`, `{"label":"a"}`, 1),
		strings.Replace(text, `"dot":{"x":3,"y":4}`, `"dot":{}`, 1),
		strings.Replace(text, `"extra":{"radius":1.5}`, `"extra":1`, 1),
	} {
		var d app.Drawing
		if err := runtime.UnmarshalJSON([]byte(in), &d); err == nil {
			t.Errorf("読めてしまった（入力 %s）", in)
		}
	}
}

// JSON から読めない union（アームが、model でも、リテラルの型でもない）は、書けるが、読めない
func TestUnreadableUnion(t *testing.T) {
	if got := marshal(t, app.Note{Loose: app.LooseText{Value: "a"}}); got != `{"loose":"a"}` {
		t.Errorf("書いた JSON = %s, want {\"loose\":\"a\"}", got)
	}
	if got := marshal(t, app.Note{Loose: app.LooseNumber{Value: 2}}); got != `{"loose":2}` {
		t.Errorf("書いた JSON = %s, want {\"loose\":2}", got)
	}
	for _, in := range []string{`{"loose":"a"}`, `{"loose":2}`, `{"loose":{}}`} {
		var n app.Note
		if err := runtime.UnmarshalJSON([]byte(in), &n); err == nil {
			t.Errorf("読めてしまった（入力 %s）", in)
		}
	}
}
