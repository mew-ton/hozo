// Package rustcli は rust-cli トランスパイラのコード生成と検査（RUSTCLI_REQ*）を実装する。
package rustcli

import (
	"fmt"

	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// TranspilerName はこのプラグインが提供するトランスパイラ名。
const TranspilerName = "rust-cli"

// Handler は rust-cli の sdk.Handler。
type Handler struct{}

var _ sdk.Handler = Handler{}

func (Handler) Emit(req *sdk.TranspileRequest) (*plugin.TranspilerResult, error) {
	if req == nil || req.View == nil {
		return nil, fmt.Errorf("emit: request has no view")
	}
	if req.Transpiler != TranspilerName {
		return nil, fmt.Errorf("transpiler %q is not provided by rust-cli (it provides %q): %w", req.Transpiler, TranspilerName, sdk.ErrUnsupported)
	}
	out, err := Emit(req)
	if err != nil {
		return nil, fmt.Errorf("emit: %w", err)
	}
	if len(out.Errors) > 0 {
		return &plugin.TranspilerResult{Errors: out.Errors}, nil
	}
	return &plugin.TranspilerResult{Files: out.Files, Warnings: out.Warnings}, nil
}

func (Handler) Import(*plugin.ImportRequest) (*plugin.ImportResponse, error) {
	return nil, sdk.ErrUnsupported
}

func (Handler) Coverage(*plugin.CoverageRequest) (*plugin.CoverageResponse, error) {
	return nil, sdk.ErrUnsupported
}
