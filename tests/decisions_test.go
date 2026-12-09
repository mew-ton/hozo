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

// decisionOwner は、決定の記録の持ち主: 決定の名前の接頭語（GO_ADR12 の GO）と、置き場のプロジェクトのルート（リポジトリのルートからの
// 相対パス）。
type decisionOwner struct{ prefix, dir string }

// decisionOwners は、持ち主の名前 → 接頭語と置き場。持ち主と接頭語の持ち主は spec/decisions/README.md「番号とファイル」の表:
// この表の持ち主と接頭語の組が、どれも、そこにあること（TestDecisionOwnersDocumented）。置き場は、決定のファイルがあることで確かめる
// （decisionCounts）。
var decisionOwners = map[string]decisionOwner{
	"main":        {"MAIN", "main"},
	"repo":        {"REPO", "."},
	"language":    {"LANG", "plugins/language"},
	"ide":         {"IDE", "ide"},
	"go":          {"GO", "plugins/go"},
	"go-http":     {"GOHTTP", "plugins/go-http"},
	"go-sqlite":   {"GOSQL", "plugins/go-sqlite"},
	"go-valid":    {"GOVALID", "plugins/go-valid"},
	"go-cli":      {"GOCLI", "plugins/go-cli"},
	"go-design":   {"GODESIGN", "plugins/go-design"},
	"rust":        {"RUST", "plugins/rust"},
	"rust-valid":  {"RUSTVALID", "plugins/rust-valid"},
	"rust-design": {"RUSTDESIGN", "plugins/rust-design"},
	"rust-cli":    {"RUSTCLI", "plugins/rust-cli"},
	"http":        {"HTTP", "plugins/http"},
	"db":          {"DB", "plugins/db"},
	"valid":       {"VALID", "plugins/valid"},
	"browser":     {"BROWSER", "plugins/browser"},
	"cli":         {"CLI", "plugins/cli"},
	"design":      {"DESIGN", "plugins/design"},
	"vscode":      {"VSCODE", "editors/vscode"},
}

var (
	decisionCase  = regexp.MustCompile(`(?m)^\s+(\w+);\s*$`)
	decisionClass = regexp.MustCompile(`(?m)^\s*classify (\w+) of never \{`)
)

// deletedDecisions は、消した決定の名前（REPO_ADR5 の形）の集まりを返す。持ち主は spec/decisions/README.md「消した決定」:
// その節の、行の頭が「- 」の行に書いた、決定の名前の形の語。
func deletedDecisions(t *testing.T) map[string]bool {
	t.Helper()
	data, err := os.ReadFile(filepath.Join("..", "spec", "decisions", "README.md"))
	if err != nil {
		t.Fatal(err)
	}
	_, section, found := strings.Cut(string(data), "\n## 消した決定\n")
	if !found {
		t.Fatal("spec/decisions/README.md に、節「消した決定」がない")
	}
	section, _, _ = strings.Cut(section, "\n## ")
	deleted := map[string]bool{}
	for _, line := range strings.Split(section, "\n") {
		if !strings.HasPrefix(line, "- ") {
			continue
		}
		for _, m := range namedDecision.FindAllStringSubmatch(line, -1) {
			deleted[m[2]+"_ADR"+m[3]] = true
		}
	}
	return deleted
}

// decisionCounts は、接頭語ごとの、決定の数を返す。途中で、番号とファイルの決まり（spec/decisions/README.md「番号とファイル」）を
// 確かめる: ケースの名前は <接頭語>_ADR1 から続き（欠番は、消した決定だけ: deletedDecisions）、ファイル d<百の位>.hozo が、分類 Decision<百の位> 一つに、その百の位の決定を持つ。
func decisionCounts(t *testing.T) map[string]int {
	t.Helper()
	counts := map[string]int{}
	deleted := deletedDecisions(t)
	for owner, o := range decisionOwners {
		files, err := filepath.Glob(filepath.Join("..", o.dir, "spec", "decisions", "*.hozo"))
		if err != nil {
			t.Fatal(err)
		}
		if len(files) == 0 {
			t.Errorf("持ち主 %s: %s/spec/decisions/ に、決定のファイルがない", owner, o.dir)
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
				if deleted[name] {
					t.Errorf("%s: 決定 %s は、spec/decisions/README.md「消した決定」にある（消した決定の番号は、使い回さない）", f, name)
				}
				for deleted[o.prefix+"_ADR"+strconv.Itoa(next)] {
					next++
				}
				if name != o.prefix+"_ADR"+strconv.Itoa(next) {
					t.Errorf("%s: ケース %s は、%s_ADR%d のはず（番号は、1 から、消した決定のほかは、欠けずに続く）", f, name, o.prefix, next)
				}
				if next/100 != i {
					t.Errorf("%s: 決定 %s_ADR%d は、d%03d.hozo に置く", f, o.prefix, next, next/100*100)
				}
				next++
			}
		}
		for deleted[o.prefix+"_ADR"+strconv.Itoa(next)] {
			next++
		}
		counts[o.prefix] = next - 1
	}
	return counts
}

// TestDecisionNumbers は、どの持ち主の決定も、番号とファイルの決まりを守っていることを確かめる。
func TestDecisionNumbers(t *testing.T) {
	decisionCounts(t)
}

