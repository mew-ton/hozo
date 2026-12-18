// Command rust-valid は語彙 valid の制約から Rust の検証コード（rust_valid.rs）を生成するプラグイン。
package main

import (
	"os"

	"github.com/mew-ton/hozo/plugins/language/go/sdk"
	"github.com/mew-ton/hozo/plugins/rust-valid/internal/rustvalid"
)

func main() {
	os.Exit(sdk.Main(rustvalid.Handler{}))
}
