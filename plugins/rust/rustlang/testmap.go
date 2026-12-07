package rustlang

import (
	"fmt"
	"path"
	"regexp"
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/plugin"
)

// このファイルは、テストのモジュールの置き場と、テストの対応表の作り方（plugins/rust/spec/rust.hozo の Requirement.RUST_REQ12 の
// 「テストのモジュール」「テストの対応表」。決定 RUST_ADR73、RUST_ADR74）。対応表のファイルの名前と書き方は、sdk.TestMapFile（並びと
// 字下げの持ち主は plugins/go/spec/go.hozo の Requirement.GO_REQ12 の「テストの対応表」）。

// TestModule は、テストのモジュールの名前: N のモジュールの子のモジュール（ディレクトリ <Dir(U, N)>/testkit/）。
const TestModule = "testkit"

// TestDir は、この出力のテストのモジュールのディレクトリ（<Dir>/testkit）。
func (l *Layout) TestDir() string { return path.Join(l.Dir, TestModule) }

// caseOpen は、走らせる関数の中の、ケース一つの始まりの行: `<字下げ><名前>.case(<ラベル>, || {`。
var caseOpen = regexp.MustCompile(`^(\s*)[a-z_][a-z0-9_]*\.case\((.*), \|\| \{$`)

// TestMap は、出したファイル（プロジェクトのルートからの相対パス file、中身 content）のテキストから、テストの対応表のテストを作る
// （Requirement.RUST_REQ12 の「テストの対応表」）: `<名前>.case("<ラベル>", || {` の行ごとに、同じ字下げの `});` の行までの、間の行
// （クロージャの本体）。行の順。ラベルが文字列のリテラルでない、閉じる行がない、本体が空、は、誤り（生成器の不具合）。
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
