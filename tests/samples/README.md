# サンプル

`tests/samples/<名前>/` に置くサンプル（Hozo 仕様と手書き期待出力の組）の規約と、テストハーネス `tests/samples_test.go`（`TestSamples`）の挙動を定めます。

生成コードの規則の正本は各トランスパイラの仕様（`plugins/<名前>/spec/*.hozo`）にあり、サンプルはその規則を当てはめた具体例です。仕様とサンプルが食い違ったら正本に照らして誤っている方を直します。

## 仕様だけのサンプル

期待出力を持たず、言語・語彙の表現力を点検するためだけに置くサンプルです。`sample.json` に `{ "specOnly": true }` を書き、`hozo.toml` に `[[emit]]` 単位や `go.mod` を置きません（あれば `TestSamples` が失敗します）。検証対象は `check` のみです（コンパイル検証の継続は未決: #743）。

## 置き方

```
tests/samples/<名前>/
  README.md          サンプル固有の概要・確認手順
  hozo.toml          本物の設定（単位の out はすべて gen/<基底名>/ 配下）
  *.hozo             仕様
  sample.json        トランスパイラごとの期待出力ファイル一覧
  go.mod, go.sum     Go 単位を持つ場合の独立モジュール（example.com/...）
  Cargo.toml, Cargo.lock
                     Rust 単位を持つ場合の独立クレート（空の [workspace]、hozo-runtime は path 依存）
  gen/<言語>/        手書きの期待出力と .hozoc-outputs.json（-update で自動上書きしない）
  gen/rust/lib.rs    Rust クレートのルート（手書き、sample.json の handwritten に記載）
  <plugin_dirs>/     サンプル固有プラグイン（任意。マニフェスト・語彙・main・統合テスト）
  その他             手書きコード（葉 op・状態実装・main・テスト）
```

- サンプルは独立モジュール / クレートとし、ルートの `make build` / `make vet` / `make test` からは切り離します（検証は `TestSamples` の `go` / `rust` サブテスト）。
- `go` 生成コードが使う `plugins/go/runtime` は `replace` で相対パス指定し、`gofmt` / `cargo fmt` で整形を保ちます。

## sample.json

```json
{
  "transpilers": {
    "go":           { "files": ["gen/go/server/doc.go", "gen/go/server/ops.go"] },
    "go-http":      { "files": ["gen/go/server/http.go"] }
  },
  "handwritten": ["gen/rust/lib.rs"],
  "tests": { "skip": "^TestFlows$", "missing": ["go-design: flows.signInAndOrder"] }
}
```

- `transpilers`: `hozo.toml` の単位で使われるトランスパイラ名と一致させます（`all` は不可）。単位の `out` 配下のファイルは `.hozoc-outputs.json` と `handwritten` を除きいずれかの `files` に属します。
- `handwritten`: `gen/` 配下に人が置くファイル（`ambient` 値や `gen/rust/lib.rs`）。
- `tests`: テスト対応表を持つサンプルで、`tests/missing` サブテストが `go test -skip <skip>` 実行時に未実行と報告されるべきテスト一覧（`<トランスパイラ>: <テスト名>`）を指定します。
- 仕様だけのサンプルは `{ "specOnly": true }` のみを書きます。未知キーはエラーになります。

## テスト

`tests/samples_test.go` の `TestSamples` が `tests/samples/*/sample.json` を自動検出し、`hozoc-old` と `hozoc` のそれぞれで、次を検証します（仕様だけのサンプルは `check` のみ。`tests` は、コマンド `hozoc tests` を持つ `hozoc-old` だけ）。

| サブテスト | 検証内容 |
|---|---|
| `check` | `hozo.toml`・`.hozo`・`plugin_dirs` を一時ディレクトリへ複製し、`hozoc build --no-emit` が error 0 で通ること |
| `files` | `out` 配置（`gen/<基底>/`）、`Cargo.toml` 有無一致、`sample.json` と `.hozoc-outputs.json` の完全一致 |
| `go` | サンプルのモジュールで `go vet ./...` と `go test ./...` が通ること（`GOWORK=off`） |
| `rust` | `Cargo.toml` がある場合に `RUSTFLAGS="-D warnings" cargo test --locked` が通ること（`CARGO_TARGET_DIR` は一時ディレクトリ） |
| `transpilers/<名前>` | `hozoc build` 出力のうち該当トランスパイラの `files` が期待出力とバイト単位で一致すること |
| `transpilers/all` | 出力全体が期待出力と過不足なく一致し、`.hozoc-outputs.json` も一致すること |
| `tests` | カバレッジ取得付きテスト実行後に `hozoc tests --coverage` が終了コード 0（`all`）、`tests.skip` 除外時に `tests.missing` 検出で終了コード 4（`missing`）になること |

単体実行例:

```bash
(cd tests && go test . -run TestSamples -count=1 -v)
```

### 飛ばす条件

テストは最終形で書き、未実装トランスパイラや仕様先行（`plugins/language/spec/ir-spec.hozo` の版が現行 `hozoc` より先）で通せないサブテストだけを、不足内容を明示してスキップします（`go` / `rust` は `hozoc` 非依存のため常に実行します）。

- **仕様版が先行している間**: `hozoc` を起動する `check`・`transpilers/*`・`tests` をスキップします。
- **設定・マニフェストが読めない場合**: `files`・`transpilers/*`・`tests` をスキップし、`check` は設定なしの `.hozo` 言語検査へフォールバックします。
- **一部トランスパイラ・プラグイン実装が未実装の場合**: 一時ディレクトリ上で空応答の代役 WASM（`main/internal/fakeplugin`）に差し替え、実装済みトランスパイラの `check` / `transpilers/<名前>` / 揃った単位の `transpilers/all` を実行します。

## サンプルの一覧

| サンプル | 役割 |
|---|---|
| [`order-app`](order-app/README.md) | **仕様だけのサンプル**: 27 名前空間の EC 注文・製作・梱包・発送アプリ（サーバー・外部連携・2 画面） |
| [`shop-server`](shop-server/README.md) | **Go + Rust 期待出力サンプル**: Go 7 単位（`go`・`go-valid`・`go-sqlite`・`go-http`・`go-design`・サンプル内 `go-ratelimit`）と Rust 2 単位（`type`・`store`） |
