package tests

import (
	"bytes"
	"path/filepath"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/main/hozotest"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// TestViewSplitRoundTripOverProjects は、View を、やり取りの形（plugins/language/docs/ir.md「まとめた形」: 出力に依らない Spec と、出力ごとの OutputView）に分け、
// JSON にして読み直し、合わせたものが、もとの View と、同じ JSON になること: プラグインが受け取る View は、分けて送っても、中身が
// 変わらない。Spec の Program は、合成した model を含まない。入力は、単位を持つコーパスと、サンプル shop-server の View
// （本体の、テストの補助 main/hozotest の Views で得る）。
//
// サンプル shop-server は、実装が、まだないトランスパイラ rust（基底）の単位を持つ（tests/samples/README.md「飛ばす条件」）: その代役を
// 置いて、読む（View を作るのに要るのは、マニフェストだけ）。rust の実装（plugins/rust/hozo-plugin.toml）を置いたら、下の代役の二行（standIns）を消す。
func TestViewSplitRoundTripOverProjects(t *testing.T) {
	standIns := t.TempDir()
	hozotest.PlaceStandInPlugin(t, standIns, "rust", "rust", nil)
	inputs := map[string]string{
		"design":      corpusDir("design"),
		"state":       corpusDir("state"),
		"units":       corpusDir("units"),
		"view":        corpusDir("view"),
		"shop-server": filepath.Join(samplesDir, "shop-server"),
	}
	for name, dir := range inputs {
		t.Run(name, func(t *testing.T) {
			for _, v := range hozotest.Views(t, dir, hozotest.Options{PluginDirs: []string{repoPluginsDir, standIns}}) {
				want, err := ir.Marshal(v)
				if err != nil {
					t.Fatal(err)
				}
				splitRoundTrip(t, v, want)
			}
		})
	}
}

// splitRoundTrip は、View v（JSON は want）を、分けて、読み直して、合わせたものが、want と同じことを確かめる。
func splitRoundTrip(t *testing.T, v *ir.View, want []byte) {
	t.Helper()
	spec, out := v.Split()
	specJSON, err := ir.Marshal(spec)
	if err != nil {
		t.Fatal(err)
	}
	outJSON, err := ir.Marshal(out)
	if err != nil {
		t.Fatal(err)
	}
	for i := range spec.Program.Namespaces {
		for _, d := range spec.Program.Namespaces[i].Decls {
			if m, ok := ir.As[ir.Model](d); ok && m.SynthesizedFrom != nil && strings.Contains(m.Name, "$") {
				t.Errorf("%s: Spec の Program に、合成した model %s が残っている", v.Viewer, m.Name)
			}
		}
	}
	var spec2 ir.Spec
	var out2 ir.OutputView
	if err := ir.Unmarshal(specJSON, &spec2); err != nil {
		t.Fatalf("%s: Spec を読み直せない: %v", v.Viewer, err)
	}
	if err := ir.Unmarshal(outJSON, &out2); err != nil {
		t.Fatalf("%s: OutputView を読み直せない: %v", v.Viewer, err)
	}
	got, err := ir.Marshal(spec2.View(&out2))
	if err != nil {
		t.Fatal(err)
	}
	if !bytes.Equal(got, want) {
		t.Errorf("%s: 分けて、合わせた View が、もとの View と違う（%d バイト、もとは %d バイト）", v.Viewer, len(got), len(want))
	}
}
