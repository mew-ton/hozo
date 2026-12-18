// Package fakeplugin はテスト用のダミー WASM プラグイン（cmd/fakeplugin）をビルド・配置する。
package fakeplugin

import (
	"crypto/sha256"
	"encoding/hex"
	"io"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"sync"
	"testing"

	hostplugin "github.com/mew-ton/hozo/main/internal/plugin"
	"github.com/mew-ton/hozo/main/internal/wasmbuild"
)

var (
	buildOnce sync.Once
	wasm      string
	buildErr  error
)

// Wasm はダミー WASM のパスを返す（初回のみ一時ディレクトリへビルド）。
func Wasm(t testing.TB) string {
	t.Helper()
	path, err := Build()
	if err != nil {
		t.Fatal(err)
	}
	return path
}

// Build はダミー WASM をビルドし出力パスを返す。
func Build() (string, error) {
	buildOnce.Do(func() {
		_, self, _, _ := runtime.Caller(0)
		src := filepath.Join(filepath.Dir(self), "cmd", "fakeplugin")
		sum := sha256.Sum256([]byte(src))
		wasm = filepath.Join(os.TempDir(), "hozo-fakeplugin-"+hex.EncodeToString(sum[:8]), WasmFile)
		buildErr = wasmbuild.Build(src, wasm)
	})
	return wasm, buildErr
}

const (
	WasmFile = "plugin.wasm"
	WasmTOML = `"` + WasmFile + `"`
)

// Install は pluginDir へダミー WASM を配置し、そのディレクトリをテスト用マウントとして登録する。
func Install(t testing.TB, pluginDir string) {
	t.Helper()
	if err := os.MkdirAll(pluginDir, 0o755); err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(pluginDir, WasmFile)
	Place(t, path)
	t.Cleanup(hostplugin.MountForTest(path, pluginDir))
}

// Place はダミー WASM を path へ配置する（マウントなし＝空応答スタブとして動作）。
func Place(t testing.TB, path string) {
	t.Helper()
	if err := PlaceAt(path); err != nil {
		t.Fatal(err)
	}
}

// PlaceAt はダミー WASM を path へハードリンクまたは複製する。
func PlaceAt(path string) error {
	src, err := Build()
	if err != nil {
		return err
	}
	if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
		return err
	}
	_ = os.Remove(path)
	if os.Link(src, path) == nil {
		return nil
	}
	in, err := os.Open(src)
	if err != nil {
		return err
	}
	defer in.Close()
	out, err := os.Create(path)
	if err != nil {
		return err
	}
	if _, err := io.Copy(out, in); err != nil {
		out.Close()
		return err
	}
	return out.Close()
}

// DesignDecorators は設計コーパス（main/tests/corpus/design）で使われる非 @hint・本体なしデコレータ FQN 一覧。
// ダミートランスパイラ実行時に CFG_REQ19 が混ざるのを避けるため interprets に渡す。
var DesignDecorators = []string{
	"client.ignoreFailure", "client.unavailableOnFailure",
	"db.key", "db.ref", "db.table", "db.unique",
	"http.body", "http.bodyObj", "http.default", "http.get", "http.header", "http.post", "http.query", "http.status",
	"browser.localStorage",
	"browser.page.dialog", "browser.page.fallback", "browser.page.interaction", "browser.page.path", "browser.page.query", "browser.page.route",
	"server.checkDigit", "server.validated",
	"valid.format", "valid.length", "valid.min", "valid.pattern",
}

// Interprets は [[transpiler]] 用の `interprets = [...]` 行を返す。
func Interprets(fqns ...string) string {
	quoted := make([]string, len(fqns))
	for i, f := range fqns {
		quoted[i] = `"` + f + `"`
	}
	return "interprets = [" + strings.Join(quoted, ", ") + "]\n"
}
