# テスト

## この文書が決めること

テストの置き場、書き方、CI で確かめること。品質の要件の持ち主は `docs/requirements.md`「品質の要件」で、ここはそれを満たす手順。

## テストの置き場

テストは、確かめるものの持ち主の、Go のモジュールに置く（モジュールの一覧は `docs/packages.md`「モジュール」。決定 REPO_ADR121）。

| 置き場 | 確かめるもの | 本体の使い方 |
|---|---|---|
| `main/internal/<パッケージ>/` | 本体のパッケージ一つ（「単体テスト」） | import する |
| `main/tests/` | 本体の振る舞い: 規則ごとのテスト、コーパス、hozoc 自身の検査、`View` | 「走らせる hozoc」に並べたテストは、hozoc の実行ファイルを走らせる。ほかは、import する（`main/internal/`） |
| `plugins/<名前>/` | プラグイン一つ（「プラグインの統合テスト」と、関数ごとの「単体テスト」） | テストのファイルから、テストの補助 `main/hozotest` だけを import する |
| `tests/`（リポジトリのルート） | リポジトリ全体の決まり（依存の向き、モジュールの `go.mod`、生成物の一致、実行ファイルがないこと）と、本体と、全部のプラグインを通すもの（サンプル、プラグインの診断が `hozoc build --no-emit` で出ること） | hozoc の実行ファイルを走らせる（「走らせる hozoc」）。段取りだけ、`main/hozotest` を import する |

- **`tests/` は、本体の中を import できない**（別のモジュール。Go の `internal` の仕組み）。本体を使うときは、利用者と同じく、実行ファイルを通す。
- **本体のテストは、プラグインを、本体が起動するものとして使う**（`plugins/` の WASM を、置き場で指す）。プラグインのパッケージのうち、import するのは、`plugins/language/go/` の下だけ（`docs/packages.md`「依存の向き」）。
- **`tests/` の段取り**（サンプルの設定とマニフェストを読む、まだ動かせないトランスパイラの代役を置く）は、本体の、テストの補助（`main/hozotest`）から得る: 読み方を、テストの側で、もう一度書かない。`hozoc` そのものは、実行ファイルで走らせる。今の実装を消した後に、`main/hozotest` に依るテスト（リポジトリの直下の `tests/` の段取りと、「プラグインの統合テスト」のプラグインのテスト）を、何で走らせるかは、未決: #421。
- **この節の、頭の決まりと、上の表は、今の実装（`main/`）と、プラグインのもの。** 作り直す hozoc の、実行ファイルを走らせるテストの、入力と期待は、その期待を持つ設計の単位（プロジェクト）のルートの下の `tests/` に置く（決定 REPO_ADR156）。期待が、どのプロジェクトの設計にも属さないものだけが、リポジトリの直下の `tests/`。受け入れのハーネスは、次の表の段（決定 REPO_ADR152）で、そのプロジェクトの設計を置いた後に、移す。それまでは、次の表の「今の置き場」のまま。移した入力と期待を読むテストのコードは、そのプロジェクトのクレートの `tests/` に置く（決定 REPO_ADR157）。`cli/` のテストは `hozoc` を走らせ、`apps/lint/` のテストは、リンターのクレートを呼ぶ（決定 REPO_ADR158）。どのコマンドに、どのテストが当てるかは、「走らせる hozoc」。

| もの | 今の置き場 | 移す先 | 移す段 |
|---|---|---|---|
| 規則ごとのテストの例と、その既定の fixture | `main/tests/rules/` | `apps/lint/tests/rules/`（その規則の、要求のケースを持つプロジェクト。今は、すべてリンター: 決定 REPO_ADR143） | 段 1 |
| コーパスと、そのゴールデン | `main/tests/corpus/` | `cli/tests/corpus/` | 段 1 |
| にせもののプラグインのソース（「環境からの独立」） | `main/internal/fakeplugin/cmd/fakeplugin` | `apps/plugin-host/tests/plugins/fake/` | 段 2 |
| サンプル | `tests/samples/` | 移さない（どのプロジェクトの設計にも属さない） | — |

- **作り直す hozoc のプロジェクトの、要求ごとのテスト**は、そのクレートの `tests/requirements.rs`（決定 REPO_ADR175）: 相乗り `rust-design` が出す口 `Requirements`（`plugins/rust-design/spec/rust-design.hozo` の `Requirement.RUSTDESIGN_REQ3`）を実装し、`run_requirements` で走らせる。`cargo test` が走らせる。

## 走らせる hozoc

受け入れのハーネス（規則ごとのテスト、コーパス、サンプル。決定 REPO_ADR139、REPO_ADR152）は、hozoc の実行ファイルを走らせる。ただし、作り直した hozoc の、規則ごとのテストは、実行ファイルを通さず、リンターのクレートに当てる（決定 REPO_ADR158）。作り直しの間、コマンドは二つあり、名前で分ける（決定 REPO_ADR154）。

| コマンド | 実装 | 今、当てるハーネス |
|---|---|---|
| `hozoc-old` | 今の実装（`main/cmd/hozoc-old`） | すべて |
| `hozoc` | 作り直したもの（`cli/`） | なし（段 1 で、コーパスの `check.txt`、段 2 で、コーパスの `emit/`: `cli/` の Rust のテストが当てる。サンプルは、`TestSamples` のサブテストが当てる。規則ごとのテストは、`hozoc` を通さず、リンターのクレートに当てる。決定 REPO_ADR152、REPO_ADR157、REPO_ADR158） |

- **ハーネスのテストは、コマンドごとのサブテストを持つ**: `main/tests/` の `TestRules`、`TestCorpusCheckGolden`、`TestCorpusEmitGolden` と、`tests/` の `TestSamples`。サブテストの名前の頭が、コマンドの名前（`TestRules/hozoc-old/CLS_REQ1/ng_1`）。表の「今、当てるハーネス」にない組み合わせのサブテストは、作らない。`hozoc` のサブテストを足すのは、`TestSamples` だけ（次の項目）。
- **作り直した hozoc に当てる、規則ごとのテストと、コーパスのテストは、Go のサブテストを足さず、プロジェクトの Rust のテストとして置く**（決定 REPO_ADR157）: 入力と期待を持つプロジェクト（「テストの置き場」の表の「移す先」）のクレートの `tests/` に置き、`cargo test` で走らせる。置くのは、その部分を通す段の中（段 1: 規則ごとのテストと、コーパスの `check.txt`。段 2: コーパスの `emit/`。決定 REPO_ADR152）。置いて、飛ばすことは、しない。`make test` と CI は、置いた段から、`cargo test` も走らせる。Rust のテストの名前と、選び方は、置く段で、ここに書く。
- **IR 生成のクレートの Rust のテスト（規則ごとのテスト）は、`apps/analyzer/tests/rules.rs`**（決定 REPO_ADR176、REPO_ADR179、REPO_ADR181）: 通すエラーコードの一覧（`passing!`）のコードごとに、テストが一つ（名前は、コードの小文字: `syn_req3`）で、その中のケースが、例一つ。例は、ファイル一つ（`SYN_REQ3/ng_recovery.hozo`）か、ディレクトリ一つ（`RES_REQ6/ng_1/`。規則のディレクトリの `plugins/` は、例ではない）。ファイルの例は、そのファイル一つを、ディレクトリの例は、直下の `.hozo` のすべてを、名前の順に、一度の op `hozo.analyzer.parse` に渡す（渡すパスは、ファイルの名前: `a.hozo`）。語彙のファイルは、例の設定（`hozo.toml`）とプラグインのマニフェストから、設定のツール（op `hozo.config.load`、`hozo.config.vocabulary`）が選んだものを、`parse` の二つ目の引数に渡す（例の設定と `plugins/` の探し方は、`rules.rs` の頭のコメント）。コードで選ぶ。通る例（`ok_*`）は、一覧に依らず、規則のディレクトリのすべてのものを、IR 生成が診断を一つも返さないことで確かめる（決定 REPO_ADR181。テストは `ok_examples_have_no_diagnostics`。例の設定が表 `[hozo]` に鍵 `projects` か `imports` を書く例は、外す: #251）。

```bash
(cd apps/analyzer && cargo test --locked --test rules syn_req3)
```

- **リンターの Rust のテスト（規則ごとのテスト）は、実行ファイルを走らせない**（決定 REPO_ADR158）: リンターのクレートを、ライブラリとして呼び、返った診断の集合を、「ファイル、行、重さ、エラーコード」の組で、例の注釈と比べる（「規則ごとのテスト」。そこの、実行ファイルを走らせる所、json を読む所、終了コード、にせもののプラグインは、`hozoc-old` に当てる `TestRules` だけの決まり）。プラグインは起動せず、にせもののプラグインも置かない。リンターのクレートが、規則ごとのテストを通した所で、`cli/` を待たずに、`cargo test` と CI に載せる。`hozoc` を通した確かめ（コーパス、サンプル、json の診断の形、終了コード）は、`cli/` のテストと `TestSamples` が持つ。
- **`main/tests/` の `TestRules`、`TestCorpusCheckGolden`、`TestCorpusEmitGolden` は、`hozoc-old` のサブテストだけを持つ**: 切り替えまで、同じ入力と期待を、移した先から読んで、`hozoc-old` に当て、切り替えで、今の実装と一緒に消える。
- **比べ方（何を走らせ、出力の何を、期待の何と比べるか）の持ち主は、「規則ごとのテスト」「コーパス」**。Rust のテストは、その決まりのとおりに書く（規則ごとのテストの、走らせ方は除く: 前の前の項目）。Go のテストと結果が食い違ったら、文書に照らして、誤っている方を直す。
- **Go のテストで、どちらに当てるかは、`-run` で選ぶ**。書かなければ、表の「今、当てるハーネス」の組み合わせ、すべて（`make test` と CI）。

```bash
(cd main && go test ./tests -run 'TestRules/hozoc-old' -count=1)
```

- **ほかの、実行ファイルを走らせるテスト**（`main/tests/` の `TestUnitsCorpus`、`TestViewDeliveredToPlugin`。`tests/` の、生成物の一致と、プラグインの診断）は、`hozoc-old` を走らせる。`TestViewDeliveredToPlugin` は、実行ファイルがプラグインに渡した `View` を、今の実装の `main/internal/project` の `View` と比べる。
- **`main/tests/` の、ここにないテスト**は、実行ファイルを走らせず、今の実装（`main/internal/`）を import する。
- 実行ファイルは、パッケージのテストの初め（`main/tests/main_test.go` と `tests/main_test.go` の `TestMain`）に、その Go のテストが走らせるコマンドを、それぞれビルドする。

