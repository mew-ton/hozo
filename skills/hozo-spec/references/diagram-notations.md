# 設計手法・IDE 作図に対応する `.hozo` 記法リファレンス

## 目次
- [1. 作図手法と `.hozo` の対応一覧](#1-作図手法と-hozo-の対応一覧)
- [2. 代表的な作図別テンプレート](#2-代表的な作図別テンプレート)（2-1 ユースケース・業務フロー / 2-2 状態遷移 / 2-3 ワイヤリング / 2-4 DMN / 2-5 ER 図 / 2-6 C4 / 2-7 IFML / 2-8 例外設計表 / 2-9 ADR）

---

## 1. 作図手法と `.hozo` の対応一覧

| 設計手法 / IDE ビュー | 主な `.hozo` 要素 | 語彙 / 記法のポイント |
|---|---|---|
| **アクター一覧** | `classify Actor of never` | ケースに `@prd.actor.human` / `bot` / `ai` |
| **要求一覧・トレーサビリティ** | `classify Requirement of never` | 設計要素側へ `@prd.satisfies(...)`、廃止は `@prd.retired(...)` |
| **決定（ADR）一覧** | `classify Decision... of never` | `@adr.proposed`/`accepted` 等＋doc タグ `@adr.context`/`consequence`/`alternative`、設計側へ `@adr.decided(...)` |
| **仕様・契約・指針** | `classify ... of never` | `@spec.contract`/`guideline`/`roadmap`＋doc タグ `@spec.rule`/`rationale`/`scope`/`example`、`@spec.follows(...)` |
| **UML ユースケース図** | `export fn` | `@prd.usecase.of(Actor.X)`。最初は配線なしの葉 `fn` から置いてよい |
| **業務フロー図 / サービスブループリント** | 別名前空間の `export fn` | `@prd.business.flow`。配線内は `@prd.usecase.of` 付き op のみを順に呼ぶ |
| **イベントストーミング** | `namespace` + `state` + `fn` + `read fn` + `effect fn` | 集約=`namespace`+`state`、コマンド=`fn`、リードモデル=`read fn`、事実(イベント)=`effect fn`、ポリシー=配線順 |
| **Hozo タイプモデリング図** | `model`, `scalar`, `ambient scalar`, `union`, `classify`, `state`, `exception` | 概念段階は `ambient scalar` や最小 `model` で置き、詳細化でフィールド・`extends`・制約を足す |
| **Hozo ワイヤリング図** | `fn`（葉 / `calls` / 配線）, `read fn`, `effect fn` | 前段（境界・契約モード）→ 後段（内部配線モード）の 2 段階で詳細化 |
| **状態遷移図・状態遷移表** | `classify` + `effect fn` | 行遷移は `T on C.A` + `effects s.put as C.B`、状態分類は `effects C as A -> B`、対象未定の下書きは `classify ... of never` |
| **DMN 決定表 / アクティビティ図** | `classify` + `match` | 複数条件の判定表を平たい 1 つの `classify` と 1 段 `match` に落とす（入れ子 `match` 禁止） |
| **ER 図（論理 DB 設計）** | `model` + `@db.table state s: list<M>` | `@db.key` / `@db.unique` / `@db.ref(M)` と列型 `@db.text` 等。カーディナリティは `T` / `T?` / `T[]` と参照で表現 |
| **C4 モデル / コンポーネント図** | `namespace` + `export fn` + 名前空間跨ぎ呼出 | コンポーネント/境界=`namespace`、公開口=`export fn`、外部システム=出力単位を持たない `namespace` |
| **シーケンス図** | 名前空間を跨ぐ配線の呼び出し順 | ライフライン=`namespace`、メッセージ=`ns.op()` の順序。例外伝播も自動計算 |
| **IFML インタラクションフロー図（UI）** | `state` 分離 + `@ui.onLoad`/`onClick`/`onSubmit` + `render*(): ui.Simulate` | 画面位置・モーダル・View Model・`ui.Loading` を別 `state` に分け、`@ui.async` / `@ui.effectAfter` / `@ui.simulate` / `@ui.at` で紐づけ |
| **Hozo 例外設計表** | `try`/`catch (e by C)` + 境界 `decorator fn` + `@http.status` / `@cli.exitCode` | ユースケース軸（個別対処は配線内 `try/catch`）、例外軸（共通対処は境界 `fn` へのデコレータ一括付与）、方針メモは doc コメントへ保存 |
| **API / CLI 境界設計** | `@http.get`/`post`・`@cli.command` + 入力 `model` | 読み取り元と必須/既定をフィールドデコレータで明示 |

---

## 2. 代表的な作図別テンプレート

### 2-1. アクター・要求・ユースケース図・業務フロー図

```hozo
namespace design {
  export classify Actor of never {
    /** 購入者 */
    @prd.actor.human Customer;
    /** 決済代行からの Webhook */
    @prd.actor.bot PaymentProvider;
  }

  export classify Requirement of never {
    /** 未ログインでは注文できない */
    PRD_001;
    /** 注文後に自分の注文一覧へ表示される */
    PRD_002;
  }
}

namespace client {
  @prd.usecase.of(design.Actor.Customer)
  @prd.satisfies(design.Requirement.PRD_001)
  export fn signIn();

  @prd.usecase.of(design.Actor.Customer)
  @prd.satisfies(design.Requirement.PRD_001, design.Requirement.PRD_002)
  export fn order();
}

// 業務フローは操作の op とは別名前空間に置く（アプリ出力単位の対象外、E2E テスト単位の対象）
namespace flows {
  @prd.business.flow
  export fn signInAndOrder() {
    client.signIn();
    client.order();
  }
}
```

### 2-2. 状態遷移図・状態遷移表

**パターン A: エンティティ行のライフサイクル（行の遷移）**

```hozo
namespace ordering {
  state orders: list<Order>;

  export classify Standing of Order {
    AwaitingPayment;
    Accepted;
    Expired;
  }

  effect fn createOrder(order: Order):
    effects orders.post as Standing.AwaitingPayment;

  effect fn acceptOrder(order: Order on Standing.AwaitingPayment, at: datetime):
    effects orders.put as Standing.Accepted;

  effect fn expireOrder(order: Order on Standing.AwaitingPayment, at: datetime):
    effects orders.put as Standing.Expired;
}
```

**パターン B: 画面手順や集約全体の状態（状態分類の遷移）**

```hozo
namespace checkout {
  state step: single<StepName>;

  classify Step of step {
    Cart;
    Confirming;
    Completed;
  }

  effect fn proceed(): effects Step as Cart -> Confirming;
  effect fn backToCart(): effects Step as Confirming -> Cart;
  effect fn complete(): effects Step as Confirming -> Completed;
}
```

※ 設計初期に状態の対象型や `state` が未定のときは、`classify OrderStatus of never { Draft; Confirmed; }` のように対象なし分類で下書きしておき、型が決まった段階で `of Order` へ昇格できる。

### 2-3. Hozo ワイヤリング図の 2 段階モデリング

1. **前段（境界・契約モード）**: まずユースケースの境界（入力・出力・読む状態・起こす効果・投げる例外）だけを確定する。
2. **後段（内部配線モード）**: ユースケースの内部を説明的な内部 `fn` 群へ分解し、末端に `read fn` / `effect fn` / 葉 `fn` を繋ぐ。配線の `reads` / `effects` / `throws` は自動計算へ委ねる。

### 2-4. DMN 決定表（複数条件の分岐）

条件の組み合わせを 1 つの平たい `classify`（各ルールに対応するケース）に落とし、配線では 1 段の `match` だけを書く。

```hozo
model ShippingContext {
  total: Yen;
  memberTier: MemberTier;
  region: Region;
}

/** 送料ルール決定表（入れ子 if ではなく平たいケースへ正規化） */
classify ShippingRule of ShippingContext {
  /** プレミアム会員または一定額以上は送料無料 */
  FreeShipping;
  /** 離島は追加料金 */
  RemoteAreaFee;
  /** 通常送料 */
  StandardFee;
}

export fn calcShipping(ctx: ShippingContext): Yen {
  return match (ctx by ShippingRule) {
    FreeShipping  => zeroYen();
    RemoteAreaFee => remoteFee(ctx.region);
    StandardFee   => standardFee(ctx.region);
  }
}
```

### 2-5. ER 図（論理 DB 設計）

物理 DB 固有の型や正規化されていない二重管理を持ち込まず、`model` と `state` を単一の正にする。

```hozo
namespace store {
  export model User {
    @db.key    @db.text id: UserId;
    @db.unique @db.text email: Email;
    @db.text name: string;
  }

  export model Order {
    @db.key       @db.text id: OrderId;
    @db.ref(User) @db.text userId: UserId;
    @db.json lines: OrderLine[];
    @db.datetime placedAt: datetime;
  }

  @db.table
  state users: list<User>;

  @db.table
  state orders: list<Order>;
}
```

### 2-6. C4 モデル・外部システム

- システム内部のコンテナ・コンポーネントは `namespace` で分け、境界越しの呼び出しは `export fn` のみを許可する。
- 外部システム（決済代行・メール配信など）は **出力単位を持たない `namespace`** に宣言し、相手の `state` と `effect fn` で副作用を可視化する。

### 2-7. IFML インタラクションフロー図（`plugins/ui`）

画面の現在位置・モーダル開閉・表示データ（View Model）・非同期進行（`ui.Loading`）は **互いに別 `state` に分離** し、見た目ではなく「操作と期待表示のテストハーネス」を書く。

```hozo
namespace orderScreen {
  ambient orderListView: ui.Semantic;
  ambient emptyNotice: ui.Semantic;

  export model OrderCard {
    // View Model フィールドの画面反映先紐づけは @ui.at(target) を使用する
    // （ambient 値のデコレータ引数渡しはパーサー拡張待ちのため、現行コンパイラ検証時は注記として扱う）
    id: OrderId;
    statusLabel: string;
  }

  // UI コンポーネント（要件から設計するパーツ）
  @ui.component
  ambient loadingView: ui.Semantic;
  @ui.component
  ambient errorView: ui.Semantic;
  @ui.component
  ambient emptyNotice: ui.Semantic;
  @ui.component
  ambient orderList: ui.Semantic;

  // 状態は責務ごとに分離する
  state loading: single<ui.Loading>;
  state items: list<OrderCard>;

  read fn currentLoading(): ui.Loading reads loading;
  read fn currentItems(): OrderCard[] reads items;
  effect fn setItems(next: OrderCard[]): effects items.put;

  // 表示出し分け（render*(): ui.Simulate / ui.Simulate?）
  fn renderScreen(): ui.Simulate {
    val st = currentLoading();
    return match (st by ui.LoadingState) {
      Pending   => ui.render(loadingView);
      Error     => ui.render(errorView);
      Completed => renderLoaded();
    }
  }

  fn renderLoaded(): ui.Simulate {
    val cards = currentItems();
    return match (cards by list) {
      Empty    => ui.render(emptyNotice);
      HasItems => ui.renderWith(orderList, cards);
    }
  }

  @ui.onLoad
  @ui.async(loading)
  @ui.simulate(renderScreen)
  export fn loadOrders() {
    val fetched = api.listOrders();
    setItems(fetched);
  }
}
```

### 2-8. Hozo 例外設計表（ユースケース軸 / 例外軸）

正常系の配線と境界設定が終わった最終工程で、到達する全例外を 2 軸で点検して `.hozo` へ落とす。

1. **ユースケース軸（個別対処）**: 特定のユースケース内でのみ回復・補償したい例外は、該当 `fn` 内に `try` / `catch (e by ExceptionGroup)` を書く。対処方針の理由は doc コメント（`@throws` や捕捉 `fn` の説明）に残す。
2. **例外軸（境界での一括対処）**: 複数の境界 `fn`（入口 `export fn` や外部呼び出し境界）に共通する対処（リトライ・監査・HTTP ステータス変換・エラーフォールバック等）は、`decorator fn` や `@http.status` / `@http.badRequest` / `@cli.exitCode` として宣言し、対象の境界 `fn` へ一括付与する。
3. **例外のグルーピング**: 複数例外を同じ方針で束ねたいときは `classify Retryable of any exception { ... }` や集合 `union` を使う。

### 2-9. ADR・規範仕様の構造化

```hozo
namespace myApp.decisions {
  export classify Decision000 of never {
    /**
     * 注文のキャンセルは行を削除せず Expired 状態へ遷移させる。
     *
     * @adr.context 顧客からの問い合わせ対応と監査のため、失効した注文履歴の追跡が必要である。
     * @adr.consequence orders テーブルの行数は増え続けるため、一覧クエリで状態フィルタが必要になる。
     * @adr.alternative 論理削除フラグを追加する: 他の業務状態と直交せず不正な組み合わせが生じるため不採用。
     */
    @adr.accepted
    DECISION_001;
  }
}
```
