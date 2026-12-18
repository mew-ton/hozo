// Command go-valid は、valid の語彙の制約を確かめる Go の関数を出すプラグイン。
// トランスパイラ go-valid を提供し、Go の基底 go に相乗りする。中身は internal/govalid。
package main

import (
	"os"

	"github.com/mew-ton/hozo/plugins/go-valid/internal/govalid"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

func main() {
	os.Exit(sdk.Main(govalid.Handler{}))
}
