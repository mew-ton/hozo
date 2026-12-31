// Package leanbase は、トランスパイラ lean の書き出しと仕様検査（LEAN_REQ*）を実装する。
package leanbase

import (
	"fmt"

	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// TranspilerName はこのプラグインが提供するトランスパイラ名。
const TranspilerName = "lean"

// Handler は lean プラグインの sdk.Handler（emit だけを実装する）。
type Handler struct{}

var _ sdk.Handler = Handler{}

func (Handler) Emit(req *sdk.TranspileRequest) (*plugin.TranspilerResult, error) {
	if req == nil || req.View == nil {
		return nil, fmt.Errorf("emit: request has no view")
	}
	if req.Transpiler != TranspilerName {
		return nil, fmt.Errorf("transpiler %q is not provided by lean: %w", req.Transpiler, sdk.ErrUnsupported)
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

func (Handler) Coverage(*plugin.CoverageRequest) (*plugin.CoverageResponse, error) {
	return nil, sdk.ErrUnsupported
}
