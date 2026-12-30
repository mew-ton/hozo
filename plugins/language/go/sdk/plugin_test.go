package sdk

import (
	"bytes"
	"encoding/json"
	"fmt"
	"reflect"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
)

// fake は各方向を関数で差し替えられる Handler。nil の方向は ErrUnsupported。
type fake struct {
	emit   func(*TranspileRequest) (*plugin.TranspilerResult, error)
	imp    func(*plugin.ImportRequest) (*plugin.ImportResponse, error)
	cov    func(*plugin.CoverageRequest) (*plugin.CoverageResponse, error)
	called string
}

func (f *fake) Emit(r *TranspileRequest) (*plugin.TranspilerResult, error) {
	f.called = "emit"
	if f.emit == nil {
		return nil, ErrUnsupported
	}
	return f.emit(r)
}

func (f *fake) Import(r *plugin.ImportRequest) (*plugin.ImportResponse, error) {
	f.called = "import"
	if f.imp == nil {
		return nil, ErrUnsupported
	}
	return f.imp(r)
}

func run(t *testing.T, h Handler, input string) (code int, out, errOut string) {
	t.Helper()
	var o, e bytes.Buffer
	code = Run(h, strings.NewReader(input), &o, &e)
	return code, o.String(), e.String()
}

func decode(t *testing.T, s string, v any) {
	t.Helper()
	if err := json.Unmarshal([]byte(s), v); err != nil {
		t.Fatalf("stdout is not JSON: %v\n%s", err, s)
	}
}

type refusal struct {
	Error struct {
		Code    string `json:"code"`
		Message string `json:"message"`
	} `json:"error"`
}

// specJSON は、要求の spec（plugins/language/spec/ir-spec.hozo「まとめた形」の Spec）。program は、名前空間を持たない。
func specJSON() string {
	return fmt.Sprintf(`{"version":%q,"namespaces":{},"program":{"version":%q,"namespaces":[],"binds":[],"projects":[],"vocabularyOwners":[]}}`, ir.Version, ir.Version)
}

// outputJSON は、要求の outputs の要素一つ: 見る側が viewer の出力で、頼むトランスパイラが transpilers。
func outputJSON(viewer string, transpilers ...string) string {
	names, _ := json.Marshal(transpilers)
	return fmt.Sprintf(`{"transpilers":%s,"view":{"viewer":%q,"config":{"index":1,"language":"go","base":"go","out":"gen","dir":"gen","transpilers":["go","cli"],"options":{},"seams":{},"languageOptions":{}},"files":[],"synthesized":[],"entries":[],"ops":{}}}`,
		names, viewer)
}

// emitJSON は、direction "emit" の要求（plugins/language/spec/plugin-protocol.hozo「emit」）: 仕様を一度と、出力の並び。
func emitJSON(outputs ...string) string {
	return fmt.Sprintf(`{"protocol":%q,"direction":"emit","spec":%s,"outputs":[%s]}`, ir.Version, specJSON(), strings.Join(outputs, ","))
}

func TestEmit(t *testing.T) {
	h := &fake{emit: func(r *TranspileRequest) (*plugin.TranspilerResult, error) {
		if r.Protocol != ir.Version || r.Transpiler != "go-cli" {
			t.Errorf("request header = %q %q", r.Protocol, r.Transpiler)
		}
		if r.View == nil || r.View.Viewer != "cli" || r.View.Version != ir.Version {
			t.Errorf("view not decoded: %+v", r.View)
		}
		return &plugin.TranspilerResult{Files: []plugin.File{{Path: "cli/cli.go", Content: "package cli\n"}}}, nil
	}}
	code, out, errOut := run(t, h, emitJSON(outputJSON("cli", "go-cli")))
	if code != 0 || errOut != "" {
		t.Fatalf("code = %d, stderr = %q", code, errOut)
	}
	// 応答は、出力ごと、トランスパイラごとの答えの並び。warnings は空でも []、errors は省く。select は、ない
	// （版 0.4 でなくした。plugins/language/spec/plugin-protocol.hozo「選択をなくしたこと」）
	want := `{"outputs":[{"results":[{"files":[{"path":"cli/cli.go","content":"package cli\n"}],"warnings":[]}]}]}` + "\n"
	if out != want {
		t.Errorf("stdout = %s\nwant %s", out, want)
	}
	got, err := SingleResult([]byte(out))
	if err != nil || len(got.Files) != 1 || got.Files[0].Path != "cli/cli.go" {
		t.Errorf("SingleResult = %+v, %v", got, err)
	}
}

