# Go のパッケージ

## この文書が決めること

リポジトリのディレクトリと、Go のモジュールとパッケージの切り方、各パッケージの責務と主な API、依存の向き。リポジトリの構成の持ち主はこの文書。

## ディレクトリ

```
hozo.toml              リポジトリ全体の決定の記録を読むプロジェクト（単位は、ない。spec/decisions/README.md）
spec/decisions/        リポジトリ全体の決定の記録と、決定の置き場と番号の決まり（README.md）、振り直す前の番号との対応（renumbered.md）
<持ち主>/spec/decisions/  持ち主ごとの決定の記録（main/、plugins/<名前>/、ide/、editors/vscode/ の下。fs のほかの、どのプラグインにもある）。仕様を持たない持ち主には、読むためのプロジェクト hozo.toml も
ide/                   まだ作っていない IDE の設計: 文書（docs/）と、決定の記録（spec/decisions/。読むためのプロジェクト hozo.toml）
Makefile               build / generate（「自己生成の手順」）/ vet / test / tidy。モジュールごとに回す（「モジュール」）
main/                  hozoc 本体。Go のモジュール github.com/mew-ton/hozo/main で、Hozo のプロジェクト（main/hozo.toml）
main/hozo.toml         hozoc 自身の設定（main/docs/cli.md）
main/spec/             hozoc 自身の仕様（cli.hozo。main/docs/cli.md）と、設計だけのファイル、本体の決定の記録（decisions/。spec/decisions/README.md）
main/hozotest/         プラグインの統合テストの補助（外へ出す。本体が外へ出す、ただ一つのパッケージ）: 小さなプロジェクトを解析して、hozoc がプラグインに渡すのと同じ入力を返す
main/tests/            本体のテスト（パッケージ tests。テストのファイルだけ。docs/testing.md「テストの置き場」）。rules/ と corpus/ は、その入力
main/tests/corpus/view/plugins/view-dump/   テスト用のプラグイン（main パッケージ。docs/testing.md「コーパス」）
main/cmd/hozoc/             CLI の main。app.App の Ops()（実装を compiler.New に渡したもの）と app.Presenter を、生成した cli.Main に渡すだけ
main/internal/source/       ファイルと位置
main/internal/diag/         診断
main/internal/syntax/       字句・構文解析（token/、ast/ は字句と構文木）
main/internal/sema/         解決、型、正規化
main/internal/check/        検査
main/internal/config/       hozo.toml
main/internal/vocab/        プラグインの語彙の読み込み
main/internal/vocab/vocabtest/  テストの補助: 語彙のプラグインの語彙（http、db、valid）を、プラグインを起動せずに読む
main/internal/plugin/       プラグインの探索と起動（WASM の実行環境）
main/internal/wasmbuild/    このリポジトリのプラグインを WASM にビルドする（テストが使う。docs/testing.md「プラグインの WASM」）
main/internal/testmap/      テストの対応表の形の確かめと、実行された行との突き合わせ
main/internal/fakeplugin/   テストのための、にせもののプラグイン（cmd/fakeplugin が中身。WASM にビルドして使う。SDK を通さずに、決まった応答を返す。docs/testing.md「環境からの独立」）
main/internal/project/      一度の解析のすべて
main/internal/app/          hozoc の葉の op と状態の単位の実装と表示
main/internal/lsp/          言語サーバー（jsonrpc/ は JSON-RPC、protocol/ は LSP の型のうち使うもの）
main/internal/gen/hozo/compiler/    main/spec/cli.hozo からの生成物（名前空間 hozo.compiler: ユースケース）: 入口のパッケージ（go）。inner/ は内側のパッケージ（go）、types/ は型のパッケージ（go）、compilertest/ はテストのパッケージ（go）
main/internal/gen/hozo/cli/         main/spec/cli.hozo からの生成物（名前空間 hozo.cli: コマンドの行）: 入口のパッケージ（go）。inner/ は内側のパッケージ（go）、types/ は型のパッケージ（go と go-valid）、clitest/ はテストのパッケージ（go）、cli/ は go-cli の出力
main/internal/gen/hozo/lsp/server/  main/spec/lsp.hozo からの生成物（名前空間 hozo.lsp.server: 言語サーバー自身の要求）: servertest/ は、要求ごとの、テストの入れ物の口（go-design）
main/internal/tools/        生成の道具: tmgrammar/（go generate。editors/vscode/syntaxes/ の TextMate の文法を作る）
plugins/language/      語彙のプラグイン language: 口の形の仕様（spec/: 言語の基底への約束 language.hozo、IR の ir.hozo、プラグインとのやり取りの plugin.hozo）を配る。本体（main と WASM）は、持たない。
                       それ自体が一つの Hozo のプロジェクト（hozo.toml）で、自分の仕様から、Go の型を出す。go/ の下は、Go のパッケージ（どれも、外へ出す）:
                       go/ir/（IR の型。types.go は生成物、ほかは手書きの補助）、go/plugin/（やり取りの型と口。すべて生成物）、go/sdk/（Go でプラグインを書くための、手書きの層: Handler、Run。
                       testdata/ に、SDK のテストが読む表）、go/languagevocab/（言語の基底への約束の読み解き: union が JSON から読めるかと、アームの見分け方）
plugins/go/golang/     Go の基底の形の規則: 置き場、名前、型、op の形（外へ出す）
plugins/go/runtime/    生成した Go のコードが import する型（外へ出す）
plugins/go-valid/govalid/    go-valid の形の規則: どの型が Validate を持つか（外へ出す）
plugins/http/httpvocab/      語彙 http の、言語に依らない読み解き: 経路、通信に出る union、使い方の検査（外へ出す）
plugins/valid/validvocab/    語彙 valid の、言語に依らない読み解き: 制約、使い方の検査、値一つが制約に合うか（外へ出す）
plugins/db/dbvocab/          語彙 db の、言語にも保存先にも依らない読み解き: 表の状態、列、read と効果、使い方の検査（外へ出す）
plugins/<name>/        プラグイン。一つのディレクトリが、一つの WASM（main パッケージをビルドした plugin.wasm。リポジトリには入れない）と hozo-plugin.toml（提供するトランスパイラの一覧を持つ）
plugins/go/            Go の基底のプラグイン（main。中身は internal/gobase/）。go-http と同じく、それ自体が一つの Hozo のプロジェクト（hozo.toml と spec/go.hozo: go 自身の要求）で、internal/spec/ はその生成物（テストのパッケージ gobasetest の、要求のテストの入れ物の口）
plugins/go-valid/      go-valid プラグイン（main。中身は internal/govalid/）。go-http と同じく、それ自体が一つの Hozo のプロジェクト（spec/go-valid.hozo: go-valid 自身の要求）で、internal/spec/ はその生成物
plugins/go-sqlite/     go-sqlite プラグイン（main。中身は internal/gosqlite/）。go-http と同じく、それ自体が一つの Hozo のプロジェクト（spec/go-sqlite.hozo: go-sqlite 自身の要求）で、internal/spec/ はその生成物
plugins/go-http/       go-http プラグイン（main。中身は internal/gohttp/）。それ自体が一つの Hozo のプロジェクト（hozo.toml と spec/go-http.hozo: go-http 自身の要求。spec/runtime.hozo は補助の設計）で、internal/spec/ はその生成物（テストのパッケージ gohttptest の、要求のテストの入れ物の口）
plugins/http/          語彙のプラグイン http（main。中身は、公開のライブラリ plugins/http/httpvocab）と、それが配る語彙のファイル spec/http.hozo（語彙 http の宣言と解説、実装するトランスパイラが満たす約束。`main/docs/vocab.md`「語彙のプラグインが配る語彙」）
plugins/valid/         語彙のプラグイン valid（main。中身は、公開のライブラリ plugins/valid/validvocab）と、それが配る語彙のファイル spec/valid.hozo（語彙 valid の宣言と解説、実装するトランスパイラが満たす約束。`main/docs/vocab.md`「語彙のプラグインが配る語彙」）
plugins/db/            語彙のプラグイン db（main。中身は、公開のライブラリ plugins/db/dbvocab）と、それが配る語彙のファイル spec/db.hozo（語彙 db の宣言と解説、実装するトランスパイラが満たす約束。`main/docs/vocab.md`「語彙のプラグインが配る語彙」）
plugins/design/        語彙のプラグイン design: 語彙 prd（設計の図の語彙）のファイル spec/prd.hozo と、語彙 adr（決定の記録の語彙）のファイル spec/adr.hozo を配る。本体（main と WASM）は、持たない
plugins/browser/       語彙のプラグイン browser: 語彙 browser のファイル spec/browser.hozo を配る。本体は、持たない
plugins/fs/            語彙のプラグイン fs: 語彙 fs のファイル spec/fs.hozo を配る。本体は、持たない
plugins/go-cli/        go-cli プラグイン（main。中身は internal/gocli/）と、その語彙 cli.hozo。go-http と同じく、それ自体が一つの Hozo のプロジェクト（hozo.toml と spec/go-cli.hozo: go-cli 自身の要求）で、internal/spec/ はその生成物（テストのパッケージ goclitest の、要求のテストの入れ物の口）
plugins/go-design/     go-design プラグイン（main。中身は internal/godesign/）。go-http と同じく、それ自体が一つの Hozo のプロジェクト（hozo.toml と spec/go-design.hozo: go-design 自身の要求）で、internal/spec/ はその生成物（テストのパッケージ godesigntest の、要求のテストの入れ物の口。作るのは、go-design 自身）
plugins/language/schema/     IR の JSON スキーマ（go generate の置き場のパッケージ schema。作る道具は plugins/language/internal/tools/irschema/）
editors/vscode/        VS Code 拡張（syntaxes/ は TextMate の文法。Go のパッケージではない）
tools/selfgen/         自己生成の道具（make generate。自分の Go のモジュール）
tools/secretlint/      CI の秘密の検出（SecretLint）の、版を固めた package.json と、設定（docs/testing.md「CI」）
tests/                 リポジトリ全体の決まりを確かめるテストと、本体と、全部のプラグインを通すテスト（サンプル。パッケージ tests。テストのファイルだけ。自分の Go のモジュール。docs/testing.md「テストの置き場」）
tests/samples/<名前>/  サンプル（仕様と、手で書いた完成したコードの組。tests/samples/README.md）。自分の go.mod を持つ、このリポジトリの外のモジュール（module は example.com/...）
                       サンプルが自分で持つプラグイン（tests/samples/<名前>/plugins/<name>/。マニフェスト、語彙、main）も、サンプルのモジュールの中
docs/                  設計文書のうち、どれか一つの持ち物でないもの。ほかは、持ち主の docs/（main/docs/、plugins/<name>/docs/、editors/vscode/docs/。docs/README.md「文書の置き場」）
```

- **仕様を持つ Hozo のプロジェクト（`main` と、トランスパイラのプラグイン）は、仕様を、そのプロジェクトの `spec/` の下に置く**（決定 repo/D117）。その `hozo.toml` の `sources` は、`spec/**/*.hozo` 一つ。決定の記録は、持ち主ごとのプロジェクトの `spec/decisions/`（`spec/decisions/README.md`「持ち主と置き場」）。仕様を持たない持ち主（リポジトリのルート、`ide/`、`editors/vscode/`、語彙のプラグイン http、db、valid、design、browser）には、決定を読むだけのプロジェクト（単位のない `hozo.toml`。`sources` は `spec/decisions/**/*.hozo`）がある。語彙のプラグイン language のプロジェクトは、単位を持つが、仕様のファイルを語彙として読むので、`sources` が読むのは、決定だけ（`plugins/language/hozo.toml`）。トランスパイラを提供するプラグインの語彙のファイル（マニフェストの `vocabulary` が名指しする。`plugins/go-cli/cli.hozo`）は、そのプラグインのプロジェクトの仕様ではないので、`spec/` の外に置く。語彙のプラグイン（プロジェクトがあっても、決定を読むためだけのもので、語彙のファイルは、`sources` では読まない）の語彙のファイルは、`spec/` に置く（`plugins/http/spec/http.hozo` など）。

この節の細部は、決定 main/D263、main/D271、repo/D117 が決めた。

## モジュール

リポジトリのルートは、Go のモジュールではない（`go.mod` を持たない）。Go のモジュールは、下の表の、それぞれのディレクトリ（決定 repo/D121）。`go build ./...` などは、モジュールのディレクトリで走らせる。全部を回すのは `make build` / `make vet` / `make test`（`Makefile` の `MODULES`。全部が並んでいることを `tests/deps_test.go` が確かめる）。

| ディレクトリ | module | 中身 |
|---|---|---|
| `main` | `github.com/mew-ton/hozo/main` | hozoc 本体と、そのテスト |
| `plugins/<名前>`（Go の実装を持つプラグインごと） | `github.com/mew-ton/hozo/plugins/<名前>` | プラグイン一つ。`browser`、`design`、`fs` は、Go のコードがないので、モジュールではない |
| `plugins/go/runtime` | `github.com/mew-ton/hozo/plugins/go/runtime` | 生成した Go のコードが使うライブラリ。プラグイン `go` の持ち物だが、モジュールは別（下） |
| `tests` | `github.com/mew-ton/hozo/tests` | リポジトリ全体の決まりを確かめるテストと、本体と、全部のプラグインを通すテスト |
| `tools/selfgen` | `github.com/mew-ton/hozo/tools/selfgen` | 自己生成の道具 |

- **モジュールが、リポジトリの別のモジュールを使うときは、自分の `go.mod` に、`require`（版は `v0.0.0`）と、相対パスの `replace` を書く。** `replace` は、間接に使うモジュールの分も要る（Go は、依存先の `replace` を読まない）。`require` と `replace` が合っていることは `tests/deps_test.go` が確かめる。足りない行は `make tidy` が教える。
- **`go.work` は、置かない**（`.gitignore` に入れてある。`Makefile` は `GOWORK=off` で走る）。`go.work` があると、`require` に書いていないモジュールも見えて、ビルドが通る: モジュールが、自分の `go.mod` だけでビルドできることを、ふだんのビルドが隠す。
- **プラグインのモジュールが `require` してよいのは、マニフェストの `requires` に書いたプラグインと、`plugins/language` と、`plugins/go/runtime` と、テストの補助のための、本体（`main`）**（「依存の向き」の、プラグインの規則と同じ線引き）。Go のビルドが、`require` にないモジュールの import を止める。
- **`plugins/go/runtime` が、プラグイン `go` と別のモジュールである理由**: 使うのは、生成した Go のコード（利用者のアプリと、`plugins/language` の生成した型）で、依存は標準ライブラリだけ。`go` のモジュールの中にあると、`language` と `go` のモジュールが互いを `require` し、利用者のアプリの依存に、トランスパイラの全部が現れる。
- **`replace` は、このリポジトリの中でだけ効く**。外の利用者がモジュールを取るには、モジュールごとの版のタグが要る（`docs/open.md` の「モジュールの版」の行）。