## 規則ごとのテスト

`main/tests/rules/<エラーコード>/`（`main/tests/rules/RES_REQ1/`）に、その規則が通る例 `ok_*.hozo` と落ちる例 `ng_*.hozo` を少なくとも一つずつ置く。対象は `.hozo` と `hozo.toml` だけで出せる診断（`main/spec/diagnostics/rule.hozo` の分類 `hozo.diagnostics.Rule` のケース）。プラグイン・言語サーバーでしか出ないもの（GO_REQ*、GOVALID_REQ*、GOSQL_REQ*、GOHTTP_REQ*、GOCLI_REQ*、HTTP_REQ*、DB_REQ*、VALID_REQ*、MAN_REQ*、PLG_REQ*、LSP_REQ1）は、それぞれのパッケージの単体テスト（下）で確かめる。期待を例のそばに置くために、このコメントの形にする。

- 落ちる例は、診断が出る行の末尾に `// ERROR: <エラーコード>` か `// WARN: <エラーコード>` のコメントを書く。同じ行に複数なら `// ERROR: A, B`。
- `hozoc-old` に当てる `TestRules` は、例ごとに、一時ディレクトリにプロジェクトを組み（設定は、規則のディレクトリの `hozo.toml`。なければ `main/tests/rules/hozo.toml`）、そこで `hozoc build --no-emit --format json` を走らせ（「走らせる hozoc」）、その診断（`main/docs/diagnostics.md`「json」）の集合を「ファイル、行、重さ、エラーコード」の組で比べる。診断を持たない終わり方（終了コードが 0、1、2 のほか。`main/docs/diagnostics.md`「終了コード」）は、失敗（決定 REPO_ADR155）。期待にない診断、出なかった期待はどちらも失敗。
- `hozo.toml` の単位はトランスパイラを要る（`main/docs/config.md`「単位」）ので、マニフェストだけのプラグインの fixture を置く: 既定のもの `main/tests/rules/plugins/std`（基底 `go` / `go-b` / `ts` と、`go` に相乗りする `go-x`、`go` と `go-x` に相乗りする `go-y`）と、規則のディレクトリの `plugins/`（その規則のためのもの）。どちらも各例のプロジェクトの `plugins/` に写す。既定の `main/tests/rules/hozo.toml` は、名前空間 `a` をトランスパイラ `go` で出力する単位一つ。`hozoc build --no-emit` は、プラグインを起動するので、`TestRules` は、fixture のマニフェストの `wasm` の場所に、にせもののプラグイン（「環境からの独立」）を置く: 診断も、ファイルも、返さないので、出るのは、hozoc 自身の診断だけ。
- **既定の fixture の `go` は、ほかの規則の例が付ける、本体のないデコレータを、`interprets` に並べる**（`main/tests/rules/plugins/std/hozo-plugin.toml`）。並べないと、単位の対象の宣言にデコレータを付けたどの例にも、CFG_REQ19（`main/docs/config.md`「解釈するトランスパイラ」）が出て、その例が確かめたい診断に、混ざる。例に、新しい名前の、本体のないデコレータを足したら、そこに足す（足し忘れは、期待にない CFG_REQ19 として、テストが落ちて分かる）。CFG_REQ19 そのものの例は、何も解釈しない基底を持つ、自分の fixture（`main/tests/rules/CFG_REQ19/plugins/interp`）を使う。
- なくした規則（前の ID の CFG-8、THROWS-1 など。一覧は `main/docs/diagnostics.md`「前の ID」）は、ディレクトリを持たない。配線の op の節が、照合されて、エラーにならないこと（`main/docs/check.md`「状態に触れるもの」の「節に書く要素」）は、REL_REQ3 の `ok_4`（`throws`）と、STATE_REQ5 の `ok_2`（`reads`、`effects`: 計算した分を、書いていない場合）が確かめ、計算した分にない効果と状態を書いたときに、warning だけが出ることは、EFF_REQ2 と READS_REQ2 の `ng_1` が確かめる。上書きは、REL_REQ3 の `ng_4`、`ng_5`、`ok_3` が確かめる。足した規則（CFG_REQ12〜CFG_REQ16、NS_REQ5、STATE_REQ5〜STATE_REQ8、MATCH_REQ8、CLS_REQ8）のディレクトリを足す（CFG_REQ16 は、同じデコレータを `seams` に書いた二つのトランスパイラを、規則のディレクトリの `plugins/` に置く）。
- メッセージの文言は比べない（変えやすくするため）。文言はゴールデン（下）で確かめる。
- 文法で閉じている規則（断り方の例外を持たない要求のうち、説明が、文法で閉じると言うもの。一覧は `main/tests/rules_test.go` の `grammarClosed`）は、構文エラーになる例を `ng_*.hozo` に置き、`// ERROR: SYN_REQ3` で確かめる。
- なくした書き方（`main/docs/grammar.md` の、新しい書き方をメッセージで示して SYN_REQ3 にするもの: `throws A | B`、`exception X: T`、引数の括弧のない `effect fn e: effects s.post`、`exception X()`、`throw X()`、`model A is B`、フィールドの既定値、分類の `default;`、`condition`、`default =>` のアーム、ケースの並びの `|`、配線の `const`、丸括弧のない `match` の頭、デコレータの宣言の `classify … case`、頭に `fn` のない関数の宣言、`op fn`、節の前に `:` のない関数の型（`fn f() throws E`）、`:` の後ろに何もない関数の型、`read fn` と `effect fn` の `on`、状態の遷移の、宛先の後ろの `:`、デコレータの宣言の、付ける先の並びの `|`、`Record<K, V>`、絞り込んだ型の `C.K<T>`、行の遷移の矢印（`as 前 -> 後`）と `any` とケースの並び）は、`main/tests/rules/SYN_REQ3/` に `ng_*.hozo` を一つずつ置く。メッセージの文言は、`main/internal/syntax` の単体テストが確かめる。

## コーパス

`main/tests/corpus/<名前>/` に、設計書の例を集めたプロジェクト（`hozo.toml` と `.hozo`）を置く。

- `design/`: 設計書 §5〜§11 の例を名前空間ごとに一つのファイルにまとめたもの。設計書の例を出発点に、今の文法と決まりで書き、足した宣言は、そのディレクトリの `README.md` に一覧する。設計書との違いは、追わない（決定 REPO_ADR18）。
- `view/`: プラグインが受け取る `View`（`plugins/language/docs/ir.md`「その名前空間から見た IR」）を端から端まで確かめるためのサンプル。`plugins/language/docs/ir.md`「正規化」の各行と `main/docs/check.md`「計算」の各手順を一か所ずつ使う。プラグイン `plugins/view-dump` のトランスパイラ `view-dump`（`requires` を持たない、テストのための基底）が、受け取った `View` を `view.json` として書き出す。`api`、`web`、`page` の三つの単位が、どれもそれを使う（`web` は `api` の型と、語彙 `browser.page` の型を使うので、その二つも同じ基底の出力を持つ。`main/docs/config.md`「型の置き場」）。`main/tests/view_test.go` が、`main/internal/project` の `web` の `View` をゴールデン `testdata/expected/view.web.json` と比べ、要求ごとの期待値を文書の見出しの名前のサブテストで明示し、実物の `hozoc build` がプラグインに渡した `View` が同じであることを確かめる。見出し → 構文の対応と想定する warning は `README.md`。
- 各コーパスについて、`hozoc build --no-emit` の text 出力をゴールデン `main/tests/corpus/<名前>/testdata/expected/check.txt` と比べる。warning も含む（`main/tests/corpus_emit_test.go` の `TestCorpusCheckGolden`）。
  - コーパスの単位のトランスパイラは、基底だけなので、語彙のデコレータと、コーパスが自分で宣言したデコレータには、付けた所ごとに CFG_REQ19 が出る（`design` で 64、`view` で 35、`units` で 5、`model` で 1）。ゴールデンが、その一覧を持つ。コーパスの `.hozo` を、診断のない入力として使うテスト（`main/internal/app`、`main/internal/lsp`）は、にせもののトランスパイラに、コーパスのデコレータを `interprets` として名乗らせる（`main/internal/fakeplugin` の `DesignDecorators`）。
- `emit` のゴールデン: `main/tests/corpus/<名前>/testdata/expected/emit/` に書き出したファイルの木（`.hozoc-outputs.json` を含む）を置き、実際に一時ディレクトリに書いて比べる。単位のトランスパイラは、リポジトリの `plugins/` の本物（基底 `go`）で、`HOZO_PLUGIN_PATH` として渡す（`view` だけは、コーパスの `plugins/view-dump`）。差分はファイルごとに示す（同 `TestCorpusEmitGolden`）。ゴールデンをすべて `testdata/` の下に置くのは、ゴールデンの `.go` を `go build ./...` / `go vet ./...` がパッケージとして拾わないため（Go は `testdata` を無視する）。一時ディレクトリにはリポジトリの `go.mod` を写し、`ir/` `plugin/` `plugins/` `tests/` をシンボリックリンクで足す（`tests/generated_test.go` と同じ）。プラグインのマニフェストの `go run` がそこから解決でき、生成したコードの import パスも `github.com/mew-ton/hozo/<out>` に決まる。比べた後、書き出した Go のパッケージをその一時ディレクトリで `go vet` に通す（`runtime/` をシンボリックリンクで足す。ゴールデンと一致していても、コンパイルできない出力を見逃さないため）。
- **コーパスのゴールデンは、サンプルの期待する出力（「トランスパイラのテスト」）とは役目が違う。** サンプルは人が書いた仕様で、実装より先にあり、`-update` で書き直さない。コーパスのゴールデンは、実装が書いたものを `-update` で置き、差分をレビューで見る、後戻りの検出のためのもの（サンプルが使わない書き方 — union、述語で決まる分類、状態の分類と遷移、`bind`、値のアーム、直に呼ぶ組み込みの効果、引数を持つ `throw`、`@repeatable` — を広く通す）。
- ゴールデンの更新は、`main/` で `go test ./tests -update`。

コーパスごとの、`emit` のゴールデンの扱い（出力をトランスパイラに任せ、選択をなくしたときに決めた。決定 REPO_ADR9）:

