# Web IDE 業務フロー: フェーズ別 `.hozo` ゴールデンフィクスチャ

`web/ide/spec/`（Web IDE 自身の仕様）とは分離し、`web/ide/spec/flows/` で定義した 3 系統の設計業務フロー（`WEBIDE_ADR22`）を通過した各フェーズの期待状態（ゴールデン `.hozo` プロジェクト列）を配置します。期待結果の検証はテスト実装側の規約（`DESIGN_ADR35`）に従います。

## 構成

### 1. 新規プロダクト設計（`new-product/order-app/`）
`tests/samples/order-app` の縦切り（注文・支払い・通知・HTTP 入口・ブラウザ画面）を題材に、`Phase` 遷移を 5 スナップショットで表します。

| ディレクトリ | 対応 `Phase` | 主な変化 |
|---|---|---|
| `phase1-concept/` | `ConceptDefined` | 要求・アクター・初期 ADR・空ユースケース・業務フロー（段 1） |
| `phase2a-structure/` | `StructureModeled` | C4 境界・共有値型（`@valid.*`）・エンティティ（`@db.table` / `@db.key`）・例外・契約付き葉 op（段 2） |
| `phase2b-rules-ui/` | `Modeled` | 状態遷移表（`Standing` ＋ 行遷移 `effect`）・DMN 意味的分類・IFML UI 状態と画面遷移（段 2〜3） |
| `phase3-wired/` | `Wired` | 正常系配線・外部境界（`@http.post`）・DB 語彙（`@db.find` / `@db.insert` / `@db.transaction`）完了。`outer throws` とドメイン例外が未対処のまま入口まで到達（段 3〜4） |
| `phase4-exceptions/` | `ExceptionHandled` | Hozo 例外設計表（`WEBIDE_ADR21`）により境界デコレータ（`@failsAs` / `@bestEffort` / `@recover` / `@unavailableOnFailure`）・`try-catch`（`PrepayFailure`）・対処方針 doc コメントを適用し未対処例外を解消（段 4） |

### 2. 既存システム取り込み・改善（`legacy-import/order-app/`）

| ディレクトリ | 対応 `Phase` | 主な変化 |
|---|---|---|
| `step1-imported/` | `Imported` | 単一名前空間のモノリス下書き（`@http.*` 入口から `effect fn` 直結のロバストネス違反・同一名前空間内の自己 `@http.*` 呼び出し・仮分岐・手書き集中） |
| `step2-analyzed/` | `Analyzed` | 目標 C4 境界と課題箇所（境界分割・制御層分離・分類昇格対象）を可視化 |
| `step3-restructured/` | `Restructured` | 3 境界分割・制御層分離（ロバストネス違反・自己 API 呼び出し解消）・意味的分類への昇格・境界デコレータと ADR 記録を完了 |

### 3. 継続運用・変更（`maintenance/order-app/`）

| ディレクトリ | 対応 `Phase` | 主な変化 |
|---|---|---|
| `step1-stable/` | `Stable` | 合意済みの現行仕様（UI 入口で未対処例外 0 件） |
| `step2-changed/` | `Changed` | クーポン適用変更を採択し、新規例外 `coupon.CouponExpired` が UI 入口に未対処で到達 |
| `step3-exception-checked/` | `ExceptionChecked` | 例外設計表の再点検で `@recover(coupon.CouponExpired, ...)` と doc コメントを追加し未対処例外 0 件へ復帰 |

## 検証方法

```bash
(cd tests && go test . -run TestWebIDEFlowSnapshots -count=1 -v)
```
