package golang

import (
	"fmt"
	"go/ast"
	"go/parser"
	"go/token"
	"sort"
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/plugin"
)

// TestMap は整形済み Go テストソースから最内側 `t.Run` ごとの RequiredTest を抽出する（GO_REQ12）。
// 名前が文字列リテラルでない・無名関数でない・本体が空の t.Run は error を返す。
func TestMap(path, src string) ([]plugin.RequiredTest, error) {
	fset := token.NewFileSet()
	file, err := parser.ParseFile(fset, path, src, parser.SkipObjectResolution)
	if err != nil {
		return nil, fmt.Errorf("%s: %w", path, err)
	}
	var out []plugin.RequiredTest
	for _, d := range file.Decls {
		fn, ok := d.(*ast.FuncDecl)
		if !ok || fn.Body == nil {
			continue
		}
		runs, err := testRuns(fset, fn.Body)
		if err != nil {
			return nil, fmt.Errorf("%s: %w", path, err)
		}
		if err := collectTests(fset, path, nil, runs, &out); err != nil {
			return nil, fmt.Errorf("%s: %w", path, err)
		}
	}
	return out, nil
}

type testRun struct {
	name string
	body *ast.BlockStmt
}

// testRuns は body 直下の t.Run をソース順で返す（入れ子内は子として後続で辿る）。
func testRuns(fset *token.FileSet, body *ast.BlockStmt) ([]testRun, error) {
	var runs []testRun
	var failed error
	ast.Inspect(body, func(n ast.Node) bool {
		if failed != nil {
			return false
		}
		call, ok := n.(*ast.CallExpr)
		if !ok || !isTestRun(call) {
			return true
		}
		line := fset.Position(call.Pos()).Line
		if len(call.Args) != 2 {
			failed = fmt.Errorf("%d 行目の t.Run の引数が、二つでない", line)
			return false
		}
		lit, ok := call.Args[0].(*ast.BasicLit)
		if !ok || lit.Kind != token.STRING {
			failed = fmt.Errorf("%d 行目の t.Run の名前が、文字列のリテラルでない", line)
			return false
		}
		name, err := strconv.Unquote(lit.Value)
		if err != nil {
			failed = fmt.Errorf("%d 行目の t.Run の名前を読めない: %w", line, err)
			return false
		}
		fn, ok := call.Args[1].(*ast.FuncLit)
		if !ok {
			failed = fmt.Errorf("%d 行目の t.Run（%s）の中身が、その場の関数でない", line, name)
			return false
		}
		runs = append(runs, testRun{name: name, body: fn.Body})
		return false // 中は、この段の子として、後で読む
	})
	return runs, failed
}

func isTestRun(call *ast.CallExpr) bool {
	sel, ok := call.Fun.(*ast.SelectorExpr)
	if !ok || sel.Sel.Name != "Run" {
		return false
	}
	x, ok := sel.X.(*ast.Ident)
	return ok && x.Name == "t"
}

func collectTests(fset *token.FileSet, path string, outer []string, runs []testRun, out *[]plugin.RequiredTest) error {
	for _, r := range runs {
		names := append(append([]string{}, outer...), r.name)
		children, err := testRuns(fset, r.body)
		if err != nil {
			return err
		}
		if len(children) > 0 {
			if err := collectTests(fset, path, names, children, out); err != nil {
				return err
			}
			continue
		}
		first, last := fset.Position(r.body.Lbrace).Line+1, fset.Position(r.body.Rbrace).Line-1
		if first > last {
			return fmt.Errorf("%d 行目の t.Run（%s）の本体が、空か、一行に書かれている", first-1, strings.Join(names, "/"))
		}
		*out = append(*out, plugin.RequiredTest{Name: strings.Join(names, "/"), File: path, Lines: plugin.LineRange{Start: int64(first), End: int64(last)}})
	}
	return nil
}

// CoverProfile は `go test -coverprofile` の解析結果（GO_REQ12）。
type CoverProfile struct {
	files map[string]map[plugin.LineRange]bool // 名前 → 行の範囲 → 回数が 1 以上の行が、一つでもあったか
}

// ReadCoverProfile は coverprofile 形式を読む（先頭が `mode: ...` でなければ recognized=false）。
func ReadCoverProfile(content string) (profile *CoverProfile, recognized bool, err error) {
	lines := strings.Split(content, "\n")
	head := strings.TrimRight(lines[0], "\r")
	switch head {
	case "mode: set", "mode: count", "mode: atomic":
	default:
		return nil, false, nil
	}
	p := &CoverProfile{files: map[string]map[plugin.LineRange]bool{}}
	for i, line := range lines[1:] {
		line = strings.TrimRight(line, "\r")
		if line == "" {
			continue
		}
		name, block, count, ok := coverLine(line)
		if !ok {
			return nil, true, fmt.Errorf("カバレッジの %d 行目が、<ファイル>:<行>.<列>,<行>.<列> <文の数> <回数> の形でない: %s", i+2, line)
		}
		if p.files[name] == nil {
			p.files[name] = map[plugin.LineRange]bool{}
		}
		p.files[name][block] = p.files[name][block] || count > 0
	}
	return p, true, nil
}

func coverLine(line string) (name string, block plugin.LineRange, count int, ok bool) {
	fields := strings.Split(line, " ")
	if len(fields) < 3 {
		return "", block, 0, false
	}
	n := len(fields)
	pos := strings.Join(fields[:n-2], " ") // ファイルの名前に空白があってもよい
	if _, err := strconv.Atoi(fields[n-2]); err != nil {
		return "", block, 0, false
	}
	count, err := strconv.Atoi(fields[n-1])
	if err != nil || count < 0 {
		return "", block, 0, false
	}
	colon := strings.LastIndex(pos, ":")
	if colon <= 0 {
		return "", block, 0, false
	}
	name = pos[:colon]
	start, end, found := strings.Cut(pos[colon+1:], ",")
	if !found {
		return "", block, 0, false
	}
	first, okStart := coverPosLine(start)
	last, okEnd := coverPosLine(end)
	block.Start, block.End = int64(first), int64(last)
	if !okStart || !okEnd || first > last {
		return "", block, 0, false
	}
	return name, block, count, true
}

func coverPosLine(s string) (int, bool) {
	line, col, found := strings.Cut(s, ".")
	if !found {
		return 0, false
	}
	if _, err := strconv.Atoi(col); err != nil {
		return 0, false
	}
	n, err := strconv.Atoi(line)
	return n, err == nil && n >= 1
}

// Lines は対象ファイルで実行された行範囲を昇順・重複なしで返す。
func (p *CoverProfile) Lines(name string) (lines []plugin.LineRange, measured bool) {
	blocks, ok := p.files[name]
	if !ok {
		return nil, false
	}
	lines = []plugin.LineRange{}
	for b, hit := range blocks {
		if hit {
			lines = append(lines, b)
		}
	}
	sort.Slice(lines, func(i, j int) bool {
		if int(lines[i].Start) != int(lines[j].Start) {
			return int(lines[i].Start) < int(lines[j].Start)
		}
		return int(lines[i].End) < int(lines[j].End)
	})
	return lines, true
}