## 依存の向き

Go のパッケージ（リポジトリのルートからの相対パス）ごとの、このリポジトリの中で import しているパッケージ（テストでないファイル）。この表が持ち主で、実際の import と同じであることを `tests/deps_test.go` が確かめる。import を足すときは、足してよい向きかを下の規則で確かめてから、この表にも足す。

| パッケージ | import する |
|---|---|
| `main/cmd/hozoc` | `main/internal/app` |
| `main/internal/app` | `main/internal/config`、`main/internal/diag`、`main/internal/gen/hozo/cli`、`main/internal/gen/hozo/cli/cli`、`main/internal/gen/hozo/compiler`、`main/internal/lsp`、`main/internal/plugin`、`main/internal/project`、`main/internal/source`、`main/internal/testmap`、`plugins/language/go/ir`、`plugins/language/go/plugin` |
| `main/internal/lsp` | `main/internal/diag`、`main/internal/lsp/jsonrpc`、`main/internal/lsp/protocol`、`main/internal/project`、`main/internal/sema`、`main/internal/source`、`main/internal/syntax`、`main/internal/syntax/ast`、`main/internal/vocab`、`plugins/language/go/ir` |
| `main/internal/lsp/jsonrpc` | — |
| `main/internal/lsp/protocol` | — |
| `main/internal/project` | `main/internal/check`、`main/internal/config`、`main/internal/diag`、`main/internal/plugin`、`main/internal/sema`、`main/internal/source`、`main/internal/syntax`、`main/internal/syntax/ast`、`main/internal/vocab`、`plugins/language/go/ir`、`plugins/language/go/plugin`、`plugins/language/go/sdk` |
| `main/internal/plugin` | `main/internal/config`、`main/internal/diag`、`plugins/language/go/ir`、`plugins/language/go/plugin` |
| `main/internal/testmap` | `plugins/language/go/plugin`、`plugins/language/go/sdk` |
| `main/internal/fakeplugin` | `main/internal/plugin`、`main/internal/wasmbuild` |
| `main/internal/wasmbuild` | `main/internal/plugin` |
| `main/internal/fakeplugin/cmd/fakeplugin` | — |
| `main/internal/check` | `main/internal/config`、`main/internal/diag`、`main/internal/source`、`plugins/language/go/ir` |
| `main/internal/sema` | `main/internal/diag`、`main/internal/source`、`main/internal/syntax/ast`、`main/internal/syntax/token`、`plugins/language/go/ir` |
| `main/internal/syntax` | `main/internal/diag`、`main/internal/source`、`main/internal/syntax/ast`、`main/internal/syntax/token` |
| `main/internal/syntax/ast` | `main/internal/source` |
| `main/internal/syntax/token` | `main/internal/source` |
| `main/internal/config` | `main/internal/diag` |
| `main/internal/diag` | `main/internal/source` |
| `main/internal/source` | — |
| `main/internal/vocab` | — |
| `main/internal/vocab/vocabtest` | `main/internal/vocab`、`plugins/language/go/ir` |
| `main/internal/gen/hozo/compiler` | `main/internal/gen/hozo/compiler/inner` |
| `main/internal/gen/hozo/compiler/inner` | `main/internal/gen/hozo/compiler/types`、`plugins/go/runtime` |
| `main/internal/gen/hozo/compiler/types` | `plugins/go/runtime` |
| `main/internal/gen/hozo/compiler/compilertest` | `main/internal/gen/hozo/compiler`、`plugins/go/runtime` |
| `main/internal/gen/hozo/cli` | `main/internal/gen/hozo/cli/inner`、`main/internal/gen/hozo/compiler/types` |
| `main/internal/gen/hozo/cli/inner` | `main/internal/gen/hozo/cli/types`、`main/internal/gen/hozo/compiler/types` |
| `main/internal/gen/hozo/cli/types` | `main/internal/gen/hozo/compiler/types`、`plugins/go/runtime` |
| `main/internal/gen/hozo/cli/clitest` | `main/internal/gen/hozo/cli`、`main/internal/gen/hozo/compiler`、`main/internal/gen/hozo/compiler/compilertest` |
| `main/internal/gen/hozo/cli/cli` | `main/internal/gen/hozo/cli`、`main/internal/gen/hozo/compiler/types`、`plugins/go/runtime` |
| `main/internal/gen/hozo/lsp/server` | — |
| `main/internal/gen/hozo/lsp/server/servertest` | — |
| `plugins/language/internal/tools/irschema` | `plugins/go/runtime`、`plugins/language/go/ir`、`plugins/language/go/plugin` |
| `main/internal/tools/tmgrammar` | `main/internal/syntax/token` |
| `tools/selfgen` | — |
| `plugins/language/go/ir` | `plugins/go/runtime` |
| `plugins/language/go/sdk` | `plugins/language/go/ir`、`plugins/language/go/plugin` |
| `plugins/language/go/plugin/types` | `plugins/go/runtime`、`plugins/language/go/ir` |
| `plugins/language/go/plugin/plugintest` | `plugins/go/runtime`、`plugins/language/go/plugin` |
| `plugins/go/golang` | `plugins/language/go/ir`、`plugins/language/go/plugin` |
| `plugins/go-valid/govalid` | `plugins/language/go/ir`、`plugins/valid/validvocab` |
| `plugins/http/httpvocab` | `plugins/language/go/ir`、`plugins/language/go/languagevocab`、`plugins/language/go/plugin`、`plugins/valid/validvocab` |
| `plugins/language/go/languagevocab` | `plugins/language/go/ir` |
| `plugins/valid/validvocab` | `plugins/go/runtime`、`plugins/language/go/ir`、`plugins/language/go/plugin`、`plugins/language/go/sdk` |
| `plugins/db/dbvocab` | `plugins/language/go/ir`、`plugins/language/go/plugin`、`plugins/language/go/sdk` |
| `plugins/go/runtime` | — |
| `plugins/go` | `plugins/go/internal/gobase`、`plugins/language/go/sdk` |
| `plugins/go/internal/gobase` | `plugins/go/golang`、`plugins/language/go/ir`、`plugins/language/go/languagevocab`、`plugins/language/go/plugin`、`plugins/language/go/sdk` |
| `plugins/go/internal/spec` | — |
| `plugins/go/internal/spec/gobasetest` | — |
| `plugins/go-valid` | `plugins/go-valid/internal/govalid`、`plugins/language/go/sdk` |
| `plugins/go-valid/internal/govalid` | `plugins/go-valid/govalid`、`plugins/go/golang`、`plugins/language/go/ir`、`plugins/language/go/plugin`、`plugins/language/go/sdk`、`plugins/valid/validvocab` |
| `plugins/go-valid/internal/spec` | — |
| `plugins/go-valid/internal/spec/govalidtest` | — |
| `plugins/go-sqlite` | `plugins/go-sqlite/internal/gosqlite`、`plugins/language/go/sdk` |
| `plugins/go-sqlite/internal/gosqlite` | `plugins/db/dbvocab`、`plugins/go/golang`、`plugins/language/go/ir`、`plugins/language/go/plugin`、`plugins/language/go/sdk` |
| `plugins/go-sqlite/internal/spec` | — |
| `plugins/go-sqlite/internal/spec/gosqlitetest` | — |
| `plugins/go-http` | `plugins/go-http/internal/gohttp`、`plugins/language/go/sdk` |
| `plugins/go-http/internal/gohttp` | `plugins/go-valid/govalid`、`plugins/go/golang`、`plugins/http/httpvocab`、`plugins/language/go/ir`、`plugins/language/go/plugin`、`plugins/language/go/sdk` |
| `plugins/go-http/internal/spec` | — |
| `plugins/go-http/internal/spec/gohttptest` | — |
| `plugins/http` | `plugins/http/httpvocab`、`plugins/language/go/plugin`、`plugins/language/go/sdk` |
| `plugins/valid` | `plugins/language/go/plugin`、`plugins/language/go/sdk`、`plugins/valid/validvocab` |
| `plugins/db` | `plugins/db/dbvocab`、`plugins/language/go/plugin`、`plugins/language/go/sdk` |
| `plugins/go-cli` | `plugins/go-cli/internal/gocli`、`plugins/language/go/sdk` |
| `plugins/go-cli/internal/gocli` | `plugins/go-valid/govalid`、`plugins/go/golang`、`plugins/language/go/ir`、`plugins/language/go/plugin`、`plugins/language/go/sdk`、`plugins/valid/validvocab` |
| `plugins/go-cli/internal/spec` | — |
| `plugins/go-cli/internal/spec/goclitest` | — |
| `plugins/go-design` | `plugins/go-design/internal/godesign`、`plugins/language/go/sdk` |
| `plugins/go-design/internal/godesign` | `plugins/go/golang`、`plugins/language/go/ir`、`plugins/language/go/plugin`、`plugins/language/go/sdk` |
| `plugins/go-design/internal/spec` | — |
| `plugins/go-design/internal/spec/godesigntest` | — |
| `main/tests/corpus/view/plugins/view-dump` | `plugins/language/go/ir`、`plugins/language/go/plugin`、`plugins/language/go/sdk` |
| `plugins/language/schema` | — |
| `main/tests` | — |
| `main/hozotest` | `main/internal/app`、`main/internal/config`、`main/internal/diag`、`main/internal/fakeplugin`、`main/internal/plugin`、`main/internal/project`、`plugins/language/go/ir` |
| `tests` | — |
| `plugins/language/go/plugin` | `plugins/language/go/plugin/types` |

- **本体の中（`main/internal/`）は、`main/` の下からだけ使う。** Go が確かめる（`internal` の仕組み）。例外は、ない（外へ出す `main/hozotest` は、`main/` の下）: リポジトリのルートの `tests` は、別のモジュールで、本体を使うときは、`hozoc` の実行ファイルを通し、段取りだけを `main/hozotest` から得る（`docs/testing.md`「テストの置き場」）。
- **プラグインが外へ出すパッケージは、`plugins/<名前>/` の下の、`internal/` の外に置いたもの**（決定 repo/D120）。`internal/` の下は、Go が、外から見えなくする。今、外へ出しているのは、上の「ディレクトリ」が「外へ出す」と書いたパッケージ: `plugins/language/go/` の下（`ir`、`plugin`、`sdk`、`languagevocab`）、`plugins/go/golang`、`plugins/go/runtime`、`plugins/go-valid/govalid`、`plugins/http/httpvocab`、`plugins/valid/validvocab`、`plugins/db/dbvocab`。
- **プラグインが、別のプラグインの、外へ出したパッケージを import してよいのは、マニフェストの `requires` に、そのプラグインを書いたとき**。相乗りが基底やほかの相乗りの形を知るのは、これを通してだけ（`plugins/language/docs/plugin-protocol.md`「相乗りが基底の形を知る方法」）。`requires` に書かずに見てよいのは、二つ: `plugins/language/go/` の下（`language` は、口の持ち主）と、`plugins/go/runtime`（基底 `go` が出した Go のコードが使うライブラリ）。テスト用のプラグインも同じ。今の例外（`requires` に書かずに見ている所）は、`docs/open.md` の「依存の向き」の行。
- **プラグインも、プラグインが外へ出すパッケージも、本体（`main/`）を import しない。例外は、一つ: テストのファイルは、テストの補助 `main/hozotest` を import してよい**（決定 repo/D122。`docs/testing.md`「プラグインの統合テスト」）。そのために、プラグインの `go.mod` は、本体を `require` する（プラグインのビルドには、入らない）。`plugins/language` と `plugins/go/runtime` は、できない: 本体が、この二つを `require` するので、輪になる。
- **hozoc 本体（`main/cmd/hozoc` と `main/internal/` のパッケージ。生成物 `main/internal/gen/` を除く）は、特定の言語の出力のコードを持たない。** `plugins/` の下で、本体が import してよいのは、`plugins/language/go/` の下（口の形と、その Go の型）だけ: `plugins/go/golang`、`plugins/go-valid/govalid` など、ほかは import しない（言語を知るのはプラグインだけ。`plugins/language/docs/plugin-protocol.md`「この文書が決めること」）。語彙ごとの決まりも、持たない: `plugins/http/httpvocab`、`plugins/valid/validvocab` を import しない（語彙の決まりを知るのは、語彙のプラグインと、その語彙を出すトランスパイラだけ。同「語彙のプラグイン」）。`plugins/go/runtime` を import するのは、生成物だけ。
- 解析（`main/internal/project`）は、プラグインの `emit` を起動しない。応答のファイルを集めて書き出すのは `main/internal/app`。言語サーバーは `main/internal/project` までで、プラグインの起動（`emit`）を行わない。
- `main/internal/sema` は設定（`main/internal/config`）に依存しない。設定に関わる検査は `main/internal/config`、`main/internal/check`、`main/internal/project` が行う（「`main/internal/config`」）。
- `tools/selfgen` は、自分のモジュールで、このリポジトリのどのモジュールも `require` しない（生成物が壊れていても動くため。「自己生成の手順」）。
- 外部のモジュールは、二つ: `github.com/BurntSushi/toml`（`main/internal/config` と `main/internal/plugin` が使う）と、WASM の実行環境 `github.com/tetratelabs/wazero`（`main/internal/plugin` だけが使う。それが要る `golang.org/x/sys` が、間接に入る。`plugins/language/docs/plugin-protocol.md`「起動」）。依存を最小にするため、言語サーバーの JSON-RPC も自前で書く。
- `tests/samples/` のサンプルは、このリポジトリの外のモジュール（自分の `go.mod`。module は `example.com/...`）なので、この表にも上の規則にも入らない。サンプルだけが使う依存は、サンプルの `go.mod` に置く（`tests/samples/README.md`「置き方」）。サンプルが自分で持つプラグインも、上の、プラグインの二つの規則（外へ出すパッケージと、`requires`）に従う。

この節の細部は、決定 language/D87、main/D259 が決めた。

## パッケージ

