// Command playwright-http-driver は、playwright の一歩の中身を、HTTP の語彙から出す TypeScript のアドオン。
package main

import (
	"os"

	"github.com/mew-ton/hozo/plugins/language/go/sdk"
	"github.com/mew-ton/hozo/plugins/playwright-http-driver/internal/pwhttp"
)

func main() {
	os.Exit(sdk.Main(pwhttp.Handler{}))
}
