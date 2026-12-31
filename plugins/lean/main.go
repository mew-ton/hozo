// Command lean は、印 @lean.designProof を Lean で確かめるファイルを書き出すトランスパイラプラグイン。
package main

import (
	"os"

	"github.com/mew-ton/hozo/plugins/language/go/sdk"
	"github.com/mew-ton/hozo/plugins/lean/internal/leanbase"
)

func main() {
	os.Exit(sdk.Main(leanbase.Handler{}))
}
