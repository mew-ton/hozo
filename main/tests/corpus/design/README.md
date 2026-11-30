# コーパス `design`

設計書（出発点のアイデア集で、仕様の持ち主ではない。`docs/README.md`「設計書という呼び名」。以下「§n」はその節）§3.4、§5〜§11 の例を、名前空間ごとに一つのファイルにまとめたプロジェクト（`docs/testing.md`「コーパス」）。

| ファイル | 中身 |
|---|---|
| `hozo.toml` | 単位（`[[emit]]`）が四つ: `namespace = "server"`、`"client"` と、使う型の置き場の `"http"`、`"browser.page"`（出力先は `gen/page`）。どれも `transpilers = ["go"]`（Go の基底。リポジトリの `plugins/go`。テストが `HOZO_PLUGIN_PATH` として渡す。下の表の 1） |
| `server.hozo` | `namespace server` の例すべてと、§6.5 の制約 `checkDigit`（`server` に宣言した。下の表の 10） |
| `client.hozo` | `namespace client` の例すべて |

設計書の言葉とドキュメンテーションコメントはそのまま写した。各ブロックの上の `// §n.m` が出典、`// 追加:` が設計書にない宣言。語彙（`http` / `db` / `browser`（`browser.page` と `browser.localStorage`）/ `valid`。§4.2 の `page` と、グローバルの `localStorage` は、`browser` の下に置いた: 下の表の 24）は、語彙のプラグインが配る（`main/docs/vocab.md`「語彙のプラグインが配る語彙」。`hozo.toml` の `vocabularies`）ので、ここには写していない。

`docs/testing.md`「コーパス」は一覧の置き場を `main/tests/corpus/README.md` としているが、コーパスごとに分けるためこのディレクトリに置いた。

ゴールデン（`docs/testing.md`「コーパス」、`main/tests/corpus_emit_test.go`）は `testdata/expected/` の下（Go のツールが `.go` を拾わないように `testdata`）: `check.txt` は `hozoc build --no-emit` の text 出力、`emit/` は `hozoc build` が書き出すファイルの木。更新は `cd main && go test ./tests -update`。

## 設計書から変えた箇所

