// Command http は語彙 http の仕様検査（HTTP_REQ*）を返す語彙プラグイン。
package main

import (
	"os"

	"github.com/mew-ton/hozo/plugins/language/go/plugin"

	"github.com/mew-ton/hozo/plugins/http/httpvocab"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

type reader struct{}

func (reader) Read(req *plugin.ReadRequest) (*plugin.ReadResponse, error) {
	return &plugin.ReadResponse{Errors: httpvocab.Check(&req.Spec.Program)}, nil
}

func main() {
	os.Exit(sdk.Main(sdk.ReadOnly(reader{})))
}
