// Command db は、語彙 db（plugins/db/spec/db.hozo）の、語彙のプラグイン（plugins/db/spec/requirements.hozo）: 仕様を受け取り、
// その語彙の、言語にも保存先にも依らない決まりの診断（DB_REQ*）を返す。読み解きの中身は、公開のライブラリ plugins/db/dbvocab
// （db の語彙を出すプラグイン go-sqlite と、同じもの）。
package main

import (
	"os"

	"github.com/mew-ton/hozo/plugins/language/go/plugin"

	"github.com/mew-ton/hozo/plugins/db/dbvocab"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// reader は、このプラグインの sdk.Reader。
type reader struct{}

// Read は、仕様の、すべての名前空間の、表の状態と、db のデコレータを付けた read と効果を読み解いて、診断を返す
// （plugins/db/spec/requirements.hozo）。warning は、返さない。
func (reader) Read(req *plugin.ReadRequest) (*plugin.ReadResponse, error) {
	return &plugin.ReadResponse{Errors: dbvocab.Check(&req.Spec.Program)}, nil
}

func main() {
	os.Exit(sdk.Main(sdk.ReadOnly(reader{})))
}