| # | 設計書の箇所と原文 | このコーパスでの書き方 | 理由 |
|---|---|---|---|
| 1 | §4.5 `[browser] language = "ts"`、`plugins = [...]`（名前空間ごとのテーブル） | 単位の一覧（`[[emit]]`）で、`server` も `client` も `transpilers = ["go"]`（Go の基底）。語彙の `http` と `browser.page` にも `go` の単位を足す | `hozo.toml` は名前空間ごとのテーブルではなく単位の一覧（`main/docs/config.md`「形」、決定 MAIN_ADR307）。言語はトランスパイラが持つ。TS の基底はまだないので、`client` も Go で出力する。設計書のプラグイン（http のサーバー、ルーター、db）は並べない（相乗りの `go-http` などは、このコーパスの語彙の使い方を対象にしていない）。`http` と `page` の単位は、`server` と `client` が使う語彙の型（例外、`browser.page.Route`）の置き場（`main/docs/config.md`「型の置き場」。なければ CFG_REQ15） |
| 2 | §7.1 `model LoginInput { @http.header(name: "Authorization") token?: Token; ... }`、§9 `model LogoutInput { ... token?: Token; }`、§11.2 `model OrdersQuery { page: PosInt = 1; status?: server.OrderStatus; }` | `token: Token?`、`status: server.OrderStatus?` | 省略可能は型の `?` だけで書く（`main/docs/grammar.md`「決めたこと」、決定 MAIN_ADR5） |
| 3 | §5.2 `@page.path state location: single<Route>;` | `@browser.page.path`、 `single<browser.page.Route>` | `Route` は語彙 `browser.page` の宣言なので修飾する（`main/docs/resolve.md`「手続き」） |
| 4 | §5.2 `namespace browser { @localStorage state token: single<Token?>; }` | `namespace client { @browser.localStorage state token: nullable<server.Token>; }` | 二つの理由。(a) `Token` は `server` の scalar（§6.5）。別の名前空間の宣言は常に修飾する（§3.2、NS_REQ1）。写したままだと RES_REQ1（`main/docs/resolve.md`「診断」）。(b) 空になりうる状態は `nullable<T>` と書く（決定 MAIN_ADR298）。`single<T?>` も同じ型（`nullable<T>`）として読める（MAIN_ADR314）が、コーパスは形の語で書く |
| 5 | §6.5 `model User { @valid.length(min: 1, max: 100) name: string; }`（§5.2 の `model User` と別に書かれている） | §5.2 の `User` の `name` に `@valid.length(min: 1, max: 100)` を付けて一つにした | 同じ名前空間に同じ名前の宣言が二つあれば RES_REQ6（`main/docs/resolve.md`「名前空間の併合と重複」） |
| 6 | §11.2 `Ready: { userName: string; orders: OrderRow[] };`、`Empty: { userName: string };` | `Ready: { userName: string; orders: OrderRow[]; };`、`Empty: { userName: string; };` | その場で書く model のフィールドは `;` で終わる（`main/docs/grammar.md`「model」`Field = ... ";"`）。`ProfilePage.Ready` も同じ |
| 7 | §8.1 `decorator fn redirectOn(error: ApiError, to: RedirectByError): catches error halts to;`、`decorator redirectToLogin = redirectOn(server.Unauthorized, transitionToLogin);` | 書かない | スコープ外（決定 REPO_ADR115）。引数名 `to` は予約語（`main/docs/grammar.md`「予約語」） |
| 8 | §11.1 `@redirectToLogin` `@cache(key: "me", staleTime: 5m)` `fn fetchMe()`、`@redirectToLogin` `@cache(key: ["orders", query], staleTime: 30s)` `fn fetchOrders(query)` | デコレータを外し、配線と `throws http.NetworkError, http.ServerError` だけを残した | 7 と同じ行、および「スコープ外」2 行目（`cache`）。§11.2 の `openOrders` / `openProfile` が呼ぶので op 自体は残す |
| 9 | §8.1 `decorator fn requiresAuth(): throws Unauthorized prevents effects;` は、§11.1 の `fetchMe` に付く `@redirectToLogin` が `server.Unauthorized` を吸収することから、`server.getMe` に付いていると読める | 追加した `getMe` / `getOrders` には `@requiresAuth` を付けない。`requiresAuth` は宣言だけ残す | 8 で `@redirectToLogin` を外したため、付ければ `fetchMe` / `fetchOrders` が `server.Unauthorized` を宣言も吸収もせず、当時の規則（前の ID の THROWS-1。その後、なくなった: `main/docs/diagnostics.md`「前の ID」）に反した。`fetchMe` の `throws` を増やせば `openOrders` / `openProfile`（「fallback が吸収するので throws は書かない」）にも波及する |
| 10 | §6.5 `namespace valid { decorator checkDigit for scalar, field; }`、`@valid.checkDigit` | `server.hozo` の先頭の `namespace server { decorator checkDigit for scalar, field; }`、`@checkDigit` | 語彙の名前空間には、仕様から、宣言を足せない（`main/docs/vocab.md`「語彙の名前空間」。写したままだと RES_REQ8。決定 MAIN_ADR155、VALID_ADR2）。自前の制約は、使う側の名前空間 `server` に宣言する。§3.2「語彙プラグインの名前空間にも、ユーザーが宣言を足せる」は、書けなかったこと |
| 11 | §3.4 `fn requestPasswordReset(email: Email): effects sendResetMail throws RateLimited prevents effects;`（名前空間の記述なし） | `server` に置き、`export` を付け、引数を、入力の model `PasswordResetInput`（フィールド `email` に `@http.body`）にした。`login` にも `export` を付けた | `@see login` が `server.login` を指すため。`export` と、入力の model は、`http` の語彙の決まり（`plugins/http/spec/requirements.hozo` の `Requirement.HTTP_REQ7`（経路の op は、`export` を持つ）、`HTTP_REQ8`（経路の op の引数は、0 個か、フィールドを持つ model 一つ）、`HTTP_REQ9`（入力の model のフィールドは、request のどこから読むかを言うデコレータを、ちょうど一つ持つ））: 語彙のプラグインは、単位に依らず、経路の op を検査する（決定 LANG_ADR57、HTTP_ADR5） |
| 12 | §10.2 の文の断片 `const plan = match item by WarrantyAvailable { WarrantyAvailable => askWarrantyPlan(item); default => none; };` | 追加した `op chooseWarrantyPlan` の本体に、`Available => askWarrantyPlan(item); Unavailable => none;` と書いて置いた | 文は op の本体にしか書けない（`main/docs/grammar.md`「配線」）。`default` のアームは書けず、アームは、分類のケースを名前で受ける（表の 23） |
| 13 | §9 `effect removeToken on token.put;   // none を入れる` | `effect fn removeToken(): effects token.delete;` | 空にするのは `delete`（決定 MAIN_ADR298、`main/docs/check.md`「状態の形」の表: `nullable` の `delete` は `Some` → `None`）。`put` は列数を変えない組み込みの効果なので、空にする意味にならない |
| 14 | §7.3 `fn placeOrder(in: OrderInput): Order effects createOrder \| notifyUser throws NotificationFailed keeps createOrder prevents notifyUser;`（葉の op） | 効果を一つずつ呼ぶ配線 `saveOrder`（`effects createOrder`）と `sendOrderNotice`（`effects notifyUser`、`throws NotificationFailed prevents effects`）を足し、`placeOrder` はその二つを順に呼ぶ配線（`throws NotificationFailed`。`effects` も `prevents` / `keeps` も書かない） | `prevents` / `keeps` の目的語は `effects` だけで、効果を名前で書き分ける形はない（決定 MAIN_ADR304）。例外ごとの効果の状態は、配線の行の順から計算される（`main/docs/check.md`「計算」手順 0）。葉の op が `effects` を書けないことは、表の 20 |
| 15 | §5.2 `model PublicUser is User omit hash;` | `model PublicUser extends User { override hash: never; }` | `model A is B omit …` はなくなり、継承した model は `extends` と `override` で書く（決定 MAIN_ADR315、`main/docs/grammar.md`「model」）。写したままだと SYN_REQ3 |
| 16 | §5.3、§9〜§11 の、`client` が呼ぶ `server` の op（`fn logout(...)`、追加した `getMe` / `getOrders` / `getItem` / `addToCart` / `attachWarranty`） | `export fn ...` | 別の名前空間から呼べる op には `export` を付ける（MAIN_ADR316、`main/docs/check.md`「export」）。付けなければ NS_REQ4。`server` の中からしか呼ばない op（`login`、`placeOrder` など）には付けていない |
| 17 | §5.2 `@db state users: list<User>;`、`@db state sessions: list<Session>;`（追加した状態も同じ） | `@db.table state users: list<User>;` | グローバルのデコレータ `db` はなくなり、表は `@db.table` で言う（`plugins/db/spec/db.hozo`「表と、しまい方」）。写したままだと RES_REQ1。しまい方（`@db.text` など）と `@db.find` などは書いていない: このコーパスは `go-sqlite` を並べず、`db` の語彙のデコレータは印のまま（下の「出力」） |
| 18 | §7.1 `model LoginInput { ... @http.body body: LoginInputBody; }`（一つの `@http.body` を、本文そのものと読ませる例）。追加した `AddToCartInput` の `@http.body item: Item` も同じ | `@http.bodyObj body: LoginInputBody;`、`@http.bodyObj item: Item;` | 本文の全体を一つの model で受け取るのは `@http.bodyObj`。`@http.body` は本文のキー一つ（`plugins/http/spec/http.hozo`、決定 HTTP_ADR2）。二つの `@http.body` を持つ `AttachWarrantyInput` は、項目の形のまま |
| 19 | §11.2 `model OrdersQuery { page: PosInt = 1; status?: server.OrderStatus; }`（フィールドの既定値） | `page: PosInt;`（既定値を書かない）。追加した `server.GetOrdersInput` の `page` は、境界のデコレータで `@http.default(1) @http.query page: int;` | フィールドの既定値は書けない（`main/docs/grammar.md`「model」「決めたこと」）。値がないときに何を入れるかは、境界のデコレータが言う。`client.OrdersQuery` は `@browser.page.query` の状態の型で、`browser.page` の語彙には値を埋めるデコレータがないので、既定値を落とした（書けなかったこと） |
| 20 | §3.4、§7.1、§7.3、§9、§10.2 の、`effects` を書いた葉の op（`fn login(in: LoginInput): LoginOk effects createSession throws … prevents effects;`、`cancelOrder`、`requestPasswordReset`、`logout`、`client` の `clearToken` / `goPayment` など） | 効果を呼ぶ配線にした: `{ const ok = authenticate(in); createSession(ok); return ok; }`。状態に触れない部分は、追加した葉（`authenticate`、`confirmRefund`、`newOrder`、`composeNotice`、`newPasswordReset`、`newCartLine`、`withWarranty`）に分けた。`effects` と `prevents effects` / `keeps effects` の節は、原文のまま残した | 状態に触れるのは `read` と効果だけで、葉の op は `reads` / `effects` の節を書けない（`main/docs/check.md`「葉の op」。写したままだと STATE_REQ5）。書いた関係の節は、本体から計算したものと照合される（REL_REQ3）。書いた `effects` は、計算した分にない効果だけが、warning になる（EFF_REQ2） |
| 21 | §5〜§11 の `effect createSession on sessions.post;`（引数なし）、§6.1 `exception ClientError: Violations;` | `effect fn createSession(login: LoginOk): effects sessions.post;`、引数のない効果は `effect fn transitionToLogin(): effects location.put;`、`exception ClientError(value: Violations);` | 効果と例外は、op と同じ形の引数を持つ（`main/docs/grammar.md`「exception / effect / read」）。効果の括弧は省けず、例外の値は引数で書く。写したままだと SYN_REQ3 |
| 22 | §7.1、§8、§10.2、§11.1 の `throws A \| B`、`catches A \| B` | `throws A, B`、`catches A, B` | op とデコレータの宣言の節の並びは `,` で区切る（`main/docs/grammar.md`「op」「decorator の宣言」）。`\|` は型のユニオンと `union`、デコレータの対象に残る。写したままだと SYN_REQ3 |
| 23 | §10.1 `classify CampaignKind of server.Item { Spring; Summer; default; }`、`condition WarrantyAvailable of server.Item;` | `default;` は、名前のあるケース `NoCampaign;` に。`condition` は `classify WarrantyAvailable of server.Item { Available; Unavailable; }` に | 分類は閉じている: ケースは、どれも名前を持ち、名前のないケース `default` と `condition` の宣言は書けない（決定 MAIN_ADR322、`main/docs/check.md`「閉じた分類」、`main/docs/grammar.md`「classify」）。写したままだと SYN_REQ3 |
| 24 | §4.5、§5.2〜§11 の、ブラウザの側のアプリの名前空間 `namespace browser { … }`。語彙の `@page.*`、`page.Route`、グローバルの `@localStorage` | アプリの名前空間は `namespace client`（ファイルは `client.hozo`、単位は `namespace = "client"`）。語彙は `@browser.page.*`、`browser.page.Route`、`@browser.localStorage` | 標準の語彙が、名前空間 `browser`（と `browser.page`）を持つ（`main/docs/vocab.md`「語彙のプラグインが配る語彙」、決定 MAIN_ADR154、BROWSER_ADR2）。語彙の名前空間には、仕様から、宣言を足せない（RES_REQ8）ので、アプリの名前空間は、別の名前にした。サンプル `shop-server` の、同じ役割の名前空間の名前（`client`）に、そろえた |

