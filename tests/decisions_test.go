package tests

import (
	"bytes"
	"fmt"
	"io/fs"
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strconv"
	"strings"
	"testing"
)

// decisionOwners は、決定の記録の持ち主 → その置き場のプロジェクトのルート（リポジトリのルートからの相対パス）。
// 持ち主の一覧の持ち主は spec/decisions/README.md「持ち主と置き場」: この表の持ち主が、どれも、そこに名指しされていること（TestDecisionOwnersDocumented）。
var decisionOwners = map[string]string{
	"main":      "main",
	"repo":      ".",
	"language":  "plugins/language",
	"ide":       "ide",
	"go":        "plugins/go",
	"go-http":   "plugins/go-http",
	"go-sqlite": "plugins/go-sqlite",
	"go-valid":  "plugins/go-valid",
	"go-cli":    "plugins/go-cli",
	"go-design": "plugins/go-design",
	"http":      "plugins/http",
	"db":        "plugins/db",
	"valid":     "plugins/valid",
	"browser":   "plugins/browser",
	"design":    "plugins/design",
	"vscode":    "editors/vscode",
}

var (
	decisionCase  = regexp.MustCompile(`(?m)^\s+(\w+);\s*$`)
	decisionClass = regexp.MustCompile(`(?m)^\s*classify (\w+) of never \{`)
)

// decisionCounts は、持ち主ごとの、決定の数を返す。途中で、番号とファイルの決まり（spec/decisions/README.md「番号とファイル」）を
// 確かめる: ケースの名前は D1 から続き、ファイル d<百の位>.hozo が、分類 Decision<百の位> 一つに、その百の位の決定を持つ。
func decisionCounts(t *testing.T) map[string]int {
	t.Helper()
	counts := map[string]int{}
	for owner, dir := range decisionOwners {
		files, err := filepath.Glob(filepath.Join("..", dir, "spec", "decisions", "*.hozo"))
		if err != nil {
			t.Fatal(err)
		}
		if len(files) == 0 {
			t.Errorf("持ち主 %s: %s/spec/decisions/ に、決定のファイルがない", owner, dir)
			continue
		}
		sort.Strings(files)
		next := 1
		for i, f := range files {
			want := fmt.Sprintf("d%03d.hozo", i*100)
			if filepath.Base(f) != want {
				t.Errorf("持ち主 %s: ファイル %s は、%s のはず（百の位ごとに、一つ）", owner, filepath.Base(f), want)
			}
			data, err := os.ReadFile(f)
			if err != nil {
				t.Fatal(err)
			}
			classes := decisionClass.FindAllSubmatch(data, -1)
			if wantClass := fmt.Sprintf("Decision%03d", i*100); len(classes) != 1 || string(classes[0][1]) != wantClass {
				t.Errorf("%s: 分類は、%s 一つのはず", f, wantClass)
			}
			for _, m := range decisionCase.FindAllSubmatch(data, -1) {
				name := string(m[1])
				if name != "D"+strconv.Itoa(next) {
					t.Errorf("%s: ケース %s は、D%d のはず（番号は、D1 から、続く）", f, name, next)
				}
				if next/100 != i {
					t.Errorf("%s: 決定 D%d は、d%03d.hozo に置く", f, next, next/100*100)
				}
				next++
			}
		}
		counts[owner] = next - 1
	}
	return counts
}

// TestDecisionNumbers は、どの持ち主の決定も、番号とファイルの決まりを守っていることを確かめる。
func TestDecisionNumbers(t *testing.T) {
	decisionCounts(t)
}

// TestDecisionOwnersDocumented は、spec/decisions/README.md「持ち主と置き場」の表が、decisionOwners の持ち主を、すべて名指しして
// いることを確かめる。
func TestDecisionOwnersDocumented(t *testing.T) {
	data, err := os.ReadFile(filepath.Join("..", "spec", "decisions", "README.md"))
	if err != nil {
		t.Fatal(err)
	}
	for owner := range decisionOwners {
		if !bytes.Contains(data, []byte("`"+owner+"`")) {
			t.Errorf("spec/decisions/README.md が、持ち主 %s を名指ししていない", owner)
		}
	}
}

// TestDecisionProjects は、決定の置き場のプロジェクトが、どれも、hozoc の検査（build --no-emit）を通ることを確かめる
// （決定のタグの書き誤り DEC-13、印が指す決定がないこと RES-1 など）。
func TestDecisionProjects(t *testing.T) {
	for owner, dir := range decisionOwners {
		t.Run(owner, func(t *testing.T) {
			var stdout, stderr bytes.Buffer
			if code := hozocMainIn(t, filepath.Join("..", dir), []string{"build", "--no-emit"}, &stdout, &stderr); code != 0 {
				t.Errorf("%s で hozoc build --no-emit が、終了コード %d:\n%s%s", dir, code, stdout.String(), stderr.String())
			}
		})
	}
}

