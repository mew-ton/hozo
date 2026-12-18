package sdk

import (
	"bytes"
	"encoding/json"
	"fmt"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"path"
	"strings"
)

const (
	testMapPrefix = "hozo-tests."
	testMapSuffix = ".json"
)

// TestMapName は対応表ファイル名（hozo-tests.<transpiler>.json）を返す。
func TestMapName(transpiler string) string { return testMapPrefix + transpiler + testMapSuffix }

// TestMapTranspiler はパスが対応表ファイル名ならトランスパイラ名を返す。
func TestMapTranspiler(p string) (string, bool) {
	base := path.Base(p)
	if !strings.HasPrefix(base, testMapPrefix) || !strings.HasSuffix(base, testMapSuffix) || len(base) < len(testMapPrefix)+len(testMapSuffix) {
		return "", false
	}
	return base[len(testMapPrefix) : len(base)-len(testMapSuffix)], true
}

// TestMapFile はテスト 1 件 1 行の対応表ファイルを生成する（tests は非空前提）。
func TestMapFile(dir, transpiler string, tests []plugin.RequiredTest) plugin.File {
	var b bytes.Buffer
	b.WriteString("{\n  \"tests\": [\n")
	for i, t := range tests {
		fmt.Fprintf(&b, "    {\"name\": %s, \"file\": %s, \"lines\": {\"start\": %d, \"end\": %d}}", jsonString(t.Name), jsonString(t.File), t.Lines.Start, t.Lines.End)
		if i < len(tests)-1 {
			b.WriteByte(',')
		}
		b.WriteByte('\n')
	}
	b.WriteString("  ]\n}\n")
	return plugin.File{Path: path.Join(dir, TestMapName(transpiler)), Content: b.String()}
}

func jsonString(s string) string {
	var b bytes.Buffer
	enc := json.NewEncoder(&b)
	enc.SetEscapeHTML(false)
	_ = enc.Encode(s) // 文字列の符号化は失敗しない
	return strings.TrimSuffix(b.String(), "\n")
}
