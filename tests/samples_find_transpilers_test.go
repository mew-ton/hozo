package tests

import (
	"fmt"
	"os"
	"path"
	"path/filepath"
	"sort"
	"strings"
	"testing"
)

// findTranspilers は、サンプルのトランスパイラ（sample.json の名前）のうち、今は動かせないもの（absent）を調べ、それぞれを
// 代役に置き換える手順（standIns）を作る。動かせるのは、pluginDirs のどれかのプラグインのマニフェストを今の hozoc が読め、
// そのマニフェストがその名前のトランスパイラを提供し、プラグインに実装があるとき。
//
// 代役は、ファイルを返さないトランスパイラ: マニフェストはあるが実装のないプラグインは、wasm の場所に、代役を置く。プラグイン
// そのものがなければ、その単位の基底に相乗りするマニフェストを作る。その単位の基底そのものが、まだなければ（unitBase）、
// 基底の代役（requires を持たないマニフェスト）を作り、その単位のほかの、まだないトランスパイラは、それに相乗りする。
// 単位の基底が分からなければ、代役を置けない（blocked）。
func (s *sampleProject) findTranspilers(t *testing.T) {
	t.Helper()
	var unreadable []string                      // マニフェストを読めなかったプラグイン
	provided := map[string]*manifestTranspiler{} // 動かせるトランスパイラ
	unimplemented := map[string]string{}         // 実装のないプラグインのトランスパイラ → マニフェスト（サンプルのルートからの相対パス）
	unimplementedPlugin := map[string]string{}   // 同じく → プラグインのディレクトリ（理由に書く）
	seen := map[string]bool{}                    // プラグインの名前。近い場所のものを優先する（plugins/language/spec/plugin-protocol.hozo「探索」）
	for _, dir := range s.pluginDirs() {
		manifests, err := filepath.Glob(filepath.Join(dir, "*", manifestFile))
		if err != nil {
			t.Fatal(err)
		}
		sort.Strings(manifests)
		for _, p := range manifests {
			pluginDir := filepath.Dir(p)
			plugin := filepath.Base(pluginDir)
			if seen[plugin] {
				continue
			}
			seen[plugin] = true
			m, problems := loadManifest(p)
			if len(problems) > 0 || m == nil {
				// 読めない（MAN_REQ3）か、protocol が合わない（MAN_REQ1）。どちらも、今の hozoc はこのプラグインを使えない
				for _, why := range problems {
					unreadable = append(unreadable, fmt.Sprintf("今の hozoc が、マニフェスト %s を読めない: %s", filepath.ToSlash(filepath.Clean(p)), why))
				}
				continue
			}
			implemented := pluginImplemented(t, m, pluginDir)
			for i := range m.Transpilers {
				tr := &m.Transpilers[i]
				switch {
				case implemented:
					provided[tr.Name] = tr
				case dir != repoPluginsDir:
					if rel, err := filepath.Rel(s.dir, p); err == nil {
						unimplemented[tr.Name] = filepath.ToSlash(rel)
						unimplementedPlugin[tr.Name] = filepath.ToSlash(pluginDir)
					}
				}
			}
		}
	}
	var dirs []string
	for _, d := range s.pluginDirs() {
		dirs = append(dirs, filepath.ToSlash(filepath.Clean(d)))
	}
	for _, name := range s.names() {
		if provided[name] != nil {
			continue
		}
		if manifest, ok := unimplemented[name]; ok {
			s.absent[name] = fmt.Sprintf("プラグインの実装がまだない（%s に、テストでない Go のファイルも、マニフェストの wasm のファイルもない）", unimplementedPlugin[name])
			s.standIns = append(s.standIns, standIn{transpiler: name, manifest: manifest})
			continue
		}
		s.absent[name] = fmt.Sprintf("トランスパイラ %s がまだない（%s の、今の hozoc が動かせるどのプラグインも提供していない）", name, strings.Join(dirs, " と "))
		if len(unreadable) > 0 {
			s.absent[name] += "\n    " + strings.Join(unreadable, "\n    ")
		}
		// その単位の基底に相乗りする代役。基底そのものが、まだなければ、基底の代役
		in := standIn{transpiler: name}
		for _, u := range s.cfg.Units {
			if !containsString(u.Transpilers, name) {
				continue
			}
			base := ""
			for _, n := range u.Transpilers {
				if tr := provided[n]; tr != nil && tr.Base {
					base, in.language = n, tr.Language
				}
			}
			if base == "" {
				// 動かせる基底がない: 単位の out が名指しする基底（unitBase）が、まだないトランスパイラなら、それが、基底の代役になる
				base = unitBase(u)
				if base == "" || provided[base] != nil || unimplemented[base] != "" {
					s.blocked = append(s.blocked, fmt.Sprintf("%s（%d 番目の [[emit]] の基底が分からないので、代役も置けない）", s.absent[name], u.Index))
					continue
				}
				in.language = base
			}
			if base != name && !containsString(in.requires, base) {
				in.requires = append(in.requires, base)
			}
		}
		s.standIns = append(s.standIns, in)
	}
}

