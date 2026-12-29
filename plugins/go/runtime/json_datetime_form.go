package runtime

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"reflect"
	"strings"
	"sync"
	"unicode/utf8"
)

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
