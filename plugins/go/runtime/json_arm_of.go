package runtime

import (
	"bytes"
	"encoding/json"
	"math"
	"reflect"
	"strconv"
	"strings"
)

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
