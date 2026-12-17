// Command hozoc-old は、今の実装の hozoc（作り直しの間の名前。決定 REPO_ADR139）: Hozo の仕様を検査し、各言語のコードに展開する CLI（main/spec/cli.hozo）。
//
// 骨組みは main/spec/cli.hozo から生成したもの（spec/requirements.hozo「自己展開」の 3）: ユースケースの名前空間 hozo.compiler と、コマンドの行の
// 名前空間 hozo.cli の、型と op の形と配線 main/internal/gen/hozo/compiler、main/internal/gen/hozo/cli（基底 go と go-valid。plugins/go/spec/go.hozo、
// plugins/go-valid/spec/go-valid.hozo）と、go-cli が出した main/internal/gen/hozo/cli/cli（plugins/go-cli/spec/go-cli.hozo の Requirement.GOCLI_REQ1）。ここは、main/internal/app の Main を呼ぶだけ: main/internal/app の葉の op と
// 状態の単位の実装を compiler.New に渡したもの（app.App の Ops）を、表示（cli.Presenter）と一緒に cli.Main に渡す
// （main/internal/app（パッケージ app の説明））。古い名前のコマンド（check、emit）には、新しい書き方を示す。
// 骨組みを変えるときは main/spec/cli.hozo を変えて `make generate`。
//
// プロセスの環境を読むのはここだけ: 環境変数は os.Getenv を app.Main（から cli.Main）に渡し（main/spec/cli.hozo の @cli.env のフィールドに入る）、
// ホームディレクトリ（プラグインの探索の <ホーム>/.hozo/plugins。plugins/language/spec/plugin-protocol.hozo「探索」）は app.App に渡す。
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
