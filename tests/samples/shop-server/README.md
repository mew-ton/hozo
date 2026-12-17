# サンプル `shop-server`

小さな店のサーバー（ログイン、自分の情報、注文）を Hozo で書いたサンプル。サンプルの役割、置き方、テストの使い方は [`../README.md`](../README.md)。

単位の `out`（`gen/`）の下のファイルは、設計文書に従って手で書いた期待出力であり、`TestSamples` が `hozoc build` の出力とバイト単位で一致すること、および人が書いたコード（`app/`・`app-rust/`）と合わせてビルド・テストが通ることを検証する。過去の段階（R3〜R6 など）ごとの変更経緯や v1（コミット `ac57788`）・v2 作成時の検討ログは git の履歴に残す。

**生成するコードの規則の持ち主は、トランスパイラごとの設計文書**（「各トランスパイラの規則」）。この文書が持つのは、このサンプル固有の入力・単位構成、サンプル内プラグイン `go-ratelimit` の規則、ファイルの出どころ、人が書いたコードの構成。

## 入力

仕様は名前空間ごとに一つのファイル。

| ファイル | 名前空間 | 中身 |
|---|---|---|
| `type.hozo` | `type` | 共有の型（P6）: scalar、model、例外。`model PublicUser extends User { override hash: never; }`（P24〜P26）。表の model（`User`、`Session`、`Order`、`Notification`）のフィールドは、しまい方のデコレータ（`@db.text`、`@db.datetime`、`@db.json`）を一つずつ持つ |
| `store.hozo` | `store` | DB の状態四つ（P5。どれも `@db.table`）と、それに触れる五つの `read`（`@db.find` が四つ、うち一つは `@db.latest("placedAt")` 付き。`@db.list` が一つ）と五つの効果（`@db.insert` が四つ、`@db.delete` が一つ）。十の op（どれも `export`）は、`read` か効果を呼ぶだけの配線で、`placeOrder` は、二つの効果を呼ぶ配線に `@db.transaction`。読んだ結果の分類（`classify C of <op>`、`Case: <op> as T;`） |
| `server.hozo` | `server` | HTTP の入口（`export` を付けた八つ）と、業務の流れ（配線）。人が書く op は九つ。`getMyPage` は、`disjoint` と `disjoint for`、`resendNotices` は、直列の `for` と `collect` を使う。入力の model のフィールドは、要求のどこから読むかを `@http.header("Authorization")` / `@http.query` / `@http.body` / `@http.bodyObj` で、項目がないときの扱いを `@http.required`（`lines`）/ `@http.default(1)`（`page`）で言う。`login` に `@rate.limited`（継ぎ目。P38）。トークンのない要求を断る分類 `Credential` |
| `mailer.hozo` | `mailer` | 通知を外へ届ける仕組み。`@smtp.sendMail` を付けた op `send`（`export`） |
| `smtp.hozo` | `smtp` | メールを SMTP で送る仕組みの語彙。デコレータ `sendMail`。読むトランスパイラがないので、印（何も出ない。P37） |
| `plugins/go-ratelimit/rate.hozo` | `rate` | サンプルの中のプラグイン `go-ratelimit` が提供する語彙: 例外 `LimitExceeded` と、デコレータ `limited`（「サンプルの中のプラグイン」） |
| `design.hozo` | `design` | 設計の図が持つ名前: 担い手の分類 `Actor` と、要求の分類 `Requirement`（どちらも、対象のない分類）。単位を置かない |
| `client.hozo` | `client` | 操作の op（ユースケース）三つ。機能入口の op を呼ぶ配線 |
| `flows.hozo` | `flows` | フロー一つと、その結果の model。操作の op を、順に呼ぶ配線 |

`hozo.toml` は、`[hozo]` の `plugin_dirs = ["plugins"]`（サンプルの中のプラグインの置き場）と、プロジェクト全体のオプション `[options.go]` の `module = "example.com/shop-server"`（Go のモジュールの名前。`go.mod` の `module` と同じもの。`plugins/go/hozo-plugin.toml`）と、`[options.rust]` の `source_dir = "gen/rust"` と、九つの単位（Go 7 単位 + Rust 2 単位）。`mailer`、`smtp`、`design` には単位を置かないので、コードは出ない。

| # | 単位の `out` | `namespace` | `transpilers` | 中身を埋める者 |
|---|---|---|---|---|
| 1 | `gen/go/type` | `type` | `go`、`go-valid` | —（型だけ） |
| 2 | `gen/go/rate` | `rate` | `go` | —（語彙 `rate` の例外の型だけ） |
| 3 | `gen/go/store` | `store` | `go`、`go-sqlite` | `go-sqlite`: 四つの状態の単位の実装（五つの `read`、五つの効果、状態の形で決まる問い合わせのすべて）と、`@db.transaction` の継ぎ目の実装。op の中身（配線）は、基底 |
| 4 | `gen/go/server` | `server` | `go`、`go-valid`、`go-http`、`go-ratelimit` | 人: `app/leaves.go`（葉の op 十）、`app/mailer.go`（`mailer.send`）、`app/limiter.go`（`@rate.limited` の数え方）。`go-ratelimit`: 継ぎ目の中身 |
| 5 | `gen/go/http` | `http` | `go` | —（標準の語彙 `http` の型だけ） |
| 6 | `gen/go/client` | `client` | `go` | —（三つの op は、どれも配線。中身は、基底） |
| 7 | `gen/go/flows` | `flows` | `go`、`go-design` | 人: `app/flowtest`（フローのケースと、要求ごとの入れ物の中身）。フローの配線は、基底。口と、走らせる関数は、`go-design` |

- Go の七つの単位（1〜7）は、どれも基底 `go` を一つ持ち、相乗りの依存（`go-http` は `go` と `go-valid`、`go-ratelimit` と `go-design` は `go`）をすべて並べている（`main/docs/config.md`「基底と相乗り」）。
- 使う型の名前空間は、どれも `go` の単位を持つ（同「型の置き場」）: `type` は単位 1、`rate` は単位 2、`http` は単位 5、`server`、`client`、`flows` は、自分の単位。**`rate` は語彙の名前空間**で、その例外 `rate.LimitExceeded` を `server` の出力が使う（`login` の `Op.signature.exceptions` にある。同「型の置き場」の表の 3）ので、単位が要る。単位 2 がなければ CFG_REQ15。
- `gen/go/server` の単位だけ、`[emit.options.go-http]` で `validate = true` を渡す（P16）。
- **単位の継ぎ目**（`main/docs/config.md`「継ぎ目」）: 単位 3 は `db.transaction` → `go-sqlite`、単位 4 は `rate.limited` → `go-ratelimit`（それぞれのマニフェストの `seams`）。ほかの単位の継ぎ目は空。

### Rust の出力と現在の範囲

- **出力するのは `type`（`gen/rust/type_`）と `store`（`gen/rust/store`）の 2 単位**。`type` は Rust の予約語のため出力先ディレクトリを `type_` にしている（`plugins/rust/spec/rust.hozo` の `Requirement.RUST_REQ17`）。
- `server` は基底 `rust` が未対応の本体のあるデコレータ（`@audited`）を使い、`client` は `ambient` を持つため Rust 単位には含めていない（同 `Requirement.RUST_REQ22`、未決: #427）。
- Rust の単位には `db` 語彙を読むトランスパイラがないため、`read`・効果の中身は `app-rust/store.rs` の `Memory` が実装している（`@db.transaction` の継ぎ目も未出力）。
- `store` の `export` の op（`addUser` など）は `@http.*` を持たないため HTTP のインテグレーションテストの口を持たない（未決: #345）。また、同一名前空間を複数単位で出力して一つの `server` の下で動かすサンプルは現在持たない（決定 REPO_ADR47、未決: #379）。

### `export` を付けた op

別の名前空間から呼べる op には `export` を付ける（P33）。書く位置は、説明のコメントとデコレータの後ろ、`fn` のすぐ前（`server.hozo:43-45` の `@http.post("/login")`、`@rate.limited`、`export fn login(…)`）。付けていない op は内部で、別の名前空間から呼べばエラー。この仕様で `export` を付けるのは op だけ（書ける宣言は `main/docs/grammar.md`「ファイルと宣言」、意味は `main/docs/check.md`「export」）。型、例外、分類、効果、デコレータは、`export` がなくても、どこからでも参照できる（`server` は `store.Registration` や `type.Unauthorized` を、そのまま書く）。

この仕様の三十一の op のうち、`export` を付けたのは十九。付けたのは、**その名前空間の外に、呼ぶ者がいる op だけ**。

