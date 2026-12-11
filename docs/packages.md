# Go のパッケージ

## この文書が決めること

リポジトリのディレクトリと、Go のモジュールとパッケージの切り方、依存の向き、生成するもの。リポジトリの構成の持ち主はこの文書。パッケージごとの責務と主な API の持ち主は、そのパッケージの持ち主の `docs/packages.md`（「パッケージ」の表。決定 REPO_ADR128）。

## ディレクトリ

```
hozo.toml              リポジトリ全体の決定の記録を読むプロジェクト（単位は、ない。spec/decisions/README.md）
spec/decisions/        リポジトリ全体の決定の記録と、決定の置き場と番号の決まり（README.md）
<持ち主>/spec/decisions/  持ち主ごとの決定の記録（main/、plugins/<名前>/、editors/vscode/、web/ide/、cli/、apps/<ツール>/ の下。fs のほかの、どのプラグインにもある）。仕様を持たない持ち主には、読むためのプロジェクト hozo.toml も
web/ide/               IDE のフロントエンド（画面。決定 REPO_ADR167）の設計: 場のユースケース（spec/ide.hozo）と、決定の記録（spec/decisions/）。単位のない hozo.toml
Makefile               build / generate（「自己生成の手順」）/ vet / test / tidy。モジュールごとに回す（「モジュール」）
Cargo.toml             作り直す hozoc の Rust のクレートを束ねる workspace（「Rust のクレート」）。Cargo.lock は、その依存の版
cli/                   作り直す hozoc のコマンドライン（実行ファイル hozoc）。Hozo のプロジェクトで、Rust のクレート（形は、次の行と同じ。決定 REPO_ADR175）
apps/<ツール>/         作り直す hozoc のツール（common: ツールどうしが使う型、config: 設定、analyzer: IR 生成。決定 REPO_ADR143、REPO_ADR174）。
                       Hozo のプロジェクト（hozo.toml、spec/<ツール>.hozo、spec/decisions/）で、Rust のクレート（Cargo.toml、src/）。
                       src/generated/ は、仕様からの生成物で、ほかの src/ と tests/ は、人が書く（決定 REPO_ADR175）
main/                  hozoc 本体。Go のモジュール github.com/mew-ton/hozo/main で、Hozo のプロジェクト（main/hozo.toml）
main/hozo.toml         hozoc 自身の設定（main/docs/cli.md）
main/spec/             hozoc 自身の仕様（cli.hozo。main/docs/cli.md）と、設計だけのファイル、本体の決定の記録（decisions/。spec/decisions/README.md）
main/hozotest/         プラグインの統合テストの補助（外へ出す。本体が外へ出す、ただ一つのパッケージ）: 小さなプロジェクトを解析して、hozoc がプラグインに渡すのと同じ入力を返す
main/tests/            本体のテスト（パッケージ tests。テストのファイルだけ。docs/testing.md「テストの置き場」）。rules/ と corpus/ は、その入力
main/tests/corpus/view/plugins/view-dump/   テスト用のプラグイン（main パッケージ。docs/testing.md「コーパス」）
main/cmd/hozoc-old/         CLI の main（今の実装。名前は決定 REPO_ADR154）。app.App の Ops()（実装を compiler.New に渡したもの）と app.Presenter を、生成した cli.Main に渡すだけ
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
plugins/cli/clivocab/        語彙 cli の、言語に依らない使い方の検査（外へ出す）
plugins/<name>/        プラグイン。一つのディレクトリが、一つの WASM（main パッケージをビルドした plugin.wasm。リポジトリには入れない）と hozo-plugin.toml（提供するトランスパイラの一覧を持つ）
plugins/go/            Go の基底のプラグイン（main。中身は internal/gobase/）。それ自体が一つの Hozo のプロジェクト（hozo.toml と spec/go.hozo: go 自身の要求）で、internal/spec/ はその生成物（テストのパッケージ gobasetest の、要求のテストの入れ物の口）
plugins/rust/          Rust の基底のプラグイン（main。中身は internal/rustbase/。Go で書き、WASM にする。決定 REPO_ADR153）。それ自体が一つの Hozo のプロジェクト（hozo.toml と spec/rust.hozo: rust 自身の要求）で、internal/spec/ はその生成物（テストのパッケージ rustbasetest の、要求のテストの入れ物の口）
plugins/rust/runtime/  生成した Rust のコードが使うクレート hozo-runtime（外へ出す。下の「Rust のクレート」）
plugins/rust/rustlang/ Rust の基底の形の規則: 名前、置き場、型の書き方、テストの対応表の作り方（TestMap）（外へ出す）
plugins/rust/rusttest/ 相乗りの統合テストの道具: 出力を Rust のクレートに組み、cargo に掛ける（外へ出す。テストのファイルだけが import する）
plugins/go-valid/      go-valid プラグイン（main。中身は internal/govalid/）。それ自体が一つの Hozo のプロジェクト（spec/go-valid.hozo: go-valid 自身の要求）で、internal/spec/ はその生成物
plugins/rust-valid/    rust-valid プラグイン（main。中身は internal/rustvalid/。Rust の基底 rust に相乗りし、Go で書き、WASM にする。決定 REPO_ADR153）。それ自体が一つの Hozo のプロジェクト（hozo.toml と spec/rust-valid.hozo: rust-valid 自身の要求）で、internal/spec/ はその生成物（テストのパッケージ rustvalidtest の、要求のテストの入れ物の口）
plugins/rust-design/   rust-design プラグイン（main。中身は internal/rustdesign/。Rust の基底 rust に相乗りし、Go で書き、WASM にする。決定 RUSTDESIGN_ADR7）。それ自体が一つの Hozo のプロジェクト（hozo.toml と spec/rust-design.hozo: rust-design 自身の要求）で、internal/spec/ はその生成物（テストのパッケージ rustdesigntest の、要求のテストの入れ物の口）
plugins/rust-cli/      rust-cli プラグイン（main。中身は internal/rustcli/。Rust の基底 rust に相乗りし、Go で書き、WASM にする。決定 REPO_ADR153）。それ自体が一つの Hozo のプロジェクト（hozo.toml と spec/rust-cli.hozo: rust-cli 自身の要求）で、internal/spec/ はその生成物（テストのパッケージ rustclitest の、要求のテストの入れ物の口）
plugins/go-sqlite/     go-sqlite プラグイン（main。中身は internal/gosqlite/）。それ自体が一つの Hozo のプロジェクト（spec/go-sqlite.hozo: go-sqlite 自身の要求）で、internal/spec/ はその生成物
plugins/go-http/       go-http プラグイン（main。中身は internal/gohttp/）。それ自体が一つの Hozo のプロジェクト（hozo.toml と spec/go-http.hozo: go-http 自身の要求。spec/runtime.hozo は補助の設計）で、internal/spec/ はその生成物（テストのパッケージ gohttptest の、要求のテストの入れ物の口）
plugins/http/          語彙のプラグイン http（main。中身は、公開のライブラリ plugins/http/httpvocab）と、それが配る語彙のファイル spec/http.hozo（語彙 http の宣言と解説、実装するトランスパイラが満たす約束。`main/docs/vocab.md`「語彙のプラグインが配る語彙」）。go-http と同じく、それ自体が一つの Hozo のプロジェクト（hozo.toml と spec/requirements.hozo: 語彙 http の、使い方の決まり。配らない）で、internal/spec/ はその生成物（テストのパッケージ httptest の、要求のテストの入れ物の口）
plugins/valid/         語彙のプラグイン valid（main。中身は、公開のライブラリ plugins/valid/validvocab）と、それが配る語彙のファイル spec/valid.hozo（語彙 valid の宣言と解説、実装するトランスパイラが満たす約束。`main/docs/vocab.md`「語彙のプラグインが配る語彙」）。go-http と同じく、それ自体が一つの Hozo のプロジェクト（hozo.toml と spec/requirements.hozo: 語彙 valid の、使い方の決まり。配らない）で、internal/spec/ はその生成物（テストのパッケージ validtest の、要求のテストの入れ物の口）
plugins/db/            語彙のプラグイン db（main。中身は、公開のライブラリ plugins/db/dbvocab）と、それが配る語彙のファイル spec/db.hozo（語彙 db の宣言と解説、実装するトランスパイラが満たす約束。`main/docs/vocab.md`「語彙のプラグインが配る語彙」）。go-http と同じく、それ自体が一つの Hozo のプロジェクト（hozo.toml と spec/requirements.hozo: 語彙 db の、使い方の決まり。配らない）で、internal/spec/ はその生成物（テストのパッケージ dbtest の、要求のテストの入れ物の口）
plugins/design/        語彙のプラグイン design: 語彙 prd（設計の図の語彙）のファイル spec/prd.hozo と、語彙 adr（決定の記録の語彙）のファイル spec/adr.hozo を配る。本体（main と WASM）は、持たない
plugins/browser/       語彙のプラグイン browser: 語彙 browser のファイル spec/browser.hozo を配る。本体は、持たない
plugins/fs/            語彙のプラグイン fs: 語彙 fs のファイル spec/fs.hozo を配る。本体は、持たない
plugins/cli/           語彙のプラグイン cli（main。中身は、公開のライブラリ plugins/cli/clivocab）と、それが配る語彙のファイル spec/cli.hozo（語彙 cli の宣言と解説、実装するトランスパイラが満たす約束。`main/docs/vocab.md`「語彙のプラグインが配る語彙」）。go-http と同じく、それ自体が一つの Hozo のプロジェクト（hozo.toml と spec/requirements.hozo: 語彙 cli の、使い方の決まり。配らない）で、internal/spec/ はその生成物（テストのパッケージ clitest の、要求のテストの入れ物の口）
plugins/go-cli/        go-cli プラグイン（main。中身は internal/gocli/）。それ自体が一つの Hozo のプロジェクト（hozo.toml と spec/go-cli.hozo: go-cli 自身の要求）で、internal/spec/ はその生成物（テストのパッケージ goclitest の、要求のテストの入れ物の口）
plugins/go-design/     go-design プラグイン（main。中身は internal/godesign/）。それ自体が一つの Hozo のプロジェクト（hozo.toml と spec/go-design.hozo: go-design 自身の要求）で、internal/spec/ はその生成物（テストのパッケージ godesigntest の、要求のテストの入れ物の口。作るのは、go-design 自身）
plugins/language/schema/     IR の JSON スキーマ（go generate の置き場のパッケージ schema。作る道具は plugins/language/internal/tools/irschema/）
editors/vscode/        VS Code 拡張（syntaxes/ は TextMate の文法。Go のパッケージではない）
tools/selfgen/         自己生成の道具（make generate。自分の Go のモジュール）
tools/secretlint/      CI の秘密の検出（SecretLint）の、版を固めた package.json と、設定（docs/testing.md「CI」）
tests/                 リポジトリ全体の決まりを確かめるテストと、本体と、全部のプラグインを通すテスト（サンプル。パッケージ tests。テストのファイルだけ。自分の Go のモジュール。docs/testing.md「テストの置き場」）
tests/samples/<名前>/  サンプル（仕様と、手で書いた完成したコードの組。tests/samples/README.md）。自分の go.mod を持つ、このリポジトリの外のモジュール（module は example.com/...）
                       サンプルが自分で持つプラグイン（tests/samples/<名前>/plugins/<name>/。マニフェスト、語彙、main）も、サンプルのモジュールの中
docs/                  設計文書のうち、どれか一つの持ち物でないもの。ほかは、持ち主の docs/（main/docs/、plugins/<name>/docs/、editors/vscode/docs/。docs/README.md「文書の置き場」）
```

