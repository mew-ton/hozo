package runtime

import (
	"bytes"
	"encoding"
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"reflect"
	"strconv"
	"strings"
	"sync"
	"time"
	"unicode/utf8"
)

// このファイルは、基底 go が出した型の値の、JSON の読み書き（plugins/go/spec/go.hozo の Requirement.GO_REQ5。形の約束は
// plugins/language/spec/language.hozo の language.contracts.Base）。Go の標準の encoding/json が、基底の型の形のために、
// そのままでは読み書きできないものを、補う: union（Go では、インターフェース。アームの一覧を持たない）、リテラルの型の
// フィールド（Go の構造体は、持たない）、元が日時の核の型の scalar（元の型の JSON の読み書きを、受け継がない）。
// 何が union で、何がアームかは、基底が出したパッケージが、自分の表を、init で登録する（RegisterJSON*）。
// 読む側は、encoding/json と違い、省略可能でないフィールドのキーがない JSON と、省略可能でない位置の null を、読めない値にする
// （UnmarshalJSON）。同じキーを二度持つオブジェクトも、読めない値にする（決定 GO_ADR80）。

// JSONArm は、union のアーム一つ: 値として持つ Go の型と、JSON から読むときの見分け方。Keys は、決め手（そのアームだけが持つ、
// 省略可能でないフィールドの、JSON のキー）。Tag と Value は、印のキーと、そのアームの印の JSON。Tag がなく、Value だけなら、
// リテラルの型のアームで、Value は、その値の JSON。Wrap は、包む型（中身は、フィールド Value）。
type JSONArm struct {
	Type  reflect.Type
	Keys  []string
	Tag   string
	Value string
	Wrap  bool
}

// JSONConst は、リテラルの型のフィールド一つ: JSON のキーと、値の JSON。At は、その前にある、Go の項目の数（書く位置）。
type JSONConst struct {
	At    int
	Key   string
	Value string
}

// 登録された表。登録は、パッケージの init（プログラムの始まり）だけなので、読むときに、鍵は要らない。
var (
	jsonUnions  = map[reflect.Type][]JSONArm{}
	jsonConsts  = map[reflect.Type][]JSONConst{}
	jsonScalars = map[reflect.Type]reflect.Type{}
)

// RegisterJSONUnion は、union の Go のインターフェースの型 union の、アームの並び（union の宣言の順）を登録する。基底が出した
// パッケージの init が呼ぶ。
func RegisterJSONUnion(union reflect.Type, arms []JSONArm) {
	jsonUnions[union] = arms
	jsonForget()
}

// RegisterJSONConsts は、リテラルの型のフィールドを持つ model の構造体の型 model の、そのフィールドの並び（フィールドの順）を登録する。
func RegisterJSONConsts(model reflect.Type, consts []JSONConst) {
	jsonConsts[model] = consts
	jsonForget()
}

// RegisterJSONScalar は、元が日時の核の型の scalar の型 scalar の、元の型 base を登録する。JSON では、元の型の JSON で読み書きする。
func RegisterJSONScalar(scalar, base reflect.Type) {
	jsonScalars[scalar] = base
	jsonForget()
}

// JSONUnionOf は、union の Go のインターフェースの型 union に登録した、アームの並び（union の宣言の順）。登録がなければ ok は偽。
// 登録した表を読む道具（JSON Schema を作るものなど）のための口。戻り値は、書き換えない。
func JSONUnionOf(union reflect.Type) (arms []JSONArm, ok bool) {
	arms, ok = jsonUnions[union]
	return arms, ok
}

// JSONConstsOf は、model の構造体の型 model に登録した、リテラルの型のフィールドの並び。登録がなければ nil。戻り値は、書き換えない。
func JSONConstsOf(model reflect.Type) []JSONConst { return jsonConsts[model] }