## 追加した宣言

設計書の例が参照しているのに宣言がないものと、それを成り立たせるための最小限の宣言。型と名前は設計書の文章（§10.3 の `item.hasMakerWarranty` / `item.yamadaEligible` など）に合わせた。

`server`（`server.hozo`）:

- scalar: `UserStatus`（§5.2 `User.status`）、`OrderId`、`OrderStatus`（§11.2 `status?: server.OrderStatus`）、`ItemId`、`PlanId`（§10.2 `server.PlanId`）
- model: `Item`（§10.1 `classify ... of server.Item`）、`CartLine`、`WarrantyLine`（§10.2）、`Order`（§7.3）、`OrderSummary`（§11.1）、`Notification`、`PasswordReset`、`CancelInput`、`OrderInput`（§7.3）、`MeInput`、`GetOrdersInput`、`GetItemInput`、`AddToCartInput`、`AttachWarrantyInput`
- state: `items`、`carts`、`orders`、`notifications`、`passwordResets`（追加した効果の宛先）
- effect: `refund`、`createOrder`、`notifyUser`（§7.3）、`sendResetMail`（§3.4）、`addCartLine`、`attachWarrantyToLine`
- exception: `RefundPending`、`NotificationFailed`（§7.3）、`RateLimited`（§3.4。`@http.status(429)` を付けた）
- op（配線。§7.3 の `placeOrder` を分けたもの。表の 14）: `saveOrder`、`sendOrderNotice`
- op（葉。効果を呼ぶ配線の、状態に触れない部分。表の 20）: `authenticate`、`confirmRefund`、`newOrder`、`composeNotice`、`newPasswordReset`、`newCartLine`、`withWarranty`
- op（すべて `@http.get` / `@http.post`。`getMe`、`getOrders`、`getItem` は葉、効果を持つ `addToCart`、`attachWarranty` は配線）: `getMe`（§11.1 `server.getMe({})`）、`getOrders`（§11.1）、`getItem`、`addToCart`（§10.2 `server.addToCart({ item })`）、`attachWarranty`（§10.2 `server.attachWarranty({ line, plan })`）。`Token` 型の位置はすべて `@http.header(name: "Authorization") token: Token?` の一か所にし、§5.3 の `bind token to server.*` が BIND_REQ1 / BIND_REQ2 に触れないようにした。`getItem` だけは `Token` の位置を持たない（「該当する位置がない op には何もしない」の例）