- **仕様を持つ Hozo のプロジェクト（`main` と、トランスパイラのプラグイン）は、仕様を、そのプロジェクトの `spec/` の下に置く**（決定 REPO_ADR117）。その `hozo.toml` の `sources` は、`spec/**/*.hozo` 一つ。決定の記録は、持ち主ごとのプロジェクトの `spec/decisions/`（`spec/decisions/README.md`「持ち主と置き場」）。仕様を持たない持ち主（リポジトリのルート、`editors/vscode/`、語彙のプラグイン design、browser）には、決定を読むだけのプロジェクト（単位のない `hozo.toml`。`sources` は `spec/decisions/**/*.hozo`）がある。`web/ide/` のプロジェクトも、単位を持たず、`sources` で、設計（`spec/ide.hozo`）と決定を読む（`sources` は `spec/**/*.hozo`）。語彙のプラグイン http、db、valid、cli のプロジェクトは、単位を持ち、`sources` で、自分の要求（`spec/requirements.hozo`。語彙の使い方の決まり。決定 LANG_ADR111）と、決定を読む: 同じ `spec/` にある語彙のファイルは、`sources` に並べず、`vocabularies` で読む（語彙の名前空間は、仕様からは足せない: RES_REQ8）。語彙のプラグイン language のプロジェクトは、単位を持つが、仕様のファイルを語彙として読むので、`sources` が読むのは、決定だけ（`plugins/language/hozo.toml`）。トランスパイラを提供するプラグインの語彙のファイル（マニフェストの `vocabulary` が名指しする。今は、ない）は、そのプラグインのプロジェクトの仕様ではないので、`spec/` の外に置く。語彙のプラグイン（プロジェクトは、語彙のファイルを、`sources` では読まない）の語彙のファイルは、`spec/` に置く（`plugins/http/spec/http.hozo` など）。