| 名前空間 | `export` を付けた op | 外の呼び手 | 内部の op |
|---|---|---|---|
| `server` | `login`、`logout`、`getMe`、`getOrders`、`getLatestOrder`、`getMyPage`、`placeOrder`、`resendNotices`（八つ） | `go-http` のハンドラ（`@http.*` の入口）。仕様の中に、呼ぶ名前空間はない | 配線 `issueSession`、`authenticate`、`sessionOf` と、人が書く葉 `checkPassword`、`newSession`、`toPublicUser`、`requireFresh`、`pageOf`、`summarize`、`myPage`、`newOrder`、`composeNotice`（十二） |
| `store` | `findUser`、`findUserById`、`findSession`、`listOrders`、`latestOrder`、`addSession`、`removeSession`、`placeOrder`、`recordNotice`（九つ） | `server` の配線 | なし（`read` と効果は op ではなく、`export` を付けられない。使えるのは `store` の配線だけ） |
| `store` | `addUser` | 人が書くコード（二つの main と、テスト）。仕様の中に、呼ぶ名前空間はない | |
| `mailer` | `send` | `server` の配線 `placeOrder` | なし |

迷ったのは `store.addUser` だけ。仕様のどの名前空間も呼ばないので、「別の名前空間から呼べる」という P33 の言い方だけなら、内部でも検査は通る。`export` にしたのは、人が書くコード（起動のときにユーザーを入れる main、テスト）が、`store.New` の返す `Ops` を通して呼ぶため: `Ops` に並ぶのは `export` を付けた op だけなので、付けなければ `store.Ops` から消える。内部にしても、状態の単位の実装（`store.NewUsersTable(db).CreateUser`）を直に呼べば足せるが、それでは main とテストが、保存先の型に結びつく。


## サンプルの中のプラグイン `go-ratelimit`

継ぎ目（`main/docs/config.md`「継ぎ目」、Go での形は `plugins/go/spec/go.hozo` の `Requirement.GO_REQ10`）の、いちばん小さな例。プロジェクトが、自分のデコレータに継ぎ目を持たせるには、それを宣言するプラグインをプロジェクトの中に置く。このサンプルでは `plugins/go-ratelimit/` で、`hozo.toml` の `plugin_dirs = ["plugins"]` が、そこを探索の場所にする（`plugins/language/docs/plugin-protocol.md`「探索」の 1）。**このプラグインの規則の持ち主は、この節**（リポジトリの `docs/` には、文書を持たない）。

| ファイル | 中身 | 今 |
|---|---|---|
| `plugins/go-ratelimit/hozo-plugin.toml` | マニフェスト: 語彙 `rate.hozo` と、トランスパイラ `go-ratelimit`（`language = "go"`、`requires = ["go"]`、`seams = ["rate.limited"]`） | ある |
| `plugins/go-ratelimit/rate.hozo` | 語彙 `rate`: 例外 `LimitExceeded`（`@http.status(429)`）と、デコレータ `decorator fn limited(): throws LimitExceeded prevents effects` | ある |
| `plugins/go-ratelimit/main.go`、`emit.go` | トランスパイラの実装（下の「実装」） | ある |
| `plugins/go-ratelimit/emit_test.go`、`testdata/` | 実装の単体テストと、その入力・ゴールデン（下の「実装」） | ある |
| `gen/go/server/ratelimit.go` | 期待する出力 | ある |

### 語彙と、型の置き場

- **デコレータ `rate.limited`**: 付いた op を呼べる頻度を制限する。制限を超えた呼び出しは、op の中身を呼ばずに `rate.LimitExceeded`。引数はない（何回まで、どの間隔で、を仕様には書かない。数え方は、実行のときに人が渡す）。`outer throws` ではない（前の `@external`）: 同じ名前空間の配線から呼んでも、例外は返る。`prevents effects` は、制限を超えたときに中身を呼ばないこと。
- **例外 `rate.LimitExceeded`** は、語彙の名前空間 `rate` に置いた（`http.BadRequest` と同じく、仕組みの語彙が、その失敗の例外を持つ）。`@http.status(429)` は、標準の語彙 `http` のデコレータで、`go-http` が読む（材料）。Go の型は、`rate` の単位（単位 2。`gen/go/rate/types.go`）の基底が出し、`gen/go/server` の `http.go` と `ratelimit.go` は、それを import する。プロジェクトの型の名前空間（`type`）に置いて、デコレータの引数で渡す形（`@rate.limited(type.TooManyRequests)`）も書けるが、語彙だけで閉じる方を取った。
- 語彙のファイルは `plugin_dirs` の下にあるので、仕様としては読まれず（`sources` から除かれる）、`go-ratelimit` が使うプラグインである（単位 4 が、そのトランスパイラを書いている）ので、語彙として読まれる（`main/docs/vocab.md`「読み込み」）。

### 出力の規則

`go-ratelimit` は、Go の基底 `go` に相乗りし、`plugins/go/spec/go.hozo` の `Requirement.GO_REQ2` の「相乗りのファイル」の決まりに従う。

- **対象**は、基底の `Seams` のメソッドのうち、自分が宣言した継ぎ目のもの: `plugins/go/golang` の `ShapeOf(view).Seams` のうち、`Transpiler` が `go-ratelimit` のもの（この仕様では、`server.login` の `@rate.limited` の一つ）。一つもなければ、ファイルを出さない。
- **ファイル**は、N の入口のパッケージに `ratelimit.go` を一つ。先頭は `// Code generated by hozoc go-ratelimit <版>; DO NOT EDIT.`。公開の名前は `RateLimiter`、`RateSeams`、`NewRateSeams` の三つ。非公開の名前を足すなら、前置きは `rate`。
- **`RateLimiter`** は、人が実装するインターフェース: `Allow(ctx context.Context, op string) bool`。`op` は、op の FQN。呼んでよければ `true` で、数えるのもこの中。
- **`RateSeams`** は、継ぎ目の実装の型（値の型。`struct{ limiter RateLimiter }`）。`NewRateSeams(limiter RateLimiter) RateSeams` が作る。対象の継ぎ目ごとに、基底と同じ名前と形のメソッド（`plugins/go/golang` の `SeamMethod` と `SeamSignature`）を、対象の並びのまま持つ:

```go
func (s RateSeams) <Op>RateLimited(<op の形の引数>, body func(<op の形の引数>) <op の形の戻り値>) <op の形の戻り値> {
	if !s.limiter.Allow(ctx, "<op の FQN>") {
		return <零値>, rate.LimitExceeded{}
	}
	return body(ctx, <引数>)
}
```

- 戻り値のない op では、`return rate.LimitExceeded{}` と `return body(ctx, <引数>)`。零値は、基底の規則（`plugins/go/spec/go.hozo` の `Requirement.GO_REQ8` の「呼び出し」）。例外の型は、`rate` の型の置き場の入口のパッケージから import し（`plugins/go/golang` の `HomeOf`）、値で返す。
- **`var _ Seams = RateSeams{}`** は、基底の `Seams` のメソッドが、すべて自分の対象のときだけ出す（単位に、継ぎ目を宣言したほかのトランスパイラがいれば、`RateSeams` だけでは `Seams` を満たさない。そのときは、人が、それぞれの型を一つの構造体に埋め込む。`plugins/go/spec/go.hozo` の `Requirement.GO_REQ10` の「継ぎ目の実装」）。
- op の入力と出力の値は変えない（`docs/requirements.md`「書き方の指針」）: 受け取った引数を、そのまま `body` に渡し、`body` の戻り値を、そのまま返す。
- コメントは、期待する出力のとおり（`RateLimiter` と、そのメソッド、`RateSeams`、`NewRateSeams` は決まった文。メソッドは `// <メソッド名> は op <FQN> に付いた @rate.limited の継ぎ目: limiter が許さなければ、中身を呼ばずに rate.LimitExceeded。許せば、中身をそのまま呼ぶ。`）。
- オプションはない。診断は二つで、どちらも error（`emit` の応答の `errors`）: **GORATE-1** は、`[emit.options.go-ratelimit]` に、知らないキーがある（位置なし）。**GORATE-2** は、公開の名前（`RateLimiter`、`RateSeams`、`NewRateSeams`）が、N の定義のパッケージの名前（型など。`plugins/go/spec/go.hozo` の `Requirement.GO_REQ3`）と当たる（位置は当たった宣言。対象がなく、ファイルを出さない出力には出ない）。warning は返さない。Dir(U, N) の上に `go.mod` がないことは、基底が報告し（GO-1）、このトランスパイラは何も返さない。

### 数え方は、人が渡す

制限の数え方（何回まで、どの間隔で、何ごとに）は、仕様にも、プラグインにもない。`go-ratelimit` の出力は、インターフェース `server.RateLimiter` を出すだけで、実装は人が書く: `app/limiter.go` の `app.Limiter`（op ごとに、`Window` の間に `Max` 回まで）。組み立ては、`server.NewRateSeams(limiter)` を、`server.New` の最後の引数 `seams` に渡す一行（`app/onsqlite/compose.go:29`）。葉の op（`Leaves`）と同じく、渡し忘れはコンパイルエラーになる。

