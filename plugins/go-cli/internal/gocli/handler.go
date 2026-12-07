// Package gocli は、コマンドラインのトランスパイラ go-cli の中身（plugins/go-cli/docs/plugin-go-cli.md）。
//
// Handler が sdk.Handler を実装し、View（出力ごとに一つ。見る側は出力する名前空間 N）から、`<Dir(U, N)>/cli/cli.go`
// （パッケージ cli）を作る: `@cli.command` の付いた op ごとにサブコマンドを一つ持つ Main。N のパッケージの置き場と名前は公開の SDK
// plugins/go/golang で、どの型が `Validate` を持つかは plugins/go-valid/govalid で求める（基底と go-valid の出力は見ない。
// plugins/language/docs/plugin-protocol.md「相乗りが基底の形を知る方法」）。go-cli にしかない誤りは、診断（GOCLI_REQ12〜GOCLI_REQ14、GOCLI_REQ19）で、
// @cli.command の付いた op が一つもないことは、warning（GOCLI_REQ20）で返す。語彙 cli の使い方の誤り（CLI_REQ*）は、語彙のプラグイン cli が断る（決定 CLI_ADR2）。
package gocli

import (
	"fmt"

	"github.com/mew-ton/hozo/plugins/language/go/plugin"

	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// TranspilerName は、このプラグインが提供するただ一つのトランスパイラの名前（plugins/go-cli/hozo-plugin.toml）。
const TranspilerName = "go-cli"

// Handler は go-cli の sdk.Handler。emit と、emit と同じ検査で答える check を実装する。
type Handler struct {
}

var _ sdk.Handler = Handler{}

// Emit は View.viewer の名前空間の cli/cli.go を作る（plugins/go-cli/spec/go-cli.hozo の Requirement.GOCLI_REQ1）。診断があれば Files は空で、
// Errors にそれを入れる。`@cli.command` の op が一つもなければ、ファイルを出さず warning を一つ返す。
// 要求の transpiler が [TranspilerName] でなければ sdk.ErrUnsupported（code "unsupported"）。
func (h Handler) Emit(req *sdk.TranspileRequest) (*plugin.TranspilerResult, error) {
	if req == nil || req.View == nil {
		return nil, fmt.Errorf("emit: request has no view")
	}
	if req.Transpiler != TranspilerName {
		return nil, fmt.Errorf("transpiler %q is not provided by go-cli (it provides %q): %w", req.Transpiler, TranspilerName, sdk.ErrUnsupported)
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