// TestRunEmitBatch は plugins/language/spec/plugin-protocol.hozo「emit」の「SDK が、並びを回す」: 要求の outputs の順、その中は transpilers の順に、
// Handler.Emit を呼び、答えを、同じ並びで応答に置く。Emit に渡る View は、spec と、その出力の view を合わせたもの
// （plugins/language/spec/ir-spec.hozo「まとめた形」）: program は、spec のものに、その出力の synthesized を、viewer の名前空間の末尾に足したもの。
// 出力のない要求には、空の outputs を返す。transpilers が空の出力には、空の results。
func TestRunEmitBatch(t *testing.T) {
	spec := fmt.Sprintf(`{"version":%q,"namespaces":{"a":[],"b":[]},"program":{"version":%q,"namespaces":[`+
		`{"name":"a","decls":[{"kind":"model","name":"a.M","exported":false,"span":{"file":"a.hozo","start":{"line":1,"col":1},"end":{"line":1,"col":2}},"uses":[],"decorators":[],"fields":[]}]},`+
		`{"name":"b","decls":[]}],"binds":[],"projects":[],"vocabularyOwners":[]}}`, ir.Version, ir.Version)
	view := func(viewer, synthesized string) string {
		return fmt.Sprintf(`{"viewer":%q,"config":{"index":1,"language":"go","base":"go","out":"gen","dir":"gen/%s","transpilers":["go","cli"],"options":{},"seams":{},"languageOptions":{}},"files":["a.hozo"],"synthesized":[%s],"entries":[],"ops":{}}`,
			viewer, viewer, synthesized)
	}
	synth := `{"kind":"model","name":"a.f$in","exported":false,"span":{"file":"a.hozo","start":{"line":2,"col":1},"end":{"line":2,"col":2}},"uses":[],"decorators":[],"synthesizedFrom":"a.f","fields":[]}`
	req := fmt.Sprintf(`{"protocol":%q,"direction":"emit","spec":%s,"outputs":[`+
		`{"transpilers":["go","cli"],"view":%s},{"transpilers":[],"view":%s},{"transpilers":["cli"],"view":%s}]}`,
		ir.Version, spec, view("a", synth), view("b", ""), view("b", ""))
	var calls []string
	var programs []*ir.Program
	h := &fake{emit: func(r *TranspileRequest) (*plugin.TranspilerResult, error) {
		decls := 0
		if ns := r.View.Program.Namespace("a"); ns != nil {
			decls = len(ns.Decls)
		}
		calls = append(calls, fmt.Sprintf("%s@%s dir=%s a.decls=%d", r.Transpiler, r.View.Viewer, r.View.Config.Dir, decls))
		programs = append(programs, &r.View.Program)
		if r.View.Version != ir.Version || len(r.View.Namespaces) != 2 || len(r.View.Files) != 1 {
			t.Errorf("View が、spec と view を合わせたものでない: %+v", r.View)
		}
		if r.Transpiler == "cli" && r.View.Viewer == "a" {
			return &plugin.TranspilerResult{Errors: []plugin.Diagnostic{{Code: "X-1", At: ir.Opt("a.M"), Message: "e"}}}, nil
		}
		return &plugin.TranspilerResult{Files: []plugin.File{{Path: "gen/" + r.View.Viewer + "/" + r.Transpiler + ".go", Content: "x"}}}, nil
	}}
	code, out, errOut := run(t, h, req)
	if code != 0 || errOut != "" {
		t.Fatalf("code = %d, stderr = %q", code, errOut)
	}
	wantCalls := []string{"go@a dir=gen/a a.decls=2", "cli@a dir=gen/a a.decls=2", "cli@b dir=gen/b a.decls=1"}
	if !reflect.DeepEqual(calls, wantCalls) {
		t.Errorf("Emit の呼び出し = %q\nwant %q", calls, wantCalls)
	}
	// 合成した model を足すのは、その出力の View だけ: 仕様（spec の program）は、変えない
	if len(programs) == 3 && len(programs[2].Namespace("a").Decls) != 1 {
		t.Error("ほかの出力の synthesized が、spec の program に残った")
	}
	want := `{"outputs":[` +
		`{"results":[{"files":[{"path":"gen/a/go.go","content":"x"}],"warnings":[]},{"files":[],"warnings":[],"errors":[{"code":"X-1","at":"a.M","message":"e"}]}]},` +
		`{"results":[]},` +
		`{"results":[{"files":[{"path":"gen/b/cli.go","content":"x"}],"warnings":[]}]}]}` + "\n"
	if out != want {
		t.Errorf("stdout = %s\nwant %s", out, want)
	}
	// 出力のない要求
	if code, out, _ := run(t, h, emitJSON()); code != 0 || out != `{"outputs":[]}`+"\n" {
		t.Errorf("出力のない要求: code = %d, stdout = %s", code, out)
	}
	// spec のない要求、view のない出力は、誤り（終了コード 1）
	for name, input := range map[string]string{
		"spec がない": fmt.Sprintf(`{"protocol":%q,"direction":"emit","outputs":[%s]}`, ir.Version, outputJSON("a", "go")),
		"view がない": fmt.Sprintf(`{"protocol":%q,"direction":"emit","spec":%s,"outputs":[{"transpilers":["go"]}]}`, ir.Version, specJSON()),
	} {
		if code, out, errOut := run(t, h, input); code != 1 || out != "" || errOut == "" {
			t.Errorf("%s: code = %d, stdout = %q, stderr = %q", name, code, out, errOut)
		}
	}
}

