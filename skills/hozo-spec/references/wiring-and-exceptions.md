# 配線・絞り込み・状態遷移・例外計算リファレンス

## 目次
- [1. 配線（Wiring）の文と式](#1-配線wiringの文と式)
- [2. 行の状態遷移（Row Transitions）](#2-行の状態遷移row-transitions)
- [3. 例外と効果の計算（`Sig`）と前後関係](#3-例外と効果の計算sigと前後関係)
- [4. 本体のある `decorator fn` の規則](#4-本体のある-decorator-fn-の規則)

---

## 1. 配線（Wiring）の文と式

### A 正規形の式（ネストした呼び出しは書かない）

配線の式は **A 正規形** である。呼び出しの引数に別の呼び出しや `match` を直接入れず、`val` で名前を付けて渡す。

```hozo
// Good: 途中の値に名前を付けて流れを見せる
export fn placeOrder(in: PlaceOrderInput): Order {
  val session = authenticate(in.token);
  val order = newOrder(session, in.lines);
  val notice = composeNotice(order);
  store.placeOrder(order, notice);
  mailer.send(notice);
  return order;
}
```

使える `Atom`（引数や右辺の単純式）:
- パス（`x`, `in.body.email`, `Status.Open`）
- リテラル（`"abc"`, `1`, `true`, `1m`）
- `none`（任意の `T?` に適合）
- レコードリテラル（`{ user: u, token: t }`、`{ user, token }` の省略記法あり）
- リストリテラル（`[a, b]`）
- null 合体 `a ?? b`（空白なし右結合。`a` は `T?`、`b` は `T` または `T?`）

### `val`・空宣言・再代入禁止

- **`val x = expr;`**: 不変束縛。宣言行以降で可視。可視スコープの同名変数との重複は不可。
- **空宣言 `val a, b;` / `val xs: Item[];`**: `disjoint`・`match`・`try/catch`・`for`（`collect`）の中で代入して確定させる場合にのみ使う。
  - 各経路でちょうど 1 回代入されること（未代入のまま参照するとエラー、別アーム以外での二重代入はエラー）。
  - 型を省略した空 `val` は、入る全経路の型が厳密に一致している必要がある（レコードリテラルや `none` のみの場合は型明記が必要）。
- 配線 1 つあたりの `val` 数が `[hozo].max_bindings`（既定 5）を超えると警告が出る。関数を分ける合図になる。

### `match` と型の絞り込み（Narrowing）

```hozo
// 値を返す match
return match (found by Known) {
  Found   => toView(found);
  Missing => throw NoOrder;
}

// 文としての match（空処理は none）
match (order by Standing) {
  AwaitingPayment   => expire(order, now);
  Accepted, Expired => none;
}

// ブロックを持つアーム（値を返す match の ArmBlock 末尾は return か throw）
val result = match (found by Known) {
  Found => {
    val enriched = enrich(found);
    return enriched;
  }
  Missing => throw NoOrder;
}
```

- **アームの網羅性**: 分類の全ケースを漏れ・重複なくちょうど 1 回受ける。`else` が 0 ケースしか受けない場合はエラー。
- **複数ケース**: カンマ区切り `Accepted, Expired => ...;`（`|` ではない）。
- **絞り込みのルール**:
  - 型決定の分類（`T? as T` や union アーム）なら、アーム内で対象の型が自動的に絞り込まれる。
  - 値分類・op 分類なら、アーム内で対象は `T on C.K`（複数ケースなら `T on C.K1 | C.K2`）に絞り込まれ、前提条件付きの関数・効果へそのまま渡せる。
  - 絞り込みは行をまたいで保持されず、`match` アーム内と `T on C.K` を受け取る関数引数で伝播する。
  - `=>` の直後に `{ ... }` を書くとき、`{}` または `{ field: ... }` / `{ ident, ... }` はレコードリテラル、それ以外はアームブロックとして解釈される。

### `disjoint` と `for` / `disjoint for` / `collect`

```hozo
// 互いに干渉しない処理の並行実行（2 アーム以上必須）
val user, latest, orders;
disjoint {
  user = fetchUser(session.userId);
  latest = store.latestOrder(session.userId);
  orders = store.listOrders(session.userId);
}

// 繰り返しと結果の収集
val summaries: OrderSummary[];
disjoint for (val order of orders) {
  summaries collect summarize(order);
}
```

**`disjoint` / `disjoint for` の 3 検査規則**:
1. あるアームが例外を投げうるとき、別アームが効果を起こしてはならない（部分失敗による副作用の不整合を防止）。
2. あるアームが書き込む状態を、別アームが読んではならない（読み書き競合の防止）。
3. 複数アームが同じ状態へ書き込む場合、`list` 状態かつ異なる行への書き込みであることが静的に区別できなければならない（`disjoint for` ではループ変数始まりのパスが必要）。
4. `disjoint`・`for` の中に `return` や「返らない」文（`throw` 等）は置けない。

### `try` / `catch` と例外の扱い

```hozo
// そのまま記録して投げ直す
for (val order of orders) {
  val notice = composeNotice(order);
  try {
    mailer.send(notice);
  } catch (e) {
    recordAudit();
    throw e;
  }
  store.recordNotice(notice);
}

// 例外分類で分岐する（catch (e by C) は catch (e) { match (e by C) { ... } } の糖衣）
try {
  val p = shop.placeOrder(o);
  finishPlacing();
  showOrder(p.key);
} catch (e by PlaceFailure) {
  OutOfStock => {
    finishPlacing();
    markOutdated();
    showCart();
  }
  Other => throw e;
}
```

- `try` / `catch` の中に `return` は置けない（値を取りたい場合は外側の空 `val` へ代入し、`try`/`catch` の後で `return` する）。
- `catch` 変数 `e` は `match (e by C)`、`throw e`、および該当ケースの全例外に共通するフィールド `e.f` の参照にのみ使える。
- `finally` は言語にない。

### 入れ子の深さ（警告）

入れ子点数: `for` = 1 点、`match` / `try` / `disjoint` / `disjoint for` = 2 点（`catch` ブロックが `match (e by C)` 1 文のみなら加算しない）。
最大経路和が `[hozo].max_nesting`（既定 4）を超えると警告になる。内部 `fn` へ切り出して平たく保つ。

---

## 2. 行の状態遷移（Row Transitions）

1 つのエンティティ（`list<T>` 状態の 1 行）のライフサイクルは、値分類と `effect fn` の組で表す。

```hozo
export classify Standing of Order {
  AwaitingPayment;
  Accepted;
  Expired;
}

// post: 新規作成して初期状態へ入れる（as なし or as 存在ケース）
@db.insert
effect fn createOrder(order: Order):
  effects orders.post as Standing.AwaitingPayment;

// put: 前提状態（on）を型で要求し、遷移先（as）を宣言する
effect fn acceptOrder(order: Order on Standing.AwaitingPayment, at: datetime):
  effects orders.put as Standing.Accepted;

// put（as なし）: 状態を変えない通常更新
effect fn updateMemo(order: Order, memo: string):
  effects orders.put;
```

**操作ごとの許可形**:
- `post`: `as` なし、または `as C.存在ケース`（不在ケース `as none` 側・`as else` は不可）。
- `put`: `as` なし（状態不変）、`as C.存在ケース`、`as else`（遷移先を静的に決められない場合のみ）。
- `delete`: `as` なし、または不在ケース `as C.不在ケース` のみ。
- `as` を書く効果は、行の型 `T`（または `T on C.Ks`）の引数をちょうど 1 つ持つ必要がある（`T[]` の一括遷移は不可。`for` で 1 行ずつ呼ぶ）。

---

## 3. 例外と効果の計算（`Sig`）と前後関係

検査器は配線とデコレータから、各 `fn` について以下を自動計算する:
- **`exceptions`**: 伝播しうる例外集合
- **`effects`**: 起きうる効果集合
- **`reads`**: 読みうるベース状態集合（名前空間横断で伝播）
- **`rel`（例外と効果の関係）**:
  - `prevents effects`: その例外が起きたとき、先行する効果が一切起きていない
  - `keeps effects`: 先行する効果が起きた後にその例外が起きうる（ロールバックや補償の検討対象）
  - `unknown`: 経路によって両方ありうる
- **`pure`**: デコレータなし・`reads` 空・`effects` 空・呼ぶ op がすべて純粋の 4 条件を満たすとき真（`throws` や値分類 `match` は純粋性を壊さない）。

### `throws` と `outer throws` の違い

- **`throws E`**: その関数またはデコレータ自身の処理で発生する例外。
- **`outer throws E`**（`decorator fn` 専用）: HTTP 通信や外部境界で、呼び出し元と関数の間に発生する例外（例: `@http.get` の `outer throws ServerError, NetworkError`）。
  - 同じ名前空間内から呼ぶときは見えないが、**別名前空間から境界越しに呼ぶとき**に呼び出し側のシグネチャへ現れる。

---

## 4. 本体のある `decorator fn` の規則

```hozo
/** 本体成功後に監査ログを残す（本体が例外を投げたら実行しない） */
decorator fn audited(next: fn) {
  next();
  recordAudit();
}
```

- 本体を持つ `decorator fn` は先頭引数に `next: fn`（名前は任意）が必須。本体なしでは不可。
- 呼び出し側（`@audited`）では `next` を渡さない。
- `next()` は文または `match` アーム本体としてのみ呼べ、全経路でちょうど 1 回呼ぶか例外で終了する。`return` は不可。
- `try` 内で `next()` を呼ぶ場合は `try` ブロック先頭文のみ可（`catch` 内は不可）。
- `catches` 節と本体は併用できない（本体内 `try/catch` で書く）。
- `decorator fn` は複数重ねたとき、宣言に近い側が内側、上が外側に展開される。