// TestDecisionOwnersDocumented は、spec/decisions/README.md が、decisionOwners の持ち主と接頭語を、すべて名指ししていることを確かめる。
func TestDecisionOwnersDocumented(t *testing.T) {
	data, err := os.ReadFile(filepath.Join("..", "spec", "decisions", "README.md"))
	if err != nil {
		t.Fatal(err)
	}
	for owner, o := range decisionOwners {
		if !bytes.Contains(data, []byte("| `"+owner+"` | `"+o.prefix+"` |")) {
			t.Errorf("spec/decisions/README.md「番号とファイル」の表に、持ち主 %s と、その接頭語 %s の組がない", owner, o.prefix)
		}
	}
}

// TestDecisionProjects は、決定の置き場のプロジェクトが、どれも、hozoc の検査（build --no-emit）を通ることを確かめる
// （決定のタグの書き誤り DEC-13、印が指す決定がないこと RES-1 など）。
func TestDecisionProjects(t *testing.T) {
	for owner, o := range decisionOwners {
		t.Run(owner, func(t *testing.T) {
			var stdout, stderr bytes.Buffer
			if code := hozocMainIn(t, filepath.Join("..", o.dir), []string{"build", "--no-emit"}, &stdout, &stderr); code != 0 {
				t.Errorf("%s で hozoc build --no-emit が、終了コード %d:\n%s%s", o.dir, code, stdout.String(), stderr.String())
			}
		})
	}
}

// 文の中の、決定の名前（spec/decisions/README.md「指し方」）。Go の正規表現は、後ろを見られないので、前の一文字を一緒に取る。
var (
	// 決定の名前の形の語: 大文字、_ADR、数字（MAIN_ADR40）。
	namedDecision = regexp.MustCompile(`(^|[^A-Za-z0-9_])([A-Z]+)_ADR([0-9]+)\b`)
	// 接頭語のない番号: 振り直す前の番号の形（D と、三桁までの数字。設計書から離れた決定は S）。
	bareDecision = regexp.MustCompile(`(^|[^A-Za-z0-9_./-])([DS][0-9]{1,3})\b`)
)

// bareAllowed は、接頭語のない番号を、書いてよい所。
//   - パスが、prefixes のどれかで始まるファイル: 振り直す前の番号との対応の表、このテスト、決定と関わりのない仕様の例（テストの入力）。
//   - 行が、lines のどれかを含むもの: 仕様の例（決定を指していないもの）。
var bareAllowed = struct {
	prefixes []string
	lines    []string
}{
	prefixes: []string{
		"spec/decisions/renumbered.md",
		"tests/decisions_test.go",
		"main/tests/rules/", "main/internal/sema/testdata/", "main/internal/syntax/testdata/",
	},
	lines: []string{
		"{ D447; }", "Decision.D447", "Decision.D392", // docs/open.md の、当時の書き方の例
		"classify Decision of never { D1; }", // main/internal/lsp/server_test.go の入力
		"@note.mark\\n  D1;",                 // main/internal/syntax/parser_test.go の入力
	},
}

// TestDecisionReferences は、文書、コード、仕様の中の、決定の指し方を確かめる（spec/decisions/README.md「指し方」）: 決定の名前の
// 形の語（大文字、_ADR、数字）は、どれも、実在する決定の名前。接頭語のない番号は、決められた所のほかには、ない（「旧 D479」と書いた、振り直す前の番号は、よい）。
func TestDecisionReferences(t *testing.T) {
	counts := decisionCounts(t)
	deleted := deletedDecisions(t)
	root, err := filepath.Abs("..")
	if err != nil {
		t.Fatal(err)
	}
	text := map[string]bool{".md": true, ".hozo": true, ".go": true, ".toml": true, ".json": true, ".yml": true, ".ts": true, ".js": true}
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
		// 消した決定の名前が残ってよいのは、決定のファイル（認めた決定と、却下した決定の本文は、書き直さない）と、消した決定の一覧。
		keepsDeleted := rel == "spec/decisions/README.md" || (strings.HasSuffix(filepath.Dir(rel), "spec/decisions") && filepath.Ext(rel) == ".hozo")
		skipBare := false
		for _, prefix := range bareAllowed.prefixes {
			skipBare = skipBare || strings.HasPrefix(rel, prefix)
		}
		for i, line := range strings.Split(string(data), "\n") {
			for _, m := range namedDecision.FindAllStringSubmatch(line, -1) {
				n, known := counts[m[2]]
				if !known {
					t.Errorf("%s:%d: %s_ADR%s の %s は、決定の接頭語にない（spec/decisions/README.md「番号とファイル」）", rel, i+1, m[2], m[3], m[2])
					continue
				}
				if deleted[m[2]+"_ADR"+m[3]] && !keepsDeleted {
					t.Errorf("%s:%d: 決定 %s_ADR%s は、消した（spec/decisions/README.md「消した決定」）。指す所を直す", rel, i+1, m[2], m[3])
				}
				if num, _ := strconv.Atoi(m[3]); num < 1 || num > n {
					t.Errorf("%s:%d: 決定 %s_ADR%s は、ない（あるのは、%s_ADR1〜%s_ADR%d）", rel, i+1, m[2], m[3], m[2], m[2], n)
				}
			}
			if skipBare {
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
				t.Errorf("%s:%d: 接頭語のない決定の番号 %s（決定の名前で書く: spec/decisions/README.md「指し方」）", rel, i+1, line[loc[4]:loc[5]])
			}
		}
		return nil
	})
	if err != nil {
		t.Fatal(err)
	}
}
