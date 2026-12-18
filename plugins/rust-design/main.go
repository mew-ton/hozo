// Command rust-design は設計語彙から E2E・要求テスト口（rust_design.rs）を生成するプラグイン。
package main

import (
	"os"

	"github.com/mew-ton/hozo/plugins/language/go/sdk"
	"github.com/mew-ton/hozo/plugins/rust-design/internal/rustdesign"
)

func main() {
	os.Exit(sdk.Main(rustdesign.Handler{}))
}
