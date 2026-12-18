// Package sdk は標準入出力 JSON で通信する Go プラグイン（WASM）の SDK。
// プラグインの main は `os.Exit(sdk.Main(handler{}))` で起動する。
package sdk

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"os"
	"reflect"
	"sort"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
)

// Handler はトランスパイラプラグインが実装するインターフェース。語彙プラグインは [Reader] を実装する。
// 未実装の direction や未知のトランスパイラには [ErrUnsupported]（終了コード 2）を返す。
// Emit は [Run] が要求を展開して出力×トランスパイラごとに独立に呼ぶ。
type Handler interface {
	Emit(req *TranspileRequest) (*plugin.TranspilerResult, error)
	Import(req *plugin.ImportRequest) (*plugin.ImportResponse, error)
	Coverage(req *plugin.CoverageRequest) (*plugin.CoverageResponse, error)
}

// Reader は語彙プラグインの direction "read" を実装する。read 専用プラグインは [ReadOnly] で [Handler] 化する。
type Reader interface {
	Read(req *plugin.ReadRequest) (*plugin.ReadResponse, error)
}

func NewReadRequest(spec *ir.Spec) *plugin.ReadRequest {
	return &plugin.ReadRequest{Protocol: ir.Version, Spec: *spec}
}

// ReadOnly は [Reader] のみを実装する [Handler] を返す。
func ReadOnly(r Reader) Handler { return readOnly{r} }

type readOnly struct{ Reader }

func (readOnly) Emit(*TranspileRequest) (*plugin.TranspilerResult, error) { return nil, ErrUnsupported }
func (readOnly) Import(*plugin.ImportRequest) (*plugin.ImportResponse, error) {
	return nil, ErrUnsupported
}
func (readOnly) Coverage(*plugin.CoverageRequest) (*plugin.CoverageResponse, error) {
	return nil, ErrUnsupported
}

// ErrUnsupported は未実装の direction や未知のトランスパイラを表す（errors.Is で判定）。
var ErrUnsupported = errors.New("plugin: direction not supported")

// TranspileRequest は [Handler.Emit] 1 回分の入力（トランスパイラ 1 つ×出力 1 つ）。
type TranspileRequest struct {
	Protocol   string
	Transpiler string
	View       *ir.View
}

// NewEmitRequest は同一仕様の views と transpilers から direction "emit" の要求を作る。
func NewEmitRequest(views []*ir.View, transpilers [][]string) *plugin.EmitRequest {
	req := &plugin.EmitRequest{Protocol: ir.Version, Outputs: []plugin.EmitOutput{}}
	for i, v := range views {
		spec, out := v.Split()
		if i == 0 {
			req.Spec = *spec
		}
		names := []string{}
		if i < len(transpilers) {
			names = append(names, transpilers[i]...)
		}
		req.Outputs = append(req.Outputs, plugin.EmitOutput{Transpilers: names, View: *out})
	}
	return req
}

// Batch は単一呼び出し分の EmitRequest を作る（応答は [SingleResult] で読む）。
func (r *TranspileRequest) Batch() *plugin.EmitRequest {
	b := NewEmitRequest([]*ir.View{r.View}, [][]string{{r.Transpiler}})
	if r.Protocol != "" {
		b.Protocol = r.Protocol
	}
	return b
}

// SingleResult は単一結果の emit 応答 JSON から TranspilerResult を取り出す。
func SingleResult(data []byte) (*plugin.TranspilerResult, error) {
	var resp plugin.EmitResponse
	if err := ir.Unmarshal(data, &resp); err != nil {
		return nil, err
	}
	if len(resp.Outputs) != 1 || len(resp.Outputs[0].Results) != 1 {
		return nil, fmt.Errorf("emit response does not hold exactly one result (outputs: %d)", len(resp.Outputs))
	}
	return &resp.Outputs[0].Results[0], nil
}

// DiagnosticKey はポインタ項目 At を値比較するための診断重複排除キーを返す。
func DiagnosticKey(d plugin.Diagnostic) [3]string { return [3]string{d.Code, ir.Val(d.At), d.Message} }

// Version は生成ファイルヘッダに出すプラグイン版（GO_REQ2）。
const Version = "0.0.0-dev"

