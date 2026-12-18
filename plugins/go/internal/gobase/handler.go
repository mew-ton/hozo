// Package gobase は Go 基底トランスパイラ（go）のコード生成と仕様検査（GO_REQ*）を実装する。
package gobase

import (
	"fmt"
	"os"

	"github.com/mew-ton/hozo/plugins/language/go/plugin"

	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// TranspilerName はこのプラグインが提供するトランスパイラ名。
const TranspilerName = "go"

// Handler は go プラグインの sdk.Handler（emit / coverage を実装）。
type Handler struct {
	// Stderr は整形失敗時（GO-INTERNAL）の出力先（nil なら os.Stderr）。
	Stderr interface{ Write([]byte) (int, error) }
}

var _ sdk.Handler = Handler{}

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

func (Handler) Import(*plugin.ImportRequest) (*plugin.ImportResponse, error) {
	return nil, sdk.ErrUnsupported
}

func (h Handler) Coverage(req *plugin.CoverageRequest) (*plugin.CoverageResponse, error) {
	if req == nil {
		return nil, fmt.Errorf("coverage: no request")
	}
	return Coverage(req)
}