この節の細部は、決定 MAIN_ADR263、MAIN_ADR271、REPO_ADR117 が決めた。

## モジュール

リポジトリのルートは、Go のモジュールではない（`go.mod` を持たない）。Go のモジュールは、下の表の、それぞれのディレクトリ（決定 REPO_ADR121）。`go build ./...` などは、モジュールのディレクトリで走らせる。全部を回すのは `make build` / `make vet` / `make test`（`Makefile` の `MODULES`。全部が並んでいることを `tests/deps_test.go` が確かめる）。

| ディレクトリ | module | 中身 |
|---|---|---|
| `main` | `github.com/mew-ton/hozo/main` | hozoc 本体と、そのテスト |
| `plugins/<名前>`（Go の実装を持つプラグインごと） | `github.com/mew-ton/hozo/plugins/<名前>` | プラグイン一つ。`browser`、`design`、`fs` は、Go のコードがないので、モジュールではない |
| `plugins/go/runtime` | `github.com/mew-ton/hozo/plugins/go/runtime` | 生成した Go のコードが使うライブラリ。プラグイン `go` の持ち物だが、モジュールは別（下） |
| `tests` | `github.com/mew-ton/hozo/tests` | リポジトリ全体の決まりを確かめるテストと、本体と、全部のプラグインを通すテスト |
| `tools/selfgen` | `github.com/mew-ton/hozo/tools/selfgen` | 自己生成の道具 |

- **モジュールが、リポジトリの別のモジュールを使うときは、自分の `go.mod` に、`require`（版は `v0.0.0`）と、相対パスの `replace` を書く。** `replace` は、間接に使うモジュールの分も要る（Go は、依存先の `replace` を読まない）。`require` と `replace` が合っていることは `tests/deps_test.go` が確かめる。足りない行は `make tidy` が教える。
- プラグインの単体テストが、生成したコードを動かすのに要る外の依存は、プラグインのテストの置き場に、自分で持つ（`go-sqlite` の SQLite のドライバは `plugins/go-sqlite/internal/gosqlite/testdata/driver/go.mod`。決定 REPO_ADR132）。サンプルの依存は、サンプルが持ち、版は、そろえない。
- **`go.work` は、置かない**（`.gitignore` に入れてある。`Makefile` は `GOWORK=off` で走る）。`go.work` があると、`require` に書いていないモジュールも見えて、ビルドが通る: モジュールが、自分の `go.mod` だけでビルドできることを、ふだんのビルドが隠す。
- **プラグインのモジュールが `require` してよいのは、マニフェストの `requires` に書いたプラグインと、`plugins/language` と、`plugins/go/runtime` と、テストの補助のための、本体（`main`）**（「依存の向き」の、プラグインの規則と同じ線引き）。Go のビルドが、`require` にないモジュールの import を止める。
- **`plugins/go/runtime` が、プラグイン `go` と別のモジュールである理由**: 使うのは、生成した Go のコード（利用者のアプリと、`plugins/language` の生成した型）で、依存は標準ライブラリだけ。`go` のモジュールの中にあると、`language` と `go` のモジュールが互いを `require` し、利用者のアプリの依存に、トランスパイラの全部が現れる。
- **`replace` は、このリポジトリの中でだけ効く**。外の利用者がモジュールを取るには、モジュールごとの版のタグが要る（未決: #152）。

## Rust のクレート

リポジトリの Rust のクレートは、下の表。`make build` と `make vet` と `make test` が、`Makefile` の `CRATES` の置き場（`plugins/rust/runtime` と、workspace のルート）ごとに、Rust の道具を走らせる（`docs/testing.md`「CI」）。

| ディレクトリ | クレート | 中身 |
|---|---|---|
| `plugins/rust/runtime` | `hozo-runtime` | 生成した Rust のコードが使うライブラリ（失敗の型、効果の名前の型、日時の型、分類の判定、JSON の読み書きと、制約の検証（トレイト `Validate` の `impl` は基底が出し、中身は相乗り `rust-valid` の出力が埋める）と、相乗り `rust-cli` の出力が使うモジュール `cli`（決定 RUST_ADR72、RUST_ADR78）と、基底のテストのモジュール `testkit` と、相乗り `rust-design` の出力が使うモジュール `testing`: ケースを走らせる `Suite`、にせもの `Fake`、`FakeVoid`）。プラグイン `rust` の持ち物。依存は、`serde`、`serde_json` と、正規表現の `regex`（決定 RUST_ADR72）。名前の形の持ち主は、`plugins/rust/spec/rust.hozo` の頭のコメント（決定 RUST_ADR72）。`testing` を使うコードの形の持ち主は、同じ文書の `Requirement.RUST_REQ12`、`Requirement.RUST_REQ13` と、`plugins/rust-design/spec/rust-design.hozo` の `Requirement.RUSTDESIGN_REQ3`、`Requirement.RUSTDESIGN_REQ10`。確かめる口の名前（`Validate`、`ValidationError`、`Violation`、`valid::append`、`valid::finish`）の形の持ち主は、`plugins/rust/spec/rust.hozo` の `Requirement.RUST_REQ4` の「確かめる口」、`rust-valid` の出力だけが使う名前の形の持ち主は、`plugins/rust-valid/spec/rust-valid.hozo` の `Requirement.RUSTVALID_REQ6`。モジュール `cli` の名前の形の持ち主は、`plugins/rust-cli/spec/rust-cli.hozo` の `Requirement.RUSTCLI_REQ6` |
| `cli` | `hozoc`（ライブラリと、実行ファイル `hozoc`） | 作り直す hozoc のコマンドライン。設計は `cli/spec/cli.hozo` |
| `apps/common` | `hozo-common` | 作り直す hozoc のツールどうしが使う型。設計は `apps/common/spec/common.hozo` |
| `apps/config` | `hozo-config` | 設定。設計は `apps/config/spec/config.hozo` |
| `apps/analyzer` | `hozo-analyzer` | IR 生成。設計は `apps/analyzer/spec/analyzer.hozo` |

