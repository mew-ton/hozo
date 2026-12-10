# 設計文書

Hozo の言語と、その実装（このリポジトリ）の設計。言語の意味（何が正しい Hozo か）の持ち主は、「読む順」に並ぶ文書。文書は、決めていることの持ち主の所に置く（「文書の置き場」）。決定の持ち主は、持ち主ごとの `spec/decisions/` の、分類のケース（決定ごとに一つ。持ち主と置き場、番号、指し方は、リポジトリのルートの `spec/decisions/README.md`。決定 REPO_ADR127）。文書が「決定 DESIGN_ADR20」と書けば、持ち主 `design` の置き場（`plugins/design/spec/decisions/`）の、ケース `DESIGN_ADR20` のこと。まだ決めていないことは、GitHub の issue（決定 REPO_ADR131）。作業の進め方の決まりは、リポジトリ直下の `CLAUDE.md`。

## 設計書という呼び名

これらの文書と、コードやテストのコメントが「設計書」と書くのは、`mew-ton/drafts` の `hozo/README.md`（https://github.com/mew-ton/drafts/blob/main/hozo/README.md ）と、それに付いた例のファイル `examples/hozoc.hozo`。「§n」は、その `README.md` の節番号で、読んだのはコミット `19e0820` の内容。

**名前は設計書だが、設計書ではない。** この言語の出発点になった、粗いアイデアの集まりで、実装を始めた時点で古くなっていて、保守されていない。仕様の持ち主ではない: Hozo の仕様の持ち主は、このリポジトリの文書（「読む順」）で、食い違えば、文書が正しい。

「設計書 §n」「設計書の例」は、その考えや例の出どころを指すだけ。設計書へ返すことはなく、設計書との違いを追う一覧も持たない（決定 REPO_ADR18）。

## 文書の置き場

文書は、決めていることの持ち主の、ディレクトリの `docs/` に置く（決定 REPO_ADR124）。引くときは、リポジトリのルートからのパスで書く（`main/docs/check.md`「…」）。同じディレクトリの文書は、名前だけで引いてよい。

| 置き場 | 置く文書 |
|---|---|
| `main/docs/` | 言語の決まり（構文、名前の解決、型、検査、語彙の読み込み）と、本体 hozoc の振る舞い（設定、診断、コマンド、言語サーバー）、本体のパッケージの責務と API（`packages.md`） |
| `plugins/language/docs/` | 本体とプラグインの間の約束（IR、プラグインとのやり取り）、プラグインの要件と、プラグインを書く側が守る原則（`requirements.md`） |
| `plugins/<名前>/docs/` | そのプラグインの文書。外へ出すパッケージがあれば、その責務と API（`packages.md`） |
| `editors/vscode/docs/` | VS Code 拡張の文書 |
| `ide/docs/` | まだ作っていない IDE の設計と、その確かめの記録。道具の境目 |
| `docs/`（ここ） | どれか一つの持ち物でないもの: この入口、価値と要件、リポジトリの構成、テスト、未決の点。言語とサンプルの、確かめの記録 |

決定の置き場は、文書と同じ分け方で、持ち主ごとの `spec/decisions/`（`spec/decisions/README.md`「持ち主と置き場」）。

## 読む順

