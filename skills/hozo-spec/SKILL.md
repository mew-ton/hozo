---
name: hozo-spec
description: >-
  Hozo 仕様言語（.hozo / hozo.toml）の記述方法、ベストプラクティス、バッドパターン、および設計手法・IDE 作図に対応する記法のガイド。
  .hozo ファイルや hozo.toml の新規作成・編集・レビュー、要件・ユースケース・業務フロー・イベントストーミング・状態遷移表・DMN・ER 図・C4・IFML・例外設計表・ADR を Hozo 仕様へ写すとき、または Hozo のコンパイル・検査エラーを直すときに使用する。
---

# Hozo 仕様記述スキル（hozo-spec）

Hozo は、処理の中身を書かず **部品と部品が噛み合う境界の形だけ** を記述する仕様言語である。
仕様（`.hozo`）を単一の正（SSOT）とし、静的検査・レビュー用の図・コードのスケルトン・テストハーネスを同じ仕様から導く。

## 1. まず押さえる基本モデル

### ソフトウェアの骨格を 4 要素で表す

| 要素 | 構文 | 表すこと |
|---|---|---|
| **関数** | `fn` | 何を受け取り何を返すかという境界。本体なしは葉、本体ありは配線 |
| **配線** | `{ val / match / disjoint / for / try-catch / return }` | 呼び出し順・分岐・並行・繰り返し・例外捕捉の骨格 |
| **状態の読み書き** | `state` / `read fn` / `effect fn` | 名前空間が所有する状態と、末端での読み取り・変更・行の状態遷移 |
| **例外の伝播** | `exception` / `throws` / `try-catch` | どこで例外が起き、どう伝播し、境界でどう応答するか |

### 関数の書き方の選び方（ハーネスレベルで決める）

仕様に書く粒度は一律に強制しない。守りたい強さに応じて選ぶ。

| 書き方 | 構文例 | いつ使うか |
|---|---|---|
| **葉の `fn`** | `fn hash(raw: string): Hash throws Invalid;` | 状態に触れない計算・変換・外部 I/O の末端（実装は人や AI が書く） |
| **`calls` 付き `fn`** | `fn sync(id: Id): calls store.save, mailer.send;` | 依存境界だけ型で縛り、制御細部は実装に任せたいとき（移行期の仮置きや最終形） |
| **配線 `fn`** | `export fn place(in: In): Order { ... }` | 呼び出し順序・分岐・並行・例外と効果の前後関係まで仕様で保証したいとき |
| **`read fn` / `effect fn`** | `read fn byId(id: Id): Order? reads orders;` | 同じ名前空間が所有する `state` の読み取り・書き込み（外部には `export fn` 経由で公開） |
| **`@extern` `fn`** | `@extern("legacy") export fn run();` | 言語ベースに口や枠を出させず、既存実装・外部境界として仕様上だけ扱うとき |

## 2. 作業の進め方

1. **モデルと境界を先に置く**: `hozo.toml` に `[[emit]]` がなくても（モデルが先）`hozoc build --no-emit` で仕様全体を検査できる。
2. **必要なリファレンスだけ読む**（段階的開示）:
   - 文法・型・宣言・`hozo.toml` → [syntax-and-types.md](./references/syntax-and-types.md)
   - 配線・絞り込み・行の状態遷移・例外/効果の計算・デコレータ本体 → [wiring-and-exceptions.md](./references/wiring-and-exceptions.md)
   - ベストプラクティスとバッドパターン（Good / Bad 対比・廃止記法トラップ） → [best-and-bad-patterns.md](./references/best-and-bad-patterns.md)
   - 標準語彙（`prd`・`adr`・`spec`・`http`・`db`・`valid`・`cli`・`ui`・`browser`・`fs`・`l10n`）と独自語彙設計 → [vocabularies.md](./references/vocabularies.md)
   - 設計手法・IDE 作図（全 14 手法＋レビュー図）と `.hozo` 記法の対応 → [diagram-notations.md](./references/diagram-notations.md)