| コーパス | 単位のトランスパイラ | `emit` のゴールデン |
|---|---|---|
| `design/` | `server` と `client` は `go`。使う型の置き場として、語彙の `http` と `browser.page` にも `go` の単位を足す | 持つ（基底 `go` が出したものに作り直す）。利用者が `valid` に足した制約（§6.5）は、`go-valid` を並べないので出力に現れない |
| `state/` | `go` | 持つ（作り直す）。状態の分類、遷移の効果、状態での `match`。IR の中身は `main/tests/view_test.go` の `TestStateCorpusIR` が見出しごとに確かめる |
| `units/` | 四つの単位とも `go` | 持つ（作り直す）。出力の単位（`main/docs/config.md`「単位」「単位の対象」「in」「型の置き場」）のサンプル: 同じ名前空間の二つの単位（どちらも自分の型を持つ）、`in` で絞った単位（`in` の外の op は、呼ばれていれば `Leaves` の口だけ、呼ばれていなければ出ない。型と状態はすべて出る）、子孫を名指しする単位、単位をまたぐ一方向の import（置き場は設定の順で最初の単位）。`main/tests/units_test.go` の `TestUnitsCorpus` が実物の `hozoc build` の出力を確かめる |
| `view/` | `view-dump`（上） | 持つ（`view.json` だけ。作り直す） |
| `model/` | `none`（テストのための基底。ファイルを返さない。中身は、にせもののプラグインの WASM: 「環境からの独立」）。出力したい `shop` のほかに、`shop` が使う例外の置き場として、`carrier` と `marks` にも `none` の単位を置く | 持たない。「モデルが先」（`docs/requirements.md`）のサンプルで、`main/tests/model_test.go` の `TestModelCorpus` が、IR と、前回の出力が消えることを確かめる |
| `calls/` | `none`（`model/` と同じ）。出力したい `shop` のほかに、`shop` が使う例外と、`calls` が呼ぶ別の名前空間の op の置き場として、`sql` と `billing` にも `none` の単位を置く | 持たない。`calls` の op、`implicit` の付いた関数、デコレータの `implicit calls`、引数のデコレータ、付け先ごとに重ねたデコレータのサンプルで、`main/tests/calls_test.go` の `TestCallsCorpusIR` が、IR を、文書から手で書いた JSON と比べる（`-update` では置き直さない） |
| `select/` | — | **コーパスごと消す。** 出力の対象をトランスパイラが選ぶ仕組み（`select`）のサンプルで、確かめる相手がなくなった。`tests/select_test.go` も消す。別の名前空間の op の口と、印のデコレータは `design/` が通る |

テスト用のプラグイン `tests/plugins/pick`（選択だけを返す代役）は消す。コーパスの `plugins/pick/` も消す。

`main/tests/parse_test.go` は、コーパスと、プラグインの語彙のすべての `.hozo` が構文エラーなしに解析できることを確かめる。語彙の宣言の持ち主は、語彙のプラグインのファイルで（`main/docs/vocab.md`「語彙のプラグインが配る語彙」）、文書に写しは、ない。

hozoc 自身（`main/spec/cli.hozo` と、`main/hozo.toml`）はコーパスには入れない。`hozoc build --no-emit` が error なしで通ることを `main/tests/selfcheck_test.go` で確かめ、`emit` の結果は「生成物の一致」で確かめる。

## 言語サーバーと check の一致

各コーパス（`main/tests/corpus/` の下のすべて。足せば自動で入る）について、`main/internal/project.LoadWith` を一度呼び（プラグインの探索には、コーパスの `emit` と同じく、リポジトリの `plugins/` を渡す）、`hozoc build --no-emit` の診断（プラグインの診断の分を除く: 言語サーバーは、解析では、プラグインを起動せず、後から足す。`main/spec/lsp.hozo` の `Requirement.PluginDiagnostics`。足した後の診断が、プラグインの診断の分を含めて、`hozoc build --no-emit` と同じであることは、同じパッケージの `testPluginDiagnosticsOnOpen` が、にせもののプラグインで確かめる）と `main/internal/lsp` が `publishDiagnostics` で送る診断（LSP の形から戻したもの）が同じ集合であることを確かめる（`main/internal/lsp` の `testCheckAgreement`。位置のエンコーディングは utf-16 と utf-8 の両方）。`LSP_REQ1` だけは言語サーバーにしか出ないので除く。診断のないコーパスでは「どちらも空」を確かめることになるので、設計書のコーパスに warning を一つ足したものでも確かめる。

## 生成物の一致

CI で `make generate`（モジュールごとの `go generate ./...` と、自己生成。`docs/packages.md`「自己生成の手順」）を実行し、`git diff --exit-code` で差分がないことを確かめる。対象は `docs/packages.md`「生成するもの」の表。`hozoc build` の分は `tests/generated_test.go` も確かめる: 一時ディレクトリに、リポジトリを、`make generate` と同じに写して、`hozoc` の実行ファイルで emit し、コミット済みの置き場（`docs/packages.md`「自己生成の手順」）とバイト単位で比べる（`make test` だけで遅れが分かる）。手で書いたファイルも置いてある置き場（`plugins/language/go/ir`）は、置き場の一覧（`.hozoc-outputs.json`）が並べるファイルと、一覧そのものだけを比べる。`main/tests/selfcheck_test.go` は、リポジトリ直下での `emit --dry-run` が、コミット済みの生成物とちょうど同じファイルを書く予定にすることを確かめる。


## 文書とコードの一致

文書が持ち主の事実のうち、コードから機械的に確かめられるものはテストにする。

- 規則ごとのテストがそろっていること（`main/tests/rules_test.go` の `TestRulesCoverDocs`。「規則ごとのテスト」）。
- 診断のコード: 本体の Go のコードが出しうる診断のコード（`GO-INTERNAL` は、拾うが、突き合わせない: 持ち主は `plugins/go/docs/plugin-go.md`「診断」で、`plugins/go` の統合テスト `TestInternal` が確かめる。プラグインが `errors` で返すコードと、`warnings` の要素に付けるコードを含む。要求と例外の形に移したプラグイン（トランスパイラの go、rust、go-valid、go-sqlite、go-http、go-cli、go-design と、語彙のプラグインの http、db、valid、cli。コードは `GOVALID_REQ8` の形）の分は、ここでは見ず、そのプラグインの統合テスト `TestErrorCodes` が、自分の仕様の例外と突き合わせる: `plugins/language/docs/requirements.md`「誤りは、要求に反した例外」）がどれも仕様（名前空間 `hozo.diagnostics`。`main/spec/diagnostics/`）のケースにあり、そのケースを指す例外の重さ（デコレータ `error` の二つめの引数。例外を持たないケースは、診断を出さない要求）がコードと合っていること（`main/tests/codes_test.go` の `TestDiagnosticCodesAreDocumented`。コードの側はソースを構文木で読んで集める）。文書が、診断の条件と重さの表を持たないことも確かめる（`TestDocsHaveNoDiagnosticTables`）。
- 診断のメッセージ: Go のコードの文字列が「設計書」を引いていないこと（`main/docs/diagnostics.md`「構造」。`main/tests/codes_test.go` の `TestMessagesDoNotCiteDraft`。コメントは見ない）。
- 依存の向き: `docs/packages.md`「依存の向き」の表が Go のパッケージの実際の import と同じで、箇条書きの規則がテストのファイルの import を含めて守られていること（`tests/deps_test.go`）。
- 決定の記録（`tests/decisions_test.go`。決まりの持ち主は `spec/decisions/README.md`）: 持ち主ごとの置き場のプロジェクトが、どれも `hozoc build --no-emit` を通ること（`TestDecisionProjects`）。ケースの名前が、持ち主の接頭語と、持ち主のファイルの並びで大きくなる番号で、百の位ごとのファイルと分類に入っていることと、同じ名前の決定が、二つの持ち主にないこと（`TestDecisionNumbers`）。テストが持つ持ち主の一覧（`decisionOwners`）の持ち主と接頭語の組が、どれも、`spec/decisions/README.md`「番号とファイル」の表にあること（`TestDecisionOwnersDocumented`）。文書、コード、仕様の中の、決定の名前の形の語（大文字、`_ADR`、数字。`GO_ADR12`）が、どれも、実在する決定の名前で、接頭語のない番号が残っていないこと（`TestDecisionReferences`）。
- 予約語（下の「予約語の一致」）。

確かめていないもの: 文書の「…」の引用が、実在する見出しを指すこと（未決: #263）。README の Hozo のコードが `hozoc build --no-emit` を通り、英語版と日本語版で同じであること（未決: #144）。

## 環境からの独立

テストの結果は、実行する人の環境に入っているプラグインに左右されない。プラグインの探索が見るプロジェクトの外の場所（`HOZO_PLUGIN_PATH` とホーム。`plugins/language/docs/plugin-protocol.md`「探索」）は、探索が自分では読まず呼ぶ側が渡すもので、プロジェクトを読むテストはどれも、それを渡さない（`project.Load`、`Home` が空の `app.App`、環境変数を返さない関数を渡した `cli.Main`。`hozoc` の実行ファイルを走らせるテストは、どれも、ホームを、空の一時ディレクトリに向け、`HOZO_PLUGIN_PATH` は、空にするか、次のどちらかにする）か、テストが作った一時ディレクトリか、リポジトリの `plugins/`（コーパス、サンプル、プラグインの統合テストの入力。単位のトランスパイラが、リポジトリの本物のプラグインだから）を渡す。確かめ方は、壊れたマニフェストを置いたディレクトリを `HOZO_PLUGIN_PATH` に、`.hozo/plugins` に壊れたマニフェストを置いたディレクトリを `HOME` に向けて、`go test ./...` がすべて通ること（`HOME` を変えるときは、`GOCACHE` / `GOMODCACHE` / `GOPATH` を元の値で明示する）。渡したときに探すことと、渡さなければプロセスの環境を読まないことは、`main/internal/plugin`、`main/internal/project`、`main/internal/app` のテストが確かめる。