- **作り直す hozoc のクレート（表の `cli` と `apps/<ツール>`）は、一つの workspace に入る**（決定 REPO_ADR150）: リポジトリの直下の `Cargo.toml` が、workspace だけを持ち（`members` は `cli` と `apps/*`）、`Cargo.lock` と `target/` は、リポジトリの直下に一つ。クレートの形（設計と、人が書くコードと、生成物の置き場）の持ち主は、決定 REPO_ADR175。`apps/` の下のクレートは、どれも、単体で `wasm32-unknown-unknown` にビルドでき（決定 REPO_ADR166。`make build` が確かめる）、OS に触れるのは `cli` だけ。
- **`hozo-runtime` は、その workspace に入らない**: 自分の `Cargo.toml` と `Cargo.lock` と、空の `[workspace]` を持ち、workspace のクレートとサンプルのクレートは、path の依存で使う（決定 REPO_ADR175）。リポジトリの直下の `Cargo.toml` は、`exclude` に `plugins/rust/runtime` を書く（書かなければ、`cargo` が、path の依存を workspace のメンバーにしようとして、止まる）。
- サンプルのクレート（`tests/samples/<名前>/Cargo.toml`）は、この表に入れない: サンプルの Go のモジュールと同じく、`make` は、じかには見ず、`TestSamples` が動かす（`tests/samples/README.md`「置き方」の「Rust のクレート」）。
- `cargo` がビルドしたもの（`target/`）は、リポジトリに入れない。

## 依存の向き

Go のパッケージ（リポジトリのルートからの相対パス）ごとの、このリポジトリの中で import しているパッケージ（テストでないファイル）。この表が持ち主で、実際の import と同じであることを `tests/deps_test.go` が確かめる。import を足すときは、足してよい向きかを下の規則で確かめてから、この表にも足す。

| パッケージ | import する |
|---|---|
| `main/cmd/hozoc-old` | `main/internal/app` |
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
| `plugins/cli/clivocab` | `plugins/language/go/ir`、`plugins/language/go/plugin` |
| `plugins/go/runtime` | — |
| `plugins/go` | `plugins/go/internal/gobase`、`plugins/language/go/sdk` |
| `plugins/go/internal/gobase` | `plugins/go/golang`、`plugins/language/go/ir`、`plugins/language/go/languagevocab`、`plugins/language/go/plugin`、`plugins/language/go/sdk` |
| `plugins/go/internal/spec` | `plugins/go/runtime`（仕様の例外の型が、使う） |
| `plugins/go/internal/spec/gobasetest` | — |
| `plugins/rust` | `plugins/language/go/sdk`、`plugins/rust/internal/rustbase` |
| `plugins/rust/internal/rustbase` | `plugins/language/go/ir`、`plugins/language/go/languagevocab`、`plugins/language/go/plugin`、`plugins/language/go/sdk`、`plugins/rust/rustlang` |
| `plugins/rust/rustlang` | `plugins/language/go/ir`、`plugins/language/go/plugin` |
| `plugins/rust/rusttest` | `plugins/language/go/ir`、`plugins/language/go/sdk`、`plugins/rust/rustlang` |
| `plugins/rust/internal/spec` | `plugins/go/runtime`（仕様の例外の型が、使う） |
| `plugins/rust/internal/spec/rustbasetest` | — |
| `plugins/rust-valid` | `plugins/language/go/sdk`、`plugins/rust-valid/internal/rustvalid` |
| `plugins/rust-valid/internal/rustvalid` | `plugins/language/go/ir`、`plugins/language/go/plugin`、`plugins/language/go/sdk`、`plugins/rust/rustlang`、`plugins/valid/validvocab` |
| `plugins/rust-valid/internal/spec` | `plugins/go/runtime`（仕様の例外の型が、使う） |
| `plugins/rust-valid/internal/spec/rustvalidtest` | — |
| `plugins/rust-design` | `plugins/language/go/sdk`、`plugins/rust-design/internal/rustdesign` |
| `plugins/rust-design/internal/rustdesign` | `plugins/language/go/ir`、`plugins/language/go/plugin`、`plugins/language/go/sdk`、`plugins/rust/rustlang` |
| `plugins/rust-design/internal/spec` | `plugins/go/runtime`（仕様の例外の型が、使う） |
| `plugins/rust-design/internal/spec/rustdesigntest` | — |
| `plugins/rust-cli` | `plugins/language/go/sdk`、`plugins/rust-cli/internal/rustcli` |
| `plugins/rust-cli/internal/rustcli` | `plugins/language/go/ir`、`plugins/language/go/plugin`、`plugins/language/go/sdk`、`plugins/rust/rustlang` |
| `plugins/rust-cli/internal/spec` | `plugins/go/runtime`（仕様の例外の型が、使う） |
| `plugins/rust-cli/internal/spec/rustclitest` | — |
| `plugins/go-valid` | `plugins/go-valid/internal/govalid`、`plugins/language/go/sdk` |
| `plugins/go-valid/internal/govalid` | `plugins/go-valid/govalid`、`plugins/go/golang`、`plugins/language/go/ir`、`plugins/language/go/plugin`、`plugins/language/go/sdk`、`plugins/valid/validvocab` |
| `plugins/go-valid/internal/spec` | `plugins/go/runtime`（仕様の例外の型が、使う） |
| `plugins/go-valid/internal/spec/govalidtest` | — |
| `plugins/go-sqlite` | `plugins/go-sqlite/internal/gosqlite`、`plugins/language/go/sdk` |
| `plugins/go-sqlite/internal/gosqlite` | `plugins/db/dbvocab`、`plugins/go/golang`、`plugins/language/go/ir`、`plugins/language/go/plugin`、`plugins/language/go/sdk` |
| `plugins/go-sqlite/internal/spec` | `plugins/go/runtime`（仕様の例外の型が、使う） |
| `plugins/go-sqlite/internal/spec/gosqlitetest` | — |
| `plugins/go-http` | `plugins/go-http/internal/gohttp`、`plugins/language/go/sdk` |
| `plugins/go-http/internal/gohttp` | `plugins/go-valid/govalid`、`plugins/go/golang`、`plugins/http/httpvocab`、`plugins/language/go/ir`、`plugins/language/go/plugin`、`plugins/language/go/sdk` |
| `plugins/go-http/internal/spec` | `plugins/go/runtime`（仕様の例外の型が、使う） |
| `plugins/go-http/internal/spec/gohttptest` | — |
| `plugins/http` | `plugins/http/httpvocab`、`plugins/language/go/plugin`、`plugins/language/go/sdk` |
| `plugins/http/internal/spec` | `plugins/go/runtime`（仕様の例外の型が、使う） |
| `plugins/http/internal/spec/httptest` | — |
| `plugins/valid` | `plugins/language/go/plugin`、`plugins/language/go/sdk`、`plugins/valid/validvocab` |
| `plugins/valid/internal/spec` | `plugins/go/runtime`（仕様の例外の型が、使う） |
| `plugins/valid/internal/spec/validtest` | — |
| `plugins/db` | `plugins/db/dbvocab`、`plugins/language/go/plugin`、`plugins/language/go/sdk` |
| `plugins/db/internal/spec` | `plugins/go/runtime`（仕様の例外の型が、使う） |
| `plugins/db/internal/spec/dbtest` | — |
| `plugins/cli` | `plugins/cli/clivocab`、`plugins/language/go/plugin`、`plugins/language/go/sdk` |
| `plugins/cli/internal/spec` | `plugins/go/runtime`（仕様の例外の型が、使う） |
| `plugins/cli/internal/spec/clitest` | — |
| `plugins/go-cli` | `plugins/go-cli/internal/gocli`、`plugins/language/go/sdk` |
| `plugins/go-cli/internal/gocli` | `plugins/go-valid/govalid`、`plugins/go/golang`、`plugins/language/go/ir`、`plugins/language/go/plugin`、`plugins/language/go/sdk`、`plugins/valid/validvocab` |
| `plugins/go-cli/internal/spec` | `plugins/go/runtime`（仕様の例外の型が、使う） |
| `plugins/go-cli/internal/spec/goclitest` | — |
| `plugins/go-design` | `plugins/go-design/internal/godesign`、`plugins/language/go/sdk` |
| `plugins/go-design/internal/godesign` | `plugins/go/golang`、`plugins/language/go/ir`、`plugins/language/go/plugin`、`plugins/language/go/sdk` |
| `plugins/go-design/internal/spec` | `plugins/go/runtime`（仕様の例外の型が、使う） |
| `plugins/go-design/internal/spec/godesigntest` | — |
| `main/tests/corpus/view/plugins/view-dump` | `plugins/language/go/ir`、`plugins/language/go/plugin`、`plugins/language/go/sdk` |
| `plugins/language/schema` | — |
| `main/tests` | — |
| `main/hozotest` | `main/internal/app`、`main/internal/config`、`main/internal/diag`、`main/internal/fakeplugin`、`main/internal/plugin`、`main/internal/project`、`plugins/language/go/ir` |
| `tests` | — |
| `plugins/language/go/plugin` | `plugins/language/go/plugin/types` |

