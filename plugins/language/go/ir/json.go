package ir

import (
	"bytes"
	"encoding/json"

	"github.com/mew-ton/hozo/plugins/go/runtime"
)

// このファイルは、IR の JSON の読み書きの口。中身は、言語の基底の読み書き（パッケージ runtime。plugins/go/spec/go.hozo の
// Requirement.GO_REQ5）で、表は、生成した types.go が登録する。ここは、手で書いた JSON の処理を、持たない。

// Marshal は、IR の値 v を、plugins/language/spec/ir-spec.hozo「JSON」の形の JSON にする。IR の型（と、IR の型を項目に持つ型）は、encoding/json ではなく、
// これで書く: union の見分けの印（kind）と、決まった値は、言語の基底の読み書き（パッケージ runtime）が、仕様のとおりに出す。
func Marshal(v any) ([]byte, error) { return runtime.MarshalJSON(v) }

// MarshalIndent は、Marshal の結果を、字下げしたもの（encoding/json の MarshalIndent と同じ字下げ）。
func MarshalIndent(v any, prefix, indent string) ([]byte, error) {
	data, err := runtime.MarshalJSON(v)
	if err != nil {
		return nil, err
	}
	var out bytes.Buffer
	if err := json.Indent(&out, data, prefix, indent); err != nil {
		return nil, err
	}
	return out.Bytes(), nil
}

// Unmarshal は、plugins/language/spec/ir-spec.hozo「JSON」の形の JSON を、dst（ポインタ）の指す先に読む。IR の型は、encoding/json ではなく、これで読む。
func Unmarshal(data []byte, dst any) error { return runtime.UnmarshalJSON(data, dst) }
