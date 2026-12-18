// Package testmap はテスト対応表（hozo-tests.<transpiler>.json）の構文検証と実行行カバレッジの突き合わせを担う。
package testmap

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"strconv"

	protocol "github.com/mew-ton/hozo/plugins/language/go/plugin"

	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// IsMap は path がテスト対応表ファイル名（hozo-tests.<…>.json）かを返す。
func IsMap(path string) bool {
	_, ok := sdk.TestMapTranspiler(path)
	return ok
}

// Parse はテスト対応表 JSON を検証して読み込む（規約違反時は PLG_REQ3 用の理由を返す。未知キーは無視）。
func Parse(file protocol.File, transpiler string, files map[string]bool) (*protocol.TestMap, error) {
	if name, _ := sdk.TestMapTranspiler(file.Path); name != transpiler {
		return nil, fmt.Errorf("対応表の名前のトランスパイラ %q が、起動したトランスパイラ %q でない", name, transpiler)
	}
	var top map[string]json.RawMessage
	if isNull([]byte(file.Content)) || json.Unmarshal([]byte(file.Content), &top) != nil {
		return nil, errors.New("対応表が JSON のオブジェクトでない")
	}
	raw, ok := top["tests"]
	if !ok || isNull(raw) {
		return nil, errors.New("tests がない")
	}
	var items []json.RawMessage
	if json.Unmarshal(raw, &items) != nil {
		return nil, errors.New("tests が配列でない")
	}
	out := &protocol.TestMap{Tests: make([]protocol.RequiredTest, 0, len(items))}
	seen := map[string]bool{}
	for i, item := range items {
		where := fmt.Sprintf("tests[%d]", i)
		var el map[string]json.RawMessage
		if isNull(item) || json.Unmarshal(item, &el) != nil {
			return nil, fmt.Errorf("%s がオブジェクトでない", where)
		}
		var entry protocol.RequiredTest
		for _, f := range []struct {
			key string
			dst *string
		}{{"name", &entry.Name}, {"file", &entry.File}} {
			raw, ok := el[f.key]
			if !ok || isNull(raw) {
				return nil, fmt.Errorf("%s に %s がない", where, f.key)
			}
			if json.Unmarshal(raw, f.dst) != nil {
				return nil, fmt.Errorf("%s の %s が文字列でない", where, f.key)
			}
		}
		raw, ok := el["lines"]
		if !ok || isNull(raw) {
			return nil, fmt.Errorf("%s に lines がない", where)
		}
		lines, ok := lineRange(raw)
		if !ok {
			return nil, fmt.Errorf("%s の lines が、1 以上の整数の start と end（始まり ≦ 終わり）を持つオブジェクトでない", where)
		}
		entry.Lines = lines
		if entry.Name == "" {
			return nil, fmt.Errorf("%s の name が空", where)
		}
		if seen[entry.Name] {
			return nil, fmt.Errorf("name %q が二度ある", entry.Name)
		}
		seen[entry.Name] = true
		if !files[entry.File] {
			return nil, fmt.Errorf("%s の file %q が、同じ応答の files にない", where, entry.File)
		}
		out.Tests = append(out.Tests, entry)
	}
	return out, nil
}

func isNull(raw []byte) bool { return bytes.Equal(bytes.TrimSpace(raw), []byte("null")) }

func lineRange(raw json.RawMessage) (protocol.LineRange, bool) {
	var obj map[string]json.RawMessage
	if json.Unmarshal(raw, &obj) != nil || obj == nil {
		return protocol.LineRange{}, false
	}
	start, err1 := strconv.ParseInt(string(bytes.TrimSpace(obj["start"])), 10, 32)
	end, err2 := strconv.ParseInt(string(bytes.TrimSpace(obj["end"])), 10, 32)
	if err1 != nil || err2 != nil || start < 1 || start > end {
		return protocol.LineRange{}, false
	}
	return protocol.LineRange{Start: int64(int(start)), End: int64(int(end))}, true
}

// Test は求めるテスト 1 件と出力元トランスパイラ名の組。
type Test struct {
	Transpiler string
	protocol.RequiredTest
}

func (t Test) Label() string { return t.Transpiler + ": " + t.Name }

// Status はカバレッジとの突き合わせ結果。
type Status int

const (
	Ran Status = iota
	NotRun
	Unmeasured
)

// Match は tests の各項目を covered と突き合わせ、同じ順序の Status 列を返す。
func Match(tests []Test, covered []protocol.CoveredFile) []Status {
	lines := map[string][]protocol.LineRange{}
	measured := map[string]bool{}
	for _, f := range covered {
		measured[f.Path] = true
		lines[f.Path] = append(lines[f.Path], f.Lines...)
	}
	out := make([]Status, len(tests))
	for i, t := range tests {
		switch {
		case !measured[t.File]:
			out[i] = Unmeasured
		case overlaps(lines[t.File], t.Lines):
			out[i] = Ran
		default:
			out[i] = NotRun
		}
	}
	return out
}

func overlaps(ranges []protocol.LineRange, r protocol.LineRange) bool {
	for _, x := range ranges {
		if int(x.Start) <= int(r.End) && int(r.Start) <= int(x.End) {
			return true
		}
	}
	return false
}