// UnmarshalJSON は、JSON の data を、dst（ポインタ）の指す先に読む。どの型の値も、約束 language.contracts.Base.JSON の読み方で読む
// （plugins/go/spec/go.hozo の Requirement.GO_REQ5 の「読む側の決まり」。決定 GO_ADR79）。読めない値は、error。
//   - 省略可能でないフィールド（タグに omitempty のないフィールド）は、キーがなければ、読めない値。省略可能なフィールド
//     （タグに omitempty のあるフィールド）は、キーがなければ、値がない（零値のまま）。
//   - null は、位置の Go の型で決める（フィールドの値、配列の要素、インデックスの model の値、dst の指す先そのもの、どれでも）:
//     ポインタは nil、配列は空。any、union のインターフェース、マップは、nil（Go では、省略可能でなくても、値のない nil を
//     持てる型で、MarshalJSON は、その nil を、null か {} と書く）。そのほかの型は、読めない値。
//   - union は、アームの値の JSON、そのままで、どのアームかは、リテラルの型のアームなら、値で、model のアームなら、印の値か、
//     決め手のキーで決める。リテラルの型のフィールドは、キーがないか、値が違えば、読めない値。
//   - キーは、タグの名前と、大文字と小文字を区別して比べる。知らないキーは、無視する。
//   - 同じキーを二度持つオブジェクトは、読めない値（決定 GO_ADR80）: 自分で辿るオブジェクト（構造体、インデックスの model、union の
//     アーム）は、キーと値に分けるときに確かめる（jsonSplit。無視するキーも。無視するキーの値の中は、見ない）。any（unknown）の
//     値は、encoding/json に渡す前に、中のオブジェクトを、入れ子の中まで確かめる（jsonUnique）。
//   - any（unknown）の値の中の数は、json.Number（JSON に書かれた字の並びのまま）で読む。オブジェクトは map[string]any、配列は
//     []any、文字列は string、真偽は bool（決定 GO_ADR90）。MarshalJSON は、json.Number を、持っている字の並びのまま書く。
//
// encoding/json に渡すのは、文字列、数、真偽、自分の読み方を持つ型（日時の型）の値と、any（unknown）の値の全体。基底が出さない形
// （バイト列、固定長の配列）も、そのまま渡す: 固定長の配列の中の any（[N]any）は、encoding/json の読み方のままで、数は float64。
func UnmarshalJSON(data []byte, dst any) error {
	// JSON として正しいことを、初めに一度だけ確かめる: オブジェクトを分ける jsonSplit と jsonUnique は、正しい JSON だけを読める
	if !json.Valid(data) {
		// 誤りの場所を言う error は、encoding/json に作らせる
		var probe json.RawMessage
		if err := json.Unmarshal(data, &probe); err != nil {
			return err
		}
		return errors.New("invalid JSON")
	}
	if err := jsonCheckText(data); err != nil {
		return err
	}
	return jsonDecode(data, reflect.ValueOf(dst).Elem(), false)
}

// jsonMaxDepth は、読める入れ子（配列とオブジェクト）の深さの上限（約束 Base.JSON。決定 LANG_ADR167）。
const jsonMaxDepth = 128

// jsonCheckText は、正しい JSON の全体の字を見て、128 段を超える入れ子と、片方だけのサロゲート（対にせずに逃がした
// \ud800〜\udfff）を、error にする（約束 Base.JSON の「読めない JSON の字」）。encoding/json に渡す値の中も、無視するキーの値の中も、
// ここで見る。encoding/json は、片方だけのサロゲートを U+FFFD に置き換え、入れ子を 10000 段まで読むので。
// json.Valid を通った data だけを渡す: 閉じる " と、\\u の後ろの 4 字があることを前提に、範囲を確かめずに読む。
func jsonCheckText(data []byte) error {
	depth := 0
	for i := 0; i < len(data); i++ {
		switch data[i] {
		case '[', '{':
			if depth++; depth > jsonMaxDepth {
				return fmt.Errorf("JSON nested deeper than %d levels", jsonMaxDepth)
			}
		case ']', '}':
			depth--
		case '"':
			for i++; data[i] != '"'; i++ {
				if data[i] != '\\' {
					continue
				}
				i++
				if data[i] != 'u' {
					continue
				}
				r := jsonHex4(data[i+1:])
				i += 4
				if r < 0xD800 || r > 0xDFFF {
					continue
				}
				// 上のサロゲートの直後に、逃がした下のサロゲートが続くときだけ、対
				if r <= 0xDBFF && i+6 < len(data) && data[i+1] == '\\' && data[i+2] == 'u' {
					if low := jsonHex4(data[i+3:]); low >= 0xDC00 && low <= 0xDFFF {
						i += 6
						continue
					}
				}
				return fmt.Errorf("lone surrogate \\u%04x in JSON string", r)
			}
		}
	}
	return nil
}

// jsonHex4 は、正しい JSON の \u の後ろの、16 進の 4 字の値。
func jsonHex4(b []byte) rune {
	var r rune
	for _, c := range b[:4] {
		switch {
		case c >= '0' && c <= '9':
			r = r<<4 | rune(c-'0')
		case c >= 'a' && c <= 'f':
			r = r<<4 | rune(c-'a'+10)
		default:
			r = r<<4 | rune(c-'A'+10)
		}
	}
	return r
}

