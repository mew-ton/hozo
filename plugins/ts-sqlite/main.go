// Command ts-sqlite は、表の状態の SQLite の表に、Node.js から行を入れ、表を空にするコードを出す TypeScript のアドオン。
package main

import (
	"os"

	"github.com/mew-ton/hozo/plugins/language/go/sdk"
	"github.com/mew-ton/hozo/plugins/ts-sqlite/internal/tssql"
)

func main() {
	os.Exit(sdk.Main(tssql.Handler{}))
}
