# テスト

## この文書が決めること

テストの置き場・書き方・CI で検証する内容を定めます。品質要件の正本は `docs/requirements.md`「品質の要件」にあり、この文書はそれを満たす運用と検証手順を持ちます。

## テストの置き場

テストは、検証対象の持ち主となる Go モジュール（または Rust クレート）配下に置きます（`docs/packages.md`「モジュール」、決定 REPO_ADR121）。

| 置き場 | 検証対象 | 本体との関わり |
|---|---|---|
| `main/internal/<パッケージ>/` | 本体パッケージ単体（「単体テスト」） | `main/internal/` を直接 import |
| `main/tests/` | 本体の振る舞い（規則テスト・コーパス・自己検査・`View`） | 「走らせる hozoc」に挙げたテストは実行ファイル起動、他は `main/internal/` を import |
| `plugins/<名前>/` | プラグイン単体（単体テスト・統合テスト） | テストファイルからのみ `main/hozotest` を import |
| `tests/`（ルート） | リポジトリ全体の規約（依存表・`go.mod`・生成物・ADR・サンプル・プラグイン診断 E2E） | `hozoc` 実行ファイルを起動し、段取りだけ `main/hozotest` を import |

- **`tests/` は `main/internal/` を import できない**: 別モジュールであるため、利用者と同様に実行ファイル経由で検証する（現行 Go 実装撤去後の `main/hozotest` の置き換えは未決: #421）。
- **本体のテストがプラグインから import してよいのは `plugins/language/go/` 配下のみ**（`docs/packages.md`「依存の向き」）。実際のプラグインは WASM として起動する。

### Rust 再構築クレートのテスト配置

作り直し中の Rust 版 `hozoc`（`cli/`・`apps/`）では、実行ファイルやクレートを検証するテスト入力・期待値を、その期待を持つプロジェクト配下の `tests/` へ置きます（決定 REPO_ADR152）。どの単一プロジェクトにも属さない横断テスト（サンプル等）だけがルート `tests/` に残ります。

| 対象 | 現行の置き場 | 移行先 | 移行段 |
|---|---|---|---|
| 規則ごとのテスト例・既定 fixture | `main/tests/rules/` | `apps/lint/tests/rules/` | 段 1 |
| コーパスとゴールデン | `main/tests/corpus/` | `cli/tests/corpus/` | 段 1 |
| にせものプラグインソース | `main/internal/fakeplugin/cmd/fakeplugin` | `apps/plugin-host/tests/plugins/fake/` | 段 2 |
| サンプル | `tests/samples/` | 移さない | — |

各 Rust クレートの要求テストは `<クレート>/tests/requirements.rs` に置き、`rust-design` が生成する `Requirements` トレイトを実装して `cargo test` で実行します（決定 REPO_ADR175）。

## 走らせる hozoc

移行期間中はコマンド名を `hozoc-old`（現行 Go 版）と `hozoc`（Rust 再構築版）に分けて運用します（決定 REPO_ADR139、REPO_ADR152）。

| コマンド | 実装 | 現行で当てるハーネス |
|---|---|---|
| `hozoc-old` | `main/cmd/hozoc-old` | すべて |
| `hozoc` | `cli/` | なし（段 1 でコーパス `check.txt`、段 2 で `emit/` を `cli/` の Rust テストで検証。サンプルは `TestSamples` サブテストで検証） |

- **Go ハーネスのサブテスト**: `main/tests/` の `TestRules`・`TestCorpusCheckGolden`・`TestCorpusEmitGolden` と `tests/` の `TestSamples` はコマンド名をサブテスト先頭に付ける（例: `TestRules/hozoc-old/CLS_REQ1/ng_1`）。`-run` で対象を絞れる。

```bash
(cd main && go test ./tests -run 'TestRules/hozoc-old' -count=1)
```