| 文書 | 決めること | 写す場所 |
|---|---|---|
| [`requirements.md`](requirements.md) | 価値と、そこから導く要件、作るもの、段階、自己展開、品質の要件、検査の規則の持ち主 | — |
| [`plugins/language/docs/requirements.md`](../plugins/language/docs/requirements.md) | プラグインの要件（役割の分け、流れ、動かし方、宣言に書くこと）と、プラグインを書く側が守る原則（出力を推論しない、op の中身に立ち入らない） | プラグイン |
| [`main/docs/grammar.md`](../main/docs/grammar.md) | 字句と構文（EBNF） | `main/internal/syntax` |
| [`plugins/language/docs/ir.md`](../plugins/language/docs/ir.md) | IR の構造、正規化、JSON、その名前空間から見た IR | `plugins/language/go/ir`、`main/internal/sema` |
| [`main/docs/resolve.md`](../main/docs/resolve.md) | 名前の解決 | `main/internal/sema` |
| [`main/docs/types.md`](../main/docs/types.md) | 型の互換、形の書き方、継承した model、インデックスの model、絞り込み、式の型 | `main/internal/sema` |
| [`main/docs/check.md`](../main/docs/check.md) | 状態の形、分類、`export` などの op の規則、例外・効果・読む状態・純粋さ・`bind` の計算と、規則ごとの検査 | `main/internal/check` |
| [`main/docs/config.md`](../main/docs/config.md) | `hozo.toml`: 単位、基底と相乗り、オプション、継ぎ目、型の置き場 | `main/internal/config`、`main/internal/project`、`main/internal/check` |
| [`main/docs/vocab.md`](../main/docs/vocab.md) | 語彙のファイルの読み込み方と、語彙のプラグインが配る語彙の一覧。語彙の宣言と解説の持ち主は、語彙のプラグインのファイル（`plugins/<プラグイン>/spec/`）。hozoc が同梱する語彙は、ない | `main/internal/vocab`、`plugins/` の語彙のプラグイン |
| [`plugins/language/docs/plugin-protocol.md`](../plugins/language/docs/plugin-protocol.md) | マニフェスト（基底と相乗りの `requires`、継ぎ目の `seams`）、探索、JSON のやり取り、相乗りが基底の形を知る方法 | `main/internal/plugin`、`plugins/language/go/plugin`、`plugins/language/go/sdk` |
| [`plugins/language/spec/language.hozo`](../plugins/language/spec/language.hozo) | 動かしたときの振る舞い（生成したコードが、どう動くか）: 言語の基底への約束 `language.contracts.Base` のケース。値の JSON、分類の判定、動く順、失敗の伝わり方など。文書（markdown）は、持たず、ケースを名指しして引く（決定 LANG_ADR146） | 言語の基底（`plugins/go`、`plugins/rust`） |
| [`plugins/go/docs/plugin-go.md`](../plugins/go/docs/plugin-go.md) | Go の基底のトランスパイラ `go` の、持ち主の一覧と、診断の補足。語彙によらずに決まる Go の出力（置き場、名前、型、op の形、実装を受け取る口、配線の本体、継ぎ目）の持ち主は、`plugins/go/spec/go.hozo` | `plugins/go`、`plugins/go/golang`、`runtime` |
| [`plugins/rust/spec/rust.hozo`](../plugins/rust/spec/rust.hozo) | Rust の基底のトランスパイラ `rust` が出すコードの形（置き場、名前、型、op の形、実装を受け取る口、継ぎ目。`hozo-runtime` の、確かめる口の名前 `Validate`、`ValidationError` などを含む）と、仕様を断る決まり。まだ書いていない要求は、ケースの説明が、未決の issue を指す。形を、なぜ、そう決めたかの持ち主は、`plugins/rust/spec/decisions/` | `plugins/rust`、`plugins/rust/rustlang`、`plugins/rust/rusttest`、`plugins/rust/runtime` |
| [`plugins/valid/docs/plugin-valid.md`](../plugins/valid/docs/plugin-valid.md) | 語彙のプラグイン `valid`: `valid` の語彙の、制約の読み方と、診断の補足。使い方の決まり（反した仕様を断る要求。VALID_REQ3〜VALID_REQ6）の持ち主は、`plugins/valid/spec/requirements.hozo`。制約が、どの値を通すかと、どの型の値を、どの順に確かめ、違反をどう返すか（言語に依らない約束）の持ち主は、`plugins/valid/spec/valid.hozo` の `valid.contracts` | `plugins/valid`、`plugins/valid/validvocab` |
| [`plugins/go-valid/docs/plugin-go-valid.md`](../plugins/go-valid/docs/plugin-go-valid.md) | `valid` の制約を確かめる関数を出す相乗り `go-valid` の、ほかの相乗りとの約束と、診断の補足。出すコードの形と振る舞いの持ち主は、`plugins/go-valid/spec/go-valid.hozo` | `plugins/go-valid`、`plugins/go-valid/govalid`、`runtime` |
| [`plugins/rust-valid/spec/rust-valid.hozo`](../plugins/rust-valid/spec/rust-valid.hozo) | `valid` の制約を確かめる Rust のコードを出す相乗り `rust-valid` が出すコードの形（`hozo-runtime` の、`rust-valid` の出力だけが使う名前を含む）と、仕様を断る決まり。振る舞いの持ち主は、`plugins/valid/spec/valid.hozo` の約束。形を、なぜ、そう決めたかの持ち主は、`plugins/rust-valid/spec/decisions/` | `plugins/rust-valid`、`plugins/rust/runtime` |
| [`plugins/rust-design/spec/rust-design.hozo`](../plugins/rust-design/spec/rust-design.hozo) | フローの E2E テストの口と、要求ごとの、テストの入れ物の口を Rust で出す相乗り `rust-design` が出すコードの形と、仕様を断る決まりと、warning で知らせる決まり。言語によらない決まりの持ち主は、ファイルの頭の説明が指す。形を、なぜ、そう決めたかの持ち主は、`plugins/rust-design/spec/decisions/` | `plugins/rust-design` |
| [`plugins/rust-cli/spec/rust-cli.hozo`](../plugins/rust-cli/spec/rust-cli.hozo) | 語彙 `cli` の CLI の骨組みを出す Rust の相乗り `rust-cli` が出すコードの形（`hozo-runtime` の、モジュール `hozo_runtime::cli` の名前を含む）と、仕様を断る決まりと、warning で知らせる決まり。振る舞いの持ち主は、`plugins/cli/spec/cli.hozo` の約束 `cli.contracts.Run`。形を、なぜ、そう決めたかの持ち主は、`plugins/rust-cli/spec/decisions/` | `plugins/rust-cli`、`plugins/rust/runtime` |
| [`plugins/db/docs/plugin-db.md`](../plugins/db/docs/plugin-db.md) | 語彙のプラグイン `db`: `db` の語彙の、言語にも保存先にも依らない決まり（どの状態が表か、`read` と効果のデコレータが、宣言の何と合うか）と、診断の補足。使い方の決まり（反した仕様を断る要求。DB_REQ11〜）の持ち主は、`plugins/db/spec/requirements.hozo`。保存の上の約束（保存先に出すトランスパイラが満たすこと）の持ち主は、`plugins/db/spec/db.hozo` | `plugins/db`、`plugins/db/dbvocab` |
| [`plugins/go-sqlite/docs/plugin-go-sqlite.md`](../plugins/go-sqlite/docs/plugin-go-sqlite.md) | `db` の状態を SQLite の表と読み書きにする相乗り `go-sqlite` の、診断の補足。出すコードの形と振る舞いの持ち主は、`plugins/go-sqlite/spec/go-sqlite.hozo` | `plugins/go-sqlite` |
| [`plugins/http/docs/plugin-http.md`](../plugins/http/docs/plugin-http.md) | 語彙のプラグイン `http`: `http` の語彙の、経路と、診断の補足。使い方の決まり（反した仕様を断る要求。HTTP_REQ7〜）の持ち主は、`plugins/http/spec/requirements.hozo`。HTTP の通信の上の形（言語に依らない約束）の持ち主は、`plugins/http/spec/http.hozo` | `plugins/http`、`plugins/http/httpvocab` |
| [`plugins/go-http/docs/plugin-go-http.md`](../plugins/go-http/docs/plugin-go-http.md) | `http` の op を `net/http` のハンドラにする相乗り `go-http` の、対象と、診断の補足。出すコードの形と振る舞いの持ち主は、`plugins/go-http/spec/go-http.hozo` | `plugins/go-http` |
| [`plugins/cli/spec/cli.hozo`](../plugins/cli/spec/cli.hozo) | 語彙のプラグイン `cli`: `cli` の語彙の宣言と意味と、生成した CLI の、言語に依らない振る舞い（引数の解釈、終了コード、表示、使い方。約束 `cli.contracts.Run`）。なぜ、そう決めたかの持ち主は、`plugins/cli/spec/decisions/` | `plugins/cli` |
| [`plugins/go-cli/docs/plugin-go-cli.md`](../plugins/go-cli/docs/plugin-go-cli.md) | `cli` の語彙を Go の CLI にする相乗り `go-cli` の、対象と、診断の補足。出すコードの形の持ち主は、`plugins/go-cli/spec/go-cli.hozo` | `plugins/go-cli` |
| [`plugins/go-design/docs/plugin-go-design.md`](../plugins/go-design/docs/plugin-go-design.md) | 設計の図の語彙（`prd.business.flow`、`prd.usecase.of`、`prd.ref`）から、フローの E2E テストの口と、要求ごとの、テストの入れ物の口を出す相乗り `go-design` | `plugins/go-design` |
| [`main/docs/diagnostics.md`](../main/docs/diagnostics.md) | 診断の形、表示、終了コード | `main/internal/diag` |
| [`main/docs/cli.md`](../main/docs/cli.md) | `hozoc` の振る舞いと `main/spec/cli.hozo` | `main/spec/cli.hozo`、`main/internal/app`、`main/cmd/hozoc-old` |
| [`main/docs/lsp.md`](../main/docs/lsp.md) | 言語サーバーが提供する機能の一覧と、本体への前提条件。まだ作っていない機能。話す範囲と、各機能の中身の持ち主は `main/spec/lsp.hozo` の `hozo.lsp.server.Requirement` | `main/internal/lsp` |
| [`packages.md`](packages.md) | ディレクトリ、Go のモジュール、依存の向き、生成するもの。パッケージごとの責務と API の文書（持ち主ごとに一つ）の一覧は、`packages.md`「パッケージ」の表 | 全体 |
| [`testing.md`](testing.md) | テストの置き場と書き方、CI | `tests/`、`.github/workflows` |
| [`editors/vscode/docs/editors.md`](../editors/vscode/docs/editors.md) | VS Code 拡張と、シンタックスハイライト（色を付けるものと、その理由）、TextMate の文法 | `editors/vscode` |
| [`ide/docs/tools.md`](../ide/docs/tools.md) | 誰が、何のために、どの道具（IDE、MCP サーバー、言語サーバー、VS Code 拡張、CLI）で、何をするか。道具の境目と、共有する操作、作る順（前提のほかは、案） | — |
| [`ide/docs/ide-scenarios.md`](../ide/docs/ide-scenarios.md) | IDE の設計の段 1: 設計する人のユースケースの、具体例の上の筋書き（案） | — |
| [`ide/docs/ide-methods.md`](../ide/docs/ide-methods.md) | IDE の設計の段 1: サンプル `order-app` を、設計の手法（UML など）に写した結果。調べの記録 | — |
| [`ide/docs/ide-needs.md`](../ide/docs/ide-needs.md) | IDE の設計の段 2: 筋書きが要る情報と操作。今、どこから得られるか（案） | — |
| [`ide/docs/ide-screens.md`](../ide/docs/ide-screens.md) | IDE の設計の段 3: 設計の場であるノート（自由なキャンバス）、ノートに置ける図形と線と塊、ノートのほかの場、移り方、割り当ての確かめ（前提のほかは、案） | — |
| [`ide/docs/ide-shapes.md`](../ide/docs/ide-shapes.md) | IDE の設計の段 3: ノートに置く図形と線を、プラグインが定義する仕組み（前提のほかは、案） | — |
| [`ide/docs/ide-chain.md`](../ide/docs/ide-chain.md) | IDE の設計の段 3: 設計の手法の部品ごとに、描くと、仕様の何に反映され、どんなハーネスが生まれるか（対応の表は、案） | — |
| [`ide/docs/ide-harness-trial.md`](../ide/docs/ide-harness-trial.md) | IDE の設計の段 3 の確かめ: ハーネスのプレビュー（節ごとの二つの強度）を、サンプル `order-app` に当てて、数えた記録 | — |
| [`test-weight-trial.md`](test-weight-trial.md) | 求めるテストの重さを、サンプル `order-app` と `shop-server` で数えた記録: 入口ごとのケースの数、人か AI が書くものと Hozo が作るもの、道の上に、人か AI が書いた中身がないケース、例外の広がり（記録） | — |
| [`wiring-trial.md`](wiring-trial.md) | R6 の、配線の綴りの確かめ: 文法の全体の案と、サンプル `order-app` の op の書き直しと、分かったこと（記録） | — |
| [`ide/docs/ide-mock.md`](../ide/docs/ide-mock.md) | IDE の設計の段 4: ノートの見本（`ide-mock/notes.html`）と、筋書きをなぞって分かったこと（案） | — |
| [`ide/docs/ide-stack.md`](../ide/docs/ide-stack.md) | IDE の設計の段 5: 動きの要件、枠組みを選ぶ規準、候補の比べ、動く試作で確かめること（案） | — |

