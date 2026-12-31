package tsbase

import (
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/plugin"
)

// testMap は、tests.ts の中身 content から、テストの対応表の並び（TS_REQ29）: 名前は、外の describe の名前と test の名前を / でつないだもの、
// 行は、test( の行の次から、閉じる }); の前の行まで。
func testMap(file, content string) []plugin.RequiredTest {
	var out []plugin.RequiredTest
	var groups []string // 字下げ二つごとの describe の名前（一段目は、関数の本体の字下げ）
	lines := strings.Split(content, "\n")
	for i := 0; i < len(lines); i++ {
		body := strings.TrimLeft(lines[i], " ")
		indent := len(lines[i]) - len(body)
		depth := indent/2 - 1
		if name, ok := label(body, "describe("); ok {
			groups = append(groups[:depth], name)
			continue
		}
		name, ok := label(body, "test(")
		if !ok {
			continue
		}
		start := i + 1
		for lines[i] != lines[start-1][:indent]+"});" {
			i++
		}
		out = append(out, plugin.RequiredTest{Name: strings.Join(append(groups[:depth:depth], name), "/"), File: file, Lines: plugin.LineRange{Start: int64(start + 1), End: int64(i)}})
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
