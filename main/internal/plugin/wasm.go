package plugin

import (
	"context"
	"crypto/sha256"
	"encoding/hex"
	"errors"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"runtime"
	"sort"
	"sync"
	"testing"
	"time"

	"github.com/tetratelabs/wazero"
	"github.com/tetratelabs/wazero/experimental"
	"github.com/tetratelabs/wazero/imports/wasi_snapshot_preview1"
	"github.com/tetratelabs/wazero/sys"
)

// engine はキャッシュ配置先と途中中断可否の組ごとにプロセス内で共有される（runMu が保護）。
//
// wazero のコンパイルキャッシュはファイル名から最終使用時刻を取れないため、WASM 内容ハッシュごとにディレクトリと
// Runtime を分ける。また WithCloseOnContextDone の有無で生成機械語が変わるにもかかわらず wazero 側のキャッシュキーに
// 含まれないため、stoppable=true（中断可能だが低速）のキャッシュは別ディレクトリへ分離する。
type engine struct {
	place     string // "" の場合はディスクキャッシュ無効
	stoppable bool
	loaded    map[[sha256.Size]byte]*loaded
	files     map[string]wasmFile
}

type loaded struct {
	rt       wazero.Runtime
	compiled wazero.CompiledModule
}

type wasmFile struct {
	size    int64
	modTime int64
	key     [sha256.Size]byte
}

type engineKey struct {
	place     string
	stoppable bool
}

var (
	engines           = map[engineKey]*engine{}
	cacheLimit  int64 = 1 << 30
	usedEntries       = map[string]bool{} // このプロセスで使用したキャッシュエントリ（上限超過時も削除対象外）
)

func cachePlace(cacheDir string, stoppable bool) string {
	if cacheDir == "" {
		base, err := os.UserCacheDir()
		if err != nil {
			return ""
		}
		cacheDir = filepath.Join(base, "hozo")
	}
	if stoppable {
		return filepath.Join(cacheDir, "wasm-stoppable")
	}
	return filepath.Join(cacheDir, "wasm")
}

func engineFor(cacheDir string, stoppable bool) *engine {
	key := engineKey{cachePlace(cacheDir, stoppable), stoppable}
	if e := engines[key]; e != nil {
		return e
	}
	e := &engine{place: key.place, stoppable: stoppable, loaded: map[[sha256.Size]byte]*loaded{}, files: map[string]wasmFile{}}
	engines[key] = e
	return e
}

func (e *engine) module(path string) (*loaded, error) {
	info, err := os.Stat(path)
	if err != nil {
		return nil, fmt.Errorf("マニフェストの wasm のファイル %s がない: %w", path, err)
	}
	if f, ok := e.files[path]; ok && f.size == info.Size() && f.modTime == info.ModTime().UnixNano() {
		if l := e.loaded[f.key]; l != nil {
			return l, nil
		}
	}
	data, err := os.ReadFile(path)
	if err != nil {
		return nil, fmt.Errorf("マニフェストの wasm のファイル %s を読めない: %w", path, err)
	}
	key := sha256.Sum256(data)
	e.files[path] = wasmFile{size: info.Size(), modTime: info.ModTime().UnixNano(), key: key}
	if l := e.loaded[key]; l != nil {
		return l, nil
	}
	entry := ""
	if e.place != "" {
		entry = filepath.Join(e.place, hex.EncodeToString(key[:]))
	}
	rt, err := e.runtime(entry)
	if err != nil {
		return nil, fmt.Errorf("WASM の実行環境を作れない: %w", err)
	}
	m, err := rt.CompileModule(experimental.WithCompilationWorkers(context.Background(), runtime.GOMAXPROCS(0)), data)
	if err != nil {
		_ = rt.Close(context.Background())
		return nil, fmt.Errorf("%s を WASM として読めない: %w", path, err)
	}
	l := &loaded{rt: rt, compiled: m}
	e.loaded[key] = l
	if entry != "" {
		usedEntries[entry] = true
		now := time.Now()
		_ = os.Chtimes(entry, now, now)
		trimCache(filepath.Dir(e.place))
	}
	return l, nil
}