// TestRunIgnoresUnknownFields は plugins/language/spec/plugin-protocol.hozo「要求と応答」: プラグインは、要求の、知らない項目を、どの階層でも、
// 無視する（決定 LANG_ADR63）。知らない項目を足した要求への応答は、足さない要求への応答と、同じ。
func TestRunIgnoresUnknownFields(t *testing.T) {
	decl := func(extra string) string {
		return `{"kind":"model","name":"a.M","exported":false,"span":{"file":"a.hozo","start":{"line":1,"col":1` + extra + `},"end":{"line":1,"col":2}},"uses":[],"decorators":[],"fields":[` +
			`{"name":"id","type":{"kind":"core","name":"string"` + extra + `},"optional":false,"decorators":[],"span":{"file":"a.hozo","start":{"line":1,"col":1},"end":{"line":1,"col":2}}` + extra + `}]` + extra + `}`
	}
	request := func(extra string) string {
		config := `{"index":1,"language":"go","base":"go","out":"gen","dir":"gen/a","transpilers":["go"],"options":{"go":{"module":"example.com/app"}},"seams":{},"languageOptions":{}` + extra + `}`
		return fmt.Sprintf(`{"protocol":%q,"direction":"emit"%s,"spec":{"version":%q,"namespaces":{"a":[%s]},"program":{"version":%q,"namespaces":[{"name":"a","decls":[%s]%s}],"binds":[],"projects":[],"vocabularyOwners":[]%s}%s},`+
			`"outputs":[{"transpilers":["go"],"view":{"viewer":"a","config":%s,"files":["a.hozo"],"synthesized":[],"entries":[],"ops":{}%s}%s}]}`,
			ir.Version, extra, ir.Version, config, ir.Version, decl(extra), extra, extra, extra, config, extra, extra)
	}
	h := &fake{emit: func(r *TranspileRequest) (*plugin.TranspilerResult, error) {
		m, _ := ir.As[ir.Model](r.View.Program.Lookup("a.M"))
		if m == nil || len(m.Fields) != 1 || m.Fields[0].Name != "id" || r.View.Config.Dir != "gen/a" || len(r.View.Namespaces["a"]) != 1 {
			return nil, fmt.Errorf("View を読めていない: %+v", r.View)
		}
		return &plugin.TranspilerResult{Files: []plugin.File{{Path: "gen/a/" + m.Fields[0].Name + ".go", Content: r.View.Config.Options["go"]["module"].(string)}}}, nil
	}}
	code, plain, errOut := run(t, h, request(""))
	if code != 0 || errOut != "" {
		t.Fatalf("知らない項目のない要求: code = %d, stderr = %q", code, errOut)
	}
	// 文字列、数、null、配列、オブジェクトの、知らない項目を、すべての階層に足す
	extra := `,"futureString":"x","futureNumber":1,"futureNull":null,"futureList":[{"deep":true}],"futureObject":{"kind":"unknownKind","name":7}`
	if !strings.Contains(request(extra), `"futureObject"`) || strings.Count(request(extra), `"futureString"`) < 10 {
		t.Fatal("知らない項目が、要求に入っていない")
	}
	code, out, errOut := run(t, h, request(extra))
	if code != 0 || errOut != "" || out != plain {
		t.Errorf("知らない項目のある要求: code = %d, stderr = %q\nstdout = %s\nwant %s", code, errOut, out, plain)
	}
}

