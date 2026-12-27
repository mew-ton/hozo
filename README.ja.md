# Hozo

[English](README.md) | 日本語

**Hozo** は、アプリケーション設計の「単一の正（SSOT）」となる仕様言語である。

## 名前の由来

**Hozo** は木工の「枘（ほぞ）」に由来する。ほぞ接ぎは、木材の中身ではなく、二つの部材が噛み合う**接合部の形だけ**を合わせて構造を組み上げる技法である。

Hozo がソフトウェア設計に対して行うことも同じだ。処理の中身は書かず、部品と部品が噛み合う境界の形だけを定義する。

## 思想：ソフトウェアの骨格を 4 つの要素で表す

Hozo の根底には、**「あらゆるプログラムは、極度に抽象化すれば、関数と配線、状態への読み書き、そして例外の伝播で表現できる」** という仮説がある。

- **関数（`fn`）**: 何を受け取り、何を返すかという部品の境界
- **配線**: 関数をどの順に呼び出し、分類（`classify` / `match`）、並行（`disjoint`）、繰り返し（`for`）でどうつなぐかという処理の流れ
- **状態への読み書き（`state` / `read fn` / `effect fn`）**: 各名前空間が所有する状態と、末端での読み取り・状態変更（行の状態遷移を含む）
- **例外の伝播（`exception` / `throws` / `try`–`catch`）**: どこでどんな例外が発生し、呼び出し経路に沿ってどう伝わり、エントリポイントでどう応答されるか

この 4 つを単一の仕様（`.hozo`）として厳密に記述すれば、実装の中身を書かなくても、システムの全体像を機械的に検証し、コードのスケルトンとテストハーネスを生成できる。

## 価値

