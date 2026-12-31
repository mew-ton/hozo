// Command playwright は、業務フローから Playwright のテストを出す TypeScript のアドオン。
package main

import (
	"os"

	"github.com/mew-ton/hozo/plugins/language/go/sdk"
	"github.com/mew-ton/hozo/plugins/playwright/internal/pwgen"
)

func main() {
	os.Exit(sdk.Main(pwgen.Handler{}))
}
