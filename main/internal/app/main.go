package app

import (
	"context"
	"fmt"
	"io"
	"strings"

	"github.com/mew-ton/hozo/main/internal/gen/hozo/cli/cli"
)

const exitUsageError = 64

// Main は CLI 引数を解釈してコマンドを実行し、終了コードを返す（GOCLI_REQ1）。
func Main(ctx context.Context, a *App, args []string, env func(string) string, stdout, stderr io.Writer) int {
	if message, renamed := Renamed(args); renamed {
		fmt.Fprintln(stderr, message)
		return exitUsageError
	}
	return cli.Main(ctx, a.Ops(), Presenter{}, args, env, stdout, stderr)
}

// Renamed は旧サブコマンド名（check / emit）が渡された場合に代替コマンドの案内文を返す。
func Renamed(args []string) (string, bool) {
	if len(args) == 0 {
		return "", false
	}
	var now []string
	switch args[0] {
	case "check":
		now = []string{"hozoc", "build", "--no-emit"}
	case "emit":
		now = []string{"hozoc", "build"}
	default:
		return "", false
	}
	now = append(now, args[1:]...)
	return fmt.Sprintf("hozoc: コマンド %s は、なくなった。代わりに、%s を使う（hozoc build は、検査して、書き出す。--no-emit を付ければ、検査だけ）", args[0], strings.Join(now, " ")), true
}