func (e *engine) runtime(entry string) (wazero.Runtime, error) {
	var cache wazero.CompilationCache
	if entry != "" {
		if c, err := wazero.NewCompilationCacheWithDir(entry); err == nil {
			cache = c
		}
	}
	if cache == nil {
		cache = wazero.NewCompilationCache()
	}
	ctx := context.Background()
	rt := wazero.NewRuntimeWithConfig(ctx, wazero.NewRuntimeConfig().WithCloseOnContextDone(e.stoppable).WithCompilationCache(cache))
	if _, err := wasi_snapshot_preview1.Instantiate(ctx, rt); err != nil {
		_ = rt.Close(ctx)
		return nil, err
	}
	return rt, nil
}

type cacheEntry struct {
	path    string
	size    int64
	modTime time.Time
}

// trimCache は wasm / wasm-stoppable キャッシュ合計が cacheLimit を超えた場合に古いエントリから削除する。
func trimCache(base string) {
	var entries []cacheEntry
	var total int64
	for _, sub := range []string{"wasm", "wasm-stoppable"} {
		dir := filepath.Join(base, sub)
		list, err := os.ReadDir(dir)
		if err != nil {
			continue
		}
		for _, d := range list {
			info, err := d.Info()
			if err != nil {
				continue
			}
			c := cacheEntry{path: filepath.Join(dir, d.Name()), modTime: info.ModTime()}
			_ = filepath.WalkDir(c.path, func(_ string, f os.DirEntry, err error) error {
				if err == nil && f.Type().IsRegular() {
					if fi, err := f.Info(); err == nil {
						c.size += fi.Size()
					}
				}
				return nil
			})
			entries = append(entries, c)
			total += c.size
		}
	}
	if total <= cacheLimit {
		return
	}
	sort.Slice(entries, func(i, j int) bool {
		if !entries[i].modTime.Equal(entries[j].modTime) {
			return entries[i].modTime.Before(entries[j].modTime)
		}
		return entries[i].path < entries[j].path
	})
	for _, c := range entries {
		if total <= cacheLimit {
			return
		}
		if usedEntries[c.path] {
			continue
		}
		if os.RemoveAll(c.path) == nil {
			total -= c.size
		}
	}
}

// runWasm は path の WASI _start をサンドボックス（stdio と決定的な疑似時計・乱数のみ）で実行し終了コードを返す。
func runWasm(ctx context.Context, cacheDir, path string, stdin io.Reader, stdout, stderr io.Writer) (int, error) {
	abs, err := filepath.Abs(path)
	if err != nil {
		return 0, err
	}
	l, err := engineFor(cacheDir, ctx.Done() != nil).module(abs)
	if err != nil {
		return 0, err
	}
	cfg := wazero.NewModuleConfig().WithName("").WithStdin(stdin).WithStdout(stdout).WithStderr(stderr)
	if dir, ok := testMount(abs); ok {
		cfg = cfg.WithFSConfig(wazero.NewFSConfig().WithDirMount(dir, "/"))
	}
	mod, err := l.rt.InstantiateModule(ctx, l.compiled, cfg)
	if mod != nil {
		_ = mod.Close(context.Background())
	}
	if err == nil {
		return 0, nil
	}
	var exit *sys.ExitError
	if errors.As(err, &exit) {
		switch exit.ExitCode() {
		case sys.ExitCodeContextCanceled, sys.ExitCodeDeadlineExceeded:
			return 0, err
		}
		return int(exit.ExitCode()), nil
	}
	return 0, err
}

var (
	testMountsMu sync.Mutex
	testMounts   = map[string]string{}
)

// MountForTest はテスト実行中のみ wasm に対して dir を "/" としてマウントする（非テスト時は panic）。
func MountForTest(wasm, dir string) (undo func()) {
	if !testing.Testing() {
		panic("plugin.MountForTest は、テストの中でだけ呼べる")
	}
	abs, err := filepath.Abs(wasm)
	if err != nil {
		panic(err)
	}
	testMountsMu.Lock()
	testMounts[abs] = dir
	testMountsMu.Unlock()
	return func() {
		testMountsMu.Lock()
		delete(testMounts, abs)
		testMountsMu.Unlock()
	}
}

func testMount(abs string) (string, bool) {
	testMountsMu.Lock()
	defer testMountsMu.Unlock()
	dir, ok := testMounts[abs]
	return dir, ok
}