- **Rust 側の規則テスト（`apps/analyzer/tests/rules.rs`）**: `passing!` に並べたエラーコードごとにテスト（小文字名、例: `syn_req3`）を持ち、`hozo.analyzer.parse` を直接呼んで検証する（決定 REPO_ADR176）。`ok_*` 例は一覧に依らず全規則ディレクトリで診断 0 件を検証する（`projects` / `imports` を使う例は除外: #251）。

```bash
(cd apps/analyzer && cargo test --locked --test rules syn_req3)
```

- **Rust リンターの規則テスト**: 実行ファイルを起動せずライブラリ呼び出しで診断集合（「ファイル・行・重さ・エラーコード」）を照合する。`hozoc` 実行ファイル経由の CLI / JSON / 終了コード確認は `cli/` テストと `TestSamples` が担う。
- **ビルドのタイミング**: Go の実行ファイル起動テストは各パッケージの `TestMain`（`main/tests/main_test.go`・`tests/main_test.go`）で対象コマンドをビルドしてから走る。

## 規則ごとのテスト

`main/tests/rules/<エラーコード>/`（例: `RES_REQ1/`）に、通る例 `ok_*.hozo` と落ちる例 `ng_*.hozo` を少なくとも 1 つずつ置きます。対象は `.hozo` と `hozo.toml` だけで出せる診断（`main/spec/diagnostics/rule.hozo`）です。プラグイン・LSP 固有の診断は各パッケージのテストで検証します。

- **期待値の書き方**: 診断が出る行末に `// ERROR: <コード>` または `// WARN: <コード>`（複数は `, ` 区切り）を書く。メッセージ文言は比較せず、文言はゴールデンで検証する。
- **実行と照合**: `TestRules` は例ごとに一時ディレクトリへプロジェクトを組み、`hozoc-old build --no-emit --format json` の診断集合を「ファイル・行・重さ・エラーコード」で厳密比較する（想定外の終了コードは失敗）。
- **マニフェスト fixture とにせものプラグイン**: `main/tests/rules/plugins/std`（既定）または規則配下の `plugins/` をコピーし、`wasm` ににせものプラグイン（「環境からの独立」）を配置して `hozoc` 自身の診断だけを測定する。
- **`CFG_REQ19` の混入防止**: 既定 fixture の `go` は他例で使う本体なしデコレータを `interprets` に列挙する（`CFG_REQ19` 自身の例だけ専用 fixture を使う）。
- **構文規則・廃止構文**: 文法で閉じる規則（`main/tests/rules_test.go` の `grammarClosed`）や廃止構文の誘導エラーは `SYN_REQ3/` 配下に `ng_*.hozo` を置き、`main/internal/syntax` 単体テストで文言を確認する。

## コーパス

`main/tests/corpus/<名前>/` に結合検査・生成テスト用のプロジェクト（`hozo.toml` と `.hozo`）を置きます。

| コーパス | トランスパイラ | `emit` ゴールデン | 役割 |
|---|---|---|---|
| `design/` | `go`（`server`・`client`・語彙型置き場） | あり | 言語機能全般を横断する標準コーパス（詳細は `main/tests/corpus/design/README.md`） |
| `state/` | `go` | あり | 状態分類・遷移効果・状態 `match`（IR 検証は `TestStateCorpusIR`） |
| `units/` | `go`（4 単位） | あり | 単位分割・`in` 絞り込み・子孫対象・単位間 import（`TestUnitsCorpus`） |
| `view/` | `view-dump`（テスト用基底） | あり（`view.json`） | 正規化・計算・`View` の端から端までの検証（`main/tests/view_test.go`） |
| `model/` | `none`（にせもの基底） | なし | 「モデルが先」の検証と前回出力削除の確認（`TestModelCorpus`） |
| `calls/` | `none` | なし | `calls`・`implicit`・デコレータ重ね付けの IR 検証（`TestCallsCorpusIR`、手書き期待 JSON と照合） |

