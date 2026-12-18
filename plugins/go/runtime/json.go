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

// 生成型の JSON エンコード・デコード（GO_REQ5）。
// encoding/json 単体では扱えない union 判別・リテラル型フィールド・日時 scalar・必須フィールド欠落・非許容 null を補う。

// JSONArm は union のアーム 1 件の Go 型と判別情報（Tag/Value・Keys・リテラル値・Wrap）。
type JSONArm struct {
	Type  reflect.Type
	Keys  []string
	Tag   string
	Value string
	Wrap  bool
}

// JSONConst はリテラル型フィールドの JSON キー・値と出力位置（At は直前の Go フィールド数）。
type JSONConst struct {
	At    int
	Key   string
	Value string
}

// 登録は各パッケージの init のみで行うため読み出し時のロックは不要。
var (
	jsonUnions  = map[reflect.Type][]JSONArm{}
	jsonConsts  = map[reflect.Type][]JSONConst{}
	jsonScalars = map[reflect.Type]reflect.Type{}
)

// RegisterJSONUnion は union インターフェース型のアーム一覧を宣言順で登録する。
func RegisterJSONUnion(union reflect.Type, arms []JSONArm) {
	jsonUnions[union] = arms
	jsonForget()
}

// RegisterJSONConsts は model 構造体型の定数リテラルフィールドを登録する。
func RegisterJSONConsts(model reflect.Type, consts []JSONConst) {
	jsonConsts[model] = consts
	jsonForget()
}

// RegisterJSONScalar は日時系 scalar 型と元の核型の対応を登録する。
func RegisterJSONScalar(scalar, base reflect.Type) {
	jsonScalars[scalar] = base
	jsonForget()
}

// JSONUnionOf は登録済みの union アーム一覧を返す（返却スライスは変更禁止）。
func JSONUnionOf(union reflect.Type) (arms []JSONArm, ok bool) {
	arms, ok = jsonUnions[union]
	return arms, ok
}

// JSONConstsOf は登録済みのリテラルフィールド一覧を返す（返却スライスは変更禁止）。
func JSONConstsOf(model reflect.Type) []JSONConst { return jsonConsts[model] }

// UnmarshalJSON は JSON を dst に厳格デコードする（GO_REQ5）。
// 必須フィールド（omitempty なし）の欠落・非許容位置の null・リテラル値不一致は error にし、
// 重複キーは後勝ち、unknown（any）内の数値は json.Number のまま保持する。
func UnmarshalJSON(data []byte, dst any) error {
	// jsonSplit は妥当な JSON を前提とするため、最初に json.Valid で検証する
	if !json.Valid(data) {
		// 構文エラー位置付きの error は encoding/json に作らせる
		var probe json.RawMessage
		if err := json.Unmarshal(data, &probe); err != nil {
			return err
		}
		return errors.New("invalid JSON")
	}
	return jsonDecode(data, reflect.ValueOf(dst).Elem(), false)
}

// MarshalJSON は登録済み union・リテラルフィールド・日時 scalar・空 slice/map（[] / {}）を考慮して JSON 化する（GO_REQ5）。
func MarshalJSON(v any) ([]byte, error) {
	if v == nil {
		return []byte("null"), nil
	}
	return jsonEncode(reflect.ValueOf(v))
}

// jsonNilable は null を零値（nil または空 slice）として受理できる Go 型か返す。
func jsonNilable(t reflect.Type) bool {
	switch t.Kind() {
	case reflect.Pointer, reflect.Interface, reflect.Map:
		return true
	case reflect.Slice:
		return t.Elem().Kind() != reflect.Uint8
	}
	return false
}

// jsonSelf は独自の JSON 表現を持つ型（time.Time / Date / TimeOfDay 等）か返す。
func jsonSelf(t reflect.Type) bool {
	p := reflect.PointerTo(t)
	return p.Implements(reflect.TypeFor[json.Unmarshaler]()) || p.Implements(reflect.TypeFor[encoding.TextUnmarshaler]())
}

// jsonDecode は data を dst にデコードする（入れ子ごとに再走査する実装: #446）。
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
			// unknown（any）の数値は 2^53 超の精度欠落を防ぐため json.Number で読む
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
			// GO_REQ3: 省略可能フィールドは omitempty タグを持つ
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

// jsonDatetime は time.Time 向け文字列の厳格フォーマットを先行検証する
// （time.Time のパーサが通す小数コンマ・1 桁時・10 桁超小数・+24:00 等を弾くため）。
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

