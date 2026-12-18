// Command rust は Rust の基底トランスパイラプラグイン。
package main

import (
	"os"

	"github.com/mew-ton/hozo/plugins/language/go/sdk"
	"github.com/mew-ton/hozo/plugins/rust/internal/rustbase"
)

func main() {
	os.Exit(sdk.Main(rustbase.Handler{}))
}
