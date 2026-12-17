// Package gohttp は、HTTP のサーバーのトランスパイラ go-http の中身（plugins/go-http/spec/go-http.hozo）。
//
// Handler が sdk.Handler を実装し、View（出力ごとに一つ。見る側は出力する名前空間 N）から、N の入口のパッケージの http.go を
// 作る: `@http.get` / `@http.post` の付いた op ごとに経路を一つ持つ、net/http のハンドラ。置き場と名前は公開の SDK
// plugins/go/golang で求める（基底と go-valid の出力は見ない。plugins/language/spec/plugin-protocol.hozo「相乗りが基底の形を知る方法」）。
//
// 経路ごと、フィールドごとに出すコードは、デコレータの引数だけから作り、どの型でも同じ補助の呼び出しにする
// （plugins/language/spec/plugin-requirements.hozo「出力を推論しない」）: 値で変わる振る舞いは、http.go の補助（helpers.go）が、実行時に決める。
// 型を見るのは、書いたものの整合の検査（emit.go）だけで、食い違いは、診断（plugins/go-http/spec/go-http.hozo の、断る要求 Requirement.GOHTTP_REQ10〜GOHTTP_REQ15）で、
// 知らせるだけのことは、warning（同 GOHTTP_REQ16、GOHTTP_REQ17）で返す。http の語彙の使い方の検査（HTTP_REQ*）は、
// 語彙のプラグイン http が持ち、ここは、同じライブラリ plugins/http/httpvocab で、経路と入力の読み方を求める。どの型が `Validate` を
// 持つか（GOHTTP_REQ12（入力の置き場の go-valid））は、plugins/go-valid/govalid で求める。
package gohttp

import (
	"fmt"

	"github.com/mew-ton/hozo/plugins/language/go/plugin"

	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// TranspilerName は、このプラグインが提供するただ一つのトランスパイラの名前（plugins/go-http/hozo-plugin.toml）。
const TranspilerName = "go-http"

// Handler は go-http の sdk.Handler。emit と、emit と同じ検査で答える check を実装する。
type Handler struct {
}

var _ sdk.Handler = Handler{}

// Emit は View.viewer の名前空間の http.go を作る（plugins/go-http/spec/go-http.hozo の Requirement.GOHTTP_REQ2（出力））。診断（断る要求のエラーコード）があれば Files は空で、
// Errors にそれを入れる。経路の op が一つもなければ、ファイルを出さず warning を一つ返す。
// 要求の transpiler が [TranspilerName] でなければ sdk.ErrUnsupported（code "unsupported"）。
func (h Handler) Emit(req *sdk.TranspileRequest) (*plugin.TranspilerResult, error) {
	if req == nil || req.View == nil {
		return nil, fmt.Errorf("emit: request has no view")
	}
	if req.Transpiler != TranspilerName {
		return nil, fmt.Errorf("transpiler %q is not provided by go-http (it provides %q): %w", req.Transpiler, TranspilerName, sdk.ErrUnsupported)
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