// MarshalJSON は、v を JSON にする。union は、アームの値の JSON、そのまま（包む型は、その Value。リテラルの型のアームは、その値）。
// リテラルの型のフィールドは、仕様のフィールドの順の位置に、キーと値を足す。
func MarshalJSON(v any) ([]byte, error) {
	if v == nil {
		return []byte("null"), nil
	}
	return jsonEncode(reflect.ValueOf(v))
}

// jsonNilable は、型 t が、null を、値がないこと（nil か、空の配列）として読む型か: ポインタ（省略可能な値）、配列（バイト列は、
// 除く）と、省略可能でなくても、値のない nil を持てる型（any、union のインターフェース、インデックスの model のマップ）。
func jsonNilable(t reflect.Type) bool {
	switch t.Kind() {
	case reflect.Pointer, reflect.Interface, reflect.Map:
		return true
	case reflect.Slice:
		return t.Elem().Kind() != reflect.Uint8
	}
	return false
}

// jsonSelf は、型 t が、JSON の読み方を、自分で持つか（time.Time、Date、TimeOfDay など）。持つ型の中は、辿らない。
func jsonSelf(t reflect.Type) bool {
	p := reflect.PointerTo(t)
	return p.Implements(reflect.TypeFor[json.Unmarshaler]()) || p.Implements(reflect.TypeFor[encoding.TextUnmarshaler]())
}

