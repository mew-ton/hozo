// Command rust は Rust の基底のプラグイン（plugins/rust/spec/rust.hozo）。トランスパイラ rust を提供する: 語彙を知らなくても、仕様と設定だけから
// 決まるもの（型、op の形、実装を受け取る口、配線の本体、Impl）を出す。中身は internal/rustbase。
package main

import (
	"os"

	"github.com/mew-ton/hozo/plugins/language/go/sdk"
	"github.com/mew-ton/hozo/plugins/rust/internal/rustbase"
)

func main() {
	os.Exit(sdk.Main(rustbase.Handler{}))
}