`client`（`client.hozo`）:

- model: `OrderRow`（§11.2 `orders: OrderRow[]`）、`ProductQuery`
- union: `ProductPage`（§10.2 `when: ProductPage.Ready`）
- op: `chooseStandardWarranty`（§10.2 の `match` のアーム。葉）、`chooseWarrantyPlan`（表の 12）、`askWarrantyPlan`（`@browser.page.dialog`）、`productPageVm`、`fetchItem`、`openProduct`（§10.2 `page: openProduct`。`@unavailableOnFailure` と `@browser.page.route("/product", from: query)` を付けた配線）

## 出力

`testdata/expected/emit/` は、基底 `go` が出したもの（`plugins/go/spec/go.hozo`）。実装が書いたものを `-update` で置いた、後戻りの検出のためのゴールデン（`docs/testing.md`「コーパス」）。

| 出力 | 中身 |
|---|---|
| `gen/server/` | `server` は内部の op を持つので、定義は内側のフォルダ `inner/`、入口は `export` の op だけの `Ops` と、型・状態の単位の再公開（`plugins/go/spec/go.hozo` の `Requirement.GO_REQ2` の「内側のフォルダと入口」）。すべての op が出る: 配線（効果を呼ぶ op を含む）は `inner/wiring.go`、本体のない op は、どれも `Leaves`（同「op の置き場」）。効果は、宛先の状態の単位のメソッド（`inner/states.go` の `SessionsState.CreateSession`、`CartsState.AddCartLine` など。同「状態の単位」）で、配線が `o.sessions.CreateSession(ctx, …)` の形で呼ぶ。引数を持つ例外は、引数ごとにフィールド一つの構造体（`ClientError{Value Violations}`。同「exception」） |
| `gen/client/` | 同じく `inner/` と入口。述語で決まる分類（`WarrantyKind`、`WarrantyAvailable`）の `classify.go`、`server` の op の口 `ServerOps`、`server` の入口のパッケージの型の import |
| `gen/http/`、`gen/page/` | 語彙の型（`http` の例外、`browser.page.Route` など）だけ。op を持たないので、`inner/` はない。`http.BadRequest` は、二つの引数（`message`、`violations`）が、そのまま二つのフィールド |

