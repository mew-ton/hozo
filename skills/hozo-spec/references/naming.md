# 名付けのベストプラクティス（命名規約）

## 目次
- [1. `match` に使う `classify` とケースの名付け（最重要）](#1-match-に使う-classify-とケースの名付け最重要)
- [2. 関数（`fn` / `read fn` / `effect fn` / UI 操作）の名付け](#2-関数fn--read-fn--effect-fn--ui-操作の名付け)
- [3. 型・状態・例外・デコレータ・名前空間の名付け](#3-型状態例外デコレータ名前空間の名付け)
- [4. 多言語出力と識別子制約（衝突回避）](#4-多言語出力と識別子制約衝突回避)

---

## 1. `match` に使う `classify` とケースの名付け（最重要）

Hozo の `match (値 by 分類)` は **「値を、どの観点（軸）で見分けるか」** として読む。
分岐条件そのものを書かないため、分類名とケース名が仕様の可読性を直接決める。

### 分類名（PascalCase）= 「見分ける観点・軸（抽象名詞）」

| 分類の用途 | Good（軸として読める） | Bad（避けるべき形） |
|---|---|---|
| 値の有無・存在確認 | `Credential`（トークン有無）, `Registration`（登録有無）, `Login`（ログイン状態）, `Known`（既知か）, `Destination`（届け先有無）, `Arrival`（到着有無） | `IsLoggedIn`, `HasToken`, `CheckUser`, `NullableOrder`（真偽フラグ名・動詞・型構造そのまま） |
| エンティティのライフサイクル | `Standing`（注文の立ち位置）, `Progress`（進捗）, `Offer`（販売状態） | `OrderStanding`（名前空間 `ordering` と重複）, `Status`（何の状態か曖昧・`model` と衝突しやすい） |
| 構成・業務ルール（DMN） | `Mix`（商品構成）, `Delivery`（配送要否）, `ShippingRule`（送料ルール）, `Shape`（形の妥当性） | `CheckMix`, `CalcShippingBranch`（処理・実装都合の名前） |
| 兼任できる複数権限・属性 | 軸ごとに別分類へ分ける: `MakerDuty`, `PackerDuty`, `AdminDuty` | 排他でない権限を `Role` 1 分類に押し込む（ケースは常に排他） |
| 終了・例外の仕分け | `Ending`（終了の仕方）, `Trouble`, `PrepayFailure`, `Delivery`（`of any exception`） | `ErrorHandler`, `CatchCases`（構文や仕組みの名前） |

### ケース名（PascalCase）= 「その軸で見たときの状態・事実（形容詞・過去分詞・状態名詞）」

```hozo
// Good: 「何をどの軸で見分け、どの状態にあるか」がそのまま読める
classify Credential of Token? {
  Presented: Token? as Token;
  Absent:    Token? as else;
}

export classify Standing of Order {
  AwaitingPayment;
  Accepted;
  Expired;
}

classify PrepayFailure of any exception {
  Expected:   any exception as psp.HoldExpired | http.NetworkError | http.ServerError;
  Unexpected: any exception as else;
}

// 配線での見え方: match (token by Credential) { Presented => ...; Absent => ...; }
```

- **Bad パターン**:
  - `True` / `False`・`Yes` / `No`・`Ok` / `Err`・`Valid` / `Invalid` だけの汎用二値（業務上の意味が消える）
  - 次に実行する命令・動作をケース名にする（例: `ThrowUnauthorized`, `SendRetry` → ケースは「いまの状態」、動作はアーム右辺の `fn` 名で書く）
  - 分類名をケース名に重複させる（例: `Standing.StandingAccepted` → `Standing.Accepted` で十分）
  - 想定外を黙って吸う `Other` / `Unknown` を述語分類へ安易に足す（仕様が扱うケースだけに名前を付け、想定外は `ClassificationError` で顕在化させる。例外分類 `of any exception` の `as else` のみ `Other` / `Unexpected` を使う）

### よく使われる対のケース名（慣例）

| 観点 | 肯定・存在側 | 否定・不在側 |
|---|---|---|
| 検索・存在 | `Found` | `Missing` |
| 提示・入力有無 | `Presented` / `Given` | `Absent` / `Omitted` |
| 登録・ログイン | `Registered` / `Enrolled` / `LoggedIn` | `Unregistered` / `Unknown` / `LoggedOut` |
| 到達・進行 | `Arrived` / `Finished` | `Underway` / `InProduction` |
| 妥当性・整合 | `Sound` / `Complete` / `Uniform` / `Matched` | `Flawed` / `Incomplete` / `Mixed` / `Unmatched` |
| 権限の有無 | `Maker` / `Admin` | `NotMaker` / `NotAdmin` |

---

## 2. 関数（`fn` / `read fn` / `effect fn` / UI 操作）の名付け

| 種類 | 命名規則 | Good | Bad |
|---|---|---|---|
| **ドメインの公開 `export fn`** | camelCase。名前空間が主語になるので短い動詞・ドメイン語にし、名前空間名を繰り返さない | `ordering.place`, `ordering.accept`, `payment.settle`, `production.start` | `ordering.placeOrder`（単一集約での重複。複数エンティティを束ねる API 入口名前空間では `server.placeOrder` のように目的語を添える） |
| **検索系 `export fn`** | 見つからないと例外を投げるものと `T?` を返すものを言い分ける | 例外あり: `byKey`, `byId` / `T?` 返却: `peek`, `find`, `ofOrder` | 挙動が違うのに両方 `getOrder` / `findOrder` とする |
| **イベント受信・通知 `export fn`** | 受け取る事実・契機が読める語 | `fulfilment.secured`, `fulfilment.handedOver`, `notice.shipped` | `handleEvent`, `processWebhook`（中身が読めない） |
| **`read fn`** | 副作用がないため **取得結果を表す名詞句**（`<entity>By<Key>`, `<entities>Of<Owner>`, `<条件><Entities>`） | `orderById`, `ordersOfUser`, `latestOrderOf`, `unpaidBefore`, `openJobs` | `getOrderFromDb`, `selectUserSql`（`get` 乱発や DB 実装語） |
| **`effect fn`** | 状態変更を表す **明確な動詞句**。`@db.find`/`@db.list`/`@db.delete` では **引数名を表 `model` のフィールド名と一致させる** | `createOrder`, `acceptOrder`, `expireOrder`, `deleteSession(token: Token)` | `orderCreated`（コマンド・効果は行うこと、過去形はイベント注記側） / `deleteSession(t: Token)`（列名不一致） |
| **UI ユーザーアクション入口**（`@ui.onLoad`/`onClick`/`onSubmit`） | **ユーザー自身の行為を表す動詞名** | `visitCatalog`, `clickReload`, `submitContact`, `loadOrders` | `onPack`, `handleClick`, `btnSubmitHandler`（イベントハンドラ名） |
| **描画シミュレーション `fn`** | `render<対象>`（戻り値 `ui.Simulate`） | `renderScreen`, `renderOrderDetail` | `viewModel`, `drawDom` |
| **業務フロー**（`@prd.business.flow`） | 一連の流れが読める動詞句（別名前空間 `flows` 等に置く） | `signInAndOrder`, `checkoutAndShip` | 操作 `fn` と同名・同名前空間に混ぜる |

---

## 3. 型・状態・例外・デコレータ・名前空間の名付け

| 要素 | ケース・形 | Good | Bad |
|---|---|---|---|
| **`namespace`** | lowerCamelCase（系統・手法分割時はスネークケース可）、ドット区切り | `ordering`, `shopApi`, `hozo.ide.authoring.uml_usecase` | 語彙所有名前空間（`http`, `db`, `prd` 等）への追加 |
| **`model` / `scalar` / `union`** | PascalCase・単数名詞。境界用モデルは役割接尾語（`Input` / `Query` / `View`）でドメイン本体と分ける | `Order`, `Email`, `Yen`, `PlaceOrderInput`, `OrderView` | `Orders`（単数モデルに複数形）, `EmailString`（元型を名前に重複） |
| **`state`** | camelCase。`list<T>` は複数形、`single<T>` / `nullable<T>` は単数形 | `orders: list<Order>`, `paymentWindow: single<duration>`, `selection: nullable<Element>` | `orderList`, `ordersTable`（コンテナ型や DB 実装語の重複） |
| **`exception`** | PascalCase。**起きた失敗の事実**を簡潔に表し、`Error` / `Exception` 接尾語を乱発しない | `Unauthorized`, `EmailTaken`, `OutOfStock`, `NoOrder`, `OrderExpired`, `TermsChanged` | `OrderExpiredException`, `FailedToPlaceOrderError` |
| **`decorator`** | camelCase。依存・関係は下位→上位の方向が読める動詞、振る舞いラップは簡潔な形容詞・動詞 | `@prd.satisfies`, `@spec.follows`, `@adr.decided`, `@audited`, `@rate.limited` | `@checkSatisfies`, `@withAuditDecorator` |
| **要求・ADR ケース**（`of never`） | 不変の安定 ID。廃止時は消さず `@prd.retired` を付け番号を再利用しない | `PRD_001`, `<接頭語>_REQ<番号>`, `<接頭語>_ADR<番号>` | 意味を変えた再利用、連番の欠番埋め |

---

## 4. 多言語出力と識別子制約（衝突回避）

- **文字種**: 識別子は ASCII の英字・数字・`_` のみ（ハイフン不可、数字始まり不可）。外向き表記（`--no-emit` や `Authorization` 等）は `@cli.flag("no-emit")`・`@http.header("Authorization")` のようにデコレータ引数で与える。
- **大小文字・`_` だけの違いを禁止**: 同一スコープの同組宣言や同一宣言内のメンバーで、`_` を除き大文字・小文字を無視した比較が一致する名前（例: `userId` と `user_id`、`fooBar` と `foobar`）は検査エラーになる（Go の PascalCase/camelCase や Rust の snake_case 変換時のシンボル衝突を防ぐため）。
- **先頭 `_` を避ける**: Go 出力では公開識別子の先頭を大文字化するため、`_` 始まりの名前は Go トランスパイラで拒否される。
- **出力先言語の予約語に注意**: `type`・`match` 等の名前空間や出力ディレクトリ名は出力先言語でエスケープ（例: Rust では `type_`）が必要になるため、特別な理由がなければ避ける。
