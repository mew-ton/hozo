package rustlang

import (
	"fmt"
	"path"
	"regexp"
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/plugin"
)

// TestModule はテストモジュールのディレクトリ名・モジュール名（RUST_REQ12）。
const TestModule = "testkit"

func (l *Layout) TestDir() string { return path.Join(l.Dir, TestModule) }

var caseOpen = regexp.MustCompile(`^(\s*)[a-z_][a-z0-9_]*\.case\((.*), \|\| \{$`)

// TestMap は生成ファイルから `.case("<label>", || { ... });` ごとの RequiredTest を抽出する（RUST_REQ12）。
func TestMap(file, content string) ([]plugin.RequiredTest, error) {
	lines := strings.Split(content, "\n")
	var out []plugin.RequiredTest
	for i, line := range lines {
		m := caseOpen.FindStringSubmatch(line)
		if m == nil {
			continue
		}
		name, err := strconv.Unquote(m[2])
		if err != nil || !strings.HasPrefix(m[2], `"`) {
			return nil, fmt.Errorf("%s:%d: ケースの名前が、文字列のリテラルでない: %s", file, i+1, m[2])
		}
		end := -1
		for j := i + 1; j < len(lines); j++ {
			if lines[j] == m[1]+"});" {
				end = j
				break
			}
		}
		if end < 0 {
			return nil, fmt.Errorf("%s:%d: ケース %s を閉じる行（%q）がない", file, i+1, name, m[1]+"});")
		}
		if end == i+1 {
			return nil, fmt.Errorf("%s:%d: ケース %s の本体が空", file, i+1, name)
		}
		t := plugin.RequiredTest{Name: name, File: file}
		t.Lines.Start, t.Lines.End = int64(i+2), int64(end)
		out = append(out, t)
	}
	return out, nil
}
