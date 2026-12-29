package runtime

import (
	"bytes"
	"encoding"
	"encoding/json"
	"errors"
	"fmt"
	"reflect"
	"strings"
	"time"
)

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

// jsonDecode は data を dst にデコードする（入れ子ごとに再走査する実装: #739）。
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
