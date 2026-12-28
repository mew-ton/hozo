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

// decisionOwners は、持ち主の名前 → 接頭語と置き場。持ち主と接頭語の持ち主は CONTRIBUTING.md「番号とファイル」の表:
// この表の持ち主と接頭語の組が、どれも、そこにあること（TestDecisionOwnersDocumented）。置き場は、決定のファイルがあることで確かめる
// （decisionNames）。
var decisionOwners = map[string]decisionOwner{
	"main":            {"MAIN", "main"},
	"repo":            {"REPO", "."},
	"language":        {"LANG", "plugins/language"},
	"go":              {"GO", "plugins/go"},
	"go-http":         {"GOHTTP", "plugins/go-http"},
	"go-sqlite":       {"GOSQL", "plugins/go-sqlite"},
	"go-valid":        {"GOVALID", "plugins/go-valid"},
	"go-cli":          {"GOCLI", "plugins/go-cli"},
	"go-design":       {"GODESIGN", "plugins/go-design"},
	"rust":            {"RUST", "plugins/rust"},
	"rust-valid":      {"RUSTVALID", "plugins/rust-valid"},
	"rust-design":     {"RUSTDESIGN", "plugins/rust-design"},
	"rust-cli":        {"RUSTCLI", "plugins/rust-cli"},
	"http":            {"HTTP", "plugins/http"},
	"db":              {"DB", "plugins/db"},
	"valid":           {"VALID", "plugins/valid"},
	"ui":              {"UI", "plugins/ui"},
	"browser":         {"BROWSER", "plugins/browser"},
	"cli":             {"CLI", "plugins/cli"},
	"design":          {"DESIGN", "plugins/design"},
	"fs":              {"FS", "plugins/fs"},
	"l10n":            {"L10N", "plugins/l10n"},
	"web-ide":         {"WEBIDE", "web/ide"},
	"hozoc":           {"CLI", "cli"},
	"common":          {"COMMON", "apps/common"},
	"config":          {"CONFIG", "apps/config"},
	"analyzer":        {"ANALYZER", "apps/analyzer"},
	"lint":            {"LINT", "apps/lint"},
	"plugin-host":     {"PLUGINHOST", "apps/plugin-host"},
	"transpile":       {"TRANSPILE", "apps/transpile"},
	"coverage":        {"COVERAGE", "apps/coverage"},
	"language-server": {"LANGUAGESERVER", "apps/language-server"},
}

var (
	decisionCase  = regexp.MustCompile(`(?m)^\s+(\w+);\s*$`)
	decisionFile  = regexp.MustCompile(`^d(\d*00)\.hozo$`)
	decisionNS    = regexp.MustCompile(`(?m)^namespace (hozo\.decisions\.[a-z0-9_]+) \{`)
	decisionClass = regexp.MustCompile(`(?m)^\s*export classify (\w+) of never \{`)
)

// decisionNames は、ある決定の名前（REPO_ADR5 の形）の集まりと、接頭語ごとの、いちばん大きい番号を返す。途中で、番号とファイルの
// 決まり（CONTRIBUTING.md「番号とファイル」）を確かめる: ケースの名前は <接頭語>_ADR<番号> で、番号は、持ち主のファイルの
// 並びで大きくなる（欠番は、通す）。ファイル d<百の位>.hozo が、名前空間 hozo.decisions.<持ち主> の export 分類 Decision<百の位> 一つに、
// その百の位の決定を持つ。同じ名前の決定は、二つの持ち主にない（接頭語を分け合う持ち主: 決定 REPO_ADR127、DESIGN_ADR33）。
func decisionNames(t *testing.T) (map[string]bool, map[string]int) {
	t.Helper()
	names := map[string]bool{}
	counts := map[string]int{}
	for owner, o := range decisionOwners {
		wantNS := "hozo.decisions." + strings.ReplaceAll(owner, "-", "_")
		files, err := filepath.Glob(filepath.Join("..", o.dir, "spec", "decisions", "*.hozo"))
		if err != nil {
			t.Fatal(err)
		}
		if len(files) == 0 {
			continue
		}
		sort.Strings(files)
		last := 0
		for _, f := range files {
			m := decisionFile.FindStringSubmatch(filepath.Base(f))
			if m == nil {
				t.Errorf("持ち主 %s: ファイル %s は、d<百の位>.hozo の形のはず（d000.hozo、d100.hozo）", owner, filepath.Base(f))
				continue
			}
			hundred, _ := strconv.Atoi(m[1])
			if want := fmt.Sprintf("d%03d.hozo", hundred); filepath.Base(f) != want {
				t.Errorf("持ち主 %s: ファイル %s は、%s のはず", owner, filepath.Base(f), want)
			}
			data, err := os.ReadFile(f)
			if err != nil {
				t.Fatal(err)
			}
			nss := decisionNS.FindAllSubmatch(data, -1)
			if len(nss) != 1 || string(nss[0][1]) != wantNS {
				t.Errorf("%s: 名前空間は %s 一つのはず", f, wantNS)
			}
			classes := decisionClass.FindAllSubmatch(data, -1)
			if wantClass := fmt.Sprintf("Decision%03d", hundred); len(classes) != 1 || string(classes[0][1]) != wantClass {
				t.Errorf("%s: 分類は、export classify %s of never 一つのはず", f, wantClass)
			}
			for _, m := range decisionCase.FindAllSubmatch(data, -1) {
				name := string(m[1])
				num, err := strconv.Atoi(strings.TrimPrefix(name, o.prefix+"_ADR"))
				if !strings.HasPrefix(name, o.prefix+"_ADR") || err != nil || num <= last {
					t.Errorf("%s: ケース %s は、%s_ADR<%d より大きい番号> のはず（番号は、足した順に大きくなる）", f, name, o.prefix, last)
					continue
				}
				if num/100*100 != hundred {
					t.Errorf("%s: 決定 %s は、d%03d.hozo に置く", f, name, num/100*100)
				}
				if names[name] {
					t.Errorf("%s: 決定 %s が、別の持ち主にもある（同じ接頭語の持ち主は、番号の並びを分け合う）", f, name)
				}
				names[name] = true
				last = num
			}
		}
		counts[o.prefix] = max(counts[o.prefix], last)
	}
	return names, counts
}

