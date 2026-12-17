// Package rustvalid は、検証のトランスパイラ rust-valid の中身（plugins/rust-valid/spec/rust-valid.hozo）。
//
// Handler が sdk.Handler を実装し、View（出力ごとに一つ。見る側は出力する名前空間 N）から、N の出力の相乗りのファイル rust_valid.rs を作る:
// N の scalar、model、union（arms）ごとに、基底の型に足す、確かめるメソッド rust_valid_validate 一つ（基底の、トレイト hozo_runtime::Validate の
// impl が呼ぶ。確かめる型でなければ Ok(()) を返す）。置き場と名前は plugins/rust/rustlang で求める
// （基底の出力は見ない。plugins/language/spec/plugin-protocol.hozo「相乗りが基底の形を知る方法」）。制約を読むのは plugins/valid/validvocab。
// 仕様を断る決まりは、診断（RUSTVALID_REQ7〜RUSTVALID_REQ10）で返す。
package rustvalid

import (
	"fmt"

	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// TranspilerName は、このプラグインが提供するただ一つのトランスパイラの名前（plugins/rust-valid/hozo-plugin.toml）。
const TranspilerName = "rust-valid"

// Handler は rust-valid の sdk.Handler。emit を実装する。
type Handler struct{}

var _ sdk.Handler = Handler{}

// Emit は View.viewer の名前空間の rust_valid.rs を作る（plugins/rust-valid/spec/rust-valid.hozo の Requirement.RUSTVALID_REQ2）。診断
// （RUSTVALID_REQ*）があれば Files は空で、Errors にそれを入れる。要求の transpiler が [TranspilerName] でなければ sdk.ErrUnsupported。
func (Handler) Emit(req *sdk.TranspileRequest) (*plugin.TranspilerResult, error) {
	if req == nil || req.View == nil {
		return nil, fmt.Errorf("emit: request has no view")
	}
	if req.Transpiler != TranspilerName {
		return nil, fmt.Errorf("transpiler %q is not provided by rust-valid (it provides %q): %w", req.Transpiler, TranspilerName, sdk.ErrUnsupported)
	}
	files, errs, err := Emit(req)
	if err != nil {
		return nil, fmt.Errorf("emit: %w", err)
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

// Coverage は実装しない（カバレッジを読むのは、基底）。
func (Handler) Coverage(*plugin.CoverageRequest) (*plugin.CoverageResponse, error) {
	return nil, sdk.ErrUnsupported
}
