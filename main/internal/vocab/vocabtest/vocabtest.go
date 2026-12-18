// Package vocabtest は、テストが、語彙のプラグインの語彙（main/spec/vocab.hozo「読み込み」「語彙のプラグインが配る語彙」）を、プラグインを起動せずに
// 読むための補助。語彙のファイルは、リポジトリの plugins/<名前>/spec/ の本物を使う（写しを持たない）。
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

// Names は、語彙を配るプラグインの名前（リポジトリの plugins/ にあるもの。配る語彙の名前空間は、design が prd、ほかは、名前と同じ）。
var Names = []string{"browser", "cli", "db", "design", "fs", "http", "language", "valid"}

// files は、プラグインの名前 → 語彙のファイルの、プラグインのディレクトリからの相対パス（マニフェストの vocabulary と同じ並び）。
var files = map[string][]string{"browser": {"spec/browser.hozo"}, "cli": {"spec/cli.hozo"}, "db": {"spec/db.hozo"}, "design": {"spec/prd.hozo", "spec/adr.hozo", "spec/spec.hozo"}, "fs": {"spec/fs.hozo"},
	"http": {"spec/http.hozo"}, "language": {"spec/language.hozo", "spec/ir.hozo", "spec/plugin.hozo"}, "valid": {"spec/valid.hozo"}}

// contracts は、プラグインの名前 → 約束の名前空間（マニフェストの contracts と同じ）。約束を持たないプラグインは、ない。
var contracts = map[string]string{"cli": "cli.contracts", "db": "db.contracts", "http": "http.contracts", "language": "language.contracts", "valid": "valid.contracts"}

// repoPlugins は、リポジトリの plugins/ の絶対パス（このファイルの場所から求める）。
func repoPlugins(t testing.TB) string {
	t.Helper()
	_, file, _, ok := runtime.Caller(0)
	if !ok {
		t.Fatal("vocabtest: 自分のファイルの場所が分からない")
	}
	return filepath.Join(filepath.Dir(file), "..", "..", "..", "..", "plugins")
}

// read は、プラグイン name の語彙のファイル rel の中身。
func read(t testing.TB, name, rel string) []byte {
	t.Helper()
	content, err := os.ReadFile(filepath.Join(repoPlugins(t), name, filepath.FromSlash(rel)))
	if err != nil {
		t.Fatal(err)
	}
	return content
}

// AddTo は、語彙 names のファイルを、hozoc が読むときと同じパス（hozo:plugin/<プラグインの名前>/<相対パス>）で add に渡す。プロジェクトを
// 作らずに解析するテストが使う。
func AddTo(t testing.TB, add func(path string, content []byte), names ...string) {
	t.Helper()
	for _, name := range names {
		for _, rel := range files[name] {
			add(vocab.PluginPath(name, rel), read(t, name, rel))
		}
	}
}

// Install は、dir（プロジェクトの plugin_dirs のディレクトリ）に、語彙 names を配るだけのプラグインを置く: 本物の語彙のファイルの写しと、
// vocabulary と contracts（約束を持つ語彙は、本物と同じに、<名前>.contracts）だけを持つマニフェスト。[read] を持たないので、起動されない（語彙の使い方の検査は、掛からない）。プロジェクトの設定は、
// [hozo].vocabularies に names を書く。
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