### 実装

`plugins/go-ratelimit/` の `main` パッケージ（`example.com/shop-server/plugins/go-ratelimit`。マニフェストの `wasm` は、これを WASM にビルドした `plugin.wasm`）。サンプルのモジュールの中のパッケージで、リポジトリの公開の SDK（`plugin`、`plugins/go/golang`）を、`go.mod` の `replace` を通して import する。`main.go` が入口、`emit.go` が中身。

- **ブラックボックスのテスト**は、リポジトリの `TestSamples` の `transpilers/go-ratelimit`: `gen/go/server/ratelimit.go` とバイト単位で比べる。
- **統合テスト**は `emit_test.go`（このモジュールの `go test ./...` が走らせる。`TestSamples` の `go`）。サンプルが使わない場合を、小さな入力 `testdata/<名前>/`（`hozo.toml` と `.hozo`）とゴールデン `testdata/<名前>/expected/` で確かめる: `seams`（戻り値のない op、零値の各行、当たる引数名、内部の op、継ぎ目を宣言したトランスパイラがもう一つある単位、対象のない名前空間）、`gorate1`、`gorate2`（診断）。生成したコードは、基底のプラグインをビルドして出させた基底のファイルと合わせて、一時のモジュールで `go vet` を通し、`testdata/seams/behavior_test.go` で動かす（制限を超えれば中身を呼ばず、零値と `rate.LimitExceeded` を返す。許せば、引数と戻り値をそのまま通す）。
- 入力の `View` は、本体の、テストの補助（`main/hozotest` の `Views`）が、`testdata/<名前>/` の仕様を解析して返す（`docs/testing.md`「プラグインの統合テスト」）。そのために、このモジュールの `go.mod` は、本体（`github.com/mew-ton/hozo/main`）を `require` する。ゴールデンを置き直すのは、このディレクトリで `GOTOOLCHAIN=local go test ./plugins/go-ratelimit -update`。
- `testdata/seams/app.hozo` の、状態に触れる op（`add`、`lookup`）は、`read`（`itemById`）と効果（`addItem`）を呼ぶ配線。`testdata/seams/behavior_test.go` の、状態の単位の見立て `items` は、単位 `shop.ItemsState` のメソッド（形で決まる `IsEmpty` と `Get`、`ItemById`、`AddItem`）を、すべて自分で書く。葉の見立て `leaves` も同じで、どちらも、生成したインターフェースを埋め込まない: メソッドが足りないか、名前が違えば、`New` に渡すところでコンパイルできない（埋め込んでいた間は、名前の違うメソッドが、実行のときの nil の呼び出しになっていた）。ゴールデン（`expected/`）は、R4 で変わっていない: `add` と `lookup` の op の形は、同じ。

本体の側に要るもの（マニフェストの `seams` と `requires`、`View.config.seams`、基底 `go` の二層と `Seams`）は、できている。継ぎ目を宣言する二つ目の例は、リポジトリの `go-sqlite` の `@db.transaction`（`plugins/go-sqlite/spec/go-sqlite.hozo` の `Requirement.GOSQL_REQ8`）。

## ファイルの出どころ

| ファイル | 出どころ |
|---|---|
| `type.hozo`、`store.hozo`、`server.hozo`、`mailer.hozo`、`smtp.hozo`、`design.hozo`、`client.hozo`、`flows.hozo`、`hozo.toml` | 人が書く（入力） |
| `plugins/go-ratelimit/hozo-plugin.toml`、`rate.hozo` | 人が書く（サンプルの中のプラグインのマニフェストと語彙。入力） |
| `sample.json` | 人が書く（各トランスパイラが出すファイル。`../README.md`「sample.json」） |
| `go.mod`、`go.sum` | 人が書く（「モジュール」） |
| `gen/go/type/doc.go` `types.go` | `go` |
| `gen/go/type/validate.go` | `go-valid` |
| `gen/go/rate/doc.go` `types.go` | `go` |
| `gen/go/store/doc.go` `types.go` `ops.go` `states.go` `wiring.go` | `go`（`types.go` は、型のパッケージの再公開） |
| `gen/go/store/types/doc.go` `types.go` | `go`（型のパッケージ: `store` は関数を持つので、型（ここでは、効果の定数）を、分けて置く。`plugins/go/spec/go.hozo` の `Requirement.GO_REQ2` の「型のパッケージ」） |
| `gen/go/store/db.go` | `go-sqlite` |
| `gen/go/store/storetest/doc.go` `fakes.go` | `go`（テストのパッケージ: `store` の、状態の単位と継ぎ目の、にせものと、`NewOps`。`plugins/go/spec/go.hozo` の `Requirement.GO_REQ13`） |
| `gen/go/server/servertest/fakes.go` | `go`（`server` の、葉と、`mailer` の op と、継ぎ目の、にせものと、`NewOps`） |
| `gen/go/server/inner/doc.go` `types.go` `ops.go` `wiring.go` | `go`（内側のパッケージ: すべての定義。`server` は内部の op を持つので、出力を二つに分ける） |
| `gen/go/server/types/doc.go` `types.go` | `go`（型のパッケージ: `server` の型の定義。内側の `types.go` は、その再公開） |
| `gen/go/server/types/validate.go` | `go-valid`（型にメソッドを足すので、型のパッケージ） |
| `gen/go/server/doc.go` `types.go` `ops.go` | `go`（入口のパッケージ: 内側の再公開と、`export` の op だけの `Ops`） |
| `gen/go/server/http.go` | `go-http`（入口のパッケージ） |
| `gen/go/server/servertest/http.go` `hozo-tests.go-http.json` | `go-http`（テストのパッケージ: 八つの入口の、インテグレーションテストの口と、その、テストの対応表。`plugins/go-http/spec/go-http.hozo` の `Requirement.GOHTTP_REQ4`） |
| `gen/go/server/ratelimit.go` | `go-ratelimit`（入口のパッケージ） |
| `gen/go/server/servertest/doc.go` `leaves.go` `hozo-tests.go.json` | `go`（テストのパッケージ: `server` の葉の op の、単体テストの口と、その、テストの対応表。`plugins/go/spec/go.hozo` の `Requirement.GO_REQ12`。`type`、`rate`、`http` は、葉の op も、述語で決まる値の分類も、にせものにするものも持たないので、テストのパッケージを持たない） |
| `gen/go/http/doc.go` `types.go` | `go` |
| `gen/go/client/doc.go` `ops.go` `wiring.go` | `go`（`client` は、内部の op を持たないので、出力を分けない。型も持たないので、`types.go` はない） |
| `gen/go/client/clienttest/doc.go` `fakes.go` | `go`（テストのパッケージ: `Fakes` と `NewOps`。`server` の op は、相手の入口なので、にせもの） |
| `gen/go/flows/doc.go` `types.go` `ops.go` `wiring.go` | `go` |
| `gen/go/flows/flowstest/doc.go` `fakes.go` | `go`（テストのパッケージ: `Fakes` と `NewOps`。`client` の出力を、本物で通す） |
| `gen/go/flows/flowstest/design.go` `hozo-tests.go-design.json` | `go-design`（テストのパッケージ: フローの E2E テストの口と、要求ごとの、テストの入れ物の口と、その、テストの対応表。`plugins/go-design/docs/plugin-go-design.md`。基底が、同じパッケージに出すのは、`doc.go` と `fakes.go`） |
| `gen/rust/type_/mod.rs` `types.rs` | `rust`（`types.rs` は、型と、その JSON の読み書きの `impl`） |
| `gen/rust/store/mod.rs` `types.rs` `ops.rs` `states.rs` `wiring.rs` | `rust`（`types.rs` は、効果の定数。`store` は、葉も、別の名前空間の op も、継ぎ目も持たないので、`ops.rs` は、`Ops` と `Impl` だけ） |
| `gen/rust/store/testkit/mod.rs` `fakes.rs` | `rust`（テストのモジュール: 状態のにせものと、`Fakes` と `new_ops`。`store` は、葉も、述語で決まる分類も、継ぎ目も持たないので、口のファイルと、テストの対応表はない。`plugins/rust/spec/rust.hozo` の `Requirement.RUST_REQ12`、`Requirement.RUST_REQ13`） |
| `gen/rust/lib.rs` | 人が書く: Rust のクレートのルート（`mod` の宣言だけ。`sample.json` の `handwritten`） |
| `Cargo.toml`、`Cargo.lock` | 人が書く: Rust のクレートの定義（`../README.md`「置き方」の「Rust のクレート」） |
| `gen/*/*/.hozoc-outputs.json` | hozoc の記録（`spec/cli.hozo` の `write`）。その出力のすべてのファイルのパス（`gen/go/server` の記録は、`inner/` の下のファイルも持つ） |
| `app/leaves.go`、`app/mailer.go`、`app/limiter.go` | 人が書く: `server` の葉の op 十の本体（`server.Leaves` を満たす型）、`mailer.send` の実装（`server.MailerOps` を満たす型）、`@rate.limited` の数え方（`server.RateLimiter` を満たす型）。保存先を知らない |
| `app/onsqlite/compose.go` | 人が書く: 組み立て（`server` を `gen/go/store` の上に）。`NewFlows` は、その上に、`client` と `flows` を重ねる |
| `app/cmd/shop-sqlite/main.go` | 人が書く: その組み立てで待ち受ける main |
| `app/handlertest/`、`app/storetest/`、`app/flowtest/` | 人が書く: 組み立て（`app/onsqlite`）が走らせるテスト（HTTP から見た振る舞い、`store` の op と状態の問い合わせの振る舞いのうち、保存先によらずに言えること、フローの E2E テストと、要求のテスト）。試す相手は、組み立てる関数で受け取る |
| `app/*_test.go`、`app/*/*_test.go` | 人が書く: テスト（「人が書いたもの」） |
| `app-rust/store.rs`、`app-rust/json.rs` | 人が書く: Rust のテスト（`Cargo.toml` の `[[test]]`。「人が書いたもの」） |

