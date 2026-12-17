// Package rustdesign は、フローの E2E テストの口と、要求ごとのテストの入れ物の口を Rust で出すトランスパイラ rust-design の中身
// （plugins/rust-design/spec/rust-design.hozo）。
//
// Handler が sdk.Handler を実装し、View（出力ごとに一つ。見る側は出力する名前空間 N）から、N の出力の相乗りのファイル rust_design.rs と、
// テストの対応表 hozo-tests.rust-design.json を作る。置き場と名前は plugins/rust/rustlang で求める（基底の出力は見ない。
// plugins/language/spec/plugin-protocol.hozo「相乗りが基底の形を知る方法」）。仕様を断る決まりは、診断（plugins/rust-design/spec/rust-design.hozo の Requirement の、@error の付いた要求）で、
// 知らせるだけのことは、warning（RUSTDESIGN_REQ8、RUSTDESIGN_REQ9）で返す。
package rustdesign

import (
	"fmt"

	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// TranspilerName は、このプラグインが提供するただ一つのトランスパイラの名前（plugins/rust-design/hozo-plugin.toml）。
const TranspilerName = "rust-design"

// Handler は rust-design の sdk.Handler。emit を実装する。
type Handler struct{}

var _ sdk.Handler = Handler{}

// Emit は View.viewer の名前空間の rust_design.rs とテストの対応表を作る（Requirement.RUSTDESIGN_REQ2）。診断があれば Files も Warnings も空で、
// Errors にそれを入れる。要求の transpiler が [TranspilerName] でなければ sdk.ErrUnsupported。
func (Handler) Emit(req *sdk.TranspileRequest) (*plugin.TranspilerResult, error) {
	if req == nil || req.View == nil {
		return nil, fmt.Errorf("emit: request has no view")
	}
	if req.Transpiler != TranspilerName {
		return nil, fmt.Errorf("transpiler %q is not provided by rust-design (it provides %q): %w", req.Transpiler, TranspilerName, sdk.ErrUnsupported)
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

// Import は実装しない。
func (Handler) Import(*plugin.ImportRequest) (*plugin.ImportResponse, error) {
	return nil, sdk.ErrUnsupported
}

// Coverage は実装しない（カバレッジを読むのは、基底）。
func (Handler) Coverage(*plugin.CoverageRequest) (*plugin.CoverageResponse, error) {
	return nil, sdk.ErrUnsupported
}