// jsonDecode は、JSON の data を、dst に読む。optional は、その位置が、省略可能なフィールドか（タグが言う）。null は、
// optional か、型が jsonNilable なら、値がないこと（零値）。どちらでもなければ、読めない値。
// 入れ子の段ごとに、中の JSON を読み直すので、深さに比例して遅くなる（未決: #446）。
func jsonDecode(data []byte, dst reflect.Value, optional bool) error {
	t := dst.Type()
	if string(bytes.TrimSpace(data)) == "null" {
		if !optional && !jsonNilable(t) {
			return fmt.Errorf("%s: null", t)
		}
		dst.SetZero()
		return nil
	}
	if base, ok := jsonScalars[t]; ok {
		// 日時の scalar: 元の型の JSON で読んで、scalar の型に変える
		if err := jsonDatetime(base, data); err != nil {
			return err
		}
		x := reflect.New(base)
		if err := json.Unmarshal(data, x.Interface()); err != nil {
			return err
		}
		dst.Set(x.Elem().Convert(t))
		return nil
	}
	if jsonSelf(t) {
		if err := jsonDatetime(t, data); err != nil {
			return err
		}
		return json.Unmarshal(data, dst.Addr().Interface())
	}
	switch t.Kind() {
	case reflect.Interface:
		arms, isUnion := jsonUnions[t]
		if !isUnion {
			// union でないインターフェース（unknown の any）: どんな JSON の値でも、そのまま。中のオブジェクトのキーは、先に確かめる
			if err := jsonUnique(data); err != nil {
				return err
			}
			// 数は、json.Number で読む（float64 にしない: 2^53 を超える整数が、読んで書くと、変わる。決定 GO_ADR90）
			dec := json.NewDecoder(bytes.NewReader(data))
			dec.UseNumber()
			return dec.Decode(dst.Addr().Interface())
		}
		found := -1
		obj, err := jsonSplit(data)
		if err != nil {
			if !errors.Is(err, errJSONNotObject) {
				return fmt.Errorf("union %s: %w", t, err)
			}
			// オブジェクトでない: リテラルの型のアームのうち、値が同じもの
			for i := range arms {
				if arms[i].Tag == "" && arms[i].Value != "" && jsonSame(data, arms[i].Value) {
					dst.Set(reflect.New(arms[i].Type).Elem())
					return nil
				}
			}
			return fmt.Errorf("union %s: no arm's value", t)
		}
		for i := range arms {
			if arms[i].Tag != "" {
				// 印で見分ける union: 印のキーの値が、同じアーム
				if raw, ok := obj[arms[i].Tag]; ok && found < 0 && jsonSame(raw, arms[i].Value) {
					found = i
				}
				continue
			}
			for _, k := range arms[i].Keys {
				if _, ok := obj[k]; !ok {
					continue
				}
				if found >= 0 && found != i {
					return fmt.Errorf("union %s: fields of two arms", t)
				}
				found = i
			}
		}
		if found < 0 {
			return fmt.Errorf("union %s: no arm's field", t)
		}
		v := reflect.New(arms[found].Type).Elem()
		into := v
		if arms[found].Wrap {
			into = v.Field(0)
		}
		if err := jsonDecode(data, into, false); err != nil {
			return err
		}
		dst.Set(v)
		return nil
	case reflect.Pointer:
		v := reflect.New(t.Elem())
		if err := jsonDecode(data, v.Elem(), false); err != nil {
			return err
		}
		dst.Set(v)
		return nil
	case reflect.Slice:
		if t.Elem().Kind() == reflect.Uint8 {
			// バイト列: encoding/json の読み方（base64 の文字列）
			return json.Unmarshal(data, dst.Addr().Interface())
		}
		var items []json.RawMessage
		if err := json.Unmarshal(data, &items); err != nil {
			return err
		}
		v := reflect.MakeSlice(t, len(items), len(items))
		for i := range items {
			if err := jsonDecode(items[i], v.Index(i), false); err != nil {
				return err
			}
		}
		dst.Set(v)
		return nil
	case reflect.Map:
		obj, err := jsonSplit(data)
		if err != nil {
			return fmt.Errorf("%s: %w", t, err)
		}
		if t.Key().Kind() == reflect.String && !reflect.PointerTo(t.Key()).Implements(reflect.TypeFor[encoding.TextUnmarshaler]()) {
			// インデックスの model: キーは、文字列（か、元が文字列の scalar）
			v := reflect.MakeMapWithSize(t, len(obj))
			for key, raw := range obj {
				item := reflect.New(t.Elem()).Elem()
				if err := jsonDecode(raw, item, false); err != nil {
					return err
				}
				v.SetMapIndex(reflect.ValueOf(key).Convert(t.Key()), item)
			}
			dst.Set(v)
			return nil
		}
		// 基底が出さない形（キーが、文字列でない）: キーは、encoding/json が読む
		raw := reflect.New(reflect.MapOf(t.Key(), reflect.TypeFor[json.RawMessage]()))
		if err := json.Unmarshal(data, raw.Interface()); err != nil {
			return err
		}
		v := reflect.MakeMapWithSize(t, raw.Elem().Len())
		for it := raw.Elem().MapRange(); it.Next(); {
			item := reflect.New(t.Elem()).Elem()
			if err := jsonDecode(it.Value().Bytes(), item, false); err != nil {
				return err
			}
			v.SetMapIndex(it.Key(), item)
		}
		dst.Set(v)
		return nil
	case reflect.Struct:
		obj, err := jsonSplit(data)
		if err != nil {
			return fmt.Errorf("%s: %w", t, err)
		}
		for _, c := range jsonConsts[t] {
			if raw, ok := obj[c.Key]; !ok || !jsonSame(raw, c.Value) {
				return fmt.Errorf("%s: field %s is not %s", t, c.Key, c.Value)
			}
		}
		for i := 0; i < t.NumField(); i++ {
			name, opts, _ := strings.Cut(t.Field(i).Tag.Get("json"), ",")
			if !t.Field(i).IsExported() || name == "-" {
				continue
			}
			if name == "" {
				name = t.Field(i).Name
			}
			// 省略可能かどうかは、基底が書いたタグが言う（plugins/go/spec/go.hozo の Requirement.GO_REQ3: 型が省略可能なら omitempty）
			optional := strings.Contains(opts, "omitempty")
			raw, ok := obj[name]
			if !ok {
				if !optional {
					return fmt.Errorf("%s: missing key %s", t, name)
				}
				dst.Field(i).SetZero()
				continue
			}
			if err := jsonDecode(raw, dst.Field(i), optional); err != nil {
				return fmt.Errorf("%s: key %s: %w", t, name, err)
			}
		}
		return nil
	}
	return json.Unmarshal(data, dst.Addr().Interface())
}

// jsonDatetime は、型 t が time.Time（datetime）なら、JSON の文字列 data が、約束 language.contracts.Base.JSON の datetime の行
// の形かを確かめる（どの欄を見るかは、jsonDatetimeForm）。time.Time の読み方は、この形の外（小数点のコンマ、
// 一桁の時、10 桁以上の小数部、+24:00 などの時刻帯）も読むので、先に確かめる。日付があるか、時、分、秒の範囲は、time.Time の
// 読み方が確かめる。ほかの型と、文字列でない data は、見ない（読めない値かは、encoding/json が決める）。
func jsonDatetime(t reflect.Type, data []byte) error {
	if t != reflect.TypeFor[time.Time]() {
		return nil
	}
	var text string
	if json.Unmarshal(data, &text) != nil {
		return nil
	}
	if !jsonDatetimeForm(text) {
		return fmt.Errorf("datetime %q: not the form of the contract (RFC 3339, upper-case T and Z, seconds up to 59)", text)
	}
	return nil
}