## モジュール

- サンプルは自分のモジュール `example.com/shop-server`（`go.mod`）。生成したコードが import する `github.com/mew-ton/hozo/plugins/go/runtime` は `replace github.com/mew-ton/hozo => ../../..` で解決する。
- SQLite のドライバは cgo の要らない `modernc.org/sqlite`。import するのは人が書くコード（`app/cmd/shop-sqlite` と、テスト）だけ。期待する出力（`gen/`）は `database/sql` しか import しない。
- ドライバは `v1.46.1` に固定している。それより新しい版は、リポジトリが使う Go（1.24）より新しいツールチェーンを求める。`GOTOOLCHAIN=local` で動かす。

```
GOTOOLCHAIN=local go vet ./... && GOTOOLCHAIN=local go test -race ./...
GOTOOLCHAIN=local go run ./app/cmd/shop-sqlite   # http://localhost:8080。ユーザー alice@example.com / password123 を入れる
```

## 各トランスパイラの規則

規則の持ち主は設計文書。下の五つの節は、文書への入口と、この仕様が規則のどこを使っているかだけを書く。`go-ratelimit` の規則は、上の「サンプルの中のプラグイン」。

## 基底 `go` が従う規則

持ち主は `plugins/go/spec/go.hozo`。この README が前に持っていた規則の、移した先:

| 前の項目 | 文書の見出し |
|---|---|
| 出すもの、`in` | 言語の約束 `language.contracts.Base.Targets`（`plugins/language/spec/language.hozo`）。Go での形の置き場は `plugins/go/spec/go.hozo` の `Requirement.GO_REQ1` |
| ヘッダ、ファイル、パッケージ | 同「配置」 |
| 継承した model | 同「model」 |
| 実装はインターフェースで受け取る、`Ops`、`Leaves`、状態の単位（`read` と効果のメソッド）、`<Ns>Ops` | 同「実装を受け取る口」 |
| 内部の op | 同「内側のフォルダと入口」 |
| メソッドの形、コメント | 同「op の形」「コメント」 |
| `New`、パッケージの変数はない、「実装がない」を返す道はない | 同「New」「実装を受け取る口」 |
| 配線の `match`、アーム | 同「match」 |
| 分類 | 同「分類」 |
| デコレータ（何も出さない） | 同「デコレータ」「継ぎ目」（読む者が継ぎ目を宣言したデコレータにだけ、二層と `Seams` を出す） |

この仕様が使っている出力の形: 分けない出力（`gen/go/type`、`gen/go/rate`、`gen/go/store`。内部の op がない）と、分けた出力（`gen/go/server`。内側 `inner` と入口）。継ぎ目は、配線の op 二つに一つずつ: `server.login` の `@rate.limited`（単位 4）と、`store.placeOrder` の `@db.transaction`（単位 3）。

この仕様が使っていない規則（文書にはある）: `nullable` と `single` の状態、状態を名前で読む配線、直に呼ぶ組み込みの効果（形で決まる命令 `Post` / `Put` / `Delete`）、遷移を宛先にする効果、述語で決まる分類、union、値のアーム、`const x = match`、`bind`、`never` を返す op、引数を持つ例外と `throw E(値)`。継ぎ目では: 葉と `never` を返す op の継ぎ目、一つの op の二つ以上の継ぎ目（入れ子）、内部の op の継ぎ目、継ぎ目を宣言したトランスパイラが二つ以上の単位。

この仕様での、op ごとの形（`plugins/go/spec/go.hozo` の `Requirement.GO_REQ6`、`Requirement.GO_REQ7` の「op の置き場」、`Requirement.GO_REQ10`（継ぎ目）を当てはめたもの）:

| op（`server`） | 種類 | `export` | 純粋か（言語の事実。形には効かない） | `throws` | メソッドの形（どれも同じ） | Go で現れるところ |
|---|---|---|---|---|---|---|
| `login` | 配線 | ある | いいえ（デコレータ `@http.post` と `@rate.limited` があり、純粋でない op も呼ぶ） | ある（自分の `type.InvalidCredentials` と、`@rate.limited` が足す `rate.LimitExceeded`） | `ctx` を取り、`error` を返す | 入口と内側の `Ops` の `Login`。**継ぎ目を持つ**ので二層: 外側は `inner/ops.go` の `ops.Login`（`o.seams.LoginRateLimited(ctx, in, o.loginBody)`）、中身は `inner/wiring.go` の非公開のメソッド `loginBody`。継ぎ目の口は `Seams` の `LoginRateLimited`、その実装は `go-ratelimit` の `RateSeams` |
| `logout`、`getMe`、`getOrders`、`getLatestOrder`、`placeOrder` | 配線 | ある | いいえ（デコレータ `@http.*` があり、純粋でない op も呼ぶ） | ある | `ctx` を取り、`error` を返す | 入口と内側の `Ops` のメソッド（`Logout`）。本体は `inner/wiring.go` の、`ops` の公開のメソッド。`go-http` のハンドラが、入口の `Ops` を通して呼ぶ |
| `issueSession`、`authenticate`、`sessionOf` | 配線 | ない | いいえ（純粋でない op を呼ぶ: 順に `store.addSession`、`sessionOf`、`store.findSession`） | ある | `ctx` を取り、`error` を返す | 内側の `Ops` のメソッド（`Authenticate`）だけ。入口の `Ops` にはない。本体は `inner/wiring.go` の、`ops` の公開のメソッド |
| `checkPassword`、`requireFresh` | 葉 | ない | はい（デコレータも `reads` も効果もない） | ある | `ctx` を取り、`error` を返す | `Leaves` のメソッド（`CheckPassword`。人が実装する）と、内側の `Ops` のメソッド。`ops` のメソッドは、`o.leaves.CheckPassword(…)` を呼ぶだけ（`inner/ops.go`） |
| `newSession`、`toPublicUser`、`pageOf`、`newOrder`、`composeNotice` | 葉 | ない | はい（同じ） | ない | `ctx` を取り、`error` を返す（`(T, error)`） | 同じ（`Leaves` の `NewSession` と、内側の `Ops` の `NewSession`） |

`store` の十の op は、どれも `export` を付けた配線で、`read` か効果を呼ぶ（九つは一つだけ、`placeOrder` は効果を二つ）。本体は `gen/go/store/wiring.go` の、`ops` のメソッド（`return o.users.UserByEmail(ctx, email)`）。どれも、`ctx` を取り、`error` を返す（`throws` を書いている op は、ない。`addUser` だけが、呼ぶ効果 `createUser` から、例外 `type.EmailTaken` を、計算で持つ）。**五つの `read` と五つの効果は、op ではなく、読む状態・宛先の状態の単位（`<状態>State`）のメソッド**（`plugins/go/spec/go.hozo` の `Requirement.GO_REQ7` の「状態の単位」。`gen/go/store/states.go`）: `users` に `UserByEmail`、`UserById`、`CreateUser`、`sessions` に `SessionByToken`、`CreateSession`、`DeleteSession`、`orders` に `OrdersOfUser`、`LatestOrderOf`、`CreateOrder`、`notifications` に `NotifyUser`。`placeOrder` の二つの効果は、宛先が `orders` と `notifications` に分かれるが、それぞれの状態の単位のメソッドで、二つをまたぐ口は要らない。`placeOrder` は、継ぎ目を持つので二層（外側は `gen/go/store/ops.go` の `ops.PlaceOrder`、中身は `gen/go/store/wiring.go` の `placeOrderBody`）。`mailer.send` は、デコレータ `@smtp.sendMail` を持つ葉なので純粋でない（`mailer.hozo`）。`server.MailerOps` と `server.StoreOps` のメソッド（`mailer.send` と、`store` の九つ）は、相手がどれも純粋でないので、`ctx` を取り、`error` を返す。`mailer` に Go の単位を置けば、そこに出る `Ops` の `Send` も同じ判定で同じ形になり、その `Ops` は `server.MailerOps` をそのまま満たす。

