// Command go-sqlite は語彙 db から SQLite スキーマ・状態単位実装・トランザクション継ぎ目（db.go）を生成するプラグイン。
package main

import (
	"os"

	"github.com/mew-ton/hozo/plugins/go-sqlite/internal/gosqlite"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

func main() {
	os.Exit(sdk.Main(gosqlite.Handler{}))
}
