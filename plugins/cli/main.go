// Command cli は、語彙 cli（plugins/cli/spec/cli.hozo）の、語彙のプラグイン: 仕様を受け取り、その語彙の、言語に依らない使い方の決まりの
// 診断（CLI_REQ*。plugins/cli/spec/requirements.hozo）を返す。読み解きの中身は、公開のライブラリ plugins/cli/clivocab。
package main

import (
	"os"

	"github.com/mew-ton/hozo/plugins/language/go/plugin"

	"github.com/mew-ton/hozo/plugins/cli/clivocab"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// reader は、このプラグインの sdk.Reader。
type reader struct{}

// Read は、仕様の、すべての名前空間の、コマンドの op と、その入力の model を確かめて、診断を返す（plugins/cli/spec/requirements.hozo の
// 分類 hozo.cli.Requirement）。warning は、返さない。
func (reader) Read(req *plugin.ReadRequest) (*plugin.ReadResponse, error) {
	return &plugin.ReadResponse{Errors: clivocab.Check(&req.Spec.Program)}, nil
}

func main() {
	os.Exit(sdk.Main(sdk.ReadOnly(reader{})))
}