**デコレータごとの、出力への効き方**（`plugins/go/spec/go.hozo` の `Requirement.GO_REQ9` の四つの形）:

| デコレータ | 読むトランスパイラ | 形 | 基底の出力への効き方 |
|---|---|---|---|
| `@http.post` / `@http.get`（op） | `go-http` | 入口を作る（ハンドラ） | なし |
| `@http.header` / `@http.query` / `@http.body` / `@http.bodyObj`、`@http.required` / `@http.default`（フィールド）、`@http.status`（例外） | `go-http` | 材料にする | なし |
| `@db.table`（状態） | `go-sqlite`（単位 3） | 実装を出す（`<状態>Table`） | なし |
| `@db.text` / `@db.datetime` / `@db.json`、`@db.key` / `@db.unique` / `@db.ref`（フィールド） | `go-sqlite`（単位 3） | 材料にする（`type` の単位 1 では、どのトランスパイラも読まない: 印） | なし |
| `@db.find` / `@db.list` / `@db.latest`（`read`）、`@db.insert` / `@db.delete`（効果） | `go-sqlite`（単位 3） | 実装を出す（`<状態>Table` の、その `read` と効果のメソッド） | なし（`read` と効果の口は、デコレータによらず、基底が出す。単位 4 でも同じ） |
| `@db.transaction`（op） | `go-sqlite`（単位 3） | 継ぎ目を要る | 二層・`Seams`・`New` の引数 `seams` |
| `@valid.*`（scalar、フィールド） | `go-valid` | 材料にする（`Validate`） | なし |
| `@rate.limited`（op） | `go-ratelimit`（単位 4） | 継ぎ目を要る | 二層・`Seams`・`New` の引数 `seams` |
| `@smtp.sendMail`（op） | なし（`mailer` には単位もない） | —（印） | なし |

## `go-valid` が従う規則

持ち主は `plugins/go-valid/spec/go-valid.hozo`。出すファイルは `validate.go` 一つ（定義のパッケージ: `gen/go/type/` と、`gen/go/server/inner/`）。

- この仕様で `Validate` を持つ型（同「Validate を持つ型」）: `type` の `Email`、`Password`、`User`、`PublicUser`、`OrderLine`、`Order`。`server` の `Credentials`、`LoginInput`、`LoginOk`、`PlaceOrderInput`（`AuthInput` と `GetOrdersInput` にはない）。
- `server` の `Validate` は `type` の型のメソッドを呼ぶので、`type` の単位も `go-valid` を並べている（同「出力」の GOVALID_REQ7）。
- `server` のメソッドは内側のパッケージの型に付く。入口の型は別名なので、入口の名前（`LoginInput`）の値も、同じメソッドを持つ。`go-http` は、型ごとに `in.Validate()` を書かず、補助 `httpValidate` が、実行時に、値が `Validate` を持つかを見る。

## `go-sqlite` が従う規則

持ち主は `plugins/go-sqlite/spec/go-sqlite.hozo`。出すファイルは `db.go` 一つ（入口のパッケージ）。

- **五つの `read` と五つの効果は、どれも `db` の語彙のデコレータを持つ**（同「read の中身」「効果の中身」）: `read` は、`@db.find` が四つ（`userByEmail`、`userById`、`sessionByToken`、`latestOrderOf`）、`@db.list` が一つ（`ordersOfUser`）。効果は、`@db.insert` が四つ、`@db.delete` が一つ（`deleteSession`）。表は、宣言の `reads` の状態か、効果の宛先の状態で、列は、引数の名前（`email`、`id`、`token`、`userId`）。形で決まる問い合わせは、四つの状態に `IsEmpty` と `Get` で八つ。四つの型（`UsersTable`、`SessionsTable`、`OrdersTable`、`NotificationsTable`）は、合わせて十八のメソッドを持ち、どれも基底の口（四つの状態の単位）を満たす。op の中身は出さない（基底の配線が、これらのメソッドを呼ぶ）。
- **`@db.find` が一行に決まる理由は、三通り**（同「read の中身」）: `userById` と `sessionByToken` は、引数がキー（`@db.key`）。`userByEmail` は、引数が一意の列（`@db.unique`）。`latestOrderOf` は、引数（`userId`）では決まらず、`@db.latest("placedAt")` が、いちばん新しい一行に決める（`ORDER BY "placedAt" DESC, rowid DESC LIMIT 1`）。
- **`placeOrder` は、`@db.transaction` の継ぎ目で、一つのトランザクションになる**（同「トランザクション」）: `go-sqlite` の `DbSeams` が、始めて、基底の配線の本体（二つの効果を順に呼ぶ）を呼び、確定する。失敗すれば、取り消す。二つの効果のメソッド（`OrdersTable.CreateOrder`、`NotificationsTable.NotifyUser`）は、受け取った `ctx` が運ぶトランザクションで、文を実行する。組み立ては、四つの表の型と `store.NewDbSeams(db)` を `store.New` に渡す一行（`app/onsqlite/compose.go`）。
- 列と引数の型（同「列と引数の型」）は、どの `read` と効果でも等しい（`email: type.Email`、`id: type.UserId`、`token: type.Token`、`userId: type.UserId`）。条件は、どれも `"<列>" IS ?1` で、引数は、その列のしまい方の補助で包む（どれも `@db.text` の列なので `dbText(…)`）。
- **しまい方**（同「しまい方」）: 四つの表の十五の列は、`@db.text` が十、`@db.datetime` が二、`@db.date` が一、`@db.time` が一、`@db.json` が一。`dbArgs<Model>` と `dbScan<Model>` は、フィールドごとに、しまい方の補助の呼び出し一つ。scalar（`type.UserId` など）と核の型（`string`）を、書き分けていない。
- **省略可能な列は、二つ**（同「表」）: `Order` の `deliverOn` と `deliverFrom` だけが、省略可能で、`NOT NULL` が付かず、`dbArgsOrder` と `dbScanOrder` の行に `dbNullable` が付く。ほかの十三のフィールドは、どれも省略可能でなく、`NOT NULL`。三つの `@db.ref(User)` は、どれも先が決まる（要素の型が `type.User` の表の状態は `users` の一つで、`User` の `@db.key` は `id` の一つ）。
- デコレータを付けていない `read` か効果があるときの形（人が、プラグインの型を埋め込んで書き足す。文は `store.Conn` を通す）は、この仕様では起きないので、見立ての型で確かめている（`app/onsqlite/store_test.go` の `partialUsers` と `humanUsers`）。
- この仕様が使っていない規則: 省略可能なフィールドの列（と、`T?` の列と比べる引数）、`@db.int` / `@db.float` / `@db.bool` の列、`@db.update`、引数のない `@db.list`、二つ以上の引数の条件、`@db.where`、`@db.list` に足した `@db.latest`、複数の `@db.key`、形で決まる `Post`、戻り値のある op の `@db.transaction`、入れ子になる `@db.transaction` の op（継ぎ目の実装のメソッドを、テストが二重に呼んで確かめている）。

## `go-http` が従う規則

持ち主は `plugins/go-http/spec/go-http.hozo`。出すファイルは、入口のパッケージの `http.go`（この見出し）と、テストのパッケージの `http.go`（インテグレーションテストの口。「インテグレーションテストの口で変えたこと」）。**通信の上の形（要求と応答の JSON）の持ち主も、その文書の「通信の形」**で、`app/handlertest` が文字列のまま比べている JSON は、その実物。