func jsonDatetimeForm(text string) bool {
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

var errJSONNotObject = errors.New("not an object")

// jsonSplit は妥当な JSON オブジェクトをキー→生 JSON のマップに分割する（重複キーは後勝ち）。
func jsonSplit(data []byte) (map[string]json.RawMessage, error) {
	i := jsonSpace(data, 0)
	if i >= len(data) || data[i] != '{' {
		return nil, errJSONNotObject
	}
	obj := map[string]json.RawMessage{}
	for i = jsonSpace(data, i+1); data[i] != '}'; {
		end := jsonSkip(data, i)
		key := jsonKey(data[i:end])
		i = jsonSpace(data, jsonSpace(data, end)+1) // キーの後ろの : を越える
		end = jsonSkip(data, i)
		obj[key] = data[i:end:end]
		if i = jsonSpace(data, end); data[i] == ',' {
			i = jsonSpace(data, i+1)
		}
	}
	return obj, nil
}

func jsonSpace(data []byte, i int) int {
	for i < len(data) && (data[i] == ' ' || data[i] == '\t' || data[i] == '\n' || data[i] == '\r') {
		i++
	}
	return i
}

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
	for ; i < len(data); i++ {
		switch data[i] {
		case ',', '}', ']', ' ', '\t', '\n', '\r':
			return i
		}
	}
	return i
}

func jsonKey(raw []byte) string {
	if in := raw[1 : len(raw)-1]; bytes.IndexByte(in, '\\') < 0 && utf8.Valid(in) {
		return string(in)
	}
	// エスケープや非 UTF-8 バイトを含む場合は encoding/json に委ねる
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
		return json.Marshal(v.Convert(base).Interface())
	}
	switch t.Kind() {
	case reflect.Interface, reflect.Pointer:
		if v.IsNil() {
			return []byte("null"), nil
		}
		return jsonEncode(v.Elem())
	case reflect.Slice:
		// nil スライスも null でなく [] として出力する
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
		// nil マップも null でなく {} として出力する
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

// 型判定のキャッシュ（Register* で jsonForget により破棄する）。
var (
	jsonCodecMemo sync.Map // reflect.Type → bool（jsonNeedsCodec）
	jsonListMemo  sync.Map // reflect.Type → bool（jsonHasList）
	jsonArmMemo   sync.Map // reflect.Type → *JSONArm（jsonArmOf。アームでなければ nil）
)

func jsonForget() {
	jsonCodecMemo.Clear()
	jsonListMemo.Clear()
	jsonArmMemo.Clear()
}

func jsonCodec(t reflect.Type) bool {
	if v, ok := jsonCodecMemo.Load(t); ok {
		return v.(bool)
	}
	v := jsonNeedsCodec(t, map[reflect.Type]bool{})
	jsonCodecMemo.Store(t, v)
	return v
}

func jsonList(t reflect.Type) bool {
	if v, ok := jsonListMemo.Load(t); ok {
		return v.(bool)
	}
	v := jsonHasList(t, map[reflect.Type]bool{})
	jsonListMemo.Store(t, v)
	return v
}

// jsonNeedsCodec は型 t 内にカスタム JSON 処理が必要な型（union / リテラル付き model / 日時 scalar）が現れうるか返す。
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

// jsonHasList は型 t 内に nil を [] / {} で書くべき slice / map が現れうるか返す（encoding/json は null にするため）。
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

// jsonSame は二つの JSON 値が同値か返す（数値は 10 進値として非丸め比較）。
func jsonSame(raw []byte, value string) bool {
	// エスケープのない文字列同士（多くの kind 比較）はバイト比較で高速化する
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

func jsonDecodeNumbers(data []byte) (any, error) {
	var v any
	dec := json.NewDecoder(bytes.NewReader(data))
	dec.UseNumber()
	err := dec.Decode(&v)
	return v, err
}

// jsonNumberKey は JSON 数値を値比較用の正規化キー（例: 2 / 2.0 / 20e-1 → "+2e0"）に変換する。指数が int64 範囲外なら false。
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
	shift := int64(len(digits)-len(trimmed)) - int64(len(frac))
	if (shift > 0 && e > math.MaxInt64-shift) || (shift < 0 && e < math.MinInt64-shift) {
		return "", false
	}
	return sign + trimmed + "e" + strconv.FormatInt(e+shift, 10), true
}

// jsonEmpty は omitempty フィールドでキーを省略すべきか返す（slice / map は encoding/json と異なり nil のみ省略: GO_REQ5）。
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

// PresentList は省略可能配列の位置で空配列と未設定（nil）を区別するため、nil を長さ 0 の非 nil スライスに変換する。
func PresentList[S ~[]E, E any](xs S) S {
	if xs == nil {
		return S{}
	}
	return xs
}

// PresentIndex は nil マップを空の非 nil マップに変換する（PresentList のマップ版）。
func PresentIndex[M ~map[K]V, K comparable, V any](m M) M {
	if m == nil {
		return M{}
	}
	return m
}
