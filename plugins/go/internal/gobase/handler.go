// Package gobase は Go の基底のプラグイン go の中身（plugins/go/spec/go.hozo）。
//
// Handler が sdk.Handler を実装し、View（出力ごとに一つ。見る側は出力する名前空間 N）から、View.config.dir の下の
// ファイルを作る。形（置き場、名前、型、op の置き場と形、継ぎ目）は公開の SDK plugins/go/golang で求め、ここでは、
// ファイルのテキストを作り、当たる名前（GO_REQ16）や import の循環（GO_REQ17）などの、仕様を断る診断（エラーコードは、plugins/go/spec/go.hozo の、断る要求の名前）を返す。
package gobase

import (
	"fmt"
	"os"

	"github.com/mew-ton/hozo/plugins/language/go/plugin"

	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// TranspilerName は、このプラグインが提供するただ一つのトランスパイラの名前（plugins/go/hozo-plugin.toml）。
const TranspilerName = "go"

// Handler は go の sdk.Handler。emit と coverage を実装する。
type Handler struct {
	// Stderr は、整形に失敗したとき（GO-INTERNAL）に、整形前の内容を書く先。nil なら os.Stderr。
	Stderr interface{ Write([]byte) (int, error) }
}

var _ sdk.Handler = Handler{}

// Emit は View.viewer の名前空間の出力を作る（plugins/go/spec/go.hozo）。診断があれば Files は空で、Errors にそれを入れる。
// 要求の transpiler が [TranspilerName] でなければ sdk.ErrUnsupported（code "unsupported"）。
func (h Handler) Emit(req *sdk.TranspileRequest) (*plugin.TranspilerResult, error) {
	if req == nil || req.View == nil {
		return nil, fmt.Errorf("emit: request has no view")
	}
	if req.Transpiler != TranspilerName {
		return nil, fmt.Errorf("transpiler %q is not provided by go (it provides %q): %w", req.Transpiler, TranspilerName, sdk.ErrUnsupported)
	}
	stderr := h.Stderr
	if stderr == nil {
		stderr = os.Stderr
	}
	files, errs := Emit(req, stderr)
	if len(errs) > 0 {
		return &plugin.TranspilerResult{Errors: errs}, nil
	}
	return &plugin.TranspilerResult{Files: files}, nil
}

// Import は実装しない。
func (Handler) Import(*plugin.ImportRequest) (*plugin.ImportResponse, error) {
	return nil, sdk.ErrUnsupported
}

// Coverage は、go test -coverprofile の形のカバレッジから、要求のファイルの、実行された行を取り出す
// （plugins/go/spec/go.hozo の Requirement.GO_REQ12 の「カバレッジを読む」）。
func (h Handler) Coverage(req *plugin.CoverageRequest) (*plugin.CoverageResponse, error) {
	if req == nil {
		return nil, fmt.Errorf("coverage: no request")
	}
	return Coverage(req)
}
