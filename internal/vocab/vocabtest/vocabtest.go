// Package vocabtest は、テストが、語彙のプラグインの語彙（http、db、valid。docs/vocab.md「読み込み」）を、プラグインを起動せずに
// 読むための補助。語彙のファイルは、リポジトリの plugins/<名前>/spec/<名前>.hozo の本物を使う（写しを持たない）。
package vocabtest

import (
	"os"
	"path/filepath"
	"runtime"
	"testing"

	"github.com/mew-ton/hozo/internal/vocab"
	"github.com/mew-ton/hozo/ir"
)

// Names は、語彙のプラグインが配る語彙の名前（プラグインの名前と同じ）。
var Names = []string{"db", "http", "valid"}

// rel は、語彙 name のファイルの、プラグインのディレクトリからの相対パス（マニフェストの vocabulary と同じ）。
func rel(name string) string { return "spec/" + name + ".hozo" }

// repoPlugins は、リポジトリの plugins/ の絶対パス（このファイルの場所から求める）。
func repoPlugins(t testing.TB) string {
	t.Helper()
	_, file, _, ok := runtime.Caller(0)
	if !ok {
		t.Fatal("vocabtest: 自分のファイルの場所が分からない")
	}
	return filepath.Join(filepath.Dir(file), "..", "..", "..", "plugins")
}

// read は、語彙 name のファイルの中身。
func read(t testing.TB, name string) []byte {
	t.Helper()
	content, err := os.ReadFile(filepath.Join(repoPlugins(t), name, filepath.FromSlash(rel(name))))
	if err != nil {
		t.Fatal(err)
	}
	return content
}

// AddTo は、語彙 names のファイルを、hozoc が読むときと同じパス（hozo:plugin/<名前>/spec/<名前>.hozo）で add に渡す。プロジェクトを
// 作らずに解析するテストが、vocab.AddTo（同梱の語彙）と合わせて使う。
func AddTo(t testing.TB, add func(path string, content []byte), names ...string) {
	t.Helper()
	for _, name := range names {
		add(vocab.PluginPath(name, rel(name)), read(t, name))
	}
}

// Install は、dir（プロジェクトの plugin_dirs のディレクトリ）に、語彙 names を配るだけのプラグインを置く: 本物の語彙のファイルの写しと、
// vocabulary と contracts（本物と同じ: 約束の名前空間 <名前>.contracts）だけを持つマニフェスト。[read] を持たないので、起動されない（語彙の使い方の検査は、掛からない）。プロジェクトの設定は、
// [hozo].vocabularies に names を書く。
func Install(t testing.TB, dir string, names ...string) {
	t.Helper()
	for _, name := range names {
		root := filepath.Join(dir, name)
		file := filepath.Join(root, filepath.FromSlash(rel(name)))
		if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(file, read(t, name), 0o644); err != nil {
			t.Fatal(err)
		}
		manifest := "name       = \"" + name + "\"\nwasm       = \"plugin.wasm\"\nprotocol   = \"" + ir.Version + "\"\nvocabulary = [\"" + rel(name) + "\"]\ncontracts  = [\"" + name + ".contracts\"]\n"
		if err := os.WriteFile(filepath.Join(root, "hozo-plugin.toml"), []byte(manifest), 0o644); err != nil {
			t.Fatal(err)
		}
	}
}
