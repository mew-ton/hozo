package ir

import (
	"bytes"
	"encoding/json"

	"github.com/mew-ton/hozo/plugins/go/runtime"
)

// Marshal は runtime の登録表を用いて IR 値を JSON にする（encoding/json 直接呼び出しでは union の kind が出ない: GO_REQ5）。
func Marshal(v any) ([]byte, error) { return runtime.MarshalJSON(v) }

// MarshalIndent は Marshal 結果を字下げして返す。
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

// Unmarshal は IR の JSON を dst に読む（runtime の登録表を使用）。
func Unmarshal(data []byte, dst any) error { return runtime.UnmarshalJSON(data, dst) }
