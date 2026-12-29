package tests

import (
	"bytes"
	"encoding/json"
	"io"
	"os"
	"path"
	"path/filepath"
	"sort"
	"strings"
	"testing"
)

// copySpecs は、サンプルのすべての .hozo（サンプルの中のプラグインの語彙を含む）を、同じ相対パスで root に写す。
// hozo.toml は写さない（testCheck の、言語の検査だけの形）。設定がなければ、hozoc はルートの下のすべての .hozo を
// 仕様として読むので、プラグインの語彙も、宣言として読まれる。
func (s *sampleProject) copySpecs(t *testing.T, root string) {
	t.Helper()
	n := 0
	err := filepath.WalkDir(s.dir, func(p string, d os.DirEntry, err error) error {
		if err != nil || d.IsDir() || !strings.HasSuffix(d.Name(), ".hozo") {
			return err
		}
		rel, err := filepath.Rel(s.dir, p)
		if err != nil {
			return err
		}
		data, err := os.ReadFile(p)
		if err != nil {
			return err
		}
		dst := filepath.Join(root, rel)
		if err := os.MkdirAll(filepath.Dir(dst), 0o755); err != nil {
			return err
		}
		n++
		return os.WriteFile(dst, data, 0o644)
	})
	if err != nil {
		t.Fatal(err)
	}
	if n == 0 {
		t.Fatalf("%s に .hozo がない", s.dir)
	}
}

// pluginPathEnv は、HOZO_PLUGIN_PATH だけが dir である環境。
func pluginPathEnv(dir string) func(string) string {
	return func(name string) string {
		if name == pluginPathVar {
			return dir
		}
		return ""
	}
}

// hozocMainEnv は、dir を作業ディレクトリにして、hozoc の実行ファイル bin（TestMain がビルドしたもの）を走らせ、終了コードを返す。環境変数は、
// env が返すものだけを渡す（プロセスの環境の HOZO_* は、渡さない。ホームは、空のディレクトリ: CONTRIBUTING.md「環境からの独立」）。
func hozocMainEnv(bin, dir string, env func(string) string, args []string, stdout, stderr io.Writer) int {
	return hozocRun(bin, dir, []string{"HOZO_PLUGIN_PATH=" + env(pluginPathVar), "HOZO_CONFIG=" + env("HOZO_CONFIG")}, args, stdout, stderr)
}

// hasGoSources は、プラグインのディレクトリ dir に、ビルドする実装（テストでない Go のファイル）があるか。
func hasGoSources(dir string) bool {
	sources, _ := filepath.Glob(filepath.Join(dir, "*.go"))
	for _, f := range sources {
		if !strings.HasSuffix(f, "_test.go") {
			return true
		}
	}
	return false
}

// pathUnder は、パス a（"/" 区切り）が、ディレクトリ dir の下か（dir そのものは、下ではない。dir が "" なら、ルート）。
func pathUnder(a, dir string) bool {
	if a == dir || a == "" || a == ".." || strings.HasPrefix(a, "../") {
		return false
	}
	return dir == "" || strings.HasPrefix(a, dir+"/")
}

// project は、サンプルの入力を一時ディレクトリに写し、そのルートと、hozoc に渡す環境（リポジトリの plugins/ を
// HOZO_PLUGIN_PATH に持つ。plugins/language/spec/plugin-protocol.hozo「探索」の 2）を返す。hozo.toml は本物のまま。まだ動かせないトランスパイラが
// あれば、代役を置く（placeStandIns）: 代役のプラグインのディレクトリは、HOZO_PLUGIN_PATH の、リポジトリの plugins/ の後ろ。
func (s *sampleProject) project(t *testing.T) (string, func(string) string) {
	t.Helper()
	tmp := t.TempDir()
	root := filepath.Join(tmp, "project")
	s.copyInputs(t, root)
	plugins, err := filepath.Abs(repoPluginsDir)
	if err != nil {
		t.Fatal(err)
	}
	if len(s.standIns) == 0 {
		return root, pluginPathEnv(plugins)
	}
	standIns := filepath.Join(tmp, "stand-ins")
	s.placeStandIns(t, root, standIns)
	return root, pluginPathEnv(plugins + string(filepath.ListSeparator) + standIns)
}

