// Command standin は、まだないトランスパイラの代役（tests/samples/README.md「飛ばす条件」）: emit に、ファイルも warning も返さない。
package main

import (
	"os"

	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

type handler struct{}

func (handler) Emit(*sdk.TranspileRequest) (*plugin.TranspilerResult, error) {
	return &plugin.TranspilerResult{Files: []plugin.File{}, Warnings: []plugin.Warning{}}, nil
}

func (handler) Import(*plugin.ImportRequest) (*plugin.ImportResponse, error) {
	return nil, sdk.ErrUnsupported
}

func (handler) Coverage(*plugin.CoverageRequest) (*plugin.CoverageResponse, error) {
	return nil, sdk.ErrUnsupported
}

func main() { os.Exit(sdk.Main(handler{})) }
