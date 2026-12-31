// Command playwright-web-driver は、playwright の一歩の中身を、画面の語彙から出す TypeScript のアドオン。
package main

import (
	"os"

	"github.com/mew-ton/hozo/plugins/language/go/sdk"
	"github.com/mew-ton/hozo/plugins/playwright-web-driver/internal/pwweb"
)

func main() {
	os.Exit(sdk.Main(pwweb.Handler{}))
}