- **`check` ゴールデン**: `TestCorpusCheckGolden` が各コーパスの `hozoc build --no-emit` 出力（warning 含む）を `testdata/expected/check.txt` と比較する（基底のみなので `CFG_REQ19` の warning 一覧も含まれる）。
- **`emit` ゴールデン**: `TestCorpusEmitGolden` が一時ディレクトリへ書き出した結果（`.hozoc-outputs.json` 含む）を `testdata/expected/emit/` とファイル単位で比較し、さらに書き出した Go パッケージを `go vet` で検証する（`testdata/` 配下に置くことで通常の `go build ./...` 対象から外す）。
- **サンプルとの役割の違い**: サンプルの期待出力は人手の仕様であり `-update` で上書きしない。コーパスのゴールデンは退行検出用であり、`main/` で `go test ./tests -update` により更新して差分をレビューする。
- **構文全件・自己検査**: `main/tests/parse_test.go` が全コーパスと語彙 `.hozo` の構文解析成功を確認する。hozoc 自身の仕様（`main/spec/cli.hozo`）は `main/tests/selfcheck_test.go` で検査し、`emit` は「生成物の一致」で検証する。

## 言語サーバーと check の一致

`main/internal/lsp` の `testCheckAgreement` が、全コーパスについて `hozoc build --no-emit`（プラグイン診断を除く）と LSP の `publishDiagnostics` が同じ診断集合になることを UTF-16 / UTF-8 両方の位置エンコーディングで検証します（`LSP_REQ1` は LSP 固有のため除外、warning 追加ケースも検証）。プラグイン診断の遅延追加一致は `testPluginDiagnosticsOnOpen` がにせものプラグインで検証します。

## 生成物の一致

CI で `make generate`（各モジュールの `go generate ./...` と `tools/selfgen`）を実行し、`git diff --exit-code` で差分 0 を確認します（対象一覧は `docs/packages.md`「生成するもの」）。

さらに `tests/generated_test.go` が一時ディレクトリ上で `hozoc` 実行ファイルによる `emit` 結果をコミット済み生成物とバイト単位で照合するため、`make test` だけで生成物の遅れを検出できます（手書きファイル混在ディレクトリは `.hozoc-outputs.json` 記載分のみ比較）。`main/tests/selfcheck_test.go` は `emit --dry-run` の予定一覧一致も検証します。

## 文書とコードの一致

文書が正本を持つ事実のうち機械検査できるものはテストで固定しています。

- **規則テスト網羅**: `main/tests/rules_test.go` の `TestRulesCoverDocs`
- **診断コードと重さ**: `main/tests/codes_test.go` の `TestDiagnosticCodesAreDocumented`（本体の全診断コードが `main/spec/diagnostics/` と一致すること、`GO-INTERNAL` と要求例外方式プラグインは各プラグインの `TestErrorCodes` で検証）と `TestDocsHaveNoDiagnosticTables`
- **診断メッセージの外部参照禁止**: `TestMessagesDoNotCiteDraft`（Go 文字列リテラルに「設計書」を含まないこと）
- **パッケージ依存表とモジュール規約**: `tests/deps_test.go`（`docs/packages.md`「依存の向き」と実際の import 一致・プラグイン依存境界・`go.mod` `replace` 整合）
- **ADR 規約**: `tests/decisions_test.go`（全 25 持ち主の `hozoc build --no-emit`、番号単調増加・一意性、`spec/decisions/README.md` 登録、リポジトリ全体の ADR 参照整合）
- **予約語**: 下の「予約語の一致」

未自動化: 文書間の見出し参照チェック（未決: #263）、`README.md` / `README.ja.md` 内コードの検査と日英一致（未決: #144）。

## 環境からの独立

テスト結果は実行環境のプラグイン設定に左右されません。

- `HOZO_PLUGIN_PATH` やホームディレクトリをプロジェクト読み込み側が暗黙に読まない設計とし、実行ファイル起動テストでは `HOME` を空の一時ディレクトリへ向け、`HOZO_PLUGIN_PATH` も空・一時ディレクトリ・リポジトリの `plugins/` のいずれかを明示指定する。
- **にせものプラグイン（`main/internal/fakeplugin`）**: `app`・`project`・`lsp` のテストは本物プラグインではなく、設定ファイルで任意の応答を返せる WASM にせものプラグインを使う。サンドボックス越しの設定ファイル参照はテストプロセス専用の `plugin.MountForTest` でのみ許可する（非テストプロセスでは panic）。設定ファイルがなければ空応答の代役として動く。

