// Command ts は TypeScript の基底トランスパイラプラグイン。
package main

import (
	"os"

	"github.com/mew-ton/hozo/plugins/language/go/sdk"
	"github.com/mew-ton/hozo/plugins/ts/internal/tsbase"
)

func main() {
	os.Exit(sdk.Main(tsbase.Handler{}))
}
