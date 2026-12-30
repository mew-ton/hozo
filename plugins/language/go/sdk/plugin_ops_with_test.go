package sdk

import (
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
)

// sdk.OpsWith: viewer の op のうち、単位の対象（span.file が View.files にある）で、
// そのデコレータが付いたもの（via も見る）を宣言の順で。
func TestOpsWith(t *testing.T) {
	app := func(decorator, via string) ir.Application {
		return ir.Application{Decorator: decorator, Via: ir.Opt(via)}
	}
	opIn := func(file, name string, apps ...ir.Application) *ir.Op {
		return &ir.Op{Name: name, Decorators: apps, Span: ir.Span{File: file}}
	}
	op := func(name string, apps ...ir.Application) *ir.Op { return opIn("web.hozo", name, apps...) }
	view := &ir.View{Viewer: "web", Files: []string{"api.hozo", "web.hozo"}, Program: *(&ir.Program{Namespaces: []ir.Namespace{
		{Name: "web", Decls: []ir.Decl{
			*op("web.open", app("t.entry", "")),
			*op("web.plain"),
			ir.Model{Name: "web.M", Decorators: []ir.Application{app("t.entry", "")}, Span: ir.Span{File: "web.hozo"}},
			*op("web.viaNamed", app("browser.page.route", "t.entry")),
			// in の外（batch.hozo）で宣言された op は、デコレータが付いていても返さない
			*opIn("batch.hozo", "web.nightly", app("t.entry", "")),
			*op("web.both", app("t.entry", ""), app("t.other", "")),
		}},
		{Name: "api", Decls: []ir.Decl{*opIn("api.hozo", "api.open", app("t.entry", ""))}},
	}})}
	if !view.InUnit("web.open") || view.InUnit("web.nightly") || view.InUnit("api.open") {
		t.Errorf("InUnit: open=%v nightly=%v api.open=%v", view.InUnit("web.open"), view.InUnit("web.nightly"), view.InUnit("api.open"))
	}
	got := OpsWith(view, "t.entry")
	want := []string{"web.open", "web.viaNamed", "web.both"}
	if strings.Join(got, ",") != strings.Join(want, ",") {
		t.Errorf("OpsWith = %v, want %v", got, want)
	}
	if got := OpsWith(view, "t.none"); got == nil || len(got) != 0 {
		t.Errorf("OpsWith(none) = %#v, want empty non-nil", got)
	}
	if got := OpsWith(&ir.View{Viewer: "x"}, "t.entry"); got == nil || len(got) != 0 {
		t.Errorf("OpsWith(no program) = %#v", got)
	}
}

// warning の code は、省ける（plugins/language/spec/plugin-protocol.hozo「emit」）: 付けなければ、応答に、項目 code を書かない。
func TestEmitErrorsAndWarnings(t *testing.T) {
	h := &fake{emit: func(r *TranspileRequest) (*plugin.TranspilerResult, error) {
		return &plugin.TranspilerResult{
			Warnings: []plugin.Warning{{At: ir.Opt("hozoc.emit"), Message: "w"}, {Code: ir.Opt("GOCLI_REQ20"), At: ir.Opt("hozoc"), Message: "coded"}},
			Errors:   []plugin.Diagnostic{{Code: "GOCLI_REQ13", At: ir.Opt("hozoc.check"), Message: "e"}},
		}, nil
	}}
	code, out, _ := run(t, h, emitJSON(outputJSON("hozoc", "go-cli")))
	if code != 0 {
		t.Fatalf("code = %d", code)
	}
	want := `{"outputs":[{"results":[{"files":[],"warnings":[{"at":"hozoc.emit","message":"w"},{"code":"GOCLI_REQ20","at":"hozoc","message":"coded"}],"errors":[{"code":"GOCLI_REQ13","at":"hozoc.check","message":"e"}]}]}]}` + "\n"
	if out != want {
		t.Errorf("stdout = %s\nwant %s", out, want)
	}
}

func TestImport(t *testing.T) {
	h := &fake{imp: func(r *plugin.ImportRequest) (*plugin.ImportResponse, error) {
		if r.Format != "openapi" || len(r.Files) != 1 || r.Files[0].Path != "openapi.yaml" || r.Files[0].Content != "openapi: 3.0.0" {
			t.Errorf("request = %+v", r)
		}
		return &plugin.ImportResponse{Ir: ir.Program{Version: ir.Version}}, nil
	}}
	code, out, _ := run(t, h, fmt.Sprintf(`{"protocol":%q,"direction":"import","format":"openapi","files":[{"path":"openapi.yaml","content":"openapi: 3.0.0"}]}`, ir.Version))
	if code != 0 {
		t.Fatalf("code = %d", code)
	}
	var got struct {
		IR       *ir.Program      `json:"ir"`
		Warnings []plugin.Warning `json:"warnings"`
	}
	decode(t, out, &got)
	if got.IR == nil || got.IR.Version != ir.Version {
		t.Errorf("ir = %+v", got.IR)
	}
	if !strings.Contains(out, `"warnings":[]`) {
		t.Errorf("warnings must be [] when empty: %s", out)
	}
}

