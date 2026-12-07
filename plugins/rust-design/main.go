// Command rust-design は、設計の図の語彙（plugins/design/spec/prd.hozo「設計の図の語彙」）の要求から、要求ごとのテストの入れ物の口を、Rust で出す
// プラグイン（plugins/rust-design/spec/rust-design.hozo）。トランスパイラ rust-design を提供し、Rust の基底 rust に相乗りする。中身は internal/rustdesign。
package main

import (
	"os"

	"github.com/mew-ton/hozo/plugins/language/go/sdk"
	"github.com/mew-ton/hozo/plugins/rust-design/internal/rustdesign"
)

func main() {
	os.Exit(sdk.Main(rustdesign.Handler{}))
}
