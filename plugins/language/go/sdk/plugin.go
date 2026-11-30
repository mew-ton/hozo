// Package plugin は Go で書くプラグインのための SDK。
//
// プラグインは標準入出力で JSON をやり取りするプログラム（設計書 §4.6）。hozoc は、それを WASM（GOOS=wasip1 GOARCH=wasm）に
// ビルドしたものを、サンドボックスの中で動かす（plugins/language/docs/plugin-protocol.md「起動」）。
// JSON の形は plugins/language/docs/plugin-protocol.md「要求と応答」。要求と応答の型（types/）と、頼みごとの口（ops.go の Leaves）は、仕様
// plugins/language/spec/plugin.hozo から、基底 go が出したもの。このファイルは、手で書いた SDK: プラグインが書く口（Handler）と、Run。
// 起動・終了コード・標準出力の読み方は同「起動」。API の形は plugins/language/docs/packages.md「`plugins/language/go/plugin` と `plugins/language/go/sdk`（外へ出す）」。
// プラグインの main は `os.Exit(plugin.Main(handler{}))` と書く。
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

// Handler は、トランスパイラを提供するプラグインが実装する三つの方向（direction）。語彙のプラグインの方向は [Reader]。
// 実装しない方向と、Emit で知らないトランスパイラ（TranspileRequest.Transpiler）は ErrUnsupported を返す。Main はそれを
// plugins/language/docs/plugin-protocol.md「起動」の code "unsupported"（終了コード 2）にする。
//
// Emit は、トランスパイラ一つが、出力一つに答える関数。direction "emit" の要求は、プラグインが受け持つ出力と、出力ごとに頼む
// トランスパイラを並べている（同「emit」）が、その並びを回すのは [Run] で、Emit は、一回の呼び出しで、一つの答えを返す。
// 答えは、渡された View だけから作る（同「起動」: 答えは、出力ごとに独立）。
type Handler interface {
	Emit(req *TranspileRequest) (*plugin.TranspilerResult, error)
	Import(req *plugin.ImportRequest) (*plugin.ImportResponse, error)
	Coverage(req *plugin.CoverageRequest) (*plugin.CoverageResponse, error)
}

// Reader は、語彙のプラグイン（plugins/language/docs/plugin-protocol.md「語彙のプラグイン」）が実装する、ただ一つの方向（direction "read"）:
// 仕様を受け取り、その語彙の、言語に依らない決まりの診断を返す。[Run] は、渡された [Handler] が、Reader も満たしていれば、
// direction "read" で、これを呼ぶ（満たしていなければ、code "unsupported"）。read だけのプラグインは、[ReadOnly] で Handler にする。
type Reader interface {
	Read(req *plugin.ReadRequest) (*plugin.ReadResponse, error)
}

// NewReadRequest は、仕様 spec を読み解かせる、direction "read" の要求。
func NewReadRequest(spec *ir.Spec) *plugin.ReadRequest {
	return &plugin.ReadRequest{Protocol: ir.Version, Spec: *spec}
}

// ReadOnly は、read だけを実装するプラグイン（語彙のプラグイン）の [Handler]: emit、import、coverage は [ErrUnsupported]。
func ReadOnly(r Reader) Handler { return readOnly{r} }

type readOnly struct{ Reader }

func (readOnly) Emit(*TranspileRequest) (*plugin.TranspilerResult, error) { return nil, ErrUnsupported }
func (readOnly) Import(*plugin.ImportRequest) (*plugin.ImportResponse, error) {
	return nil, ErrUnsupported
}
func (readOnly) Coverage(*plugin.CoverageRequest) (*plugin.CoverageResponse, error) {
	return nil, ErrUnsupported
}

// ErrUnsupported は、Handler がその direction か、要求のトランスパイラを実装していないときに返す誤り。
// errors.Is で比べるので、包んで返してもよい。
var ErrUnsupported = errors.New("plugin: direction not supported")

// TranspileRequest は、[Handler] の Emit の、一回の呼び出し: 頼まれたトランスパイラ一つと、出力一つ。やり取りの JSON の形
// （[EmitRequest]）そのものではなく、[Run] が、要求の spec と、出力の view を合わせて作る（plugins/language/docs/plugin-protocol.md「emit」）。
// Transpiler は頼まれたトランスパイラの名前（マニフェストの [[transpiler]] の name）。複数のトランスパイラを
// 提供するプラグインは、この名前で処理を分ける。View.Viewer が対象の名前空間で、View.Config がその単位の設定。
type TranspileRequest struct {
	Protocol   string
	Transpiler string
	View       *ir.View
}

