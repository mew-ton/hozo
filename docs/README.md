# 設計文書

Hozo の言語仕様と実装の設計入口です。

- **仕様の正本**: 「読む順」に並ぶ各文書・`.hozo` 仕様
- **決定（ADR）**: 持ち主ごとの `spec/decisions/`（運用規則・番号・参照方法は `spec/decisions/README.md`、決定 REPO_ADR127）。例: `決定 DESIGN_ADR20` は `plugins/design/spec/decisions/` のケース `DESIGN_ADR20` を指す
- **未決事項**: GitHub Issues（決定 REPO_ADR131）
- **作業手順**: リポジトリ直下の `CLAUDE.md`

## 文書の置き場

文書と仕様は、それを決める持ち主のディレクトリに置きます（決定 REPO_ADR124）。参照はリポジトリルートからのパスで書き（例: `main/docs/check.md`「状態の形」）、同一ディレクトリ内はファイル名のみで参照できます。

| 置き場 | 置く文書・仕様 |
|---|---|
| `main/docs/` | 言語仕様（構文・名前解決・型・検査・語彙読み込み）と、現行 Go 版本体 `hozoc-old` の振る舞い（設定・診断・コマンド・LSP） |
| `cli/spec/`、`apps/<ツール>/spec/` | 作り直し中の Rust 版 `hozoc`（`cli`・`common`・`config`・`analyzer`）の仕様（`*.hozo`）と決定（`decisions/`） |
| `plugins/language/docs/` | 本体とプラグイン間の約束（IR・プロトコル）、プラグインの要件と設計原則（`requirements.md`） |
| `plugins/<名前>/spec/` | 各プラグインの語彙・要求・仕様（`*.hozo`）と決定（`decisions/`） |
| `editors/vscode/docs/` | VS Code 拡張の文書 |
| `web/ide/spec/` | Web IDE フロントエンドの設計（`ide.hozo`）と決定（`decisions/`） |
| `docs/`（ここ） | 複数領域にまたがる横断文書（この入口・要件・リポジトリ構成・テスト） |

## 読む順