- この仕様では、`@http.*` の付いた op と、`server` の `export` を付けた op が、同じ六つ。`NewHandler` が受け取る `Ops` は、ハンドラが呼ぶ op ちょうど。
- **六つのハンドラは、同じ形**（同「出力」）: `var in <Model>`、`req := httpRequest{r: r}`、フィールドごとの一行、`req.ok`、`httpValidate`、op の呼び出し、`httpWriteResult`（`gen/go/server/http.go:31-144`）。フィールドの読み方は四通りで、どれもデコレータとその引数だけで決まる: `req.bodyObj(&in.Body)`（`@http.bodyObj`）、`req.header("Authorization", &in.Token)`（`@http.header("Authorization")`）、`req.query("page", &in.Page, httpDefault(1))`（名前を省いた `@http.query` と、`@http.default(1)`）、`req.body("lines", &in.Lines, httpRequired)`（名前を省いた `@http.body` と、`@http.required`）。
- **項目がないときの扱いは三通りで、どれもデコレータだけで決まる**（同「入力の読み方」）: `lines`（`@http.required`）は 400、`page`（`@http.default(1)`）は 1、三つの入力の `token`（どちらもない。省略可能）は、値がないまま op に渡り、op の中の配線 `authenticate` が 401 にする。
- `gen/go/server` の単位だけが `validate = true` を渡す（同「オプション」）。`httpValidate` は、六つのハンドラのすべてにある。入力が `Validate` を持つ（`LoginInput`、`PlaceOrderInput`）か、持たない（`AuthInput`、`GetOrdersInput`）かは、実行時に見る。
- **成功の応答は、実行時に決まる**（同「通信の形」の「成功の応答」）: `logout`（戻り値がない）は、いつも 204。`getLatestOrder`（`type.Order?`）は、注文がなければ 204、あれば 200。`getOrders`（`type.Order[]`）は、注文がなくても 200 と `[]`。どのハンドラも、同じ `httpWriteResult` を呼ぶだけで、ステータスを書かない。
- **`@http.status` を持つ例外は三つ**: `type.InvalidCredentials`（401）、`rate.LimitExceeded`（429）、`type.Unauthorized`（401）。並びは、経路の op の宣言順と、その `exceptions` の順（`login` の二つが先）。`rate.LimitExceeded` は、語彙 `rate` の例外で、`login` の `throws` には書かれていないが、`@rate.limited` が足すので `login` の `Op.signature.exceptions` にあり、`go-http` は、ほかの例外と同じに扱う（`gen/go/rate` を import する）。`go-http` は、`go-ratelimit` も、継ぎ目も知らない。
- この仕様が使っていない規則: 名前を書いた `@http.query` と `@http.body`、名前を省いた `@http.header`、ヘッダとクエリの全体の形（`@http.headerObj`、`@http.queryObj`）、二つ以上の本文の項目、`@http.required` のヘッダとクエリ、`@http.default` のヘッダと本文の項目、どちらもない省略可能でない項目（零値のまま渡る）、`int` 以外のクエリ、引数を持つ例外（`value` のある失敗の応答）、record の戻り値。

v1 の規則から変えたのは三つ: `r.Context()` を渡す（P29）、制約の検査（P15、P16）、op を呼ぶ前の失敗の本文（v1 は `{"error":"http.BadRequest","message":"…"}`。「分かったこと」N44）。P33 で足したのは、`export` のない op についての規則一つ。決定 LANG_ADR22、DB_ADR5、DB_ADR6、GOSQL_ADR3、HTTP_ADR22、GOHTTP_ADR1、GOCLI_ADR2、GOHTTP_ADR2 で変えたのは、上の、同じ形のハンドラと、実行時に決まる成功の応答と、要求のどこから読むかの六つのデコレータ。決定 HTTP_ADR3、HTTP_ADR4、GO_ADR20 で変えたのは、項目がないときの扱い（`@http.required`、`@http.default`）と、入力を `var` で置くこと。

## `go-design` が従う規則

持ち主は `plugins/go-design/docs/plugin-go-design.md`。出すファイルは、単位 7 の、テストのパッケージの `gen/go/flows/flowstest/design.go` と、その、テストの対応表 `hozo-tests.go-design.json`。

- **フローは一つ**（同「E2E テストの口」）: `flows.signInAndOrder`。`SignInAndOrderFlowCase` のフィールドは、フローの三つの引数（`Email`、`Password`、`Lines`）と、`Given`、`Then`。フローは、値（`flows.Ordered`）を返すので、`Then` は `func(t *testing.T, got flows.Ordered)`。
- **フローの op の決まり**（同「フローの op の決まり」）は、どれも満たしている: `export` が付き、配線で、呼ぶ先の三つ（`client.signIn`、`client.order`、`client.viewOrders`）は、どれも `@prd.usecase.of` の付いた op で、`flows` には、`@prd.usecase.of` の付いた op がない。
- **要求は二つ**（同「要求の、テストの入れ物の口」）: オプション `requirements` に並べた分類 `design.Requirement` のケース `PRD_001`、`PRD_002`。分類 `design.Actor` は、並べていないので、要求ではない。
- **指している設計**（同「指している設計」）は、`server` の三つの op から: `PRD_001` は `server.authenticate`、`server.placeOrder`。`PRD_002` は `server.getOrders`、`server.placeOrder`（宣言順）。どちらも指されているので、warning は、出ない。
- `flows` は、葉の op も、述語で決まる値の分類も持たないので、基底が、テストのパッケージに出すのは、`doc.go` と `fakes.go`（「テストのにせもので足したこと」）だけ。`flowstest` の、テストの口は、`design.go` で、対応表は、`go-design` のものだけ。
- この仕様が使っていない規則: 値を返さないフロー、引数のないフロー、`Given`・`Then` と当たる引数の名前、二つ以上の要求の分類、どこからも指されていない要求、op のほかの宣言からの `@prd.ref`、要求だけの単位、基底が、テストのパッケージを作る出力、診断（GODESIGN_REQ*）。`plugins/go-design` の単体テストが確かめる（`docs/testing.md`「プラグインの統合テスト」）。

## 人が書いたもの

