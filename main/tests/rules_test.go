package tests

import (
	"bytes"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strconv"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/main/internal/fakeplugin"
	"github.com/mew-ton/hozo/main/internal/vocab/vocabtest"
)

// このファイルは CONTRIBUTING.md「テストの種類とルール」をリポジトリの段で行う。
//
// apps/lint/tests/rules/<エラーコード>/ に、その規則が通る例 ok_* と落ちる例 ng_* を置く。例は一つの .hozo（ok_1.hozo）か、
// 複数のファイルが要るときはディレクトリ（ng_2/ の中に .hozo と、あれば hozo.toml）。例ごとに一時ディレクトリに
// プロジェクトを組み、そこで hozoc の実行ファイルを `hozoc build --no-emit --format json` で走らせ、
// 診断の集合を「ファイル、行、重さ、エラーコード」の組で注釈と比べる。期待にない診断、出なかった期待はどちらも失敗。
// ok の例は注釈を持たず、診断が一つも出ないこと（その規則の診断だけでなく、ほかの診断も失敗）。
//
// 例ごとに一つのプロジェクトにするのは、ok と ng を同じプロジェクトに入れると宣言の名前が衝突する（RES_REQ6）ためと、
// hozo.toml の側の期待（CFG_REQ*）が例ごとに違うため。
//
// 設定は、例の隣の <名前>.toml（ng_1.hozo なら ng_1.toml）、なければ規則のディレクトリの hozo.toml、なければ
// apps/lint/tests/rules/hozo.toml（既定: 名前空間 a を、トランスパイラ go で gen/a に出力する単位が一つ）。ディレクトリの例は中の
// hozo.toml が最優先。プラグインの探索のための fixture は二段: apps/lint/tests/rules/plugins/（既定。トランスパイラ go / go-b / ts を
// 提供する std）と、規則のディレクトリの plugins/（その規則のためのプラグイン）。どちらも各例のプロジェクトの plugins/ に写す
// （[hozo].plugin_dirs = ["plugins"] と組み合わせて CFG_REQ2 / CFG_REQ7〜CFG_REQ9 / NS_REQ3 を起こす）。fixture は、マニフェストだけを持つ:
// マニフェストの wasm の場所には、テストが、にせもののプラグイン（CONTRIBUTING.md「環境からの独立」）を置く（placeFakes）。
//
// 注釈の形は main/internal/sema/annot_test.go と同じ: `// ERROR: A, B`、`// WARN: A`、`// ERROR(-1): A`（相対の行）。
// 加えて `// ERROR(hozo:plugin/vocplug2/v.hozo:2): NS_REQ3` で別のファイルの行を指せる（語彙のファイルに出る診断のため）。
// hozo.toml の診断は位置（行）を持たないので、hozo.toml の中では `# ERROR: CFG_REQ5` と書き、ファイル hozo.toml の
// 行 0 の期待にする。
//
// 規則のディレクトリに skip.txt があれば、その内容を理由にして飛ばす（実装か文書の誤りを見つけた例を、直るまで
// 残しておくため。中身は理由と TODO(bug)）。ディレクトリの名前は <エラーコード> か <エラーコード>.<補足>（DOC_REQ1.external）で、
// 補足は同じ規則の例を分けて skip できるようにするためのもの。

var rulesDir = filepath.Join(repoRoot, "apps", "lint", "tests", "rules")

// annotRE は `// ERROR: A, B` / `// WARN: A` / `// ERROR(-1): A`（相対の行）/ `// ERROR(hozo:plugin/vocplug2/v.hozo:2): A`
// （別のファイルの行。注釈を書けない語彙のファイルに出る診断のため）。hozo.toml では `#` で始める。
var annotRE = regexp.MustCompile(`(?://|#)\s*(ERROR|WARN)(?:\(([+-]\d+)\)|\(([^()\s]+):(\d+)\))?:\s*([A-Z0-9_-]+(?:\s*,\s*[A-Z0-9_-]+)*)`)

// 診断の重さ（plugins/language/spec/diagnostics.hozo「json」の severity）。
const (
	sevError   = "error"
	sevWarning = "warning"
)