| 文書・仕様 | 決めること | 主な対応先 |
|---|---|---|
| [`requirements.md`](requirements.md) | 価値・要件・成果物・段階・自己展開・品質要件・検査規則の持ち主 | — |
| [`plugins/language/docs/requirements.md`](../plugins/language/docs/requirements.md) | プラグインの要件と設計原則（出力を推論しない・op の中身に立ち入らない） | プラグイン全般 |
| [`main/docs/grammar.md`](../main/docs/grammar.md) | 字句と構文（EBNF） | `main/internal/syntax` |
| [`plugins/language/docs/ir.md`](../plugins/language/docs/ir.md) | IR の原則・正規化・JSON・View・版（構造の正本は [`plugins/language/spec/ir.hozo`](../plugins/language/spec/ir.hozo)） | `plugins/language/go/ir`、`main/internal/sema` |
| [`main/docs/resolve.md`](../main/docs/resolve.md) | 名前の解決 | `main/internal/sema` |
| [`main/docs/types.md`](../main/docs/types.md) | 型互換・形の書き方・継承 model・インデックス model・絞り込み・式の型 | `main/internal/sema` |
| [`main/docs/check.md`](../main/docs/check.md) | 状態の形・分類・op 規則・例外/効果/状態/`bind` 計算と検査 | `main/internal/check` |
| [`main/docs/config.md`](../main/docs/config.md) | `hozo.toml`（単位・基底と相乗り・オプション・継ぎ目・型の置き場） | `main/internal/config`、`main/internal/project`、`main/internal/check` |
| [`main/docs/vocab.md`](../main/docs/vocab.md) | 語彙ファイルの読み込みと語彙プラグイン一覧（各語彙の宣言は `plugins/<名前>/spec/`） | `main/internal/vocab`、`plugins/` |
| [`plugins/language/docs/plugin-protocol.md`](../plugins/language/docs/plugin-protocol.md) | マニフェスト・探索・WASM 起動・JSON プロトコル・相乗り間の規約 | `main/internal/plugin`、`plugins/language/go/{plugin,sdk}` |
| [`plugins/language/spec/language.hozo`](../plugins/language/spec/language.hozo) | 生成コードの言語非依存な実行時契約（`language.contracts.Base`） | `plugins/go`、`plugins/rust` |
| [`plugins/go/spec/go.hozo`](../plugins/go/spec/go.hozo) | Go 基底 `go` の出力仕様と診断規則 | `plugins/go`、`plugins/go/golang`、`plugins/go/runtime` |
| [`plugins/rust/spec/rust.hozo`](../plugins/rust/spec/rust.hozo) | Rust 基底 `rust` の出力仕様と診断規則 | `plugins/rust`、`plugins/rust/{rustlang,rusttest,runtime}` |
| [`plugins/valid/spec/valid.hozo`](../plugins/valid/spec/valid.hozo) | 語彙 `valid` の宣言と言語非依存契約（検査規則は [`requirements.hozo`](../plugins/valid/spec/requirements.hozo)） | `plugins/valid`、`plugins/valid/validvocab` |
| [`plugins/go-valid/spec/go-valid.hozo`](../plugins/go-valid/spec/go-valid.hozo) | Go 検証相乗り `go-valid` の出力仕様と診断規則 | `plugins/go-valid`、`plugins/go-valid/govalid` |
| [`plugins/rust-valid/spec/rust-valid.hozo`](../plugins/rust-valid/spec/rust-valid.hozo) | Rust 検証相乗り `rust-valid` の出力仕様と診断規則 | `plugins/rust-valid`、`plugins/rust/runtime` |
| [`plugins/rust-design/spec/rust-design.hozo`](../plugins/rust-design/spec/rust-design.hozo) | Rust 設計テスト相乗り `rust-design` の出力仕様と診断規則 | `plugins/rust-design` |
| [`plugins/rust-cli/spec/rust-cli.hozo`](../plugins/rust-cli/spec/rust-cli.hozo) | Rust CLI 相乗り `rust-cli` の出力仕様と診断規則 | `plugins/rust-cli`、`plugins/rust/runtime` |
| [`plugins/db/spec/db.hozo`](../plugins/db/spec/db.hozo) | 語彙 `db` の宣言と保存契約（論理検査は [`requirements.hozo`](../plugins/db/spec/requirements.hozo)） | `plugins/db`、`plugins/db/dbvocab` |
| [`plugins/go-sqlite/spec/go-sqlite.hozo`](../plugins/go-sqlite/spec/go-sqlite.hozo) | SQLite 相乗り `go-sqlite` の出力仕様と診断規則 | `plugins/go-sqlite` |
| [`plugins/http/spec/http.hozo`](../plugins/http/spec/http.hozo) | 語彙 `http` の宣言と通信契約（検査規則は [`requirements.hozo`](../plugins/http/spec/requirements.hozo)） | `plugins/http`、`plugins/http/httpvocab` |
| [`plugins/go-http/spec/go-http.hozo`](../plugins/go-http/spec/go-http.hozo) | Go HTTP 相乗り `go-http` の出力仕様と診断規則 | `plugins/go-http` |
| [`plugins/cli/spec/cli.hozo`](../plugins/cli/spec/cli.hozo) | 語彙 `cli` の宣言と CLI 契約（検査規則は [`requirements.hozo`](../plugins/cli/spec/requirements.hozo)） | `plugins/cli`、`plugins/cli/clivocab` |
| [`plugins/go-cli/spec/go-cli.hozo`](../plugins/go-cli/spec/go-cli.hozo) | Go CLI 相乗り `go-cli` の出力仕様と診断規則 | `plugins/go-cli` |
| [`plugins/go-design/spec/go-design.hozo`](../plugins/go-design/spec/go-design.hozo) | Go 設計テスト相乗り `go-design` の出力仕様と診断規則 | `plugins/go-design` |
| [`main/docs/diagnostics.md`](../main/docs/diagnostics.md) | 診断の構造・表示・終了コード | `main/internal/diag` |
| [`main/docs/cli.md`](../main/docs/cli.md) | 現行 Go 版 `hozoc-old` の振る舞いと `main/spec/cli.hozo` | `main/spec/cli.hozo`、`main/internal/app`、`main/cmd/hozoc-old` |
| [`cli/spec/cli.hozo`](../cli/spec/cli.hozo)・[`apps/`](../apps/) | 作り直し中の Rust 版 `hozoc`（`cli`・`apps/common`・`apps/config`・`apps/analyzer`）の設計仕様 | `cli/`、`apps/*` |
| [`main/docs/lsp.md`](../main/docs/lsp.md) | 言語サーバーの機能一覧・前提条件（詳細要件は `main/spec/lsp.hozo`） | `main/internal/lsp` |
| [`packages.md`](packages.md) | ディレクトリ構成・Go モジュール・Rust クレート・依存の向き・生成物 | 全体 |
| [`testing.md`](testing.md) | テストの置き場・書き方・CI | `tests/`、`.github/workflows` |
| [`test-conventions.md`](test-conventions.md) | Hozo が仕様から求めるテストの言語非依存規約 | — |
| [`editors/vscode/docs/editors.md`](../editors/vscode/docs/editors.md) | VS Code 拡張・シンタックスハイライト・TextMate 文法 | `editors/vscode` |
| [`web/ide/spec/ide.hozo`](../web/ide/spec/ide.hozo) | Web IDE フロントエンドの場の設計とユースケース | `web/ide/` |