## 予約語の一致

`token.Keywords` と `main/docs/grammar.md`「予約語」の表が完全一致すること、および核の型・形の名前（`token.TypeNames`）が予約語・文脈キーワードと重複しないことを `main/internal/syntax/token` のテストで検証します。TextMate 文法は `token.Keywords` から自動生成します。

## プラグインのプロトコル

`main/internal/plugin` のテストは `testdata/echo-plugin/`（WASM）を用いて次を検証します。

- 要求・応答の往復、標準エラーのプラグイン名プレフィックス付与、異常終了コード（`Crashed`）・不正 JSON（`MalformedOutput`）の分類
- **サンドボックス隔離**: ファイル・環境変数・引数・ネットワークへのアクセス拒否、固定時計、`MountForTest` の限定公開と取り消し
- **決定性と強制停止**: 同一入力に対する同一出力、無限ループ・スリープするプラグインの中断と後続起動の正常性
- **WASM コンパイルキャッシュ**: 指定ディレクトリへの保存、作成不能時の継続、上限超過時の LRU 削除（`TestRunCacheLimit`）

SDK（`plugins/language/go/sdk`）の終了コード規約は `testdata/request_head.json` の表で検証します。

## プラグインの WASM

`hozoc` が起動するのは WASM のみです（`plugins/language/docs/plugin-protocol.md`「マニフェスト `hozo-plugin.toml`」）。`.wasm` はリポジトリへコミットせず（`.gitignore`）、`GOOS=wasip1 GOARCH=wasm go build`（`main/internal/wasmbuild`）でオンデマンドビルドします（変更なしなら約 0.1 秒、並列テスト間の競合はロックファイルで直列化）。

| 実行元 | ビルド対象 | タイミング |
|---|---|---|
| `main/tests` | `wasmbuild.Repo` と `hozoc` 実行ファイル | `TestMain` |
| `tests` | `plugins/`・サンプルの全実装プラグインと `hozoc` 実行ファイル | `tests/main_test.go` の `TestMain` |
| `main/internal/fakeplugin` | `cmd/fakeplugin` | 初回配置時（一時ディレクトリで共有） |
| `main/internal/plugin` | `testdata/echo-plugin` | パッケージテスト開始時 |
| `make generate`（`tools/selfgen`） | `go`・`go-valid`・`go-cli`・`go-design`・`rust`・`rust-cli`・`rust-design` | 自己生成前 |

- `go run ./cmd/hozoc-old build --no-emit` は WASM を自動ビルドしません。テストなしで WASM だけ作る場合は `make plugins` を使います。
- WASM コンパイルキャッシュはテスト・`make generate` でも通常のキャッシュ先を利用します。

## 単体テスト

各パッケージの単体テストは対応する仕様文書・規則の網羅を担います（個別テスト関数一覧は各 `*_test.go` を正本とする）。

