# サンプル `shop-server`

小さな店のサーバー（ログイン・ユーザー情報・注文）を Hozo で書き、Go 7 単位と Rust 2 単位の手書き期待出力および動作する実装（`app/`・`app-rust/`）を備えたサンプルです。サンプル規約は [`../README.md`](../README.md) を参照してください。

各標準トランスパイラ（`go`・`go-valid`・`go-sqlite`・`go-http-server`・`go-design`・`rust`）の出力規則の正本は各 `plugins/<名前>/spec/*.hozo` にあります。この文書はサンプル固有の構成と、サンプル内プラグイン `go-ratelimit` の規則だけを記します。

## 入力と単位構成

| 仕様ファイル | 名前空間 | 役割 |
|---|---|---|
| `type.hozo` | `type` | 共有型・`PublicUser extends User`・例外・`@db.*` 列指定 |
| `store.hozo` | `store` | `@db.table` 状態 4 つ、`read` / `effect`、配線 op（`@db.transaction` 含む） |
| `server.hozo` | `server` | HTTP 入口 8 つ、業務配線、葉 op、`@rate.limited` 継ぎ目 |
| `mailer.hozo` / `smtp.hozo` | `mailer` / `smtp` | 外部通知 op と印語彙（単位なし） |
| `design.hozo` / `client.hozo` / `flows.hozo` | `design` / `client` / `flows` | 担い手・要求（単位なし）、操作 op、業務フロー |
| `plugins/go-ratelimit/rate.hozo` | `rate` | サンプル内プラグインが配る語彙（`LimitExceeded`・`@rate.limited`） |

`hozo.toml` は 9 単位（Go 7 単位: `type`・`rate`・`store`・`server`・`http`・`client`・`flows`、Rust 2 単位: `type` → `gen/rust/type_`・`store` → `gen/rust/store`）を定義します。

### Rust の現在の出力範囲

- `type`（Rust 予約語回避のため `gen/rust/type_`）と `store`（`gen/rust/store`）のみ出力し、`store` の状態実装は `app-rust/store.rs` の `Memory` が担います。
- `server`（本体ありデコレータ `@audited`）と `client`（`ambient`）は Rust 基底未対応のため対象外（未決: #740）。
- `store` の HTTP 結合テスト口なし（未決: #742）、同一名前空間の複数単位結合サンプルなし（未決: #743）。

## サンプル内プラグイン `go-ratelimit`

プロジェクト固有の継ぎ目プラグイン（`plugins/go-ratelimit/`、`hozo-plugin.toml` で `seams = ["rate.limited"]`）です。

- **語彙（`rate.hozo`）**: `@http.status(429) exception LimitExceeded;` と `decorator fn limited(): throws LimitExceeded prevents effects;` を提供します。
- **出力規則**:
  - 対象は `ShapeOf(view).Seams` のうち `Transpiler == "go-ratelimit"` の継ぎ目（対象がなければファイルを出さない）。
  - 入口パッケージに `ratelimit.go` を 1 ファイル生成し、`RateLimiter`（`Allow(ctx context.Context, op string) bool`）・`RateSeams`・`NewRateSeams` を公開します（非公開名の接頭語は `rate`）。
  - 各継ぎ目メソッドは `s.limiter.Allow(ctx, "<op FQN>")` が偽なら零値と `rate.LimitExceeded{}` を返して `body` を呼ばず、真なら引数を変えず `body` を呼びます。
  - 単位の全継ぎ目が自プラグイン対象なら `var _ Seams = RateSeams{}` を出します。
  - **診断（error）**: `GORATE-1`（`[emit.options.go-ratelimit]` に未知キー）、`GORATE-2`（公開名が定義パッケージ名と衝突）。warning は返しません。
- **実装とテスト**: `plugins/go-ratelimit/`（`main.go`・`emit.go`・`emit_test.go`・`testdata/`）に配置し、サンプルの `go test ./...` と `TestSamples` の `transpilers/go-ratelimit` で検証します。

## 手書き実装と確かめ方

- **Go（`app/`）**: 葉・外部・制限実装（`leaves.go`・`mailer.go`・`limiter.go`）、SQLite 配線（`onsqlite/compose.go`・`cmd/shop-sqlite/main.go`）、各種テスト（`leafcases_test.go`・`server_test.go`・`handlertest/`・`storetest/`・`flowtest/`）。
- **Rust（`app-rust/`）**: JSON 契約テスト（`json.rs`）、状態実装テスト（`store.rs`）、クレートルート（`gen/rust/lib.rs`）。

```bash
# リポジトリルートからサンプル全検証
(cd tests && go test . -run TestSamples/hozoc/shop-server -count=1 -v)

# サンプル単体での Go / Rust 検証
(cd tests/samples/shop-server && GOTOOLCHAIN=local go vet ./... && GOTOOLCHAIN=local go test ./...)
(cd tests/samples/shop-server && RUSTFLAGS="-D warnings" cargo test --locked)
```
