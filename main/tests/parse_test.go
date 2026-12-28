// Package tests は、リポジトリ全体にまたがるテスト（CONTRIBUTING.md）。
package tests

import (
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/main/internal/source"
	"github.com/mew-ton/hozo/main/internal/syntax"
)

// TestParseAllHozo は、コーパス（CONTRIBUTING.md「コーパス」）とプラグインの語彙（plugins/language/spec/vocab.hozo）の
// すべての .hozo が構文エラーなしに解析できることを確かめる。
func TestParseAllHozo(t *testing.T) {
	var files []string
	for _, pattern := range []string{"../../cli/tests/corpus/*/*.hozo", "../plugins/*/*.hozo", "../plugins/*/spec/*.hozo"} {
		m, err := filepath.Glob(pattern)
		if err != nil {
			t.Fatal(err)
		}
		files = append(files, m...)
	}
	if len(files) == 0 {
		t.Fatal("no .hozo files found")
	}
	for _, path := range files {
		t.Run(path, func(t *testing.T) {
			content, err := os.ReadFile(path)
			if err != nil {
				t.Fatal(err)
			}
			fs := source.NewFileSet()
			id := fs.Add(path, content)
			file, diags := syntax.Parse(fs, id)
			if len(diags) > 0 {
				var buf = new(strings.Builder)
				_ = diag.WriteText(buf, diags, fs)
				t.Fatalf("syntax errors:\n%s", buf.String())
			}
			if file == nil || len(file.Decls) == 0 {
				t.Fatal("no declarations parsed")
			}
		})
	}
}