// configFile は、設定ファイルの名前（plugins/language/spec/config.hozo）。
const configFile = "hozo.toml"

// expectation は注釈一つ分の期待: ファイル（ルートからの相対パス）、行（hozo.toml は 0）、重さ、エラーコード。
type expectation struct {
	file string
	line int
	sev  string
	code string
}

func (e expectation) String() string {
	return fmt.Sprintf("%s:%d %s[%s]", e.file, e.line, e.sev, e.code)
}

// sample は一つの例。root は一時ディレクトリに組んだプロジェクトのルート、files はルートからの相対パス → 中身
// （注釈を読む対象: .hozo と hozo.toml）。
type sample struct {
	name  string
	root  string
	files map[string]string
}

// expectations は注釈を読む。hozo.toml（`#` のコメント）の期待は行 0。
func (s *sample) expectations() map[expectation]bool {
	out := map[expectation]bool{}
	for path, content := range s.files {
		isToml := strings.HasSuffix(path, ".toml")
		for i, line := range strings.Split(content, "\n") {
			for _, m := range annotRE.FindAllStringSubmatch(line, -1) {
				sev := sevError
				if m[1] == "WARN" {
					sev = sevWarning
				}
				file, ln := path, i+1
				switch {
				case m[2] != "":
					offset, _ := strconv.Atoi(m[2])
					ln += offset
				case m[3] != "":
					file = m[3]
					ln, _ = strconv.Atoi(m[4])
				}
				if isToml {
					ln = 0
				}
				for _, code := range strings.Split(m[5], ",") {
					out[expectation{file: file, line: ln, sev: sev, code: strings.TrimSpace(code)}] = true
				}
			}
		}
	}
	return out
}

// diagnostic は、hozoc が json で書く診断一つ（plugins/language/spec/diagnostics.hozo「json」）のうち、このテストが読むもの。
type diagnostic struct {
	Severity string `json:"severity"`
	Code     string `json:"code"`
	Message  string `json:"message"`
	File     string `json:"file"`
	Start    *struct {
		Line int `json:"line"`
	} `json:"start"`
}

// String は、診断を、text の形式の一行目（同「text」）に近い形で書く（テストの失敗の表示のため）。
func (d diagnostic) String() string {
	pos := d.File
	if d.Start != nil {
		pos += ":" + strconv.Itoa(d.Start.Line)
	}
	return fmt.Sprintf("%s: %s[%s]: %s", pos, d.Severity, d.Code, d.Message)
}

// diagnose は、例 s のプロジェクトで、コマンド h に `build --no-emit --format json` を渡して走らせ、診断を返す。診断を持つ終わり方は、終了コード
// 0、1、2（plugins/language/spec/diagnostics.hozo「終了コード」。出力の形は、同「json」）。ほかの終わり方は、テストの失敗。
// プロジェクトの外の場所のプラグインは、渡さない（CONTRIBUTING.md「環境からの独立」）。
func diagnose(t *testing.T, h *hozocCommand, s *sample) []diagnostic {
	t.Helper()
	var stdout, stderr bytes.Buffer
	code := hozocRun(h, s.root, "", []string{"build", "--no-emit", "--format", "json"}, &stdout, &stderr)
	var out struct {
		Warnings []diagnostic `json:"warnings"`
		Value    struct {
			Diagnostics []diagnostic `json:"diagnostics"`
		} `json:"value"`
	}
	if code < 0 || code > 2 {
		t.Fatalf("hozoc build --no-emit --format json の終了コード %d\n%s%s", code, stdout.String(), stderr.String())
	}
	// 成功の出力は標準出力、例外は標準エラー（plugins/language/spec/diagnostics.hozo「json」）
	text := stdout.Bytes()
	if code != 0 {
		text = stderr.Bytes()
	}
	if err := json.Unmarshal(text, &out); err != nil {
		t.Fatalf("hozoc の json の出力（終了コード %d）を読めない: %v\n%s%s", code, err, stdout.String(), stderr.String())
	}
	if code == 0 {
		return out.Warnings
	}
	return out.Value.Diagnostics
}

