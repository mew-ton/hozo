# ベストプラクティス & バッドパターン集

## 目次
- [1. 配線と関数の粒度](#1-配線と関数の粒度)
- [2. 分類と状態遷移](#2-分類と状態遷移)
- [3. 型・デコレータ・外部副作用・トランザクション](#3-型デコレータ外部副作用トランザクション)
- [4. 廃止記法・構文トラップ一覧（AI が誤って書きやすいパターン）](#4-廃止記法構文トラップ一覧ai-が誤って書きやすいパターン)

---

## 1. 配線と関数の粒度

### 1-1. `match` を入れ子にせず、分類にまとめるか内部 `fn` に切り出す

```hozo
// Bad: match を入れ子にして配線が読みにくくなり、入れ子深さ警告にも引っかかる
export fn price(lines: CartLine[], destination: Address?): Priced {
  val sorted = itemise(lines);
  return match (sorted by Mix) {
    NeedsBox => match (destination by Destination) {
      Given   => withShipping(sorted, destination);
      Omitted => throw DestinationRequired;
    };
    DigitalOnly => withoutShipping(sorted);
  }
}

// Good: 別の判断は名前付きの内部 fn へ切り出し、各配線を 1 画面・数動作に保つ
export fn price(lines: CartLine[], destination: Address?): Priced {
  val sorted = itemise(lines);
  return match (sorted by Mix) {
    NeedsBox    => priceToShip(sorted, destination);
    DigitalOnly => withoutShipping(sorted);
  }
}

fn priceToShip(sorted: Sorted on Mix.NeedsBox, destination: Address?): Priced {
  return match (destination by Destination) {
    Given   => withShipping(sorted, destination);
    Omitted => throw DestinationRequired;
  }
}
```

- 複数条件の直積で 1 つの判断をする場合は、入れ子 `match` ではなく **1 つの平たい `classify`** にまとめる（DMN 決定表にも対応しやすくなる）。

### 1-2. `disjoint` のアームは 1 動作に保つ

```hozo
// Bad: disjoint の中に try や複数段の分岐を詰め込む
// Good: 複雑な処理は名前付き fn に切り出し、disjoint 内は 1 動作にする
val user, latest, orders;
disjoint {
  user = fetchPublicUser(session.userId);
  latest = store.latestOrder(session.userId);
  orders = store.listOrders(session.userId);
}
```

### 1-3. 配線関数に `throws` / `reads` / `effects` を手書きしない

```hozo
// Bad: 本体から自動計算される節を重複記述する（実装変更とズレると警告になる）
export fn place(in: Input): Order:
  reads orders
  effects createOrder
  throws DuplicateOrder
{
  val o = draft(in);
  createOrder(o);
  return o;
}

// Good: 配線は計算に任せる。書くのは関係指定など補足が必要なときだけ
export fn place(in: Input): Order {
  val o = draft(in);
  createOrder(o);
  return o;
}
```

### 1-4. 粒度の選び方（葉 / `calls` / 配線）を誤らない

| やりたいこと | Good | Bad |
|---|---|---|
| 純粋な計算・型変換・外部 I/O の末端 | 葉の `fn`（本体なし） | 無意味な空ラッパー配線で包む |
| 依存境界だけ型で縛り、制御細部は実装に任せたい | `calls` 付き `fn` | 制御の細部まで無理に配線化して複雑化する |
| 順序・分岐・例外と効果の前後関係を仕様で守りたい | 配線 `fn` | 葉の `fn` に丸投げして仕様から流れを消す |
| 状態を持つ名前空間の公開口 | 業務操作の `export fn`（例: `place`, `accept`, `cancel`） | `read` や `effect` を 1 対 1 で薄く包んだだけの CRUD 羅列 |

※ ただし、純粋なストレージ層（`store` 名前空間）のように永続化だけを責務とする境界では、薄い公開口を置く設計も成立する。業務ドメインの名前空間では業務操作を優先する。

---

## 2. 分類と状態遷移

### 2-1. `by nullable` / `by list` より、意味のある名前付き分類を優先する

```hozo
// Bad: 業務上の意味が見えず、図やエラー原因が曖昧になる
val session = store.findSession(token);
return match (session by nullable) {
  Some => requireFresh(session);
  None => throw Unauthorized;
}

// Good: 業務上の意味を分類名とケース名に表す
classify Login of findSession {
  LoggedIn:  findSession as Session;
  LoggedOut: findSession as else;
}

val session = store.findSession(token);
return match (session by Login) {
  LoggedIn  => requireFresh(session);
  LoggedOut => throw Unauthorized;
}
```

### 2-2. 分類に「その他（Unknown / Fallback）」を安易に足さない

- **Bad**: 想定外の値を吸収するために述語分類へ `Other` や `Unknown` ケースを足し、黙って処理してしまう。
- **Good**: 仕様が扱うケースだけ宣言してすべてに名前を付ける。どのケースにも当てはまらない実行時の想定外は `ClassificationError` として顕在化させる。

### 2-3. `match` の `else` は「1 : 多」のときだけ使う

- **Good**: 1 つの注目ケースだけ特別扱いし、残りすべてが同じ処理のときに `else` を使う。
- **Bad**: 複数グループに分かれるのに `else` へまとめてしまい、後から新ケースを足したときの網羅性チェック（コンパイル・検査エラー）を殺してしまう。

### 2-4. 履歴が要る状態は `delete` せず分類ケースで持つ

```hozo
// Bad: キャンセルや期限切れを delete で消してしまい、履歴や状態遷移が追えない
effect fn cancelOrder(id: OrderId): effects orders.delete;

// Good: 行のライフサイクルとして遷移先ケースを持つ
effect fn expireOrder(order: Order on Standing.AwaitingPayment, at: datetime):
  effects orders.put as Standing.Expired;
```

- `delete` は消滅自体に意味があるデータ（下書き・期限切れセッション・一時トークン等）に絞る。
- 状態を変えない属性更新は `as` なしの `effects orders.put` を使う。`as else` は遷移先を静的に保証できない効果に限定する。

### 2-5. `for` 内の行遷移は 1 行ずつ渡す

- **Bad**: `effect fn expireAll(orders: Order[]): effects orders.put as Standing.Expired;`（`as` 遷移は `T[]` を受けられない）。
- **Good**: `for (val order of stale) { expireIfUnpaid(order, now); }` のように 1 行ずつ分類・絞り込みして効果へ渡す。

---

## 3. 型・デコレータ・外部副作用・トランザクション

### 3-1. デコレータで入出力の値を変換しない

- **Bad**: `@normalizeEmail` や `@toPublicUser` のようなデコレータで暗黙に値を書き換える前提にする。
- **Good**: デコレータは前後ラップ・境界メタデータ・注記に留め、値変換は配線の明示的な `fn`（例: `val pub = toPublicUser(user);`）として呼ぶ。

### 3-2. `@db.transaction` の中から外部システムを呼ばない

```hozo
// Bad: トランザクション内で外部メール・決済 API を呼ぶ（ロールバックできない）
@db.transaction
export fn placeOrder(in: PlaceOrderInput): Order {
  val order = newOrder(in);
  store.save(order);
  mailer.send(order);   // 外部副作用が TX 内にある
  return order;
}

// Good: DB 更新だけをトランザクションに閉じ、外部通知は確定後に呼ぶ
export fn placeOrder(in: PlaceOrderInput): Order {
  val order = newOrder(in);
  val notice = composeNotice(order);
  store.placeOrder(order, notice); // store 側で @db.transaction
  mailer.send(notice);             // 確定後に外部通知
  return order;
}
```

### 3-3. 共有型へ特定名前空間だけ語彙デコレータを足すときはモデル継承を使う

- **Bad**: ドメイン共有の `model User` に `@http.body` や特定境界専用デコレータを直書きして全名前空間へ汚染させる。
- **Good**: 境界名前空間で専用入力 `model` を定義するか、`model HttpUser extends domain.User { @http.body override name: string; }` のように継承＋`override` を使う。

### 3-4. 外部システムを呼ぶ関数は非純粋であることが仕様から読めるようにする

- **Bad**: 外部 HTTP やメール送信を行う関数を無印の葉 `fn` のまま放置し、純粋計算と区別がつかない。
- **Good**: 対応する語彙デコレータ（`@http.post`、独自 `@smtp.send` 等）を付けるか、外部システム用の名前空間に相手の `state` と `effect fn`（例: `@outside.does(takeMoney)`）をモデル化して副作用がシグネチャへ現れるようにする。

### 3-5. `for` 内の失敗しうる外部呼び出しは `try` / `catch` で意図を明示する

- **Good**: バッチや複数件配送で想定例外を記録・継続したいときは `try` / `catch` で状態を記録し、想定外例外は止め（再送出）て曖昧な部分成功を残さない。

### 3-6. 「出力を推論しない」原則を守る

- **Bad**: `string` だから DB は `TEXT` になるはず、`T?` だから HTTP は任意で `T` だから必須になるはず、とデコレータを省略する。
- **Good**: DB 出力時は各フィールドに `@db.text` / `@db.int` / `@db.json` 等を明示し、HTTP/CLI の必須・既定値は `@http.required` / `@http.default(...)` / `@cli.required` / `@cli.default(...)` で明示する。

---

## 4. 廃止記法・構文トラップ一覧（AI が誤って書きやすいパターン）

過去のドラフトや他言語（TypeScript / Rust / Kotlin 等）の癖で書きやすい誤記の一覧。

| カテゴリ | Bad（コンパイルエラーになる） | Good（現行の正しい記法） |
|---|---|---|
| 関数宣言 | `op foo()`, `op fn foo()`, `read r()`, `effect e()` | `fn foo()`, `read fn r()`, `effect fn e()` |
| 節の開始 | `fn foo(): Result throws Err`（戻り値直後・節の頭） | `fn foo(): Result throws Err;` / 戻り値なしは `fn foo(): throws Err;`（`:` が必須） |
| 節の区切り | `throws ErrA \| ErrB` / `for model \| field` | `throws ErrA, ErrB` / `for model, field`（カンマ区切り） |
| 変数宣言 | `const x = ...;`, `let x = ...;` | `val x = ...;` |
| 型への既定値 | `model In { page: int = 1; }` | `@http.query @http.default(1) page: int;` |
| モデル継承・除去 | `model A is B omit f` | `model A extends B { override f: never; }` |
| マップ型 | `Record<string, int>` / `map<string, int>` | `model Counts { [key: string]: int; }` |
| 型ユニオン | `x: string \| int`（型位置での `\|`） | 名前付き `union` を宣言（`\|` はデコレータ引数型・`on` 絞り込みのみ） |
| 絞り込み型 | `Order<Standing.Accepted>` / `(Order on C.A)[]` | `Order on Standing.Accepted` / `list<Order on C.A>` |
| 例外宣言 | `exception Foo();` / `exception Foo: Payload;` | `exception Foo;` / `exception Foo(x: X): Payload { ... }` |
| 効果の遷移 | `effects X: A -> B;` / `effects s.put as A -> B;` | 状態分類は `effects X as A -> B;`、行遷移は引数 `x: T on C.A` + `effects s.put as C.B;` |
| `match` 構文 | `match x by C { A \| B => ...; default => ...; }` | `match (x by C) { A, B => ...; else => ...; }` |
| 空のアーム | `Empty => {}`（レコードリテラル扱いになる） | `Empty => none;` |
| `throw` | `throw Err();` / `if (...) throw Err;` | `throw Err;`（引数なし括弧禁止、`match` アームまたは `ArmBlock`/`CatchBlock` 末尾のみ） |
| デコレータ | `@external` / `decorator foo for op` / `@dec` 付きの `namespace` | `outer throws` / `decorator fn foo()` / `namespace` にはデコレータ不可 |
| 葉の状態アクセス | `fn leaf(): reads s;` / `fn leaf(): effects s.post;` | `read fn ... reads s;` / `effect fn ... effects s.post;` |
| コア型名 | `Time`, `Duration`, `bool`, `str` | `datetime`, `duration`, `boolean`, `string` |
| `scalar` 互換 | `val e: Email = "a@b.com";`（核型→scalar） | 葉 `fn parseEmail(raw: string): Email throws Invalid;` を通す |
| `ambient scalar` | `model M { el: ui.Semantic; }` / `state s: ui.Semantic;` | 関数引数・戻り値・`ambient` 値宣言でのみ使う |
| コメントタグ | `@hint` でないデコレータを `/** ... */` 内に書く | 宣言前の `@...` として書く（コメントタグは `@hint` かつ単一 `string`/`string?` 引数のみ） |