**プラグインが外へ出すパッケージは、見本の SDK で、形は、約束しない**（決定 language/D76）: プラグインを書く人に約束するのは、やり取り（`plugins/language/docs/plugin-protocol.md`）と、IR の JSON Schema（`plugins/language/schema/ir.schema.json`。版の持ち主は `plugins/language/docs/ir.md`「版」）。下の「（外へ出す）」は、プラグインのディレクトリの、`internal/` の外にあって、ほかのプラグインと本体から import できる（「依存の向き」）、という意味で、名前や引数を変えない、という約束ではない。

### `plugins/language/go/ir`（外へ出す）

IR の型。**型（`types.go`）は、仕様 `plugins/language/spec/ir.hozo` から、基底 `go` が出したもの**（プロジェクト `plugins/language/hozo.toml` の単位。決定 language/D101、repo/D120）で、手では書かない。形は、基底の出力の形（`plugins/go/spec/go.hozo` の `Requirement.Types`）:

- union（`Type`、`Decl`、`Statement` など）は、インターフェースで、アームは、値（`CoreType`、`Op`。ポインタではない）。JSON の印（`kind`）は、Go の項目を持たない。
- 決まった値の集まり（`CoreName`、`Operation` など）も、union: 値は、アームの型の値（`CoreNameString{}`）。
- 省略可能な項目は、ポインタ（`*string`、`*Doc`）。整数は `int64`。

同じパッケージの、ほかのファイルは、手で書いた補助（決定 language/D106）: 下の関数と、決まった値の名前（`values.go`: `ir.CoreString`、`ir.OpPost` など。値の文字列 `String()` も）。

**JSON は、`ir.Marshal` と `ir.Unmarshal` で読み書きする**（`encoding/json` に、IR の型を、直に渡さない: 印 `kind` と、決まった値が、出ない）。中身は、パッケージ `runtime` の読み書き（`plugins/go/spec/go.hozo` の `Requirement.JSONTables`）。

**宣言は、値**（決定 language/D105）: `Lookup` や `Decls` から取り出した宣言は、写しで、書き換えても、`Program` には反映しない。反映するには、`Replace` で戻す。型で取り出すときは、`ir.As[ir.Op](d)`（写しへのポインタ）か、`d.(ir.Op)`。`d.(*ir.Op)` は、決して当たらない（コンパイルは通る）ので、書かない: `tests/irdecl_test.go` が、確かめる。

```go
func Marshal(v any) ([]byte, error)                // IR の値を、plugins/language/docs/ir.md「JSON」の形の JSON にする
func MarshalIndent(v any, prefix, indent string) ([]byte, error)
func Unmarshal(data []byte, dst any) error         // JSON を、dst（ポインタ）の指す先に読む
func VersionAccepts(host, plugin string) bool      // 版 host の hozoc が、版 plugin を話すプラグインを動かせるか（plugins/language/docs/plugin-protocol.md「版の合わせ方」）。hozoc も SDK も、これで確かめる
func (p *Program) Lookup(fqn string) Decl          // 宣言を引く。なければ nil。戻り値は、値（写し）
func (p *Program) Replace(d Decl) bool             // d と同じ FQN の宣言を、d に置き換える（写しに書いたことを、Program に戻す）
func As[T Decl](d Decl) (*T, bool)                 // 宣言 d が、種類 T なら、その写しへのポインタ
func Must[T Decl](d Decl) *T                       // 同じ。種類が違えば、panic
func Base(d Decl) DeclBase                         // 宣言に共通の部分（名前、説明、デコレータ、位置）
func NameOf(d Decl) string                         // 宣言の FQN
func KindOf(v any) string                          // 宣言、呼び出し先、リテラルの、JSON での印（"model"、"op"、"string"）
func Text(v any) string                            // 決まった値は、JSON での値。型、reads と effects の要素、呼び出し先は、その表示（String）
func Parse[T any](s string) (T, bool)              // 文字列から、決まった値（ir.Parse[ir.CoreName]("int")）。MustParse は、なければ panic
func Opt(s string) *string                         // 省略可能な文字列の項目に入れる形: 空なら nil。Val は、その逆（nil なら ""）
func (p *Program) Namespace(fqn string) *Namespace
func (v *View) Signature(op string) *ViewedSignature   // なければ nil。戻り値は、写しを指す
func Viewed(sig Signature, params []OpParam, bound []BoundPosition) ViewedSignature
func (v *View) Split() (*Spec, *OutputView)       // View を、出力に依らない部分と、出力ごとの部分に分ける（plugins/language/docs/ir.md「まとめた形」）。synthesized は、viewer の decls の末尾の、合成した model
func (s *Spec) View(o *OutputView) *View           // 二つを合わせた View（同「まとめた形」の「合わせ方」）。s.Program は、変えない
func (v *View) InUnit(fqn string) bool             // viewer の名前空間の宣言で、単位の対象か（span.file が View.files にある。main/docs/config.md「in」）
func (o *Op) DirectReads() []ReadRef               // 葉の op が直に読むもの: Reads の後ろに Carried.Reads（重複は最初の出現に寄せる）。検査を通った仕様では、
                                                   // 葉の Reads は空（STATE-5）なので、Carried.Reads と同じ（main/docs/check.md「デコレータが運ぶ reads と effects」）
func (o *Op) DirectEffects() []EffectRef           // 葉の op が直に持つ効果: Effects の後ろに Carried.Effects（同上）
func (c Call) CalledOp() string                    // 呼び出し先が op なら、その FQN。read か効果の呼び出しなら ""（plugins/language/docs/ir.md「配線」の Callee）
func (p *Program) ReadState(r ReadRef) string      // 要素が読む基底の状態の FQN: named なら read の宣言の state、direct ならその state。宣言がなければ ""
func (p *Program) ReadStates(rs []ReadRef) []string   // 要素ごとの ReadState を同じ順に並べ、重複を最初の出現に寄せたもの。op が直に読む状態は p.ReadStates(o.DirectReads())
func (p *Program) EffectWrites(e EffectRef) []string  // 効果が書き込む基底の状態の FQN: named なら effect の宣言の writes、direct ならその state。宣言がなければ nil
func NamedReads(fqns ...string) []ReadRef          // read の宣言の FQN の列から、named の要素の列
func StateReads(states ...string) []ReadRef        // 基底の状態の FQN の列から、direct の要素の列
func NamedEffects(fqns ...string) []EffectRef      // effect の宣言の FQN の列から、named の要素の列
```

`ReadRef` と `EffectRef`（`plugins/language/docs/ir.md`「op」）は、具体型が値型（`NamedRead`、`DirectRead`、`NamedEffect`、`DirectEffect`）の interface で、`==` で比べられ、写像のキーにできる。`Callee`（同「配線」）も同じ形で、具体型は `OpCallee`、`ReadCallee`、`EffectCallee`。`String()` は表示のための文字列: 名前で書いた要素は宣言の FQN、直に書いた要素は `<状態の FQN>`（読む方）か `<状態の FQN>.<操作>`（効果）。

TS の SDK は、ない（決定 repo/D48 で、外した）。

### `plugins/language/go/plugin` と `plugins/language/go/sdk`（外へ出す）

プラグインの SDK。二つの層から成る（決定 language/D108）。

- **やり取りの形**（生成物）: 要求と応答の型（`types/`。`plugin.EmitRequest` などの名前でも使える）と、頼みごとの口 `Leaves`（`ops.go`）、そのテストの入れ物（`plugintest/`）。仕様 `plugins/language/spec/plugin.hozo`（名前空間 `language.plugin`）から、基底 `go` が出す（プロジェクト `plugins/language/hozo.toml` の単位）。置き場は `go/plugin/`（パッケージ `plugin`）。JSON の形は `plugins/language/docs/plugin-protocol.md`「要求と応答」。頼みごと一つが、要求の全体を受けて、応答の全体を返す。
- **プラグインが書く口**（手書き。`go/sdk/`、パッケージ `sdk`）: `Handler`、`Reader`、`Run`。`Run` が、やり取りの口（`Leaves`）を満たして、`emit` の要求を、出力ごと、トランスパイラごとにばらし、`Handler` を呼ぶ。

型は、基底の出力の形: 省略可能な項目はポインタ（診断の `At` は `*string`。`ir.Opt` / `ir.Val`）、整数は `int64`、要求の `direction` は、Go の項目を持たない（決まった値として、読み書きが確かめる）。診断を、同じかどうかで比べるときは、値どうしの `==` ではなく、`DiagnosticKey`（`At` がポインタなので、`==` は番地の比べになる）。

```go
// プラグインが書く口（手書き）
type Handler interface {
    Emit(req *TranspileRequest) (*TranspilerResult, error)   // トランスパイラ一つが、出力一つに答える。要求の outputs と transpilers の並びは、Run が回す
    Import(req *ImportRequest) (*ImportResponse, error)
    Coverage(req *CoverageRequest) (*CoverageResponse, error)
}
type TranspileRequest struct { Protocol string; Transpiler string; View *ir.View }   // Emit の一回の呼び出し: 頼まれたトランスパイラの名前と、出力一つの View（Run が、要求の spec と、出力の view を合わせて作る）
type Reader interface { Read(req *ReadRequest) (*ReadResponse, error) }   // 語彙のプラグイン（plugins/language/docs/plugin-protocol.md「語彙のプラグイン」「read」）。Handler が、Reader も満たしていれば、Run が、direction "read" で呼ぶ
func ReadOnly(r Reader) Handler                                    // read だけを実装するプラグインの Handler（emit、import、coverage は ErrUnsupported）

// やり取りの形（生成物。plugins/language/spec/plugin.hozo）。プラグインの書き手が触るのは、答えの型（TranspilerResult、File、Warning、Diagnostic など）だけ
type Leaves interface {                                            // 頼みごとの口。Run が、Handler で満たす
    ReadVocabulary(ctx context.Context, req ReadRequest) (ReadResponse, error)
    Emit(ctx context.Context, req EmitRequest) (EmitResponse, error)
    Coverage(ctx context.Context, req CoverageRequest) (CoverageResponse, error)
    Import(ctx context.Context, req ImportRequest) (ImportResponse, error)
}
// EmitRequest（spec と outputs）、EmitOutput、EmitResponse、OutputResult、TranspilerResult、ReadRequest、ReadResponse、CoverageRequest、
// CoverageResponse、CoveredFile、LineRange、ImportRequest、ImportResponse、File、Warning、Diagnostic、Refusal、TestMap、RequiredTest

// 手書きの補助
func NewEmitRequest(views []*ir.View, transpilers [][]string) *EmitRequest   // 同じ仕様の View の並びと、View ごとに頼むトランスパイラの名前から、要求を作る（spec は、最初の View のもの）
func NewReadRequest(spec *ir.Spec) *ReadRequest
func (r *TranspileRequest) Batch() *EmitRequest                    // この一回の呼び出しだけを頼む要求（テストで、標準入出力から動かすとき）。応答は SingleResult で読む
func SingleResult(data []byte) (*TranspilerResult, error)
func DiagnosticKey(d Diagnostic) [3]string                         // 診断を、同じかどうかで比べる鍵（code、at、message）
func OpsWith(view *ir.View, decorator string) []string             // view.viewer の op のうち、単位の対象（View.InUnit）で、そのデコレータ（FQN。via も見る）が付いたものの FQN。相乗りが自分の対象を探す道具
func Options(req *TranspileRequest, into any) ([]string, error)    // req.View.Config.Options[req.Transpiler] を into（構造体へのポインタ。フィールドは json タグで結ぶ）に読む。
                                                                   // 書かれていなければ into はそのまま。戻り値は、into にないキー（辞書順）。型の違う値は error。
                                                                   // 知らないキーと error を診断にするのは呼ぶ側（main/docs/config.md「オプション」）
const Version = "0.0.0-dev"                                         // このリポジトリのプラグインの版。生成したファイルのヘッダに書く（`plugins/go/spec/go.hozo` の `Requirement.Layout` の「ファイル」）

// テストの対応表（plugins/language/docs/plugin-protocol.md「テストの対応表」。型 TestMap と RequiredTest は、生成物）
func TestMapName(transpiler string) string                          // "hozo-tests.<transpiler>.json"
func TestMapTranspiler(path string) (string, bool)                  // path の名前が、対応表のもの（hozo-tests.<名前>.json）なら、その <名前>
func TestMapFile(dir, transpiler string, tests []RequiredTest) File  // dir の下の、対応表のファイル。テスト一つを一行に書く（`plugins/go/spec/go.hozo` の `Requirement.UnitTestPort` の「テストの対応表」の並びと字下げ）

// Main は標準入力の要求を読み、protocol を確かめ、h を呼び、標準出力に応答を書く。終了コードを返す
// （plugins/language/docs/plugin-protocol.md「要求と応答」「起動」。文字列でない protocol も「合わない」で code "protocol"）。
// direction "emit" は、要求の outputs の順、その中は transpilers の順に、h.Emit を呼び、答えを、同じ並びで応答に置く。
// 要求の、知らない項目は、どの階層でも、読まずに無視する（同「要求と応答」）。
func Main(h Handler) int
func Run(h Handler, in io.Reader, out, errOut io.Writer) int   // Main の中身。テスト用
// 実装しない方向と、Emit で知らない Transpiler は ErrUnsupported を返す。Main は plugins/language/docs/plugin-protocol.md「起動」の code "unsupported" で終わる
var ErrUnsupported error
```

`Select`、`Wrap`、`EmitResponse.Select` はなくした（`plugins/language/docs/plugin-protocol.md`「選択をなくしたこと」）。`Handler` の `Check`、`CheckRequest`、`CheckResponse`、`CheckByEmit` も、なくした（同「検査のための頼みごとを、なくしたこと」）。

### `plugins/go/golang`（外へ出す）

`plugins/go/spec/go.hozo` の形の規則の写し。基底 `go` と、それに相乗りする Go のトランスパイラが共有する: 相乗りは、基底の出力を見ずに、ここの関数で基底の置き場と名前を求める（`plugins/language/docs/plugin-protocol.md`「相乗りが基底の形を知る方法」）。規則の持ち主は `plugins/go/spec/go.hozo` で、このパッケージは、どの見出しを写したかをコメントに書く。公開の関数はここに並べたものがすべて。