// actual は診断を期待の形にする。位置のない診断（hozo.toml のもの）は、ファイルと行 0。
func actual(diags []diagnostic) map[expectation]bool {
	out := map[expectation]bool{}
	for _, d := range diags {
		e := expectation{file: d.File, sev: d.Severity, code: d.Code}
		if d.Start != nil {
			e.line = d.Start.Line
		}
		out[e] = true
	}
	return out
}

// wasmRE は、マニフェストの wasm（plugins/language/spec/plugin-protocol.hozo「マニフェスト」）の行。
var wasmRE = regexp.MustCompile(`(?m)^wasm\s*=\s*"([^"]+)"`)

// placeFakes は、root の下の、プラグインのマニフェスト（hozo-plugin.toml）ごとに、その wasm の場所に、にせもののプラグイン
// （CONTRIBUTING.md「環境からの独立」: 振る舞いを決めるファイルがないので、診断も、ファイルも、返さない）を置く。fixture は、
// マニフェストだけを持ち、hozoc の実行ファイルは、検査で、プラグインを起動する。
func placeFakes(t testing.TB, root string) {
	t.Helper()
	err := filepath.WalkDir(root, func(path string, d os.DirEntry, err error) error {
		if err != nil || d.IsDir() || d.Name() != "hozo-plugin.toml" {
			return err
		}
		manifest, err := os.ReadFile(path)
		if err != nil {
			return err
		}
		if m := wasmRE.FindSubmatch(manifest); m != nil {
			return fakeplugin.PlaceAt(filepath.Join(filepath.Dir(path), filepath.FromSlash(string(m[1]))))
		}
		return nil
	})
	if err != nil {
		t.Fatal(err)
	}
}

// copyTree は src の木を dst に写す（dst はあるものとする）。
func copyTree(t testing.TB, src, dst string) {
	t.Helper()
	if err := os.CopyFS(dst, os.DirFS(src)); err != nil {
		t.Fatal(err)
	}
}

// readTree は dir の下の .hozo と hozo.toml を、dir からの相対パス（"/" 区切り）→ 中身で返す。
// plugins/ の下は読まない（プラグインの語彙やマニフェストには注釈を書かない）。
func readSampleTree(t testing.TB, dir string) map[string]string {
	t.Helper()
	files := map[string]string{}
	err := filepath.WalkDir(dir, func(path string, d os.DirEntry, err error) error {
		if err != nil {
			return err
		}
		rel, _ := filepath.Rel(dir, path)
		rel = filepath.ToSlash(rel)
		if d.IsDir() {
			return nil
		}
		if filepath.Ext(rel) != ".hozo" && rel != configFile {
			return nil
		}
		key := rel
		if parts := strings.Split(rel, "/"); len(parts) >= 3 && parts[0] == "plugins" {
			// プラグインの語彙（plugins/<名前>/<相対パス>.hozo）は hozo:plugin/<名前>/<相対パス> で読まれる
			key = "hozo:plugin/" + parts[1] + "/" + strings.Join(parts[2:], "/")
		} else if strings.Contains(rel, "/") && filepath.Base(rel) == configFile {
			return nil // プラグインの下などの hozo.toml は設定ではない
		}
		content, err := os.ReadFile(path)
		if err != nil {
			return err
		}
		files[key] = string(content)
		return nil
	})
	if err != nil {
		t.Fatal(err)
	}
	return files
}

