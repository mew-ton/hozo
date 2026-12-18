// Command go は Go の基底トランスパイラプラグイン。
package main

import (
	"os"

	"github.com/mew-ton/hozo/plugins/go/internal/gobase"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

func main() {
	os.Exit(sdk.Main(gobase.Handler{}))
}
