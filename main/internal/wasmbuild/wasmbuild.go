// Package wasmbuild はテスト実行時にプラグインの Go 実装を WASI preview 1 の WASM へビルドする。
package wasmbuild

import (
	"errors"
	"fmt"
	"io/fs"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"sync"

	hostplugin "github.com/mew-ton/hozo/main/internal/plugin"
)

// Build は pkgDir を WASI preview 1 の WASM として out へビルドする。
// 並列テスト間での同一出力先の競合を防ぐためファイルロックで直列化する。
func Build(pkgDir, out string) error {
	out, err := filepath.Abs(out)
	if err != nil {
		return err
	}
	unlock, err := lock(out)
	if err != nil {
		return err
	}
	defer unlock()
	if err := os.MkdirAll(filepath.Dir(out), 0o755); err != nil {
		return err
	}
	cmd := exec.Command("go", "build", "-o", out, ".")
	cmd.Dir = pkgDir
	cmd.Env = append(os.Environ(), "GOOS=wasip1", "GOARCH=wasm", "CGO_ENABLED=0")
	if msg, err := cmd.CombinedOutput(); err != nil {
		return fmt.Errorf("%s を WASM にビルドできない: %v\n%s", pkgDir, err, msg)
	}
	return nil
}

// Repo は root 配下の Go 実装付きプラグインすべてをそれぞれのマニフェスト指定先へ WASM ビルドする。
func Repo(root string) error {
	type target struct{ dir, out string }
	var targets []target
	err := filepath.WalkDir(root, func(path string, d fs.DirEntry, err error) error {
		if err != nil {
			return err
		}
		if d.IsDir() {
			if name := d.Name(); name == ".git" || name == "node_modules" {
				return filepath.SkipDir
			}
			return nil
		}
		if d.Name() != hostplugin.ManifestFileName {
			return nil
		}
		dir := filepath.Dir(path)
		if !hasGoSources(dir) {
			return nil
		}
		m, diags := hostplugin.LoadManifest(path)
		if m == nil {
			var msgs []string
			for _, d := range diags {
				msgs = append(msgs, d.Code+": "+d.Message)
			}
			return fmt.Errorf("%s を読めない: %s", path, strings.Join(msgs, "; "))
		}
		targets = append(targets, target{dir, m.WasmPath(dir)})
		return nil
	})
	if err != nil {
		return err
	}
	errs := make([]error, len(targets))
	var wg sync.WaitGroup
	for i, t := range targets {
		wg.Add(1)
		go func() {
			defer wg.Done()
			errs[i] = Build(t.dir, t.out)
		}()
	}
	wg.Wait()
	return errors.Join(errs...)
}

func hasGoSources(dir string) bool {
	sources, _ := filepath.Glob(filepath.Join(dir, "*.go"))
	for _, f := range sources {
		if !strings.HasSuffix(f, "_test.go") {
			return true
		}
	}
	return false
}

// HasGoSources は dir にビルド対象の非テスト Go ファイルが存在するかを返す。
func HasGoSources(dir string) bool { return hasGoSources(dir) }