相乗りを並べていないので、語彙のデコレータ（`@http.get`、`@browser.page.route`、`@db.table` など）と、利用者が `valid` に足した制約（§6.5）は印のままで、出力に現れない（`plugins/go/spec/go.hozo` の `Requirement.GO_REQ9`）。印のままのデコレータは、どのトランスパイラも解釈しないので、付けた所ごとに、CFG_REQ19 の warning が出る（64 個。`main/docs/config.md`「解釈するトランスパイラ」。一覧は、ゴールデン `testdata/expected/check.txt`）。`http`、`valid`、`db` の語彙の検査は、相乗りを並べていなくても、掛かる（語彙のプラグイン `http`、`valid`、`db`。`plugins/http/docs/plugin-http.md`、`plugins/valid/docs/plugin-valid.md`、`plugins/db/docs/plugin-db.md`）。`db` の、しまい方のデコレータは、表を出すトランスパイラが求めるもので、ここでは、書いていない（`plugins/db/docs/plugin-db.md`「しまい方」）。利用者が `valid` に足した制約は、語彙のプラグイン `valid` も、読まない（`plugins/valid/docs/plugin-valid.md`「対象」）。

## 設計書の例が規則に触れるところ

設計書の原文のまま写すと 設計文書（`docs/README.md`「文書の置き場」）の規則に当たる箇所と、規則の側が決めていない箇所。上の表の番号を引く。