// jsonDatetimeForm は、text が、約束 language.contracts.Base.JSON の datetime の行の形か: 年月日と時刻の数字と区切り（layout）、
// 小数部、時刻帯の形と、時刻帯の時と分の範囲を見る。
func jsonDatetimeForm(text string) bool {
	// 年月日と時刻: 数字の位置と、区切りの位置
	const layout = "dddd-dd-ddTdd:dd:dd"
	if len(text) < len(layout) {
		return false
	}
	for i := range len(layout) {
		if c := text[i]; layout[i] == 'd' && (c < '0' || c > '9') || layout[i] != 'd' && c != layout[i] {
			return false
		}
	}
	rest := text[len(layout):]
	if strings.HasPrefix(rest, ".") {
		digits := 0
		for digits+1 < len(rest) && rest[digits+1] >= '0' && rest[digits+1] <= '9' {
			digits++
		}
		if digits == 0 || digits > 9 {
			return false
		}
		rest = rest[digits+1:]
	}
	if rest == "Z" {
		return true
	}
	if len(rest) != 6 || rest[0] != '+' && rest[0] != '-' || rest[3] != ':' {
		return false
	}
	for _, i := range []int{1, 2, 4, 5} {
		if rest[i] < '0' || rest[i] > '9' {
			return false
		}
	}
	hours, minutes := int(rest[1]-'0')*10+int(rest[2]-'0'), int(rest[4]-'0')*10+int(rest[5]-'0')
	return hours <= 23 && minutes <= 59
}

// errJSONNotObject は、jsonSplit に渡した JSON が、オブジェクトでないこと。
var errJSONNotObject = errors.New("not an object")

// jsonSplit は、JSON のオブジェクト data を、キーから、値の JSON（data の一部）への表に分ける。同じキーが二度あれば、error
// （比べるのは、JSON の文字列を読んだ後のキー）。値の中は、見ない。data は、正しい JSON（UnmarshalJSON が、初めに確かめる）。
// オブジェクトでなければ、errJSONNotObject。
func jsonSplit(data []byte) (map[string]json.RawMessage, error) {
	i := jsonSpace(data, 0)
	if i >= len(data) || data[i] != '{' {
		return nil, errJSONNotObject
	}
	obj := map[string]json.RawMessage{}
	for i = jsonSpace(data, i+1); data[i] != '}'; {
		end := jsonSkip(data, i)
		key := jsonKey(data[i:end])
		if _, dup := obj[key]; dup {
			return nil, fmt.Errorf("duplicate key %q", key)
		}
		i = jsonSpace(data, jsonSpace(data, end)+1) // キーの後ろの : を越える
		end = jsonSkip(data, i)
		obj[key] = data[i:end:end]
		if i = jsonSpace(data, end); data[i] == ',' {
			i = jsonSpace(data, i+1)
		}
	}
	return obj, nil
}

// jsonUnique は、JSON の値 data の中の、どのオブジェクトも（配列やオブジェクトの入れ子の中も）、同じキーを二度持たないことを
// 確かめる。data は、正しい JSON（入れ子の深さは、encoding/json が、限っている）。
func jsonUnique(data []byte) error {
	if bytes.IndexByte(data, '{') < 0 {
		return nil
	}
	_, err := jsonUniqueAt(data, jsonSpace(data, 0))
	return err
}

// jsonUniqueAt は、data の i から始まる値について、jsonUnique を確かめ、値の終わりの次の位置を返す。
func jsonUniqueAt(data []byte, i int) (int, error) {
	var err error
	switch data[i] {
	case '{':
		var seen map[string]struct{}
		for i = jsonSpace(data, i+1); data[i] != '}'; {
			end := jsonSkip(data, i)
			key := jsonKey(data[i:end])
			if _, dup := seen[key]; dup {
				return 0, fmt.Errorf("duplicate key %q", key)
			}
			if seen == nil {
				seen = map[string]struct{}{}
			}
			seen[key] = struct{}{}
			if i, err = jsonUniqueAt(data, jsonSpace(data, jsonSpace(data, end)+1)); err != nil {
				return 0, err
			}
			if i = jsonSpace(data, i); data[i] == ',' {
				i = jsonSpace(data, i+1)
			}
		}
		return i + 1, nil
	case '[':
		for i = jsonSpace(data, i+1); data[i] != ']'; {
			if i, err = jsonUniqueAt(data, i); err != nil {
				return 0, err
			}
			if i = jsonSpace(data, i); data[i] == ',' {
				i = jsonSpace(data, i+1)
			}
		}
		return i + 1, nil
	}
	return jsonSkip(data, i), nil
}