| パッケージ | 主な検証対象 |
|---|---|
| `main/internal/syntax` | 全非終端記号の受理・拒否、構文エラー回復後に読めた宣言が残ること |
| `main/internal/sema` | 名前解決手続き、呼び出し読み分け、型互換、呼び出し引数の各規則 |
| `main/internal/check` | `Sig`（`E`/`F`/`rel`/`succ`）・`bind` の計算（`browser.logout` 例を含む） |
| `main/internal/plugin` | `MAN_REQ*`・応答形・プロトコル互換・サンドボックス（`TestManifest*`） |
| `main/internal/project` | 単位・トランスパイラ解決（`CFG_REQ*`）、`in`・型置き場・継ぎ目、`View.config`、語彙・プラグイン診断の起動制御 |
| `main/internal/app` | `build` / `--no-emit` / 廃止コマンド案内、`write`（複数単位・絞り込み・衝突・`dryRun`・中断）、`tests`（`TESTS_REQ*`・`PLG_REQ3`）、1 プラグイン 1 起動 |
| `main/internal/testmap` | テスト対応表の検証（`PLG_REQ3`）とカバレッジ突き合わせ（境界行・未測ファイル等） |
| `main/internal/lsp` | `main/spec/lsp.hozo` の全要求（`TestRequirements` / `TestEveryTestIsRequired`）、`LSP_REQ1`/`2`、非同期プラグイン診断の許可・中断・再キャッシュ |
| `plugins/go/golang` | 名前・型・配置・import 衝突回避・`CheckedParams`・`Shape`・`PublicNames`・`PublicTestNames`・`TestMap`・`ReadCoverProfile` |
| `plugins/valid/validvocab`・`plugins/go-valid/govalid` | 検証対象型判定（`Check.Targets`）・リテラル検証（`CheckLiteral`）・`Validate` 有無と `Unlisted` |
| `tools/selfgen` | コンパイル不能な生成物を出力先へ書き込まないこと |

本物の `hozoc build --no-emit` を通したプラグイン診断 E2E は `tests/plugincheck_test.go` で検証します。

## プラグインの統合テスト

各プラグインモジュールの統合テストは、小さな仕様プロジェクト（`testdata/<名前>/`）を入力にプラグインの出力（ファイルと診断）を検証します（決定 REPO_ADR121）。

- **入力の解析は `main/hozotest` に委譲**: トランスパイラは `hozotest.Views`、語彙プラグインは `hozotest.Spec` を使い、`hozoc` 実行ファイルは起動しない（全通し確認はサンプルと `tests/plugincheck_test.go` が担う）。入力仕様は本体検査を通るものとし、ゴールデン更新は各モジュールで `go test ./... -update` を実行する。
- **要求テストの統一形式（`requirements_test.go`）**:
  - **語彙プラグイン 4 種**（`httpvocab`・`validvocab`・`dbvocab`・`clivocab`）: `TestRequirements`（`RunRequirements` 経由で `testdata/<名前>/expected/errors.txt` を照合）、`TestErrorCodes`（仕様例外との完全一致）、`TestRequirementNumbers`（連番検査）を共通形式で持つ。
  - **トランスパイラプラグイン全種**（`go`・`rust`・`go-{valid,sqlite,http,cli,design}`・`rust-{valid,cli,design}`）: 自身の仕様要求（`hozo.<名前>.Requirement`）と言語非依存契約（`Base`・`Constraint`・`Check`・`Storage`・`Wire`・`Run`・`RequirementTests`・`FlowTests`）の全ケースを `TestRequirements` で満たし、全 fixture / 振る舞いテストが要求へ紐づくことを `TestEveryFixtureIsRequired` / `TestEveryBehaviorIsRequired` で検証する。
- **相乗りテストの分離と実行検証**: 相乗りプラグインのゴールデン比較は `View` のみで行い基底を起動しない。生成コードのコンパイル・振る舞い検証（Go は一時モジュールでの `go vet` + `behavior_test.go`、Rust は `plugins/rust/rusttest` 経由の `cargo test` + `behavior.rs`）でのみ依存基底の出力を組み込む。
- **型非依存出力とコンパイルエラー保証**: 境界相乗り（`go-http`・`go-cli`・`rust-cli`・`go-sqlite`）は型だけ異なる入力から同じ出力形が出ることをゴールデンで検証し、テスト口を生成するプラグイン（`go`・`go-http`・`go-design`・`rust*`）はケース欠落時にコンパイル不能になることを検証する。

## テストが誤りを捕まえることの確かめ

テストは通るだけでは十分ではなく、言語・パッケージを問わず次の 2 手順で検出力を確認します（決定 REPO_ADR7）。

