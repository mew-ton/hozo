// Package rustbase は Rust の基底のプラグイン rust の中身（plugins/rust/spec/rust.hozo）。
//
// Handler が sdk.Handler を実装し、View（出力ごとに一つ。見る側は出力する名前空間 N）から、View.config.dir の下の
// ファイルを作る。ここでは、ファイルのテキストを作り、仕様を断る診断（エラーコードは、plugins/rust/spec/rust.hozo の、断る要求の名前）を返す。
// 要求にあるが、まだ実装していない形は、当て推量で出さず、コード RUST-INTERNAL の診断で断る（unimplemented.go）。
package rustbase

import (
	"fmt"

	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// TranspilerName は、このプラグインが提供するただ一つのトランスパイラの名前（plugins/rust/hozo-plugin.toml）。
const TranspilerName = "rust"

// Handler は rust の sdk.Handler。emit と coverage を実装する。
type Handler struct{}

var _ sdk.Handler = Handler{}

// Emit は View.viewer の名前空間の出力を作る（plugins/rust/spec/rust.hozo）。診断があれば Files は空で、Errors にそれを入れる。
// 要求の transpiler が [TranspilerName] でなければ sdk.ErrUnsupported（code "unsupported"）。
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

// Import は実装しない。
func (Handler) Import(*plugin.ImportRequest) (*plugin.ImportResponse, error) {
	return nil, sdk.ErrUnsupported
}

// Coverage は、LCOV の形のカバレッジから、要求のファイルの、実行された行を取り出す（plugins/rust/spec/rust.hozo の Requirement.RUST_REQ12 の
// 「カバレッジを読む」）。
func (Handler) Coverage(req *plugin.CoverageRequest) (*plugin.CoverageResponse, error) {
	if req == nil {
		return nil, fmt.Errorf("coverage: no request")
	}
	return Coverage(req)
}
