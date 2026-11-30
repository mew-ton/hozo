// Command valid は、語彙 valid（plugins/valid/spec/valid.hozo）の、語彙のプラグイン（plugins/valid/docs/plugin-valid.md）: 仕様を受け取り、
// その語彙の、言語に依らない決まりの診断（VALID_REQ*）を返す。読み解きの中身は、公開のライブラリ plugins/valid/validvocab
// （valid の制約を読む、ほかのプラグインと、同じもの）。
package main

import (
	"os"

	"github.com/mew-ton/hozo/plugins/language/go/plugin"

	"github.com/mew-ton/hozo/plugins/language/go/sdk"
	"github.com/mew-ton/hozo/plugins/valid/validvocab"
)

// reader は、このプラグインの sdk.Reader。
type reader struct{}

// Read は、仕様の、すべての名前空間の scalar と model のフィールドに付いた制約を読み解いて、診断を返す
// （plugins/valid/docs/plugin-valid.md「対象」「診断」）。warning は、返さない。
func (reader) Read(req *plugin.ReadRequest) (*plugin.ReadResponse, error) {
	return &plugin.ReadResponse{Errors: validvocab.Check(&req.Spec.Program)}, nil
}

func main() {
	os.Exit(sdk.Main(sdk.ReadOnly(reader{})))
}
