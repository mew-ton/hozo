// Package godesign は、設計の図の語彙からテストを受け取る口を出すトランスパイラ go-design の中身（plugins/go-design/spec/go-design.hozo）。
//
// Handler が sdk.Handler を実装し、View（出力ごとに一つ。見る側は出力する名前空間 N）から、N のテストのパッケージの design.go を
// 作る: `@prd.business.flow` の付いた op（フロー）ごとの、E2E テストのケースを受け取る口と、オプション requirements に並べた分類の
// ケース（要求）ごとの、テストの入れ物を受け取る口と、それぞれを走らせる関数。置き場と名前は公開の SDK plugins/go/golang で求める
// （基底の出力は見ない。plugins/language/spec/plugin-protocol.hozo「相乗りが基底の形を知る方法」）。
//
// 出すコードは、宣言だけから作る（plugins/language/spec/plugin-requirements.hozo「出力を推論しない」）: フローの op の引数と戻り値の型、名前、説明。
// 要求のケースの名前と説明、`@prd.satisfies` の引数。フローの配線を見るのは、書いたものの整合の検査（emit.go の GODESIGN_REQ8）だけで、
// 食い違いは、診断（GODESIGN_REQ6〜GODESIGN_REQ12）で、知らせるだけのことは、warning（GODESIGN_REQ13、GODESIGN_REQ14）で返す。
package godesign

import (
	"fmt"

	"github.com/mew-ton/hozo/plugins/language/go/plugin"

	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// TranspilerName は、このプラグインが提供するただ一つのトランスパイラの名前（plugins/go-design/hozo-plugin.toml）。
const TranspilerName = "go-design"

// Handler は go-design の sdk.Handler。emit と、emit と同じ検査で答える check を実装する。
type Handler struct {
}

var _ sdk.Handler = Handler{}

// Emit は View.viewer の名前空間の、テストのパッケージの design.go を作る（plugins/go-design/spec/go-design.hozo の Requirement.GODESIGN_REQ2（出力））。診断（GODESIGN_REQ6〜GODESIGN_REQ12）が
// あれば Files も Warnings も空で、Errors にそれを入れる。フローがなく、要求が一つもなければ、warning を一つ返す（requirements が空なら、ファイルも出さない）。
// 要求の transpiler が [TranspilerName] でなければ sdk.ErrUnsupported（code "unsupported"）。
func (h Handler) Emit(req *sdk.TranspileRequest) (*plugin.TranspilerResult, error) {
	if req == nil || req.View == nil {
		return nil, fmt.Errorf("emit: request has no view")
	}
	if req.Transpiler != TranspilerName {
		return nil, fmt.Errorf("transpiler %q is not provided by go-design (it provides %q): %w", req.Transpiler, TranspilerName, sdk.ErrUnsupported)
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