以下は Hozo が v1 リリースまでに提供することを目指している価値である（Hozo は未公開の 0.x であり、現在実装済みの範囲は「[現在の状態](#現在の状態)」を参照）。

1. **AI が書いた設計でも、人がレビューして手直しできる**
   仕様のテキストは AI やエンジニアが書き、人は目的に応じたダイアグラム（ビュー）として設計を確認・修正できる。
2. **レビューした設計が、そのままコードのスケルトンとテストハーネスになる**
   呼び出し順序や分岐はそのままコードとして生成され、人または AI が実装する処理（葉の関数）はインターフェースの枠になる。実装や必須テストが欠けていればコンパイルが通らない。
3. **人が責任を持つ範囲が明確になる**
   人が責任を持つのは「仕様」である。中身は AI に任せることができ、ハーネスが実装を仕様の範囲内に留める。
4. **設計手法ごとに「何をどこまで縛れるか」が見える**
   設計の各要素がどの強さのハーネスになるか（コードやテストの自動生成、テストケースの契約、スケルトン、注記のみ）をハーネスレベルとして明示する。これにより、設計が何を保証し、何を保証していないかが一目でわかる。

### ハーネスレベル

Hozo では、人の責任がどこに残るかによってハーネスの強さを 5 段階のレベルで整理している。

| レベル | 名前 | Hozo が保証すること | 人に残る責任 |
|---:|---|---|---|
| 4 | 自動生成 | 実装の中身そのもの、または中身を検証するテストが仕様から完全に生成される | 設計だけ |
| 3 | テスト契約 | 必要なテストケースが決まり、欠けなく用意され、実行されていること | 設計と、人・AI が書いたテストの中身 |
| 2 | スケルトン | 型やインターフェースの形（欠ければコンパイルエラー） | 中身の正しさ全般 |
| 1 | 注記のみ | 機械的な制約は掛けない（設計文書・注記として残る） | すべて |
| 0 | 表現不可 | 仕様として記述する場所がない | すべて（設計も仕様の外） |

これとは別に、例外や効果の伝播、状態の所有境界（他の名前空間の状態への不正アクセス禁止）、閉じた分類の網羅性、行の状態遷移といった**仕様内部の整合性検査**は、どのレベルにも共通して掛かる。

## 設計手法から Hozo へ

さまざまな設計手法で描く図は、ソフトウェアの境界を異なる角度から見たビューにすぎない。Hozo では、どの見え方もひとつの言語でひとつの仕様に記述する。

仕事に合う手法で設計すれば、同じ仕様を別の図としてプレビューできる。シーケンス図・クラス図・コンポーネント図などの多くは仕様から自動描画されるプレビューであり、ユースケース図のように企画・管理側が設計に使う図は編集して仕様へ反映する想定である。

以下の各項目を開くと、図とそれに対応する Hozo の記述例を確認できる（説明を簡潔にするため、依存する宣言の一部は省略している）。

### 要求・ドメイン・アーキテクチャ

<details>
<summary>ユーザーストーリー、要求のトレーサビリティ</summary>

要求は名前を持つケースとして定義し、説明文はコメントに書く。設計側の宣言が応える要求を参照するため、どこからも参照されていない要求は「設計漏れ」として検出できる。

| 要求 | `authenticate` | `placeOrder` |
|---|---|---|
| `PRD_001` ログインしていない人は注文できない | ✓ | ✓ |
| `PRD_002` 注文したら、その注文が自分の注文一覧に出る | | ✓ |

```
classify Requirement of never {
  /** ログインしていない人は注文できない */
  PRD_001;
  /** 注文したら、その注文が自分の注文一覧に出る */
  PRD_002;
}

@prd.satisfies(Requirement.PRD_001)
fn authenticate();

@prd.satisfies(Requirement.PRD_001, Requirement.PRD_002)
export fn placeOrder();
```

**得られるハーネス**: 要求ごとにテストの枠が生成され、必要なテストが実行されたことを `hozoc coverage-analyze` で検証できる。トレーサビリティ表は仕様から自動生成でき、どこからも参照されていない要求を警告として把握できる。

</details>

<details>
<summary>イベントストーミング</summary>

コマンドは関数（`fn`）、事実（ドメインイベント）は効果（`effect fn`）で表す。関数名は行うこと（〜する）とし、起きた事実（〜した）はデコレータで名付ける。リードモデルは `read fn`、集約は状態を所有する名前空間に対応する。

```mermaid
flowchart LR
  subgraph ordering
    c[placeOrder]:::command --> e[OrderPlaced]:::event --> r[ordersOf]:::read
  end
  classDef command fill:#8ecbff,color:#000
  classDef event fill:#ffb347,color:#000
  classDef read fill:#a8e6a1,color:#000
```

```
namespace ordering {
  state orders: list<Order>;

  export fn placeOrder(order: Order) {
    createOrder(order);
  }

  @prd.eventstorming.event("OrderPlaced")
  effect fn createOrder(order: Order): effects orders.post;

  read fn ordersOf(userId: string): Order[] reads orders;
}
```

**得られるハーネス**: コマンドは配線からコードが生成される。効果とリードモデルは実装の枠になり、`@db.*` を付ければクエリまで自動生成される。状態はそれを所有する名前空間の内部からしか読み書きできず、外部からの直接アクセスはエラーになる。

※ 図に表れないポリシーは、仕様上では呼び出し順序（配線）として表現される。

</details>

<details>
<summary>C4 モデル、コンポーネント図</summary>

コンポーネントは名前空間、公開インターフェースは `export` した関数、依存関係は名前空間をまたぐ呼び出しに対応する。シーケンス図とまったく同じ仕様の別ビューである。

```mermaid
flowchart LR
  client --> server
  server --> store
  server --> mailer
```

```
namespace client {
  export fn order() {
    server.placeOrder();
  }
}

namespace server {
  export fn placeOrder() {
    store.saveOrder();
    mailer.send();
  }
}

namespace store {
  export fn saveOrder();
}

namespace mailer {
  export fn send();
}
```

**得られるハーネス**: 名前空間をまたぐ呼び出しがコードとして生成される。`export` していない関数を呼ぶことや、他の名前空間の状態に触れることは検査エラーになる。

</details>

<details>
<summary>業務フロー図、サービスブループリント</summary>

業務フローはユースケースを順に呼び出す関数、スイムレーンは各ユースケースのアクターに対応する。

```mermaid
flowchart LR
  subgraph Customer
    signIn --> order --> viewOrders
  end
```

```
@prd.business.flow
export fn signInAndOrder() {
  client.signIn();
  client.order();
  client.viewOrders();
}
```

**得られるハーネス**: フローごとに E2E テストの枠が生成される。ステップを呼び出す骨格は生成され、テストケースの中身を人や AI が実装する。

</details>

<details>
<summary>アーキテクチャ決定記録（ADR）</summary>

意思決定も Hozo のケースとして記述できる。背景や採らなかった案はコメント内のタグで書き、ステータスや他の決定との関係はデコレータで示す。

> **LANG_ADR295. コメントの中にタグとして書けるのは注記だけ**
>
> - 状態: 採用
> - 一部修正: `LANG_ADR295`
> - 背景: そうしないと、振る舞いを決めるデコレータがコメントの中から有効になってしまう。
> - 採らなかった案: 現行のままにする。

```
/**
 * コメントの中にタグとして書けるのは注記だけ。
 *
 * @adr.context そうしないと、振る舞いを決めるデコレータがコメントの中から有効になってしまう。
 * @adr.alternative 現行のままにする。
 */
@adr.accepted
@adr.amends(Decision200.LANG_ADR295)
LANG_ADR295;
```

**得られるハーネス**: コードを縛る制約ではなく注記（レベル 1）として機能する。宣言の裏にある決定を紐づけて参照でき、決定間の参照切れや番号の整合性は検査対象になる。

</details>

### データと API

<details>
<summary>ER 図、テーブル定義</summary>

テーブルは `state`、カラム型・主キー・一意制約・外部キー参照は `model` フィールドのデコレータで表す。

```mermaid
erDiagram
  users ||--o{ orders : userId
  users {
    text id PK
    text email UK
    text name
  }
  orders {
    text id PK
    text userId FK
    json lines
    datetime placedAt
  }
```

```
model User {
  @db.key    @db.text id: string;
  @db.unique @db.text email: string;
  @db.text name: string;
}

model Order {
  @db.key       @db.text id: string;
  @db.ref(User) @db.text userId: string;
  @db.json lines: OrderLine[];
  @db.datetime placedAt: datetime;
}

@db.table
state users: list<User>;

@db.table
state orders: list<Order>;
```

**得られるハーネス**: SQLite のテーブル定義（DDL）が生成される。さらに `read fn` や `effect fn` に `@db.*` を付ければ、テーブルを読み書きするコードまで生成される。

</details>

<details>
<summary>API 設計</summary>

エンドポイントは関数のデコレータ、リクエストのどこから各パラメータを読むかは入力モデルのフィールドデコレータで指定する。

| Method | Path | Header | Body | Response |
|---|---|---|---|---|
| `POST` | `/orders` | `Authorization` | `lines` (required) | `Order` |

```
model PlaceOrderInput {
  @http.header("Authorization") token: string?;
  @http.required @http.body lines: OrderLine[];
}

@http.post("/orders")
export fn placeOrder(in: PlaceOrderInput): Order;
```

**得られるハーネス**: HTTP ハンドラとリクエストの読み取り処理が生成される。例外に `@http.status(...)` を付ければ、エラー応答と例外ごとの結合テストも自動生成される。

</details>

### UML

<details>
<summary>ユースケース図</summary>

アクターは分類のケース、ユースケースはそのアクターをデコレータで指定した関数で表す。

```mermaid
flowchart LR
  Customer([Customer])
  Customer --- signIn([signIn])
  Customer --- order([order])
  Customer --- viewOrders([viewOrders])
```

```
classify Actor of never {
  @prd.actor.human Customer;
}

@prd.usecase.of(Actor.Customer)
export fn signIn();

@prd.usecase.of(Actor.Customer)
export fn order();

@prd.usecase.of(Actor.Customer)
export fn viewOrders();
```

**得られるハーネス**: ユースケースはそれぞれコード上の関数になる。アクターの注記自体は実行時の制約を掛けない。

</details>

<details>
<summary>アクティビティ図、決定表</summary>

条件分岐は、分類（`classify`）に対する `match` として「どの場合に何をするか」を記述する。条件式そのものは仕様に書かず、分岐の骨格だけを表現する。

```mermaid
flowchart TD
  start([authenticate]) --> c{Credential}
  c -- Presented --> s[sessionOf]
  c -- Absent --> u[throw Unauthorized]
```

```
fn authenticate(token: Token?): Session {
  return match (token by Credential) {
    Presented => sessionOf(token);
    Absent    => throw Unauthorized;
  }
}
```

**得られるハーネス**: 分岐はそのままコードとして生成される。未処理のケースがあれば仕様エラーになる。配線ではこのほか、並行処理（`disjoint`）、繰り返し（`for`）、例外の捕捉（`try`–`catch`）を記述できる。

</details>

<details>
<summary>シーケンス図</summary>

ライフラインが名前空間、メッセージが呼び出しに対応する。呼び出しは書いた順に並び、どの例外がどこから伝播してくるかも仕様から計算される。

```mermaid
sequenceDiagram
  participant client
  participant server
  participant store
  participant mailer
  client->>server: placeOrder
  server->>store: saveOrder
  server->>mailer: send
```

```
namespace client {
  export fn order() {
    server.placeOrder();
  }
}

namespace server {
  export fn placeOrder() {
    store.saveOrder();
    mailer.send();
  }
}

namespace store {
  export fn saveOrder();
}

namespace mailer {
  export fn send();
}
```

**得られるハーネス**: 書いた順序どおりの呼び出しコードが生成される。`export` していない関数は別の名前空間から呼び出せない。

</details>

<details>
<summary>ステートマシン図、状態遷移表</summary>

状態は分類のケースで表し、状態遷移はそれを引き起こす効果（`effect fn`）が「どの状態から（`on`）」「どの状態へ（`as`）」を宣言する。

```mermaid
stateDiagram-v2
  [*] --> AwaitingPayment: createOrder
  AwaitingPayment --> Accepted: acceptOrder
  AwaitingPayment --> Expired: expireOrder
```

```
classify Standing of Order {
  AwaitingPayment;
  Accepted;
  Expired;
}

effect fn createOrder(order: Order): effects orders.post as Standing.AwaitingPayment;
effect fn acceptOrder(order: Order on Standing.AwaitingPayment): effects orders.put as Standing.Accepted;
effect fn expireOrder(order: Order on Standing.AwaitingPayment): effects orders.put as Standing.Expired;
```

**得られるハーネス**: `on` で指定した状態にあることが静的に確認できない行に対して効果を呼び出すと仕様エラーになる。実行時にも、効果の入口で引数が宣言どおりの状態にあることが検証される（仕様は `plugins/language/spec/language.hozo` の `language.contracts.Base.EntryCheck`）。

</details>

<details>
<summary>クラス図</summary>

クラスは `model`、属性はフィールド、関連はフィールドの型で表す。

```mermaid
classDiagram
  class Order {
    string id
    string userId
    OrderLine[] lines
    datetime placedAt
  }
  class OrderLine {
    string item
    int quantity
  }
  Order --> "*" OrderLine : lines
```

```
model Order {
  id: string;
  userId: string;
  lines: OrderLine[];
  placedAt: datetime;
}

model OrderLine {
  item: string;
  quantity: int;
}
```

**得られるハーネス**: `model` はそのまま出力先言語の型定義になる。

</details>

※ 上記の図は本 README のために手で描いたものだが、Hozo の IDE では仕様から自動描画される。

## Hozo からコードとテストハーネスへ

各項目を開くと、Hozo の仕様とそこから生成されるコードの例（最初の出力先言語である Go。一部省略）を確認できる。

### 処理の流れと実装の枠

<details>
<summary>配線 → 関数本体</summary>

呼び出し順や分岐は書いたとおりに生成される。分岐の判定方法は分類の定義から導かれる（以下は型による分類の例）。

```
classify Credential of Token? {
  Presented: Token? as Token;
  Absent:    Token? as else;
}

export fn authenticate(token: Token?): Session {
  return match (token by Credential) {
    Presented => sessionOf(token);
    Absent    => throw Unauthorized;
  }
}
```

```go
func (o *ops) Authenticate(ctx context.Context, token *Token) (Session, error) {
	if token != nil {
		return o.SessionOf(ctx, *token)
	}
	return Session{}, Unauthorized{}
}
```

</details>

<details>
<summary>中身のない関数（葉）→ 実装を差し込むインターフェース</summary>

人や AI が中身を書く関数は、インターフェースのメソッドとして生成される。実装が欠けている値は `New` へ渡す時点でコンパイルエラーになる。

```
fn sessionOf(token: Token): Session;
```

```go
type Leaves interface {
	SessionOf(ctx context.Context, token Token) (Session, error)
}

func New(leaves Leaves) Ops
```

</details>

### データとバリデーション

<details>
<summary>model と制約 → 型定義と Validate メソッド</summary>

`model` は型になり、`@valid.*` の制約は違反したフィールドのパスを返すバリデーション処理として生成される。

```
model OrderLine {
  item: string;
  @valid.min(1) quantity: int;
}
```

```go
type OrderLine struct {
	Item     string `json:"item"`
	Quantity int64  `json:"quantity"`
}

func (m OrderLine) Validate() error {
	var violations []runtime.Violation
	if int64(m.Quantity) < 1 {
		violations = append(violations, runtime.Violation{Path: "quantity", Constraint: "min"})
	}
	if len(violations) == 0 {
		return nil
	}
	return &runtime.ValidationError{Violations: violations}
}
```

</details>

### 外部との境界

<details>
<summary>@http.* → HTTP ハンドラ</summary>

経路・入力の読み取り元・必須制約はデコレータから生成される。ビジネスロジック側の関数は HTTP を一切知らずに済む。

```
model PlaceOrderInput {
  @http.header("Authorization") token: string?;
  @http.required @http.body lines: OrderLine[];
}

@http.post("/orders")
export fn placeOrder(in: PlaceOrderInput): Order;
```

```go
mux.HandleFunc("POST /orders", func(w http.ResponseWriter, r *http.Request) {
	var in PlaceOrderInput
	req := httpRequest{r: r}
	req.header("Authorization", &in.Token)
	req.body("lines", &in.Lines, httpRequired)
	if !req.ok(w) {
		return
	}
	out, err := ops.PlaceOrder(r.Context(), in)
	if err != nil {
		httpWriteError(w, err)
		return
	}
	httpWriteResult(w, out)
})
```

</details>

<details>
<summary>@db.* → テーブル定義と SQL 実行コード</summary>

状態がテーブル、効果がそのテーブルへの SQL になる。仕様の他の箇所は SQL やデータベースに依存しない。

```
model User {
  @db.key    @db.text id: string;
  @db.unique @db.text email: string;
  @db.text name: string;
}

@db.table
state users: list<User>;

@db.insert
effect fn createUser(user: User): effects users.post;
```

```go
const Schema = `CREATE TABLE IF NOT EXISTS "users" (
  "id" TEXT NOT NULL PRIMARY KEY,
  "email" TEXT NOT NULL UNIQUE,
  "name" TEXT NOT NULL
);
`

func (t UsersTable) CreateUser(ctx context.Context, user User) error {
	args, err := dbArgsUser(user)
	if err != nil {
		return err
	}
	return dbExec(ctx, t.db,
		`INSERT INTO "users" ("id", "email", "name") VALUES (?1, ?2, ?3)`, args...)
}
```

</details>

### テストハーネス（3 段階の保証）

Hozo のテスト保証は 3 段階で構成される。

1. **コンパイル**: 必要なテストケースが欠けているとビルドできない（インターフェース／トレイトによる強制）
2. **カバレッジ照合（`hozoc coverage-analyze`）**: 仕様から出力されたテスト対応表と実カバレッジを突き合わせ、必要なケースが実際に走ったことを確認する
3. **実行結果**: 走ったケースがすべて通ること

<details>
<summary>中身のない関数 → 必須単体テストのインターフェース</summary>

人や AI が実装する関数ごとに、必要なテストケースを受け取るインターフェースが生成される。ケースが足りなければ `RunLeaves` を呼ぶ時点でコンパイルできない。

```
fn sessionOf(token: Token): Session;
```

```go
type SessionOfCases interface {
	OK() SessionOfCase
}

type SessionOfCase struct {
	Token auth.Token
	Then  func(t *testing.T, got auth.Session, err error)
}

type LeafCases interface {
	SessionOf() SessionOfCases
}

func RunLeaves(t *testing.T, leaves auth.Leaves, c LeafCases)
```

</details>

<details>
<summary>エントリポイント → 例外の発生源ごとの結合テスト自動生成</summary>

人や AI が用意するのは正常系や入力不正などの基本ケースだけ。エントリポイントから到達しうる例外については、発生源ごとにフェイクから例外を投げさせ、エントリポイントが仕様どおりのステータス・形式で応答するかを検証する結合テストが自動生成される。

```
@http.status(401)
exception Unauthorized;

@http.status(409)
exception OutOfStock;

@http.post("/orders")
export fn placeOrder(in: PlaceOrderInput): Order {
  val session = authenticate(in.token);
  return reserve(session, in.lines);
}

fn authenticate(token: string?): Session
  throws Unauthorized;

fn reserve(session: Session, lines: OrderLine[]): Order
  throws OutOfStock;
```

```go
type PlaceOrderHTTPCases interface {
	OK() PlaceOrderHTTPCase
	BadRequest() PlaceOrderHTTPCase
}

t.Run("Unauthorized", func(t *testing.T) {
	t.Run("api.authenticate", func(t *testing.T) {
		k := cases.OK()
		res, _ := send(t, k, func(f *Fakes) {
			f.Leaves.Authenticate.Throws(api.Unauthorized{})
		})
		httpWantThrown[api.Unauthorized](t, res, 401)
	})
})
t.Run("OutOfStock", func(t *testing.T) {
	t.Run("api.reserve", func(t *testing.T) {
		k := cases.OK()
		res, _ := send(t, k, func(f *Fakes) {
			f.Leaves.Reserve.Throws(api.OutOfStock{})
		})
		httpWantThrown[api.OutOfStock](t, res, 409)
	})
})
```

</details>

## アーキテクチャの特徴

- **言語と語彙から独立したコア**: `hozoc` 本体は特定の出力言語も語彙の意味も持たない。型システムにも出力先の語彙を持ち込まず、変換はすべて WASM サンドボックス上のプラグイン（言語ごとの「ベース」＋語彙ごとの「アドオン」）が担う。
- **プラグインの 2 原則**: 「出力を推論しない（デコレータは中身を包むだけで、型などから勝手に推測しない）」「関数の中身に立ち入らない（言語の作法に沿った統一的なシグネチャを与える）」。
- **モデルが先**: 出力先を持たない名前空間や、コードを生成しない注記のみのデコレータも記述・検査できる。人の操作や外部システムも含めて一つの仕様にモデル化できる。

## 現在の状態

Hozo は未公開の 0.x であり、バージョン間の互換性はまだ保証していない。

- **あるもの**:
  - 現行コンパイラ `hozoc`（Go 実装、`main/cmd/hozoc-old`）、カバレッジ照合（`hozoc tests`）、言語サーバー（`hozoc lsp`）
  - WASM プラグイン群
    - **Go 向け**: ベース `go`、アドオン `go-valid` / `go-sqlite` / `go-http` / `go-cli` / `go-design`
    - **Rust 向け**: ベース `rust`、アドオン `rust-valid` / `rust-cli` / `rust-design`、ランタイム `hozo-runtime`
    - **語彙**: `language` / `valid` / `db` / `http` / `cli` / `design` / `browser` / `fs` / `ui` / `l10n`
  - **進行中**: Rust による `hozoc` 本体の再構築（`cli/` および単体で `wasm32-unknown-unknown` へビルド可能な `apps/common` / `apps/config` / `apps/analyzer` / `apps/lint`）
- **まだないもの**:
  - 設計を描いてレビュー・手直しし、`.hozo` へ書き戻す Web IDE（`web/ide/` で設計中）
  - AI エージェントから仕様を扱う MCP サーバー（`apps/mcp/` を予定）
  - TypeScript など、Go・Rust 以外の言語向けプラグイン
  - 行の状態遷移のテスト自動生成
  - ライセンス

## ドキュメント

利用者向けのドキュメントページは v1 リリースまでに整備する予定である。リポジトリの構成・運用規約・設計仕様の置き場は [CONTRIBUTING.md](CONTRIBUTING.md) を起点に参照できる。
