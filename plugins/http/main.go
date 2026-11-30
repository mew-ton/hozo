// Command http は、語彙 http（plugins/http/spec/http.hozo）の、語彙のプラグイン（plugins/http/docs/plugin-http.md）: 仕様を受け取り、
// その語彙の、言語に依らない決まりの診断（HTTP_REQ*）を返す。読み解きの中身は、公開のライブラリ plugins/http/httpvocab
// （http の語彙を、ある言語に出すトランスパイラと、同じもの）。
package main

import (
	"os"

	"github.com/mew-ton/hozo/plugins/language/go/plugin"

	"github.com/mew-ton/hozo/plugins/http/httpvocab"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// reader は、このプラグインの sdk.Reader。
type reader struct{}

// Read は、仕様の、すべての名前空間の経路を読み解いて、診断を返す（plugins/http/docs/plugin-http.md「対象」、plugins/http/docs/plugin-http.md「診断」）。warning は、返さない。
func (reader) Read(req *plugin.ReadRequest) (*plugin.ReadResponse, error) {
	return &plugin.ReadResponse{Errors: httpvocab.Check(&req.Spec.Program)}, nil
}

func main() {
	os.Exit(sdk.Main(sdk.ReadOnly(reader{})))
}