func TestProtocolMismatch(t *testing.T) {
	h := &fake{emit: func(*TranspileRequest) (*plugin.TranspilerResult, error) { return &plugin.TranspilerResult{}, nil }}
	code, out, _ := run(t, h, `{"protocol":"9.9","direction":"emit","view":{}}`)
	if code != 2 {
		t.Fatalf("code = %d, want 2", code)
	}
	var r refusal
	decode(t, out, &r)
	if r.Error.Code != "protocol" || !strings.Contains(r.Error.Message, "9.9") {
		t.Errorf("refusal = %+v", r.Error)
	}
	if h.called != "" {
		t.Errorf("handler must not be called on protocol mismatch, called %q", h.called)
	}
}

// TestRequestHead は testdata/request_head.json の表: 要求の protocol と direction の読み方と終了コード
// （plugins/language/spec/plugin-protocol.hozo「要求と応答」「起動」）。文字列でない protocol は「合わない」で code "protocol"（終了コード 2）、
// 文字列でない direction は実装していない direction と同じ。
func TestRequestHead(t *testing.T) {
	data, err := os.ReadFile(filepath.Join("testdata", "request_head.json"))
	if err != nil {
		t.Fatal(err)
	}
	var table struct {
		Cases []struct {
			Name    string `json:"name"`
			Request string `json:"request"`
			Exit    int    `json:"exit"`
			Code    string `json:"code"`
		} `json:"cases"`
	}
	if err := json.Unmarshal(data, &table); err != nil || len(table.Cases) == 0 {
		t.Fatalf("表を読めない: %v", err)
	}
	for _, c := range table.Cases {
		t.Run(c.Name, func(t *testing.T) {
			h := &fake{
				emit: func(*TranspileRequest) (*plugin.TranspilerResult, error) { return &plugin.TranspilerResult{}, nil },
				imp:  func(*plugin.ImportRequest) (*plugin.ImportResponse, error) { return &plugin.ImportResponse{}, nil },
				cov: func(*plugin.CoverageRequest) (*plugin.CoverageResponse, error) {
					return &plugin.CoverageResponse{}, nil
				},
			}
			code, out, errOut := run(t, h, c.Request)
			if code != c.Exit {
				t.Fatalf("code = %d, want %d（stdout %q、stderr %q）", code, c.Exit, out, errOut)
			}
			switch code {
			case 2:
				var r refusal
				decode(t, out, &r)
				if r.Error.Code != c.Code || r.Error.Message == "" {
					t.Errorf("refusal = %+v, want code %q", r.Error, c.Code)
				}
				if h.called != "" {
					t.Errorf("断った要求で handler を呼んだ: %q", h.called)
				}
			case 1:
				if out != "" || errOut == "" {
					t.Errorf("stdout = %q, stderr = %q", out, errOut)
				}
			}
		})
	}
}

func (f *fake) Coverage(r *plugin.CoverageRequest) (*plugin.CoverageResponse, error) {
	f.called = "coverage"
	if f.cov == nil {
		return nil, ErrUnsupported
	}
	return f.cov(r)
}

// coverage（plugins/language/spec/plugin-protocol.hozo「coverage」）: 要求の coverage と files が届き、応答の files と lines は、空でも [] で出る。
func TestCoverage(t *testing.T) {
	h := &fake{cov: func(r *plugin.CoverageRequest) (*plugin.CoverageResponse, error) {
		if r.Coverage.Path != "/p/cover.out" || r.Coverage.Content != "mode: set\n" || len(r.Files) != 2 || r.Files[0] != "gen/a.go" {
			t.Errorf("request = %+v", r)
		}
		return &plugin.CoverageResponse{Recognized: true, Files: []plugin.CoveredFile{{Path: "gen/a.go", Lines: []plugin.LineRange{{Start: 3, End: 5}}}, {Path: "gen/b.go"}}}, nil
	}}
	code, out, _ := run(t, h, fmt.Sprintf(`{"protocol":%q,"direction":"coverage","coverage":{"path":"/p/cover.out","content":"mode: set\n"},"files":["gen/a.go","gen/b.go"],"outputs":[]}`, ir.Version))
	if code != 0 {
		t.Fatalf("code = %d", code)
	}
	want := `{"recognized":true,"files":[{"path":"gen/a.go","lines":[{"start":3,"end":5}]},{"path":"gen/b.go","lines":[]}]}` + "\n"
	if out != want {
		t.Errorf("response:\n got %s\nwant %s", out, want)
	}

	// 読める形でないファイル: recognized が false で、files は []
	h = &fake{cov: func(*plugin.CoverageRequest) (*plugin.CoverageResponse, error) {
		return &plugin.CoverageResponse{}, nil
	}}
	code, out, _ = run(t, h, fmt.Sprintf(`{"protocol":%q,"direction":"coverage","coverage":{"path":"x","content":"?"},"files":[],"outputs":[]}`, ir.Version))
	if want := `{"recognized":false,"files":[]}` + "\n"; code != 0 || out != want {
		t.Errorf("code = %d, response = %s, want %s", code, out, want)
	}
}

