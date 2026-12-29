package tests

import (
	"bytes"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// samplesDir はサンプルの置き場（tests/ からの相対パス）。
const samplesDir = "samples"

// sampleManifestFile は、サンプルのトランスパイラごとの事実を書いたファイル（tests/samples/README.md「sample.json」）。
const sampleManifestFile = "sample.json"

// repoPluginsDir は、リポジトリのプラグインの置き場（tests/ からの相対パス）。hozoc には HOZO_PLUGIN_PATH として渡す。
var repoPluginsDir = filepath.Join("..", "plugins")

// transpilersAll は、hozoc build の出力の全体を比べるサブテストの名前（transpilers/all）。トランスパイラの名前には使えない。
const transpilersAll = "all"

// sampleProject はサンプル一つ。
type sampleProject struct {
	hozoc   string        // 走らせる hozoc の実行ファイル（TestSamples が、コマンドごとに入れる）
	command *hozocCommand // 走らせる hozoc のコマンド
	name    string
	dir     string // サンプルのルート（tests/ からの相対パス）

	// specOnly は、sample.json の "specOnly": 仕様だけのサンプル（期待する出力を持たないと、サンプルが申告している）。
	// 真なら、transpilers は書けず、hozo.toml に出力の単位（[[emit]]）を置けない。確かめるのは check だけ。
	specOnly bool

	// files は sample.json: トランスパイラの名前 → 期待する出力のうち、そのトランスパイラが出すファイル
	// （サンプルのルートからの相対パス）。
	files map[string][]string
	// owner は、期待する出力のファイル → それを出すトランスパイラの名前（files の逆）。
	owner map[string]string
	// handwritten は sample.json の "handwritten": gen/ の下に、人が書いて置くファイル（サンプルのルートからの相対パス）。
	// どのトランスパイラの出力でもなく、記録にも載らない（tests/samples/README.md「sample.json」）。
	handwritten map[string]bool
	// tests は sample.json の tests（サブテスト tests の missing の入力）。期待する出力に、テストの対応表があるサンプルだけが持つ。
	tests *sampleTests

	// cfg は、loadConfig で読んだ、サンプルの本物の hozo.toml。
	cfg *projectConfig
	// unreadable は、cfg を読んだときの診断。空でなければ、今の hozoc はこの hozo.toml をまだ読めず、cfg の単位は欠けている。
	unreadable []string
	// absent は、サンプルのトランスパイラ（sample.json の名前）のうち、今は動かせないものと、その理由: プラグインがまだない、
	// マニフェストを読めない、実装がまだない。
	absent map[string]string
	// standIns は、absent のトランスパイラを、ファイルを返さない代役に置き換える手順（tests/samples/README.md「飛ばす条件」）。
	// copyInputs の後で、写したプロジェクトに当てる。
	standIns []standIn
	// blocked は、このサンプルに、本物の hozo.toml で hozoc build --no-emit / emit を掛けられない理由: unreadable と、代役を置けない
	// トランスパイラ（その単位に、動かせる基底がない）。空なら、hozoc を本物の hozo.toml で走らせるサブテストが走る。
	blocked []string
	// ahead は、設計文書の版が、今の hozoc の版より先にあるときの、その理由（docsAhead）。空でなければ、hozoc を走らせる
	// サブテスト（check と transpilers/*）は、言語の検査にも落とさず、飛ばす: 仕様そのものが、今の hozoc の読めない書き方で
	// 書かれていてよい。
	ahead string
}

// sampleTests は sample.json の tests（tests/samples/README.md「sample.json」）。
type sampleTests struct {
	// Skip は、除いて走らせる Go のテストのパターン（go test -skip に渡す）。
	Skip string `json:"skip"`
	// Missing は、そのとき、走っていないと名指しされるはずのテスト（<トランスパイラの名前>: <テストの名前>）。
	Missing []string `json:"missing"`
}

// irDoc は、IR の版の持ち主の仕様ファイル（tests/ からの相対パス）。
var irDoc = filepath.Join("..", "plugins", "language", "spec", "ir-spec.hozo")

// docVersion は、plugins/language/spec/ir-spec.hozo（IRSpec.Versioning）の「今の版は `"<版>"`」。
var docVersion = regexp.MustCompile("今の版は `\"([^\"]+)\"`")

// docsAhead は、仕様の版（plugins/language/spec/ir-spec.hozo の IRSpec.Versioning）が、今の hozoc の版（ir.Version）と違えば、その理由を返す。
// 仕様とサンプルは、実装より先に書く（CONTRIBUTING.md「テストの種類とルール」）。言語や IR を変える決定では、仕様の版が
// 先に上がり、サンプルは、その版の言語と出力で書かれる。同じなら ""。
func docsAhead(t *testing.T) string {
	t.Helper()
	data, err := os.ReadFile(irDoc)
	if err != nil {
		t.Fatal(err)
	}
	m := docVersion.FindSubmatch(data)
	if m == nil {
		t.Fatalf("%s に「今の版は `\"<版>\"`」がない", irDoc)
	}
	if doc := string(m[1]); doc != ir.Version {
		return fmt.Sprintf("仕様の版（plugins/language/spec/ir-spec.hozo）は %s、今の hozoc の版は %s: 仕様とサンプルが、実装より先にある。"+
			"サンプルは仕様の版の言語と出力で書いてあるので、今の hozoc では、仕様を読めず、仕様の通りの出力も作れない", doc, ir.Version)
	}
	return ""
}

// skipIfAhead は、hozoc を走らせるサブテストを、設計文書の版が今の hozoc より先にある間、二つの版を名指しして飛ばす。
func (s *sampleProject) skipIfAhead(t *testing.T, what string) {
	t.Helper()
	if s.ahead != "" {
		t.Skipf("飛ばす（%s）。足りないもの:\n  - %s\nhozoc がその版になれば、何も変えずに走る", what, s.ahead)
	}
}

// standIn は、まだ動かせないトランスパイラ一つを、ファイルを返さない代役に置き換える手順。
type standIn struct {
	transpiler string
	// manifest は、実装のないプラグインのマニフェスト（サンプルのルートからの相対パス）。その wasm の場所に、代役の WASM を置く
	// （マニフェストは、書き換えない: 語彙、requires、seams は本物のまま）。プラグインそのものがなければ ""。
	manifest string
	// language と requires は、プラグインそのものがないときに作る代役のマニフェストの中身: その単位の基底の言語と、基底の名前。
	// requires が空なら、基底の代役（その単位の基底そのものが、まだない）: language は、自分の名前。
	language string
	requires []string
}

// loadSample は、サンプルの sample.json と hozo.toml を読み、足りないもの（absent、blocked）を調べる。
func loadSample(t *testing.T, name string) *sampleProject {
	t.Helper()
	s := &sampleProject{name: name, dir: filepath.Join(samplesDir, name), files: map[string][]string{}, owner: map[string]string{}, absent: map[string]string{}}
	data, err := os.ReadFile(filepath.Join(s.dir, sampleManifestFile))
	if err != nil {
		t.Fatal(err)
	}
	var m struct {
		SpecOnly    bool `json:"specOnly"`
		Transpilers map[string]struct {
			Files []string `json:"files"`
		} `json:"transpilers"`
		Handwritten []string     `json:"handwritten"`
		Tests       *sampleTests `json:"tests"`
	}
	dec := json.NewDecoder(bytes.NewReader(data))
	dec.DisallowUnknownFields() // ほかのキー（これまでの pending、select）は書けない
	if err := dec.Decode(&m); err != nil {
		t.Fatalf("%s/%s を読めない: %v", s.dir, sampleManifestFile, err)
	}
	s.specOnly = m.SpecOnly
	switch {
	case s.specOnly && m.Transpilers != nil:
		t.Fatalf("%s/%s: specOnly のサンプルは、期待する出力を持たないので、transpilers を書けない", s.dir, sampleManifestFile)
	case !s.specOnly && len(m.Transpilers) == 0:
		t.Fatalf("%s/%s に transpilers がない（期待する出力を持たないサンプルなら \"specOnly\": true と書く）", s.dir, sampleManifestFile)
	}
	for name, tr := range m.Transpilers {
		if name == transpilersAll {
			t.Errorf("%s: トランスパイラの名前 %q は、サブテスト transpilers/%s と当たる", sampleManifestFile, name, transpilersAll)
		}
		s.files[name] = tr.Files
		for _, f := range tr.Files {
			if prev, dup := s.owner[f]; dup {
				t.Errorf("%s: %s が %s と %s の両方のファイルになっている", sampleManifestFile, f, prev, name)
			}
			s.owner[f] = name
		}
	}
	s.handwritten = map[string]bool{}
	for _, f := range m.Handwritten {
		if s.owner[f] != "" {
			t.Errorf("%s: %s は、handwritten と、%s のファイルの両方になっている", sampleManifestFile, f, s.owner[f])
		}
		if _, err := os.Stat(filepath.Join(s.dir, filepath.FromSlash(f))); err != nil {
			t.Errorf("%s: handwritten の %s がない", sampleManifestFile, f)
		}
		if !pathUnder(f, "gen") {
			t.Errorf("%s: handwritten の %s が、gen/ の下にない（gen/ の外のファイルは、どれも人が書くので、書かない）", sampleManifestFile, f)
		}
		s.handwritten[f] = true
	}
	// tests は、期待する出力に、テストの対応表があるサンプルだけが、書く
	s.tests = m.Tests
	switch maps := s.testMaps(); {
	case len(maps) > 0 && (s.tests == nil || s.tests.Skip == "" || len(s.tests.Missing) == 0):
		t.Errorf("%s: 期待する出力にテストの対応表（%s）があるので、tests（skip と missing）が要る", sampleManifestFile, strings.Join(maps, "、"))
	case len(maps) == 0 && s.tests != nil:
		t.Errorf("%s: 期待する出力にテストの対応表がないので、tests は書けない", sampleManifestFile)
	}
	if t.Failed() {
		t.FailNow()
	}

	// 本物の hozo.toml を、今の hozoc が読む。読めない書き方（まだ実装のない設定）があれば、診断が返る
	cfg, problems := loadConfig(filepath.Join(s.dir, configFile))
	s.cfg = cfg
	for _, why := range problems {
		s.unreadable = append(s.unreadable, fmt.Sprintf("今の hozoc が、%s/%s を読めない: %s", s.dir, configFile, why))
	}
	s.blocked = append(s.blocked, s.unreadable...)
	if s.specOnly {
		s.requireNoOutputs(t)
	}
	s.findTranspilers(t)
	s.ahead = docsAhead(t)
	return s
}

// requireNoOutputs は、仕様だけのサンプルが、出力を持たないことを確かめる: hozo.toml に出力の単位（[[emit]]）がなく、
// Go のモジュール（go.mod）でもない。どちらかがあれば、確かめられない出力か、走らせないコードを持つサンプルが、check だけで
// 通ってしまう。hozo.toml を読めないときは、単位が分からないので、それも失敗にする（仕様だけのサンプルは、今の hozoc が
// 読める設定で書く。まだないトランスパイラを待つ理由がない）。
func (s *sampleProject) requireNoOutputs(t *testing.T) {
	t.Helper()
	for _, why := range s.unreadable {
		t.Errorf("specOnly のサンプルの %s を読めない: %s", configFile, why)
	}
	if n := len(s.cfg.Units); n > 0 {
		t.Errorf("%s/%s: specOnly のサンプルなのに、出力の単位（[[emit]]）が %d つある。期待する出力を持つサンプルなら、%s に transpilers を書く",
			s.dir, configFile, n, sampleManifestFile)
	}
	if _, err := os.Stat(filepath.Join(s.dir, "go.mod")); err == nil {
		t.Errorf("%s: specOnly のサンプルなのに、go.mod がある（仕様だけのサンプルは、コードを持たない）", s.dir)
	}
	if t.Failed() {
		t.FailNow()
	}
}

// pluginDirs は、hozoc がこのサンプルのプラグインを探す場所（plugins/language/spec/plugin-protocol.hozo「探索」の順）: サンプルの
// hozo.toml の plugin_dirs（サンプルの中のプラグイン）と、リポジトリの plugins/（HOZO_PLUGIN_PATH として渡す）。
// tests/ からの相対パス。
func (s *sampleProject) pluginDirs() []string {
	var dirs []string
	for _, d := range s.cfg.PluginDirs {
		dirs = append(dirs, filepath.Join(s.dir, filepath.FromSlash(d)))
	}
	return append(dirs, repoPluginsDir)
}