## 言葉

二つ以上の文書で使う言葉は、一つの文書が定義し、ほかの文書は同じ意味で使う。似た言葉の持ち主:

| 言葉 | 持ち主 |
|---|---|
| 設計書、§n（出発点のアイデア集の呼び名。仕様の持ち主ではない） | この文書の「設計書という呼び名」 |
| 関数（op、`read`、効果の総称。宣言の頭は `fn`） | `main/docs/grammar.md`「関数の宣言」 |
| 関数の型（関数の宣言の、`)` の後ろの `:` から始まる部分: 戻り値と、`throws`、`reads`、`effects` の節） | `main/docs/grammar.md`「関数の宣言」 |
| プラグイン（入れるもの）、トランスパイラ（設定が選ぶ変換） | `plugins/language/docs/plugin-protocol.md`「この文書が決めること」 |
| 入っているプラグイン、使うプラグイン | `plugins/language/docs/plugin-protocol.md`「探索」 |
| 単位 | `main/docs/config.md`「単位」 |
| 基底、相乗り、単位の基底、単位の言語 | `main/docs/config.md`「基底と相乗り」 |
| 継ぎ目、単位の継ぎ目（op の「中身」と「外側」） | `main/docs/config.md`「継ぎ目」。Go での形（`Seams`、中身の名前）は `plugins/go/spec/go.hozo` の `Requirement.GO_REQ10` |
| 解釈する（トランスパイラが、デコレータを）、設定が解釈するデコレータ | `main/docs/config.md`「解釈するトランスパイラ」 |
| 型の置き場、「名前空間が基底の出力を持つ」 | `main/docs/config.md`「型の置き場」 |
| 単位の対象（単位が対象にする名前空間）、Dir(U, N) | `main/docs/config.md`「単位の対象」 |
| 単位の対象の宣言、出力（単位と、その単位が出力する名前空間の組） | `main/docs/config.md`「in」 |
| 出力の対象（基底が一つの出力に出す宣言） | 言語の約束 `language.contracts.Base.Targets`（`plugins/language/spec/language.hozo`）。Go での形の置き場は `plugins/go/spec/go.hozo` の `Requirement.GO_REQ1`、Rust では `plugins/rust/spec/rust.hozo` の `Requirement.RUST_REQ1` |
| 定義のパッケージ、入口のパッケージ、内側のフォルダ | `plugins/go/spec/go.hozo` の `Requirement.GO_REQ2` の「内側のフォルダと入口」 |
| op の置き場、形で決まる問い合わせ、問い合わせ、命令 | `plugins/go/spec/go.hozo` の `Requirement.GO_REQ7` の「op の置き場」、`Requirement.GO_REQ7` の「状態の単位」 |
| テストのパッケージ、単体テストの口（人か AI が中身を書く関数の、結果ごとのケースを受け取る口）、効果の入口の確かめ | `plugins/go/spec/go.hozo` の `Requirement.GO_REQ12`、`Requirement.GO_REQ7` の「効果の入口の確かめ」。Rust では `plugins/rust/spec/rust.hozo` の `Requirement.RUST_REQ12`。言語によらない決まりのうち、何を担保し、誰が何を書くかは `ide/docs/ide-chain.md`「テストの規約」「ステートマシン図」、対象、ケース、ラベル、確かめることは、言語の約束 `language.contracts.Base.UnitTests`、`language.contracts.Base.DecoratorTests`（`plugins/language/spec/language.hozo`） |
| 通信の形（HTTP の要求と応答の JSON） | `plugins/http/spec/http.hozo` の分類 `http.contracts.Wire` |
| インテグレーションテストの口（入口のデコレータを持つ op の、結果ごとのケースを受け取る口。HTTP の入口のもの） | `plugins/go-http/spec/go-http.hozo` の `Requirement.GOHTTP_REQ4`。言語によらない決まりは `ide/docs/ide-chain.md`「テストの規約」の「インテグレーションテスト」 |
| E2E テストの口（フローの op の、ケースを受け取る口）、要求の、テストの入れ物の口、要求の分類、指している設計 | `plugins/go-design/spec/go-design.hozo` の `Requirement.GODESIGN_REQ3`、`Requirement.GODESIGN_REQ4`、`Requirement.GODESIGN_REQ5`。Rust の形は、`plugins/rust-design/spec/rust-design.hozo` の `Requirement.RUSTDESIGN_REQ10`、`Requirement.RUSTDESIGN_REQ3`、`Requirement.RUSTDESIGN_REQ4`。言語によらない決まりは `ide/docs/ide-chain.md`「テストの規約」の「E2E テスト」「要求のテスト」と、`plugins/design/spec/prd.hozo` の約束 `prd.contracts.RequirementTests`（どのケースが要求か、指している設計、二つの warning）と `prd.contracts.FlowTests`（どの op がフローか、口の振る舞い、フローを断る条件） |
|書き出しの対象（一度の `hozoc build` が書き出す出力） | `main/spec/cli.hozo` の `write` |
| 基底の状態、状態の分類、値の分類 | `main/docs/check.md`「状態の形」 |
| op の分類、標準の分類、型で決まる分類、述語で決まる分類 | `main/docs/check.md`「分類」 |
| 読む op、内部の op、純粋 | `main/docs/check.md`「reads」「export」「純粋」 |
| 直に読む状態、直に持つ効果、デコレータが運ぶもの（`Op.carried`） | `main/docs/check.md`「デコレータが運ぶ reads と effects」 |
| IDE（エンジニアでない人が、プロジェクトを開いて設計する道具。VS Code などは「エディタ」と呼び、IDE とは呼ばない。決定 REPO_ADR1 の「IDE」は、エディタのこと）、MCP サーバー、担い手（設計する人、AI、エンジニア）、ユースケースの名前、入口（仕様の中の、誰からも呼ばれない op） | `ide/docs/tools.md`「道具」「担い手」「ユースケース」「試作で分かったこと」 |
| ノート（IDE の、自由なキャンバス。設計は持たず、配置と自由な図形だけを持つ）、結ばれた図形と自由な図形、宣言の線と導いた線、塊、アウトライン、コンテキスト（詳細に設計する単位。名前空間） | `ide/docs/ide-screens.md`「決まっている前提」「図形の二つの種類」「ノート」 |
| ただ一つの正（SSOT。Hozo の価値: 設計を言うものは、仕様だけ） | `requirements.md`「価値と位置づけ」「ただ一つの正」 |
| ハーネス（中身が仕様から外れないことを確かめる仕組みの全体） | `requirements.md`「ハーネス」 |
| 仕様の図（IDE の場の一つ。仕様の全体を、op と、その依存の図として、漏れなく出し、直す） | `ide/docs/ide-screens.md`「仕様の図」 |
| 領域（ノートの上の、設計図の一つ分の場。設計図の種類を一つ持ち、その図形しか置けない） | `ide/docs/ide-screens.md`「領域」 |
| 強度（op、効果、read の一つずつに出す、中身の強度と、設計を守る強度）、穴 | `ide/docs/ide-screens.md`「ハーネスのプレビュー」 |
| テストの規約、書かなければならないテスト（設計から決まるテスト。必要なテストケースが、用意されていて、通っていることを、Hozo が担保する。確かめる所は、三つに分かれる: 「担保すること」） | `ide/docs/ide-chain.md`「テストの規約」 |
| 要求（システムが、守らなければならないこと。約束と、同じもの。DESIGN_ADR12 より前の文書は、「約束」と書いている。そろえる残りは、未決: #233） | `ide/docs/ide-chain.md`「要求の文書」「要求トレーサビリティマトリクス」 |
| 出力を推論しない（プラグインの原則: op のデコレータは包むだけで、出すコードは型に依らない。op 以外は、宣言の全体から作る） | `plugins/language/docs/requirements.md`「出力を推論しない」 |
| op の中身に立ち入らない（基底の原則: op の中身に何が要るかを判定せず、言語の作法で関数に付くものを、どの関数にも同じ形で与える） | `plugins/language/docs/requirements.md`「op の中身に立ち入らない」 |
| 表の状態、表の model | `plugins/db/docs/plugin-db.md`「対象」「表」（語彙は `plugins/db/spec/db.hozo`「表と、しまい方」） |
| しまい方 | `plugins/go-sqlite/spec/go-sqlite.hozo` の `Requirement.GOSQL_REQ3`（語彙は `plugins/db/spec/db.hozo`「表と、しまい方」） |
| 項目の形、全体の形（要求のどこから読むか） | `plugins/http/docs/plugin-http.md`「対象」（語彙は `plugins/http/spec/http.hozo`） |
| 形の語、状態の型 | `main/docs/types.md`「形の書き方」 |
| 継承した model、元の model、継承している | `main/docs/types.md`「継承した model」 |
| インデックスの model（本体にインデックス `[名前: K]: V;` を書いた model。キーが決まっていない構造） | `main/docs/types.md`「インデックスの model」 |
| 絞り込み、型で決まる絞り込み、述語の要る絞り込み | `main/docs/types.md`「絞り込み」 |
| 「値がない」「返らない」（式の型） | `main/docs/types.md`「型の種類」 |
| 状態の単位（生成した Go の中の、状態ごとのインターフェース。設定の単位とは別） | `plugins/go/spec/go.hozo` の `Requirement.GO_REQ7` の「状態の単位」 |
| 語彙の名前空間 | `main/docs/vocab.md`「語彙の名前空間」 |
| `main/spec/cli.hozo`（hozoc 自身の仕様）と `plugins/cli/spec/cli.hozo`（語彙 cli） | `main/docs/cli.md`「cli.hozo」 |
| hozoc の担い手（`Actor`）と、hozoc の要求（`Requirement`） | `main/spec/cli.hozo` の、その名前の分類 |

## 書き方

一段落に一つの主張を、見出しの下に置く。別の文書が決めたことは、その文書と見出しを名指しして引き、書き写さない。決めた理由は、決定に置く（持ち主の `spec/decisions/`。書き方は `plugins/design/spec/adr.hozo` の頭のコメント）。未決の点の問いの中身は、文書に置かず、issue に置く。文書のその所には `未決: #N` だけを置く（リポジトリ直下の `CLAUDE.md`「未決の点は、issue に置く」）。