```go
// 名前（`plugins/go/spec/go.hozo` の `Requirement.Names`）
func TypeName(fqn, namespace string) string       // namespace は宣言した名前空間。合成 model（`.`）の連結を含む
func FieldName(name string) string                // model のフィールドと、例外の引数（例外の構造体のフィールド。同「exception」）の名前
func MethodName(name string) string               // op、read、効果の名前から、メソッドの名前。export の有無によらず、先頭を大文字に
func BuiltinMethod(operation string) string       // 直に呼ぶ組み込みの効果の、状態の単位のメソッド: post から Post（同「状態の単位」）
func LocalName(name string, reserved map[string]bool) string   // op・read・効果の引数名と、val・for の変数の名前。Go の予約語か事前宣言の識別子か reserved にあれば末尾に _
func EffectConst(name string) string
func CaseConst(classify, caseName string) string
func StateUnitName(stateOrClassify string) string // <状態>State
func DepName(namespace string) (typeName, param string)   // 別の名前空間の口: StoreOps と store
func SeamMethod(opName, decorator string) string  // 継ぎ目のメソッド: login と rate.limited から LoginRateLimited（同「名前」「継ぎ目」）
func WrapMethod(opName, decorator string) string  // 本体のあるデコレータの外側のメソッド: logout と server.audited から logoutServerAudited（同「本体のあるデコレータ」）
func SeamCasesName(decorator string) string       // デコレータのテストの口の名前 <D>: rate.limited から RateLimited（同「デコレータのテストの口」）
func SeamDecorators(s *Shape) []string            // デコレータのテストの口の対象: s.Seams にメソッドを持つデコレータ（最初に出てくる順）
func BodyName(opName string) string               // 基底が出す中身のメソッド: loginBody
func Capitalize(s string) string                  // 先頭の一文字を大文字に
func IsKeyword(name string) bool                  // Go の予約語か
func IsPredeclared(name string) bool              // Go の事前宣言の識別子（error、string、nil、len など）か
func PackageName(namespace string) string

// 型（同「型」）
func GoType(t ir.Type, imports *Imports) string   // 型の文字列。必要な import を imports に足す
func IsNillable(t ir.Type, p *ir.Program) bool    // Go の零値 nil が「なし」を表せる型か（array、インデックスの model、union）。optional(T) を *T にしない型
func Zero(t ir.Type, imports *Imports) string     // 零値の式（同「呼び出し」）
func TypeDisplay(t ir.Type) string                // コメントの中の型（同「コメント」の「型の表示」）
func RowDisplay(e *ir.Effect) string              // コメントの中の行の遷移（同「コメント」の「行の遷移の表示」）。行の遷移を持たない効果は ""
func NarrowedParamsDisplay(e *ir.Effect) string   // コメントの中の、絞り込んだ引数（同「コメント」の「絞り込んだ引数の表示」）。なければ ""

// 置き場（同「配置」）
func ModuleOf(cfg ir.NamespaceConfig) (string, error) // 出力の設定の、Go のモジュールの名前（基底へのオプション module。同「マニフェスト」）。なければ ErrNoModule（GO-8）
func ImportPath(module, dir string) string        // module に、dir（プロジェクトのルートからの相対パス）を `/` でつないだもの。ファイルは、読まない
var ErrNoModule error
type Layout struct {                              // 一つの出力 (U, N) の置き場
    Namespace string
    Dir       string                              // Dir(U, N)。入口のパッケージのディレクトリ
    EntryPath, EntryName string                   // 入口のパッケージの import パスと名前
    HasInner  bool                                // 内側のフォルダを持つか（N の op に内部の op がある）
    DefDir, DefPath, DefName string               // 定義のパッケージ（HasInner なら <Dir>/inner と "inner"、そうでなければ入口と同じ）
    HasTypes  bool                                // 型のパッケージを、分けて持つか（N が、op、read、効果、状態の宣言を持つ。同「型のパッケージ」）
    TypesDir, TypesPath, TypesName string         // 型のパッケージ（HasTypes なら <Dir>/types と "types"、そうでなければ入口と同じ）
    TestDir, TestPath, TestName string            // テストのパッケージ（<Dir>/<EntryName>test と "<EntryName>test"。同「単体テストの口」の「テストのパッケージ」）
}
func LayoutOf(view *ir.View) (*Layout, error)                               // この View の出力の置き場。module がなければ ErrNoModule
func HomeOf(view *ir.View, namespace string) (*Layout, bool, error)         // view の単位から見た、別の名前空間の型の置き場（main/docs/config.md「型の置き場」）。なければ false
type Imports struct{ … }                          // 一つのファイルの import。名前の決め方は同「パッケージと import パス」
func NewImports(view *ir.View, layout *Layout, inDef bool) *Imports   // inDef は、書くファイルが定義のパッケージのものか（入口のものなら、N の型は入口の名前で修飾なし）
func NewTypesImports(view *ir.View, layout *Layout) *Imports          // 型のパッケージ（`plugins/go/spec/go.hozo` の `Requirement.Layout` の「型のパッケージ」）のファイルの import。N の型は、修飾なし
func NewTestImports(view *ir.View, layout *Layout) *Imports           // テストのパッケージのファイルの import。N の宣言も、入口のパッケージの名前で修飾し、その import は、いつも名前を書く
func (*Imports) Reserve(names ...string)              // このファイルの import の名前に使わせない名前を足す（ファイルを書くトランスパイラが、関数の本体の中で決まった名前で使う識別子。
                                                      // 基底の o、ctx、err）。基底の非公開の名前 ops と ptr は、Reserve しなくても、どのファイルでも使わせない
func (*Imports) Add(pkgPath, pkgName string) string   // import に足し、修飾に使う名前を返す
func (*Imports) Name(pkgPath string) string           // 修飾に使う名前。足していなければ ""
func (*Imports) Names() []string                      // 修飾に使う名前のすべて（辞書順）。局所の名前が避ける名前
func (*Imports) Paths() []string
func (*Imports) Render() string                       // import のブロック
func (*Imports) Qualifier(namespace string) string    // その名前空間の宣言を、このファイルから書くときの前置き（N なら ""。NewTestImports のものなら、N も、入口を import して `<名前>.`。別の名前空間なら、置き場の、型のパッケージを import して `<名前>.`。NewTestImports のものなら、置き場の入口）
func (*Imports) Canonical() *Imports                  // 同じ import を、文書の決まりの順（名前空間の FQN の辞書順）で足し直したもの。ファイルを一度作って import の集まりを知り、これで作り直すと、名前が決まりどおりになる
func (*Imports) Err() error                           // GoType / Zero / Qualifier が、型の置き場を求められなかった名前空間があれば、その誤り

// op と口の形（同「op の形」「実装を受け取る口」）
type Shape struct {                               // 一つの出力の、op と口のすべて
    Ops      []OpShape                            // N の op（単位の対象の op と、本体のない op として出すもの）。宣言順
    Leaves   []string                             // Leaves のメソッドになる op の FQN
    States   []StateUnit                          // 状態の単位（基底の状態と、述語で決まる状態の分類）。宣言順
    Classify []string                             // New が述語を受け取る、値の分類と op の分類の FQN（辞書順）: 単位の対象の配線が match に使うものと、N の効果の入口の確かめが使うもの
    Deps     []Dep                                // 別の名前空間の口（FQN の辞書順）
    Seams    []Seam                               // Seams のメソッド（op の宣言順、その中はデコレータの書かれた順）。空なら Seams も New の引数 seams もない（同「継ぎ目」）
    New      []Param                              // New の引数（名前と Go の型）。ops のフィールドも同じ
}
type OpShape struct {
    FQN, Method string
    Exported   bool
    Place      Place                              // Wiring / Never / Leaf（同「op の置き場」の 1〜3）
    Seams      []string                           // この op の継ぎ目のデコレータの FQN（書かれた順。先頭が最も外側）。空なら継ぎ目を持たない
    Layers     []Layer                            // この op の中身を包むデコレータ（書かれた順）: 継ぎ目（Seams と同じもの）と、本体のあるデコレータ
    Body       string                             // 包むデコレータを持ち、基底が中身を出す op（Wiring / Never）の、中身のメソッドの名前。それ以外は ""
}
type Layer struct {                               // op の中身を包むデコレータ一つ（同「継ぎ目」「本体のあるデコレータ」）
    Decorator string                              // デコレータの FQN
    Bodied    bool                                // 本体のあるデコレータか。真なら Method は外側のメソッド（WrapMethod）、偽なら継ぎ目のメソッド（SeamMethod）
    Method    string
    Args      []ir.Arg                            // その適用の引数
}
type StateUnit struct {                           // 状態の単位一つ（同「状態の単位」）。メソッドの並びは、形で決まる問い合わせ、Builtins、Reads、Effects
    FQN, TypeName, Param string
    Shape      string                             // 基底の状態の形。状態の分類なら ""
    Builtins   []string                           // 形で決まる命令: 単位の対象の配線が直に呼ぶ操作（post、put、delete の順）
    Reads      []string                           // この状態を読む read の FQN（宣言順）
    Effects    []string                           // この単位を宛先にする効果の FQN（宣言順）
    Predicates []string                           // 状態の分類のケースの述語（宣言順）
}
type Dep struct { Namespace, TypeName, Param string; Ops []string }
type Seam struct { Op, Decorator, Transpiler, Method string }   // 継ぎ目一つ: op の FQN、デコレータの FQN、宣言したトランスパイラ（View.config.seams の値）、Seams のメソッドの名前
type Param struct { Name, Type string }
func ShapeOf(view *ir.View) *Shape
func Signature(op *ir.Op, imports *Imports, reserved map[string]bool) (params, results string)   // op のメソッドの引数と戻り値のテキスト（いつも、最初に ctx、最後に error）
func ReadSignature(r *ir.Read, imports *Imports, reserved map[string]bool) (params, results string)       // read のメソッド（いつも ctx を取り、結果と error を返す）
func EffectSignature(e *ir.Effect, imports *Imports, reserved map[string]bool) (params, results string)   // 効果のメソッド（いつも ctx を取り、error を返す）
func BuiltinSignature(s *ir.State, operation string, imports *Imports) (params, results string)           // 形で決まる命令のメソッド（値を取る操作は value <要素の型>）
func BuiltinTakesValue(operation string) bool    // 形で決まる命令が、値（value 一つ）を取るか: post と put は取り、delete は取らない（main/docs/check.md「直に呼ぶ組み込みの効果」の表）
func SeamSignature(op *ir.Op, imports *Imports, reserved map[string]bool) (params, results string)   // 継ぎ目のメソッドの引数（op の引数の後ろに body）と戻り値のテキスト
func SeamBodyParam(op *ir.Op, reserved map[string]bool) string   // 継ぎ目のメソッドの最後の引数の名前: body。op の引数の局所の名前と当たれば、末尾に _ を足したもの

// 絞り込んだ型の確かめ（同「効果の入口の確かめ」「単体テストの口」）
type CheckedParam struct { Param, Classify string; Cases []string }   // 入口で確かめる引数一つ: 引数の名前、分類の FQN、型が言うケース
func CheckedParams(p *ir.Program, e *ir.Effect) []CheckedParam        // 効果 e の、入口で確かめる引数（宣言順）。なければ空
func PredicateNarrowing(p *ir.Program, t ir.Type) (classify string, cases []string, ok bool)   // t が、そのまま、述語で決まる値の分類か op の分類で絞り込んだ型なら、その分類と、ケース
func CheckedUnitName(stateOrClassify string) string                   // 入口の確かめを持つ単位を包む、非公開の型: checked<状態>State

// 定義のパッケージの公開の名前（同「名前」の「名前が当たれば GO-2」）
type PublicName struct {
    Name   string                                 // Go の名前
    Kind   PublicKind                             // PublicType / PublicArm / PublicEffect / PublicClassify / PublicCase / PublicClassifyFunc / PublicCases /
                                                  // PublicStateUnit / PublicOps / PublicNew / PublicLeaves / PublicSeams / PublicDep
    Decl   string                                 // その名前を生んだ宣言の FQN（状態の単位なら、状態か状態の分類）。診断の位置に使う。Ops、New、Leaves、Seams と、別の名前空間の口なら ""
    Detail string                                 // PublicArm ならアーム名、PublicCase ならケース名、PublicDep なら名前空間の FQN
    What   string                                 // その名前を生んだものの、診断のメッセージ用の言い方（`model store.Schema`、`インターフェース Ops`）
}
func PublicNames(view *ir.View) []PublicName      // 出力 (U, N) の定義のパッケージの公開の名前のすべて。当たる名前も、そのまま二つ返す

// テストのパッケージの、基底の公開の名前（同「単体テストの口」の「テストのパッケージ」）
type TestName struct {
    Name string                                   // Go の名前
    Decl string                                   // その名前を生んだ宣言の FQN（葉の op か、分類）。診断の位置に使う。まとめの LeafCases と RunLeaves なら ""
    What string                                   // その名前を生んだものの、診断のメッセージ用の言い方（`op server.newSession のケースの口 NewSessionCases`）
}
func PublicTestNames(view *ir.View) []TestName    // 出力 (U, N) の、テストのパッケージに、基底が出す公開の名前のすべて。口も、にせものも、ない出力では、空
func TestFakeNames(view *ir.View) []TestName      // そのうち、fakes.go の名前: にせものの型（New の引数の順）、Fakes、NewOps。fakes.go を持たない出力では、空
func TestKitOf(view *ir.View) (*TestKit, error)   // 出力 (U, N) の、テストのにせものと、テストの中の組み立ての形（`plugins/go/spec/go.hozo` の `Requirement.Fakes`）。module のない出力の Layout は nil で、そのときは、TestKit と一緒に、ErrNoModule を返す
type TestKit struct {
    Namespace, Dir string                         // 出力する名前空間と、Dir(U, N)
    Shape  *Shape                                 // その出力の、op と口（別の単位の出力なら、その単位の in を省いたものとして求めた形）
    Layout *Layout                                // その出力の置き場
    Blocked string                                // テストの中の組み立てを、作れない理由（作れるなら ""）。作れない出力は、fakes.go を持たない
    Params []KitParam                             // New の引数ごとの、NewOps が渡すもの（New の引数の順）
    Reals  []KitReal                              // NewOps が、f の後ろに取る、人が書いたもの
}
func (k *TestKit) HasFakes() bool                 // fakes.go を持つか
func (k *TestKit) Fakes() []KitParam              // にせものの型を持つ Param（本物を通す出力を除く）
type KitParam struct {
    Kind  KitKind                                 // KitLeaves、KitState、KitClassify、KitExternal、KitUnit（本物を通す、別の名前空間の出力）、KitSeams
    Param, Field string                           // New の引数の名前と、Fakes のフィールドの名前（フィールドがなければ ""）
    FQN   string                                  // 状態、分類、別の名前空間の FQN
    Fake  string                                  // にせものの型の名前（KitUnit なら ""）
    Unit  *TestKit                                // KitUnit のとき、本物を通す出力
    Entry bool                                    // KitExternal が、通す出力のある名前空間の、入口の op の並びか（`plugins/go/spec/go.hozo` の `Requirement.Fakes` の「別の名前空間」）
}
func ThrowSources(view *ir.View, kit *TestKit, entry string) []ThrowSource   // view の出力の入口 entry の、例外の出どころ（View.entries の、その入口の sources の順）を、kit のにせものに当てたもの（`plugins/go/spec/go.hozo` の `Requirement.Fakes` の「求めるケースを、にせものに当てる」）。入口が View.entries になければ nil
func CaughtSources(view *ir.View, kit *TestKit, entry string) []ThrowSource  // 同じ入口の、受ける道（View.entries の caught の順）
type ThrowSource struct {
    Exception string                              // 例外の FQN（受ける道なら、受けられる例外）
    Kind  ir.EntrySourceKind                      // 出どころの種類（plugins/language/docs/ir.md「その名前空間から見た IR」の EntrySource.kind）
    Label, Ident string                           // テストの名前の <出どころ> と、口のメソッドの名前の、出どころの部分
    Made  bool                                    // Hozo が、ケースを作れるか
    Steps []FakeStep                              // 作れるとき、正常のケースの用意の後に、にせものに言うこと（順に）
    Why   string                                  // 作れないとき、その理由
}
type FakeStep struct {
    Path []string                                 // 入口の出力の Fakes から、にせもの（のフィールド）までの、フィールドの名前
    Verb StepVerb                                 // StepThrows、StepReturnsNone、StepReturnsBool、StepIs
    Exception string; Bool bool; Classify, Case string   // 種類ごとの中身
}
type KitReal struct {
    Name string                                   // NewOps の引数の名前（import の名前は、書く側が避ける）
    Kind KitKind                                  // KitLeaves か KitClassify
    Namespace, Classify string                    // その口を持つ出力の名前空間と、分類の FQN（葉なら ""）
}
func TestMap(path, src string) ([]plugin.RequiredTest, error)   // 整形した後の Go のソース src（置き場は path）の、走らせる関数の中のテスト（`plugins/go/spec/go.hozo` の `Requirement.UnitTestPort` の「テストの対応表」）。行の順。約束の形でない t.Run があれば error
func ReadCoverProfile(content string) (profile *CoverProfile, recognized bool, err error)   // go test -coverprofile の形を読む（同「カバレッジを読む」）。頭の行が違えば recognized が false
func (p *CoverProfile) Lines(name string) (lines [][2]int, measured bool)   // <import パス>/<ファイル名> の、実行された行の範囲。一行もなければ measured が false
```