- **`app/leaves.go`**: `server` の葉の op 十の本体。型 `app.Leaves` のメソッドで、`*app.Leaves` が生成された `server.Leaves` を満たす（`app/leaves.go:38`。メソッドが足りなければ、ここでコンパイルできない）。`server.New` の引数 `leaves` に、そのまま渡す。時計、トークンと注文の識別子の作り方、セッションの有効期間、1 ページの件数は `app.Leaves` のフィールドで、テストが差し替える。**どのメソッドも、最初の引数に `ctx` を取り、最後の戻り値に `error` を返す**（`plugins/go/spec/go.hozo` の `Requirement.GO_REQ6`）: `server.Leaves` のメソッドの形（`gen/go/server/inner/ops.go` の `Leaves`）がそう決めていて、違う形のメソッドでは満たせない（コンパイルのときの事実。`app/server_test.go` の先頭の `var` が、メソッド式の代入で確かめる）。七つとも内部の op（`export` がない）で、入口の `server.Ops` にはない。葉の本体のテスト（`app/leaves_test.go` の `TestLeaves`）は、`server.Leaves` として持った `*app.Leaves` のメソッドを直に呼ぶ。`RequireFresh` は、今が期限より前ならセッションをそのまま返し、期限ちょうどから先は `type.Unauthorized`（`app/leaves.go:69-74`）。トークンと識別子を作る関数（`app.Leaves` の `NewToken`、`NewOrderID`）は `error` も返し、`NewSession` と `NewOrder` が、それをそのまま返す: main（`app/cmd/shop-sqlite`）は、乱数を読めないときに、panic にせず、その `error` を返す（ハンドラが 500 にする）。
- **`app/leafcases_test.go`**: 十の葉の、結果ごとの単体テスト。型 `leafCases` が、基底の出した口 `servertest.LeafCases` を満たし、`TestLeafCases` が、`servertest.RunLeaves(t, leaves, leafCases{})` に渡す。書いてあるのは、引数の値と、返り値の確かめ（`Then`）だけ: 葉を呼ぶ所と、結果の見分け（正常か、どの例外か）は、生成したコードが持つ。テストの名前は、`TestLeafCases/<op の FQN>/<結果>`（`TestLeafCases/server.checkPassword/InvalidCredentials`）。結果が二つあるのは、`checkPassword`（`type.InvalidCredentials`）と `requireFresh`（`type.Unauthorized`）で、ほかの七つは、正常のケースだけ。**ケースを欠いた型は、口を満たさない**（`TestIncompleteCasesAreRejected`: 欠いた型を渡す行は、コンパイルできないので、口が求めるメソッドを、リフレクションで確かめる。コンパイルできないことそのものは、リポジトリの `plugins/go` の単体テストが確かめる: `docs/testing.md`「プラグインの統合テスト」）。
- **`app/fakes_test.go`**: 基底が出した、にせものの上のテスト。`TestFakesPlaceOrder`: 端が返す値（セッション）を言うと、`server.placeOrder` の流れが、配線と葉の本物で通り、効果（`createOrder`、`notifyUser`）と `mailer.send` が、言ったとおりの値で、一度ずつ呼ばれる。`TestFakesThrow`: にせもので、例外を起こす四つの道（流れの端が投げる、葉が投げる、端が「ない」を返す、継ぎ目が投げる）。`TestFakesFlow`: `flowstest.NewOps` が、`flows` と `client` の配線を重ね、`client` が呼ぶ `server` の op（相手の入口。流れの端）は、にせものが、言った値を返す。フローが、サーバーなしで通る。`TestFakesFlowThrow`: 相手の入口の境界で起きる例外（`@http.post` の `outer throws` の `http.NetworkError`）を、そのにせもので起こす。`server` の流れのテストには、葉は、人が書いた本物（`app.Leaves`）を渡す。
- **`app/mailer.go`**: `mailer.send` の実装。`*app.Mailer` が `server.MailerOps` を満たし、`server.New` の引数 `mailer` に、そのまま渡す。受け取った `ctx` は、届ける関数（`Deliver`）に渡す。届けられなければ `type.NotificationFailed`。届け方（`Deliver`）はテストが差し替える。`@smtp.sendMail` は、読むトランスパイラがなく、`mailer` には単位もないので、基底は何も出さない: デコレータの意味（SMTP で送る）を実装するのは、`server.MailerOps` を満たす型を書く人。
- **`app/limiter.go`**: `@rate.limited` の数え方。`*app.Limiter` が、`go-ratelimit` の出力の `server.RateLimiter` を満たす（`app/limiter.go:34`）。op ごとに、`Window` の間に `Max` 回まで。時計（`Now`）は、テストが差し替える。`server.NewRateSeams(limiter)` に渡し、その戻り値を `server.New` の最後の引数 `seams` に渡す。数え方のテストは `app/limiter_test.go`。
- **`app-rust/store.rs`**: `gen/rust/store` の `Impl` を、メモリの上の状態の単位で組み立てたテスト。型 `Memory` 一つが、四つの状態の単位（`UsersState`、`SessionsState`、`OrdersState`、`NotificationsState`）を、すべて実装し、`Impl::new` の四つの引数に、同じ値を、`Rc` で写して渡す（`plugins/rust/spec/rust.hozo` の `Requirement.RUST_REQ7`: 一つの値が、二つ以上の口を実装していてよい）。メソッドが一つでも足りなければ、`impl` がコンパイルできない。確かめるのは、`store` の op の振る舞いのうち、保存先によらずに言えること（Go の側の `app/storetest` と同じ見方）と、効果 `createUser` が投げた `type.EmailTaken` を、`hozo_runtime::Error` から取り出せること。
- **`app-rust/json.rs`**: `gen/rust/type_` の型が、約束 `language.contracts.Base.JSON`（`plugins/language/spec/language.hozo`）の形で、JSON に書け、読めること（キーの名前と順、値のない省略可能なフィールド、`null` の配列、知らないキー、日時の形）。省略可能でないフィールドのキーがない JSON は、読めない値（同じ約束）。
- `app` パッケージは保存先を知らない: import するのは `gen/go/server` と `gen/go/type` だけ（`app/leaves_test.go` の `TestNoStorageImport`）。
- **組み立て**: `app/onsqlite/compose.go`。表を作る `store.CreateTables(ctx, db)` を呼び、`go-sqlite` の四つの表の型と `store.NewDbSeams(db)` を `store.New` に渡す。`store.New(…)` の戻り値を `server.New(leaves, mailer, s, server.NewRateSeams(limiter))` の三つ目に渡し、その戻り値を `server.NewHandler` に渡す。組み立ては何度呼んでもよい（パッケージの変数がない）。
- **`app/httpcases_test.go`**: 八つの入口の、インテグレーションテスト。型 `httpCases` が、`go-http` の出した口 `servertest.HTTPCases` を満たし、`TestHTTPCases` が、`servertest.RunHTTP(t, fakeLeaves(), httpCases{})` に渡す。書いてあるのは、入力の値と、流れの端が返す値（`Given`: にせものに、`read` が返す値を言う）と、足りない確かめ（`Then`: どの効果が、何の値で呼ばれたか）だけ: 流れの組み立て（にせものの上の、`server` と `store` の配線）、要求の組み立て、送ること、結果の見分けは、生成したコードが持つ。書くケースは、正常と、op を呼ぶ前の失敗と、Hozo が作れない例外のケース（「インテグレーションテストの作り直しで変えたこと」の表）の、18。テストの名前は、`TestHTTPCases/<op の FQN>/<結果>` と、`TestHTTPCases/<op の FQN>/<例外の名前>/<出どころ>`（`TestHTTPCases/server.placeOrder/Unauthorized/server.sessionOf.LoggedOut`）。`TestIncompleteHTTPCasesAreRejected` は、口のメソッドが、人か AI が書くケースだけであることを、リフレクションで確かめる（Hozo が作れる出どころは、口にない）。
- **`app/flowtest`**（`flowtest.go`）: フローの E2E テストと、要求のテスト。型 `FlowCases` が、`go-design` の出した口 `flowstest.FlowCases` を満たし、`RunFlows` が、`flowstest.RunFlows(t, s.Flows, FlowCases{s})` に渡す。書いてあるのは、フローの引数と、今の状態の用意（`Given`: alice を足す）と、後の状態と返り値の確かめ（`Then`: できた注文が、返ってきた一覧と、`store` の両方に、一つある）だけ: フローの配線は、基底が作り、`Given`、フロー、正常に終わったことの確かめ、`Then` の順は、生成したコードが持つ。テストの名前は、`TestFlows/flows.signInAndOrder`。型 `Requirements` が、口 `flowstest.Requirements` を満たし、要求ごとの入れ物（`PRD_001`、`PRD_002`）に、サブテストを二つずつ持つ（`TestRequirements/design.Requirement.PRD_001/…`）。どの設計を通すかは、入れ物が選ぶ: ここでは、どちらも、操作の op（`client`）を通す。`app/onsqlite/compose_test.go` の `TestFlows`、`TestRequirements` が、走らせる。**口を一つ欠いた型が、コンパイルできないこと**は、段 2・段 3 と同じ分け方: `RunIncomplete`（`app/onsqlite/compose_test.go` の `TestIncompleteFlowCasesAreRejected`）が、口のメソッド（`FlowCases` は、フローごとに一つ。`Requirements` は、要求ごとに一つ）と、欠いた型が、口を満たさないことを、リフレクションで確かめ、コンパイルできないことそのものは、リポジトリの `plugins/go-design` の `TestIncompleteDoNotCompile` が、生成したコードをコンパイルして確かめる。
- **`app/handlertest`**（`handlertest.go`）: HTTP から見た振る舞い。`app/onsqlite/compose_test.go` の `TestHandler` が走らせる。サブテストは、それぞれ新しいサーバーを作り、並列に走る（`t.Parallel()`）。応答の本文を文字列のまま比べるので、そこに書いた JSON が、クライアントが合わせる形になる。確かめること: パスワード違いとユーザーなしは 401 `type.InvalidCredentials`、制約に合わない入力は 400 `http.BadRequest` と違反の一覧、ログインでトークン、`GET /me`（トークンあり・なし・知らないトークン）、`POST /orders`（本文は `{"lines":[…]}`）で注文と通知が一つずつ（通知は、状態 `store.notifications` の `Get` で数える。`Server.count`）、`mailer.send` を失敗させると 500 で**注文も、通知の記録も残る**（二つは、配送の前に、一つの op で一緒に記録してある）、`GET /orders?page=…`（`page` がなければ、`@http.default(1)` の 1 ページ目）、読めない `page` は 400、ログアウトの後の `GET /me` は 401、中断された要求は 500 で状態が変わらない、**期限の切れたセッションは、どの入口でも 401 `type.Unauthorized`**（時計を進めて確かめる。サブテスト `expired`）。
  - **`login/LimitExceeded`**（`app/handlertest/handlertest.go:166-196`）: **`/login` を、制限（`LoginLimit` 回。パスワード違いの失敗も一回と数える）を超えて呼ぶと、429 `{"error":"rate.LimitExceeded"}`**。op の中身は呼ばれない（トークンが作られない）。制約に合わない入力は、制限を超えていても 400 が先（`go-http` の検査は op を呼ぶ前で、op を呼ばないので、数えない）。時間の幅が過ぎれば、また呼べる。`@rate.limited` の付いていない op（`GET /me`）は、何度呼んでも制限されない。
  - **`getLatestOrder`**: **省略可能な戻り値で、値がなければ 204 で本文なし**（`null` を返さない）。注文を足した後は、同じ経路が 200 と、その注文の JSON（二つの注文は、時計を止めてあるので `placedAt` が同じ。返るのは、後から足した方）。空の配列（`GET /orders`）は値なので 200 と `[]`、戻り値のない `POST /logout` は 204（サブテスト `getOrders`、`logout`）。
  - **`names`**: 入力のフィールドを、要求のどの名前から読むか。ヘッダは、書いた名前（`@http.header("Authorization") token`: `Authorization` で読み、フィールドの名前 `token` のヘッダは読まない）。クエリは、名前を省いたので、フィールドの名前（`@http.query page`: `page` で読み、`p` は読まない）。本文の項目も同じ（`@http.body lines`: 本文のオブジェクトのキー `lines`。ほかのキー `items` は読まないので、`lines` はないことになり、`@http.required` で 400）。本文の全体（`@http.bodyObj body`）は、本文そのものが `server.Credentials` で、フィールドの名前 `body` では包まない。
  - **`required`**（`app/handlertest/handlertest.go:325-346`）: **`@http.required` の項目（`lines`）がなければ、400 `{"error":"http.BadRequest","value":{"message":"body lines: missing","violations":[]}}`** で、op は呼ばれない（注文も通知も増えない）。トークンがなくても、401 より先に 400。キーがあれば、空の配列でも、ある（200）。`@http.required` のない項目（`Authorization`、`page`）は、なくても 400 にならない。
  - `handlertest.RunTwo`（`app/onsqlite/compose_test.go` の `TestTwoServers`）: **同じ出力の上の二つのサーバーが、一つのプロセスで同時に動き、混ざらない**。データベースが二つで、`store.New` と `server.New` を二度呼ぶ。二つに並行に要求を送り、注文と通知の数、ログアウトが、もう一方に及ばないことを確かめる（`app/handlertest/handlertest.go:404-430`）。数え方（`app.Limiter`）も、サーバーごとに別の値。
