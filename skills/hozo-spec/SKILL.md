---
name: hozo-spec
description: >-
  Hozo 仕様ファイル（.hozo / hozo.toml）を現行構文・ベストプラクティス・作図記法に沿って記述・編集・レビュー・修正する。
  .hozo や hozo.toml の作成・変更・レビュー、hozoc の診断エラー修正、または設計図（ユースケース図・業務フロー・イベントストーミング・状態遷移表・DMN・ER 図・C4・IFML・例外設計表・ADR・要求）を .hozo へ写すときに使用する（Hozo プロジェクトでドメイン設計や仕様モデリングを依頼されたときも含む）。
  .hozo 仕様を扱わない Go/Rust コンパイラ本体の実装のみの作業では使用しない。
---

# Hozo 仕様記述スキル

## 作業フロー（検証ループ）

1. 目的に応じて下の誘導表から **必要なリファレンスだけ** 読む。
2. `.hozo` / `hozo.toml` を書く（設計段階は `[[emit]]` なし・`hozo.toml` なしでも検査可能）。
3. 静的検査を実行し、エラーが 0 件になるまで修正して再実行する:
   - 通常: `hozoc build --no-emit`
   - `hozo` リポジトリ内: `cargo run --locked -p hozoc -- build --no-emit`（各プロジェクトのディレクトリで）

## 必要なときに読むリファレンス（1 階層・オンデマンド）

| 作業・状況 | 読むファイル |
|---|---|
| 宣言構文・型（`model`/`scalar`/`union`/`classify`/`state`/`decorator`/`bind`）・`hozo.toml` を確認したいとき | [syntax-and-types.md](./references/syntax-and-types.md) |
| 配線（`val`/`match`/`disjoint`/`for`/`try-catch`）・絞り込み・行の状態遷移・例外/効果の計算・本体あり `decorator fn` を書くとき | [wiring-and-exceptions.md](./references/wiring-and-exceptions.md) |
| 仕様レビュー・リファクタリング・設計の迷い（葉 / `calls` / 配線の選び方・アンチパターン・廃止記法の置換）のとき | [best-and-bad-patterns.md](./references/best-and-bad-patterns.md) |
| 名付け（`match` 用 `classify`・ケース・`fn`/`read`/`effect`・`state`・`exception`・多言語衝突回避）を決めるとき | [naming.md](./references/naming.md) |
| 標準語彙（`prd`/`adr`/`spec`/`valid`/`http`/`db`/`cli`/`ui`/`browser`/`fs`/`l10n`）または独自語彙を使うとき | [vocabularies.md](./references/vocabularies.md) |
| 要件・ユースケース・業務フロー・状態遷移表・DMN・ER・C4・IFML・例外設計表・ADR 等の作図から `.hozo` へ写すとき | [diagram-notations.md](./references/diagram-notations.md) |

## 先に押さえる Hozo 固有の罠（Gotchas）

LLM が他言語や旧ドラフトの癖で誤記しやすい点だけ列挙する。

- **現行キーワード**: `fn` / `read fn` / `effect fn` / `val` を使う（`op` / `read` / `effect` / `const` / `let` は不可）。コア型は `datetime`・`duration`・`boolean`・`string`（`Time` / `Duration` / `bool` は不可）。
- **節と区切り**: 戻り値・節の前は `:` 必須（戻り値なしは `fn f(): throws E;`）。節の列挙や `for` 対象はカンマ `,` 区切り（`|` は不可）。
- **関数の責務境界**: 葉 `fn` に `reads` / `effects` は書けない（`read fn` / `effect fn` で宣言）。配線 `fn` に `throws` / `reads` / `effects` を重複記載しない（自動計算される）。
- **型と互換性**: 型に既定値は書けない（`@http.default` / `@cli.default` 等で境界へ明示）。型位置の `A | B` は不可（名前付き `union` を使う）。核型から `scalar` への暗黙変換はなく、`ambient scalar` は `model` フィールドや `state` に置けない。
- **配線と `match`**: 引数に呼び出しを入れ子にしない（A 正規形、`val` で受ける）。`match (x by C)` は括弧必須、複数ケースは `A, B =>`、空処理は `none`（`{}` はレコードリテラル扱い）。`for` / `disjoint` / `try` / `catch` 内に `return` は書けない。
- **名付け**: `classify` 名は `match (x by 観点)` で読める抽象名詞（`Is*`・動詞不可）、ケース名は状態・事実（`True`/`False`・動作名不可）。同一スコープ内で大小文字・`_` だけが異なる識別子は検査エラー。
- **出力を推論させない**: 型や `?` から DB 列型・HTTP/CLI 必須や既定値を推測させず、`@db.text`・`@http.required`・`@cli.default(...)` 等を明示する。
- **トランザクションと値変換**: `@db.transaction` 内から外部システムを呼ばない。値変換はデコレータではなく配線の `fn` で呼ぶ。
