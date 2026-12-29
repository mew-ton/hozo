package tests

import (
	"bytes"
	"io/fs"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// maxLines は、手で書く Go と Rust のファイル一つの、行数の上限。
const maxLines = 1000

// oversized は、上限を超えている手書きのファイルと、その行数の上限: 今より増やさない。分けて上限に収めたら、ここから消す。
var oversized = map[string]int{
	"apps/analyzer/src/bodies.rs":                3290,
	"apps/analyzer/src/grammar.rs":               1120,
	"apps/analyzer/src/signed.rs":                1405,
	"apps/analyzer/tests/common/mod.rs":          1070,
	"apps/analyzer/tests/requirements.rs":        22181,
	"apps/analyzer/tests/testkit.rs":             1822,
	"apps/config/tests/requirements.rs":          4049,
	"apps/config/tests/testkit.rs":               3528,
	"apps/language-server/tests/requirements.rs": 1017,
	"apps/lint/tests/requirements.rs":            2081,
	"apps/lint/tests/testkit.rs":                 2302,
	"cli/tests/requirements.rs":                  4679,
	"cli/tests/testkit.rs":                       1730,
	"plugins/go/internal/gobase/wiring.go":       2992,
	"plugins/language/go/ir/json_test.go":        1103,
	"plugins/rust/runtime/src/json.rs":           1875,
	"tests/samples_test.go":                      1187,
}

// TestFileSizes は、手で書く Go と Rust のファイルが、行数の上限（maxLines。oversized のファイルは、その値）を超えないこと。
// 生成したファイル（先頭の行が `// Code generated`）、テストの入力と期待出力（testdata、サンプル、コーパス）は、数えない。
func TestFileSizes(t *testing.T) {
	root := filepath.Join("..")
	seen := map[string]bool{}
	err := filepath.WalkDir(root, func(path string, d fs.DirEntry, err error) error {
		if err != nil {
			return err
		}
		rel := filepath.ToSlash(strings.TrimPrefix(path, root+string(filepath.Separator)))
		if d.IsDir() {
			switch {
			case strings.HasPrefix(d.Name(), ".") && path != root, d.Name() == "target", d.Name() == "node_modules", d.Name() == "testdata",
				rel == "main", rel == "tests/samples", rel == "cli/tests/corpus":
				return filepath.SkipDir
			}
			return nil
		}
		if ext := filepath.Ext(path); ext != ".go" && ext != ".rs" {
			return nil
		}
		data, err := os.ReadFile(path)
		if err != nil {
			return err
		}
		if bytes.HasPrefix(data, []byte("// Code generated")) {
			return nil
		}
		lines := bytes.Count(data, []byte("\n"))
		limit, listed := oversized[rel]
		seen[rel] = listed
		switch {
		case listed && lines <= maxLines:
			t.Errorf("%s は %d 行で、上限 %d 行に収まっている: oversized から消す", rel, lines, maxLines)
		case listed && lines > limit:
			t.Errorf("%s は %d 行: oversized の上限 %d 行を超えた。足す分は、別のファイルに書く", rel, lines, limit)
		case !listed && lines > maxLines:
			t.Errorf("%s は %d 行: 上限 %d 行を超えた。ファイルを分ける", rel, lines, maxLines)
		}
		return nil
	})
	if err != nil {
		t.Fatal(err)
	}
	for rel := range oversized {
		if !seen[rel] {
			t.Errorf("oversized の %s が、ない", rel)
		}
	}
}