// 文の中の、決定の番号（spec/decisions/README.md「指し方」）。Go の正規表現は、後ろを見られないので、前の一文字を一緒に取る。
var (
	// 持ち主つきの番号: main/D40。パスの途中（plugins/go/D…）は、取らない。
	qualifiedDecision = regexp.MustCompile(`(^|[^A-Za-z0-9_./-])([a-z][a-z-]*)/D([0-9]+)\b`)
	// 持ち主のない番号: D479、S13。
	bareDecision = regexp.MustCompile(`(^|[^A-Za-z0-9_./-])([DS][0-9]{1,3})\b`)
)

// bareAllowed は、持ち主のない番号（D と数字だけ）を、書いてよい所。決定のファイルの中の、ケースの名前と、印の引数のほか。
//   - パスが、この並びのどれかで始まるファイル: 決定と関わりのない、仕様の例（テストの入力）。前の番号の対応の表と、番号の決まりの文書。
//   - 行が、lines のどれかを含むもの: 決定の書き方の例。
var bareAllowed = struct {
	prefixes []string
	lines    []string
}{
	prefixes: []string{
		"spec/decisions/renumbered.md", // 前の番号の対応の表
		"spec/decisions/README.md",     // 持ち主ごとの、番号の並びの表
		"tests/decisions_test.go",      // このテスト（番号の形の説明）
		"main/tests/rules/", "main/internal/sema/testdata/", "main/internal/syntax/testdata/",
	},
	lines: []string{
		"D168;",                                       // README.md、README.ja.md の、決定の書き方の例
		"{ D447; }", "Decision.D447", "Decision.D392", // docs/open.md の、当時の書き方の例
		"classify Decision of never { D1; }", // main/internal/lsp/server_test.go の入力
		"@note.mark\\n  D1;",                 // main/internal/syntax/parser_test.go の入力
	},
}

// TestDecisionReferences は、文の中の、決定の指し方を確かめる（spec/decisions/README.md「指し方」）: 持ち主つきの番号は、その持ち主の、
// 実在する決定を指す。持ち主のない番号は、決められた所のほかには、ない（「旧 D479」と書いた、前の番号は、よい）。
func TestDecisionReferences(t *testing.T) {
	counts := decisionCounts(t)
	root, err := filepath.Abs("..")
	if err != nil {
		t.Fatal(err)
	}
	text := map[string]bool{".md": true, ".hozo": true, ".go": true, ".toml": true, ".json": true, ".yml": true, ".ts": true, ".js": true}
	inDecisions := regexp.MustCompile(`(^|/)spec/decisions/d[0-9]{3}\.hozo$`)
	caseOrTag := regexp.MustCompile(`^\s*(D[0-9]+;|@adr\.(amends|superseded|decided)\(.*\))\s*$`)
	err = filepath.WalkDir(root, func(p string, d fs.DirEntry, err error) error {
		if err != nil {
			return err
		}
		rel := filepath.ToSlash(strings.TrimPrefix(p, root+string(filepath.Separator)))
		if d.IsDir() {
			if name := d.Name(); name == ".git" || name == "node_modules" || name == "out" || rel == "bin" {
				return filepath.SkipDir
			}
			return nil
		}
		if !text[filepath.Ext(p)] && d.Name() != "Makefile" {
			return nil
		}
		data, err := os.ReadFile(p)
		if err != nil {
			return err
		}
		skipBare := false
		for _, prefix := range bareAllowed.prefixes {
			skipBare = skipBare || strings.HasPrefix(rel, prefix)
		}
		for i, line := range strings.Split(string(data), "\n") {
			for _, m := range qualifiedDecision.FindAllStringSubmatch(line, -1) {
				n, known := counts[m[2]]
				if !known {
					continue // 持ち主の名前でない語（パスの一部など）
				}
				if num, _ := strconv.Atoi(m[3]); num < 1 || num > n {
					t.Errorf("%s:%d: 決定 %s/D%s は、ない（%s の決定は、D1〜D%d）", rel, i+1, m[2], m[3], m[2], n)
				}
			}
			if skipBare || (inDecisions.MatchString(rel) && caseOrTag.MatchString(line)) {
				continue
			}
			allowed := false
			for _, s := range bareAllowed.lines {
				allowed = allowed || strings.Contains(line, s)
			}
			if allowed {
				continue
			}
			for _, loc := range bareDecision.FindAllStringSubmatchIndex(line, -1) {
				if strings.HasSuffix(line[:loc[4]], "旧 ") {
					continue
				}
				t.Errorf("%s:%d: 持ち主のない決定の番号 %s（持ち主を付けて書く: spec/decisions/README.md「指し方」）", rel, i+1, line[loc[4]:loc[5]])
			}
		}
		return nil
	})
	if err != nil {
		t.Fatal(err)
	}
}