- **にせもののプラグイン**: hozoc の側（起動、要求の形、応答の読み方）を確かめるテスト（`main/internal/app`、`main/internal/project`、`main/internal/lsp`）は、本物のプラグインではなく、`main/internal/fakeplugin` の、にせものを使う。SDK を通さずに、`plugins/language/docs/plugin-protocol.md`「emit」の、まとめた要求を読み、プラグインのディレクトリのファイルで決めた応答（トランスパイラ一つの答えのひな形。形の違う応答も）を返し、起動の回数と、受け取った頼みごとを、記録する。にせものも、WASM で、本物と同じ起動を通る（「プラグインの WASM」）。
  - にせものは、振る舞いを決めるファイルと、記録を、読み書きする。サンドボックスは、プラグインに、ファイルを見せない（`plugins/language/docs/plugin-protocol.md`「起動」）ので、テストだけが呼べる口（`main/internal/plugin` の `MountForTest`）で、にせものの置き場のディレクトリ一つだけを、にせものに見せる。この口は、テストのプロセスでなければ、panic する。マニフェストからも、設定からも、コマンドからも、届かない。
  - 振る舞いを決めるファイルが、一つもなければ（見せるディレクトリがなくても）、にせものは、ファイルを返さない答えを返す。実装のないプラグインの代役（`tests/samples/README.md`「飛ばす条件」）と、コーパスの、何も出さないプラグインと、規則ごとのテストの fixture は、これを使う。

この節の細部は、決定 REPO_ADR98 が決めた。

## 予約語の一致

`token.Keywords` と `main/docs/grammar.md`「予約語」の表が同じ集合であることを、文法の文書を読んで確かめるテスト（表の行を正規表現で拾う）。TextMate の文法は `token.Keywords` から生成するので、生成物の一致で足りる。核の型と形の名前（同「予約語」の 14 語。予約語ではない）は、`token.TypeNames` が、同じ段落の並びと一致することと、予約語にも、文脈キーワードにも入っていないことを、同じパッケージのテストが確かめる。

## プラグインのプロトコル

`main/internal/plugin` のテストは、`testdata/echo-plugin/`（テストの初めに、WASM にビルドする小さなプラグイン）を使い、次を確かめる。

- 要求がそのまま応答に写ること。標準エラーが、プラグインの名前を頭に付けて、流れること。
- 終了コードが 0 と 2 以外なら `Crashed`、JSON でない・形が違う（`plugins/language/docs/plugin-protocol.md`「応答の形」: 必須の項目がない、型が違う。知らない項目は通る）なら `MalformedOutput` になること。`wasm` のファイルがない・WASM として読めないなら `Crashed`。
- **サンドボックスが、効いていること**（同「起動」の、渡さないものの表）: プラグインが、ファイルを開けない（hozoc の作業ディレクトリのファイルも、絶対パスのファイルも、ディレクトリの一覧も）、環境変数が一つもない、引数がない、ネットワークに、つなげないこと、プラグインが待ち受けたアドレスに、外から、つなげないこと。時計が、今の時刻でないこと。テストだけの口（`MountForTest`）で見せたディレクトリは、言った WASM にだけ見え、取り消せば、見えないこと。
- **同じ要求に、同じ答えが返ること**: 時計と乱数を読んで答えに入れるプラグインを、二度、動かして、答えが同じこと。
- **動いているプラグインを、途中で止められること**: 終わらないプラグイン（回り続けるものと、眠り続けるもの）を動かし、やめさせると、すぐ戻り、次の起動が、動くこと。
- 機械の言葉に直したものを、覚える置き場: 言った場所の、WASM の内容のディレクトリに置かれること。置き場を作れなくても、動くこと。
- 置き場の大きさの上限（`plugins/language/docs/plugin-protocol.md`「起動」）: 上限を超えたら、最後に使った時刻の古いものから消え、上限の内に戻ること。その実行が使ったものは、上限を超えたままでも、消えないこと。上限の内なら、何も消えないこと。テストは、上限の値を、小さく差し替える（`main/internal/plugin` の `TestRunCacheLimit`）。

SDK（`plugins/language/go/sdk`）が、要求ごとに返す終了コードは、表（`plugins/language/go/sdk/testdata/request_head.json`）を読んで確かめる。`plugins/` のプラグインは、サンプル（「トランスパイラのテスト」）、それぞれの単体テスト（「単体テスト」）、生成物の遅れの検査（「生成物の一致」。プロジェクトを持つプラグイン: `tests/generated_test.go` の `pluginProjects`）で確かめる。

## プラグインの WASM

hozoc が起動するのは、WASM だけ（`plugins/language/docs/plugin-protocol.md`「マニフェスト」の `wasm`）。このリポジトリのプラグインの WASM は、リポジトリに入れず（`.gitignore` の `*.wasm`）、使う側が、ビルドする。

- **作り方**は、一つ: プラグインの main パッケージのディレクトリで `GOOS=wasip1 GOARCH=wasm go build -o <マニフェストの wasm の場所>`。`main/internal/wasmbuild` が、これを行う。
  - `wasmbuild.Build`: パッケージ一つ。中身が変わっていなければ、`go build` は、作り直さない（0.1 秒ほど）。
  - `wasmbuild.Repo`: リポジトリの下の、マニフェスト（`hozo-plugin.toml`）のあるディレクトリのうち、テストでない Go のファイルを持つもの、すべて（`plugins/` の下のプラグイン、`main/tests/corpus/view/plugins/view-dump`、サンプルの中のプラグイン）。
  - テストのパッケージは、並んで走るので、同じ WASM を、同時に作らないように、鍵のファイル（OS の一時ディレクトリ）で、順にする。
- **誰が、いつ、作るか**:

| 使う側 | 作るもの | いつ |
|---|---|---|
| `main/tests` のテスト（コーパス、`View`） | `wasmbuild.Repo` と、hozoc の実行ファイル（「走らせる hozoc」） | パッケージのテストの初め（`TestMain`） |
| `tests` のテスト（生成物の一致、サンプル、プラグインの診断） | `plugins/` と、サンプルの中の、実装を持つプラグイン、すべてと、hozoc の実行ファイル（「走らせる hozoc」） | パッケージのテストの初め（`tests/main_test.go` の `TestMain`。`main/internal/wasmbuild` は、import できないので、同じ `go build` を、自分で走らせる） |
| にせもののプラグイン（`main/internal/fakeplugin`。「環境からの独立」） | `cmd/fakeplugin` | はじめて置くとき。OS の一時ディレクトリに一つ作り、テストのプラグインのディレクトリには、その写しを置く |
| `main/internal/plugin` のテスト | `testdata/echo-plugin` | パッケージのテストの初め |
| `make generate`（`tools/selfgen`） | `plugins/` の `go`、`go-valid`、`go-cli`、`go-design` | 生成の前（`docs/packages.md`「自己生成の手順」） |

- `go run ./cmd/hozoc-old build --no-emit`（`main/` で。`CLAUDE.md`「確かめ方」の三つ目）は、WASM を作らない: 上のどれかが置いたものを使う。なければ、`Crashed` で、ファイルがないことを言う。テストを走らせずに、作るなら、`make plugins`（`Makefile` の `WASM_PLUGINS` に並べたプラグイン）。
- 機械の言葉に直したもの（`plugins/language/docs/plugin-protocol.md`「起動」）は、テストも、実行する人の、ふだんの置き場を使う（答えは、変わらない。`make generate` も、ホームを空に向けるが、置き場は、もとの場所を渡す）。

この節の細部は、決定 REPO_ADR99 が決めた。

## 単体テスト