// TestSamples は、hozocCommands のコマンドごとに、tests/samples/ の各サンプルについて、次を確かめる（tests/samples/README.md「テスト」）。
//
//   - check: サンプルの仕様と設定が、本物の hozo.toml とプラグインで、hozoc build --no-emit を error なしで通る。
//   - files: 期待する出力のファイル、sample.json、hozo.toml、出力先ごとの記録が合っている（hozoc を動かさない）。
//   - go: 期待する出力と人が書いたコードが、サンプルのモジュールで go vet と go test を通る。
//   - rust: Rust の期待する出力と人が書いたコードが、サンプルのクレートで cargo test を通る（Cargo.toml のあるサンプルだけ）。
//   - transpilers/<名前>: hozoc build の出力のうち、そのトランスパイラのファイルが、期待する出力とバイト単位で同じ。
//   - transpilers/all: hozoc build の出力の全体が、期待する出力と同じ（余分なファイルがなく、記録が同じ）。
//
// go と rust は飛ばさない。設計文書の版が今の hozoc より先にある間は、check と transpilers/* を、版を名指しして飛ばす（docsAhead）。
// まだないトランスパイラは、ファイルを返さない代役に置き換えて、check と、あるトランスパイラの
// transpilers/<名前> を走らせる。まだないトランスパイラの transpilers/<名前> は、足りないものを名指しして飛ばし、transpilers/all は、
// トランスパイラがそろった単位の出力先だけを比べる。本物の hozo.toml を読めないときは、どれも飛ばし、check だけは、設定を使わない
// 言語の検査に落として通す（testCheck）。
//
// 仕様だけのサンプル（sample.json の "specOnly": true）は、check だけを持つ: 期待する出力がないと申告しているので、
// files、go、transpilers は、飛ばすのではなく、作らない。申告と食い違うもの（出力の単位、go.mod、transpilers）があれば、
// そのサンプルは失敗する（loadSample）。
func TestSamples(t *testing.T) {
	requireGo(t)
	manifests, err := filepath.Glob(filepath.Join(samplesDir, "*", sampleManifestFile))
	if err != nil {
		t.Fatal(err)
	}
	if len(manifests) == 0 {
		t.Fatalf("%s にサンプルがない", samplesDir)
	}
	for _, c := range hozocCommands {
		if !c.samples {
			continue
		}
		t.Run(c.name, func(t *testing.T) {
			for _, m := range manifests {
				name := filepath.Base(filepath.Dir(m))
				t.Run(name, func(t *testing.T) {
					s := loadSample(t, name)
					s.hozoc = c.bin
					s.command = c
					t.Run("check", s.testCheck)
					if s.specOnly {
						return
					}
					t.Run("files", s.testFiles)
					t.Run("go", s.testGo)
					if s.hasCargo() {
						t.Run("rust", s.testRust)
					}
					t.Run("transpilers", s.testTranspilers)
					if c.tests && len(s.testMaps()) > 0 {
						t.Run("tests", s.testTests)
					}
				})
			}
		})
	}
}

// testCheck は、サンプルの仕様と設定が hozoc build --no-emit を error なしで通ること。サンプルの入力を一時ディレクトリに写し、
// 本物の hozo.toml のまま、サンプルの中のプラグインと、リポジトリの plugins/ のプラグインで確かめる。warning は許し、表示する。
// まだないトランスパイラは、代役に置き換える（project）。代役は、マニフェストだけが要る（check はトランスパイラを起動しない）。
//
// 本物の hozo.toml を今の hozoc が読めない（blocked）間は、**言語の検査だけ**に落とす: すべての .hozo（サンプルの中の
// プラグインの語彙を含む）だけを写し、設定なしで hozoc build --no-emit を通す（hozo.toml がなければ、hozoc は設定の検査 CFG_REQ* を
// しない。plugins/language/spec/config.hozo「置き場と探し方」）。落としたことと、足りないものは、ログに書く。足りないものがそろえば、本物の設定での
// 検査に戻る。
func (s *sampleProject) testCheck(t *testing.T) {
	s.skipIfAhead(t, "hozoc build --no-emit を、このサンプルに掛けられない")
	root, env := "", func(string) string { return "" }
	if len(s.blocked) > 0 {
		t.Logf("言語の検査だけに落とした（設定 %s と、プラグインの検査は、まだ確かめていない）。足りないもの:\n  - %s\nそろえば、本物の hozo.toml で走る",
			configFile, strings.Join(s.blocked, "\n  - "))
		root = filepath.Join(t.TempDir(), "project")
		s.copySpecs(t, root)
	} else {
		root, env = s.project(t)
		if len(s.absent) > 0 {
			t.Logf("まだないトランスパイラを、ファイルを返さない代役に置き換えた:\n  - %s", strings.Join(s.absentReasons(), "\n  - "))
		}
	}
	var stdout, stderr bytes.Buffer
	if code := hozocMainEnv(s.hozoc, root, env, []string{"build", "--no-emit"}, &stdout, &stderr); code != 0 {
		t.Fatalf("hozoc build --no-emit の終了コード %d\n%s%s", code, stdout.String(), stderr.String())
	}
	t.Logf("hozoc build --no-emit:\n%s", stdout.String())
}

