# コントリビューション・リポジトリ運用規約

このリポジトリの運用規約（構成・依存境界・開発手順・テスト・CI・自己生成・ADR・仕様の置き場）の正本です。AI セッション固有の作業プロトコルは `CLAUDE.md` に置きます。

ユーザーとのやり取り、設計文書、コミットメッセージ、PR、Issue は日本語で書きます。

---

## 1. リポジトリ構成

### ディレクトリ一覧

| パス | 役割 |
|---|---|
| `CLAUDE.md` / `CONTRIBUTING.md` | AI セッション規約 / リポジトリ運用規約（この文書） |
| `skills/`、`.agents/skills.json`、`.claude/skills` | Agent Skills 形式のスキル正本（将来 `apps/mcp` から Skills over MCP で配信）。Antigravity は `.agents/skills.json`、Claude Code は `.claude/skills` シンボリックリンクから直接参照 |
| `hozo.toml`、`spec/` | リポジトリ全体の設計原則・ブランディング原則・ユースケース・業務フローと決定の記録（ADR） |
| `brand/` | ブランディングのビジュアル資産（暫定アイコン SVG・デザイントークン・AI 向けガイド） |
| `Cargo.toml`、`cli/`、`apps/<ツール>/` | 作り直し中の Rust 版 `hozoc` workspace（`cli`・`common`・`config`・`analyzer`・`lint`）。各プロジェクトの仕様は `spec/*.hozo`、生成物は `src/generated/`、手書きコードは `src/`・`tests/` |
| `main/` | 現行 Go 版本体 `hozoc-old`（`cmd/hozoc-old/`・`internal/`・`hozotest/`・`spec/`・`tests/`） |
| `plugins/<名前>/` | 語彙・言語ベース・アドオンプラグイン（Go 実装は WASM ビルド対象、`spec/` に仕様・語彙・ADR、`internal/spec/` に要求テストの枠） |
| `plugins/language/` | 本体とプラグインの契約（`spec/{ir,plugin,language}.hozo`、`go/{ir,plugin,sdk,languagevocab}`、`schema/ir.schema.json`）と、言語の主張の Lean の証明（`proofs/`） |
| `plugins/go/runtime/` | 生成 Go コードが依存する独立 Go モジュール（標準ライブラリのみ依存） |
| `plugins/rust/runtime/` | 生成 Rust コードが依存する独立クレート `hozo-runtime` |
| `web/ide/` | Web IDE フロントエンドの設計（`spec/*.hozo`・`spec/methods/*.hozo`・`spec/decisions/`） |
| `tools/selfgen/` | 自己生成ツール（`make generate`、独立 Go モジュール） |
| `tools/secretlint/` | CI の秘密検出（SecretLint）設定 |
| `tests/` | リポジトリ横断テスト（依存境界・`go.mod`・生成物・ADR・サンプル `tests/samples/`・プラグイン診断 E2E） |

- **仕様の配置**: 仕様を持つ Hozo プロジェクトは `spec/` 配下に仕様を置き（`sources = ["spec/**/*.hozo"]`）、決定はオーナーごとの `spec/decisions/` に置きます。語彙プラグイン（`http`・`db`・`valid`・`cli`）は自身の語彙を `vocabularies` で読み込み、`sources` には `spec/requirements.hozo` と `spec/decisions/` を並べます。別のプロジェクトを `projects` で読むプロジェクトは、直接または間接に読むプロジェクトの仕様が使う語彙を、自分の `vocabularies` にも書きます（相手の仕様は、読む側の語彙で読むため）。
- **パッケージ詳細**: 各 Go パッケージの責務と API は二重管理を避けるため個別 `packages.md` を置かず、各パッケージの `doc.go` とソースコメント（`go doc`）を正本とします。

### Go モジュール

リポジトリのルートは Go モジュールではありません（`go.mod` を持たない）。Go モジュールは `main`、Go 実装を持つ各 `plugins/<名前>`、`plugins/go/runtime`、コーパス `view` のテスト用プラグイン `cli/tests/corpus/view/plugins/view-dump`、`tests`、`tools/selfgen` ごとに独立しています。

