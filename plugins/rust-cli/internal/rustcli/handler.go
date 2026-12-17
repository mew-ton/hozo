// Package rustcli は、コマンドラインのトランスパイラ rust-cli の中身（plugins/rust-cli/spec/rust-cli.hozo）。
//
// Handler が sdk.Handler を実装し、View（出力ごとに一つ。見る側は出力する名前空間 N）から、N の出力の相乗りのファイル rust_cli.rs を作る:
// `@cli.command` の付いた op ごとにコマンドを一つ持つ関数 main。置き場と名前は plugins/rust/rustlang で求める（基底の出力は見ない。
// plugins/language/spec/plugin-protocol.hozo「相乗りが基底の形を知る方法」）。rust-cli にしかない誤りは、診断（RUSTCLI_REQ7、RUSTCLI_REQ9）で、
// `@cli.command` の付いた op が一つもないことは、warning（RUSTCLI_REQ8）で返す。語彙 cli の使い方の誤り（CLI_REQ*）は、語彙のプラグイン cli が断る
// （決定 CLI_ADR1）。
package rustcli

import (
	"fmt"

	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// TranspilerName は、このプラグインが提供するただ一つのトランスパイラの名前（plugins/rust-cli/hozo-plugin.toml）。
const TranspilerName = "rust-cli"

// Handler は rust-cli の sdk.Handler。emit を実装する。
type Handler struct{}

var _ sdk.Handler = Handler{}

// Emit は View.viewer の名前空間の rust_cli.rs を作る（plugins/rust-cli/spec/rust-cli.hozo の Requirement.RUSTCLI_REQ1）。診断があれば Files も
// Warnings も空で、Errors にそれを入れる。要求の transpiler が [TranspilerName] でなければ sdk.ErrUnsupported。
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

// Import は実装しない。
func (Handler) Import(*plugin.ImportRequest) (*plugin.ImportResponse, error) {
	return nil, sdk.ErrUnsupported
}

// Coverage は実装しない（カバレッジを読むのは、基底）。
func (Handler) Coverage(*plugin.CoverageRequest) (*plugin.CoverageResponse, error) {
	return nil, sdk.ErrUnsupported
}
