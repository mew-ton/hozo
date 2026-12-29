package sdk

import (
	"bytes"
	"errors"
	"fmt"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
)

func TestHandlerError(t *testing.T) {
	h := &fake{emit: func(*TranspileRequest) (*plugin.TranspilerResult, error) { return nil, errors.New("boom") }}
	code, out, errOut := run(t, h, emitJSON(outputJSON("a", "go")))
	if code != 1 {
		t.Fatalf("code = %d, want 1", code)
	}
	if out != "" {
		t.Errorf("stdout must be empty, got %s", out)
	}
	if !strings.Contains(errOut, "boom") || !strings.Contains(errOut, "emit") {
		t.Errorf("stderr = %q", errOut)
	}
}

func TestMalformedRequest(t *testing.T) {
	for name, input := range map[string]string{"not json": "{", "empty": "", "wrong type": fmt.Sprintf(`{"protocol":%q,"direction":"emit","spec":5}`, ir.Version)} {
		t.Run(name, func(t *testing.T) {
			h := &fake{emit: func(*TranspileRequest) (*plugin.TranspilerResult, error) { return &plugin.TranspilerResult{}, nil }}
			code, out, errOut := run(t, h, input)
			if code != 1 || out != "" || errOut == "" {
				t.Errorf("code = %d, stdout = %q, stderr = %q", code, out, errOut)
			}
		})
	}
}

type failWriter struct{}

func (failWriter) Write([]byte) (int, error) { return 0, errors.New("closed") }

func TestWriteFailure(t *testing.T) {
	h := &fake{emit: func(*TranspileRequest) (*plugin.TranspilerResult, error) { return &plugin.TranspilerResult{}, nil }}
	var e bytes.Buffer
	code := Run(h, strings.NewReader(emitJSON(outputJSON("a", "go"))), failWriter{}, &e)
	if code != 1 || !strings.Contains(e.String(), "closed") {
		t.Errorf("code = %d, stderr = %q", code, e.String())
	}
}

func TestNoHTMLEscape(t *testing.T) {
	h := &fake{emit: func(*TranspileRequest) (*plugin.TranspilerResult, error) {
		return &plugin.TranspilerResult{Files: []plugin.File{{Path: "a.go", Content: "a < b && c > d"}}}, nil
	}}
	_, out, _ := run(t, h, emitJSON(outputJSON("a", "go")))
	if !strings.Contains(out, `"a < b && c > d"`) {
		t.Errorf("content must not be HTML-escaped: %s", out)
	}
	// 文字として書かれた「\u003c」（バックスラッシュと u003c）は、そのまま: 読み戻して、同じ文字列になる
	literal := `x \u003c y \\ z "q" <`
	h = &fake{emit: func(*TranspileRequest) (*plugin.TranspilerResult, error) {
		return &plugin.TranspilerResult{Files: []plugin.File{{Path: "a.go", Content: literal}}}, nil
	}}
	_, out, _ = run(t, h, emitJSON(outputJSON("a", "go")))
	got, err := SingleResult([]byte(out))
	if err != nil || len(got.Files) != 1 || got.Files[0].Content != literal {
		t.Errorf("content が、読み戻して変わった: %v %+v\n%s", err, got, out)
	}
}

// readFake は、read だけを実装する語彙のプラグイン。
type readFake struct {
	got  *plugin.ReadRequest
	resp *plugin.ReadResponse
	err  error
}

func (f *readFake) Read(r *plugin.ReadRequest) (*plugin.ReadResponse, error) {
	f.got = r
	return f.resp, f.err
}

// TestRunRead は direction "read"（plugins/language/spec/plugin-protocol.hozo「read」）: Reader を満たす Handler に、要求の spec を渡し、答えを、
// errors と warnings（空でも []）で返す。Reader を満たさない Handler と、read だけの Handler へのほかの direction は、code "unsupported"。
func TestRunRead(t *testing.T) {
	input := fmt.Sprintf(`{"protocol":%q,"direction":"read","spec":%s,"later":1}`, ir.Version, specJSON())
	// 診断を返す
	f := &readFake{resp: &plugin.ReadResponse{Errors: []plugin.Diagnostic{{Code: "VOC-1", At: ir.Opt("a.f"), Message: "bad"}}}}
	code, out, errOut := run(t, ReadOnly(f), input)
	if code != 0 {
		t.Fatalf("code = %d, stderr = %s", code, errOut)
	}
	if f.got == nil || f.got.Spec.Version != ir.Version || f.got.Protocol != ir.Version {
		t.Fatalf("Read が受け取った要求 = %+v", f.got)
	}
	if want := `{"errors":[{"code":"VOC-1","at":"a.f","message":"bad"}],"warnings":[]}` + "\n"; out != want {
		t.Errorf("応答 = %s, want %s", out, want)
	}
	// 何も返さない（nil）: 空の並びは [] で出る
	if code, out, _ := run(t, ReadOnly(&readFake{}), input); code != 0 || out != `{"errors":[],"warnings":[]}`+"\n" {
		t.Errorf("nil の答え: code = %d, 応答 = %s", code, out)
	}
	// spec のない要求は、誤り（応答を書かない）
	if code, out, errOut := run(t, ReadOnly(&readFake{}), fmt.Sprintf(`{"protocol":%q,"direction":"read"}`, ir.Version)); code != 1 || out != "" || !strings.Contains(errOut, "spec") {
		t.Errorf("spec のない要求: code = %d, 応答 = %q, stderr = %q", code, out, errOut)
	}
	// Reader を満たさない Handler は、read を実装していない
	var r refusal
	code, out, _ = run(t, &fake{}, input)
	decode(t, out, &r)
	if code != 2 || r.Error.Code != "unsupported" || !strings.Contains(r.Error.Message, "read") {
		t.Errorf("Reader でない Handler: code = %d, refusal = %+v", code, r.Error)
	}
	// read だけの Handler は、emit を実装していない
	code, out, _ = run(t, ReadOnly(&readFake{}), emitJSON(outputJSON("a", "go")))
	decode(t, out, &r)
	if code != 2 || r.Error.Code != "unsupported" {
		t.Errorf("read だけの Handler への emit: code = %d, refusal = %+v", code, r.Error)
	}
	// Read が返した誤りは、終了コード 1
	if code, _, errOut := run(t, ReadOnly(&readFake{err: errors.New("boom")}), input); code != 1 || !strings.Contains(errOut, "boom") {
		t.Errorf("Read の誤り: code = %d, stderr = %q", code, errOut)
	}
}