- **全モジュール一括実行**: `Makefile` の `MODULES` に対して `make build` / `make vet` / `make test` / `make tidy` を実行します（全モジュール漏れは `tests/deps_test.go` の `TestModulesInMakefile` が検証）。単一モジュール確認はそのディレクトリ配下で `go test ./...` を実行します。
- **`go.mod` の `replace` 規約**: リポジトリ内の別モジュールを `require`（`v0.0.0`）するときは、間接依存も含めて同一 `go.mod` に相対パス `replace` を書きます（`tests/deps_test.go` の `TestModuleRequires` が検証）。
- **`go.work` は置かない**: `.gitignore` 済みであり、`Makefile` は `GOWORK=off` で実行します（`go.mod` 単体でビルド可能であることを保証するため）。
- **テスト専用外部依存**: プラグインの単体テストで生成コードを実行するための外部依存（例: `go-sqlite` の SQLite ドライバ）はテスト配下に隔離します。サンプル（`tests/samples/<名前>/`）は `example.com/...` の独立モジュールとし、`make` の対象外とします。
- **`plugins/go/runtime` を分離する理由**: 生成 Go コードと `plugins/language` が利用するため、`plugins/go` との循環依存および利用者アプリへのトランスパイラ混入を防ぎます。

### Rust クレート

`Makefile` の `CRATES`（`plugins/rust/runtime` とルート workspace）ごとに Rust ツールチェーンを実行します。

| ディレクトリ | クレート | 役割 |
|---|---|---|
| `plugins/rust/runtime` | `hozo-runtime` | 生成 Rust コード用ランタイム（`serde` / `serde_json` / `regex` 依存）。独立 `Cargo.toml` / `Cargo.lock` と空 `[workspace]` を持ち、ルート `Cargo.toml` の `exclude` に指定 |
| `cli` | `hozoc` | 作り直し中の Rust 版 CLI（OS に触れるのはここだけ） |
| `apps/common` | `hozo-common` | Rust 再構築ツール間の共有型 |
| `plugins/language/rust` | `hozo-ir` | IR の型（`language.ir`）と、プラグインとのやり取りの型（`language.plugin`）の Rust 版。語彙 `language` のオーナーのプロジェクト `plugins/language` が出力する |
| `apps/config` | `hozo-config` | 設定読み込み（`hozo.toml`・マニフェスト・語彙選択） |
| `apps/analyzer` | `hozo-analyzer` | 字句・構文解析・名前解決・IR 生成 |
| `apps/lint` | `hozo-lint` | IR の規則の検査（リンター） |
| `apps/plugin-host` | `hozo-plugin-host` | プラグインの実行: 要求の送り先、終わり方と応答の形の検査、応答の診断化（WASM は動かさない） |
| `apps/transpile` | `hozo-transpile` | トランスパイル: リクエスト `emit` の組み立て、応答のファイルの置き場と重なりと、テストの対応表の検査 |
| `apps/coverage` | `hozo-coverage` | カバレッジ: テストの対応表から、求めるテストを取り出し、カバレッジの「実行された行」と突き合わせる |
| `apps/language-server` | `hozo-language-server` | 言語サーバー: LSP の形と、hozoc の形の写し合い（通信とファイルには触れない） |

- `apps/*` と `plugins/language/rust` のクレートは単体で `wasm32-unknown-unknown` へビルドできる状態を保ちます（`make build` で検証）。
- `target/` はコミットしません。サンプルの `Cargo.toml` は `TestSamples` で検証します。

---

## 2. 依存境界

Go パッケージ間の実際の import 一覧と以下の境界ルールは、`tests/deps_test.go`（`TestDocumentedDependencies`・`TestDependencyRules`・`TestModuleRequires`）で自動検証します。新しい import を追加する際は、以下の境界に違反しないことを確認したうえで `tests/deps_test.go` の `expectedImports` を更新してください。

