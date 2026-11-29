// Command go-sqlite は、db の語彙（plugins/db/spec/db.hozo）の付いた状態を、SQLite の表と、
// その上の読み書きにするプラグイン（plugins/go-sqlite/spec/go-sqlite.hozo）。トランスパイラ go-sqlite を提供する: Go の基底 go に相乗りし、
// 基底の状態の単位（<状態>State）を満たす型と、@db.transaction の継ぎ目の実装を db.go に出す。中身は internal/gosqlite。
package main

import (
	"os"

	"github.com/mew-ton/hozo/plugins/go-sqlite/internal/gosqlite"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

func main() {
	os.Exit(sdk.Main(gosqlite.Handler{}))
}