- `HomeOf` が返す、別の単位の出力の `HasInner` と `DefDir` / `DefPath` / `DefName` は、その単位の `in` を省いたものとして求めた値（`View` は、ほかの単位の `in` を持たない）。別の名前空間の型を import するのは、型のパッケージ（`Layout` の `TypesDir` / `TypesPath`。`HasTypes` が偽なら、入口と同じ）で、それは、名前空間の宣言だけから決まる（`in` に依らない）ので、import には効かない。
- `Param.Type` は、定義のパッケージの中での書き方。別の名前空間の分類の述語（`<C>Cases`）は修飾なしの名前で、書く側が `Imports.Qualifier` で修飾する。
- 継ぎ目を宣言した相乗りは、`ShapeOf(view).Seams` のうち `Transpiler` が自分の名前のものについて、メソッドを出す。基底も同じ値から `Seams` を出すので、二つは合う。
- 状態の単位を満たす型を出す相乗り（`go-sqlite`）は、`ShapeOf(view).States` の `Builtins`、`Reads`、`Effects` から、単位のメソッドの並びを、`ReadSignature`、`EffectSignature`、`BuiltinSignature` から、その形を求める。メソッドの名前は、`read` と効果が `MethodName(<FQN>)`、形で決まる命令が `BuiltinMethod(<操作>)`。N の `read` と効果は、どれも、ちょうど一つの単位の `Reads` / `Effects` にある（`read` は `Read.state` の単位、効果は宛先の単位。`plugins/go/spec/go.hozo` の `Requirement.Ports` の「状態の単位」の「効果の宛先の単位」）ので、ある `read` か効果がどの単位のメソッドかは、`States` を走査して求める。`Reads` と `Effects` は、単位の対象（`in`）によらず、配線が呼んでいるかにもよらない。`Builtins` だけが、単位の対象の配線が直に呼ぶ操作で決まる。
- op のメソッドは、どれも、最初に `ctx` を取り、最後に `error` を返す（`plugins/go/spec/go.hozo` の `Requirement.OpShape`）。op を呼ぶ相乗りは、op ごとに確かめずに、`ctx` を渡し、`error` を受ける。これまでの `OpShape.Ctx` / `OpShape.Err`（op ごとに、取るか、返すか）は、いつも真なので、なくした。
- op の置き場（`OpShape.Place`）は三つだけで、状態の単位に op のメソッドはない: `Shape.Leaves` は、置き場が `Leaf` の op のすべて。これまでの、状態の単位の `Queries` / `Commands`、`Shape.Shared`（`SharedState`）、`OpShape.Unit`、置き場 `StateCommand` / `SharedCommand` / `StateQuery` / `SharedQuery`、`PublicShared` は、なくした（決定 go/D21）。
- 例外の値を作るか読む相乗り（`go-http`、`go-cli`、サンプルの `go-ratelimit`）は、例外の構造体のフィールドを、`Exception.params` の順に、`FieldName(<引数名>)` で求める（型は `GoType(<引数の型>)`、タグは `json:"<引数名>"`、省略可能なら `,omitempty`）。引数のない例外は `struct{}`。値を一つに包むフィールド `Value` は、もうない。
- これまでの `Resolver`（複製した型をローカルにする判断）はなくした。別の名前空間の型は、いつも置き場の入口のパッケージ。
- 当たる名前（GO-2）と import の循環（GO-3）を見つけるのは基底のプラグイン（`plugins/go/internal/gobase`）で、このパッケージは、当たらない前提で名前を返す。
- `PublicNames` は、`plugins/go/spec/go.hozo` の `Requirement.Names` の「名前が当たれば GO-2」が並べる、定義のパッケージの公開の名前の、ただ一つの写し。並びは、N の宣言順（宣言ごとに、型、アームを包む型。分類は、列挙の型、ケースの定数、判定関数、述語のインターフェース）、状態の単位（宣言順）、`Ops`、`New`、`Leaves`、`Seams`、別の名前空間の口（FQN の辞書順）。基底は、この一覧の中で名前が当たれば GO-2 を返す。入口か定義のパッケージに公開の名前を足す相乗り（`go-sqlite` の GOSQL-4、`go-http` の GOHTTP-10、サンプルの `go-ratelimit` の GORATE-2）は、自分の名前がこの一覧の名前と当たるかを確かめる（入口のパッケージは、定義のすべての名前を再公開するので、どちらに足す名前も、当たる相手はこの一覧）。一覧を自分で書き写さない。
- `PublicTestNames` は、テストのパッケージの、基底の公開の名前（`plugins/go/spec/go.hozo` の `Requirement.UnitTestPort`: `LeafCases`、`RunLeaves`、葉ごとの `<Op>Cases` と `<Op>Case`、分類ごとの `<C>Examples` と `Run<C>`。同「テストのにせもの」: にせものの型、`Fakes`、`NewOps`）の、ただ一つの写し。基底は、この一覧の中で名前が当たれば GO-2 を返す。テストのパッケージにファイルを足す相乗り（`go-http` の GOHTTP-20）は、自分の名前が、この一覧の名前と当たるかを確かめる。空かどうかは、基底が、テストのパッケージを作るかどうか。
- `TestKitOf` は、テストのにせものと、テストの中の組み立て（`plugins/go/spec/go.hozo` の `Requirement.Fakes`）の、ただ一つの写し。基底は、ここから `fakes.go` を作り、組み立てを使う相乗り（`go-http` の `RunHTTP`）は、同じ値から、`Fakes` のフィールドの名前と、`NewOps` の引数を求める。別の単位の出力の形は、`HomeOf` と同じに、その単位の `in` を省いたものとして求める。

### `plugins/http/httpvocab`（外へ出す）

`plugins/http/docs/plugin-http.md`「対象」「診断」と、`plugins/language/spec/language.hozo` の `Base.UnionJSON` の写し: 語彙 `http` の、言語に依らない読み解き。語彙のプラグイン `http`（`plugins/http`）と、`http` の語彙をある言語に出すトランスパイラ（`go-http`）が共有する（決定 language/D66）。読むのは `ir.Program` だけで、単位にも、言語にも、依らない。

```go
const Namespace = "http"                               // この語彙の名前空間
const Get, Post, Header, Query, Body, HeaderObj, QueryObj, BodyObj, Required, Default, Status   // 読むデコレータの FQN
func Check(p *ir.Program) []plugin.Diagnostic          // すべての名前空間の経路を読み解いた診断（HTTP-*）。名前空間の IR の順、その中は op の宣言順
type Reader struct { … }                               // 仕様一つを読み解く。入力の model と union は、一度だけ調べ、診断も、一度だけ
func NewReader(p *ir.Program) *Reader
func (r *Reader) Routes(namespace string, target func(op *ir.Op) bool) []Route   // その名前空間の op のうち、target が真のもの（nil なら、すべて）の経路。診断を集める。HTTP-8 は、この呼び出しが見た経路の中で比べる
func (r *Reader) Errors() []plugin.Diagnostic          // ここまでに読み解いたものの診断（HTTP-*）
func (r *Reader) Unions() []*Union                     // ここまでに読み解いた経路の、通信に出せる union（最初に現れた順）
type Route struct { Op *ir.Op; Method, Path string; Model *ir.Model; Inputs []Input }   // 経路一つ。Model は入力の model（なければ nil）
func (r *Route) HasBody() bool
type Input struct { Field *ir.Field; Decorator string; Place Place; Whole bool; Name string; Required bool; Default ir.Literal }   // フィールド一つの読み方（デコレータが言ったことだけ）
func (in *Input) Location() string                     // 通信の上の場所（header.<名前>、body など）
type Place int                                         // InHeader / InQuery / InBody。Word() は header / query / body
func (r *Reader) LiteralModels() []*ir.Model           // ここまでに読み解いた経路の、通信に出る型の中の、リテラルの型のフィールドを持つ model（最初に現れた順）
type Union struct { Decl *ir.Union; Arms []Arm; Tag string }   // 通信に出せる union。Tag は、印のキー（なければ ""）
type Arm struct { Name string; Model *ir.Model; Literal ir.Literal; Keys []string; TagValue ir.Literal }   // model のアームは Model、リテラルの型のアームは Literal。Keys は、決め手。TagValue は、印の値
func LiteralJSON(lit ir.Literal) string                // リテラルの JSON（「通信の形」の表の、リテラルの型の行）
func Statuses(p *ir.Program, routes []Route) []ExceptionStatus    // 経路の op が投げうる例外のうち、@http.status を持つもの（最初に現れた順）
type ExceptionStatus struct { Exception *ir.Exception; Code int64 }
```

- トランスパイラは、`Routes` を、自分の出力の op だけに絞って呼ぶ（`target`）。`Errors` が空でなければ、語彙のプラグインの検査を通っていない仕様で、トランスパイラは、診断にせず、異常終了する（`plugins/go-http/docs/plugin-go-http.md`「診断」）。
- `@http.default` の値を、制約で確かめるのは `plugins/valid/validvocab` の `CheckLiteral`（HTTP-15）。

### `plugins/valid/validvocab`（外へ出す）

`plugins/valid/docs/plugin-valid.md`「制約」、`plugins/valid/spec/valid.hozo` の `Constraint.Formats`、`plugins/valid/docs/plugin-valid.md`「値一つを確かめる」「診断」の写し: 語彙 `valid` の、言語に依らない読み解き。語彙のプラグイン `valid`（`plugins/valid`）と、`valid` の制約を読むプラグイン（`go-valid`、`go-cli`、`plugins/http/httpvocab` を通して語彙のプラグイン `http`）が共有する（決定 language/D66）。読むのは `ir.Program` だけで、単位にも、言語にも、依らない。

```go
const Namespace = "valid"                              // この語彙の名前空間
const Min, Max, Length, Pattern, Format                // 標準の制約のデコレータの FQN
const NameCount = "count"                              // 配列のフィールドに付けた length の、違反の名前
func Standard(decorator string) bool                   // valid の標準の制約（min / max / length / pattern / format）の FQN か
func Applied(decorator string) bool                    // `@valid.*` か（標準の制約と、標準でない valid の制約）
func Formats() []string                                // format の name として書ける名前
func Check(p *ir.Program) []plugin.Diagnostic          // すべての名前空間の scalar と model のフィールドの制約を読み解いた診断（VALID-*）
type Constraint struct { Decorator, Name string; Core ir.CoreName; Bound float64; BoundText string; HasMin, HasMax bool; Min, Max int64; Regex, Format string; Count bool }   // 読んだ制約一つ。Name は、違反の名前
type Problem struct { Code, Message string }           // 制約の使い方の誤り一つ（VALID-* の ID と、メッセージ）
func Scalar(p *ir.Program, s *ir.Scalar) ([]Constraint, []Problem)             // scalar に付いた標準の制約（書かれた順）と、誤り
func Field(p *ir.Program, m *ir.Model, f *ir.Field) ([]Constraint, []Problem)  // model のフィールドに付いた標準の制約（書かれた順）と、誤り
func CoreOf(p *ir.Program, t ir.Type) (ir.CoreName, bool)                      // 元の型（scalar の継承を辿った核の型）
type Mismatch struct { Decorator, Text, Scalar string } // 値が合わなかった制約一つ: デコレータの FQN（valid.min）、書き方（@valid.min(1)）、
                                                       // scalar に付いた制約なら、その scalar の FQN（フィールドに付いたものなら ""）
func CheckLiteral(p *ir.Program, field *ir.Field, lit ir.Literal) []Mismatch   // リテラル lit が、フィールド field の制約に合うか。合わなかった制約を返す
```