- **本体内部の隔離**: `main/internal/` は `main/` 配下からのみ参照します。外部モジュール（ルート `tests/`）が `main/` から import してよいのはテストファイルからの `main/hozotest` のみです。
- **プラグイン公開パッケージ**: `plugins/<名前>/` 配下で `internal/` 外に置いたパッケージ（`plugins/language/go/*`、`plugins/go/{golang,runtime}`、`plugins/rust/{rustlang,rusttest}`、`plugins/go-valid/govalid`、`plugins/{http,valid,db,cli}/*vocab`）は他プラグインから参照可能ですが、互換性保証のない見本 SDK 扱いです（外部契約はプロトコルと `ir.schema.json` のみ）。
- **プラグイン間の `requires` 境界**: プラグインが別プラグインの公開パッケージを import / `require` してよいのは、マニフェストの `requires` に記載した相手、および `plugins/language/go/*`・`plugins/go/runtime` のみです（残存例外は `tests/deps_test.go` の `knownUnrequired`、作業: #739）。
- **本体の言語・語彙非依存**: `hozoc` 本体（`main/cmd/hozoc-old`・`main/internal/`、生成物 `main/internal/gen/` を除く）が `plugins/` から import してよいのは `plugins/language/go/*` のみです。
- **本体内部の責務分離**: `main/internal/project`（および LSP）はプラグインの `emit` を起動せず、書き出しは `main/internal/app` が担います。`main/internal/sema` は `main/internal/config` に依存しません。
- **`tools/selfgen` の独立**: 生成物が壊れていても復旧できるよう、リポジトリ内の他モジュールを `require` しません。
- **外部依存の最小化**: Go 本体の外部モジュールは `github.com/BurntSushi/toml` と `github.com/tetratelabs/wazero` のみに抑えます。

---

## 3. 仕様・文書の置き場と書き方

### 置き場と読む順

仕様と設計文書はオーナーのディレクトリに置きます。仕様間の依存はデコレータで表現し、文書から参照する場合はリポジトリルートからのパスまたは宣言名で書きます。

| 置き場 | 置くもの |
|---|---|
| `spec/` | リポジトリ全体の設計原則・指針・フェーズ（`requirements.hozo`）、用語集（`glossary.hozo`）、ブランディング・デザイン大原則（`branding.hozo`）、Hozo 自身のユースケース・業務フロー（`usecases.hozo`・`flows.hozo`）、ADR（`decisions/`） |
| `main/spec/` | 現行 Go 版本体の `.hozo` 仕様（`grammar.hozo`・`resolve.hozo`・`types.hozo`・`check.hozo`・`config.hozo`・`vocab.hozo`・`cli.hozo`・`lsp.hozo`・`diagnostics.hozo`・`diagnostics/{rule,hozoc}.hozo` 等）と ADR |
| `cli/spec/`、`apps/<ツール>/spec/` | 作り直し中の Rust 版 `hozoc` の仕様（`*.hozo`）と ADR |
| `plugins/language/spec/` | 本体とプラグインの契約（`ir.hozo`・`ir-spec.hozo`・`plugin.hozo`・`plugin-protocol.hozo`・`language.hozo`・`plugin-requirements.hozo`・`test-conventions.hozo`） |
| `plugins/<名前>/spec/` | 各プラグインの語彙・要求・仕様（`*.hozo`）と ADR |
| `web/ide/spec/` | Web IDE フロントエンドの設計（`ide.hozo`・`board.hozo`・`drafting.hozo`・`methods/*.hozo`）と ADR |

### 書き方の規約

- **仕様は `.hozo` で構造化する**: 仕様・契約・推奨指針・段階を `.hozo` に書くときは、`plugins/design/spec/spec.hozo` の語彙 `spec`（分類に `@spec.contract` / `@spec.guideline` / `@spec.roadmap`、項目に `@spec.rule` / `@spec.rationale` / `@spec.scope` / `@spec.example`）を使って構造化します。
- **依存はデコレータで下位 → 上位へ書く**: 設計・仕様から要件を満たす関係は `@prd.satisfies(…)`、仕様・契約へ従う関係は `@spec.follows(…)`、決定に依存する関係は `@adr.decided(…)` を使い、自然言語リンクの代わりに静的検査で閉じます。
- **実装・設定ファイルのコメントは What / Why のみに絞る**: ソースコードやビルド・設定ファイルのコメントには「何であるか」「なぜそうしたか」と要求・診断 ID（`*_REQ*`）のみを書き、`.hozo` パス・見出し名・`決定 *_ADR*`・利用箇所列挙・履歴差分・自明な言い換えは書きません。
- **1 事実 = 1 オーナー**: 他の文書・`.hozo`・コードが正本を持つ事実は書き写さず、デコレータまたは宣言名で参照します。
- **簡潔な散文**: 1 段落に 1 つの主張を簡潔に書き、決定の背景（Why）はオーナーの `spec/decisions/` に置きます。
- **未決事項は GitHub Issue**: 未決事項の議論を文書に書かず、オーナーの箇所に `未決: #N` だけを置いて Issue で管理します。
  - 独立した機能や大きな意思決定の単位で Issue を立て、本文だけで未決事項・選択肢・推奨案が完結するよう書きます。仕様や実装の細目・エッジケースごとに新規 Issue を乱立させず、領域ごとのトラッキング Issue（`トラッキング: ...`）へ追記して管理します。
  - クローズ条件ラベル（`要るもの: 判断` / `要るもの: 設計` / `要るもの: 確かめ` / `要るもの: 作業`）をちょうど 1 つ付けます。現行スコープ外は `将来の機能` を付けます。
  - 決定後はオーナーの `spec/decisions/` へ ADR を追加（または既存仕様へ反映）し、文書や ADR 内の解決済み `未決: #N` を消して Issue を閉じます。
