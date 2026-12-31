// Command lean は、印 @lean.designProof を Lean で確かめるファイルを書き出すトランスパイラプラグイン。
package main

import (
	"os"

	"github.com/mew-ton/hozo/plugins/lean/internal/leanbase"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

func main() {
	os.Exit(sdk.Main(leanbase.Handler{}))
}
