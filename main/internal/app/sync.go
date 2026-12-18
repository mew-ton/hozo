package app

import (
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"os"
	"path"
	"path/filepath"

	"github.com/mew-ton/hozo/main/internal/config"
	"github.com/mew-ton/hozo/main/internal/gen/hozo/compiler"
)

// OutputsFile は各出力先に置く生成済みパス一覧ファイル名（JSON 文字列配列、辞書順）。
const OutputsFile = ".hozoc-outputs.json"

// OutputsSync は状態分類 OutputsSync の単位実装を返す。
func (a *App) OutputsSync() compiler.OutputsSyncState { return outputsSync{a} }

type outputsSync struct{ a *App }

// SyncOutputs は不要な旧出力を削除し、内容が変わったファイルと .hozoc-outputs.json を書き出す。
// 途中で失敗した場合のロールバックは行わない。
func (s outputsSync) SyncOutputs(ctx context.Context, plan compiler.EmitPlan) error {
	if err := ctx.Err(); err != nil {
		return err
	}
	pl, err := s.a.plannedFor(plan)
	if err != nil {
		return err
	}
	stale, err := pl.stale()
	if err != nil {
		return err
	}
	for _, f := range stale {
		if err := os.Remove(filepath.Join(pl.root, filepath.FromSlash(f.path))); err != nil {
			if os.IsNotExist(err) {
				continue
			}
			return fmt.Errorf("hozoc: %s を消せない: %w", f.path, err)
		}
		removeEmptyDirs(pl.root, f.dir, f.path)
	}

	for _, f := range plan.Files {
		if err := writeIfChanged(filepath.Join(pl.root, filepath.FromSlash(string(f.Path))), []byte(f.Content)); err != nil {
			return fmt.Errorf("hozoc: %s を書けない: %w", f.Path, err)
		}
	}

	for _, dir := range pl.dirs {
		record := filepath.Join(pl.root, filepath.FromSlash(dir), OutputsFile)
		data := pl.record(dir)
		if data == nil {
			if err := os.Remove(record); err != nil && !os.IsNotExist(err) {
				return fmt.Errorf("hozoc: %s/%s を消せない: %w", dir, OutputsFile, err)
			}
			continue
		}
		if err := writeIfChanged(record, data); err != nil {
			return fmt.Errorf("hozoc: %s/%s を書けない: %w", dir, OutputsFile, err)
		}
	}
	return nil
}

// UpToDate は生成済みファイルと .hozoc-outputs.json が現在の仕様・設定の出力と一致するかを返す。
// a.planned には依存せず、最新の解析結果から毎回照合する。
func (s outputsSync) UpToDate(ctx context.Context) (bool, error) {
	a := s.a
	if err := ctx.Err(); err != nil {
		return false, err
	}
	p := a.checked
	if p == nil {
		var err error
		if p, err = a.load(true); err != nil {
			return false, err
		}
	}
	if p.NoConfig {
		return false, noConfig(p)
	}
	pl, err := a.collect(ctx, p, nil)
	if err != nil {
		return false, err
	}
	for _, o := range pl.outputs {
		if old, err := os.ReadFile(filepath.Join(pl.root, filepath.FromSlash(o.path))); err != nil || !bytes.Equal(old, o.content) {
			return false, nil
		}
	}
	for _, dir := range pl.dirs {
		record, err := os.ReadFile(filepath.Join(pl.root, filepath.FromSlash(dir), OutputsFile))
		if err != nil && !os.IsNotExist(err) {
			return false, fmt.Errorf("hozoc: %s/%s を読めない: %w", dir, OutputsFile, err)
		}
		if want := pl.record(dir); !bytes.Equal(record, want) {
			return false, nil
		}
	}
	return true, nil
}

func (s outputsSync) OutOfDate(ctx context.Context) (bool, error) {
	upToDate, err := s.UpToDate(ctx)
	if err != nil {
		return false, err
	}
	return !upToDate, nil
}

type staleFile struct {
	path string
	dir  string
}

// stale は前回の .hozoc-outputs.json にあり今回の出力に含まれない残存ファイルを返す。
// 出力先 dir 外を指す記録パスは安全のため無視する。
func (pl *outputPlan) stale() ([]staleFile, error) {
	current := map[string]bool{}
	for _, o := range pl.outputs {
		current[o.path] = true
	}
	var out []staleFile
	seen := map[string]bool{}
	for _, dir := range pl.dirs {
		previous, err := readOutputsFile(pl.root, dir)
		if err != nil {
			return nil, err
		}
		for _, prev := range previous {
			if current[prev] || seen[prev] || !config.Under(prev, dir) {
				continue
			}
			if _, err := os.Lstat(filepath.Join(pl.root, filepath.FromSlash(prev))); os.IsNotExist(err) {
				continue
			}
			seen[prev] = true
			out = append(out, staleFile{path: prev, dir: dir})
		}
	}
	return out, nil
}

// readOutputsFile は <root>/<dir>/.hozoc-outputs.json のパス一覧を正規化して返す（未存在時は nil）。
func readOutputsFile(root, dir string) ([]string, error) {
	data, err := os.ReadFile(filepath.Join(root, filepath.FromSlash(dir), OutputsFile))
	if err != nil {
		if os.IsNotExist(err) {
			return nil, nil
		}
		return nil, fmt.Errorf("hozoc: %s/%s を読めない: %w", dir, OutputsFile, err)
	}
	var paths []string
	if err := json.Unmarshal(data, &paths); err != nil {
		return nil, fmt.Errorf("hozoc: %s/%s を読めない: %w", dir, OutputsFile, err)
	}
	for i, p := range paths {
		paths[i] = config.CleanRel(p)
	}
	return paths, nil
}

// removeEmptyDirs は removed の親ディレクトリを dir 未満の範囲で空である限り削除する（dir 自体は残す）。
func removeEmptyDirs(root, dir, removed string) {
	for d := path.Dir(removed); config.Under(d, dir); d = path.Dir(d) {
		if err := os.Remove(filepath.Join(root, filepath.FromSlash(d))); err != nil {
			return
		}
	}
}

func writeIfChanged(abs string, content []byte) error {
	if old, err := os.ReadFile(abs); err == nil && bytes.Equal(old, content) {
		return nil
	}
	if err := os.MkdirAll(filepath.Dir(abs), 0o755); err != nil {
		return err
	}
	return os.WriteFile(abs, content, 0o644)
}