// NewEmitRequest は、View の並び views と、View ごとに頼むトランスパイラの名前 transpilers（views と同じ長さ）から、
// direction "emit" の要求を作る（plugins/language/docs/plugin-protocol.md「emit」）。仕様（spec）は、最初の View のもの: views は、同じ仕様の
// View（出力に依らない部分が、同じ）でなければならない。views が空なら、spec は、空。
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

// Batch は、この一回の呼び出し（トランスパイラ一つ、出力一つ）だけを頼む、direction "emit" の要求。プラグインのプログラムを、
// テストで、標準入出力から動かすときに使う（応答は [SingleResult] で読む）。
func (r *TranspileRequest) Batch() *plugin.EmitRequest {
	b := NewEmitRequest([]*ir.View{r.View}, [][]string{{r.Transpiler}})
	if r.Protocol != "" {
		b.Protocol = r.Protocol
	}
	return b
}

// SingleResult は、direction "emit" の応答 data（JSON）の、ただ一つの答え（outputs が一つで、その results が一つ）を返す。
// そういう形でなければ、誤り。[TranspileRequest.Batch] の要求への応答を読む。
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

// DiagnosticKey は、診断 d を、同じ診断かどうかで比べるための鍵（code、at、message）。Diagnostic は、省略可能な項目 at を
// ポインタで持つので、値どうしの ==（と、写像の鍵）は、番地の比べになる: 同じかどうかは、これで比べる。
func DiagnosticKey(d plugin.Diagnostic) [3]string { return [3]string{d.Code, ir.Val(d.At), d.Message} }

// Version は、このリポジトリのプラグインの版。生成したファイルのヘッダに書く（plugins/go/spec/go.hozo の Requirement.GO_REQ2 の「ファイル」）。
const Version = "0.0.0-dev"

// Options は、起動されたトランスパイラへのオプション req.View.Config.Options[req.Transpiler]（main/docs/config.md「オプション」、
// plugins/language/docs/plugin-protocol.md「emit」）を into に読む。into は構造体へのポインタで、フィールドは json タグで結ぶ。
// オプションが書かれていなければ（キーがない、View がない）into はそのまま。戻り値は、into にないキー（辞書順）。
// 型の違う値は error。知らないキーと error を診断にするのは呼ぶ側（それぞれのプラグインの文書の「オプション」「診断」）。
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

// OpsWith は view.Viewer の名前空間の op のうち、単位の対象（Span.File が view.Files にある。main/docs/config.md「in」）で、
// デコレータ decorator（FQN）が付いたものの FQN を宣言の順で返す。名前付きデコレータを通して付いたもの
// （Application.Via）も数える。相乗りが自分の対象を探すための道具（plugins/language/docs/plugin-protocol.md「選択をなくしたこと」）。
// 一つもなければ空の列（nil ではない）。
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

// Main は標準入力の要求を読み、protocol を確かめ、h を呼び、標準出力に応答を書く。
// 終了コードを返す（plugins/language/docs/plugin-protocol.md「起動」）: 成功なら 0、protocol が合わないか
// direction を実装していなければ 2（標準出力に {"error":{"code":...,"message":...}}）、
// それ以外の誤り（要求が JSON のオブジェクトとして読めない、h が誤りを返した、書き出せない）なら 1（標準エラーにメッセージ）。
// protocol は文字列で、この SDK の版（ir.Version）と合わなければ「合わない」（ない、null、文字列でないものを含む）。
// 合うのは、大きい版が同じで、要求の小さい版が、この SDK の小さい版以上のとき（plugins/language/docs/plugin-protocol.md「版の合わせ方」）。
func Main(h Handler) int {
	return Run(h, os.Stdin, os.Stdout, os.Stderr)
}

