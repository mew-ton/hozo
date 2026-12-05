# コーパス `design`

設計書（出発点のアイデア集で、仕様の持ち主ではない。`docs/README.md`「設計書という呼び名」。以下「§n」はその節）§3.4、§5〜§11 の例を、名前空間ごとに一つのファイルにまとめたプロジェクト（`docs/testing.md`「コーパス」）。

| ファイル | 中身 |
|---|---|
| `hozo.toml` | 単位（`[[emit]]`）が四つ: `namespace = "server"`、`"client"` と、使う型の置き場の `"http"`、`"browser.page"`（出力先は `gen/page`）。どれも `transpilers = ["go"]`（Go の基底。リポジトリの `plugins/go`。テストが `HOZO_PLUGIN_PATH` として渡す） |
| `server.hozo` | `namespace server` の例すべてと、§6.5 の制約 `checkDigit`（`server` に宣言した） |
| `client.hozo` | `namespace client` の例すべて |

設計書の例を出発点に、今の文法と決まりで書いた（設計書との違いは、追わない。決定 REPO_ADR18）。設計書の言葉とドキュメンテーションコメントは、書ける限り、そのまま写した。各ブロックの上の `// §n.m` が出典、`// 追加:` が設計書にない宣言。語彙（`http` / `db` / `browser`（`browser.page` と `browser.localStorage`）/ `valid`。§4.2 の `page` と、グローバルの `localStorage` は、`browser` の下に置いた）は、語彙のプラグインが配る（`main/docs/vocab.md`「語彙のプラグインが配る語彙」。`hozo.toml` の `vocabularies`）ので、ここには写していない。

`docs/testing.md`「コーパス」は一覧の置き場を `main/tests/corpus/README.md` としているが、コーパスごとに分けるためこのディレクトリに置いた。

ゴールデン（`docs/testing.md`「コーパス」、`main/tests/corpus_emit_test.go`）は `testdata/expected/` の下（Go のツールが `.go` を拾わないように `testdata`）: `check.txt` は `hozoc build --no-emit` の text 出力、`emit/` は `hozoc build` が書き出すファイルの木。更新は `cd main && go test ./tests -update`。

## 追加した宣言

設計書の例が参照しているのに宣言がないものと、それを成り立たせるための最小限の宣言。型と名前は設計書の文章（§10.3 の `item.hasMakerWarranty` / `item.yamadaEligible` など）に合わせた。

`server`（`server.hozo`）:

- scalar: `UserStatus`（§5.2 `User.status`）、`OrderId`、`OrderStatus`（§11.2 `status?: server.OrderStatus`）、`ItemId`、`PlanId`（§10.2 `server.PlanId`）
- model: `Item`（§10.1 `classify ... of server.Item`）、`CartLine`、`WarrantyLine`（§10.2）、`Order`（§7.3）、`OrderSummary`（§11.1）、`Notification`、`PasswordReset`、`CancelInput`、`OrderInput`（§7.3）、`MeInput`、`GetOrdersInput`、`GetItemInput`、`AddToCartInput`、`AttachWarrantyInput`
- state: `items`、`carts`、`orders`、`notifications`、`passwordResets`（追加した効果の宛先）
- effect: `refund`、`createOrder`、`notifyUser`（§7.3）、`sendResetMail`（§3.4）、`addCartLine`、`attachWarrantyToLine`
- exception: `RefundPending`、`NotificationFailed`（§7.3）、`RateLimited`（§3.4。`@http.status(429)` を付けた）
- op（配線。§7.3 の `placeOrder` を分けたもの）: `saveOrder`、`sendOrderNotice`
- op（葉。効果を呼ぶ配線の、状態に触れない部分）: `authenticate`、`confirmRefund`、`newOrder`、`composeNotice`、`newPasswordReset`、`newCartLine`、`withWarranty`
- op（すべて `@http.get` / `@http.post`。`getMe`、`getOrders`、`getItem` は葉、効果を持つ `addToCart`、`attachWarranty` は配線）: `getMe`（§11.1 `server.getMe({})`）、`getOrders`（§11.1）、`getItem`、`addToCart`（§10.2 `server.addToCart({ item })`）、`attachWarranty`（§10.2 `server.attachWarranty({ line, plan })`）。`Token` 型の位置はすべて `@http.header(name: "Authorization") token: Token?` の一か所にし、§5.3 の `bind token to server.*` が BIND_REQ1 / BIND_REQ2 に触れないようにした。`getItem` だけは `Token` の位置を持たない（「該当する位置がない op には何もしない」の例）

