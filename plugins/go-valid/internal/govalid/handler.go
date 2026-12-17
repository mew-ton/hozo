// Package govalid は、検証のトランスパイラ go-valid の中身（plugins/go-valid/spec/go-valid.hozo）。
//
// Handler が sdk.Handler を実装し、View（出力ごとに一つ。見る側は出力する名前空間 N）から、N の定義のパッケージの
// validate.go を作る: `Validate` を持つ scalar と model ごとに、制約（`@valid.*`）を確かめるメソッド一つ。
// どの型が `Validate` を持つかは公開の SDK plugins/go-valid/govalid で、置き場と名前は plugins/go/golang で求める（基底の出力は見ない。
// plugins/language/spec/plugin-protocol.hozo「相乗りが基底の形を知る方法」）。制約の使い方の誤りは、診断（GOVALID_REQ*）で返す。
package govalid

import (
	"fmt"

	"github.com/mew-ton/hozo/plugins/language/go/plugin"

	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// TranspilerName は、このプラグインが提供するただ一つのトランスパイラの名前（plugins/go-valid/hozo-plugin.toml）。
const TranspilerName = "go-valid"

// Handler は go-valid の sdk.Handler。emit と、emit と同じ検査で答える check を実装する。
type Handler struct {
}

var _ sdk.Handler = Handler{}

// Emit は View.viewer の名前空間の validate.go を作る（plugins/go-valid/spec/go-valid.hozo の Requirement.GOVALID_REQ2）。診断（GOVALID_REQ*）があれば Files は
// 空で、Errors にそれを入れる。`Validate` を持つ型がなければ、何も返さない（warning もない）。
// 要求の transpiler が [TranspilerName] でなければ sdk.ErrUnsupported（code "unsupported"）。
func (h Handler) Emit(req *sdk.TranspileRequest) (*plugin.TranspilerResult, error) {
	if req == nil || req.View == nil {
		return nil, fmt.Errorf("emit: request has no view")
	}
	if req.Transpiler != TranspilerName {
		return nil, fmt.Errorf("transpiler %q is not provided by go-valid (it provides %q): %w", req.Transpiler, TranspilerName, sdk.ErrUnsupported)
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