// Run は Main の本体で、入出力を差し替えられる。in から要求を一つ読み、out に応答を、
// errOut に誤りのメッセージを書く。
func Run(h Handler, in io.Reader, out, errOut io.Writer) int {
	raw, err := io.ReadAll(in)
	if err != nil {
		return fail(errOut, fmt.Errorf("read request: %w", err))
	}
	// protocol と direction は、型も確かめずに先に見る: protocol が合わない要求は、ほかの項目の形が違っていても
	// （版が違えば違って当然）code "protocol" で断る。文字列でない protocol も「合わない」（plugins/language/docs/plugin-protocol.md
	// 「要求と応答」）。文字列でない direction は、実装していない direction と同じ。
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

	// 要求を読んで、やり取りの口（生成した Leaves。plugins/language/spec/plugin.hozo の頼みごと）を呼ぶ。知らない項目は、どの階層でも、
	// 読まずに無視する（plugins/language/docs/plugin-protocol.md「要求と応答」）。項目 direction の値は、要求の型が、決まった値として確かめる。
	ops := plugin.New(leaves{h})
	ctx := context.Background()
	var resp any
	switch head.Direction {
	case "emit":
		if err := present(fields, "spec"); err != nil {
			return fail(errOut, fmt.Errorf("emit: %w", err))
		}
		// 出力は、どれも view を持つ（要求の型は、項目がないことを、空の値と見分けないので、ここで確かめる）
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

// present は、要求のオブジェクト fields が、項目 key を持つ（null でない）か。持たなければ、誤り。
func present(fields map[string]json.RawMessage, key string) error {
	if raw, ok := fields[key]; !ok || string(bytes.TrimSpace(raw)) == "null" {
		return fmt.Errorf("request has no %s", key)
	}
	return nil
}

// leaves は、やり取りの口（生成した [Leaves]: 頼みごと一つが、要求の全体を受けて、応答の全体を返す）を、プラグインが書く口
// （[Handler] と [Reader]）で満たす。emit は、要求の outputs の順、その中は transpilers の順に、h.Emit を呼び、答えを、同じ並びで
// 返す（plugins/language/docs/plugin-protocol.md「emit」の「SDK が、並びを回す」）。
type leaves struct{ h Handler }

var _ plugin.Leaves = leaves{}

// Emit は、出力ごと、トランスパイラごとに、h.Emit を呼ぶ。渡す View は、要求の spec と、その出力の view を合わせたもの
// （plugins/language/docs/ir.md「まとめた形」）。h.Emit が誤りを返せば、そこでやめて、その誤りを返す。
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

// ReadVocabulary は、h が [Reader] なら、その Read。そうでなければ [ErrUnsupported]。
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

// Coverage は、h.Coverage。
func (l leaves) Coverage(_ context.Context, req plugin.CoverageRequest) (plugin.CoverageResponse, error) {
	r, err := l.h.Coverage(&req)
	if err != nil || r == nil {
		return plugin.CoverageResponse{}, err
	}
	return *r, nil
}

// Import は、h.Import。
func (l leaves) Import(_ context.Context, req plugin.ImportRequest) (plugin.ImportResponse, error) {
	r, err := l.h.Import(&req)
	if err != nil || r == nil {
		return plugin.ImportResponse{}, err
	}
	return *r, nil
}

// handlerError は Handler の誤りを終了コードにする。ErrUnsupported なら 2、それ以外は 1。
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

// refuse は plugins/language/docs/plugin-protocol.md「起動」の終了コード 2 の形を out に書く。
func refuse(out, errOut io.Writer, code plugin.RefusalCode, message string) int {
	if err := writeJSON(out, plugin.Refusal{Error: plugin.RefusalError{Code: code, Message: message}}); err != nil {
		return fail(errOut, fmt.Errorf("write response: %w", err))
	}
	return 2
}

// fail は終了コード 1。メッセージは標準エラーへ（hozoc が `[<プラグイン名>] ` を付けて流す）。
func fail(errOut io.Writer, err error) int {
	fmt.Fprintf(errOut, "error: %v\n", err)
	return 1
}

// compact は JSON の値を、メッセージに出すために一行にする。
func compact(raw json.RawMessage) string {
	var buf bytes.Buffer
	if err := json.Compact(&buf, raw); err != nil {
		return string(raw)
	}
	return buf.String()
}

// writeJSON は、応答 v を、やり取りの型の読み書き（ir.Marshal）で JSON にして、out に書く（末尾に改行）。
func writeJSON(out io.Writer, v any) error {
	data, err := ir.Marshal(v)
	if err != nil {
		return err
	}
	_, err = out.Write(append(plainHTML(data), '\n'))
	return err
}

// plainHTML は、JSON の data の文字列の中の、HTML のための書き換え（encoding/json が、<、>、& を、\u003c、\u003e、\u0026 に書く）を、
// 元の文字に戻す: 応答の content（生成したコード）は、これらの文字を多く持ち、書き換えると、応答が大きくなる。JSON としての値は、同じ。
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
		// ほかのエスケープ（\\ を含む）は、二文字を、そのまま写す
		out = append(out, data[i], data[i+1])
		i++
	}
	return out
}
