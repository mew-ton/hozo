// Command go-http は、http の語彙の付いた op を net/http のハンドラにするプラグイン。
// トランスパイラ go-http を提供し、Go の基底 go と、検証の go-valid に相乗りする。中身は internal/gohttp。
package main

import (
	"os"

	"github.com/mew-ton/hozo/plugins/go-http/internal/gohttp"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

func main() {
	os.Exit(sdk.Main(gohttp.Handler{}))
}
