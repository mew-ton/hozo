// Command go-http-server は語彙 http から Go の net/http ハンドラとテスト口を生成するトランスパイラプラグイン。
package main

import (
	"os"

	"github.com/mew-ton/hozo/plugins/go-http-server/internal/gohttp"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

func main() {
	os.Exit(sdk.Main(gohttp.Handler{}))
}
