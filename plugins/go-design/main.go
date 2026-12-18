// Command go-design は設計語彙から E2E・要求テスト口（design.go）を生成するトランスパイラプラグイン。
package main

import (
	"os"

	"github.com/mew-ton/hozo/plugins/go-design/internal/godesign"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

func main() {
	os.Exit(sdk.Main(godesign.Handler{}))
}