// テストの対応表のファイル（書き方は plugins/language/spec/plugin-protocol.hozo「テストの対応表」）。
func TestTestMapFile(t *testing.T) {
	f := TestMapFile("gen/server/servertest", "go-http-server", []plugin.RequiredTest{
		{Name: "server.login/OK", File: "gen/server/servertest/http.go", Lines: plugin.LineRange{Start: 216, End: 222}},
		{Name: `server.search/OK/GET /search?q=<a>&"b"`, File: "gen/server/servertest/http.go", Lines: plugin.LineRange{Start: 230, End: 230}},
	})
	if f.Path != "gen/server/servertest/hozo-tests.go-http-server.json" {
		t.Errorf("path = %q", f.Path)
	}
	want := `{
  "tests": [
    {"name": "server.login/OK", "file": "gen/server/servertest/http.go", "lines": {"start": 216, "end": 222}},
    {"name": "server.search/OK/GET /search?q=<a>&\"b\"", "file": "gen/server/servertest/http.go", "lines": {"start": 230, "end": 230}}
  ]
}
`
	if f.Content != want {
		t.Errorf("content:\n got %s\nwant %s", f.Content, want)
	}
	var m plugin.TestMap
	decode(t, f.Content, &m)
	if len(m.Tests) != 2 || m.Tests[1].Name != `server.search/OK/GET /search?q=<a>&"b"` || m.Tests[0].Lines != (plugin.LineRange{Start: 216, End: 222}) {
		t.Errorf("round trip = %+v", m)
	}

	for _, c := range []struct {
		path, name string
		ok         bool
	}{
		{"gen/x/xtest/hozo-tests.go.json", "go", true},
		{"hozo-tests.go-http-server.json", "go-http-server", true},
		{"gen/hozo-tests..json", "", true},
		{"gen/hozo-tests.json", "", false},
		{"gen/tests.go.json", "", false},
		{"gen/hozo-tests.go.json/leaves.go", "", false},
	} {
		if name, ok := TestMapTranspiler(c.path); name != c.name || ok != c.ok {
			t.Errorf("TestMapTranspiler(%q) = %q, %v; want %q, %v", c.path, name, ok, c.name, c.ok)
		}
	}
	if TestMapName("go") != "hozo-tests.go.json" {
		t.Errorf("TestMapName = %q", TestMapName("go"))
	}
}

func TestUnsupportedDirection(t *testing.T) {
	for _, dir := range []string{"emit", "import", "coverage"} {
		t.Run(dir, func(t *testing.T) {
			h := &fake{} // すべて ErrUnsupported
			// 要求は、その direction の、省略可能でない項目を、すべて持つ（欠けた要求は、読めない要求で、終了コード 1）
			input := map[string]string{
				"import":   fmt.Sprintf(`{"protocol":%q,"direction":"import","format":"openapi","files":[]}`, ir.Version),
				"coverage": fmt.Sprintf(`{"protocol":%q,"direction":"coverage","coverage":{"path":"/p/cover.out","content":""},"files":[],"outputs":[]}`, ir.Version),
			}[dir]
			if dir == "emit" { // emit は、頼まれたトランスパイラごとに Handler を呼ぶ
				input = emitJSON(outputJSON("a", "go"))
			}
			code, out, _ := run(t, h, input)
			if code != 2 {
				t.Fatalf("code = %d, want 2", code)
			}
			var r refusal
			decode(t, out, &r)
			if r.Error.Code != "unsupported" || !strings.Contains(r.Error.Message, dir) {
				t.Errorf("refusal = %+v", r.Error)
			}
			if h.called != dir {
				t.Errorf("called = %q, want %q", h.called, dir)
			}
		})
	}
}

// 知らないトランスパイラは、ErrUnsupported を包んで返す（plugins/language/spec/plugin-protocol.hozo「要求と応答」）。包んだ文がメッセージになる。
func TestWrappedErrUnsupported(t *testing.T) {
	h := &fake{emit: func(r *TranspileRequest) (*plugin.TranspilerResult, error) {
		return nil, fmt.Errorf("transpiler %q: %w", r.Transpiler, ErrUnsupported)
	}}
	code, out, _ := run(t, h, emitJSON(outputJSON("a", "nope")))
	var r refusal
	decode(t, out, &r)
	if code != 2 || r.Error.Code != "unsupported" || !strings.Contains(r.Error.Message, `"nope"`) {
		t.Errorf("code = %d, refusal = %+v", code, r.Error)
	}
}

func TestUnknownDirection(t *testing.T) {
	h := &fake{}
	code, out, _ := run(t, h, fmt.Sprintf(`{"protocol":%q,"direction":"dance"}`, ir.Version))
	var r refusal
	decode(t, out, &r)
	if code != 2 || r.Error.Code != "unsupported" || !strings.Contains(r.Error.Message, "dance") {
		t.Errorf("code = %d, refusal = %+v", code, r.Error)
	}
	if h.called != "" {
		t.Errorf("handler called for unknown direction: %q", h.called)
	}
}