- **要求コード（エラーコード）は再利用しない**: `RES_REQ1`・`GOSQL_REQ13` 等は廃止しても再利用せず、ケースに `@prd.retired` を付けます。
- **`mew-ton/drafts` を参照しない**: 外部リポジトリ `mew-ton/drafts` は初期アイデア集であり仕様の正本ではないため、文書・コード・診断メッセージから参照しません。

---

## 4. 開発フロー・検証・自己生成・CI

### 変更の順序とブランチ規約

振る舞いを変えるときは **仕様（`.hozo` / 設計文書）→ サンプルの期待出力 → テスト → 実装** の順で更新します。

- 作業は必ず作業用ブランチで行い、`main` へ直接コミット・push しません。
- CI をすべて通した非ドラフト PR を作成し、ユーザーの明示的な承認を得てからマージします。

### 検証コマンド

push 前に変更範囲に応じて以下を実行します。`make vet` / `make test` は Rust ツールチェーン（`cargo`・`rustfmt`・`clippy`・`llvm-tools-preview`・`cargo-llvm-cov`）も実行します。

```bash
# 全体ビルド・静的検査・テスト（Go 全モジュール + Rust クレート）
make build && make vet && make test

# 生成物の一致確認
make generate && git diff --exit-code

# hozoc-old 自身の仕様検査
(cd main && go run ./cmd/hozoc-old build --no-emit)

# SecretLint
(cd tools/secretlint && npm ci) && tools/secretlint/node_modules/.bin/secretlint --secretlintrc tools/secretlint/.secretlintrc.json "**/*"
```

言語の主張の証明（Lean。版は `plugins/language/proofs/lean-toolchain`。`Hozo/Model/` が定義、`Hozo/Claims/` が命題、`Hozo/Proofs/` が証明）:

```bash
(cd plugins/language/proofs && lake build --wfail)
```

よく使う絞り込みコマンド:

```bash
# ADR 規約・参照整合チェック
(cd tests && go test . -run TestDecision -count=1)

# 依存境界・go.mod・Makefile MODULES チェック
(cd tests && go test . -run 'TestDocumentedDependencies|TestDependencyRules|TestModuleRequires|TestModulesInMakefile' -count=1)

# サンプルテストのみ
(cd tests && go test . -run TestSamples -count=1 -v)

# Go 規則テスト（コマンド名で絞り込み）
(cd main && go test ./tests -run 'TestRules/hozoc-old' -count=1)

# Rust analyzer の規則テスト
(cd apps/analyzer && cargo test --locked --test rules syn_req3)
```

### 生成物と自己生成（`make generate`）

生成物はすべてコミットし、CI で `make generate && git diff --exit-code` と `tests/generated_test.go` により一致を検証します。

| 元 | 生成物 | 道具 |
|---|---|---|
| `plugins/language/spec/{ir,plugin}.hozo` | `plugins/language/go/ir/{types,doc}.go`、`plugins/language/go/plugin/**`、`plugins/language/rust/src/{generated,plugin}/**`（Rust） | `tools/selfgen`（`make generate`） |
| `ir`・`plugin` の Go 型 | `plugins/language/schema/ir.schema.json` | `cd plugins/language && go generate ./schema/...` |
| `main/spec/{cli,lsp}.hozo` | `main/internal/gen/hozo/{compiler,cli,lsp/server}/**` | `tools/selfgen`（`make generate`） |
| 各 `plugins/<名前>/spec/*.hozo` | `plugins/<名前>/internal/spec/**` | `tools/selfgen`（`make generate`） |
| `cli/spec/cli.hozo`、`apps/*/spec/*.hozo` | `<クレート>/src/generated/**`（Rust） | `tools/selfgen`（`make generate`） |