- 制約を出すトランスパイラは、`Scalar` と `Field` で、自分の出力の型の制約を読む。誤り（`Problem`）が返れば、語彙のプラグインの検査を通っていない仕様で、トランスパイラは、診断にせず、異常終了する（`plugins/go-valid/docs/plugin-go-valid.md`「診断」）。
- `CheckLiteral` は、値一つを制約で確かめる、ただ一つの写し（`plugins/valid/docs/plugin-valid.md`「値一つを確かめる」）。境界のデコレータが補う値（`@http.default`、`@cli.default`）を、`http` の HTTP-15 と、`go-cli` の CLI-14 が、これで確かめる。リテラルがフィールドの型に渡せることは、呼ぶ側が先に確かめる（HTTP-14、CLI-13）。`format` は `runtime.CheckFormat` を、そのまま呼ぶ（`runtime` に依存するのは、このため）。

### `plugins/db/dbvocab`（外へ出す）

`plugins/db/docs/plugin-db.md`「対象」「表」「キーと参照」「read」「効果」「列と引数の型」「診断」の写し: 語彙 `db` の、言語にも保存先にも依らない読み解き。語彙のプラグイン `db`（`plugins/db`）と、`db` の語彙を出すプラグイン（`go-sqlite`）が共有する（決定 language/D66）。読むのは `ir.Program` だけで、単位にも、言語にも、保存先にも、依らない。

```go
const Namespace = "db"                                 // この語彙の名前空間
const Table, Text, Int, Float, Bool, Datetime, Date, Time, JSON, Key, Unique, Ref,
      Find, List, Where, Latest, Insert, Update, Delete, Conflict, Transaction   // 語彙のデコレータの FQN
func Check(p *ir.Program) []plugin.Diagnostic          // すべての名前空間を読み解いた診断（DB-*）。同じ診断は、一度だけ
func ReadNamespace(p *ir.Program, name string) *Reading // 名前空間一つの読み解き
type Reading struct {                                  // 名前空間 N の読み解き
	Name    string                                     // N の名前
	Marked  int                                        // @db.table の付いた N の状態の数（表にならなかったものを含む）
	Tables  []*TableState                              // 表の状態（宣言順）
	Models  []*Model                                   // 表の model（表の状態の順。同じ model は一度）
	Reads   map[string]*ReadDecl                       // FQN → @db.find か @db.list を付けた read
	Effects map[string]*EffectDecl                     // FQN → 効果のデコレータを、ちょうど一つ付けた効果
	Errors  []plugin.Diagnostic                        // N の診断（DB-*）
}
func (r *Reading) TableOf(state string) *TableState    // FQN が state の、表の状態。なければ nil
func (r *Reading) ModelOf(model string) *Model         // FQN が model の、表の model。なければ nil
type TableState struct { State *ir.State; Name string; Model *Model }           // 表の状態一つ。Name は、表の名前（状態の名前）
type Model struct { Decl *ir.Model; Columns []*Column }                         // 表の model 一つ。Columns は、Decl.Fields と同じ順
func (m *Model) Keys() []*Column                       // @db.key の付いた列
func (m *Model) Column(name string) *Column            // 名前が name の列。なければ nil
type Column struct { Name string; Type ir.Type; Nullable, Key, Unique bool; Ref, RefTable, RefColumn string }   // 列一つ。しまい方は、持たない
type Condition struct { Column *Column; Param *ir.OpParam; Literal ir.Literal } // 条件一つ: 列が、引数か、@db.where のリテラルと同じ
type ReadDecl struct { Decl *ir.Read; Apps []ir.Application; Kind string; Table *TableState; Conds []Condition; Latest *Column; OK bool }
type EffectDecl struct { Decl *ir.Effect; Kind string; Table *TableState; Conds []Condition; Conflict string; OK bool }
func ClassOf(p *ir.Program, t ir.Type) string          // 型の種類: 核の型の名前（scalar は元の核の型）、"array"、"model"。どれでもなければ ""
func LiteralText(lit ir.Literal) string                // リテラルの、仕様での書き方
```

- `db` の語彙を出すトランスパイラは、`ReadNamespace` で、自分の出力の名前空間を読む。`Errors` が空でなければ、語彙のプラグインの検査を通っていない仕様で、トランスパイラは、診断にせず、異常終了する（`plugins/go-sqlite/docs/plugin-go-sqlite.md`「診断」）。
- **しまい方のデコレータは、読まない**（`plugins/db/docs/plugin-db.md`「しまい方」）。トランスパイラは、`Model.Decl.Fields` の、列と同じ位置のフィールドから、自分で読む。
- `OK` は、その宣言に、食い違い（DB-*）がないこと。デコレータの言うことが決まらない宣言（DB-8、DB-12、DB-13、DB-18）は、`Reads` と `Effects` に入らない。

### `plugins/go-valid/govalid`（外へ出す）

`plugins/go-valid/spec/go-valid.hozo` の `Requirement.HasValidate` の規則の写し。`go-valid` と、`Validate` を呼ぶ相乗り（`go-http`、`go-cli`）が共有する。どのデコレータが `@valid.*` かは、`plugins/valid/validvocab` の `Applied`。

```go
func HasValidate(p *ir.Program, typeFQN string) bool   // その scalar か model が Validate を持つか。仕様だけで決まる
func Through(p *ir.Program, t ir.Type) ir.Type         // フィールドの型を、optional、array、インデックスの model の値を通して見た型
const Transpiler = "go-valid"                          // Validate を出すトランスパイラの名前
func Unlisted(view *ir.View, namespace string) (unit int, ok bool)   // view の単位から見た namespace の型の置き場の単位が、transpilers に go-valid を並べていなければ、
                                                       // その単位が何番目の [[emit]] かと true。並べていれば、または置き場がなければ、0 と false
```

- `Unlisted` は、別の名前空間の型の `Validate` を呼べるかを見る、ただ一つの写し（`plugins/go-valid/spec/go-valid.hozo` の `Requirement.Output`）: `Validate` は型の定義のパッケージにしか書けないので、呼ぶコードは、その型の置き場（`main/docs/config.md`「型の置き場」）の単位が `go-valid` を並べているときにだけコンパイルできる。`go-valid` の GOVALID-3、`go-http` の GOHTTP-11、`go-cli` の CLI-9 が、これで確かめる。置き場は `View.namespaces` と `View.config` だけから求まる。

### `plugins/go/runtime`（外へ出す）

パッケージ `runtime` の説明（`plugins/go/runtime/doc.go`）と `plugins/go-valid/spec/go-valid.hozo` の `Requirement.Violations`、`plugins/go-sqlite/spec/go-sqlite.hozo` の `Requirement.Transaction`。`MissingError` はなくした。公開の名前はここに並べたものがすべて。

```go
type Effect string                                // 効果の名前（FQN）
type Exception interface { error; HozoException() string }   // 生成した例外の型が満たす
type ClassificationError struct { Classify string; Hits []string }   // 分類の判定の誤り。Error() を持つ
type CaseError struct { Effect, Param, Classify string; Want []string; Got string }   // 効果の入口の確かめの失敗（仕様の例外ではない）。Error() を持つ
type Violation struct { Path, Constraint string } // 制約への違反一つ。String() を持つ（go-valid）
type ValidationError struct { Violations []Violation }   // Validate が返す誤り。Error() を持つ（go-valid）
func CheckFormat(name, v string) bool             // valid.format(name) の四つの形式（`plugins/valid/spec/valid.hozo` の `Constraint.Formats`）の、Go の実装
type DBTxKey struct { DB *sql.DB }                // ctx が運ぶ DB のトランザクション（*sql.Tx）の鍵。DB ごとに一つ（go-sqlite）

// 基底の型の値の、JSON の読み書き（plugins/go/spec/go.hozo の Requirement.JSONTables）
func MarshalJSON(v any) ([]byte, error)
func UnmarshalJSON(data []byte, dst any) error
type JSONArm struct { Type reflect.Type; Keys []string; Tag, Value string; Wrap bool }
type JSONConst struct { At int; Key, Value string }
func RegisterJSONUnion(union reflect.Type, arms []JSONArm)
func RegisterJSONConsts(model reflect.Type, consts []JSONConst)
func RegisterJSONScalar(scalar, base reflect.Type)
```

- `DBTxKey` は、`go-sqlite` の出力（`db.go`）が、`@db.transaction` のトランザクションを `ctx` に置き、引くときの鍵: `context.WithValue(ctx, runtime.DBTxKey{DB: db}, tx)` と `ctx.Value(runtime.DBTxKey{DB: db}).(*sql.Tx)`。型を、出力のパッケージごとでなく、ここに一つ置くのは、同じ `*sql.DB` を使う、すべての名前空間の出力が、同じ鍵でトランザクションを見つけるため（`plugins/go-sqlite/spec/go-sqlite.hozo` の `Requirement.Transaction` の「鍵を `runtime` に置く理由」）。関数は持たない: 始め方と終わり方は、`go-sqlite` の出力の補助（`dbTransaction`、`Conn`）にある。
- 依存は、標準ライブラリだけ（「依存の向き」の表の `plugins/go/runtime` は「—」）。`DBTxKey` のために `database/sql` を import する。ドライバは import しない。

### `main/hozotest`（外へ出す）

プラグインの統合テストの補助（決定 repo/D122。使い方は `docs/testing.md`「プラグインの統合テスト」）。小さなプロジェクトを、hozoc と同じに解析して、hozoc がプラグインに渡すのと同じ入力を返す。プラグインは、起動しない。本体が外へ出す、ただ一つのパッケージで、import してよいのは、テストのファイルだけ（「依存の向き」）。

```go
type Options struct {
    PluginDirs   []string // hozo.toml の plugin_dirs のほかに、プラグインを探すディレクトリ（HOZO_PLUGIN_PATH と同じ）
    Vocabularies []string // Spec が足す設定の [hozo].vocabularies
}

// dir のプロジェクト（hozo.toml と .hozo）の、View の列。単位の順、その中は名前空間の辞書順
func Views(t testing.TB, dir string, opts Options) []*ir.View
// dir の直下の .hozo を、単位のないプロジェクトとして読んだ、仕様。dir の hozo.toml は、読まない
func Spec(t testing.TB, dir string, opts Options) *ir.Spec
```

- 仕様が検査を通らなければ、テストを落とす（`View` が一つもないときも）。
- プラグインを探すのは、プロジェクトの `plugin_dirs` と、`PluginDirs` だけ。ホームと、環境変数は、見ない（`docs/testing.md`「環境からの独立」）。
- 形は、約束しない（上の、外へ出すパッケージの決まりと同じ）。

リポジトリのルートの `tests/`（本体と、全部のプラグインを通すテスト。`docs/testing.md`「テストの置き場」）のための、段取りの口も持つ（決定 repo/D123）。どれも、読むだけか、置くだけ。`hozoc` を走らせる口は、置かない（そのテストは、実行ファイルで走らせる）。

```go
// 設定（hozo.toml）を、今の hozoc と同じ読み方で読む。problems が空でなければ、今の hozoc は、まだ読めない
func LoadConfig(path string) (cfg *Config, problems []string)             // Config: PluginDirs、Units（Index、Transpilers、Out）
// マニフェスト（hozo-plugin.toml）を、同じく読む
func LoadManifest(path string) (m *Manifest, problems []string)           // Manifest: Wasm、Transpilers（Name、Language、Base）
// 代役のプラグインの WASM を置く（ファイルも warning も返さない。tests/samples/README.md「飛ばす条件」）
func PlaceStandIn(t testing.TB, path string)
// 本体が決めている名前
const ConfigFile, ManifestFile, OutputsFile, PluginPathEnv, Protocol, StandInWasm
```

### `main/internal/source`

ファイルの集合と位置。

```go
type FileSet struct{ ... }
func (fs *FileSet) Add(path string, content []byte) FileID
type Span struct { File FileID; Start, End Offset }      // バイトのオフセット
func (fs *FileSet) Position(FileID, Offset) Pos          // 1 始まりの行・列（コードポイント）
func (fs *FileSet) Offset(FileID, Pos) Offset            // Position の逆。行の先頭は Add が作った行の表から引く（行数によらず一定の手間）
func (fs *FileSet) Path(FileID) string
func (fs *FileSet) Content(FileID) []byte
func (fs *FileSet) Len() int
```

IR の `Span`（行・列）は `Position` で作る。構文木はバイトのオフセットで持つ。行・列とオフセットの変換はこのパッケージだけが持つ: IR の `Span` やプラグインの `"file:line:col"` を診断の位置に戻すとき（`main/internal/check` の `FileSetLocator`、`main/internal/project` の `Locate`）も `Offset` を使い、自分では数えない。

### `main/internal/diag`

`main/docs/diagnostics.md` の `Diagnostic`、`Severity`、並べ替え（`Sort`）、text と JSON の表示。表示の形の持ち主はこのパッケージだけで、ほかのパッケージは診断を自分で文字列にしない。

```go
type Rendered struct { Severity, Code, Message, File string; Start, End *RenderedPos; Related []RenderedRelated; Data map[string]any }
                                                         // 表示する形にした診断（位置は行と列）。JSON にすると main/docs/diagnostics.md「json」の要素
type Report struct { Diagnostics []Rendered; Errors, Warnings int }   // 同「json」の全体
func Render(diags []Diagnostic, fs *source.FileSet) []Rendered
func NewReport(diags []Rendered) Report
func WriteRenderedText(w io.Writer, diags []Rendered) error           // 同「text」
func WriteText(w io.Writer, diags []Diagnostic, fs *source.FileSet) error   // Render して WriteRenderedText
func WriteJSON(w io.Writer, diags []Diagnostic, fs *source.FileSet) error   // Render して NewReport
func Count(diags []Diagnostic) (errors, warnings int)
```

`main/internal/app` の `Presenter` は、`main/spec/cli.hozo` の model `Diagnostic`（位置は既に行と列）を `Rendered` に写して `WriteRenderedText` と `Report` を使う（`main/internal/app`（パッケージ `app` の説明））。

### `main/internal/syntax/token`、`main/internal/syntax/ast`、`main/internal/syntax`

`main/docs/grammar.md`。