// TestDecisionNumbers は、どの持ち主の決定も、番号とファイルの決まりを守っていることを確かめる。
func TestDecisionNumbers(t *testing.T) {
	decisionNames(t)
}

// TestDecisionOwnersDocumented は、CONTRIBUTING.md が、decisionOwners の持ち主と接頭語を、すべて名指ししていることを確かめる。
func TestDecisionOwnersDocumented(t *testing.T) {
	data, err := os.ReadFile(filepath.Join("..", "CONTRIBUTING.md"))
	if err != nil {
		t.Fatal(err)
	}
	for owner, o := range decisionOwners {
		if !bytes.Contains(data, []byte("| `"+owner+"` | `"+o.prefix+"` |")) {
			t.Errorf("CONTRIBUTING.md「番号とファイル」の表に、持ち主 %s と、その接頭語 %s の組がない", owner, o.prefix)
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

// 文の中の、決定の名前（CONTRIBUTING.md「指し方」）。Go の正規表現は、後ろを見られないので、前の一文字を一緒に取る。
var (
	// 決定の名前の形の語: 大文字、_ADR、数字（LANG_ADR187）。
	namedDecision = regexp.MustCompile(`(^|[^A-Za-z0-9_])([A-Z]+)_ADR([0-9]+)\b`)
	// 接頭語のない番号: 振り直す前の番号の形（D と、三桁までの数字。設計書から離れた決定は S）。
	bareDecision = regexp.MustCompile(`(^|[^A-Za-z0-9_./-])([DS][0-9]{1,3})\b`)
)

// bareAllowed は、接頭語のない番号を、書いてよい所。
//   - パスが、prefixes のどれかで始まるファイル: このテスト、決定と関わりのない仕様の例（テストの入力）。
//   - 行が、lines のどれかを含むもの: 仕様の例（決定を指していないもの）。
var bareAllowed = struct {
	prefixes []string
	lines    []string
}{
	prefixes: []string{
		"tests/decisions_test.go",
		"apps/lint/tests/rules/", "main/internal/sema/testdata/", "main/internal/syntax/testdata/",
	},
	lines: []string{
		"{ D447; }", "Decision.D447", "Decision.D392", // docs/open.md の、当時の書き方の例
		"classify Decision of never { D1; }", // main/internal/lsp/server_test.go の入力
		"@note.mark\\n  D1;",                 // main/internal/syntax/parser_test.go の入力
	},
}

// TestDecisionReferences は、文書、コード、仕様の中の、決定の指し方を確かめる（CONTRIBUTING.md「指し方」）: 決定の名前の
// 形の語（大文字、_ADR、数字）は、どれも、実在する決定の名前。接頭語のない番号は、決められた所のほかには、ない（「旧 D479」と書いた、振り直す前の番号は、よい）。
func TestDecisionReferences(t *testing.T) {
	names, counts := decisionNames(t)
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
		skipBare := false
		for _, prefix := range bareAllowed.prefixes {
			skipBare = skipBare || strings.HasPrefix(rel, prefix)
		}
		for i, line := range strings.Split(string(data), "\n") {
			for _, m := range namedDecision.FindAllStringSubmatch(line, -1) {
				n, known := counts[m[2]]
				if !known {
					t.Errorf("%s:%d: %s_ADR%s の %s は、決定の接頭語にない（CONTRIBUTING.md「番号とファイル」）", rel, i+1, m[2], m[3], m[2])
					continue
				}
				if num, _ := strconv.Atoi(m[3]); num < 1 || num > n {
					t.Errorf("%s:%d: 決定 %s_ADR%s は、ない（番号は、%s_ADR%d まで）", rel, i+1, m[2], m[3], m[2], n)
				} else if !names[m[2]+"_ADR"+m[3]] {
					t.Errorf("%s:%d: 決定 %s_ADR%s は、ない（消した決定を指す所は、なくす: CONTRIBUTING.md「番号とファイル」）", rel, i+1, m[2], m[3])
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
				t.Errorf("%s:%d: 接頭語のない決定の番号 %s（決定の名前で書く: CONTRIBUTING.md「指し方」）", rel, i+1, line[loc[4]:loc[5]])
			}
		}
		return nil
	})
	if err != nil {
		t.Fatal(err)
	}
}
