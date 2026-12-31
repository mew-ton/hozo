package tsbase

import (
	"flag"
	"fmt"
	"os"
	"path/filepath"
	"sort"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/hozotest"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// 入力は testdata/<名前>/ の小さなプロジェクト（hozo.toml と .hozo）。期待する出力は testdata/<名前>/expected/（プロジェクトのルートからの
// 相対パスの木）。置き直すのは `cd plugins/ts && go test ./... -update` で、差分は、仕様に照らして読む。

var update = flag.Bool("update", false, "ゴールデン（testdata/<名前>/expected/）を書き直す")

func loadViews(t *testing.T, name string) []*ir.View {
	t.Helper()
	plugins, err := filepath.Abs(filepath.Join("..", "..", ".."))
	if err != nil {
		t.Fatal(err)
	}
	return hozotest.Views(t, filepath.Join("testdata", name), hozotest.Options{PluginDirs: []string{plugins}})
}

// emitViews は、views のそれぞれを出力し、ファイル（パス → 内容）と、診断を集める。
func emitViews(t *testing.T, views []*ir.View) (map[string]string, []plugin.Diagnostic) {
	t.Helper()
	files := map[string]string{}
	var diags []plugin.Diagnostic
	for _, v := range views {
		out, errs, err := Emit(&sdk.TranspileRequest{Protocol: ir.Version, Transpiler: TranspilerName, View: v})
		if err != nil {
			t.Fatalf("%s: %v", v.Viewer, err)
		}
		diags = append(diags, errs...)
		if len(errs) > 0 && len(out) > 0 {
			t.Errorf("%s: 診断があるのに、ファイルを返した", v.Viewer)
		}
		for _, f := range out {
			if _, dup := files[f.Path]; dup {
				t.Errorf("二つの出力が同じパス %s を返した", f.Path)
			}
			files[f.Path] = f.Content
		}
	}
	return files, diags
}

func readTree(t *testing.T, dir string) map[string]string {
	t.Helper()
	out := map[string]string{}
	err := filepath.WalkDir(dir, func(p string, d os.DirEntry, err error) error {
		if err != nil {
			if os.IsNotExist(err) {
				return filepath.SkipAll
			}
			return err
		}
		if d.IsDir() || d.Name() == humanAmbient {
			return nil
		}
		rel, err := filepath.Rel(dir, p)
		if err != nil {
			return err
		}
		data, err := os.ReadFile(p)
		if err != nil {
			return err
		}
		out[filepath.ToSlash(rel)] = string(data)
		return nil
	})
	if err != nil {
		t.Fatal(err)
	}
	return out
}

func sortedKeys(m map[string]string) []string {
	keys := make([]string, 0, len(m))
	for k := range m {
		keys = append(keys, k)
	}
	sort.Strings(keys)
	return keys
}

// humanAmbient は、人が書く ambient の値のファイル（TS_REQ1）。ゴールデンの木に置いて型の検査に使い、出力とは比べない。
const humanAmbient = "ambient.ts"

// compareTree は、出力 got を、入力 name のゴールデンと比べる。-update なら、先に書き直す。
func compareTree(t *testing.T, name string, got map[string]string) {
	t.Helper()
	dir := filepath.Join("testdata", name, "expected")
	for p := range got {
		if filepath.Base(p) == humanAmbient {
			t.Errorf("人が書く %s を出力した", p)
		}
	}
	if *update {
		for p := range readTree(t, dir) {
			if err := os.Remove(filepath.Join(dir, filepath.FromSlash(p))); err != nil {
				t.Fatal(err)
			}
		}
		for p, content := range got {
			full := filepath.Join(dir, filepath.FromSlash(p))
			if err := os.MkdirAll(filepath.Dir(full), 0o755); err != nil {
				t.Fatal(err)
			}
			if err := os.WriteFile(full, []byte(content), 0o644); err != nil {
				t.Fatal(err)
			}
		}
	}
	want := readTree(t, dir)
	if len(want) == 0 {
		t.Fatalf("ゴールデン %s がない（-update で作る）", dir)
	}
	for _, p := range sortedKeys(want) {
		if _, ok := got[p]; !ok {
			t.Errorf("%s を出力しなかった", p)
		}
	}
	for _, p := range sortedKeys(got) {
		w, ok := want[p]
		if !ok {
			t.Errorf("ゴールデンにない %s を出力した", p)
			continue
		}
		if got[p] != w {
			t.Errorf("%s がゴールデンと違う（-update で更新）:\n%s", p, firstDiff(w, got[p]))
		}
	}
}

func firstDiff(want, got string) string {
	w, g := strings.Split(want, "\n"), strings.Split(got, "\n")
	for i := 0; i < len(w) || i < len(g); i++ {
		var wl, gl string
		if i < len(w) {
			wl = w[i]
		}
		if i < len(g) {
			gl = g[i]
		}
		if wl != gl {
			return fmt.Sprintf("  %d 行目\n    want: %q\n    got:  %q", i+1, wl, gl)
		}
	}
	return "  （違いなし）"
}