- **本体の中（`main/internal/`）は、`main/` の下からだけ使う。** Go が確かめる（`internal` の仕組み）。例外は、ない（外へ出す `main/hozotest` は、`main/` の下）: リポジトリのルートの `tests` は、別のモジュールで、本体を使うときは、`hozoc` の実行ファイルを通し、段取りだけを `main/hozotest` から得る（`docs/testing.md`「テストの置き場」）。
- **プラグインが外へ出すパッケージは、`plugins/<名前>/` の下の、`internal/` の外に置いたもの**（決定 REPO_ADR120）。`internal/` の下は、Go が、外から見えなくする。今、外へ出しているのは、上の「ディレクトリ」が「外へ出す」と書いたパッケージ: `plugins/language/go/` の下（`ir`、`plugin`、`sdk`、`languagevocab`）、`plugins/go/golang`、`plugins/go/runtime`、`plugins/rust/rustlang`、`plugins/rust/rusttest`、`plugins/go-valid/govalid`、`plugins/http/httpvocab`、`plugins/valid/validvocab`、`plugins/db/dbvocab`、`plugins/cli/clivocab`。
- **プラグインが、別のプラグインの、外へ出したパッケージを import してよいのは、マニフェストの `requires` に、そのプラグインを書いたとき**。相乗りが基底やほかの相乗りの形を知るのは、これを通してだけ（`plugins/language/docs/plugin-protocol.md`「相乗りが基底の形を知る方法」）。`requires` に書かずに見てよいのは、二つ: `plugins/language/go/` の下（`language` は、口の持ち主）と、`plugins/go/runtime`（基底 `go` が出した Go のコードが使うライブラリ）。テスト用のプラグインも同じ。今の例外（`requires` に書かずに見ている所）は、`tests/deps_test.go` の `knownUnrequired`。プラグインは、別の語彙の意味に立ち入らないので（決定 LANG_ADR138）、この例外は、なくす（作業: #249）。
- **プラグインも、プラグインが外へ出すパッケージも、本体（`main/`）を import しない。例外は、一つ: テストのファイルは、テストの補助 `main/hozotest` を import してよい**（決定 REPO_ADR122。`docs/testing.md`「プラグインの統合テスト」）。そのために、プラグインの `go.mod` は、本体を `require` する（プラグインのビルドには、入らない）。`plugins/language` と `plugins/go/runtime` は、できない: 本体が、この二つを `require` するので、輪になる。
- **hozoc 本体（`main/cmd/hozoc-old` と `main/internal/` のパッケージ。生成物 `main/internal/gen/` を除く）は、特定の言語の出力のコードを持たない。** `plugins/` の下で、本体が import してよいのは、`plugins/language/go/` の下（口の形と、その Go の型）だけ: `plugins/go/golang`、`plugins/go-valid/govalid` など、ほかは import しない（言語を知るのはプラグインだけ。`plugins/language/docs/plugin-protocol.md`「この文書が決めること」）。語彙ごとの決まりも、持たない: `plugins/http/httpvocab`、`plugins/valid/validvocab` を import しない（語彙の決まりを知るのは、語彙のプラグインと、その語彙を出すトランスパイラだけ。同「語彙のプラグイン」）。`plugins/go/runtime` を import するのは、生成物だけ。
- 解析（`main/internal/project`）は、プラグインの `emit` を起動しない。応答のファイルを集めて書き出すのは `main/internal/app`。言語サーバーは `main/internal/project` までで、プラグインの起動（`emit`）を行わない。
- `main/internal/sema` は設定（`main/internal/config`）に依存しない。設定に関わる検査は `main/internal/config`、`main/internal/check`、`main/internal/project` が行う（`main/docs/packages.md`「`main/internal/config`」）。
- `tools/selfgen` は、自分のモジュールで、このリポジトリのどのモジュールも `require` しない（生成物が壊れていても動くため。「自己生成の手順」）。
- 外部のモジュールは、二つ: `github.com/BurntSushi/toml`（`main/internal/config` と `main/internal/plugin` が使う）と、WASM の実行環境 `github.com/tetratelabs/wazero`（`main/internal/plugin` だけが使う。それが要る `golang.org/x/sys` が、間接に入る。`plugins/language/docs/plugin-protocol.md`「起動」）。依存を最小にするため、言語サーバーの JSON-RPC も自前で書く。
- `tests/samples/` のサンプルは、このリポジトリの外のモジュール（自分の `go.mod`。module は `example.com/...`）なので、この表にも上の規則にも入らない。サンプルだけが使う依存は、サンプルの `go.mod` に置く（`tests/samples/README.md`「置き方」）。サンプルが自分で持つプラグインも、上の、プラグインの二つの規則（外へ出すパッケージと、`requires`）に従う。