- **`tools/selfgen` の安全な上書き手順**: 現在のソースで一時 `hozoc` と必要プラグイン WASM をビルドし、一時ディレクトリへ生成 → Go プロジェクトは `go vet` と `go build -overlay` でコンパイル成功を検証してから実出力先へ反映します（手書き混在ディレクトリ `plugins/language/go/ir` は `.hozoc-outputs.json` 記載分のみ更新）。Rust 再構築クレート（`src/generated`）はそのまま反映し、`make build` でコンパイルを検証します。
- **生成は不動点**: `make generate` を 2 回続けて実行しても差分は出ません。出力形式が変わる変更で `make generate` が止まった場合は issue #735 を参照してください。`hozoc` の `src/generated/` が壊れた場合は git で戻してからやり直します。

### CI（`.github/workflows/ci.yml`）

- **`go` ジョブ**: 各 Go モジュールに `GOWORK=off` で `make build` / `make vet` / `make test` を実行、Rust クレートに対し `cargo fmt --check`・`cargo clippy --locked --all-targets -- -D warnings`・`RUSTFLAGS="-D warnings"` のテスト（workspace は `cargo llvm-cov` でカバレッジを取り、プロジェクトごとに `hozoc coverage-analyze` で、要求のテストが走ったことを確かめる）・`apps/*` と `plugins/language/rust` の `wasm32-unknown-unknown` ビルドを実行、最後に `make generate && git diff --exit-code` で生成物一致を確認します。
- **`lean` ジョブ**: `plugins/language/proofs/` を `lake build --wfail` で確かめます（未完の証明 `sorry` は warning なので、失敗になります）。
- **`secretlint` ジョブ**: `tools/secretlint/` 固定設定で全ファイルを検査します。
- `hozoc coverage-analyze --coverage` の CI 組み込みは Rust 版 `hozoc` 完成後に有効化します（作業: #742）。

---

## 5. テストの運用規約

### テストの置き場

テストは検証対象のオーナーとなる Go モジュールまたは Rust クレート配下に置きます。

| 置き場 | 検証対象 |
|---|---|
| `main/internal/<パッケージ>/` | 本体パッケージ単体（構文・意味解析・検査・プラグイン・LSP 等） |
| `main/tests/` | 本体の振る舞い（規則テスト、コーパスのテスト、自己検査、`View`、診断コード一致） |
| `plugins/<名前>/` | プラグイン単体・統合テスト（`requirements_test.go`、テストファイルのみ `plugins/language/go/hozotest` を import 可） |
| `tests/`（ルート） | リポジトリ横断規約（依存表・`go.mod`・生成物・ADR・サンプル・プラグイン診断 E2E） |
| `cli/tests/`、`apps/<ツール>/tests/` | Rust 再構築クレートの要求テスト（`requirements.rs`）・葉の単体テスト（`testkit.rs`）・規則テスト（`apps/analyzer/tests/rules.rs`、`apps/lint/tests/rules.rs`、`cli/tests/rules.rs`）・コーパスのテスト（`cli/tests/corpus.rs`）・リポジトリのプロジェクトのテスト（`cli/tests/projects.rs`）。規則テストの例は `apps/lint/tests/rules/` にあり、Go の `TestRules` もそこを読む。コーパスは `cli/tests/corpus/` にあり、Go のテスト（`main/tests/`）もそこを読む。Rust 移行に伴い `fakeplugin` は該当クレート配下へ段階移行する |

- 移行期間中は `hozoc-old`（Go）と `hozoc`（Rust）を分けて運用し、Go ハーネスのサブテスト先頭にコマンド名（例: `TestRules/hozoc-old/...`）を付けます。

### テストの種類とルール