## 言葉

複数の文書で使う用語は 1 つの正本で定義し、他の文書は同じ意味で使います。

| 言葉 | 持ち主 |
|---|---|
| 関数（op・`read`・効果の総称。宣言の先頭は `fn`） | `main/docs/grammar.md`「関数の宣言」 |
| 関数の型（`)` の後ろの `:` から始まる戻り値・`throws`・`reads`・`effects`） | `main/docs/grammar.md`「関数の宣言」 |
| プラグイン（導入単位）・トランスパイラ（設定で選ぶ変換） | `plugins/language/docs/plugin-protocol.md`「この文書が決めること」 |
| 入っているプラグイン・使うプラグイン | `plugins/language/docs/plugin-protocol.md`「探索」 |
| 単位 | `main/docs/config.md`「単位」 |
| 基底・相乗り・単位の基底・単位の言語 | `main/docs/config.md`「基底と相乗り」 |
| 継ぎ目・単位の継ぎ目（op の「中身」と「外側」） | `main/docs/config.md`「継ぎ目」（Go 形は `plugins/go/spec/go.hozo` の `Requirement.GO_REQ10`） |
| 解釈する（トランスパイラがデコレータを）・設定が解釈するデコレータ | `main/docs/config.md`「解釈するトランスパイラ」 |
| 型の置き場・「名前空間が基底の出力を持つ」 | `main/docs/config.md`「型の置き場」 |
| 単位の対象・Dir(U, N) | `main/docs/config.md`「単位の対象」 |
| 単位の対象の宣言・出力（単位と出力対象名前空間の組） | `main/docs/config.md`「in」 |
| 出力の対象（基底が出力する宣言） | `plugins/language/spec/language.hozo` の `language.contracts.Base.Targets`（Go: `GO_REQ1`、Rust: `RUST_REQ1`） |
| 定義のパッケージ・入口のパッケージ・内側のフォルダ | `plugins/go/spec/go.hozo` の `Requirement.GO_REQ2` の「内側のフォルダと入口」 |
| op の置き場・形で決まる問い合わせ・問い合わせ・命令 | `plugins/go/spec/go.hozo` の `Requirement.GO_REQ7` |
| テストのパッケージ・単体テストの口・効果の入口の確かめ | `plugins/language/spec/language.hozo` の `Base.UnitTests` / `DecoratorTests` / `EntryCheck`、`test-conventions.md`（Go: `GO_REQ12` / `GO_REQ7`、Rust: `RUST_REQ12`） |
| 通信の形（HTTP 要求・応答の JSON） | `plugins/http/spec/http.hozo` の `http.contracts.Wire` |
| インテグレーションテストの口 | `plugins/go-http/spec/go-http.hozo` の `Requirement.GOHTTP_REQ4`、`test-conventions.md`「インテグレーションテスト」 |
| E2E テストの口・要求のテストの入れ物の口・要求の分類・指している設計 | `plugins/design/spec/prd.hozo` の `prd.contracts.RequirementTests` / `FlowTests`、`test-conventions.md`（Go: `GODESIGN_REQ3`〜`5`、Rust: `RUSTDESIGN_REQ3` / `4` / `10`） |
| 書き出しの対象（1 回の `hozoc build` が書き出す出力） | `main/spec/cli.hozo` の `write` |
| 基底の状態・状態の分類・値の分類 | `main/docs/check.md`「状態の形」 |
| op の分類・標準の分類・型で決まる分類・述語で決まる分類 | `main/docs/check.md`「分類」 |
| 読む op・内部の op・純粋 | `main/docs/check.md`「reads」「export」「純粋」 |
| 直に読む状態・直に持つ効果・デコレータが運ぶもの（`Op.carried`） | `main/docs/check.md`「デコレータが運ぶ reads と effects」 |
| IDE（非エンジニアも含めプロジェクトを開いて設計するツール。VS Code 等は「エディタ」）・記述の場・レビューの場 | `web/ide/spec/ide.hozo` の冒頭コメント |
| 入口（`@entry` の付いたデコレータを持つ単位対象の op） | `main/docs/check.md`「入口ごとの、求めるケース」の「入口」 |
| 担い手（人間・ボット・AI） | `plugins/design/spec/prd.hozo`「担い手の種類と、フローの名前空間」 |
| ただ一つの正（SSOT） | `requirements.md`「価値と位置づけ」「ただ一つの正」 |
| ハーネス（中身が仕様から外れないことを検証する仕組み全体） | `requirements.md`「ハーネス」 |
| テストの規約・書かなければならないテスト | `test-conventions.md` |
| 要求（旧称「約束」） | `plugins/design/spec/prd.hozo`「設計の図の語彙」 |
| 出力を推論しない（プラグインの原則） | `plugins/language/docs/requirements.md`「出力を推論しない」 |
| op の中身に立ち入らない（基底の原則） | `plugins/language/docs/requirements.md`「op の中身に立ち入らない」 |
| 表の状態・表の model | `plugins/db/spec/requirements.hozo`（語彙は `plugins/db/spec/db.hozo`「表と、しまい方」） |
| しまい方 | `plugins/go-sqlite/spec/go-sqlite.hozo` の `Requirement.GOSQL_REQ3`（語彙は `plugins/db/spec/db.hozo`） |
| 項目の形・全体の形（HTTP の値の場所） | `plugins/http/spec/http.hozo`（検査は `plugins/http/spec/requirements.hozo`） |
| 形の語・状態の型 | `main/docs/types.md`「形の書き方」 |
| 継承した model・元の model・継承している | `main/docs/types.md`「継承した model」 |
| インデックスの model（`[名前: K]: V;` を持つ model） | `main/docs/types.md`「インデックスの model」 |
| 絞り込み・型で決まる絞り込み・述語の要る絞り込み | `main/docs/types.md`「絞り込み」 |
| 「値がない」「返らない」（式の型） | `main/docs/types.md`「型の種類」 |
| 状態の単位（生成コード内の状態ごとのインターフェース。設定の単位とは別） | `plugins/go/spec/go.hozo` の `Requirement.GO_REQ7` の「状態の単位」 |
| 語彙の名前空間 | `main/docs/vocab.md`「語彙の名前空間」 |
| `main/spec/cli.hozo`（hozoc 自身の仕様）と `plugins/cli/spec/cli.hozo`（語彙 `cli`） | `main/docs/cli.md`「cli.hozo」 |
| hozoc の担い手（`Actor`）と要求（`Requirement`） | `main/spec/cli.hozo` の同名分類 |

## 書き方

1 段落に 1 つの主張を簡潔に書きます。他の文書が決めた事実は書き写さず、文書名と見出しで参照します。決定の背景・理由は持ち主の `spec/decisions/` に置き、未決事項の中身は文書へ書かず `未決: #N` だけを置いて GitHub Issue で管理します（`CLAUDE.md`「未決の点は、issue に置く」）。