// Options は req.View.Config.Options[req.Transpiler] を json タグで into にデコードする。
// 未知キーのスライス（辞書順）を返し、型不一致は error を返す。
func Options(req *TranspileRequest, into any) ([]string, error) {
	if req == nil || req.View == nil {
		return nil, nil
	}
	table, ok := req.View.Config.Options[req.Transpiler]
	if !ok || len(table) == 0 {
		return nil, nil
	}
	known := map[string]bool{}
	if t := reflect.TypeOf(into); t != nil && t.Kind() == reflect.Pointer && t.Elem().Kind() == reflect.Struct {
		for i := 0; i < t.Elem().NumField(); i++ {
			f := t.Elem().Field(i)
			if !f.IsExported() {
				continue
			}
			name, _, _ := strings.Cut(f.Tag.Get("json"), ",")
			if name == "-" {
				continue
			}
			if name == "" {
				name = f.Name
			}
			known[name] = true
		}
	}
	var unknown []string
	rest := map[string]any{}
	for k, v := range table {
		if known[k] {
			rest[k] = v
		} else {
			unknown = append(unknown, k)
		}
	}
	sort.Strings(unknown)
	data, err := json.Marshal(rest)
	if err != nil {
		return unknown, err
	}
	if err := json.Unmarshal(data, into); err != nil {
		return unknown, fmt.Errorf("options of %s: %w", req.Transpiler, err)
	}
	return unknown, nil
}

// OpsWith は viewer 名前空間の単位対象 op のうち decorator（Via 含む）が付いた FQN を宣言順で返す。
func OpsWith(view *ir.View, decorator string) []string {
	out := []string{}
	if view == nil {
		return out
	}
	ns := view.Program.Namespace(view.Viewer)
	if ns == nil {
		return out
	}
	files := map[string]bool{}
	for _, f := range view.Files {
		files[f] = true
	}
	for _, d := range ns.Decls {
		op, ok := ir.As[ir.Op](d)
		if !ok || !files[op.Span.File] {
			continue
		}
		for _, app := range op.Decorators {
			if app.Decorator == decorator || ir.Val(app.Via) == decorator {
				out = append(out, op.Name)
				break
			}
		}
	}
	return out
}

// Main は標準入力の要求を処理し、終了コード（0: 成功、1: エラー、2: protocol/direction 拒否）を返す。
func Main(h Handler) int {
	return Run(h, os.Stdin, os.Stdout, os.Stderr)
}

// Run は入出力を差し替えられる Main の本体。
func Run(h Handler, in io.Reader, out, errOut io.Writer) int {
	raw, err := io.ReadAll(in)
	if err != nil {
		return fail(errOut, fmt.Errorf("read request: %w", err))
	}
	// 版違いで他フィールドの形が変わっていても code "protocol" で断るため、protocol / direction を先に読む
	var fields map[string]json.RawMessage
	if err := json.Unmarshal(raw, &fields); err != nil {
		return fail(errOut, fmt.Errorf("decode request: %w", err))
	}
	if fields == nil {
		return fail(errOut, errors.New("decode request: not a JSON object"))
	}
	var head struct{ Protocol, Direction string }
	if json.Unmarshal(fields["protocol"], &head.Protocol) != nil || !ir.VersionAccepts(head.Protocol, ir.Version) {
		got := `""`
		if p, ok := fields["protocol"]; ok {
			got = compact(p)
		}
		return refuse(out, errOut, plugin.RefusalCodeProtocol{},
			fmt.Sprintf("protocol %s is not supported (this plugin speaks %q)", got, ir.Version))
	}
	if json.Unmarshal(fields["direction"], &head.Direction) != nil {
		head.Direction = ""
	}

	// 未知フィールドは全階層で無視して要求を読む
	ops := plugin.New(leaves{h})
	ctx := context.Background()
	var resp any
	switch head.Direction {
	case "emit":
		if err := present(fields, "spec"); err != nil {
			return fail(errOut, fmt.Errorf("emit: %w", err))
		}
		// どの出力に view が欠けているか明示するため要求型デコード前に検査する
		var outputs []map[string]json.RawMessage
		if json.Unmarshal(fields["outputs"], &outputs) == nil {
			for i, o := range outputs {
				if err := present(o, "view"); err != nil {
					return fail(errOut, fmt.Errorf("emit: outputs[%d] has no view", i))
				}
			}
		}
		var req plugin.EmitRequest
		if err := ir.Unmarshal(raw, &req); err != nil {
			return fail(errOut, fmt.Errorf("decode emit request: %w", err))
		}
		resp, err = ops.Emit(ctx, req)
	case "read":
		if _, ok := h.(Reader); !ok {
			return refuse(out, errOut, plugin.RefusalCodeUnsupported{}, fmt.Sprintf("direction %q is not supported", head.Direction))
		}
		if err := present(fields, "spec"); err != nil {
			return fail(errOut, fmt.Errorf("read: %w", err))
		}
		var req plugin.ReadRequest
		if err := ir.Unmarshal(raw, &req); err != nil {
			return fail(errOut, fmt.Errorf("decode read request: %w", err))
		}
		resp, err = ops.ReadVocabulary(ctx, req)
	case "import":
		var req plugin.ImportRequest
		if err := ir.Unmarshal(raw, &req); err != nil {
			return fail(errOut, fmt.Errorf("decode import request: %w", err))
		}
		resp, err = ops.Import(ctx, req)
	case "coverage":
		var req plugin.CoverageRequest
		if err := ir.Unmarshal(raw, &req); err != nil {
			return fail(errOut, fmt.Errorf("decode coverage request: %w", err))
		}
		resp, err = ops.Coverage(ctx, req)
	default:
		return refuse(out, errOut, plugin.RefusalCodeUnsupported{}, fmt.Sprintf("direction %q is not supported", head.Direction))
	}
	if err != nil {
		return handlerError(out, errOut, head.Direction, err)
	}
	if err := writeJSON(out, resp); err != nil {
		return fail(errOut, fmt.Errorf("write response: %w", err))
	}
	return 0
}