- **テストを飛ばさない・ゆるめない**: 失敗時は原因を修正します。`t.Skip` や期待値緩和は禁止です（唯一の例外は `tests/samples/README.md`「飛ばす条件」の未実装プラグイン・未対応版スキップのみ）。
- **検出力の確認**:
  1. **先に落ちるのを見る**: 実装前にテストを書き、求める振る舞いの不在で落ちることを確認する。
  2. **壊して落ちるのを見る**: 実装後に振る舞いを 1 つずつ意図的に壊してテストが落ちることを確認し、戻してから PR 本文へ確認内容を記す（Hozo 生成の単体テストの枠がコンパイルで網羅保証する部分は省略可、手書き `then` と枠外テストは必須。変異テスト自動化は未決: #742）。
- **規則テスト（`apps/lint/tests/rules/<エラーコード>/`）**: 各規則に `ok_*.hozo` と `ng_*.hozo` を置き、診断の行末に注釈を書きます。
  - 注釈の形: `// ERROR: <コード>`・`// WARN: <コード>`（その行。同じ行に同じコードの診断が二つ出るなら、`<コード>, <コード>`）、`// ERROR(-1): <コード>`（注釈の行から数えた行）、`// ERROR(<ファイル>:<行>): <コード>`（別のファイルの行）。`hozo.toml` では `# ERROR: <コード>`（行を持たない）。
  - Go: `TestRules` が、例ごとの一時プロジェクトで `hozoc-old build --no-emit --format json` を走らせ、診断の集合を厳密比較します。
  - Rust の IR 生成とリンター: `passing!` 一覧の規則ごとに、`apps/analyzer/tests/rules.rs` が `hozo.analyzer.parse` を、`apps/lint/tests/rules.rs` が、IR を渡したリンターのパスの葉を、直接検証します。一覧のコードの診断は、すべての規則の例で、注釈と比べます。
  - Rust の CLI: `cli/tests/rules.rs` が、すべての例を、例ごとの一時プロジェクトで `hozoc::run`（`build --no-emit`）に通し、表示した診断を、件数も含めて注釈と比べ、終了コードも確かめます。
- **コーパスとゴールデン（`cli/tests/corpus/<名前>/`）**: `design`・`state`・`units`・`view`・`model`・`calls` の各コーパスで `check.txt` / `emit/` ゴールデンと生成 Go の `go vet`、および `hozoc build --no-emit` と LSP `publishDiagnostics` の一致を検証します。ゴールデン更新は`main` で `go test ./... -update` を実行し、差分を仕様に照らしてレビューします。
  - Rust の CLI: `cli/tests/corpus.rs` が、各コーパスを作業ディレクトリにして実行ファイル `hozoc`（`build --no-emit`）を走らせ、標準出力を `check.txt` と比べます。コーパスの写しで `build` も走らせ、書いたファイルの木を `emit/` と比べます。リポジトリの `plugins/` は `HOZO_PLUGIN_PATH` で渡します。
- **リポジトリのプロジェクト（`cli/tests/projects.rs`）**: `hozo.toml` を持つプロジェクト（テストの入力を除く）ごとに、実行ファイル `hozoc`（`build --no-emit`）を走らせ、error の診断がないことを確かめます。プロジェクトを足したら、一覧 `PROJECTS` に足します。
- **文書とコードの一致**:
  - 規則テスト網羅（`main/tests/rules_test.go`）
  - 診断コード・重要度一致、文書内診断表の禁止、外部ドラフト参照禁止（`main/tests/codes_test.go`）
  - 予約語・コア型 14 語と `main/spec/grammar.hozo` の一致（`main/internal/syntax/token`）
  - パッケージ依存表・`go.mod`・`Makefile` 一致（`tests/deps_test.go`）
  - ADR 全オーナー検査・番号・参照整合（`tests/decisions_test.go`）
  - 未自動化: `README.md` / `README.ja.md` のコード検査と日英一致（未決: #742）