この節の細部は、決定 LANG_ADR87、MAIN_ADR259 が決めた。

## パッケージ

**プラグインが外へ出すパッケージは、見本の SDK で、形は、約束しない**（決定 LANG_ADR76）: プラグインを書く人に約束するのは、やり取り（`plugins/language/docs/plugin-protocol.md`）と、IR の JSON Schema（`plugins/language/schema/ir.schema.json`。版の持ち主は `plugins/language/docs/ir.md`「版」）。下の「（外へ出す）」は、プラグインのディレクトリの、`internal/` の外にあって、ほかのプラグインと本体から import できる（「依存の向き」）、という意味で、名前や引数を変えない、という約束ではない。

パッケージごとの説明の置き場:

| パッケージ | 説明の置き場 |
|---|---|
| `main/hozotest`（外へ出す）と、`main/internal/` の下 | `main/docs/packages.md` |
| `plugins/language/go/ir`、`plugins/language/go/plugin`、`plugins/language/go/sdk`（外へ出す） | `plugins/language/docs/packages.md` |
| `plugins/language/go/languagevocab`（外へ出す） | まだ、ない（上の「ディレクトリ」の一行だけ） |
| `plugins/go/golang`、`plugins/go/runtime`（外へ出す） | `plugins/go/docs/packages.md` |
| `plugins/http/httpvocab`（外へ出す） | `plugins/http/docs/packages.md` |
| `plugins/valid/validvocab`（外へ出す） | `plugins/valid/docs/packages.md` |
| `plugins/db/dbvocab`（外へ出す） | `plugins/db/docs/packages.md` |
| `plugins/cli/clivocab`（外へ出す） | まだ、ない（上の「ディレクトリ」の一行と、`plugins/cli/spec/requirements.hozo`） |
| `plugins/go-valid/govalid`（外へ出す） | `plugins/go-valid/docs/packages.md` |
| `plugins/rust/rustlang`、`plugins/rust/rusttest`（外へ出す） | それぞれのパッケージの説明（`doc.go`）。何を持つかは、`plugins/rust/spec/rust.hozo` の `Requirement.RUST_REQ2` の「相乗りのファイル」 |
| プラグインの `main` と、`internal/` の下 | 下の「`plugins/<名前>`」 |

### `plugins/<名前>`

Go のプラグインは、どれも同じ形: `main` パッケージが `sdk.Main(<中身>.Handler{})` を呼び、中身（`View` の読み取り、検査、ファイルの生成）は `plugins/<名前>/internal/<パッケージ>` に置く。

| プラグイン | 文書 | 中身 |
|---|---|---|
| `plugins/go` | `plugins/go/spec/go.hozo` | `internal/gobase`: 形は `plugins/go/golang` で求め、ファイルのテキストを作る。GO_REQ* |
| `plugins/go-valid` | `plugins/go-valid/spec/go-valid.hozo` | `internal/govalid`: `validate.go`。GOVALID_REQ* |
| `plugins/rust-valid` | `plugins/rust-valid/spec/rust-valid.hozo` | `internal/rustvalid`: `rust_valid.rs`。どの型が確かめる型か（確かめるメソッドの中身を持つか）は、`plugins/valid/validvocab` の `Checked` で求める。RUSTVALID_REQ* |
| `plugins/rust-design` | `plugins/rust-design/spec/rust-design.hozo` | `internal/rustdesign`: `rust_design.rs` と、テストの対応表 `hozo-tests.rust-design.json`。RUSTDESIGN_REQ* |
| `plugins/rust-cli` | `plugins/rust-cli/spec/rust-cli.hozo` | `internal/rustcli`: `rust_cli.rs`。引数の解釈と表示の手順は、`hozo-runtime` のモジュール `cli` が持つ。RUSTCLI_REQ* |
| `plugins/go-sqlite` | `plugins/go-sqlite/spec/go-sqlite.hozo` | `internal/gosqlite`: `db.go`。表、列、`read` と効果は、`plugins/db/dbvocab` の `ReadNamespace` で読む。GOSQL_REQ* |
| `plugins/go-http` | `plugins/go-http/spec/go-http.hozo` | `internal/gohttp`: 入口のパッケージの `http.go` と、テストのパッケージの `http.go`。GOHTTP_REQ* |
| `plugins/http` | `plugins/http/docs/plugin-http.md`、`plugins/http/spec/http.hozo`（通信の上の形）、`plugins/http/spec/requirements.hozo`（使い方の決まり） | 語彙のプラグイン: `main` が `sdk.Main(sdk.ReadOnly(…))` を呼び、`plugins/http/httpvocab` の `Check` の診断を返す。HTTP_REQ* |
| `plugins/valid` | `plugins/valid/docs/plugin-valid.md`、`plugins/valid/spec/valid.hozo`（制約の意味）、`plugins/valid/spec/requirements.hozo`（使い方の決まり） | 語彙のプラグイン: 同じ形で、`plugins/valid/validvocab` の `Check` の診断を返す。VALID_REQ* |
| `plugins/db` | `plugins/db/docs/plugin-db.md`、`plugins/db/spec/db.hozo`（保存の上の約束）、`plugins/db/spec/requirements.hozo`（使い方の決まり） | 語彙のプラグイン: 同じ形で、`plugins/db/dbvocab` の `Check` の診断を返す。DB_REQ* |
| `plugins/cli` | `plugins/cli/spec/cli.hozo`（語彙と、言語に依らない約束）、`plugins/cli/spec/requirements.hozo`（使い方の決まり） | 語彙のプラグイン: 同じ形で、`plugins/cli/clivocab` の `Check` の診断を返す。CLI_REQ* |
| `plugins/go-cli` | `plugins/go-cli/spec/go-cli.hozo`、`plugins/go-cli/docs/plugin-go-cli.md`（受け付けない書き方と診断） | `internal/gocli`: `cli/cli.go`。GOCLI_REQ* |
| `plugins/go-design` | `plugins/go-design/spec/go-design.hozo`、`plugins/go-design/docs/plugin-go-design.md`（受け付けない書き方） | `internal/godesign`: テストのパッケージの `design.go`。GODESIGN_REQ* |