// sdk.Options: req.View.Config.Options[req.Transpiler] を、json タグで結んだ構造体に読む。
// 書かれていなければ into はそのまま。戻り値は into にないキー（辞書順）。型の違う値は error。
func TestOptions(t *testing.T) {
	type opts struct {
		Validate bool   `json:"validate"`
		Prefix   string `json:"prefix"`
		Limits   struct {
			Max int `json:"max"`
		} `json:"limits"`
	}
	req := func(transpiler string, options ir.TranspilerOptions) *TranspileRequest {
		return &TranspileRequest{Transpiler: transpiler, View: &ir.View{Config: ir.NamespaceConfig{Options: options}}}
	}
	t.Run("書かれたキーを読む", func(t *testing.T) {
		o := opts{Prefix: "keep"}
		unknown, err := Options(req("go-http-server", ir.TranspilerOptions{
			"go-http-server": {"validate": true, "limits": map[string]any{"max": int64(3)}},
			"go":             {"other": 1},
		}), &o)
		if err != nil || len(unknown) != 0 {
			t.Fatalf("unknown = %v, err = %v", unknown, err)
		}
		if !o.Validate || o.Prefix != "keep" || o.Limits.Max != 3 {
			t.Errorf("options = %+v", o)
		}
	})
	t.Run("書かれていなければそのまま", func(t *testing.T) {
		o := opts{Validate: true, Prefix: "p"}
		for _, r := range []*TranspileRequest{req("go-http-server", nil), req("go-http-server", ir.TranspilerOptions{"go": {"x": 1}}), {Transpiler: "go-http-server"}} {
			unknown, err := Options(r, &o)
			if err != nil || len(unknown) != 0 || !o.Validate || o.Prefix != "p" {
				t.Errorf("unknown = %v, err = %v, options = %+v", unknown, err, o)
			}
		}
	})
	t.Run("知らないキーは辞書順で返す", func(t *testing.T) {
		var o opts
		unknown, err := Options(req("go-http-server", ir.TranspilerOptions{"go-http-server": {"zeta": 1, "validate": true, "alpha": "x"}}), &o)
		if err != nil {
			t.Fatal(err)
		}
		if strings.Join(unknown, ",") != "alpha,zeta" || !o.Validate {
			t.Errorf("unknown = %v, options = %+v", unknown, o)
		}
	})
	t.Run("型の違う値は error", func(t *testing.T) {
		var o opts
		if _, err := Options(req("go-http-server", ir.TranspilerOptions{"go-http-server": {"validate": "yes"}}), &o); err == nil {
			t.Error("want error")
		}
	})
	t.Run("into が構造体でなければ、すべてのキーが知らないキー", func(t *testing.T) {
		var o struct{}
		unknown, err := Options(req("go", ir.TranspilerOptions{"go": {"b": 1, "a": 2}}), &o)
		if err != nil || strings.Join(unknown, ",") != "a,b" {
			t.Errorf("unknown = %v, err = %v", unknown, err)
		}
	})
}

// Version は、このリポジトリのプラグインの版。生成したファイルのヘッダに書く。
func TestVersion(t *testing.T) {
	if Version != "0.0.0-dev" {
		t.Errorf("Version = %q", Version)
	}
}