- **`app/storetest`**: `store` の op と、状態の形で決まる問い合わせの振る舞いのうち、保存先によらずに言えること。**`latestOrder` は、`placedAt` がいちばん新しい注文を返す**（最後に足した注文ではない。同じ時刻なら、後から足した方。サブテスト `orders`）。**`placeOrder` は、注文と通知を一緒に足し、一つ目の効果が失敗するとき（同じ id の注文）は、通知も足さない**（サブテスト `placeOrder`。二つ目だけが失敗するときは、継ぎ目で決まるので、ここでは確かめない）。`app/onsqlite/store_test.go` の `TestStore` が走らせる。`server` は組み立てない。サブテストは並列に走る。効果の結果は、`store.New` に渡したのと同じ、状態の単位の実装の `Get` と `IsEmpty` で確かめる（`read` のない `notifications` も読める。状態の単位の実装の型は、`storetest.List[T]` をそのまま満たす）。中断された `ctx` で呼ばれた op と問い合わせが `context.Canceled` を返し、四つの状態が変わらないことも確かめる。
- **`app/onsqlite/store_test.go`**: `go-sqlite` だけの事実。
  - **`placeOrder` は一つのトランザクション**（`TestPlaceOrderIsOneTransaction`）: 二つ目の効果（通知の行。`userId` が、いないユーザーで、外部キーの違反）が失敗すれば、一つ目の効果（注文の行）も取り消され、その後も続けて足せる。接続を一つに限ってあるので、二つの効果がトランザクションの外の接続を使えば、テストは戻ってこない。
  - **それを守っているのは、継ぎ目**（`TestTransactionIsTheSeam`）: 同じ表の型の上で、継ぎ目だけを素通しに替えると、二つ目の効果が失敗しても、注文の行が残る。
  - **入れ子は、外側の中で行う**（`TestNestedTransactionInsideOuter`）: 継ぎ目の中から、もう一度継ぎ目を通っても、新しいトランザクションは始まらず（内側は SAVEPOINT。`plugins/db/spec/db.hozo`「read と効果」の `transaction`）、外側が失敗すれば、内側のしたことも残らない。
  - `CreateTables` は中断された `ctx` では表を作らず、二度呼んでも足した行が残る。プラグインの型に足りないメソッドを、人が埋め込みで書き足せ、`store.Conn` を通せば、そのメソッドもトランザクションに入る（`TestHumanCompletesPluginType`。足りないままの型が `store.UsersState` を満たさないことは、リフレクションで確かめる）。`datetime` と配列の列の形、`REFERENCES`。
  - **状態の単位は、状態ごとに、別の実装から取れる**（`TestStatesFromTwoImplementations`）: `users`、`sessions`、`orders` は `go-sqlite` の型、`notifications` は、テストの中に人が書いた、メモリの上の型（`memNotifications`）。`store.New` は、状態ごとのインターフェースを満たす値を受け取るだけで、どの実装かを知らない。`@db.transaction` の継ぎ目が取り消せるのは、同じ `db` の上の `go-sqlite` の型がしたことだけで、メモリの上の単位がしたことは、入らない。
- **`app/server_test.go`**: `server` だけ（`store` のどの出力も使わず、`server.StoreOps` を満たす型をテストが書く）。
  - メソッドの形（どれも、最初に `ctx`、最後に `error`）を、メソッド式の代入で確かめる: 入口の `server.Ops` の六つ、`server.Leaves`、`server.MailerOps`、`server.StoreOps`、**内側の `inner.Ops` の内部の配線**（`IssueSession`、`Authenticate`、`SessionOf`）、**継ぎ目 `server.Seams.LoginRateLimited`**（op の引数の後ろに、op と同じ形の `body`）。入口の型が内側の型の別名であること、`go-ratelimit` の `server.RateSeams` が `inner.Seams` も満たすことも、代入で確かめる。
  - 要求の `context` が `server.StoreOps` のメソッドにそのまま届く、`go-http` が読めない要求と制約に合わない入力では op を呼ばない、`New` は `nil` を確かめない（`TestNilIsNotChecked`: `nil` の `leaves` と、`nil` の `seams`）。
  - **`TestMissingItems`**（`app/server_test.go:340-413`）: 要求に項目がないときに、**op に渡る入力**を、入力を覚えるだけの `server.Ops` で確かめる。`page` のない `GET /orders` は `Page` が 1（`@http.default(1)`）、`page=3` は 3、空の `page=` は「ある」ので、既定値にならず 400。`lines` のない `POST /orders` は、op が呼ばれない（`@http.required`）。トークンのない要求は、`Token` が `nil` のまま op に渡る（どちらのデコレータもない）。
  - **`TestReplaceOneLeaf`**: 葉の op を一つだけ差し替え（`newSession`）、内部の配線 `issueSession` を、**内側の `Ops` から直に呼ぶ**（`inner.New(…).IssueSession(ctx, user, password)`）。`issueSession` が通る別の名前空間の op（`store.addSession`）だけを書けばよい。
  - **`TestLeafErrorIsReturned`**: `throws` を持たない葉（`newSession`）が返した `error` は、配線 `issueSession` を通って、包まれずに呼び出し元に届き、その後ろの行（`store.addSession`）は呼ばれない。
  - **`TestPlaceOrderRecordsThenSends`**: 配線 `server.placeOrder` は、注文と通知を、一つの op（`store.placeOrder`）に一緒に渡してから、配送する（`mailer.send`）。配送に失敗しても、`store.placeOrder` は済んでいる。
  - **`TestLoginIsLimitedThroughOps`**: **制限は、HTTP ではなく op に掛かる**。`server.New` が返す `Ops` の `Login` を直に呼んでも、`LoginLimit` 回を超えれば `rate.LimitExceeded`（値）が返り、中身は呼ばれない（`store` のどの op も呼ばれない）。
- **`app/inner_test.go`**: 内側のパッケージ（`gen/go/server/inner`）を通すテスト。
  - `TestInternalWirings`: 内部の配線 `issueSession`、`authenticate`、`sessionOf` を、`inner.New(…)` の戻り値から直に呼ぶ（パスワード違い、トークンなし、知らないトークン、期限切れ）。**トークンのない `authenticate` は、`store.findSession` を呼ばずに `type.Unauthorized`**（分類 `server.Credential` の、残りのケース `Absent` のアーム）。継ぎ目を持つ op を呼ばないので、`seams` は `nil` のまま。
  - `TestBodyBehindSeam`: 継ぎ目を持つ op の**中身だけ**を試す。継ぎ目を素通しにする `inner.Seams`（テストが書いた型 `through`）を渡すと、制限なしに、配線の本体の結果がそのまま返る。外側は、呼ばれるたびに継ぎ目を一度通る。
  - `TestSeamOwnsBeforeAndAfter`: 継ぎ目は、中身の前と後の両方を持つ（中身に渡す値と、返す値を、継ぎ目の実装が決める。基底の外側は、何も足さない）。
- **`app/ops_test.go`**: **入口の `Ops` に並ぶのは `export` を付けた op だけ**（`TestOpsHoldExportedOpsOnly`。インターフェースの型のリフレクションで確かめる）: `server.Ops` のメソッドはちょうど八つ、内側の `inner.Ops` は二十のすべて、`server.Seams` は `LoginRateLimited` の一つ、`store.Seams` は `PlaceOrderDbTransaction` の一つ。`store.Ops` は十とも持ち、`server.StoreOps`（そのうちの九つ）を満たす。`read` と効果は、どの `Ops` にもない。内部の op を持たない出力（`store`、`type`、`rate`）に、内側のフォルダはない。内部の op を、入口の `New` が返す値から取り出せないことは、確かめない（約束していない。`plugins/go/spec/go.hozo` の `Requirement.GO_REQ2` の「内側のフォルダと入口」）。

この節の細部は、決定 REPO_ADR86 が決めた。