```go
// token
type Kind int                        // 予約語、記号、Ident、リテラル、DocComment、EOF
var Keywords map[string]Kind         // 予約語の一覧（main/docs/grammar.md「予約語」）。docs/testing.md の一致テストの元
var Contextual = []string{"field", "variant", "post", "put", "delete"}

// ast: 文法の非終端記号ごとの構造体。すべて Span を持つ。DocComment は付いた先の節が持つ
// syntax
func Parse(fs *source.FileSet, f source.FileID) (*ast.File, []diag.Diagnostic)
```

パーサーは再帰下降。誤りからの回復は、宣言の中なら次の `;` か `}` まで、ブロックの中なら次の `;` まで読み飛ばし、`SYNTAX` を一つ出して続ける。読めた宣言は `ast.File` に残す（`docs/requirements.md`「言語サーバー」の前提条件）。

### `main/internal/sema`

解決（`main/docs/resolve.md`）、型（`main/docs/types.md`）、正規化（`plugins/language/docs/ir.md`）。

```go
type Result struct {
    Program *ir.Program
    Refs    []Ref            // トークンの Span → 解決先。定義へジャンプとホバーが使う
    Diags   []diag.Diagnostic
}
type Ref struct { Span source.Span; Target Target }
type Target struct { Kind TargetKind; Decl string; Name string; Span source.Span }
// TargetKind: 宣言、フィールド、ユニオンのアーム、classify のケース、デコレータの Param、val、for の変数、op の引数、名前空間
func Analyze(fs *source.FileSet, files []*ast.File) *Result   // Op.Signature と Call.Bound は空のまま（main/internal/check が埋める）。設定は見ない
```

解決と型の誤りがあっても `Program` は作る。作れなかった宣言は落とす。解決できなかった参照（型、`throws` / `effects` の要素、デコレータの適用、呼び出しなど）は、IR に残さず、その参照を落とす（診断は RES-* で出ている）。未解決の印を IR に置くことはしていない。

### `main/internal/check`

`main/docs/check.md`。

```go
func Compute(p *ir.Program)                                  // Signature と Call.bound を埋める
type Locator func(ir.Span) (source.Span, bool)               // IR の行・列を FileSet のバイトの位置に戻す
func FileSetLocator(fs *source.FileSet) Locator
type Checker struct { Locate Locator }
func (c Checker) Check(p *ir.Program, cfg *config.Config) []diag.Diagnostic   // Compute を呼んでから規則を検査する。Locate が nil なら Span は nil で File だけ
func (c Checker) CheckUnsupported(p *ir.Program, ns string, files []string, unsupported []string) []diag.Diagnostic   // CFG-6。files は単位の in に合ったファイル、unsupported はマニフェストから
func (c Checker) CheckUninterpreted(p *ir.Program, ns string, files []string, interpreted map[string]bool) []diag.Diagnostic   // CFG-26。interpreted は、設定が解釈するデコレータ（すべての単位のトランスパイラの interprets と seams）
type Unit struct { Language, Base string; Seams map[string]string; Files []string }   // 設定の外で決まる単位の情報: 言語と基底の名前、単位の継ぎ目（デコレータの FQN → 宣言したトランスパイラ。どれもマニフェストから）と、in に合ったファイル
func (c Checker) CheckHomes(p *ir.Program, cfg *config.Config, units []Unit) []diag.Diagnostic   // CFG-22
func Views(p *ir.Program, cfg *config.Config, units []Unit) []map[string]*ir.View   // 単位ごと（cfg.Units と同じ順）の、出力する名前空間 → View
```

設定に関わる検査のうち、プログラムが要る CFG-10 は `Check` が（`cfg` を見て）出す。CFG-6 は `CheckUnsupported`、CFG-26 は `CheckUninterpreted`、CFG-22 は `CheckHomes`（`main/docs/config.md`「型の置き場」の表を写す）。

規則ごとに一つのファイル（`throws.go`、`bind.go`、…）。各関数のコメントに規則の ID。

### `main/internal/config`

`main/docs/config.md`。

```go
type Config struct { Root, Path string; Hozo HozoTable; Options map[string]map[string]any; Units []Unit }   // Options は、プロジェクト全体の [options.<名前>]（書かれたまま）
type Unit struct { Index int; In []string; Namespace string; Transpilers []string; Out string; Options map[string]map[string]any }   // [[emit]] 一つ。Index は何番目か（1 始まり）。In は省略なら nil。Options は [emit.options.<名前>] に、プロジェクト全体のオプションを混ぜたもの（main/docs/config.md「プロジェクト全体のオプション」。なければ空）
func Load(path string) (*Config, []diag.Diagnostic)        // CFG-7 / CFG-12 / CFG-17 / CFG-21 / CFG-24 はここで出る。Config は常に返す（既定値で補う。CFG-7 か CFG-12 の単位は Units に入れない）
func Find(startDir string) (string, bool)
func Default(root string) *Config                           // hozo.toml がないとき（Project.NoConfig）
func (c *Config) Covering(namespace string) []int           // 名前空間を対象にする単位（Units の添字、設定の順）。CFG-13（main/docs/config.md「単位の対象」）
func (c *Config) Dir(unit int, namespace string) string     // Dir(U, N)。ルートからの相対パス
func (c *Config) UnitNamespaces() []string                  // 単位の namespace（重複なし、辞書順）。CFG-10 のため
func CleanRel(p string) string                              // ルートからの相対パスを比べられる形に（/ 区切り、./ や余分な / を除く。ルートは ""）
func Under(a, dir string) bool                              // 相対パス a が dir の下（真に深い）か。CFG-17、PLG-1、.hozoc-outputs.json の判定
```

ルートからの相対パスの正規化と「下にあるか」の判定はこのパッケージだけが持つ（`out`、`plugin_dirs`、glob、書き出すファイルのパス、`.hozoc-outputs.json` のパスのどれも `CleanRel` を通す）。

設定に関わる検査（CFG-*）を出すパッケージは、何が要るかで分かれる:

| 規則 | 出すパッケージ | 要るもの |
|---|---|---|
| CFG-7、CFG-12、CFG-17、CFG-21、CFG-24 | `main/internal/config`（`Load`） | `hozo.toml` だけ |
| CFG-10 | `main/internal/check`（`Check`） | プログラム（名前空間） |
| CFG-6 | `main/internal/check`（`CheckUnsupported`。呼ぶのは `main/internal/project`） | プログラムと、マニフェストの `unsupported` |
| CFG-26 | `main/internal/check`（`CheckUninterpreted`。呼ぶのは `main/internal/project`） | プログラムと、すべての単位のトランスパイラの、マニフェストの `interprets` と `seams` |
| CFG-22 | `main/internal/check`（`CheckHomes`。呼ぶのは `main/internal/project`） | プログラムと、単位ごとの基底と `in` に合ったファイル |
| CFG-14〜CFG-16、CFG-18〜CFG-20、CFG-23 | `main/internal/project` | マニフェストと、読んだファイル |
| CFG-5 と、設定なしで `emit` したときの CFG-7 | `main/internal/app` | 書き出すファイルの一覧 |

設定なし（`Project.NoConfig`）のときは、`main/internal/project` が CFG-* をまとめて除く。

### `main/internal/vocab`

`main/docs/vocab.md`「読み込み」。プラグインの語彙を、`PluginFiles(plugin, dir, rels)` / `AddPluginTo` で読む。パスは `hozo:plugin/<プラグイン名>/<相対パス>`。hozoc が同梱する語彙は、ない（決定 main/D294）。テストの補助は `main/internal/vocab/vocabtest`。

### `main/internal/plugin`

ホスト側。`plugins/language/docs/plugin-protocol.md`。

```go
type Manifest struct{ ...; Transpilers []Transpiler; Read Read; Coverage Coverage }   // Coverage.Enabled は [coverage] enabled。Read.Namespaces は [read] の namespaces（空でなければ、語彙のプラグイン: HasRead）
type Transpiler struct { Name, Language string; Requires, Unsupported, Seams, Interprets, RequiresVocabulary []string }  // [[transpiler]] 一つ。Requires が空なら基底。Seams は継ぎ目を要るデコレータの FQN。Interprets は、解釈するデコレータの FQN（Seams のものを除く。合わせたものは Interpreted()）。RequiresVocabulary は、語彙のプラグインを要る語彙の名前空間
func LoadManifest(path string) (*Manifest, []diag.Diagnostic)                           // MAN-2 / MAN-4
type Plugin struct { Name, Dir string; Manifest *Manifest; Mismatch []diag.Diagnostic } // 入っているプラグイン一つ。Dir は絶対パス。Mismatch は MAN-2（使うときにだけ報告する）
type SearchEnv struct { PluginPath, Home string }                                       // 探索が見るプロジェクトの外の場所（HOZO_PLUGIN_PATH の値、ホーム）。呼ぶ側が渡す。零値なら plugin_dirs だけ
func Discover(cfg *config.Config, env SearchEnv) ([]*Plugin, []diag.Diagnostic)         // 入っているプラグインのすべて（plugins/language/docs/plugin-protocol.md「探索」の順）。MAN-3 / MAN-4。プロセスの環境は読まない
func (m *Manifest) WasmPath(dir string) string                                          // マニフェストの wasm を、マニフェストのディレクトリ dir からのパスにしたもの
type Runner struct { Stderr io.Writer; Context context.Context; CacheDir string }       // Context で、動いているプラグインを止める（止める口を持つ Context を渡した起動だけが、途中で止められる形の WASM で動き、遅い）。CacheDir は、機械の言葉に直したものの置き場（"" なら、os.UserCacheDir の下の hozo）
func (r Runner) Run(name, wasm string, req any, resp any) error                         // WASM のファイル wasm を、サンドボックスの中で動かして、JSON をやり取り（plugins/language/docs/plugin-protocol.md「起動」）。name は、プラグインの名前。resp が *sdk.EmitResponse か *sdk.CoverageResponse なら応答の形も確かめる（同「応答の形」）
func MountForTest(wasm, dir string) (undo func())                                       // テストだけの口: wasm のプラグインに、dir を見せる（docs/testing.md「環境からの独立」）。テストのプロセスでなければ panic
var ErrCrashed, ErrMalformedOutput error                                                // errors.Is で判定。*PluginError は exit 2 の code を持ち、MAN-2 / MAN-5 の診断にする
```

### `main/internal/project`

一度の解析のすべて。CLI と言語サーバーの共通の入口。

```go
type Project struct {
    Config  *config.Config          // 設定なしなら既定値で、NoConfig が true
    NoConfig bool
    Files   *source.FileSet
    Sema    *sema.Result
    Plugins []*plugin.Plugin         // 入っているプラグイン（main/internal/plugin.Discover）
    Units   []Unit                   // 解決した単位（Config.Units と同じ順）
    Diags   []diag.Diagnostic        // 解析・解決・検査・設定と、プラグインの診断（emit の errors と warnings）のすべて。並べ替え済み
    Readers []*plugin.Plugin         // 頼む語彙のプラグイン（plugins/language/docs/plugin-protocol.md「語彙のプラグイン」: 仕様が、その語彙を使っている。名前の辞書順）。protocol の合わないものも含む
    Answers []Answer                 // プラグインから受け取った答え（`main/spec/cli.hozo` の `check` の手順の 4）。単位の設定の順、名前空間の IR の順、transpilers に書いた順。起動しなかったら、空
}
type Answer struct { Unit int; Namespace string; Transpiler Transpiler; Response *sdk.EmitResponse }   // トランスパイラ一つの、出力一つ（Units の添字と、名前空間）への答え
type Unit struct { *config.Unit; Language, Base string; Transpilers []Transpiler; Seams map[string]string; Files []string }   // 言語、基底の名前（CFG-20 なら空）、解決できたトランスパイラ、単位の継ぎ目（デコレータの FQN → 宣言したトランスパイラ。CFG-23 なら、設定の順で最初のもの）、in に合ったファイル（語彙のファイルを含む）
type Transpiler struct { Name string; Plugin *plugin.Plugin; Decl *plugin.Transpiler }
type Options struct {
    Root, ConfigPath string          // hozo.toml を探し始めるディレクトリと、--config / HOZO_CONFIG
    Overlay map[string][]byte        // ディスクの代わりに使う内容（言語サーバーの開いている文書）
    Stderr io.Writer; CacheDir string // プラグインの標準エラーの流し先と、WASM を、機械の言葉に直したものの置き場（HOZO_CACHE_DIR。"" なら、ふだんの置き場）
    PluginPath, Home string          // プラグインの探索が見るプロジェクトの外の場所（main/internal/plugin.SearchEnv）。空なら探さない
    NoPlugins bool                   // プラグインを、起動しない（`main/spec/cli.hozo` の `check` の手順の 4 を、しない）。仕様を読み直すだけの呼び出しと、言語サーバーの解析（`main/spec/lsp.hozo` の `Requirement.PluginDiagnostics`）
    Context context.Context          // プラグインの起動を、やめさせる口（言語サーバーの、裏の check）。nil なら、やめさせない。動いているプラグインも、その場で止まり（plugins/language/docs/plugin-protocol.md「起動」）、やめたら、Project.RunErr が、その誤り
}
func LoadWith(opts Options) *Project                                            // 解析の本体。NoConfig なら CFG-* の診断を除く
func Load(root string, configPath string, overlay map[string][]byte) *Project   // LoadWith の短い形。プラグインは plugin_dirs だけから探し、起動しない
func (p *Project) Errors() int
func (p *Project) Views() []map[string]*ir.View                                 // 単位ごとの、出力する名前空間 → View（main/internal/check.Views）
func (p *Project) Spec() *ir.Spec                                               // 仕様の、出力に依らない部分（plugins/language/docs/ir.md「まとめた形」の Spec）。read の要求に入れる。単位がなければ、namespaces は空
func (p *Project) Covered(unit int) []string                                    // 単位の対象の名前空間（Program の順。in で出力しなくなったものも含む）
func (p *Project) ManifestPath(pl *plugin.Plugin) string                        // 診断の File に使う形のマニフェストのパス
func (p *Project) Locate(at string) (*source.Span, string)                      // プラグインの at（FQN か "file:line:col"）を診断の位置に
func (p *Project) Answer(unit int, namespace, transpiler string) *sdk.EmitResponse    // 単位 unit（Units の添字）の、名前空間 namespace の出力への、トランスパイラ transpiler の答え。なければ nil
func (p *Project) PluginDiagnostic(plugin string, d sdk.Diagnostic) diag.Diagnostic   // プラグインの診断（emit の errors）を診断に
func (p *Project) PluginWarning(transpiler string, w sdk.Warning) diag.Diagnostic     // トランスパイラの warning を PLUGIN の診断に
```

