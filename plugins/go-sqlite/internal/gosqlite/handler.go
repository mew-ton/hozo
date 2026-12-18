// Package gosqlite は go-sqlite トランスパイラのコード生成と検査（GOSQL_REQ*）を実装する。
package gosqlite

import (
	"fmt"

	"github.com/mew-ton/hozo/plugins/language/go/plugin"

	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// TranspilerName はこのプラグインが提供するトランスパイラ名。
const TranspilerName = "go-sqlite"

// FileName は入口パッケージに出力するファイル名（GO_REQ2）。
const FileName = "db.go"

// Handler は go-sqlite の sdk.Handler。
type Handler struct {
}

var _ sdk.Handler = Handler{}

func (h Handler) Emit(req *sdk.TranspileRequest) (*plugin.TranspilerResult, error) {
	if req == nil || req.View == nil {
		return nil, fmt.Errorf("emit: request has no view")
	}
	if req.Transpiler != TranspilerName {
		return nil, fmt.Errorf("transpiler %q is not provided by go-sqlite (it provides %q): %w", req.Transpiler, TranspilerName, sdk.ErrUnsupported)
	}
	return Emit(req)
}

func (Handler) Import(*plugin.ImportRequest) (*plugin.ImportResponse, error) {
	return nil, sdk.ErrUnsupported
}

func (Handler) Coverage(*plugin.CoverageRequest) (*plugin.CoverageResponse, error) {
	return nil, sdk.ErrUnsupported
}
