// Command go は Go の基底のプラグイン（plugins/go/spec/go.hozo）。トランスパイラ go を提供する: 語彙を知らなくても、仕様と設定だけから
// 決まるもの（型、op の形、実装を受け取る口、配線の本体、継ぎ目、New）をすべて出す。中身は internal/gobase。
package main

import (
	"os"

	"github.com/mew-ton/hozo/plugins/go/internal/gobase"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

func main() {
	os.Exit(sdk.Main(gobase.Handler{}))
}
