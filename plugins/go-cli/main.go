// Command go-cli は、cli の語彙（語彙のプラグイン cli が配る。plugins/cli/spec/cli.hozo）を Go の CLI の骨組みにするプラグイン
// （plugins/go-cli/docs/plugin-go-cli.md）。標準入出力で JSON をやり取りする（plugins/language/docs/plugin-protocol.md「起動」）。
// 中身は internal/gocli。
package main

import (
	"os"

	"github.com/mew-ton/hozo/plugins/go-cli/internal/gocli"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

func main() {
	os.Exit(sdk.Main(gocli.Handler{}))
}