func present(fields map[string]json.RawMessage, key string) error {
	if raw, ok := fields[key]; !ok || string(bytes.TrimSpace(raw)) == "null" {
		return fmt.Errorf("request has no %s", key)
	}
	return nil
}

// leaves は生成した [plugin.Leaves] を [Handler] / [Reader] に橋渡しする。
type leaves struct{ h Handler }

var _ plugin.Leaves = leaves{}

func (l leaves) Emit(_ context.Context, req plugin.EmitRequest) (plugin.EmitResponse, error) {
	resp := plugin.EmitResponse{Outputs: make([]plugin.OutputResult, 0, len(req.Outputs))}
	for i := range req.Outputs {
		o := &req.Outputs[i]
		view := req.Spec.View(&o.View)
		result := plugin.OutputResult{Results: make([]plugin.TranspilerResult, 0, len(o.Transpilers))}
		for _, name := range o.Transpilers {
			r, err := l.h.Emit(&TranspileRequest{Protocol: req.Protocol, Transpiler: name, View: view})
			if err != nil {
				return plugin.EmitResponse{}, err
			}
			if r == nil {
				r = &plugin.TranspilerResult{}
			}
			result.Results = append(result.Results, *r)
		}
		resp.Outputs = append(resp.Outputs, result)
	}
	return resp, nil
}

func (l leaves) ReadVocabulary(_ context.Context, req plugin.ReadRequest) (plugin.ReadResponse, error) {
	reader, ok := l.h.(Reader)
	if !ok {
		return plugin.ReadResponse{}, ErrUnsupported
	}
	r, err := reader.Read(&req)
	if err != nil || r == nil {
		return plugin.ReadResponse{}, err
	}
	return *r, nil
}

func (l leaves) Coverage(_ context.Context, req plugin.CoverageRequest) (plugin.CoverageResponse, error) {
	r, err := l.h.Coverage(&req)
	if err != nil || r == nil {
		return plugin.CoverageResponse{}, err
	}
	return *r, nil
}

func (l leaves) Import(_ context.Context, req plugin.ImportRequest) (plugin.ImportResponse, error) {
	r, err := l.h.Import(&req)
	if err != nil || r == nil {
		return plugin.ImportResponse{}, err
	}
	return *r, nil
}

func handlerError(out, errOut io.Writer, direction string, err error) int {
	if errors.Is(err, ErrUnsupported) {
		msg := fmt.Sprintf("direction %q is not supported", direction)
		if err != ErrUnsupported { // 包んであれば、その文（どのトランスパイラを知らないか、など）も伝える
			msg = err.Error()
		}
		return refuse(out, errOut, plugin.RefusalCodeUnsupported{}, msg)
	}
	return fail(errOut, fmt.Errorf("%s: %w", direction, err))
}

func refuse(out, errOut io.Writer, code plugin.RefusalCode, message string) int {
	if err := writeJSON(out, plugin.Refusal{Error: plugin.RefusalError{Code: code, Message: message}}); err != nil {
		return fail(errOut, fmt.Errorf("write response: %w", err))
	}
	return 2
}

func fail(errOut io.Writer, err error) int {
	fmt.Fprintf(errOut, "error: %v\n", err)
	return 1
}

func compact(raw json.RawMessage) string {
	var buf bytes.Buffer
	if err := json.Compact(&buf, raw); err != nil {
		return string(raw)
	}
	return buf.String()
}

func writeJSON(out io.Writer, v any) error {
	data, err := ir.Marshal(v)
	if err != nil {
		return err
	}
	_, err = out.Write(append(plainHTML(data), '\n'))
	return err
}

// plainHTML は encoding/json がエスケープした < > & を戻す（生成コード文字列の肥大化を防ぐ）。
func plainHTML(data []byte) []byte {
	out := make([]byte, 0, len(data))
	for i := 0; i < len(data); i++ {
		if data[i] != '\\' || i+1 >= len(data) {
			out = append(out, data[i])
			continue
		}
		if data[i+1] == 'u' && i+5 < len(data) {
			switch string(data[i+2 : i+6]) {
			case "003c":
				out, i = append(out, '<'), i+5
				continue
			case "003e":
				out, i = append(out, '>'), i+5
				continue
			case "0026":
				out, i = append(out, '&'), i+5
				continue
			}
		}
		// 他のエスケープ（\\ を含む）は 2 バイトそのまま写す
		out = append(out, data[i], data[i+1])
		i++
	}
	return out
}
