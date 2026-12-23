# Hozo ブランディング・ビジュアルシステム

AI 駆動で Hozo の UI・図面・ドキュメントを設計する際に参照するビジュアル資産とトークンの置き場です。

## 1. 上位の大原則（必ず先に確認）

デザイン判断の最終的な軸となる **5 条の大原則（思想）** の正本は [`spec/branding.hozo`](../spec/branding.hozo)（`hozo.brand.DesignPrinciple`、決定 `REPO_ADR182`）にあります。

このディレクトリ（`brand/`）は、その大原則に従う下位の **ビジュアルシステム（暫定アイコン・カラー・トークン）** の独立プロジェクト（`brand/hozo.toml`）です。[`spec/brand.hozo`](spec/brand.hozo) から語彙 `fs`（`@fs.file` / `@fs.globs`）で実体ファイルを参照しており、値やアセットの二重管理を行いません。UI を設計・実装するときは、まず `spec/branding.hozo` の 5 条に照らして構造や体験の是非を判断し、そのうえで以下のビジュアル資産を適用します。

## 2. 世界観と暫定アイコン

- **世界観**: 精密な木組み × 建築製図（Precision Joinery × Architectural Drafting）
- **暫定シンボルマーク**: 蟻枘（ありほぞ）の凸パーツ 1 つだけを立体（等角投影）の純粋なアウトラインで描いた建築製図スタイル（外郭 `3.1` / 内側稜線 `1.8`、塗りなし透過）。

| ファイル | 用途 |
|---|---|
| [`assets/hozo-mark.svg`](assets/hozo-mark.svg) | 標準マーク（ライト背景・墨藍 `#1E2A38`） |
| [`assets/hozo-mark-dark.svg`](assets/hozo-mark-dark.svg) | ダーク背景用（生成り白 `#F0ECE2`） |
| [`assets/hozo-mark-current.svg`](assets/hozo-mark-current.svg) | CSS の `currentColor` を継承する UI 組み込み用 |
| [`assets/hozo-mark-16.svg`](assets/hozo-mark-16.svg) | 16px ファビコン用（線幅を `3.6 / 2.4` に光学補正） |
| [`assets/hozo-tile.svg`](assets/hozo-tile.svg) | アプリアイコン・GitHub タイル用（墨藍背景＋生成り線） |

## 3. カラーシステムとトークン（W3C DTCG 2025.10 準拠）

トークン正本は **W3C DTCG（Design Tokens Community Group）2025.10**（Format / Color / Resolver Module）に準拠し、Web 向け CSS カスタムプロパティは [`tokens.css`](tokens.css) に置いています。既定はライト（製図和紙）優先とし、ダーク（墨盤）も同等のコントラストで両立します。

| ファイル | 役割（DTCG 2025.10） |
|---|---|
| [`tokens/hozo.resolver.json`](tokens/hozo.resolver.json) | Resolver Module 2025.10（`theme` modifier: `light` 既定 / `dark`） |
| [`tokens/base.tokens.json`](tokens/base.tokens.json) | Format Module 2025.10（線幅 `dimension`・線種 `strokeStyle`・書体 `fontFamily`・マーク寸法 `number`・`$extensions`） |
| [`tokens/light.tokens.json`](tokens/light.tokens.json) | Color Module 2025.10（ライトテーマ：製図和紙・`srgb`） |
| [`tokens/dark.tokens.json`](tokens/dark.tokens.json) | Color Module 2025.10（ダークテーマ：墨盤・`srgb`） |
| [`tokens.css`](tokens.css) | ブラウザ・Web UI から直接読み込む CSS カスタムプロパティ |

- **紙面と墨（構造の主体）**: 製図和紙 `--hozo-canvas`（`#F6F4EE`）・墨藍 `--hozo-ink`（`#1E2A38`）
- **ブランド主軸（印・選択・主要操作）**: 檜・真鍮 `--hozo-accent`（`#A67238` / ダーク `#D49E62`）
- **責務の分離（下描きと墨入れの具現化例）**: 確定した設計は実線・墨藍、AI の未承認提案（`Proposal`）は破線・藍紫 `--hozo-proposal`（`#5E509E`）のように視覚的に明確に区別する
- **診断エラー専用**: 朱赤 `--hozo-error`（`#C0392B`）は診断エラー・契約違反・未処理例外に限定し、ブランド装飾に使わない
- **ハーネスレベル**: `--hozo-harness-4`〜`0` を用い、色だけに頼らず必ずレベルの数字（`4`〜`0`）を併記する

## 4. AI が UI を設計するときの確認ポイント

UI 案・プロトタイプ・画面設計を作るときは、以下を自己点検します。

1. **自由な製図紙になっているか**: 構造的レイアウト（固定サイドバーの多段化・フォーム中心の画面・窮屈なカード列）を安易に持ち込んでいないか（`FreeformDrafting`）。
2. **意味のない飾りがないか**: 画面上の記述・線・色が設計（`.hozo`）の意味に根ざしているか。グラデーションや過度な影など無関係な装飾を置いていないか（`EveryMarkIsDesign`・`QuietJoineryAndDrafting`）。
3. **人と AI の責務境界が見えるか**: AI が共に描いた未確定の案と、人が責任を持って確定した設計が一目で区別できるか（`SharedDraftingSplitResponsibility`）。
4. **釘を打っていないか**: 特定の言語・フレームワーク・製品・既存エディタ固有の記号やレイアウトへ寄せていないか（`NoNails`）。