// jsonSpace は、data の i から、空白を飛ばした位置。
func jsonSpace(data []byte, i int) int {
	for i < len(data) && (data[i] == ' ' || data[i] == '\t' || data[i] == '\n' || data[i] == '\r') {
		i++
	}
	return i
}

// jsonSkip は、data の i から始まる JSON の値の、終わりの次の位置。
func jsonSkip(data []byte, i int) int {
	switch data[i] {
	case '"':
		for i++; data[i] != '"'; i++ {
			if data[i] == '\\' {
				i++
			}
		}
		return i + 1
	case '{', '[':
		for depth := 0; ; i++ {
			switch data[i] {
			case '"':
				i = jsonSkip(data, i) - 1
			case '{', '[':
				depth++
			case '}', ']':
				if depth--; depth == 0 {
					return i + 1
				}
			}
		}
	}
	// 数、true、false、null: 区切りの字か、空白まで
	for ; i < len(data); i++ {
		switch data[i] {
		case ',', '}', ']', ' ', '\t', '\n', '\r':
			return i
		}
	}
	return i
}

// jsonKey は、JSON の文字列 raw（前後の " を含む）の、読んだ後の値。
func jsonKey(raw []byte) string {
	if in := raw[1 : len(raw)-1]; bytes.IndexByte(in, '\\') < 0 && utf8.Valid(in) {
		return string(in)
	}
	// 逃がした字か、UTF-8 でない並びを持つ: 読み方は、encoding/json に任せる
	var key string
	_ = json.Unmarshal(raw, &key)
	return key
}

func jsonEncode(v reflect.Value) ([]byte, error) {
	t := v.Type()
	if !jsonCodec(t) && !jsonList(t) {
		return json.Marshal(v.Interface())
	}
	if base, ok := jsonScalars[t]; ok {
		// 日時の scalar: 元の型に変えて、元の型の JSON で書く
		return json.Marshal(v.Convert(base).Interface())
	}
	switch t.Kind() {
	case reflect.Interface, reflect.Pointer:
		if v.IsNil() {
			return []byte("null"), nil
		}
		return jsonEncode(v.Elem())
	case reflect.Slice:
		// 空の配列は、値がなくても（nil でも）、[] で書く（null では、書かない）
		var b bytes.Buffer
		b.WriteByte('[')
		for i := 0; i < v.Len(); i++ {
			if i > 0 {
				b.WriteByte(',')
			}
			item, err := jsonEncode(v.Index(i))
			if err != nil {
				return nil, err
			}
			b.Write(item)
		}
		b.WriteByte(']')
		return b.Bytes(), nil
	case reflect.Map:
		// 空のオブジェクトも、値がなくても（nil でも）、{} で書く
		items := map[string]json.RawMessage{}
		for it := v.MapRange(); it.Next(); {
			item, err := jsonEncode(it.Value())
			if err != nil {
				return nil, err
			}
			items[fmt.Sprint(it.Key().Interface())] = item
		}
		return json.Marshal(items)
	case reflect.Struct:
		if arm := jsonArmOf(t); arm != nil {
			if !arm.Wrap {
				return []byte(arm.Value), nil
			}
			return jsonEncode(v.Field(0))
		}
		var b bytes.Buffer
		b.WriteByte('{')
		first := true
		consts := jsonConsts[t]
		for i := 0; i <= t.NumField(); i++ {
			// リテラルの型のフィールド: 仕様のフィールドの順の位置に
			for _, c := range consts {
				if c.At != i {
					continue
				}
				key, _ := json.Marshal(c.Key)
				if !first {
					b.WriteByte(',')
				}
				first = false
				b.Write(key)
				b.WriteByte(':')
				b.WriteString(c.Value)
			}
			if i == t.NumField() {
				break
			}
			name, opts, _ := strings.Cut(t.Field(i).Tag.Get("json"), ",")
			if !t.Field(i).IsExported() || name == "-" || strings.Contains(opts, "omitempty") && jsonEmpty(v.Field(i)) {
				continue
			}
			if name == "" {
				name = t.Field(i).Name
			}
			item, err := jsonEncode(v.Field(i))
			if err != nil {
				return nil, err
			}
			key, _ := json.Marshal(name)
			if !first {
				b.WriteByte(',')
			}
			first = false
			b.Write(key)
			b.WriteByte(':')
			b.Write(item)
		}
		b.WriteByte('}')
		return b.Bytes(), nil
	}
	return nil, errors.New("union: unsupported type " + t.String())
}