// buildSample は規則のディレクトリ ruleDir の例 entry（ファイルかディレクトリ）から一時ディレクトリにプロジェクトを組む。
func buildSample(t testing.TB, ruleDir string, entry os.DirEntry) *sample {
	t.Helper()
	root := t.TempDir()
	name := strings.TrimSuffix(entry.Name(), ".hozo")
	src := filepath.Join(ruleDir, entry.Name())

	// プラグインの fixture: 既定のもの（apps/lint/tests/rules/plugins）と、規則のディレクトリのもの
	if err := os.Mkdir(filepath.Join(root, "plugins"), 0o755); err != nil {
		t.Fatal(err)
	}
	for _, dir := range []string{filepath.Join(rulesDir, "plugins"), filepath.Join(ruleDir, "plugins")} {
		if info, err := os.Stat(dir); err == nil && info.IsDir() {
			copyTree(t, dir, filepath.Join(root, "plugins"))
		}
	}
	// 語彙 db、http、valid を配るだけのプラグイン（起動されない）。読むのは、設定の vocabularies に書いた例だけ
	vocabtest.Install(t, filepath.Join(root, "plugins"), vocabtest.Names...)

	// 例の本体
	if entry.IsDir() {
		copyTree(t, src, root)
	} else {
		content, err := os.ReadFile(src)
		if err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(filepath.Join(root, entry.Name()), content, 0o644); err != nil {
			t.Fatal(err)
		}
	}

	// 設定: 例の hozo.toml（ディレクトリの例）→ <名前>.toml → 規則のディレクトリの hozo.toml → 既定
	if _, err := os.Stat(filepath.Join(root, configFile)); err != nil {
		candidates := []string{
			filepath.Join(ruleDir, name+".toml"),
			filepath.Join(ruleDir, configFile),
			filepath.Join(rulesDir, configFile),
		}
		for _, c := range candidates {
			content, err := os.ReadFile(c)
			if err != nil {
				continue
			}
			if err := os.WriteFile(filepath.Join(root, configFile), content, 0o644); err != nil {
				t.Fatal(err)
			}
			break
		}
	}
	placeFakes(t, root)
	return &sample{name: name, root: root, files: readSampleTree(t, root)}
}

// ruleID はディレクトリの名前から規則のエラーコード（<エラーコード> か <エラーコード>.<補足> の、エラーコードの部分）を返す。
func ruleID(dirName string) string {
	if i := strings.IndexByte(dirName, '.'); i >= 0 {
		return dirName[:i]
	}
	return dirName
}

// grammarClosed は「文法で閉じる」規則。例は構文エラー（SYN_REQ3）で確かめる（CONTRIBUTING.md「テストの種類とルール」）。
var grammarClosed = map[string]bool{
	"SYN_REQ1": true, "SYN_REQ2": true, "DEC_REQ2": true, "DEC_REQ3": true, "DEC_REQ8": true,
	"WIRE_REQ1": true, "WIRE_REQ5": true, "MATCH_REQ1": true, "MATCH_REQ3": true,
}

// reportedAs は、反した仕様を、別の要求が断るもの（plugins/language/spec/diagnostics/rule.hozo の NS_REQ1 の「反した仕様は、Rule.RES_REQ1 が断る」など）。
var reportedAs = map[string]string{
	"NS_REQ1": "RES_REQ1", // 解決の手続きそのもの
}

// codeFor は、規則 id の ng の例に少なくとも一つは現れるべき、診断のエラーコード。
func codeFor(id string) string {
	if grammarClosed[id] {
		return "SYN_REQ3"
	}
	if alt, ok := reportedAs[id]; ok {
		return alt
	}
	return id
}

// runSample は例を hozoc の実行ファイルに通し（diagnose）、注釈と比べる。ng なら期待の集合と診断の集合が等しいこと。
// ok なら注釈がなく、診断も一つもないこと。code は ng の例に現れるべきエラーコードで、現れたら true を返す。
func runSample(t *testing.T, h *hozocCommand, s *sample, ok bool, code string) bool {
	t.Helper()
	diags := diagnose(t, h, s)
	want := s.expectations()
	got := actual(diags)
	var problems []string
	if ok {
		for e := range want {
			problems = append(problems, "ok の例に注釈がある: "+e.String())
		}
		want = map[expectation]bool{}
	} else if len(want) == 0 {
		problems = append(problems, "ng の例に注釈がない")
	}
	for e := range want {
		if !got[e] {
			problems = append(problems, "出なかった期待: "+e.String())
		}
	}
	for e := range got {
		if !want[e] {
			problems = append(problems, "期待にない診断: "+e.String())
		}
	}
	seen := false
	for e := range want {
		if e.code == code {
			seen = true
		}
	}
	if len(problems) > 0 {
		sort.Strings(problems)
		lines := make([]string, len(diags))
		for i, d := range diags {
			lines[i] = d.String()
		}
		t.Errorf("%s\n診断:\n%s", strings.Join(problems, "\n"), strings.Join(lines, "\n"))
	}
	return seen
}