- `main/internal/syntax`: 文法の各非終端記号について、受理する例と拒否する例。回復の後に読めた宣言が残ること。
- `main/internal/sema`: 解決の手続きの各段（`main/docs/resolve.md`「手続き」）、呼び出しの読み分けの各行（同「呼び出しの読み分け」）、型の互換の各規則（`main/docs/types.md`「互換」）、呼び出しの引数の各行（同「呼び出しの引数」）に一つずつ。
- `main/internal/check`: 計算（Sig の E / F / rel / succ、bind）は、小さな IR を直接組み立てて期待値と比べる。手順 0 の表の各行（op、効果、`read`、`throw` の呼び出し）を含める。設計書 §9 の `browser.logout` の例（`server.deleteSession` が不明、`removeToken` が起きている）を必ず含める。
- `plugins/go/golang`: 名前、型、置き場（テストのパッケージを含む）、import の名前（当たる名前、基底の非公開の名前 `ops` と `ptr`、`Reserve` した名前、テストのパッケージから見た N の入口）、入口で確かめる引数（`CheckedParams`。確かめない場合ごとに一つ）、op の置き場（配線、`never` を返す op、葉）と形（純粋な op も、`throws` のない op も、`ctx` を取り、`error` を返すこと）、状態の単位のメソッド（形で決まる問い合わせ、配線が直に呼ぶ操作、`read`、効果。効果の宛先の単位の各場合）と形、継ぎ目（継ぎ目を持つ op、`Seams` のメソッドの名前と並び、中身の名前）、定義のパッケージの公開の名前の一覧（`PublicNames`。種類ごとに一つ）、テストのパッケージの、基底の公開の名前の一覧（`PublicTestNames`）（`plugins/go/spec/go.hozo` の各表の行に一つずつ）。相乗りが使うのと同じ関数を、基底も使うことを前提に、ここで細かい場合分けを確かめる。
- `plugins/go/golang` の、テストの対応表とカバレッジ（`plugins/go/spec/go.hozo` の `Requirement.GO_REQ12` の「テストの対応表」、`Requirement.GO_REQ12` の「カバレッジを読む」）: `TestMap` は、段が一つ・二つ・三つの `t.Run`、走らせる関数が二つあるファイル、約束の形でない `t.Run`（名前がリテラルでない、中身がその場の関数でない、本体が空）。`ReadCoverProfile` は、三つの `mode`、頭の行が違うもの、壊れた行、同じ区切りが二度出てくるもの、測られていないファイル。
- `main/internal/testmap`: 対応表の形の各条件（PLG_REQ3。`plugins/language/docs/plugin-protocol.md`「テストの対応表」）と、突き合わせ（`main/spec/cli.hozo` の `confirmTests` の手順の 5）: すべて走った、一部が走っていない、口を呼んでいない（測ったが、どの行も実行されていない）、カバレッジが、そのファイルを測っていない、カバレッジに、対応表にないファイルがある、範囲の端の行だけが重なる。
- `plugins/valid/validvocab`（`checked_test.go`）: 確かめる型の規則（`plugins/valid/spec/valid.hozo` の `Check.Targets`）の各行。
- `plugins/go-valid/govalid`: `Validate` を持つ型が、確かめる型の scalar と model であること。別の名前空間の型の置き場の単位が `go-valid` を並べているか（`Unlisted`。置き場の選び方の各場合）。
- **プラグインの診断が、`hozoc build --no-emit` で出ること**（`plugins/language/docs/plugin-protocol.md`「起動」「emit」、決定 LANG_ADR55、LANG_ADR61）は、三つに分けて確かめる。SDK が、要求の出力とトランスパイラの並びを回し、同じ並びで答えること、要求の、知らない項目を無視すること: `plugin` の `TestRunEmitBatch` と `TestRunIgnoresUnknownFields`。hozoc が、プラグインごとに一回だけ起動し、受け持つ出力を並べ、`errors` と `warnings` を診断にし、同じ診断を一度だけ報告し、仕様に error があれば起動しないこと: `main/internal/project` の `TestPluginAnswers` と `TestPluginAnswersPerOutput`（代役のプラグイン）。一度の `hozoc build` が、同じプラグインを、二度、起動しないこと: `main/internal/app` の `TestEmitAsksEachPluginOnce`。その三つが、コマンドとして、つながっていること: `tests/plugincheck_test.go`（本物の `go-http` で、省略可能な配列を返す経路の GOHTTP_REQ13 が、`hozoc build --no-emit` に、位置と一緒に出て、終了コードが 1。`check` が通る入力は、`emit` も通る）。
- **語彙のプラグインの診断が、単位がなくても、`hozoc build --no-emit` で出ること**（`plugins/language/docs/plugin-protocol.md`「語彙のプラグイン」「read」）も、同じ分け方で確かめる。SDK が、`read` を、`Reader` を満たす `Handler` に渡し、満たさなければ `unsupported` で断ること: `plugin` の `TestRunRead`。hozoc が、仕様が使っている語彙のプラグインだけに、一回、頼み、単位がなくても頼み、error が返れば `emit` を頼まず、`protocol` の合わないものは、頼むときにだけ MAN_REQ1 にすること: `main/internal/project` の `TestVocabularyPlugins`（代役のプラグイン）。コマンドとして、つながっていること: `tests/plugincheck_test.go` の `TestVocabularyDiagnosticsWithoutUnits`（本物の `http` で、単位のない設定の、通信に出せない union の HTTP_REQ11 が、位置と一緒に出て、終了コードが 1）と `TestVocabularyDiagnosticsBeforeEmit`（同じ仕様に、`go-http` の単位を足しても、HTTP_REQ11 は、一度だけ出て、何も書き出さない）。語彙のプラグイン `valid` も、同じに: `TestValidVocabularyDiagnostics`（単位のない設定の VALID_REQ3 と、`go-valid` の単位を足したとき）。語彙のプラグイン `cli` も: `TestCLIVocabularyDiagnostics`（単位のない設定の CLI_REQ6 と、`go-cli` の単位を足したとき）。言語サーバーが、同じ診断を、プラグインの check で出すこと: `main/internal/lsp` の `testVocabularyPluginChecks`。
- `main/internal/app` の、コマンドの形（`main/spec/cli.hozo` の `build`）: `hozoc build --no-emit` が、置き場に触れず（書かず、消さず）、ファイルを集めて `path` を確かめるところまでは行い、表示が、検査の結果だけであること（`TestBuildNoEmit`。`hozo.toml` がないときは `TestBuildNoEmitWithoutConfig`）。なくしたコマンド `check` と `emit` が、何もせずに、新しい書き方を示して、64 で終わること（`TestRenamedCommands`）。
- `main/internal/plugin`: MAN_REQ* の各条件（`requires` と `seams` の誤りを含む）、応答の形の各条件（「プラグインのプロトコル」。版 0.3 までの `select` を持つ応答が、読まれずに通ること）。PLG_REQ1 / PLG_REQ2 は応答のファイルを集める `main/internal/app` のテストで確かめる。
- `main/internal/project`: 単位のトランスパイラの解決（CFG_REQ7〜CFG_REQ9、CFG_REQ12、CFG_REQ13）、`in` の照合（CFG_REQ11。語彙のファイルがいつも合うこと）、型の置き場（CFG_REQ15 の表の各行）、単位の継ぎ目（CFG_REQ16。別の単位なら重なってよいこと、解決できなかったトランスパイラを見ないこと）、`View` の `config`（`index`、`base`、`options`、`seams`）、使うプラグインだけの語彙と `check`、MAN_REQ1 を使うプラグインにだけ出すこと。
- `main/internal/app`: `emit` の手順（`main/spec/cli.hozo` の `write`）。にせもののプラグイン（`main/internal/fakeplugin`）で、同じ名前空間の複数の単位、`in`、子孫を名指しする単位、引数での書き出しの対象の絞り込み（子孫だけが単位の対象である引数、`UnknownNamespace`。絞っても内容が同じこと、対象でない出力のトランスパイラを起動しないこと）、二つのトランスパイラが同じパスを返す衝突（CFG_REQ1）、`errors` を返したトランスパイラがあれば何も書かないこと、`.hozoc-outputs.json` に書かれた Dir(U, N) の外のパスを消さないこと、空になったディレクトリを消すことを確かめる。配線 `writeOutputs` が呼ぶ三つ（葉の `collectOutputs`、`read` の `outputChanges`、効果 `syncOutputs`。`main/internal/app`（パッケージ `app` の説明））は、一つずつも動かす: 集めるのと決めるのは、生成したファイルに触れず、書き出すのは効果だけで、`dryRun` の予定では何もしない。中断された `ctx` では、`collectOutputs` は集めずに、その `error` を返し、`writeOutputs` は何も書かない。`main/internal/app` と `main/internal/project` が、`plugins/go/golang` も `plugins/` も import しないこと（本体が言語を知らないこと）は、依存の向きのテスト（「文書とコードの一致」）が確かめる。
- `main/internal/app` の `tests` の手順（`main/spec/cli.hozo` の `confirmTests`）: にせもののプラグイン（`main/internal/fakeplugin`）で、すべて走った、走っていないテストの名指し（TESTS_REQ1。測っていないファイルの文面を含む）、置き場の出力がない・違う（TESTS_REQ2）、カバレッジのファイルを開けない・基底のプラグインが `[coverage] enabled` でない・`recognized: false`（TESTS_REQ3）、対応表が一つもない、対応表の形の誤り（PLG_REQ3。`emit` でも）、text と json の表示、終了コード。
- **サンドボックスの、hozoc の側**（`plugins/language/docs/plugin-protocol.md`「マニフェスト」「起動」）: なくした書き方 `command` のマニフェストが、使っていなくても MAN_REQ5 になること（`main/internal/project` の `TestManifestDiagnosticsOfInstalledPlugins`）と、`hozoc build` が、設定の誤りで止まり、プラグインを起動しないこと（`main/internal/app` の `TestManifestCommandIsGone`）。`HOZO_CACHE_DIR` が、コマンドの入力から、置き場に届き、プロセスの環境変数は、読まないこと（同 `TestCacheDirEnvironment`）。言語サーバーが、終わらないプラグインを、途中で止めて、次の check を走らせること（`main/internal/lsp` の `testPluginCheckStopsStuckPlugin`）と、終わるときに、動いているプラグインを止めること（同 `testPluginCheckExit`）。プラグインそのものの、サンドボックスの確かめは「プラグインのプロトコル」。
- `tools/selfgen`: コンパイルできない生成物を置き場に置かないこと（`docs/packages.md`「自己生成の手順」）。
- `main/internal/lsp`: テスト（`test<名前>`）は、どれも、言語サーバー自身の要求（`main/spec/lsp.hozo` の `hozo.lsp.server.Requirement`）の下で走る（`requirements_test.go` の `TestRequirements` と `requirementTests`。結んでいないテストがあれば `TestEveryTestIsRequired` が落ちる）。`hozo.toml` のないワークスペースで LSP_REQ1 が出ること。プラグインの診断（`main/spec/lsp.hozo` の `Requirement.PluginDiagnostics`。`plugincheck_test.go`。プラグインは、にせもの（`main/internal/fakeplugin`）で、待たせる・進ませるを、テストが決める）: クライアントが、許していなければ（既定。許しとして読めない `initializationOptions` を含む）、開いても、保存しても、外でファイルが変わっても、起動しないこと。動いている間に、許しがなくなれば、プラグインの診断が消え（走っている check の答えも、出ない）、その後は、起動しないこと。与えられれば、走ること（同 「許し」）。以下は、許されているとき: 開いたときと、保存したときに、裏で走り、終わったら、足されて出ること。解析（`initialized`、`didChange`）では、起動しないこと。走っている間も、ホバーと解析が、待たされないこと。古い答えが、出ないこと。中身が変われば消え、戻れば、起動し直さずに、また出ること。error があれば、起動しないこと。ファイルの監視の知らせで、走ること（同じ中身なら、走らないこと）。異常終了で、LSP_REQ2 が出て、動き続けること。終わるときに、走っている check を、待つこと。ほかのテストのサーバーは、リポジトリの `plugins/` の代役（マニフェストと語彙は同じで、起動するのは、診断を返さない `sh`）を見る。


この節の細部は、決定 REPO_ADR86 が決めた。

## プラグインの統合テスト

プラグイン一つを、hozoc の解析と合わせて確かめるテスト。入力は、小さなプロジェクト（仕様）で、確かめるのは、プラグインの出力（ファイルと診断）。置き場は、そのプラグインのモジュール（「テストの置き場」）。