// 型ごとの判定は、型の形を辿るので、一度求めたら、覚えておく。登録の表が変わったら（Register…）、忘れる（jsonForget）。
var (
	jsonCodecMemo sync.Map // reflect.Type → bool（jsonNeedsCodec）
	jsonListMemo  sync.Map // reflect.Type → bool（jsonHasList）
	jsonArmMemo   sync.Map // reflect.Type → *JSONArm（jsonArmOf。アームでなければ nil）
)

// jsonForget は、覚えた判定を、すべて忘れる（登録の表が変わったとき）。
func jsonForget() {
	jsonCodecMemo.Clear()
	jsonListMemo.Clear()
	jsonArmMemo.Clear()
}

// jsonCodec は、jsonNeedsCodec の、覚えた答え。
func jsonCodec(t reflect.Type) bool {
	if v, ok := jsonCodecMemo.Load(t); ok {
		return v.(bool)
	}
	v := jsonNeedsCodec(t, map[reflect.Type]bool{})
	jsonCodecMemo.Store(t, v)
	return v
}

// jsonList は、jsonHasList の、覚えた答え。
func jsonList(t reflect.Type) bool {
	if v, ok := jsonListMemo.Load(t); ok {
		return v.(bool)
	}
	v := jsonHasList(t, map[reflect.Type]bool{})
	jsonListMemo.Store(t, v)
	return v
}

// jsonNeedsCodec は、型 t の値の中に、union（か、実行時に型の決まる値）か、リテラルの型のフィールドを持つ model か、日時の scalar が
// 現れうるか。現れない型の値を書くときは、encoding/json に、そのまま渡す（配列を持つ型は、除く: jsonHasList）。
func jsonNeedsCodec(t reflect.Type, seen map[reflect.Type]bool) bool {
	if seen[t] {
		return false
	}
	seen[t] = true
	if jsonScalars[t] != nil {
		return true
	}
	switch t.Kind() {
	case reflect.Interface:
		return true
	case reflect.Pointer, reflect.Slice, reflect.Map:
		return jsonNeedsCodec(t.Elem(), seen)
	case reflect.Struct:
		if jsonArmOf(t) != nil || jsonConsts[t] != nil {
			return true
		}
		if t.Implements(reflect.TypeFor[json.Marshaler]()) || reflect.PointerTo(t).Implements(reflect.TypeFor[json.Unmarshaler]()) {
			return false
		}
		for i := 0; i < t.NumField(); i++ {
			if t.Field(i).IsExported() && jsonNeedsCodec(t.Field(i).Type, seen) {
				return true
			}
		}
	}
	return false
}

// jsonHasList は、型 t の値の中に、配列か、インデックスの model（Go の slice と map。バイト列は、除く）が現れうるか。現れる型は、
// encoding/json に渡さず、ここで書く: 空の配列と、空のオブジェクトを、nil でも、[] と {} で書くため（encoding/json は、null で書く）。
func jsonHasList(t reflect.Type, seen map[reflect.Type]bool) bool {
	if seen[t] {
		return false
	}
	seen[t] = true
	switch t.Kind() {
	case reflect.Slice:
		return t.Elem().Kind() != reflect.Uint8
	case reflect.Map:
		return true
	case reflect.Pointer:
		return jsonHasList(t.Elem(), seen)
	case reflect.Struct:
		if t.Implements(reflect.TypeFor[json.Marshaler]()) {
			return false
		}
		for i := 0; i < t.NumField(); i++ {
			if t.Field(i).IsExported() && jsonHasList(t.Field(i).Type, seen) {
				return true
			}
		}
	}
	return false
}

// jsonArmOf は、型 t が、union のアームを包む型（中身を持つ型と、リテラルの型のアームの、値を持たない型）なら、そのアーム。
func jsonArmOf(t reflect.Type) *JSONArm {
	if v, ok := jsonArmMemo.Load(t); ok {
		return v.(*JSONArm)
	}
	var found *JSONArm
	for _, arms := range jsonUnions {
		for i := range arms {
			if arms[i].Type == t && (arms[i].Wrap || arms[i].Tag == "" && arms[i].Value != "") {
				found = &arms[i]
			}
		}
	}
	jsonArmMemo.Store(t, found)
	return found
}

