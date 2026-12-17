package testmap

import (
	"reflect"
	"strings"
	"testing"

	protocol "github.com/mew-ton/hozo/plugins/language/go/plugin"
)

func TestIsMap(t *testing.T) {
	for path, want := range map[string]bool{
		"gen/server/servertest/hozo-tests.go.json":      true,
		"gen/server/servertest/hozo-tests.go-http.json": true,
		"gen/server/servertest/leaves.go":               false,
		"gen/server/hozo-tests.json":                    false,
		"gen/server/.hozoc-outputs.json":                false,
	} {
		if got := IsMap(path); got != want {
			t.Errorf("IsMap(%q) = %v, want %v", path, got, want)
		}
	}
}

// 対応表の形（plugins/language/spec/plugin-protocol.hozo「テストの対応表」）。
func TestParse(t *testing.T) {
	files := map[string]bool{"gen/x/xtest/leaves.go": true, "gen/x/xtest/classify.go": true}
	const path = "gen/x/xtest/hozo-tests.go.json"
	good := `{"tests": [
		{"name": "x.one/OK", "file": "gen/x/xtest/leaves.go", "lines": {"start": 9, "end": 10}, "future": true},
		{"name": "x.Stage/Draft", "file": "gen/x/xtest/classify.go", "lines": {"start": 4, "end": 4}}
	], "future": 1}`
	m, err := Parse(protocol.File{Path: path, Content: good}, "go", files)
	if err != nil {
		t.Fatal(err)
	}
	want := []protocol.RequiredTest{
		{Name: "x.one/OK", File: "gen/x/xtest/leaves.go", Lines: protocol.LineRange{Start: 9, End: 10}},
		{Name: "x.Stage/Draft", File: "gen/x/xtest/classify.go", Lines: protocol.LineRange{Start: 4, End: 4}},
	}
	if !reflect.DeepEqual(m.Tests, want) {
		t.Errorf("tests = %+v, want %+v", m.Tests, want)
	}
	// 空の tests は、形としては合う
	if m, err := Parse(protocol.File{Path: path, Content: `{"tests": []}`}, "go", files); err != nil || len(m.Tests) != 0 {
		t.Errorf("empty: %+v, %v", m, err)
	}

	entry := func(body string) string { return `{"tests": [` + body + `]}` }
	for _, c := range []struct{ name, path, content, want string }{
		{"another transpiler's name", "gen/x/xtest/hozo-tests.go-http.json", good, `"go-http"`},
		{"not JSON", path, "tests:", "JSON のオブジェクトでない"},
		{"an array", path, "[]", "JSON のオブジェクトでない"},
		{"null", path, "null", "JSON のオブジェクトでない"},
		{"no tests", path, "{}", "tests がない"},
		{"tests is null", path, `{"tests": null}`, "tests がない"},
		{"tests is not an array", path, `{"tests": {}}`, "tests が配列でない"},
		{"element is not an object", path, entry(`"x"`), "tests[0] がオブジェクトでない"},
		{"no name", path, entry(`{"file": "gen/x/xtest/leaves.go", "lines": {"start": 1, "end": 2}}`), "tests[0] に name がない"},
		{"no file", path, entry(`{"name": "a", "lines": {"start": 1, "end": 2}}`), "tests[0] に file がない"},
		{"no lines", path, entry(`{"name": "a", "file": "gen/x/xtest/leaves.go"}`), "tests[0] に lines がない"},
		{"name is not a string", path, entry(`{"name": 1, "file": "gen/x/xtest/leaves.go", "lines": {"start": 1, "end": 2}}`), "name が文字列でない"},
		{"file is not a string", path, entry(`{"name": "a", "file": [], "lines": {"start": 1, "end": 2}}`), "file が文字列でない"},
		{"lines is not an object", path, entry(`{"name": "a", "file": "gen/x/xtest/leaves.go", "lines": "1-2"}`), "lines が"},
		{"lines is an array", path, entry(`{"name": "a", "file": "gen/x/xtest/leaves.go", "lines": [1, 2]}`), "lines が"},
		{"lines has no end", path, entry(`{"name": "a", "file": "gen/x/xtest/leaves.go", "lines": {"start": 1}}`), "lines が"},
		{"lines has no start", path, entry(`{"name": "a", "file": "gen/x/xtest/leaves.go", "lines": {"end": 2}}`), "lines が"},
		{"lines is not integers", path, entry(`{"name": "a", "file": "gen/x/xtest/leaves.go", "lines": {"start": 1.5, "end": 2}}`), "lines が"},
		{"lines is strings", path, entry(`{"name": "a", "file": "gen/x/xtest/leaves.go", "lines": {"start": "1", "end": "2"}}`), "lines が"},
		{"lines is null", path, entry(`{"name": "a", "file": "gen/x/xtest/leaves.go", "lines": null}`), "lines がない"},
		{"line zero", path, entry(`{"name": "a", "file": "gen/x/xtest/leaves.go", "lines": {"start": 0, "end": 2}}`), "lines が"},
		{"start after end", path, entry(`{"name": "a", "file": "gen/x/xtest/leaves.go", "lines": {"start": 3, "end": 2}}`), "lines が"},
		{"empty name", path, entry(`{"name": "", "file": "gen/x/xtest/leaves.go", "lines": {"start": 1, "end": 2}}`), "name が空"},
		{"duplicate name", path, entry(`{"name": "a", "file": "gen/x/xtest/leaves.go", "lines": {"start": 1, "end": 2}}, {"name": "a", "file": "gen/x/xtest/leaves.go", "lines": {"start": 4, "end": 5}}`), `name "a" が二度`},
		{"file not in the response", path, entry(`{"name": "a", "file": "gen/x/xtest/http.go", "lines": {"start": 1, "end": 2}}`), "同じ応答の files にない"},
	} {
		t.Run(c.name, func(t *testing.T) {
			_, err := Parse(protocol.File{Path: c.path, Content: c.content}, "go", files)
			if err == nil || !strings.Contains(err.Error(), c.want) {
				t.Errorf("err = %v, want it to contain %q", err, c.want)
			}
		})
	}
}

