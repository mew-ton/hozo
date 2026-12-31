// Command playwright-cli-driver は、playwright の一歩の中身を、コマンドラインの語彙から出す TypeScript のアドオン。
package main

import (
	"os"

	"github.com/mew-ton/hozo/plugins/language/go/sdk"
	"github.com/mew-ton/hozo/plugins/playwright-cli-driver/internal/pwcli"
)

func main() {
	os.Exit(sdk.Main(pwcli.Handler{}))
}