// jsonSame は、JSON の raw が、JSON の value と、同じ値か。数は、10 進の数の値として、丸めずに比べる（jsonNumberKey。約束
// language.contracts.Base.JSON の、リテラルの型の行。決定 LANG_ADR160）。
func jsonSame(raw []byte, value string) bool {
	// 文字列どうしで、エスケープがなければ、バイト列で比べる（印 kind の比べが、ほとんど、これ）
	if trimmed := bytes.TrimSpace(raw); len(trimmed) > 0 && trimmed[0] == '"' && len(value) > 0 && value[0] == '"' &&
		bytes.IndexByte(trimmed, '\\') < 0 && strings.IndexByte(value, '\\') < 0 {
		return string(trimmed) == value
	}
	a, errA := jsonDecodeNumbers(raw)
	b, errB := jsonDecodeNumbers([]byte(value))
	if errA != nil || errB != nil {
		return false
	}
	if na, ok := a.(json.Number); ok {
		nb, ok := b.(json.Number)
		if !ok {
			return false
		}
		ka, okA := jsonNumberKey(string(na))
		kb, okB := jsonNumberKey(string(nb))
		return okA && okB && ka == kb
	}
	return reflect.DeepEqual(a, b)
}

// jsonDecodeNumbers は、JSON の data を、数を json.Number（字の並びのまま）にして読む。
func jsonDecodeNumbers(data []byte) (any, error) {
	var v any
	dec := json.NewDecoder(bytes.NewReader(data))
	dec.UseNumber()
	err := dec.Decode(&v)
	return v, err
}

// jsonNumberKey は、JSON の数の字 n を、値で比べるための形にする: 符号、頭と末尾の 0 を落とした数字の並び、10 の指数。同じ値の
// 数は、同じ形になる（2、2.0、20e-1 は、どれも "+2e0"）。0 は、符号によらず "0"。指数が 64 ビットの整数に入らず、数字が残れば、
// ok は偽（どの値とも、同じにしない）。plugins/rust/runtime の src/json.rs の number_key と、同じ計算。
func jsonNumberKey(n string) (key string, ok bool) {
	sign := "+"
	if strings.HasPrefix(n, "-") {
		sign, n = "-", n[1:]
	}
	mantissa, exp, _ := strings.Cut(strings.ToLower(n), "e")
	whole, frac, _ := strings.Cut(mantissa, ".")
	digits := strings.TrimLeft(whole+frac, "0")
	if digits == "" {
		return "0", true
	}
	e, err := strconv.ParseInt(strings.TrimPrefix(exp, "+"), 10, 64)
	if exp == "" {
		e, err = 0, nil
	}
	if err != nil {
		return "", false
	}
	trimmed := strings.TrimRight(digits, "0")
	// 指数を、小数部の桁の分だけ下げ、落とした末尾の 0 の分だけ上げる（64 ビットを超えたら、ok は偽）
	shift := int64(len(digits)-len(trimmed)) - int64(len(frac))
	if (shift > 0 && e > math.MaxInt64-shift) || (shift < 0 && e < math.MinInt64-shift) {
		return "", false
	}
	return sign + trimmed + "e" + strconv.FormatInt(e+shift, 10), true
}

// jsonEmpty は、省略可能なフィールド（タグに omitempty がある）の値が、キーを省く値か。slice と map では、encoding/json の
// omitempty と違う（書く側の決まりは、Requirement.GO_REQ5 の「書く側の決まり」。決定 GO_ADR95）。タグに omitempty を付けて基底が
// 出すことのない形（固定長の配列、文字列。省略可能な文字列は *string）は、encoding/json と同じ。
func jsonEmpty(v reflect.Value) bool {
	switch v.Kind() {
	case reflect.Map, reflect.Slice:
		return v.IsNil()
	case reflect.Array, reflect.String:
		return v.Len() == 0
	case reflect.Interface, reflect.Pointer:
		return v.IsNil()
	}
	return v.IsZero() && v.Kind() != reflect.Struct
}

// PresentList は、省略可能でない配列の値 xs を、省略可能な配列の位置に置く値にする: nil（省略可能でない位置では、空の配列）を、
// 長さ 0 の nil でないスライスにする（省略可能な位置の nil は、値がないこと。決定 GO_ADR95）。ほかの値は、そのまま。
func PresentList[S ~[]E, E any](xs S) S {
	if xs == nil {
		return S{}
	}
	return xs
}

// PresentIndex は、PresentList と同じことを、インデックスの model のマップ m にする: nil を、空の nil でないマップにする。
func PresentIndex[M ~map[K]V, K comparable, V any](m M) M {
	if m == nil {
		return M{}
	}
	return m
}
