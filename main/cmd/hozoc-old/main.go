// Command hozoc-old は Go 版 hozoc の CLI エントリポイント。
// プロセス環境（os.Getenv / os.UserHomeDir）の読み取りはこの入口のみに限定する。
package main

import (
	"context"
	"os"

	"github.com/mew-ton/hozo/main/internal/app"
)

func main() {
	home, _ := os.UserHomeDir() // 分からなければ空（ホームのプラグインは探さない）
	a := &app.App{Stderr: os.Stderr, Home: home}
	os.Exit(app.Main(context.Background(), a, os.Args[1:], os.Getenv, os.Stdout, os.Stderr))
}