`client`（`client.hozo`）:

- model: `OrderRow`（§11.2 `orders: OrderRow[]`）、`ProductQuery`
- union: `ProductPage`（§10.2 `when: ProductPage.Ready`）
- op: `chooseStandardWarranty`（§10.2 の `match` のアーム。葉）、`chooseWarrantyPlan`、`askWarrantyPlan`（`@browser.page.dialog`）、`productPageVm`、`fetchItem`、`openProduct`（§10.2 `page: openProduct`。`@unavailableOnFailure` と `@browser.page.route("/product", from: query)` を付けた配線）

## 出力

`testdata/expected/emit/` は、基底 `go` が出したもの（`plugins/go/spec/go.hozo`）。実装が書いたものを `-update` で置いた、後戻りの検出のためのゴールデン（`docs/testing.md`「コーパス」）。

| 出力 | 中身 |
|---|---|
| `gen/server/` | `server` は内部の op を持つので、定義は内側のフォルダ `inner/`、入口は `export` の op だけの `Ops` と、型・状態の単位の再公開（`plugins/go/spec/go.hozo` の `Requirement.GO_REQ2` の「内側のフォルダと入口」）。すべての op が出る: 配線（効果を呼ぶ op を含む）は `inner/wiring.go`、本体のない op は、どれも `Leaves`（同「op の置き場」）。効果は、宛先の状態の単位のメソッド（`inner/states.go` の `SessionsState.CreateSession`、`CartsState.AddCartLine` など。同「状態の単位」）で、配線が `o.sessions.CreateSession(ctx, …)` の形で呼ぶ。引数を持つ例外は、引数ごとにフィールド一つの構造体（`ClientError{Value Violations}`。同「exception」） |
| `gen/client/` | 同じく `inner/` と入口。述語で決まる分類（`WarrantyKind`、`WarrantyAvailable`）の `classify.go`、`server` の op の口 `ServerOps`、`server` の入口のパッケージの型の import |
| `gen/http/`、`gen/page/` | 語彙の型（`http` の例外、`browser.page.Route` など）だけ。op を持たないので、`inner/` はない。`http.BadRequest` は、二つの引数（`message`、`violations`）が、そのまま二つのフィールド |

相乗りを並べていないので、語彙のデコレータ（`@http.get`、`@browser.page.route`、`@db.table` など）と、利用者が `valid` に足した制約（§6.5）は印のままで、出力に現れない（`plugins/go/spec/go.hozo` の `Requirement.GO_REQ9`）。印のままのデコレータは、どのトランスパイラも解釈しないので、付けた所ごとに、CFG_REQ19 の warning が出る（64 個。`main/docs/config.md`「解釈するトランスパイラ」。一覧は、ゴールデン `testdata/expected/check.txt`）。`http`、`valid`、`db` の語彙の検査は、相乗りを並べていなくても、掛かる（語彙のプラグイン `http`、`valid`、`db`。`plugins/http/docs/plugin-http.md`、`plugins/valid/docs/plugin-valid.md`、`plugins/db/docs/plugin-db.md`）。`db` の、しまい方のデコレータは、表を出すトランスパイラが求めるもので、ここでは、書いていない（`plugins/db/docs/plugin-db.md`「しまい方」）。利用者が `valid` に足した制約は、語彙のプラグイン `valid` も、読まない（`plugins/valid/docs/plugin-valid.md`「対象」）。

このコーパスで `hozoc build --no-emit` に error は出ず、warning は CFG_REQ19 だけが出る想定（CFG_REQ19 は、すぐ上の段落。ほかは、`main/docs/check.md` の各規則を手で追った結果。REL_REQ3 は、関係の節を書いた配線の本体と照合し（節と、計算した分の、過不足を見る、前の ID の THROWS-1 と EFF-2 は、なくなった: 決定 MAIN_ADR129、`main/docs/diagnostics.md`「前の ID」）、STATE_REQ5 は葉の op が `reads` / `effects` を書いていないこと、MATCH_REQ2 は `WarrantyKind` の三つのケースと `WarrantyAvailable` の `default`、BIND_REQ4 は `server.*` への呼び出し六つ（`logout` `getMe` `getOrders` `getItem` `addToCart` `attachWarranty`）の必須の入力を確かめた）。
