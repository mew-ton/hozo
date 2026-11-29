// Command go-design は、設計の図の語彙（plugins/design/spec/prd.hozo「設計の図の語彙」）から、テストを受け取る口を出すプラグイン
// （plugins/go-design/docs/plugin-go-design.md）。トランスパイラ go-design を提供し、Go の基底 go に相乗りする。中身は internal/godesign。
package main

import (
	"os"

	"github.com/mew-ton/hozo/plugins/go-design/internal/godesign"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

func main() {
	os.Exit(sdk.Main(godesign.Handler{}))
}