// unitBase は、単位の out が名指しする、その単位の基底の名前: out は gen/<その単位の基底の名前>/ の下にある
// （tests/samples/README.md「置き方」。決定 REPO_ADR160）。その形でなければ ""。
func unitBase(u projectUnit) string {
	parts := strings.Split(path.Clean(filepath.ToSlash(u.Out)), "/")
	if len(parts) < 3 || parts[0] != "gen" || !containsString(u.Transpilers, parts[1]) {
		return ""
	}
	return parts[1]
}

func containsString(list []string, s string) bool {
	for _, x := range list {
		if x == s {
			return true
		}
	}
	return false
}

// absentReasons は、動かせないトランスパイラの理由（名前の辞書順）。
func (s *sampleProject) absentReasons() []string {
	var out []string
	for _, name := range s.names() {
		if why, ok := s.absent[name]; ok {
			out = append(out, why)
		}
	}
	return out
}

// placeStandIns は、root に写したプロジェクトに、代役を置く（tests/samples/README.md「飛ばす条件」）: 実装のないプラグインは、
// マニフェストの wasm の場所に、代役の WASM を置き、プラグインそのものがないトランスパイラは、dir（HOZO_PLUGIN_PATH で渡す
// ディレクトリ）に、代役のプラグインを作る。
func (s *sampleProject) placeStandIns(t *testing.T, root, dir string) {
	t.Helper()
	for _, in := range s.standIns {
		if in.manifest != "" {
			p := filepath.Join(root, filepath.FromSlash(in.manifest))
			m, problems := loadManifest(p)
			if m == nil {
				t.Fatalf("%s を読めない: %v", in.manifest, problems)
			}
			placeStandIn(t, m.Wasm)
			continue
		}
		placeStandInPlugin(t, dir, in.transpiler, in.language, in.requires)
	}
}

// pluginImplemented は、マニフェスト m のプラグインに、動かすものがあるか。サンプルは、マニフェストと語彙と期待する出力を、
// プラグインの実装より先に書く（CONTRIBUTING.md「サンプル」）。マニフェストのディレクトリ（main パッケージの置き場。
// CONTRIBUTING.md「plugins/<名前>」）に、テストでない Go のファイル（TestMain が、WASM にビルドする）か、マニフェストの wasm の
// ファイルがあれば、実装があるとする。
func pluginImplemented(t *testing.T, m *pluginManifest, dir string) bool {
	t.Helper()
	if hasGoSources(dir) {
		return true
	}
	_, err := os.Stat(m.Wasm)
	return err == nil
}

// skipIfBlocked は、hozoc を本物の hozo.toml で走らせるサブテストを、走らせられない理由があれば、それを名指しして飛ばす。
func (s *sampleProject) skipIfBlocked(t *testing.T, what string) {
	t.Helper()
	if len(s.blocked) > 0 {
		t.Skipf("飛ばす（%s）。足りないもの:\n  - %s\nそろえば、何も変えずに走る", what, strings.Join(s.blocked, "\n  - "))
	}
}

// outs は、hozo.toml の単位の out（設定の順。ルートからの相対パス）。
func (s *sampleProject) outs() []string {
	var outs []string
	for _, u := range s.cfg.Units {
		outs = append(outs, u.Out)
	}
	return outs
}

