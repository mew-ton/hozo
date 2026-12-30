# 構文・型システム・`hozo.toml` リファレンス

## 目次
- [1. 字句・コメント・識別子](#1-字句コメント識別子)
- [2. 名前空間と `export`](#2-名前空間と-export)
- [3. 型システム](#3-型システム)
- [4. 関数・`read`・`effect`・`exception`・`decorator`・`bind`](#4-関数readeffectexceptiondecoratorbind)
- [5. `hozo.toml` 設定リファレンス](#5-hozotoml-設定リファレンス)

---

## 1. 字句・コメント・識別子

- **文終端**: `;` が必要（配線ブロック内で直前が `}` の場合のみ省略可）。空文 `;;` は不可。
- **コメント**:
  - 行コメント: `// ...`
  - ブロックコメント: `/* ... */`（入れ子不可）
  - ドキュメンテーションコメント: `/** ... */`（直後の宣言・フィールド・`override`・ユニオンメンバー・分類ケースに付与。付く先がないと構文エラー）
- **ドキュメンテーションコメント内のタグ**:
  - 言語タグ: `@param <名前> <説明>`, `@throws <例外FQN> <説明>`, `@see <FQNまたはデコレータ>`
  - デコレータタグ: 行頭が `@<名前空間>.<名前> <文章>` で `@hint` かつ単一 `string`/`string?` 引数のデコレータのみ記述可（例: `@adr.context ...`, `@spec.rule ...`）。`@` を付けずに言及したいときは地の文に書く。
- **リテラル**:
  - 文字列: `"..."` またはテキストブロック `"""`（開き直後は改行、閉じ `"""` の字下げを基準にインデント除去）
  - 数値・真偽: `42`, `-1`, `3.14`, `true`, `false`
  - 時間長（式専用、型には不可）: `100ms`, `5s`, `1m`, `2h`, `7d`
  - `datetime` / `date` / `time` のリテラルは存在しない。
- **予約語とフィールド/デコレータ名**:
  - 予約語（`namespace`, `model`, `scalar`, `union`, `state`, `fn`, `op`, `exception`, `effect`, `read`, `classify`, `decorator`, `bind`, `ambient`, `export`, `override`, `extends`, `of`, `on`, `to`, `by`, `for`, `as`, `effects`, `reads`, `throws`, `calls`, `prevents`, `keeps`, `catches`, `recovers`, `halts`, `ignores`, `any`, `case`, `val`, `return`, `match`, `disjoint`, `collect`, `default`, `else`, `none`, `throw`, `try`, `catch`, `true`, `false`）は、`FieldName` と `DecoratorName` の位置にのみ使える（ただし `fn` はデコレータ名不可）。

---

## 2. 名前空間と `export`

```hozo
/** 注文ドメイン */
namespace ordering {
  export model Order { ... }
  export fn place(in: Checkout): Order { ... }

  // export なしは同じ名前空間内部専用
  fn helper(x: Order): Order;
}
```

- `namespace a.b { ... }` のようにドット区切り・入れ子・複数ファイルへの分割が可能。
- 宣言の並び順は **`/** doc */` → `@decorator` → `export` → 宣言**。`namespace` と `bind` にはデコレータ不可。
- **`export` できる宣言**:
  - `fn`（op）
  - 型宣言（`model` / `scalar` / `ambient scalar` / `union` / `exception` / `classify`）
  - `decorator` 宣言
  - ※ `state`・`read fn`・`effect fn`・`ambient` 値・`namespace`・`bind` には `export` を付けられない。
- **`export` の整合性**: `export` 宣言のシグネチャや公開範囲に現れる型・例外・分類なども `export` 必須（非公開型を露出させない）。

---

## 3. 型システム

### コア型と形の記法（14 語）

| 分類 | 名前 | 備考 |
|---|---|---|
| プリミティブ | `string`, `boolean`, `int`, `float` | 数値・真偽・文字列 |
| 日時・時間長 | `datetime`（瞬間）, `date`（暦日）, `time`（時刻）, `duration`（時間長） | タイムゾーンなし暦日/時刻と瞬間を区別 |
| 特殊型 | `unknown`, `void`, `never` | `void` は戻り値専用。`never` は戻り値 / `override f: never;` / `classify ... of never` / `case of never` 専用 |
| 形（コンテナ） | `single<T>`（= `T`）, `nullable<T>`（= `T?`）, `list<T>`（= `T[]`） | `T??` は `T?` に正規化。`state` の見出しでは `single<T>` / `nullable<T>` / `list<T>` を使うと意図が明確 |

### 絞り込み型（`on`）

```hozo
order: Order on Standing.AwaitingPayment
order: Order on Standing.AwaitingPayment | Standing.Accepted
orders: list<Order on Standing.AwaitingPayment>
maybe: nullable<Order on Standing.AwaitingPayment>
```

- 検査用の型であり、出力言語の実行型は `Order` のまま。
- `on` の後ろに `[]` や `?` は付けられない（コンテナ内に入れるときは `list<...>` / `nullable<...>` を使う）。

### `model`（構造体・継承・インデックス）

```hozo
export model Line {
  id: LineId;
  name: string;
  price: Yen;
}

// 継承（別型扱い・自動互換なし）
export model DigitalLine extends Line {
  // 型差し替え（同じ型 / 継承先 / 元の型をアームに含む union）やデコレータ追記
  @valid.length(min: 1)
  override name: string;
  // フィールド除去は never
  override price: never;
  asset: AssetId;
}

// インデックス model（キーは string または元が string の scalar）
export model Query {
  [name: string]: string[];
}
```

- 継承では親の `model` 説明・`model` デコレータは引き継がない。
- 継承先と親は別型で互換性がない（自動射影なし）。変換が必要なら葉 `fn` またはレコードリテラルで写す。
- インデックス `model` はフィールド追加・継承・`for`・`by list` 不可。適合するレコードリテラルは `{}` のみ。
- **有限に作れない型**（必須フィールドで循環する `model` 等）は検査エラー。再帰構造には `T?` か `T[]` を使う。

### `scalar` と `ambient scalar`

```hozo
// 通常の scalar（核型や別 scalar と暗黙に互換しない固有の意味型）
@valid.format("email")
export scalar Email extends string;

// ambient scalar（受け渡し専用の不透明型。model フィールド・state・union アーム・例外引数・値分類対象には置けない）
export ambient scalar Semantic;
export ambient scalar Element extends Semantic;
```

- `scalar` → 元の型（`Email` → `string`）は互換だが、逆（`string` → `Email`）は不可。
- 核型やリテラルから `scalar` を作るときは葉 `fn` を通す。

### `union`（2 種類: アーム union と 集合 union）

```hozo
// 1. アーム union（型として使える。列挙はリテラル型アーム、タグ付き共用体は model / インライン model アーム）
export union Status {
  Open: "open";
  Closed: "closed";
}

export union Page {
  Ready: { title: string; items: Item[]; };
  Missing: { id: string; };
}

// 2. 集合 union（例外または効果の束ね専用。型位置では使えない）
export union AuthError {
  Unauthorized;
  SessionExpired;
}
```

- アーム union の値へ入れるとき、宣言順でちょうど 1 アームに互換な値なら自動的にそのアームへ入る（2 つ以上に該当すると曖昧エラー）。
- 値として直接参照できるアームはリテラル型アーム（`Status.Open`）のみ。

### `state` と `ambient` 値

```hozo
// 状態（名前空間の所有物。export 不可）
state orders: list<Order>;          // 0 件以上。組み込み操作: post / put / delete
state current: nullable<Session>;   // 0 か 1 件。組み込み操作: post / put / delete
state config: single<AppConfig>;    // 常に 1 件。組み込み操作: put のみ

// ambient 値（同名前空間の配線・例外本体から読める外部定数・意味要素。reads/pure に数えない）
@l10n.label("en", "Submit")
@l10n.label("ja", "送信")
ambient submitButton: ui.Semantic;
```

- `list<T?>`（配列要素が nullable の状態）は不可。

### `classify`（分類: 5 種類）

```hozo
// 1. 値分類（型 1 つ）— 型決定（decidedBy: type）
classify Credential of Token? {
  Presented: Token? as Token;
  Absent:    Token? as else;
}

// 2. 値分類 — 述語決定（decidedBy: predicate。判定関数を実装側で書く）
export classify Standing of Order {
  AwaitingPayment;
  Accepted;
  Expired;
}

// 3. op 分類（戻り値あり・非 never の op 1 つ）
classify Registration of findUser {
  Registered:   findUser as User;
  Unregistered: findUser as else;
}

// 4. 状態分類（同名前空間のベース state 1 つ以上）
classify CheckoutView of asking, quote, placing {
  Entering: asking as none, quote as none;
  Quoting:  asking as QuoteRequest;
  Quoted:   quote as Quote, placing as none;
  Placing:  placing as Order;
}

// 5. 対象なし分類（要求・アクター・ADR・仕様項目。デコレータ引数専用）
export classify Requirement of never {
  /** 未ログインユーザーは注文できない */
  PRD_001;
}

// 6. 例外分類（catch / match (e by C) 専用）
classify PlaceFailure of any exception {
  OutOfStock: any exception as inventory.OutOfStock;
  Other:      any exception as else;
}
```

- すべての分類は **閉じている**（`match` で全ケースを網羅する）。
- 標準分類は `nullable`（`None` / `Some`）と `list`（`Empty` / `HasItems`）。
- 不在ケース `as none` は対象が `T?` かつ他全ケースが `T? as T` のときのみ使える（`as else` と併記不可）。

---

## 4. 関数・`read`・`effect`・`exception`・`decorator`・`bind`

### `fn`（op）の 4 形態

```hozo
// 1. 葉（本体なし・calls なし。reads / effects 不可、throws 可）
fn checkPassword(user: User, pw: Password): throws InvalidCredentials;

// 2. calls op（境界だけ型で縛り、中身は実装に任せる）
export fn syncOrder(id: OrderId): Order
  calls store.find, mailer.send;

// 3. 配線（本体あり。throws / reads / effects は自動計算）
export fn placeOrder(in: Input): Order {
  val order = draft(in);
  store.save(order);
  return order;
}

// 4. @extern op（外部/既存境界。言語ベースは口も枠も生成しない）
@extern("legacy")
export fn legacyImport(path: string): throws ImportFailed;
```

- 戻り値または節（`throws` / `reads` / `effects` / `calls`）を書くときは `:` を置く（戻り値省略は `void`）。
- 節の区切りはカンマ `,`（`|` ではない）。

### `read fn` と `effect fn`（同名前空間専用・`export` 不可）

```hozo
// 読み取り（例外を投げない）
read fn orderById(id: OrderId): Order? reads orders;

// 組み込み操作の効果（post / put / delete）＋ 行の状態遷移（as）
effect fn createOrder(order: Order):
  throws DuplicateOrder
  effects orders.post as Standing.AwaitingPayment;

effect fn acceptOrder(order: Order on Standing.AwaitingPayment, at: datetime):
  effects orders.put as Standing.Accepted;

// 状態分類の遷移効果
effect fn showCheckout(): effects Step as Cart -> Checkout;
effect fn reset(): effects Step as any -> Cart;
```

### `exception`

```hozo
// 引数なし
export exception Unauthorized;

// 引数あり（ペイロード自動生成）
export exception TermsChanged(terms: FeeQuote);

// 本体あり（引数からペイロード型を組み立てる。本体は val / return / 型決定 match のみ）
export exception ApiError(code: string, detail: string?): ErrorBody {
  return { code, detail };
}
```

### `decorator`（3 形式）とコアマーカー

```hozo
// 1. op 専用デコレータ（本体なし or next: fn を取る本体あり）
@entry
export decorator fn get(path: string): outer throws ServerError, NetworkError;

decorator fn audited(next: fn) {
  next();
  recordAudit();
}

// 2. 対象指定デコレータ（for の後ろはカンマ区切り）
@hint
@repeatable
export decorator rule(text: string) for case of never;

// 3. 別名デコレータ
export decorator ok = http.status(200);
```

- コアマーカー: `@repeatable`（複数回付与可）、`@entry`（入口 `decorator fn` 専用）、`@hint`（解釈プラグイン不在でも警告しない）、`@fakeable`。
- `for` に指定できる対象: `op`, `field`, `state`, `exception`, `scalar`, `model`, `union`, `effect` (`effect fn`), `read` (`read fn`), `param`, `classify`, `decorator`, `ambient`, `case` (`case of any` / `case of never` / `case of T`)。

### `bind`（状態の暗黙渡し）

```hozo
// 名前空間内の単一/nullable 状態を、対象名前空間の op 引数へ自動束縛する
bind currentTenant to billing.*;
bind currentTenant to billing.**;   // 子名前空間も含む
```

- `list<T>` の状態は `bind` 不可。対象 op に同じ型の位置が 2 箇所以上あると曖昧エラー。

---

## 5. `hozo.toml` 設定リファレンス

```toml
[hozo]
sources      = ["spec/**/*.hozo"]          # 省略時は配下の全 .hozo
plugin_dirs  = ["plugins"]                 # ローカルプラグイン探索先
vocabularies = ["design", "db", "http", "valid"]  # 単位なしでも語彙検査を有効化
projects     = ["../shared"]               # 別プロジェクトの export 宣言を参照
imports      = ["../common/*.hozo"]        # 外部 .hozo を自プロジェクト定義として読込
max_bindings = 5                           # 1 配線内の val 上限（警告）
max_nesting  = 4                           # 入れ子深さ上限（警告）

[options.go]
module = "example.com/my-app"

[options.rust]
source_dir = "src/generated"

[[emit]]
namespace   = "domain.ordering"
transpilers = ["go", "go-valid", "go-sqlite"]   # ベースちょうど 1 つ＋アドオン群
out         = "gen/go/ordering"
in          = ["spec/ordering/*.hozo"]          # 省略時は全ソース

[emit.options.go-http-server]
validate = true
```

- `[[emit]]` が 0 個でも `hozoc build --no-emit` はすべての仕様と `vocabularies` を検査する（**モデルが先**）。
- 1 つの `[[emit]]` には **ベース（`go` / `rust`）をちょうど 1 つ** 入れ、アドオンが `requires` する依存トランスパイラも明示的に並べる。
- 共有型（別名前空間の型・語彙の例外など）はベースごとに 1 つの単位が出力し、他単位はそれを import する。
