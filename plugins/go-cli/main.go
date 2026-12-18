// Command go-cli は語彙 cli から Go の CLI 骨組みを生成するトランスパイラプラグイン。
package main

import (
	"os"

	"github.com/mew-ton/hozo/plugins/go-cli/internal/gocli"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

func main() {
	os.Exit(sdk.Main(gocli.Handler{}))
}
