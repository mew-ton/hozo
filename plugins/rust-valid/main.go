// Command rust-valid は、valid の語彙（plugins/valid/spec/valid.hozo）の制約を確かめる Rust のコードを出すプラグイン
// （plugins/rust-valid/spec/rust-valid.hozo）。トランスパイラ rust-valid を提供し、Rust の基底 rust に相乗りする。中身は internal/rustvalid。
package main

import (
	"os"

	"github.com/mew-ton/hozo/plugins/language/go/sdk"
	"github.com/mew-ton/hozo/plugins/rust-valid/internal/rustvalid"
)

func main() {
	os.Exit(sdk.Main(rustvalid.Handler{}))
}
