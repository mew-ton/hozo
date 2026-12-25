// Command view-dump は main/tests/view_test.go のためのプラグイン。トランスパイラ view-dump（requires を持たない、テストのための基底）を
// 提供する: emit の要求の view（plugins/language/spec/ir-spec.hozo「その名前空間から見た IR」）を 2 スペースの字下げで JSON にし直し、
// <view.config.dir>/view.json の一つのファイルとして返す。テストはそのファイルを読んで、プラグインが受け取った View が
// hozoc の計算した View と同じであることを確かめる。check と import は持たない。ほかの名前の transpiler は code "unsupported"。
package main

import (
	"fmt"
	"os"
	"path"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

type handler struct{}

func (handler) Emit(req *sdk.TranspileRequest) (*plugin.TranspilerResult, error) {
	if req.View == nil {
		return nil, fmt.Errorf("view がない")
	}
	if req.Transpiler != "view-dump" {
		return nil, fmt.Errorf("transpiler %q: %w", req.Transpiler, sdk.ErrUnsupported)
	}
	content, err := ir.MarshalIndent(req.View, "", "  ")
	if err != nil {
		return nil, err
	}
	return &plugin.TranspilerResult{
		Files: []plugin.File{{Path: path.Join(req.View.Config.Dir, "view.json"), Content: string(content) + "\n"}},
	}, nil
}

func (handler) Import(*plugin.ImportRequest) (*plugin.ImportResponse, error) {
	return nil, sdk.ErrUnsupported
}

// Coverage は実装しない（カバレッジを読むのは、基底）。
func (handler) Coverage(*plugin.CoverageRequest) (*plugin.CoverageResponse, error) {
	return nil, sdk.ErrUnsupported
}

func main() { os.Exit(sdk.Main(handler{})) }
