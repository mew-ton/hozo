// Package rustbase は Rust 基底トランスパイラ（rust）のコード生成と仕様検査（RUST_REQ*）を実装する。
package rustbase

import (
	"fmt"

	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// TranspilerName はこのプラグインが提供するトランスパイラ名。
const TranspilerName = "rust"

// Handler は rust プラグインの sdk.Handler（emit / coverage を実装）。
type Handler struct{}

var _ sdk.Handler = Handler{}

func (Handler) Emit(req *sdk.TranspileRequest) (*plugin.TranspilerResult, error) {
	if req == nil || req.View == nil {
		return nil, fmt.Errorf("emit: request has no view")
	}
	if req.Transpiler != TranspilerName {
		return nil, fmt.Errorf("transpiler %q is not provided by rust (it provides %q): %w", req.Transpiler, TranspilerName, sdk.ErrUnsupported)
	}
	files, errs, err := Emit(req)
	if err != nil {
		return nil, err
	}
	if len(errs) > 0 {
		return &plugin.TranspilerResult{Errors: errs}, nil
	}
	return &plugin.TranspilerResult{Files: files}, nil
}

func (Handler) Import(*plugin.ImportRequest) (*plugin.ImportResponse, error) {
	return nil, sdk.ErrUnsupported
}

func (Handler) Coverage(req *plugin.CoverageRequest) (*plugin.CoverageResponse, error) {
	if req == nil {
		return nil, fmt.Errorf("coverage: no request")
	}
	return Coverage(req)
}
