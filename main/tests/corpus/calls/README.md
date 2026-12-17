# コーパス `calls`

`calls` の op、`implicit` の付いた関数、デコレータの `implicit calls`、引数のデコレータ、付け先ごとに重ねたデコレータ、op の核の印 `@extern`（決定 LANG_ADR430、LANG_ADR281、LANG_ADR444、LANG_ADR76）の構文を、小さな一つのプロジェクトで一か所ずつ使う（`CONTRIBUTING.md`「コーパス」）。`hozoc build --no-emit` が error も warning もなしで通ること、IR（`plugins/language/spec/ir-spec.hozo` の版 0.38）に載る形、`calls` の op の計算（`main/docs/check.md`「計算」）を確かめる。

| ファイル | 中身 |
|---|---|
| `hozo.toml` | 単位が三つ: 出力したい `namespace = "shop"` と、`shop` が使う例外（`sql.Denied`）と、`calls` が呼ぶ別の名前空間の op（`billing.charge`）の置き場の `"sql"`、`"billing"`。どれも `transpilers = ["none"]` |
| `plugins/none/` | テスト用のプラグインのマニフェスト。トランスパイラ `none`（コーパス `model` と同じ。中身は、にせもののプラグイン `main/internal/fakeplugin` の WASM で、テストが置く）は、ファイルを返さない。`interprets` に、`sql.hozo` の、本体のないデコレータを並べる（なければ、付けた所ごとに CFG_REQ19） |
| `sql.hozo` | `namespace sql`: `implicit calls` を持つデコレータ（付け先ごとに重ねた `where`、`list`、`insert`、`guarded`、`guardedEffect`）。`namespace sql.internal`: `implicit fn`（`where`、`guard`）、`implicit read fn`（`list`）、`implicit effect fn`（`insert`） |
| `billing.hozo` | `namespace billing`。`shop` の `calls` が呼ぶ、別の名前空間の op `charge` |
| `shop.hozo` | `namespace shop`。デコレータと引数のデコレータの付いた `read fn openOrders` と `effect fn addOrder`、`calls` の op `checkout`、核の印 `@extern` の付いた op（本体も `calls` も持たない `legacyPay`、本体を持つ `legacyPlace`、`calls` を持つ `legacySync`）、`checkout` を呼ぶ配線 `checkoutAndPrice` |
| `testdata/expected/check.txt` | `hozoc build --no-emit` の text 出力のゴールデン（`main/tests/corpus_emit_test.go` の `TestCorpusCheckGolden`）。診断はない |

`emit` のゴールデンは持たない（`main/tests/corpus_emit_test.go` の `corpora` の `noOutput`。理由は、コーパス `model` と同じ）。基底 go と rust の、`calls` の op の出力の形は、それぞれのプラグインのテスト（`plugins/go/internal/gobase/testdata/calls`、`plugins/rust/internal/rustbase/testdata/calls`）が確かめる。

## 見出し → 構文

`main/tests/calls_test.go` の `TestCallsCorpusIR` のサブテストは、この表の見出しの名前で、期待する JSON を明示する（文書から手で書いたもの。`-update` では置き直さない）。

| 文書の見出し | 構文（ファイル） | 確かめること |
|---|---|---|
| `plugins/language/spec/ir-spec.hozo`「版」 | — | `Program.version` は `"0.38"` |
| `plugins/language/spec/ir-spec.hozo`「op」の `Op.implicit`、「read」の `Read.implicit`、「state / exception / effect」の `Effect.implicit` | `implicit fn where(…)`、`implicit read fn list(…)`、`implicit effect fn insert(…)`（`sql.hozo`） | `implicit` が真。`implicit fn` は `body` を持たず、`calls` / `reads` / `effects` は `[]`。`implicit read fn` は `state` を、`implicit effect fn` は `target` と `writes` を持たない。`implicit` の付かない関数は、`implicit` が偽 |
| `plugins/language/spec/ir-spec.hozo`「decorator」の `implicitCalls` と `targets` の `param`、「デコレータの適用」 | `@repeatable decorator where(…) for read fn: implicit calls internal.where;` と `decorator where(…) for param: …;`、`list`、`insert`、`guarded`、`guardedEffect`（`sql.hozo`） | 同じ FQN `sql.where` の `Decorator` が二つ、書いた順に並び、`targets` は `["read"]` と `["param"]`。`implicitCalls` の相手は、`implicit fn` が `op`、`implicit read fn` が `read`、`implicit effect fn` が `effect`（`named`） |
| `plugins/language/spec/ir-spec.hozo`「read」の `Read.carried.calls` と、「op」の `OpParam.decorators` | `@sql.list @sql.where("deleted", false) read fn openOrders(@sql.where("user_id") userId: string)`（`shop.hozo`） | 宣言のデコレータが先、引数のデコレータが後ろ（`from` の `decl` と `param`）。`implicit read fn` の相手には、付けた先の `state` を当てはめる |
| `plugins/language/spec/ir-spec.hozo`「state / exception / effect」の `Effect.carried.calls` と `Effect.throws` | `@sql.insert @sql.guardedEffect effect fn addOrder(…)`（`shop.hozo`） | `implicit effect fn` の相手には、付けた先の `target` と `writes` を当てはめる。運ばれた `implicit fn` の例外（`sql.Denied`）は `Effect.throws` に加わる（`main/docs/check.md`「デコレータが運ぶ `implicit calls`」） |
| `plugins/language/spec/ir-spec.hozo`「op」の `Op.calls` と `Op.carried.calls`、`main/docs/check.md`「計算」の Sig(O, v) の `calls` の op | `@sql.guarded export fn checkout(@sql.where("id") order: Order): Order calls priceOf, openOrders, addOrder, orders.post, billing.charge;`（`shop.hozo`） | `Op.calls` は書いた順（op、`read`、効果の `named`、組み込みの効果の `direct`、別の名前空間の op）で、`body` を持たない。`Sig` の効果は `calls` の順、例外は相手と運ばれた呼び出しの相手のもの、`relations` と `successEffects` は、どれも `unknown`、`reads` は相手が読む状態 |
| `plugins/language/spec/ir-spec.hozo`「op」の `Op.extern`、`main/docs/check.md`「核の印 `@extern` の付いた op」 | `@extern("legacy/pay.go:Pay") fn legacyPay(…): Order reads orders effects orders.post;`、本体を持つ `@extern(…) export fn legacyPlace(…)`、`@sql.guarded @extern(…) fn legacySync(…): Order calls legacyPay, priceOf;`（`shop.hozo`） | `extern` は書いた文字列で、`@extern` のない op は持たない。本体も `calls` も持たない op は、節の `reads` と `effects` が `Sig` の読む状態と効果。本体を持つ op は、`body` を持ち、`Sig` を配線の op と同じに本体から計算する。`calls` を持つ op は、`calls` の op と同じに計算する |
