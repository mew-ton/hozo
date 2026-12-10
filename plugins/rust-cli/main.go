// Command rust-cli は、cli の語彙（語彙のプラグイン cli が配る。plugins/cli/spec/cli.hozo）を Rust の CLI の骨組みにするプラグイン
// （plugins/rust-cli/spec/rust-cli.hozo）。トランスパイラ rust-cli を提供し、Rust の基底 rust に相乗りする。中身は internal/rustcli。
package main

import (
	"os"

	"github.com/mew-ton/hozo/plugins/language/go/sdk"
	"github.com/mew-ton/hozo/plugins/rust-cli/internal/rustcli"
)

func main() {
	os.Exit(sdk.Main(rustcli.Handler{}))
}