- **入力は、`testdata/<名前>/` の小さなプロジェクト**: トランスパイラは `hozo.toml` と `.hozo`、語彙のプラグインの読み解き（`plugins/http/httpvocab` など）は `.hozo` だけ（語彙の決まりは、単位に依らない）。期待する出力は、その `expected/`。
- **プラグインは、`.hozo` を自分では解析しない。テストが、本体の、テストの補助（`main/hozotest`。`main/docs/packages.md`「`main/hozotest`（外へ出す）」）に解析させる**: `hozotest.Views` が、hozoc がトランスパイラに渡すのと同じ `View` の列を、`hozotest.Spec` が、語彙のプラグインに渡すのと同じ仕様（`plugins/language/docs/plugin-protocol.md`「read」の `spec`）を返す。プラグインは、起動しない。テストは、それを、プラグインの出力の関数に、テストのコードの中で渡す。
- **`hozoc` の実行ファイルは、通さない**: 通せば、確かめる範囲が、本体とプラグインの全部（E2E）に広がり、遅くなる。全部を通すのは、サンプル（「トランスパイラのテスト」）と、プラグインの診断が `hozoc build --no-emit` で出ることのテスト（「単体テスト」の、その箇条）。
- 仕様は、hozoc の検査を通ること（error があれば、`hozotest` が、テストを落とす）。プラグインが返す診断の条件は、検査を通る仕様で書く。
- サンプルの中のプラグイン（`tests/samples/README.md`「置き方」）の `testdata/<名前>/` も、同じに扱う。
- 仕様か hozoc を変えて `View` が変われば、プラグインの出力のゴールデンとの比較が落ちる。置き直すのは、そのプラグインのモジュールで `go test ./... -update`（差分は、文書に照らして読む）。
- `plugins/http/httpvocab`（`plugins/http/spec/requirements.hozo` の、断る要求 `Requirement.HTTP_REQ7`〜`HTTP_REQ25` の各条件）: 入力は `plugins/http/httpvocab/testdata/<名前>/` の `.hozo` で、期待する診断（コード、位置の宣言、メッセージ）は、その `expected/errors.txt`。単位は、置かない（語彙の決まりは、単位に依らない）。仕様は、`hozotest.Spec` で得る。入力は、要求ごとに一つで、`go-http` の統合テストにあったものを、移した（入力の名前 `http<n>` の n は、前の ID の番号。対応は `plugins/http/docs/plugin-http.md`「診断」の「前の ID」）。
- **語彙のプラグインの四つ（`plugins/http/httpvocab`、`plugins/valid/validvocab`、`plugins/db/dbvocab`、`plugins/cli/clivocab`）は、テストの形が同じ**（`requirements_test.go`）: 要求ごとのテストの口（go-design が、プラグインのプロジェクトから作る `plugins/<名前>/internal/spec/<名前>test` の `RunRequirements`）を埋める `TestRequirements`（要求のメソッドが、その要求のエラーコードの入力を走らせ、診断を、ゴールデンと比べる）。返すエラーコードが、自分の仕様 `plugins/<名前>/spec/requirements.hozo` の例外のコードと、ちょうど同じであることを確かめる `TestErrorCodes`。要求の番号が、約束（語彙のファイルの分類）から、使い方の決まりへ、一続きであることを確かめる `TestRequirementNumbers`（`cli` は、約束のケースが番号を持たないので、使い方の決まりの中で、`CLI_REQ1` から一続き）。自分の仕様は、`hozotest.Spec` の `Options.Sources` で、`requirements.hozo` だけを読む（同じ `spec/` の語彙のファイルは、語彙として読む）。
- `plugins/valid/validvocab`（`plugins/valid/spec/requirements.hozo` の、断る要求 `Requirement.VALID_REQ3`〜`VALID_REQ6` の各条件と、`plugins/valid/docs/plugin-valid.md`「値一つを確かめる」）: 入力と、期待する診断の置き方は、`plugins/http/httpvocab` と同じ（`plugins/valid/validvocab/testdata/<名前>/`。仕様は、同じく `hozotest.Spec` で得る）。入力は、`go-valid` の単体テストの、前の ID GOVALID-1 の入力を、要求ごとに分けて、移した（条件の数は、同じ。対応は `plugins/go-valid/docs/plugin-go-valid.md`「診断」の「前の ID」）。値一つを制約で確かめる関数（`CheckLiteral`）は、制約ごと、リテラルの型ごとに、小さな IR を直接組み立てて確かめる。
- `plugins/db/dbvocab`（`plugins/db/spec/requirements.hozo` の、断る要求 `Requirement.DB_REQ11`〜`DB_REQ29` の各条件と、`plugins/db/docs/plugin-db.md`「対象」「表」「キーと参照」「read」「効果」の読み解きの結果）: 入力と、期待する診断の置き方は、`plugins/http/httpvocab` と同じ（`plugins/db/dbvocab/testdata/db<n>/` の n は、前の ID の番号。対応は `plugins/db/docs/plugin-db.md`「診断」の「前の ID」。仕様は、同じく `hozotest.Spec` で得る）。入力は、`go-sqlite` の単体テストの、移した 19 個の診断の入力を、そのまま移した（条件の数は、同じ。対応は `plugins/go-sqlite/docs/plugin-go-sqlite.md`「診断」の「前の ID」）。`clean` は、診断にならない仕様（単位のない名前空間の表と、デコレータのない `read` と効果、`@db.transaction` を含む）で、読み解きの結果（`Reading`）も、これで確かめる。
- `plugins/cli/clivocab`（`plugins/cli/spec/requirements.hozo` の、断る要求 `Requirement.CLI_REQ1`〜`CLI_REQ10` の各条件）: 入力と、期待する診断の置き方は、`plugins/http/httpvocab` と同じ（入力の名前の付け方は `plugins/cli/clivocab/requirements_test.go` の `diagnosticFixtures`。仕様は、同じく `hozotest.Spec` で得る）。入力は、`go-cli` の単体テストの、移した 10 個の診断の入力を、そのまま移した（決定 CLI_ADR2）。`clean` は、診断にならない仕様。
- `plugins/go`（`internal/gobase`）: GO_REQ16〜GO_REQ20 と GO_REQ22 の各条件。作業ディレクトリと環境変数を変えても、出力が同じこと（ファイルも、環境変数も、読まない。`plugins/go/spec/go.hozo` の `Requirement.GO_REQ2` の「パッケージと import パス」）。名前空間のパッケージ名が、基底が決まった名前で使う識別子（`ops`、`ptr`、`o`、`ctx`、`err`）や、途中の値（`v0`、`k0`）と同じとき（入力 `pkgnames`）。`plugins/go/spec/go.hozo` の `Requirement.GO_REQ8` の各表の行（文、値、型をそろえる、状態の参照、`bind` で埋まる位置、`match` の分け方とアームの本体の組）を、小さな `.hozo` と、出力のゴールデン（`testdata/<名前>/`）で一つずつ。生成物は `go/format` を通ること。生成したコードを一時のモジュールで実際に動かす振る舞いのテスト（`testdata/<名前>/behavior_test.go`: 述語で決まる分類の判定（述語の `error` が返ること、どのケースにも当たらない判定の誤りが、純粋な配線からも、`panic` でなく `error` として返ること）、状態を通る配線、`read` と効果と、直に呼ぶ組み込みの効果を呼ぶ配線（呼ぶ先が、宛先の状態の単位のメソッドであること）、引数を持つ `throw` が作る例外の値、内側のフォルダから内部の op を呼べること、入口の `Ops` が `export` の op だけを持つこと）。実装の漏れがコンパイルエラーになること（状態の単位のメソッド — 形で決まる問い合わせと命令、`read`、効果。配線が呼んでいないものを含む — を一つでも持たない型が、生成したコードのモジュールでコンパイルできない）。`plugins/go/spec/go.hozo` の `Requirement.GO_REQ6`が一通りであること（純粋な葉と、純粋な配線のメソッドが、`ctx` を取り、`error` を返す）は、ゴールデンで。同じ `View` から同じバイト列を返すこと。`plugins/go/spec/go.hozo` の `Requirement.GO_REQ10` の各行（配線・`never` を返す op・葉の中身、二つの継ぎ目の入れ子と、間の継ぎ目を持たないデコレータ、内部の op、`body` と当たる引数名、単位の継ぎ目にあるが付いていないデコレータ、別の名前空間の op のデコレータ）も、`View.config.seams` を書いた入力とゴールデンで。継ぎ目を通ることと、入れ子の順は、振る舞いのテストで確かめる。`plugins/go/spec/go.hozo` の `Requirement.GO_REQ12`と「効果の入口の確かめ」は、入力 `unittest`（と、行の遷移を持つ `rowstate`）: 出力のゴールデン。口を満たす型が、すべてのケースで通ることと、テストの名前（`<FQN>/<結果>`）。ケースを一つでも欠いた型（葉、結果、分類のケース）が、走らせる関数に渡すところで、コンパイルできないこと。結果が、ケースのものと違えば、走らせる関数が、そのケースのテストを落とすこと（落ちるはずのテストを、一時のモジュールで走らせ、落ちたテストと文面を見る）。絞り込んだ引数を持つ効果が、引数が、言ったケースになければ、`*runtime.CaseError` を返し、単位のメソッドを呼ばないこと。分けた出力（内部の op を持つ名前空間）でも、同じに働くこと。
- `plugins/go-valid`、`plugins/go-sqlite`、`plugins/go-http`、`plugins/go-cli`: それぞれの文書の「診断」の各条件と、サンプルが使わない場合（`go-valid` の `pattern` / `max` / インデックスの model / 省略可能、`go-sqlite` の六つのしまい方（`plugins/go-sqlite/spec/go-sqlite.hozo` の `Requirement.GOSQL_REQ3` の表の各行）と、省略可能なフィールドの列（しまい方ごと。`NULL` の読み書きと、`NOT NULL` の有無）と書き換え（`@db.update`）・条件のない `@db.list`・二つ以上の引数の条件・`@db.where`（一つと、二つ以上。しまい方ごとのリテラル）・`@db.latest`（`@db.list` と、条件のない `@db.find`。値が同じ行と、値のない行の順）・二つ以上の列の `@db.delete`・形で決まる `Post`・`db` の語彙のデコレータを付けていない `read` と効果（型が、単位を満たさないこと）・戻り値のある op と、入れ子の `@db.transaction`、同じ `db` の上の二つの名前空間をまたぐ `@db.transaction`（`runtime.DBTxKey`）、`go-http` の三つの場所の二つの形（`plugins/go-http/spec/go-http.hozo` の `Requirement.GOHTTP_REQ2` の「入力の読み方」の表の各行。名前を書いた項目と省いた項目、全体の形）・複数の本文の項目・項目がないときの三つの扱い（`@http.required`、`@http.default`、どちらもない。三つの場所で）・クエリの各型・引数を持つ例外（一つと、二つ以上。省略可能な引数）・`validate = false`、`go-cli` の引数の解釈の各規則と、位置を書いた `@cli.arg`、名前を省いた `@cli.flag` / `@cli.env`、値が与えられなかったときの三つの扱い（`@cli.required`、`@cli.default`、どちらもない）・引数を持つ例外（一つと、二つ以上。省略可能な引数。`value` という名前の引数））を、小さな `.hozo` と出力のゴールデンで。相乗りのテストは、基底を起動せず、`View` だけを入力にする（基底の応答に依らないことの確かめになる）。`go-sqlite` は、ゴールデンとの比較を `View` だけで行い、生成したコードをコンパイルして動かすテスト（一時のモジュールでの `go vet` と、本物の SQLite の上の `testdata/<名前>/behavior_test.go`。ドライバは、サンプル `shop-server` と同じもの）でだけ、基底のプラグインをビルドして、同じ `View` から基底のファイルを出させる（`db.go` は、基底の型と状態の単位がなければコンパイルできない）。`go-valid`、`go-http`、`go-cli` も同じ: 出力とゴールデンの比較は `View` だけで行い、`go vet` と `testdata/<名前>/behavior_test.go`（`go-valid` は違反の一覧、`go-http` は `net/http/httptest` での要求と応答、`go-cli` は生成した `cli.Main` に引数と環境変数を渡したときの終了コードと出力）でだけ、依存するトランスパイラ（基底 `go`。`go-http` と `go-cli` は `go-valid` も）のプラグインをビルドして、同じ `View` からそのファイルを出させる。
- `plugins/go-cli` の、go-cli 自身の要求（`plugins/go-cli/spec/go-cli.hozo`）: go-http と同じ形で、`TestRequirements` が `goclitest.RunRequirements` を満たす。口のメソッドは、go-cli 自身の要求（`hozo.gocli.Requirement`）と、語彙 cli の、言語に依らない約束（`plugins/cli/spec/cli.hozo` の `cli.contracts.Run`）の、ケースごとに一つ。入力の `behavior_test.go` のテストが、どれもどれかの要求から走ることは、`TestEveryBehaviorIsRequired` が確かめる。
- `plugins/go` の、go 自身の要求（`plugins/go/spec/go.hozo`）: go-http と同じ形で、`TestRequirements` が `gobasetest.RunRequirements` を満たす。入力（`testdata/<名前>/`）は、どれも、要求のケースを一つ持ち（`goldenFixtures` の `req`。`TestEveryFixtureIsRequired`）、そのケースから、ゴールデンとの比較、`go vet`、振る舞いのテストを走らせる。
- `plugins/rust` の、rust 自身の要求（`plugins/rust/spec/rust.hozo`）: go と同じ形で、`TestRequirements` が `rustbasetest.RunRequirements` を満たす。口のメソッドは、rust 自身の要求（`hozo.rustbase.Requirement`）と、言語の基底への約束（`plugins/language/spec/language.hozo` の `language.contracts.Base`）の、ケースごとに一つ。入力（`testdata/<名前>/`）の出力を、ゴールデンと比べ、`plugins/rust/rusttest` でクレートに組んで、`cargo` でコンパイルし、あれば振る舞いのテスト（`testdata/<名前>/behavior.rs`）を走らせる。ゴールデンの入力は、どれも、要求のケースを持つ（`goldenFixtures` の `req` と `also`。`TestEveryFixtureIsRequired`）。仕様を断る要求は、診断のゴールデン（`testdata/<名前>/expected/errors.txt`）と比べる。設定 `projects` で別のプロジェクトを読む入力は、読む側と相手を、`testdata/` の下の、隣り合うディレクトリに置く（入力 `projects/app` と `projects/common`）: ゴールデンと比べるのは、読む側の出力で、コンパイルは、相手の出力も、同じワークスペースに組んで行う。
- `plugins/go-design` の、go-design 自身の要求（`plugins/go-design/spec/go-design.hozo`）: go-http と同じ形で、`TestRequirements` が `godesigntest.RunRequirements` を満たす。口を作るのは、go-design 自身。口のメソッドは、go-design 自身の要求（`hozo.godesign.Requirement`）と、語彙 prd の、言語に依らない約束（`plugins/design/spec/prd.hozo` の `prd.contracts.RequirementTests` と `prd.contracts.FlowTests`）の、ケースごとに一つ。
- `plugins/go-sqlite` の要求: go-http と同じ形で、`TestRequirements` が `gosqlitetest.RunRequirements` を満たす。口のメソッドは、go-sqlite 自身の要求（`plugins/go-sqlite/spec/go-sqlite.hozo` の `hozo.gosqlite.Requirement`）と、語彙 db の、言語にも保存先にも依らない約束（`plugins/db/spec/db.hozo` の `db.contracts.Storage`）の、ケースごとに一つ。入力（`testdata/<名前>/`）は、どれも、要求のケースを持ち（`goldenFixtures` の `req` と `also`。`TestEveryFixtureIsRequired`）、入力の `behavior_test.go` のテストが、どれもどれかの要求から走ることは、`TestEveryBehaviorIsRequired` が確かめる。
- `plugins/go-valid` の要求: go-sqlite と同じ形で、`TestRequirements` が `govalidtest.RunRequirements` を満たす。口のメソッドは、go-valid 自身の要求（`plugins/go-valid/spec/go-valid.hozo` の `hozo.govalid.Requirement`）と、語彙 valid の、言語に依らない約束（`plugins/valid/spec/valid.hozo` の `valid.contracts.Constraint` と `valid.contracts.Check`）の、ケースごとに一つ。
- `plugins/rust-valid` の要求: go-valid と同じ形で、`TestRequirements` が `rustvalidtest.RunRequirements` を満たす。口のメソッドは、rust-valid 自身の要求（`plugins/rust-valid/spec/rust-valid.hozo` の `hozo.rustvalid.Requirement`）と、語彙 valid の約束（`valid.contracts.Constraint` と `valid.contracts.Check`）の、ケースごとに一つ。出力とゴールデンの比較は `View` だけで行い、コンパイルと振る舞いのテスト（`testdata/<名前>/behavior.rs`）でだけ、基底 `rust` の出力を `plugins/rust/rusttest` の `BaseFiles` で得て、クレートに組む。`pattern` の正規表現の書き直しは、RE2（Go の `regexp`）と、書き直した正規表現を `hozo-runtime` の `Pattern` で当てた結果を、正規表現と文字列の組ごとに突き合わせる。
- `plugins/rust-design` の要求: rust-valid と同じ形で、`TestRequirements` が `rustdesigntest.RunRequirements` を満たす。口のメソッドは、rust-design 自身の要求（`plugins/rust-design/spec/rust-design.hozo` の `hozo.rustdesign.Requirement`）と、語彙 prd の約束（`prd.contracts.RequirementTests`、`prd.contracts.FlowTests`）の、ケースごとに一つ。出力とゴールデンの比較は `View` だけで行い、コンパイルと振る舞いのテスト（`testdata/<名前>/behavior.rs`。生成した口を満たす型を、`run_requirements` か `run_flows` に渡して走らせる）でだけ、基底 `rust` の出力を `plugins/rust/rusttest` の `BaseFiles` で得て、クレートに組む。テストの対応表は、ゴールデンで比べる。
- `plugins/rust-cli` の要求: rust-valid と同じ形で、`TestRequirements` が `rustclitest.RunRequirements` を満たす。口のメソッドは、rust-cli 自身の要求（`plugins/rust-cli/spec/rust-cli.hozo` の `hozo.rustcli.Requirement`）と、語彙 cli の約束（`plugins/cli/spec/cli.hozo` の `cli.contracts.Run`）の、ケースごとに一つ。振る舞いのテスト（`testdata/<名前>/behavior.rs`）は、生成した `main` を、基底 `rust` の出力と組んだクレートで動かす。
- `plugins/go-http` の要求: `TestRequirements` が、仕様から作った口 `gohttptest.RunRequirements` を満たす。口のメソッドは、go-http 自身の要求（`plugins/go-http/spec/go-http.hozo` の `hozo.gohttp.Requirement`）と、語彙 http の、言語に依らない約束（`plugins/http/spec/http.hozo` の `http.contracts.Wire`）の、ケースごとに一つ。入力の `behavior_test.go` のテストが、どれもどれかの要求から走ることは、`TestEveryBehaviorIsRequired` が確かめる。
- `plugins/go-http` の、インテグレーションテストの口（`plugins/go-http/spec/go-http.hozo` の `Requirement.GOHTTP_REQ4`）: テストのパッケージの `http.go` を、ハンドラの `http.go` と同じ入力から、ゴールデンで（入力 `routes`: 結果の数え方の各行、六つのデコレータの、要求の組み立ての各行、値を返さない op、引数のない op、経路を二つ持つ op。入力 `cases`: 結果の名前が当たるとき、`never` を返す op、`Given`・`Request`・`Then` と当たる引数の名前、基底が、テストのパッケージを作らない出力）。生成した口を、一時のモジュールで、同じ入力のハンドラに当てて走らせる振る舞いのテスト（`testdata/routes/httpcases_test.go`: すべてのケースを満たせば通ること、組み立てた要求を、ハンドラが、もとの入力と同じ値に読むこと。`testdata/routes/httpmismatch_test.go`: 応答が、そのケースのものでなければ落ち、`Then` が呼ばれないこと）。ケースを一つ欠いた型が、`RunHTTP` に渡すところでコンパイルできないこと（`TestIncompleteHTTPCasesDoNotCompile`）。型だけを変えた二つの入力（`uniforma`、`uniformb`）のテストのパッケージの `http.go` が、口の宣言の型のほかは、同じ行であること。GOHTTP_REQ14、GOHTTP_REQ15 の各条件。
- `plugins/go-design`（`plugins/go-design/docs/plugin-go-design.md`）: テストのパッケージの `design.go` を、ゴールデンで（入力 `flows`: 値を返すフローと、返さないフロー、引数のないフロー、説明のないフロー、`Given`・`Then` と当たる引数の名前、`match`・`for`・`disjoint` の中から操作の op を呼ぶフロー、二つの要求の分類、説明のない要求、どこからも指されていない要求、op のほかの宣言（model、状態、効果、`read`）からの `@prd.ref`、要求だけの単位、並べた分類のケースが、どれもなくした要求の単位、フローだけの単位、基底が、テストのパッケージを作る出力と、作らない出力）。生成した口を、一時のモジュールで、基底の出力に当てて走らせる振る舞いのテスト（`testdata/flows/behavior_test.go`: すべてのケースを満たせば通り、テストの名前が、フローの FQN と、要求の名前であること。`Given`、フロー、`Then` の順に呼ぶこと。`testdata/flows/mismatch_test.go`: `Given` かフローが失敗を返せば落ち、`Then` が呼ばれないこと）。フローのケースか、要求の入れ物を、一つ欠いた型が、`RunFlows`、`RunRequirements` に渡すところでコンパイルできないこと（`TestIncompleteDoNotCompile`）。GODESIGN_REQ6〜GODESIGN_REQ12 の各条件と、二つの warning。
- サンプルにない場合の Go のテキスト（空白、補助の名前の細部）は、文書の規則を満たす限り実装が決め、この単体テストのゴールデンが固定する。
- **型に依らない形の確かめ**（`plugins/language/docs/requirements.md`「出力を推論しない」の、op を包む側）: `go-http`、`go-cli` の単体テストと、`rust-cli` の統合テストは、フィールドの型だけを変えた二つの入力（核の型と scalar、省略可能とそうでないもの、引数を持つ例外と持たない例外、戻り値のある op と省略可能な戻り値の op）から、フィールドごと・op ごと・例外ごとの行が、名前のほかは同じテキストで出ることを確かめる。`go-sqlite` は、`@db.transaction` の継ぎ目のメソッドが、op の引数と戻り値の型のほかは同じテキストで出ること（本体の形は、戻り値の有無の二つだけ）。違いが実行時に出ること（値がなければ 204、読めない文字列の文言）は、Go の相乗りは `behavior_test.go`、`rust-cli` は `testdata/<名前>/behavior.rs` で確かめる。
- `plugins/go-cli`: GOCLI_REQ* の各条件（欠番を除く）と、引数の解釈の各規則（`plugins/cli/spec/cli.hozo` の `cli.contracts.Run.Arguments` と、Go での書き方の `plugins/go-cli/spec/go-cli.hozo` の `Requirement.GOCLI_REQ2`）。