3. **書いたら必ず検査する**: 推測で終わらせず、`hozoc` でエラー・警告を確認する。

## 3. 最初に守るべき 7 原則（ベストプラクティス要点）

1. **配線は短く平たく保つ**: 言葉で説明できる数動作に抑え、`match` を入れ子にしない。複数条件は 1 つの `classify` にまとめ、別事柄の分岐は内部 `fn` へ切り出す。
2. **値有無より意味のある分類に名前を付ける**: `by nullable` / `by list` の多用を避け、`classify Registration of findUser` のように業務状態として命名する。想定外は握りつぶさず `ClassificationError` で顕在化させる。
3. **配線関数に `throws` / `reads` / `effects` を重複記載しない**: 本体の呼び出しから検査器が自動計算する。書くのは関係指定（`prevents effects` 等）など補足が必要なときだけにする。
4. **状態は所有名前空間に閉じ、公開口は業務操作にする**: `read fn` / `effect fn` は同一名前空間専用。`export fn` は薄い CRUD ラッパーの羅列ではなく業務操作として設計する。
5. **行のライフサイクルは行の遷移で書く**: 状態遷移する行は `T on C.Before` と `effects s.put as C.After` で表現する。履歴が必要なら `delete` せず分類ケース（`Expired`・`Archived` 等）で持つ。
6. **デコレータは値を変換せず、トランザクション内に外部呼び出しを入れない**: 変換は配線の `fn` で明示し、`@db.transaction` の中から外部システム（HTTP / メール等）を呼ばない。
7. **出力を推論させない**: `?` や型から DB 列型・HTTP 必須・既定値を推測させない。`@db.text`・`@http.required`・`@http.default(...)`・`@cli.required` などを明示する。

## 4. よくあるバッドパターン早見表（避けるべき書き方）

| やってはいけないこと | 正しい書き方 |
|---|---|
| `op f()` / `read r()` / `effect e()` / `const x = ...` | `fn f()` / `read fn r()` / `effect fn e()` / `val x = ...` |
| `model M { x: int = 1; }`（型への既定値） | 境界の入力モデルに `@http.default(1)` / `@cli.default(1)` を付ける |
| `model A is B omit f` / `Record<string, T>` | `model A extends B { override f: never; }` / `model Map { [k: string]: T; }` |
| `match x by C { A \| B => ...; default => ...; }` | `match (x by C) { A, B => ...; else => ...; }` |
| 配線で `x = expr` を既存の初期化済み `val` へ再代入 | `val` は不変。分岐・並行で後から確定する値だけ空 `val x;` を使う |
| `fn leaf(): reads s;`（葉に `reads` / `effects`） | 状態アクセスは `read fn` / `effect fn` として宣言する |
| `T?` のまま `unknown` へ渡す / `string` を `scalar Email` へ直接渡す | `match` で非 null に絞る / 変換用の葉 `fn` を通す |
| `model` フィールドや `state` に `ambient scalar` を入れる | `ambient scalar` は関数引数・戻り値での受け渡し専用 |

詳細は [best-and-bad-patterns.md](./references/best-and-bad-patterns.md) を参照する。

## 5. 検証コマンド

プロジェクトルート（`hozo.toml` のあるディレクトリ、または設定なしでも可）で検査する。

```bash
# 仕様・設定・語彙の静的検査のみ（コード生成しない）
hozoc build --no-emit

# 現行 Go 版コンパイラで検査する場合（hozo リポジトリ内）
(cd main && go run ./cmd/hozoc-old build --no-emit)

# 仕様からコードとテスト枠を生成する場合
hozoc build
```

エラーが出た場合はメッセージをそのまま読み、仕様と設計意図のどちらが誤っているかを確認して修正する（警告を無視したり、型や分類を緩めて隠したりしない）。