`hozoc` の検査の op `check`（`main/internal/app`。`hozoc build` と `hozoc tests` が、はじめに呼ぶ）と言語サーバー（`main/internal/lsp`）は `LoadWith` を呼ぶ。`Project` は `Root`、`Sources`、`RunErr`（プラグインが `Crashed` / `MalformedOutput` で終わったときの誤り）も持つ。`Covered` 以下の六つは、`main/internal/app` が `emit` の手順（`main/spec/cli.hozo` の `write`）で使うためのもの。

### `main/internal/testmap`

テストの対応表と、カバレッジの「実行された行」の突き合わせ（`main/spec/cli.hozo` の `confirmTests` の手順の 2 と 5）。言語も、カバレッジの形も、知らない。診断は作らない（`main/internal/app` が、結果から作る）。

```go
func IsMap(path string) bool                                          // 名前が hozo-tests.<…>.json か
func Parse(file sdk.File, transpiler string, files map[string]bool) (*sdk.TestMap, error)   // 形を確かめて読む。違えば error（PLG-4 の文面）。files は、同じ応答の files の path
type Test struct { Transpiler string; sdk.RequiredTest }                  // 求めるテスト一つ
type Status int                                                       // Ran / NotRun（測ったが、行が実行されていない）/ Unmeasured（カバレッジが、そのファイルを測っていない）
func Match(tests []Test, covered []sdk.CoveredFile) []Status          // tests と同じ長さ、同じ順
```

### `main/internal/app`

持ち主は、パッケージ `app` の説明（`main/internal/app/app.go`）。葉の op と状態の単位の実装を持つ `App`（`*App` が生成した `compiler.Leaves` を満たし、`Sources()` / `Config()` / `Outputs()` / `OutputsSync()` が状態の単位の実装を返し、`Usecases()` がそれらを `compiler.New` に渡し、`Ops()` が、その結果を、コマンドの行の `New` に渡す。状態に触れる `read outputChanges` と効果 `syncOutputs` は、`Outputs()` と `OutputsSync()` が返す単位のメソッド）と、`cli.Presenter`（`main/internal/gen/hozo/cli/cli`）の実装 `Presenter`。引数の解釈は持たない（生成した `cli.Main`）。入口の `Main(ctx, a, args, env, stdout, stderr)` は、`cli.Main` を呼ぶ前に、古い名前のコマンド（`check`、`emit`）を見て、新しい書き方を示す（`Renamed(args)` が、その文を返す。`main/spec/cli.hozo` の `build` の説明の「古い名前」）。`App` はプロセスの環境を自分で読まない: ホームディレクトリは `App.Home`（`main/cmd/hozoc` が入れる）、環境変数は `main/spec/cli.hozo` の入力のフィールドで届く。特定の言語のコードは持たない: トランスパイラを起動し、返ったファイルを書き出すだけ（`main/spec/cli.hozo` の `write`）。

### `main/internal/lsp`

振る舞いの持ち主は `main/spec/lsp.hozo` の `hozo.lsp.server.Requirement`。`func Serve(in io.Reader, out io.Writer, opts Options) error`。`Options` は `Root`、`ConfigPath`、`Log` と、`main/internal/project.Options` にそのまま渡す `CacheDir`、`PluginPath`、`Home`。`main/internal/lsp/jsonrpc`（`Content-Length` 付きの JSON-RPC 2.0 の読み書き）と `main/internal/lsp/protocol`（LSP の型のうち使うもの）は、このパッケージの中だけで使う。

### `plugins/<名前>`

Go のプラグインは、どれも同じ形: `main` パッケージが `sdk.Main(<中身>.Handler{})` を呼び、中身（`View` の読み取り、検査、ファイルの生成）は `plugins/<名前>/internal/<パッケージ>` に置く。

| プラグイン | 文書 | 中身 |
|---|---|---|
| `plugins/go` | `plugins/go/spec/go.hozo` | `internal/gobase`: 形は `plugins/go/golang` で求め、ファイルのテキストを作る。GO-* |
| `plugins/go-valid` | `plugins/go-valid/spec/go-valid.hozo` | `internal/govalid`: `validate.go`。GOVALID-* |
| `plugins/go-sqlite` | `plugins/go-sqlite/spec/go-sqlite.hozo` | `internal/gosqlite`: `db.go`。表、列、`read` と効果は、`plugins/db/dbvocab` の `ReadNamespace` で読む。GOSQL-* |
| `plugins/go-http` | `plugins/go-http/spec/go-http.hozo` | `internal/gohttp`: 入口のパッケージの `http.go` と、テストのパッケージの `http.go`。GOHTTP-* |
| `plugins/http` | `plugins/http/docs/plugin-http.md`、`plugins/http/spec/http.hozo`（通信の上の形） | 語彙のプラグイン: `main` が `sdk.Main(sdk.ReadOnly(…))` を呼び、`plugins/http/httpvocab` の `Check` の診断を返す。HTTP-* |
| `plugins/valid` | `plugins/valid/docs/plugin-valid.md`、`plugins/valid/spec/valid.hozo`（制約の意味） | 語彙のプラグイン: 同じ形で、`plugins/valid/validvocab` の `Check` の診断を返す。VALID-* |
| `plugins/db` | `plugins/db/docs/plugin-db.md`、`plugins/db/spec/db.hozo`（保存の上の約束） | 語彙のプラグイン: 同じ形で、`plugins/db/dbvocab` の `Check` の診断を返す。DB-* |
| `plugins/go-cli` | `plugins/go-cli/spec/go-cli.hozo`、`plugins/go-cli/docs/plugin-go-cli.md`（受け付けない書き方と診断） | `internal/gocli`: `cli/cli.go`。CLI-* |
| `plugins/go-design` | `plugins/go-design/spec/go-design.hozo`、`plugins/go-design/docs/plugin-go-design.md`（受け付けない書き方） | `internal/godesign`: テストのパッケージの `design.go`。GODESIGN-* |

## 生成するもの

| 元 | 生成物 | 道具 |
|---|---|---|
| `plugins/language/spec/ir.hozo` の `language.ir`（IR の構造。プロジェクト `plugins/language/hozo.toml` の単位。決定 language/D101、repo/D120） | `plugins/language/go/ir/types.go`、`plugins/language/go/ir/doc.go`（と、置き場の一覧 `plugins/language/go/ir/.hozoc-outputs.json`）。`ir/` の、ほかのファイルは、手で書いたもの | `tools/selfgen`（`make generate`。下の「自己生成の手順」） |
| `plugins/language/spec/plugin.hozo` の `language.plugin`（プラグインとのやり取りの形。同じプロジェクトの単位。決定 language/D108、repo/D120） | `plugins/language/go/plugin/types/**`、`plugins/language/go/plugin/types.go`、`plugins/language/go/plugin/ops.go`、`plugins/language/go/plugin/doc.go`、`plugins/language/go/plugin/plugintest/**`（と、置き場の一覧 `plugins/language/go/plugin/.hozoc-outputs.json`）。`plugin/` の、ほかのファイルと、その下のパッケージ（`golang/` など）は、手で書いたもの | 同じ |
| `ir` と `plugin` の型 | `plugins/language/schema/ir.schema.json`（`Program` / `View` と、`$defs` にプロトコルの要求と応答） | `plugins/language/internal/tools/irschema`（`cd plugins/language && go generate ./schema/...`。構造体は reflect で写し、union のアームと、決まった値は、`ir` の型が登録した表（`runtime.JSONUnionOf`、`JSONConstsOf`）から読む。手で持つ表は、ない） |
| `token.Keywords` | `editors/vscode/syntaxes/hozo.tmLanguage.json`（予約語の部分は `token.Keywords` から、それ以外は道具の中の表から） | `main/internal/tools/tmgrammar`（`cd main && go generate ./internal/tools/tmgrammar`） |
| `main/spec/cli.hozo`（と、それが指す、`main/spec/` の `*.hozo`） | `main/internal/gen/hozo/compiler/**`、`main/internal/gen/hozo/cli/**` | `tools/selfgen`（`make generate`。下の「自己生成の手順」） |
| `main/spec/lsp.hozo` の `hozo.lsp.server`（言語サーバー自身の要求。本体の `main/hozo.toml` の三つ目の単位。決定 main/D296） | `main/internal/gen/hozo/lsp/server/**` | 同じ |
| `plugins/go/spec/go.hozo`（go 自身の要求。`plugins/go/hozo.toml` のプロジェクト。決定 go/D63） | `plugins/go/internal/spec/**` | 同じ |
| `plugins/go-cli/spec/go-cli.hozo`（go-cli 自身の要求。`plugins/go-cli/hozo.toml` のプロジェクト。決定 go-cli/D4） | `plugins/go-cli/internal/spec/**` | 同じ |
| `plugins/go-design/spec/go-design.hozo`（go-design 自身の要求。`plugins/go-design/hozo.toml` のプロジェクト。決定 go-design/D10） | `plugins/go-design/internal/spec/**` | 同じ |
| `plugins/go-http/spec/go-http.hozo`（go-http 自身の要求）と `plugins/http/spec/http.hozo`（語彙 http の約束。`plugins/go-http/hozo.toml` のプロジェクトが、設定の `vocabularies` で読む。決定 http/D18） | `plugins/go-http/internal/spec/**` | 同じ |
| `plugins/go-sqlite/spec/go-sqlite.hozo`（go-sqlite 自身の要求）と `plugins/db/spec/db.hozo`（語彙 db の約束。`plugins/go-sqlite/hozo.toml` のプロジェクトが、設定の `vocabularies` で読む。決定 db/D21） | `plugins/go-sqlite/internal/spec/**` | 同じ |

生成物はコミットする。CI で生成し直して差分がないことを確かめる（`docs/testing.md`「生成物の一致」）。

生成せずに手で写すものは、写しが合っていることをテストで確かめる: `main/docs/cli.md` に埋め込んだ `main/spec/cli.hozo` と `main/hozo.toml`（`docs/testing.md`「コーパス」）。

### 自己生成の手順

自己生成は、プロジェクトを生成し直す: 本体（`main/hozo.toml`。出力先は `main/internal/gen/hozo/compiler`、`main/internal/gen/hozo/cli`、`main/internal/gen/hozo/lsp/server`）と、プラグインのプロジェクト（`plugins/<名前>/hozo.toml`。出力先は `plugins/<名前>/internal/spec`。語彙のプラグイン `language` だけは、出力先が `plugins/language/go/ir` と `plugins/language/go/plugin`）。出力先（以下、「置き場」）のうち、`main/internal/gen/hozo/compiler` と `main/internal/gen/hozo/cli` は `main/cmd/hozoc` が import するパッケージなので、hozoc がそこへ直に書くと、プラグインの不具合でコンパイルできない Go が出たときに hozoc 自身がビルドできなくなり、生成し直すこともできなくなる。そうならないように、`make generate`（`go generate` の後に、`tools/selfgen` を走らせる）は、置き場に、コンパイルできると確かめたものしか置かない。

1. 今のソース（今の置き場を含む）で `hozoc` を一時ディレクトリにビルドする（`main/` で）。使うプラグイン（`plugins/` の `go`、`go-valid`、`go-cli`、`go-design`）を、WASM にビルドして、それぞれのディレクトリの `plugin.wasm` に置く（`docs/testing.md`「プラグインの WASM」）。
2. プロジェクトごとに、別の一時ディレクトリに、リポジトリの中身を写す: 置き場への道の上のディレクトリだけを本物のディレクトリにし、仕様の置き場（`main/spec`、`plugins/<名前>/spec`）は中のファイルを複製し（`sources` の glob は、シンボリックリンクに合わない）、ほかをシンボリックリンクで足す（置き場そのものは足さない。`plugins` や `main` を丸ごとリンクすれば、hozoc が、確かめる前のものを、リポジトリに直に書く）。写した先の、プロジェクトのルート（`main`、`plugins/<名前>`）で、1 の `hozoc build` を走らせる（`tests/generated_test.go` と同じ組み立て。import パスは、`hozo.toml` の `[options.go]` の `module` から決まるので、リポジトリで生成したときと同じになる）。プラグインの探索が見るプロジェクトの外の場所（`HOZO_PLUGIN_PATH`、ホーム）は空にして、生成物が実行する人の環境に左右されないようにする。WASM を、機械の言葉に直したものの置き場（`HOZO_CACHE_DIR`）は、ホームを空にする前の、もとの場所を渡す（生成のたびに、直し直さないように。答えは、変わらない）。
3. 生成した置き場の中身を、写した先の、そのプロジェクトのモジュールで `go vet` に通し、次に、リポジトリの今のものの代わりに置いたつもりで（`go build -overlay`。ディスクの上の置き場には触れない）、それを使う側を、使う側のモジュールで `go build` する（本体は、`main` の、生成物と `main/internal/app` と `main/cmd/hozoc`。プラグインのプロジェクトは、そのプラグインのモジュールの全部。`language` は、`language` を `require` するモジュールの、全部）。
4. 3 が通ったときだけ、置き場の中身を生成したものに置き換える（なくなったファイルは消し、同じ内容のファイルには触れない）。通らなければ何も変えず、生成したものを残した一時ディレクトリの場所を示して失敗する。

- **手で書いたファイルも置いてある置き場**（`plugins/language/go/ir`）では、生成物は、置き場の一覧（`.hozoc-outputs.json`）が並べるファイルと、一覧そのものだけ。3 と 4 で、置き換えるのも、消すのも、それだけで、ほかのファイルには、触れない。2 では、hozoc が生成物を書いた後に、リポジトリの、手で書いたファイルを、隣に複製する（3 の vet が、パッケージの全体を見る）。`language` の生成物は、ほとんどのモジュールが使うので、3 でビルドするのは、`language` を `require` するモジュールの、全部。

- 生成は不動点: 生成し直した直後にもう一度 `make generate` しても、何も変わらない。置き換えた後の `hozoc build` も同じ内容を書く。
- `main/` で `go run ./cmd/hozoc build` を直に走らせれば、確かめずに置き場へ書く。生成器を変えている間は `make generate` を使う。
- 置き場が壊れて 1 のビルドが通らないときは、`main/internal/gen/` を git で元に戻してからやり直す。`tools/selfgen` は、自分のモジュールで、ほかのモジュールを使わないので、そのときも動く。

この節の細部は、決定 repo/D112、go-http/D23、repo/D121 が決めた。