// TestRules は apps/lint/tests/rules/<エラーコード>/ の各例を、コマンドごとに、hozoc の実行ファイルに通して注釈と比べる。
func TestRules(t *testing.T) {
	entries, err := os.ReadDir(rulesDir)
	if err != nil {
		t.Fatal(err)
	}
	for _, h := range hozocCommands {
		if !h.rules {
			continue
		}
		t.Run(h.name, func(t *testing.T) {
			for _, e := range entries {
				if !e.IsDir() || e.Name() == "plugins" { // plugins/ は既定の fixture
					continue
				}
				e := e
				t.Run(e.Name(), func(t *testing.T) {
					ruleDir := filepath.Join(rulesDir, e.Name())
					if reason, err := os.ReadFile(filepath.Join(ruleDir, "skip.txt")); err == nil {
						t.Skipf("skip.txt: %s", strings.TrimSpace(string(reason)))
					}
					id := ruleID(e.Name())
					code := codeFor(id)
					samples, err := os.ReadDir(ruleDir)
					if err != nil {
						t.Fatal(err)
					}
					nOK, nNG := 0, 0
					seen := false
					for _, s := range samples {
						name := s.Name()
						var ok bool
						switch {
						case strings.HasPrefix(name, "ok_"):
							ok = true
						case strings.HasPrefix(name, "ng_"):
						default:
							continue // hozo.toml、<名前>.toml、plugins/、README など
						}
						if !s.IsDir() && filepath.Ext(name) != ".hozo" {
							continue
						}
						if ok {
							nOK++
						} else {
							nNG++
						}
						s := s
						t.Run(strings.TrimSuffix(name, ".hozo"), func(t *testing.T) {
							if runSample(t, h, buildSample(t, ruleDir, s), ok, code) {
								seen = true
							}
						})
					}
					if nOK == 0 || nNG == 0 {
						t.Errorf("%s には ok_* と ng_* が少なくとも一つずつ要る（ok %d、ng %d）", e.Name(), nOK, nNG)
					}
					if nNG > 0 && !seen {
						t.Errorf("%s の ng の例のどれにも %s の注釈がない", e.Name(), code)
					}
				})
			}
		})
	}
}

// notTestable は .hozo と hozo.toml だけでは起こせない、または診断を持たない規則と、その理由。
// CONTRIBUTING.md「テストの種類とルール」の「文法で閉じている規則（— のもの）は … SYN_REQ3 で確かめる」に従い、
// 文法で閉じる規則はここに入れず、SYN_REQ3 の例を置く。
var notTestable = map[string]string{
	"PAGE_REQ1":   "hozoc は検査しない。語彙 browser.page のプラグインの受け持ち（plugins/language/spec/check.hozo「語彙に固有の規則」）。診断なし",
	"PAGE_REQ2":   "同じく、hozoc は検査しない（plugins/language/spec/check.hozo「語彙に固有の規則」）。診断なし",
	"NS_REQ2":     "正規化で行う。診断なし（plugins/language/spec/check.hozo「名前空間」）",
	"EFF_REQ1":    "計算（Sig の F）で行う。診断なし（plugins/language/spec/check.hozo「状態と効果」）",
	"THROWS_REQ2": "計算（Sig の E）で行う。診断なし（plugins/language/spec/check.hozo「throws」）。節に書いていない例外も、多めに書いた例外も、通ることは、REL_REQ3 の ok の例（ok_4）で確かめる",
	"DEC_REQ9":    "正規化（plugins/language/spec/ir-spec.hozo「デコレータの適用」）。診断なし",
	"DEC_REQ10":   "計算（手順 i の throws）。診断なし。DEC_REQ10 の意味は DOC_REQ1 の external の例で確かめる",
	"BIND_REQ3":   "計算（Call.bound）。診断なし。BIND_REQ4 の ok の例で確かめる",
	"CFG_REQ6":    "対象の手続き。診断なし（plugins/language/spec/config.hozo「単位の対象」）。CFG_REQ4 の ok の例（子孫は対象、対象でない名前空間は診断なし）と CFG_REQ10 の例、internal/config の TestCovering で確かめる",
	"TYPE_REQ2":   "DEC_REQ1 で検出される。要求は索引として残す（plugins/language/spec/types.hozo「診断」）",
	"MATCH_REQ5":  "WIRE_REQ2 と同じ条件。要求は索引として残す（plugins/language/spec/check.hozo「classify / match」）",
	"CFG_REQ1":    "書き出すファイルの衝突は emit でしか起きない（.hozo と hozo.toml だけでは出ない。internal/app のテスト）",
}

