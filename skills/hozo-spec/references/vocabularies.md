# 標準語彙・独自語彙設計リファレンス

## 目次
- [1. 設計・ドキュメント語彙（プラグイン `design`）](#1-設計ドキュメント語彙プラグイン-design)
- [2. 境界・永続化・検証語彙](#2-境界永続化検証語彙)
- [3. UI・ブラウザ・ファイル・多言語語彙](#3-uiブラウザファイル多言語語彙)
- [4. プロジェクト独自の語彙を作る原則](#4-プロジェクト独自の語彙を作る原則)

語彙を使うには `hozo.toml` の `[hozo].vocabularies` へ列挙するか、その語彙を `requires` するトランスパイラを `[[emit]].transpilers` に並べる。

---

## 1. 設計・ドキュメント語彙（プラグイン `design`）

いずれも `@hint` デコレータ（解釈トランスパイラなしでも警告にならない）。

### `prd`（要求・アクター・ユースケース・業務フロー）

| デコレータ | 対象 | 役割 |
|---|---|---|
| `@prd.satisfies(...reqs)` | `op`, `model`, `state`, `effect`, `read`, `exception`, `scalar`, `field`, `union`, `classify`, `decorator`, `case` | 宣言・項目が満たす要求（`classify ... of never` のケース）への紐づけ |
| `@prd.retired(...replacedBy)` | `case of never` | 廃止した要求ケース（ケースを消さず番号を再利用しない） |
| `@prd.actor.human` / `bot` / `ai` | `case of never` | アクター種別（人・機械/外部通知/タイマー・AI エージェント） |
| `@prd.usecase.of(...actors)` | `op` | ユースケース（アクターの 1 操作） |
| `@prd.business.flow` | `op` | 業務フロー（`@prd.usecase.of` の付いた op のみを順に呼ぶ `export fn`、別名前空間に置く） |

### `adr`（アーキテクチャ決定記録）

対象は `classify Decision... of never` のケース。

- **状態（各ケースにちょうど 1 つ）**: `@adr.proposed` / `@adr.accepted` / `@adr.rejected` / `@adr.deprecated` / `@adr.superseded(...decisions)`
- **関係**: `@adr.amends(...decisions)`（決定ケース側）、`@adr.decided(...decisions)`（設計宣言側）
- **コメント内タグ（`/** ... */`）**:
  - 本文: 現在の決まりを現在形で書く
  - `@adr.context <文章>`: 決める必要が生じた背景と理由
  - `@adr.consequence <文章>`: 決定によって生じる影響・受け入れる制約
  - `@adr.alternative <文章>`: 採らなかった案と採らない理由（`@repeatable`）

### `spec`（規範仕様・推奨指針・ロードマップの構造化）

- **分類種別（`classify ... of never` に 1 つ）**: `@spec.contract` / `@spec.guideline` / `@spec.roadmap`
- **関係**: `@spec.follows(...specs)`（仕様・契約へ従う宣言やケースに付与）
- **コメント内タグ（`/** ... */`）**: `@spec.rule`（`@repeatable`）、`@spec.rationale`、`@spec.scope`、`@spec.example`（`@repeatable`）

---

## 2. 境界・永続化・検証語彙

### `valid`（バリデーション制約）

対象は `scalar` と `model` フィールド。`model` や `scalar` に付くと再帰的に検証対象になる。

| デコレータ | 対象型 | 意味（違反名） |
|---|---|---|
| `@valid.min(v)` / `@valid.max(v)` | `int` / `float` | 下限 / 上限（`min` / `max`） |
| `@valid.length(min?, max?)` | `string` または `T[]` フィールド | 文字列なら文字数（`length`）、配列フィールドなら要素数（`count`）。配列要素に掛けるときは要素の `scalar` に付ける |
| `@valid.pattern(regex)` | `string` | RE2 正規表現に部分一致（全体一致は `^...$` を明記、`pattern`） |
| `@valid.format(name)` | `string` | `"email"` / `"uri"` / `"uuid"` / `"date-time"` の 4 種のみ（`format`） |

### `http`（HTTP API 境界）

- **入口（`@entry`, `outer throws http.ServerError, http.NetworkError`）**: `@http.get(path)`, `@http.post(path)`
- **例外マッピング**: `@http.status(code)`, `@http.badRequest(code, message)`（`{引数名}` で展開）
- **入力 `model` フィールドの読み取り元**:
  - 項目単位: `@http.header(name?)`, `@http.query(name?)`, `@http.body(name?)`（`name` 省略時はフィールド名）
  - 全体単位（`model` フィールド専用）: `@http.headerObj`, `@http.queryObj`, `@http.bodyObj`
- **欠落時の扱い（項目単位フィールドのみ、`T?` には不可）**:
  - `@http.required`（欠落で 400 `http.BadRequest`）
  - `@http.default(value)`（欠落時にリテラル既定値を補う）
  - どちらもなければ零値（`T?` は `none`）
- **その他**: `@http.retry(times)`
- **応答契約**: 値あり→200 JSON、void / `none`→204、例外→`{"error": "<FQN>", "value": {...}}`

### `db`（永続化・テーブル・クエリ・トランザクション）

- **テーブル**: `@db.table`（`state s: list<Model>;` に付与）
- **列のしまい方（保存先に出す表 `model` の全フィールドにちょうど 1 つ明示）**:
  `@db.text`, `@db.int`, `@db.float`, `@db.bool`, `@db.datetime`, `@db.date`, `@db.time`, `@db.json`
- **キー・制約**: `@db.key`, `@db.unique`, `@db.ref(TargetModel)`
- **`read fn` のクエリ生成**: `@db.find`（1 行に決まる条件が必要）, `@db.list`, `@db.where(column, value)`（`@repeatable`）, `@db.latest(column)`
  - 対象テーブルは `reads <state>`、比較列は引数名から自動対応するため表名や列名を重複指定しない。
  - 不等号・件数制限・複数列ソートなど語彙で表せないクエリは `@db.*` を付けず実装側で書く。
- **`effect fn` の書き込み生成**: `@db.insert`（`post`）, `@db.update`（`put`）, `@db.delete`（`delete`）, `@db.conflict(Exception)`（一意制約違反時に指定の引数なし例外へ変換）
- **トランザクション**: `@db.transaction`（`op` に付与。シームとして前後を包む）

### `cli`（コマンドライン境界）

- **入口（`@entry`）**: `@cli.command(name)`（`export fn` に付与）
- **入力 `model` フィールド**:
  - `@cli.arg(position)`（1 始まりの位置引数。`T[]` は残りすべて）
  - `@cli.flag(name?)`（`--name`、`boolean` は値なしフラグ可）
  - `@cli.env(name?)`（環境変数。`flag`/`arg` と併用時はフォールバック）
  - `@cli.required` / `@cli.default(value)`（`http` と同じく型から推論せず明示）
- **終了コード**: `@cli.exitCode(code)`（`exception` に付与。未指定は 70、引数誤り・`@valid.*` 違反は 64）

---

## 3. UI・ブラウザ・ファイル・多言語語彙

### `ui`（プラットフォーム非依存 UI 設計・描画テストハーネス）

見た目やレイアウトは Hozo の外に置き、「状態・ユーザー操作・描画結果テストハーネス」を記述する。

- **型**: `ui.Semantic`（`ambient scalar`）、`ui.Simulate`（`ambient scalar`）、`ui.Loading` + `ui.LoadingState`（`Pending` / `Completed` / `Error` の 3 段階）
- **コンポーネント定義**: `@ui.component(uses?: Semantic[])`（`for ambient`）: 要件から設計する UI パーツを `export ambient` や画面ローカル `ambient` へ宣言する
- **入口（`@entry`）**: `@ui.onLoad`, `@ui.onClick(target)`, `@ui.onSubmit(target)`, `@ui.onInput(target)`, `@ui.onChange(target)`
- **1 デコレータ 1 責務**:
  - `@ui.async(loading)`: 実行前後で `ui.Loading` 状態を `Pending` → `Completed` / `Error` へ反映（例外は捕捉せず素通り）
  - `@ui.effectAfter(...targets)`: 正常終了後のみ実行する効果
  - `@ui.simulate(view)`（`@repeatable`）: 操作前・進行中・操作後に検証する描画シミュレーション関数（`@ui.onLoad` に並べることでページ構成を表現）
  - `@ui.at(target)`（`for field, model`）: View Model フィールドと `ui.Semantic` 要素の紐づけ。model に付ければ、その値を映す入れ物の要素（一覧の行など）
  - `@ui.locateIn(target)`（`for param`）: 操作の対象を、その引数の値を映した `target` の要素の中に絞る
- **描画シミュレーション関数**: `ui.render(target)`, `ui.renderWith(target, value)`（非表示は `ui.Simulate?` の `none` で表し、読み込み中・エラー表現はプロダクト側の `@ui.component` として設計する）

### `browser`（ブラウザの場所・保存・ページ）

- **保存**（`for state`）: `@browser.localStorage`, `@browser.sessionStorage`, `@browser.cookie`
- **場所とページ**: 場所の状態は利用者が宣言する（`@browser.location state location: single<browser.Location>;`）。ページはその分類のケースに `@browser.page(pattern)` を付ける（`classify Page of location { @browser.page("/product/:sku") Product; NotFound; }`。`@browser.page` のないケースは、どのパターンにも合わない URL）。遷移は場所の状態への効果
- **入口**: `@browser.onOpen(page)`（引数は、フィールドに `@browser.path` / `@browser.query` を付けた model 一つか、なし）、`@browser.onBeforeLeave(page)`
- **ページの所属**: 操作の入口に `@browser.at(...places)`（ページかレイアウトのケース）。レイアウトは `classify Layout of never` のケースに `@browser.layout(...pages)`（pages なしは、ほかのレイアウトが囲まないページ）
- `browser.origin`（`ambient`）、型 `browser.Location`・`browser.Query`

### `html`（描画した要素。プラグイン `browser` が配り、語彙 `ui` も読む）

- **要素の型**: `html.Element`（`ui.Semantic` を継ぐ `ambient scalar`）と、DOM のインターフェースに揃えた `html.ButtonElement`・`html.InputElement`・`html.DialogElement` など。画面の要素は `ambient` で宣言する
- **見分け方**（`for ambient`、`@repeatable`）: `@html.byRole(role, { name?, level?, lang? })`, `@html.byLabelText(text, { exact?, lang? })`、`byPlaceholderText`・`byText`・`byAltText`・`byTitle` も同じ形。`@html.within(container)` で探す範囲を絞る。`byTestId`・`bySelector`・`byXPath` は `@deprecated`（warning `DEC_REQ30`）
- **要素と状態**（`for state`）: `@html.valueOf(control)`（入力欄の値）、`@html.openOf(dialog)`（ダイアログが開いているか）、`@html.i18n`（画面の言語）
- 操作の入口は `@ui.onClick` などで書く（`html` は入口を持たない）

### `fs`（ファイル境界注記・`@hint`）

- `@fs.file(path, format?)`, `@fs.files(paths, format?, merged?)`, `@fs.globs(patterns, format?, merged?)`（`for state`）
- パスはプロジェクトルートからの相対パスのみ（先頭 `/` や `..` は不可）。`fs.Format`: `Text` / `Binary` / `Json` / `Csv` / `Toml` / `Yaml`。

### `l10n`（多言語ラベル注記・`@hint`）

- `@l10n.label(lang, text)`（`@repeatable`, `for ambient`）: BCP 47 言語タグ（`"en"`, `"ja"` 等）で表示ラベルを定義。

### `lean`（Lean の定理との紐づけ・`@hint`）

- `@lean.designProof(...theorems)`（`for classify, case of never`）: 分類か要件を証明した Lean の定理の名前。設計の証明で、実装の正しさは示さない。

---

## 4. プロジェクト独自の語彙を作る原則

既存の語彙名前空間（`prd`, `db`, `http` 等）にはユーザー側から宣言を足せない。独自語彙は自分の名前空間に置く。

```hozo
namespace outside {
  /** 外部システムの op が相手側の状態に起こす効果を仕様上へ運ぶ */
  @hint
  export decorator fn does(...targets: any effect): effects targets;
}
```

独自語彙・プラグイン設計の 2 原則:
1. **出力を推論しない**: デコレータは前後に処理を包むだけで関数の中身を変えず、型から暗黙の振る舞いを推測しない。
2. **注記のみなら `@hint` を付ける**: どのトランスパイラも解釈しない設計注記デコレータには `@hint` を付けて不要な未解釈警告を防ぐ。