この節の細部は、決定 REPO_ADR122 が決めた。

## テストが誤りを捕まえることの確かめ

テストは、通るだけでは、誤りを捕まえるかが分からない。言語とパッケージによらず、次の二つで確かめる（決定 REPO_ADR163）。

- **先に落ちるのを見る**: テストは、実装の前に書いて走らせ、落ちるのを見てから、実装を書く（順番の持ち主は `CLAUDE.md`「順番: 文書、期待する出力、テスト、実装」）。見る落ち方は、確かめる振る舞いがまだないことによるもので、構文の誤りやビルドの誤りではない。
- **壊して落ちるのを見る**: 実装を書いた後、テストが確かめる振る舞いを、実装の中で一つずつ壊し、そのテストが落ちるのを見てから、元に戻す。壊し方は、誤りを返す所を読み飛ばす、出す値を変える、中身を `panic` や `unimplemented!()` にする、など。テストを足したときと、テストが確かめる実装を変えたときに行う。壊した変更は、コミットしない。
- 壊して見なくてよいのは、Hozo が生成する単体テストの口（`plugins/language/spec/language.hozo` の `language.contracts.Base.UnitTests`）が、ケースの網羅で確かめる所: 葉の結果の種類（正常か、どの例外か）と、分類の判定のケース。口は、ケースを欠いた実装をコンパイルさせず、走らせる関数が、結果の種類と、判定したケースを確かめる。
- 壊して見るのは、それ以外: ケースの中の値（人が書く確かめ `then`）と、口の外のテスト（hozoc とプラグイン自身の Go と Rust のテストを含む）。
- 何を壊し、どのテストが落ちたかは、PR の本文に書く。
- 道具（変異テスト）で自動にするかは、未決: #559。