// names はサンプルのトランスパイラの名前（辞書順）。
func (s *sampleProject) names() []string {
	var names []string
	for name := range s.files {
		names = append(names, name)
	}
	sort.Strings(names)
	return names
}

// expected は、サンプルの期待する出力（単位の out の下のすべてのファイル）を、サンプルのルートからの相対パス → 内容で返す。
func (s *sampleProject) expected(t *testing.T) map[string][]byte {
	t.Helper()
	want := map[string][]byte{}
	for _, out := range s.outs() {
		for p, content := range readTree(t, filepath.Join(s.dir, filepath.FromSlash(out))) {
			want[path.Join(out, p)] = content
		}
	}
	return want
}

// copyInputs は、サンプルの入力を root に写す: hozo.toml、.hozo、go.mod、go.sum と、サンプルの中のプラグイン（hozo.toml の
// plugin_dirs の下のすべて）。期待する出力（単位の out の下）と、人が書いたコードは写さない。ただし、出力先に人が書いて置くファイル（sample.json の handwritten）は、出力のコードがコンパイルできるように写す。
// go.mod は、生成したコードを、go の道具で確かめるのに要る（import パスは、hozo.toml の [options.go] の module から決まる:
// plugins/go/spec/go.hozo の Requirement.GO_REQ2（配置）の「パッケージと import パス」）。その replace は
// リポジトリへの相対パスなので、絶対パスに書き換える（root で、生成したコードを、go の道具で確かめられるように）。
func (s *sampleProject) copyInputs(t *testing.T, root string) {
	t.Helper()
	sample, err := filepath.Abs(s.dir)
	if err != nil {
		t.Fatal(err)
	}
	var pluginDirs, outs []string
	for _, d := range s.cfg.PluginDirs {
		pluginDirs = append(pluginDirs, d)
	}
	outs = s.outs()
	under := func(rel string, dirs []string) bool {
		for _, d := range dirs {
			if rel == d || pathUnder(rel, d) {
				return true
			}
		}
		return false
	}
	err = filepath.WalkDir(s.dir, func(p string, d os.DirEntry, err error) error {
		if err != nil {
			return err
		}
		rel, err := filepath.Rel(s.dir, p)
		if err != nil {
			return err
		}
		rel = filepath.ToSlash(rel)
		if d.IsDir() {
			if under(rel, outs) && !s.holdsHandwritten(rel) {
				return filepath.SkipDir
			}
			return nil
		}
		if under(rel, outs) && !s.handwritten[rel] {
			return nil // 期待する出力は、写さない。人が書いて置くファイルは、出力のコードのために写す
		}
		name := d.Name()
		isInput := name == configFile || name == "go.mod" || name == "go.sum" || strings.HasSuffix(name, ".hozo") || s.handwritten[rel]
		if !isInput && !under(rel, pluginDirs) {
			return nil
		}
		data, err := os.ReadFile(p)
		if err != nil {
			return err
		}
		if rel == "go.mod" {
			// replace の先（サンプルからの相対パス）を、絶対パスにする
			lines := strings.Split(string(data), "\n")
			for i, l := range lines {
				if module, rel, ok := strings.Cut(l, " => "); ok && strings.HasPrefix(rel, ".") {
					lines[i] = module + " => " + filepath.ToSlash(filepath.Join(sample, filepath.FromSlash(rel)))
				}
			}
			data = []byte(strings.Join(lines, "\n"))
		}
		dst := filepath.Join(root, filepath.FromSlash(rel))
		if err := os.MkdirAll(filepath.Dir(dst), 0o755); err != nil {
			return err
		}
		return os.WriteFile(dst, data, 0o644)
	})
	if err != nil {
		t.Fatal(err)
	}
}

// holdsHandwritten は、ディレクトリ dir（サンプルのルートからの相対パス）の下に、人が書いて置くファイルがあるか。
func (s *sampleProject) holdsHandwritten(dir string) bool {
	for f := range s.handwritten {
		if pathUnder(f, dir) {
			return true
		}
	}
	return false
}