// testFiles は、hozoc を動かさずに確かめられること: 期待する出力のファイルと、sample.json と、hozo.toml と、
// 出力先ごとの記録（.hozoc-outputs.json）が合っている。
//
//   - 単位の out は、どれも gen/<その単位のトランスパイラの名前の一つ>/ の下（tests/samples/README.md「置き方」。決定 REPO_ADR160）。
//   - 基底が rust の単位（out が gen/rust/ の下）があることと、サンプルのルートに Cargo.toml があることが、同じ。
//   - 単位に書いたトランスパイラは、どれも sample.json にあり、sample.json のトランスパイラは、どれかの単位が使っている。
//   - sample.json のファイルは、どれもあり、どれかの単位の out の下にある。
//   - 単位の out の下のファイルは、記録と、人が書いて置くファイル（handwritten）を除いて、どれも sample.json のどれかの
//     トランスパイラのファイル（hozoc 本体はコードを出力しない。出どころのないファイルを置かせない）。
//   - 記録は、そのディレクトリの下のファイル（もっと深い記録のあるディレクトリの下のものを除く）のパスを、
//     辞書順に並べた JSON の配列（cli/spec/cli.hozo の CLI_REQ19）。記録の下にないファイルはない。
//
// 単位（out と transpilers）は、今の hozoc が読んだ hozo.toml から取る。読めなければ、単位が欠けるので、理由を示して飛ばす。
func (s *sampleProject) testFiles(t *testing.T) {
	if len(s.unreadable) > 0 {
		t.Skipf("飛ばす（単位の out と transpilers が分からない）。足りないもの:\n  - %s\nそろえば、何も変えずに走る", strings.Join(s.unreadable, "\n  - "))
	}
	used := map[string]bool{}
	outs := s.outs()
	for _, u := range s.cfg.Units {
		// 単位の out は、gen/<言語>/ の下（tests/samples/README.md「置き方」。決定 REPO_ADR160）。<言語> は、単位の基底の名前だが、
		// 基底かどうかは、プラグインがまだないと分からないので、その単位のトランスパイラの名前の一つであることだけを見る。
		if unitBase(u) == "" {
			t.Errorf("%s: %d 番目の [[emit]] の out %q が、gen/<その単位の基底の名前>/ の下にない", configFile, u.Index, u.Out)
		}
		for _, name := range u.Transpilers {
			used[name] = true
			if _, ok := s.files[name]; !ok {
				t.Errorf("%s が単位に書いたトランスパイラ %s が、%s にない", configFile, name, sampleManifestFile)
			}
		}
	}
	// 基底が rust の単位があるサンプルは、Rust のクレートで（サブテスト rust が、その出力を動かす）、その逆も言える
	switch rust := s.rustOuts(); {
	case len(rust) > 0 && !s.hasCargo():
		t.Errorf("%s: 基底が rust の単位（%s）があるのに、%s がない（Rust の出力を、動かして確かめられない）", s.dir, strings.Join(rust, "、"), cargoManifest)
	case len(rust) == 0 && s.hasCargo():
		t.Errorf("%s: %s があるのに、基底が rust の単位（out が gen/rust/ の下）がない", s.dir, cargoManifest)
	}
	for _, name := range s.names() {
		if !used[name] {
			t.Errorf("%s のトランスパイラ %s を、%s のどの単位も使っていない", sampleManifestFile, name, configFile)
		}
		for _, f := range s.files[name] {
			underOut := false
			for _, out := range outs {
				underOut = underOut || pathUnder(f, out)
			}
			if !underOut {
				t.Errorf("%s: %s のファイル %s が、どの単位の out の下にもない", sampleManifestFile, name, f)
			}
		}
	}

	want := s.expected(t)
	listed := map[string][]string{} // 記録のあるディレクトリ → その記録が挙げるはずのファイル
	for p := range want {
		if path.Base(p) == outputsFile {
			listed[path.Dir(p)] = nil
		}
	}
	for _, p := range sortedKeys(want) {
		if path.Base(p) == outputsFile || s.handwritten[p] {
			continue
		}
		if s.owner[p] == "" {
			t.Errorf("%s/%s は、%s のどのトランスパイラのファイルでもない", s.dir, p, sampleManifestFile)
		}
		dir, found := "", false
		for d := range listed {
			if pathUnder(p, d) && (!found || len(d) > len(dir)) {
				dir, found = d, true
			}
		}
		if !found {
			t.Errorf("%s/%s を下に持つ記録（%s）がない", s.dir, p, outputsFile)
			continue
		}
		listed[dir] = append(listed[dir], p)
	}
	for f, name := range s.owner {
		if _, ok := want[f]; !ok {
			t.Errorf("%s/%s: %s が出すはずのファイルがない（%s）", s.dir, f, name, sampleManifestFile)
		}
	}
	for dir, paths := range listed {
		sort.Strings(paths)
		data, err := json.MarshalIndent(paths, "", "  ")
		if err != nil {
			t.Fatal(err)
		}
		record := path.Join(dir, outputsFile)
		if got := append(data, '\n'); !bytes.Equal(want[record], got) {
			t.Errorf("%s/%s が、その下のファイルの一覧と違う:\n%s", s.dir, record, firstDiff(string(want[record]), string(got)))
		}
	}
}
