// Package vocabtest はリポジトリ内の実語彙ファイル（plugins/<名前>/spec/）をプラグイン起動なしでテストへ供給する。
package vocabtest

import (
	"os"
	"path/filepath"
	"runtime"
	"strconv"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/main/internal/vocab"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// Names はリポジトリ内の全語彙プラグイン名。
var Names = []string{"browser", "cli", "db", "design", "fs", "http", "l10n", "language", "ui", "valid"}

var files = map[string][]string{"browser": {"spec/browser.hozo"}, "cli": {"spec/cli.hozo"}, "db": {"spec/db.hozo"}, "design": {"spec/prd.hozo", "spec/adr.hozo", "spec/spec.hozo"}, "fs": {"spec/fs.hozo"},
	"http": {"spec/http.hozo"}, "l10n": {"spec/l10n.hozo"}, "language": {"spec/language.hozo", "spec/ir.hozo", "spec/plugin.hozo"}, "ui": {"spec/ui.hozo"}, "valid": {"spec/valid.hozo"}}

var contracts = map[string]string{"cli": "cli.contracts", "db": "db.contracts", "http": "http.contracts", "language": "language.contracts", "ui": "ui.contracts", "valid": "valid.contracts"}

func repoPlugins(t testing.TB) string {
	t.Helper()
	_, file, _, ok := runtime.Caller(0)
	if !ok {
		t.Fatal("vocabtest: 自分のファイルの場所が分からない")
	}
	return filepath.Join(filepath.Dir(file), "..", "..", "..", "..", "plugins")
}

func read(t testing.TB, name, rel string) []byte {
	t.Helper()
	content, err := os.ReadFile(filepath.Join(repoPlugins(t), name, filepath.FromSlash(rel)))
	if err != nil {
		t.Fatal(err)
	}
	return content
}

// AddTo は指定語彙プラグインのファイルを仮想パス付きで add へ渡す。
func AddTo(t testing.TB, add func(path string, content []byte), names ...string) {
	t.Helper()
	for _, name := range names {
		for _, rel := range files[name] {
			add(vocab.PluginPath(name, rel), read(t, name, rel))
		}
	}
}

// Install は dir 配下に語彙配布専用（[read] なし・非起動）のプラグイン一式を配置する。
func Install(t testing.TB, dir string, names ...string) {
	t.Helper()
	for _, name := range names {
		root := filepath.Join(dir, name)
		var listed []string
		for _, rel := range files[name] {
			file := filepath.Join(root, filepath.FromSlash(rel))
			if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
				t.Fatal(err)
			}
			if err := os.WriteFile(file, read(t, name, rel), 0o644); err != nil {
				t.Fatal(err)
			}
			listed = append(listed, strconv.Quote(rel))
		}
		manifest := "name       = \"" + name + "\"\nprotocol   = \"" + ir.Version + "\"\nvocabulary = [" + strings.Join(listed, ", ") + "]\n"
		if ns, ok := contracts[name]; ok {
			manifest += "contracts  = [\"" + ns + "\"]\n"
		}
		if err := os.WriteFile(filepath.Join(root, "hozo-plugin.toml"), []byte(manifest), 0o644); err != nil {
			t.Fatal(err)
		}
	}
}
