// Command rust-cli は語彙 cli から Rust の CLI 骨組み（rust_cli.rs）を生成するプラグイン。
package main

import (
	"os"

	"github.com/mew-ton/hozo/plugins/language/go/sdk"
	"github.com/mew-ton/hozo/plugins/rust-cli/internal/rustcli"
)

func main() {
	os.Exit(sdk.Main(rustcli.Handler{}))
}