// 突き合わせ（main/spec/cli.hozo の confirmTests の手順の 5）。
func TestMatch(t *testing.T) {
	test := func(transpiler, name, file string, first, last int) Test {
		return Test{Transpiler: transpiler, RequiredTest: protocol.RequiredTest{Name: name, File: file, Lines: protocol.LineRange{Start: int64(first), End: int64(last)}}}
	}
	tests := []Test{
		test("go", "x.one/OK", "gen/x/xtest/leaves.go", 9, 10),
		test("go", "x.one/NotFound", "gen/x/xtest/leaves.go", 13, 16),
		test("go-http", "x.one/OK", "gen/x/xtest/http.go", 20, 24),
		test("go-design", "flows.f", "gen/f/ftest/design.go", 30, 30),
	}
	if tests[0].Label() != "go: x.one/OK" || tests[2].Label() != "go-http: x.one/OK" {
		t.Errorf("labels = %q, %q", tests[0].Label(), tests[2].Label())
	}
	for _, c := range []struct {
		name    string
		covered []protocol.CoveredFile
		want    []Status
	}{
		{"all ran", []protocol.CoveredFile{
			{Path: "gen/x/xtest/leaves.go", Lines: []protocol.LineRange{{Start: 8, End: 9}, {Start: 12, End: 14}}},
			{Path: "gen/x/xtest/http.go", Lines: []protocol.LineRange{{Start: 19, End: 22}}},
			{Path: "gen/f/ftest/design.go", Lines: []protocol.LineRange{{Start: 29, End: 31}}},
		}, []Status{Ran, Ran, Ran, Ran}},
		{"some did not run", []protocol.CoveredFile{
			{Path: "gen/x/xtest/leaves.go", Lines: []protocol.LineRange{{Start: 8, End: 9}}},
			{Path: "gen/x/xtest/http.go", Lines: []protocol.LineRange{{Start: 19, End: 22}}},
			{Path: "gen/f/ftest/design.go", Lines: []protocol.LineRange{{Start: 28, End: 29}, {Start: 31, End: 31}}},
		}, []Status{Ran, NotRun, Ran, NotRun}},
		// 口を呼ぶ一行を書いていない: ファイルは測られているが、どの行も実行されていない
		{"the harness is never called", []protocol.CoveredFile{
			{Path: "gen/x/xtest/leaves.go", Lines: []protocol.LineRange{}},
			{Path: "gen/x/xtest/http.go", Lines: nil},
			{Path: "gen/f/ftest/design.go", Lines: []protocol.LineRange{{Start: 29, End: 31}}},
		}, []Status{NotRun, NotRun, NotRun, Ran}},
		// 外の段の文（t.Run( の行で終わる区切り）だけが実行済み: 絞って走らせて、中の関数が呼ばれなかった
		{"only the enclosing statements ran", []protocol.CoveredFile{
			{Path: "gen/x/xtest/leaves.go", Lines: []protocol.LineRange{{Start: 6, End: 8}, {Start: 12, End: 12}, {Start: 17, End: 17}}},
			{Path: "gen/x/xtest/http.go", Lines: []protocol.LineRange{{Start: 18, End: 19}, {Start: 25, End: 25}}},
			{Path: "gen/f/ftest/design.go", Lines: []protocol.LineRange{{Start: 29, End: 29}, {Start: 31, End: 32}}},
		}, []Status{NotRun, NotRun, NotRun, NotRun}},
		{"a file is not measured", []protocol.CoveredFile{
			{Path: "gen/x/xtest/leaves.go", Lines: []protocol.LineRange{{Start: 9, End: 9}, {Start: 16, End: 16}}},
		}, []Status{Ran, Ran, Unmeasured, Unmeasured}},
		{"nothing is measured", nil, []Status{Unmeasured, Unmeasured, Unmeasured, Unmeasured}},
		// カバレッジに、対応表にないファイルがある: 何も言わない。同じ path が二度あれば、合わせて見る
		{"unknown files and split entries", []protocol.CoveredFile{
			{Path: "app/leaves.go", Lines: []protocol.LineRange{{Start: 1, End: 400}}},
			{Path: "gen/x/xtest/leaves.go", Lines: []protocol.LineRange{{Start: 10, End: 10}}},
			{Path: "gen/x/xtest/leaves.go", Lines: []protocol.LineRange{{Start: 13, End: 13}}},
			{Path: "gen/x/xtest/http.go", Lines: []protocol.LineRange{{Start: 24, End: 40}}},
			{Path: "gen/f/ftest/design.go", Lines: []protocol.LineRange{{Start: 30, End: 30}}},
		}, []Status{Ran, Ran, Ran, Ran}},
	} {
		t.Run(c.name, func(t *testing.T) {
			if got := Match(tests, c.covered); !reflect.DeepEqual(got, c.want) {
				t.Errorf("Match = %v, want %v", got, c.want)
			}
		})
	}
	if got := Match(nil, nil); len(got) != 0 {
		t.Errorf("Match(nil) = %v", got)
	}
}