- **環境からの独立と WASM ビルド**: 実行ファイル起動テストでは `HOME` と `HOZO_PLUGIN_PATH` を明示分離します。`app` / `project` / `lsp` のテストは WASM フェイクプラグイン（`main/internal/fakeplugin`、サンドボックス越しの設定読込はテスト専用の `plugin.MountForTest` のみ許可）を使います。`.wasm` はコミットせず、テストの `TestMain` や `make generate` が `GOOS=wasip1 GOARCH=wasm go build` でオンデマンドビルドします（手動ビルドは `make plugins`）。
- **プラグイン統合テスト**: 各プラグインは `plugins/language/go/hozotest`（`hozoc` のクレートの example `ir` を走らせ、プラグインへ渡す IR を受け取る）で `View` / `Spec` を生成し、`requirements_test.go` で自身の要求と言語非依存契約の全ケースを網羅します（全 fixture / 振る舞いテストの紐づけを `TestEveryFixtureIsRequired` / `TestEveryBehaviorIsRequired` で検証）。
- **トランスパイラのテスト先行とサンプル（`tests/samples/`）**: 実装前に仕様と手書き期待出力のバイト一致テストを用意し、実装出力で期待出力を機械上書きしません。サンプルの配置・`sample.json`・スキップ条件の詳細は `tests/samples/README.md` を参照してください。

---

## 6. 決定（ADR）の運用規約

決定（ADR）の置き場・番号・指し方・更新方針の正本です。語彙 `adr` の書式は `plugins/design/spec/adr.hozo` を参照してください。

### オーナーと置き場

決定はその判断が効くオーナーのプロジェクト配下 `spec/decisions/` に `.hozo` の対象のない `export` 分類（名前空間 `hozo.decisions.<オーナー>`、ハイフンは `_` に置換。出力単位の対象外）として置きます。

| オーナー | 決めているもの | 置き場 |
|---|---|---|
| `main` | 現行 Go 版 `hozoc-old` の設定・診断・プラグイン実行・トランスパイル・テスト照合・CLI・LSP・仕様記述（`proc` 等の行き先は未決: #735） | `main/spec/decisions/` |
| `repo` | リポジトリ全体（CI・テスト方針・サンプル・文書/ADR 規約・モジュール構成・進め方・価値と要件・仕様の書き方指針） | `spec/decisions/` |
| `language` | 言語仕様（構文・解決・型・検査）、本体〜プラグイン契約（IR・View・マニフェスト・プロトコル・SDK・プラグイン原則・テスト規約） | `plugins/language/spec/decisions/` |
| `go`、`rust` | 各言語ベーストランスパイラの出力形式 | `plugins/<名前>/spec/decisions/` |
| `go-{http,sqlite,valid,cli,design}`、`rust-{valid,design,cli}` | 各アドオントランスパイラの出力形式と診断 | `plugins/<名前>/spec/decisions/` |
| `http`、`db`、`valid`、`cli`、`ui`、`browser`、`fs`、`l10n` | 各語彙の宣言・意味・検査・言語非依存契約 | `plugins/<名前>/spec/decisions/` |
| `design` | 語彙 `prd` と語彙 `adr` | `plugins/design/spec/decisions/` |
| `web-ide` | Web IDE フロントエンド設計 | `web/ide/spec/decisions/` |
| `hozoc` | 作り直す Rust 版 `hozoc` CLI | `cli/spec/decisions/` |
| `common`、`config`、`analyzer`、`lint`、`plugin-host`、`transpile`、`coverage`、`language-server` | 作り直す Rust 版 `hozoc` の各ツール（`common` は共有型） | `apps/<名前>/spec/decisions/` |

- 複数領域にまたがる決定は、決まりの本体がある側（言語＋出力なら `language`、語彙＋アドオンなら語彙側）に置きます。
- オーナーを移すときは、移動先に次の番号で同じ本文・状態・タグのケースを足し（承認し直さない）、元のケースは抜け殻を残さず削除して全参照を新しい名前に書き換えます。

### 番号とファイル

- 決定名は `<接頭語>_ADR<番号>`（例: `GO_ADR12`）。接頭語ごとに 1 から追加順に振り、欠番は再利用しません。
- 接頭語 `CLI` のみ、語彙プラグイン `cli` と Rust 版コマンドライン `hozoc`（`cli/spec/decisions/`）の 2 オーナーで番号列を共有します。
- ファイルは百の位ごとに 1 つ（`d000.hozo` に 1〜99、`d100.hozo` に 100〜199）、分類名も `Decision000`・`Decision100` とします。0 件になったファイルやディレクトリは置かなくて構いません。
- オーナーごとの接頭語（`tests/decisions_test.go` の `TestDecisionOwnersDocumented` がこの表を検証します）:

| オーナー | 接頭語 | オーナー | 接頭語 |
|---|---|---|---|
| `main` | `MAIN` | `go-design` | `GODESIGN` |
| `repo` | `REPO` | `http` | `HTTP` |
| `language` | `LANG` | `db` | `DB` |
| `web-ide` | `WEBIDE` | `valid` | `VALID` |
| `go` | `GO` | `browser` | `BROWSER` |
| `go-http` | `GOHTTP` | `design` | `DESIGN` |
| `go-sqlite` | `GOSQL` | `analyzer` | `ANALYZER` |
| `go-valid` | `GOVALID` | `go-cli` | `GOCLI` |
| `rust` | `RUST` | `rust-valid` | `RUSTVALID` |
| `cli` | `CLI` | `rust-design` | `RUSTDESIGN` |
| `rust-cli` | `RUSTCLI` | `hozoc` | `CLI` |
| `common` | `COMMON` | `config` | `CONFIG` |
| `lint` | `LINT` | `ui` | `UI` |
| `fs` | `FS` | `l10n` | `L10N` |
| `plugin-host` | `PLUGINHOST` | `transpile` | `TRANSPILE` |
| `coverage` | `COVERAGE` | `language-server` | `LANGUAGESERVER` |

- 接頭語の次の語で区別します: `_ADR` は決定（`DB_ADR5`）、`_REQ` は要求（`DB_REQ13`、本体規則は分野別 `RES_REQ1` 等）。

### 指し方と旧番号

| 場所 | 書き方 | 例 |
|---|---|---|
| 同一オーナー内の `.hozo` 仕様（`@adr.decided` 等） | 名前空間付きの分類とケース | `hozo.decisions.go.Decision000.GO_ADR12` |
| ADR 本文・別オーナーからの参照 | プロジェクトが異なるため背景（Why）を引く意味がある箇所だけ決定名を書く | `GO_ADR12`、`LANG_ADR187` |
| 実装コード・ビルド/設定ファイルのコメント | 書かない（What・Why・`*_REQ*` のみ） | — |

- `tests/decisions_test.go` が、リポジトリ内の `<大文字>_ADR<数字>` がすべて実在することと、接頭語なしの旧番号（`旧 D479` を除く）が残っていないことを検証します。
- 初期の通し番号（旧 D1〜旧 D844、旧 S1〜旧 S30）の対応表は残さず、必要時は git 履歴を参照します。

### ミニマル ADR 方針と書き方

- **書く基準**: 仕様（`.hozo` / 設計文書）やコードを読んだだけでは分からない **「なぜその方針を採り、どの代替案を捨てたか（トレードオフ・不可逆・横断的な設計判断）」** だけを残します。フィールド名や局所的な実装都合は ADR にしません。
- **提案と承認**: 新規 ADR には `@adr.proposed` を付けます。`@adr.accepted` へ昇格できるのはユーザーが明示的に承認したときだけです。却下・採用前廃止の提案はケースごと削除し、残すべき不採用理由があれば採用側 ADR の `@adr.alternative` に 1 行残します。
- **直接更新と削除（「書き直さない」は採らない）**:
  - 既存決定の一部修正は `@adr.amends` でケースを増やさず、**原則として元の決定を直接更新**します（変更履歴は git に委ねる）。
  - 置き換え・廃止された決定は `@adr.superseded` / `@adr.deprecated` として堆積させず、**ケースごと削除**し、必要な経緯だけ採用側 ADR へ引き継ぎます。削除時は全参照を除去または張り替えます。
  - パス変更・リンク切れ・解決済み `未決: #N`・誤記は直接修正します。
- **単体で読める文にする**: 当時の会話を知らない読者がケース単体で「何を決め、何を採らず、なぜか」を理解できるように書きます。

| 箇所 | 書くこと | 書かないこと |
|---|---|---|
| 本文 | 現在の決まりを現在形で（「依存する相手はキー `requires` に書く」） | 作業の差分（「キーを `requires` 一つにまとめた」） |
| `@adr.context` | 決める必要が生じた背景と理由を具体的に | 「今のまま」「前の形」「これまでどおり」 |
| `@adr.consequence` | 決定によって生じる影響・受け入れる制約 | 決まりそのもの（本文に書く） |
| `@adr.alternative` | 採らなかった**案**と採らない理由 | 「〜のままにする」だけの文、選択肢記号（A、1） |