## 生成するもの

| 元 | 生成物 | 道具 |
|---|---|---|
| `plugins/language/spec/ir.hozo` の `language.ir`（IR の構造。プロジェクト `plugins/language/hozo.toml` の単位。決定 LANG_ADR101、REPO_ADR120） | `plugins/language/go/ir/types.go`、`plugins/language/go/ir/doc.go`（と、置き場の一覧 `plugins/language/go/ir/.hozoc-outputs.json`）。`ir/` の、ほかのファイルは、手で書いたもの | `tools/selfgen`（`make generate`。下の「自己生成の手順」） |
| `plugins/language/spec/plugin.hozo` の `language.plugin`（プラグインとのやり取りの形。同じプロジェクトの単位。決定 LANG_ADR108、REPO_ADR120） | `plugins/language/go/plugin/types/**`、`plugins/language/go/plugin/types.go`、`plugins/language/go/plugin/ops.go`、`plugins/language/go/plugin/doc.go`、`plugins/language/go/plugin/plugintest/**`（と、置き場の一覧 `plugins/language/go/plugin/.hozoc-outputs.json`）。`plugin/` の、ほかのファイルと、その下のパッケージ（`golang/` など）は、手で書いたもの | 同じ |
| `ir` と `plugin` の型 | `plugins/language/schema/ir.schema.json`（`Program` / `View` と、`$defs` にプロトコルの要求と応答） | `plugins/language/internal/tools/irschema`（`cd plugins/language && go generate ./schema/...`。構造体は reflect で写し、union のアームと、決まった値は、`ir` の型が登録した表（`runtime.JSONUnionOf`、`JSONConstsOf`）から読む。手で持つ表は、ない） |
| `token.Keywords` | `editors/vscode/syntaxes/hozo.tmLanguage.json`（予約語の部分は `token.Keywords` から、それ以外は道具の中の表から） | `main/internal/tools/tmgrammar`（`cd main && go generate ./internal/tools/tmgrammar`） |
| `main/spec/cli.hozo`（と、それが指す、`main/spec/` の `*.hozo`） | `main/internal/gen/hozo/compiler/**`、`main/internal/gen/hozo/cli/**` | `tools/selfgen`（`make generate`。下の「自己生成の手順」） |
| `main/spec/lsp.hozo` の `hozo.lsp.server`（言語サーバー自身の要求。本体の `main/hozo.toml` の三つ目の単位。決定 MAIN_ADR296） | `main/internal/gen/hozo/lsp/server/**` | 同じ |
| `plugins/go/spec/go.hozo`（go 自身の要求。`plugins/go/hozo.toml` のプロジェクト。決定 GO_ADR63） | `plugins/go/internal/spec/**` | 同じ |
| `plugins/rust/spec/rust.hozo`（rust 自身の要求）と `plugins/language/spec/language.hozo`（言語の基底への約束。`plugins/rust/hozo.toml` のプロジェクトが、設定の `vocabularies` で読む。決定 LANG_ADR146） | `plugins/rust/internal/spec/**` | 同じ |
| `plugins/go-cli/spec/go-cli.hozo`（go-cli 自身の要求。`plugins/go-cli/hozo.toml` のプロジェクト。決定 GOCLI_ADR4） | `plugins/go-cli/internal/spec/**` | 同じ |
| `plugins/go-design/spec/go-design.hozo`（go-design 自身の要求。`plugins/go-design/hozo.toml` のプロジェクト。決定 GODESIGN_ADR10） | `plugins/go-design/internal/spec/**` | 同じ |
| `plugins/go-http/spec/go-http.hozo`（go-http 自身の要求）と `plugins/http/spec/http.hozo`（語彙 http の約束。`plugins/go-http/hozo.toml` のプロジェクトが、設定の `vocabularies` で読む。決定 HTTP_ADR18） | `plugins/go-http/internal/spec/**` | 同じ |
| `plugins/go-sqlite/spec/go-sqlite.hozo`（go-sqlite 自身の要求）と `plugins/db/spec/db.hozo`（語彙 db の約束。`plugins/go-sqlite/hozo.toml` のプロジェクトが、設定の `vocabularies` で読む。決定 DB_ADR21） | `plugins/go-sqlite/internal/spec/**` | 同じ |
| `plugins/go-valid/spec/go-valid.hozo`（go-valid 自身の要求）と `plugins/valid/spec/valid.hozo`（語彙 valid の約束。`plugins/go-valid/hozo.toml` のプロジェクトが、設定の `vocabularies` で読む。決定 VALID_ADR5） | `plugins/go-valid/internal/spec/**` | 同じ |
| `plugins/rust-valid/spec/rust-valid.hozo`（rust-valid 自身の要求）と `plugins/valid/spec/valid.hozo`（語彙 valid の約束。`plugins/rust-valid/hozo.toml` のプロジェクトが、設定の `vocabularies` で読む） | `plugins/rust-valid/internal/spec/**` | 同じ |
| `plugins/rust-design/spec/rust-design.hozo`（rust-design 自身の要求。`plugins/rust-design/hozo.toml` のプロジェクト） | `plugins/rust-design/internal/spec/**` | 同じ |
| `plugins/rust-cli/spec/rust-cli.hozo`（rust-cli 自身の要求）と `plugins/cli/spec/cli.hozo`（語彙 cli の約束。`plugins/rust-cli/hozo.toml` のプロジェクトが、設定の `vocabularies` で読む） | `plugins/rust-cli/internal/spec/**` | 同じ |
| `plugins/http/spec/requirements.hozo`（語彙のプラグイン http 自身の要求: 語彙 http の、使い方の決まり。`plugins/http/hozo.toml` のプロジェクト。決定 LANG_ADR111） | `plugins/http/internal/spec/**` | 同じ |
| `plugins/db/spec/requirements.hozo`（語彙のプラグイン db 自身の要求: 語彙 db の、使い方の決まり。`plugins/db/hozo.toml` のプロジェクト。決定 LANG_ADR111） | `plugins/db/internal/spec/**` | 同じ |
| `plugins/valid/spec/requirements.hozo`（語彙のプラグイン valid 自身の要求: 語彙 valid の、使い方の決まり。`plugins/valid/hozo.toml` のプロジェクト。決定 LANG_ADR111） | `plugins/valid/internal/spec/**` | 同じ |
| `plugins/cli/spec/requirements.hozo`（語彙のプラグイン cli 自身の要求: 語彙 cli の、使い方の決まり。`plugins/cli/hozo.toml` のプロジェクト。決定 CLI_ADR2） | `plugins/cli/internal/spec/**` | 同じ |
| `apps/common/spec/common.hozo`、`apps/config/spec/config.hozo`、`apps/analyzer/spec/analyzer.hozo`、`cli/spec/cli.hozo`（作り直す hozoc のプロジェクトの設計。プロジェクトは、その `hozo.toml`。決定 REPO_ADR175） | プロジェクトごとに、`<ルート>/src/generated/**`（Rust） | 同じ |