## CI

`.github/workflows/ci.yml`: `make build`、`make vet`、`make test`（どれも、Go のモジュールごとに、`GOWORK=off` で走る。`docs/packages.md`「モジュール」）、生成物の一致、秘密の検出（下）。`make build` と `make vet` と `make test` は、リポジトリの Rust のクレート（`docs/packages.md`「Rust のクレート」）も見る（下）。プラグインの WASM は、テストと `make generate` が、自分で作る（「プラグインの WASM」）ので、CI に、そのための手順は、ない。`editors/vscode` は Node 22 で、`npm ci`、ビルド（`npm run build`）、`npm test`。`editors/vscode` のテストのうち、`test/trust.test.js` は、ビルドした `out/trust.js` を読む（`editors/vscode/docs/editors.md`「VS Code 拡張」）。

- **Rust のクレート**（決定 REPO_ADR160）。`make vet` が、クレートの置き場（`Makefile` の `CRATES`: `plugins/rust/runtime` と、作り直す hozoc の workspace のルート）ごとに `cargo fmt --check` と `cargo clippy --locked --all-targets -- -D warnings`、`make test` が、warning を誤りにした `cargo test --locked`（`RUSTFLAGS="-D warnings"`）を走らせる。`make build` が、workspace を `cargo build --locked` でビルドし、`apps/` の下のクレートを、一つずつ、`cargo build --locked --manifest-path apps/<ツール>/Cargo.toml --target wasm32-unknown-unknown` でビルドする（決定 REPO_ADR166）。そのターゲットは、ジョブ `go` が、`rustup target add wasm32-unknown-unknown` で入れる。サンプルのクレートは、`make` が、じかには見ず、`tests` のモジュールの `TestSamples` のサブテスト `rust` が動かす（`tests/samples/README.md`「テスト」）。Rust の道具（`cargo`、`rustfmt`、`clippy`）は、ジョブ `go` が、ランナーに入っているものを使い、その版を、ログに残す。カバレッジの道具（rustup の部品 `llvm-tools-preview` と、`cargo-llvm-cov` の版 0.9.4）は、ジョブ `go` が、`make test` の前に、`rustup component add llvm-tools-preview` と `cargo install cargo-llvm-cov --version 0.9.4 --locked` で入れる（決定 REPO_ADR164）。基底 `rust` のテストが、カバレッジを読む口を、この道具が出した LCOV で確かめる（`plugins/rust/spec/rust.hozo` の `Requirement.RUST_REQ12`）。手元にも、同じ道具が要る（なければ、`plugins/rust/internal/rustbase` の `TestRequirements` の `RUST_REQ12/realCoverage` が落ちる）。
- **秘密の検出。** ジョブ `secretlint` が、リポジトリのすべてのファイルを、SecretLint（推奨の規則の組 `@secretlint/secretlint-rule-preset-recommend`）で調べる。一つでも見つかれば、落ちる。道具の版と、規則の設定は `tools/secretlint/`（`package.json` と `package-lock.json` で版を固め、`npm ci` で入れる。設定は `.secretlintrc.json`）。手元では `(cd tools/secretlint && npm ci) && tools/secretlint/node_modules/.bin/secretlint --secretlintrc tools/secretlint/.secretlintrc.json "**/*"`。
- `hozoc tests --coverage`（`main/spec/cli.hozo` の `confirmTests`）は、作り直した hozoc ができ次第、CI の確かめに入れる。今の実装には掛けない（決定 REPO_ADR147。作業: #260）。

## トランスパイラのテスト

トランスパイラ（基底と相乗り。TS 向けのものを含む）のテストの方針。作る段階の持ち主は `docs/requirements.md`「段階」。

- 進め方は**テストが先**。トランスパイラごとに、まず**ブラックボックスのテスト**を書く: 入力は `.hozo` のプロジェクト（`hozo.toml` と `.hozo`）、期待は書き出されるファイルのそのままの内容（バイト単位で同じ）。このテストを、そのトランスパイラの実装を一行も書く前に、すべて書く。
- ブラックボックスのテストは、**サンプル**（下）の、期待する出力との比較。期待する出力は人が書いた仕様で、実装に合わせて書き直さない（食い違ったら、文書とサンプルのどちらが正しいかを決めてから、正しくない方を直す）。
- 細かい条件（語彙の使い方の誤りごとの診断、型や名前の変換の場合分けなど）は、プラグインの統合テスト（「プラグインの統合テスト」）で確かめる。ブラックボックスのテストに条件の組み合わせを背負わせない。
- 実装の順は、依存の向き: 公開の SDK（`plugins/go/golang`）、基底、相乗り。一つ実装するごとに、サンプルの、そのトランスパイラの分（下の表の `transpilers/<名前>`）が通る。

### サンプル

トランスパイラの形についての問いを具体的な組で決めるために、**サンプル**を先に書く: `tests/samples/<名前>/` に置いた、仕様（`hozo.toml` と `.hozo`）と、手で書いた完成したコード（各トランスパイラが出すべきファイルと、人が書く部分）の組。置き方、`sample.json`、テストの使い方の持ち主は `tests/samples/README.md`。

`tests/samples_test.go` の `TestSamples` が、サンプルごとに、仕様と設定が `hozoc build --no-emit` を通ること（`check`）、期待する出力のファイルの持ち主がそろっていること（`files`）、期待するコードが本当に動くこと（`go`。Rust の出力は `rust`）、`hozoc build` の出力が期待する出力とバイト単位で同じこと（`transpilers/<名前>` と `transpilers/all`）、求めるテストが走ったかを、カバレッジと突き合わせられること（`tests`）を確かめる。サブテストの中身と、飛ばす条件の持ち主は `tests/samples/README.md`「テスト」。

仕様だけのサンプル（`tests/samples/README.md`「仕様だけのサンプル」）で作るサブテストを、この段落は、まだ言っていない（未決: #275）。

- `transpilers/<名前>` をトランスパイラごとに分けるのは、失敗がどのトランスパイラのものかが分かり、一つ実装するごとに、その分が通るようにするため。
- これまでの `shared`（期待する出力のうち、本体に組み込んだ出力のファイルが、今の `hozoc build` の出力と同じ）と、選ぶ宣言を代役に伝える `sample.json` の `select`、まだ読めない書き方のサンプルを保留にする `pending` は、なくす。本体に組み込んだ出力がなくなり、代役が要らなくなったため。
- サンプルは自分の `go.mod` を持つ、このリポジトリの外のモジュールで、`make build` などはその Go を見ない。サンプルだけが使う依存（SQLite のドライバなど）は、サンプルの `go.mod` にだけ置く。
- サンプルは、自分のプラグイン（サンプルの `plugin_dirs` に置く、プロジェクトの中のプラグイン。`main/docs/config.md`「継ぎ目」）を持てる。期待する出力と、マニフェストと語彙を先に書き、プラグインの実装は、ほかのトランスパイラと同じく、その後に作る。
- **テストは、最後の形で書く。** まだ通せないサブテスト（トランスパイラがまだない、今の hozoc がサンプルの設定やマニフェストを読めない、設計文書の版が今の hozoc より先にある）は、足りないものを名指しして飛ばし（設定かマニフェストを読めないだけなら、`check` は、設定を使わない言語の検査に落として通す）、足りないものがそろえば、何も変えずに走る。飛ばす条件の持ち主は `tests/samples/README.md`「飛ばす条件」。
- 書いていて今の設計に足りなかったものは、サンプルの `README.md`「分かったこと」に残す。