| 設計書 | 規則 | 扱い |
|---|---|---|
| §5.2 `state token: single<Token?>;`（`client`） | §3.2「別の名前空間の宣言は、常に名前空間で修飾して参照する」。`main/docs/resolve.md` RES_REQ1「名前が見つからない」。`main/docs/check.md` STATE_REQ3「状態の要素の型が `optional`」 | 表の 4（決定 MAIN_ADR298） |
| §9 `effect removeToken on token.put;   // none を入れる` | `main/docs/check.md`「状態の形」: `put` は列数を変えない。空にするのは `delete`（MAIN_ADR298） | 表の 13 |
| §11.2 `Ready: { userName: string; orders: OrderRow[] };` | `main/docs/grammar.md`「model」`Field = [ DocComment ] { Decorator } FieldName ":" Type ";"` | 表の 6 |
| §6.5 `model User { @valid.length(min: 1, max: 100) name: string; }` | `main/docs/resolve.md`「同じ名前空間に同じ名前の宣言が二つあれば RES_REQ6」 | 表の 5。設計書では「フィールドに付けた制約」の説明のための抜粋と読める |
| §7.3 `fn placeOrder(in: OrderInput): Order effects createOrder \| notifyUser throws NotificationFailed keeps createOrder prevents notifyUser;` | `main/docs/grammar.md`「decorator の宣言」`Relation = ( "prevents" \| "keeps" ) "effects"`（効果の名前は SYN_REQ3）。`main/docs/check.md` STATE_REQ5「葉の op が `reads` / `effects` の節を書いた」 | 表の 14、20（決定 MAIN_ADR303、MAIN_ADR304） |
| §11.2 `model OrdersQuery { page: PosInt = 1; ... }` | `main/docs/grammar.md`「model」: フィールドに既定値は書けない（SYN_REQ3） | 表の 19 |
| §10.1 `default;`、`condition WarrantyAvailable of server.Item;`、§10.2 `default => none;` | `main/docs/grammar.md`「classify」「配線」: 名前のないケース、`condition` の宣言、`default` のアームは書けない（SYN_REQ3） | 表の 12、23 |
| §5.2 `@db state users: list<User>;` | `main/docs/resolve.md` RES_REQ1（グローバルのデコレータ `db` はない） | 表の 17 |
| §8.1 `decorator redirectOn(error: ApiError, to: RedirectByError)` | `main/docs/grammar.md`「予約語」の `to` | 表の 7（決定 REPO_ADR115 に既にある） |
| §10.2 `@browser.page.interaction(page: openProduct, when: ProductPage.Ready)`、§11.2 `orders: OrderRow[]`、§7.3 の `CancelInput` / `Order` / `refund` など | 宣言がないので RES_REQ1 | 「追加した宣言」で補った |
| §11.1 `fetchMe` の `@redirectToLogin`（`catches server.Unauthorized halts transitionToLogin`） | `server.getMe` が `server.Unauthorized` を投げること（`@requiresAuth`）を前提にしているが、`getMe` の宣言は設計書にない | 表の 9 |

このコーパスで `hozoc build --no-emit` に error は出ず、warning は CFG_REQ19 だけが出る想定（CFG_REQ19 は、すぐ下の段落。ほかは、`main/docs/check.md` の各規則を手で追った結果。REL_REQ3 は、関係の節を書いた配線（表の 20）の本体と照合し（節と、計算した分の、過不足を見る、前の ID の THROWS-1 と EFF-2 は、なくなった: 決定 MAIN_ADR129、`main/docs/diagnostics.md`「前の ID」）、STATE_REQ5 は葉の op が `reads` / `effects` を書いていないこと、MATCH_REQ2 は `WarrantyKind` の三つのケースと `WarrantyAvailable` の `default`、BIND_REQ4 は `server.*` への呼び出し六つ（`logout` `getMe` `getOrders` `getItem` `addToCart` `attachWarranty`）の必須の入力を確かめた）。