生成物はコミットする。CI で生成し直して差分がないことを確かめる（`docs/testing.md`「生成物の一致」）。

生成せずに手で写すものは、写しが合っていることをテストで確かめる: `main/docs/cli.md` に埋め込んだ `main/spec/cli.hozo` と `main/hozo.toml`（`docs/testing.md`「コーパス」）。

### 自己生成の手順

自己生成は、プロジェクトを生成し直す: 本体（`main/hozo.toml`。出力先は `main/internal/gen/hozo/compiler`、`main/internal/gen/hozo/cli`、`main/internal/gen/hozo/lsp/server`）と、プラグインのプロジェクト（`plugins/<名前>/hozo.toml`。出力先は `plugins/<名前>/internal/spec`。語彙のプラグイン `language` だけは、出力先が `plugins/language/go/ir` と `plugins/language/go/plugin`）と、作り直す hozoc のプロジェクト（`apps/common`、`apps/config`、`apps/analyzer`、`cli` の `hozo.toml`。出力先は `<ルート>/src/generated`。手順は、下の箇条「作り直す hozoc のプロジェクト」）。出力先（以下、「置き場」）のうち、`main/internal/gen/hozo/compiler` と `main/internal/gen/hozo/cli` は `main/cmd/hozoc-old` が import するパッケージなので、hozoc がそこへ直に書くと、プラグインの不具合でコンパイルできない Go が出たときに hozoc 自身がビルドできなくなり、生成し直すこともできなくなる。そうならないように、`make generate`（`go generate` の後に、`tools/selfgen` を走らせる）は、置き場に、コンパイルできると確かめたものしか置かない。

1. 今のソース（今の置き場を含む）で `hozoc` を一時ディレクトリにビルドする（`main/` で）。使うプラグイン（`plugins/` の `go`、`go-valid`、`go-cli`、`go-design`、`rust`、`rust-cli`、`rust-design`）を、WASM にビルドして、それぞれのディレクトリの `plugin.wasm` に置く（`docs/testing.md`「プラグインの WASM」）。
2. プロジェクトごとに、別の一時ディレクトリに、リポジトリの中身を写す: 置き場への道の上のディレクトリだけを本物のディレクトリにし、仕様の置き場（`main/spec`、`plugins/<名前>/spec`）は中のファイルを複製し（`sources` の glob は、シンボリックリンクに合わない）、ほかをシンボリックリンクで足す（置き場そのものは足さない。`plugins` や `main` を丸ごとリンクすれば、hozoc が、確かめる前のものを、リポジトリに直に書く）。写した先の、プロジェクトのルート（`main`、`plugins/<名前>`）で、1 の `hozoc build` を走らせる（`tests/generated_test.go` と同じ組み立て。import パスは、`hozo.toml` の `[options.go]` の `module` から決まるので、リポジトリで生成したときと同じになる）。プラグインの探索が見るプロジェクトの外の場所（`HOZO_PLUGIN_PATH`、ホーム）は空にして、生成物が実行する人の環境に左右されないようにする。WASM を、機械の言葉に直したものの置き場（`HOZO_CACHE_DIR`）は、ホームを空にする前の、もとの場所を渡す（生成のたびに、直し直さないように。答えは、変わらない）。
3. 生成した置き場の中身を、写した先の、そのプロジェクトのモジュールで `go vet` に通し、次に、リポジトリの今のものの代わりに置いたつもりで（`go build -overlay`。ディスクの上の置き場には触れない）、それを使う側を、使う側のモジュールで `go build` する（本体は、`main` の、生成物と `main/internal/app` と `main/cmd/hozoc-old`。プラグインのプロジェクトは、そのプラグインのモジュールの全部。`language` は、`language` を `require` するモジュールの、全部）。
4. 3 が通ったときだけ、置き場の中身を生成したものに置き換える（なくなったファイルは消し、同じ内容のファイルには触れない）。通らなければ何も変えず、生成したものを残した一時ディレクトリの場所を示して失敗する。

- **手で書いたファイルも置いてある置き場**（`plugins/language/go/ir`）では、生成物は、置き場の一覧（`.hozoc-outputs.json`）が並べるファイルと、一覧そのものだけ。3 と 4 で、置き換えるのも、消すのも、それだけで、ほかのファイルには、触れない。2 では、hozoc が生成物を書いた後に、リポジトリの、手で書いたファイルを、隣に複製する（3 の vet が、パッケージの全体を見る）。`language` の生成物は、ほとんどのモジュールが使うので、3 でビルドするのは、`language` を `require` するモジュールの、全部。

- **作り直す hozoc のプロジェクト**（置き場は `<ルート>/src/generated`）は、手順の 3 を通さない: 2 で生成したもので、4 のとおりに置き換える（置き場に、何も生成されなければ、失敗する）。生成するのは、今の実装 `hozoc-old` で、その置き場を import しないので、コンパイルできない Rust が出ても、生成し直せる。コンパイルできることは、`make build` が確かめる。プロジェクトは、設定の `projects` で、互いの仕様を読むので、2 では、四つのプロジェクトの `spec/` を、どれも複製する。

- 生成は不動点: 生成し直した直後にもう一度 `make generate` しても、何も変わらない。置き換えた後の `hozoc build` も同じ内容を書く。
- `main/` で `go run ./cmd/hozoc-old build` を直に走らせれば、確かめずに置き場へ書く。生成器を変えている間は `make generate` を使う。
- 生成物の形が変わる変更（`Leaves` や状態の単位のメソッドの形、IR の構造）は、`make generate` が、手順 3 で止まる。二つのビルドを順に行って一度で越える形に、`tools/selfgen` を直す（決定 REPO_ADR146。作業: #267）。
- 置き場が壊れて 1 のビルドが通らないときは、`main/internal/gen/` を git で元に戻してからやり直す。`tools/selfgen` は、自分のモジュールで、ほかのモジュールを使わないので、そのときも動く。

この節の細部は、決定 GOHTTP_ADR23、REPO_ADR121 が決めた。