// ruleClass は、言語と設定の規則の分類（plugins/language/spec/diagnostics/rule.hozo の hozo.diagnostics.Rule）。CONTRIBUTING.md「テストの種類とルール」の対象。
const ruleClass = "Rule"

// specRuleIDs は、仕様の分類 Rule の、要求のケースの名前（エラーコード）を集める: live は、なくした要求（印 prd.retired を付けたケース）を
// 除いたもの、all は、それを含むすべて。
func specRuleIDs(t *testing.T) (live, all map[string]bool) {
	t.Helper()
	live, all = map[string]bool{}, map[string]bool{}
	for _, d := range specDiagnostics(t) {
		if d.class != ruleClass {
			continue
		}
		all[d.id] = true
		if !d.retired {
			live[d.id] = true
		}
	}
	return live, all
}

// TestRulesCoverDocs は、仕様の分類 Rule のすべてのケースに apps/lint/tests/rules/<エラーコード>/ があることを確かめる。
// notTestable のものは除く（理由を持つ）。逆に、apps/lint/tests/rules のディレクトリの名前は、その分類のケースにあること。
func TestRulesCoverDocs(t *testing.T) {
	ids, all := specRuleIDs(t)
	if len(ids) == 0 {
		t.Fatal("仕様から、規則の要求のケースを一つも拾えなかった")
	}
	entries, err := os.ReadDir(rulesDir)
	if err != nil {
		t.Fatal(err)
	}
	dirs := map[string]bool{}
	for _, e := range entries {
		if e.IsDir() && e.Name() != "plugins" {
			dirs[ruleID(e.Name())] = true
			if _, exact := os.Stat(filepath.Join(rulesDir, ruleID(e.Name()))); exact != nil {
				t.Errorf("apps/lint/tests/rules/%s があるのに apps/lint/tests/rules/%s がない（補足付きのディレクトリは本体の補助）", e.Name(), ruleID(e.Name()))
			}
		}
	}
	var missing []string
	for id := range ids {
		if _, excluded := notTestable[id]; excluded {
			if dirs[id] {
				t.Errorf("%s は notTestable にあるのに apps/lint/tests/rules/%s がある。どちらかを直す", id, id)
			}
			continue
		}
		if !dirs[id] {
			missing = append(missing, id)
		}
	}
	sort.Strings(missing)
	for _, m := range missing {
		t.Errorf("仕様の規則 %s に apps/lint/tests/rules のディレクトリがない", m)
	}
	for id := range notTestable {
		if !ids[id] {
			t.Errorf("notTestable の %s は、仕様の分類 %s のケースにない", id, ruleClass)
		}
	}
	// 逆向き: ディレクトリの名前は、分類 Rule のケースにあること
	known := map[string]bool{"SYN_REQ3": true} // 構文エラーと、誤りのあるファイルでも残りを検査すること（plugins/language/spec/check.hozo「この文書が決めること」）
	for id := range all {
		known[id] = true
	}
	for id := range dirs {
		if !known[id] {
			t.Errorf("apps/lint/tests/rules/%s は、仕様の分類 %s にない規則", id, ruleClass)
		}
	}
}
