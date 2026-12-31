package tsbase

import (
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/plugin"
)

// testMap は、tests.ts の中身 content から、テストの対応表の並び（TS_REQ29）: test( の行の次から、閉じる }); の前の行まで。
func testMap(file, content string) []plugin.RequiredTest {
	var out []plugin.RequiredTest
	var group string
	lines := strings.Split(content, "\n")
	for i := 0; i < len(lines); i++ {
		if name, ok := label(lines[i], "  describe("); ok {
			group = name
			continue
		}
		name, ok := label(lines[i], "    test(")
		if !ok {
			continue
		}
		start := i + 1
		for lines[i] != "    });" {
			i++
		}
		out = append(out, plugin.RequiredTest{Name: group + "/" + name, File: file, Lines: plugin.LineRange{Start: int64(start + 1), End: int64(i)}})
	}
	return out
}

// label は、line が prefix に続く文字列のリテラルで始まれば、その中身。
func label(line, prefix string) (string, bool) {
	rest, ok := strings.CutPrefix(line, prefix)
	if !ok {
		return "", false
	}
	quoted, _, ok := strings.Cut(rest, ", ")
	if !ok {
		return "", false
	}
	s, err := strconv.Unquote(quoted)
	return s, err == nil
}
