// Command go-valid は語彙 valid の制約から Go の Validate メソッドを生成するトランスパイラプラグイン。
package main

import (
	"os"

	"github.com/mew-ton/hozo/plugins/go-valid/internal/govalid"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

func main() {
	os.Exit(sdk.Main(govalid.Handler{}))
}