1. **先に落ちるのを見る**: 実装前にテストを書き、構文・ビルドエラーではなく「求める振る舞いの不在」で落ちるのを確認してから実装する（`CLAUDE.md`「順番: 文書、期待する出力、テスト、実装」）。
2. **壊して落ちるのを見る**: 実装後、検証対象の振る舞いを 1 つずつ意図的に壊し、対応テストが落ちるのを確認してから戻す（壊した変更はコミットせず、何を壊してどのテストが落ちたかを PR 本文へ記す）。

- Hozo 生成の単体テスト口がコンパイルと結果種別で網羅保証する部分（葉の結果種別・分類ケース網羅）は破壊確認を省略してよい。人が書くアサーション（`then`）と口外のテスト（hozoc・プラグイン自身の Go/Rust テスト）は必ず破壊確認する。
- 変異テストツールでの自動化は未決: #559。

## CI

`.github/workflows/ci.yml` は以下のジョブで構成されます。プラグイン WASM はテストと `make generate` が都度ビルドするため専用ステップは持ちません。

- **`go` ジョブ**:
  - Go モジュールごとに `GOWORK=off` で `make build`・`make vet`・`make test` を実行（`docs/packages.md`「モジュール」）。
  - Rust クレート（`Makefile` の `CRATES`: `plugins/rust/runtime` とルート workspace）に対し `cargo fmt --check`・`cargo clippy --locked --all-targets -- -D warnings`・`RUSTFLAGS="-D warnings" cargo test --locked`・`apps/*` の `wasm32-unknown-unknown` ビルドを実行（決定 REPO_ADR160、REPO_ADR166）。カバレッジ検証用に `llvm-tools-preview` と `cargo-llvm-cov` 0.9.4 を導入する（ローカル実行時も同様に必要）。
  - `make generate && git diff --exit-code` で生成物の一致を確認。
- **`node` ジョブ**: `editors/vscode` を Node 22 で `npm ci && npm run build && npm test`（`test/trust.test.js` はビルド済み `out/trust.js` を検証）。
- **`secretlint` ジョブ**: `tools/secretlint/` に固定した SecretLint（`@secretlint/secretlint-rule-preset-recommend`）で全ファイルを検査。
- `hozoc tests --coverage` の CI 組み込みは Rust 版 `hozoc` 完成後に有効化する（作業: #260）。

## トランスパイラのテスト

トランスパイラ（基底・相乗り）は**テスト先行**で開発します（段階は `docs/requirements.md`「段階」）。

1. 実装を 1 行も書く前に、サンプルの仕様と手書きの期待出力を比較するブラックボックステスト（バイト単位一致）を用意する。
2. 期待出力は実装に合わせて機械的に書き直さない。食い違えば文書とサンプルのどちらが正しいかを決めてから誤った側を直す。
3. 語彙の診断や型変換の細かい条件分岐は「プラグインの統合テスト」へ寄せ、サンプルに過剰な組み合わせを背負わせない。
4. 依存順（公開 SDK → 基底 → 相乗り）に実装し、1 つ実装するごとに `transpilers/<名前>` サブテストを通す。

### サンプル

`tests/samples/<名前>/` に「仕様（`hozo.toml`・`.hozo`）」と「手書きの完成コード」の組を置きます（配置・`sample.json`・スキップ条件の正本は `tests/samples/README.md`）。

- `tests/samples_test.go` の `TestSamples` が、サンプルごとに検査（`check`）・ファイル所有（`files`）・期待コードの動作（`go` / `rust`）・生成結果のバイト一致（`transpilers/<名前>`・`transpilers/all`）・カバレッジ照合（`tests`）を検証する（仕様だけのサンプルの扱いは未決: #275）。
- サンプルは独立した外部モジュール（`example.com/...`）とし、リポジトリの `make build` 等からは切り離す。サンプル固有のプラグイン（`plugin_dirs`）も同様に仕様・期待出力先行で置く。
- テストは最終形で書き、未実装トランスパイラや未対応版によるスキップは `tests/samples/README.md`「飛ばす条件」に従って明示する。
- サンプル執筆中に見つかった設計上の課題は、各サンプルの `README.md`「分かったこと」へ記録する。
