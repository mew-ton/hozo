# go-cli プラグイン

## この文書が決めること

トランスパイラ `go-cli`（プラグインは `plugins/go-cli/`）について、何がサブコマンドになるか（「対象」）、補う値を制約で確かめること（「補う値と制約」）と、診断の補足（「診断」）。`go-cli` は、語彙 `cli`（語彙のプラグイン `cli` が配る。決定 CLI_ADR1）を Go の CLI の骨組みにし、Go の基底 `go`（`plugins/go/spec/go.hozo`）と、検証の `go-valid`（`plugins/go-valid/spec/go-valid.hozo`）に相乗りする。hozoc 自身の骨組みも、これで生成する（`docs/requirements.md`「自己展開」）。

ほかのことの持ち主は、プラグインのファイル（決定 GOCLI_ADR4、CLI_ADR1）:

- 生成する CLI の骨組みの、Go での形: `plugins/go-cli/spec/go-cli.hozo` の要求 `hozo.gocli.Requirement`（`Requirement.GOCLI_REQ1`〜`GOCLI_REQ5`）。
- 生成する CLI の、言語に依らない振る舞い（引数の解釈、終了コード、表示、使い方）: 語彙 cli の約束 `plugins/cli/spec/cli.hozo` の `cli.contracts.Run`。
- 語彙 `cli` の宣言と意味: `plugins/cli/spec/cli.hozo`。
- マニフェスト: `plugins/go-cli/hozo-plugin.toml`。
- 語彙 `cli` の、言語に依らない使い方の決まり（仕様を断る決まり）: 語彙のプラグイン `cli` の要求 `plugins/cli/spec/requirements.hozo` の `hozo.cli.Requirement`（決定 CLI_ADR2）。`go-cli` は、その診断を返さず、その決まりを通った仕様を前提にする: 語彙のプラグインが error を返した実行では、`emit` は頼まれない（`plugins/language/docs/plugin-protocol.md`「語彙のプラグイン」）。
- `go-cli` にしかない、仕様を断る決まりと、warning で知らせる決まり（エラーコードと、条件と、重さ）: 「診断」が指す。

## 対象

`View.viewer` の名前空間の op のうち、単位の対象（`main/docs/config.md`「in」。`View.files`）で、`@cli.command(name)` の付いたものがサブコマンド（`sdk.OpsWith`）。

サブコマンドの op と、その引数の model（入力の model）に、何を書けるかの持ち主は、語彙のプラグイン `cli` の要求（`plugins/cli/spec/requirements.hozo` の `hozo.cli.Requirement`）と、`plugins/go-cli/spec/go-cli.hozo` の、断る要求。何についての決まりが、どの要求かは、次の表:

| 何についての決まりか | 断る要求 |
|---|---|
| op の `export` | `hozo.cli.Requirement.CLI_REQ6` |
| op の引数（0 個か、model 一つ） | `hozo.cli.Requirement.CLI_REQ1` |
| コマンドの名前と、フラグの名前の重なり | `hozo.cli.Requirement.CLI_REQ5` |
| フィールドの、値の出どころ（`@cli.arg`、`@cli.flag`、`@cli.env`） | `hozo.cli.Requirement.CLI_REQ2` |
| フィールドに書ける型 | `hozo.cli.Requirement.CLI_REQ3` |
| `@cli.arg` の位置 | `hozo.cli.Requirement.CLI_REQ7`（1 から続く）、`hozo.cli.Requirement.CLI_REQ4`（`array` は、いちばん後ろ） |
| `@cli.required` と `@cli.default` | `hozo.cli.Requirement.CLI_REQ8`（省略可能なフィールドに付けない）、`hozo.cli.Requirement.CLI_REQ9`（両方は付けない）、`hozo.cli.Requirement.CLI_REQ10`（リテラルが、型に渡せる）、`Requirement.GOCLI_REQ19`（値が、制約に合う） |
| 別の名前空間の、`Validate` を持つ入力の model | `Requirement.GOCLI_REQ14` |
| `cli.go` の置き場と、子の名前空間 `N.cli` | `Requirement.GOCLI_REQ12` |
| 設定 `[emit.options.go-cli]` | `Requirement.GOCLI_REQ13` |

この節の細部は、決定 GOCLI_ADR8 が決めた。

## 補う値と制約

`@cli.default` の値は、生成するときに、そのフィールドの制約（`@valid.*`）で確かめる（合わない仕様は、`plugins/go-cli/spec/go-cli.hozo` の `Requirement.GOCLI_REQ19`（`@cli.default` の値は、フィールドの制約に合う）が断る）。確かめ方の持ち主は `plugins/valid/docs/plugin-valid.md`「値一つを確かめる」。生成するときに確かめる理由は、語彙のプラグイン `http` と同じ（`plugins/http/docs/plugin-http.md`「補う値と制約」）。

## 診断

`emit` の応答の `errors`（重さが warning のものは、`warnings`）で返す。検査だけの実行（`hozoc build --no-emit`）も、同じ応答の診断を使う（`plugins/language/docs/plugin-protocol.md`「起動」「emit」）。

この見出しの診断の、エラーコードと条件と重さの持ち主は、`plugins/go-cli/spec/go-cli.hozo` の、断る要求のケース（`Requirement.GOCLI_REQ12`〜`GOCLI_REQ14`、`GOCLI_REQ19`）、warning で知らせる要求のケース（`GOCLI_REQ20`）と、それを指す例外（書き方は `plugins/language/docs/requirements.md`「誤りは、要求に反した例外」）。エラーコードは、要求のケースの名前。

warning は一つ: GOCLI_REQ20（go-cli を並べた単位の名前空間は、`@cli.command` の付いた op を持つ）。応答の `warnings` で、コードを付けて返す（表示は `warning[GOCLI_REQ20]: …`。`plugins/language/docs/plugin-protocol.md`「emit」）。

- 入力の model の診断（GOCLI_REQ19）は、同じ model を二つのサブコマンドが使っていても、一度だけ返す。
- 基底のオプション `module` がないとき（同じ単位の基底が GO_REQ22 を返し、何も書き出されない。`plugins/go/docs/plugin-go.md`「診断」）は、ファイルを返さず、GO_REQ22 も重ねて返さない。上の診断は、そのときも返す。
- 生成器の不具合（`View` が欠けている、生成したコードを `go/format` で整形できない）は、診断にせず、異常終了する（`Crashed`。`plugins/language/docs/plugin-protocol.md`「起動」）。

### 前の ID

エラーコードは、前は、診断の ID（`CLI-3` の形）だった。前の ID は、コミットの記録や、認めた決定の本文に出てくる。欠番は、なかった。その後、言語に依らない決まりは、語彙のプラグイン `cli` の要求に移り（決定 CLI_ADR2）、`go-cli` の要求の番号は、欠番になった。

| 前の ID | `go-cli` の要求 | 今 |
|---|---|---|
| CLI-1 | `GOCLI_REQ6`（欠番） | `CLI_REQ1` |
| CLI-2 | `GOCLI_REQ7`（欠番） | `CLI_REQ2` |
| CLI-3 | `GOCLI_REQ8`（欠番） | `CLI_REQ3` |
| CLI-4 | `GOCLI_REQ9`（欠番） | `CLI_REQ4` |
| CLI-5 | `GOCLI_REQ10`（欠番） | `CLI_REQ5` |
| CLI-6 | `GOCLI_REQ11`（欠番） | `CLI_REQ6` |
| CLI-7 | `GOCLI_REQ12` | `GOCLI_REQ12` |
| CLI-8 | `GOCLI_REQ13` | `GOCLI_REQ13` |
| CLI-9 | `GOCLI_REQ14` | `GOCLI_REQ14` |
| CLI-10 | `GOCLI_REQ15`（欠番） | `CLI_REQ7` |
| CLI-11 | `GOCLI_REQ16`（欠番） | `CLI_REQ8` |
| CLI-12 | `GOCLI_REQ17`（欠番） | `CLI_REQ9` |
| CLI-13 | `GOCLI_REQ18`（欠番） | `CLI_REQ10` |
| CLI-14 | `GOCLI_REQ19` | `GOCLI_REQ19` |
| （ID なし。`@cli.command` の op が一つもないことの warning） | `GOCLI_REQ20` | `GOCLI_REQ20` |

要求の分類 `hozo.gocli.Requirement` の、形と振る舞いのケースの名前も、前は、中身を言う名前だった:

| 前の名前 | 今 |
|---|---|
| `Requirement.Output` | `GOCLI_REQ1` |
| `Requirement.Arguments` | `GOCLI_REQ2` |
| `Requirement.CommandFunctions` | `GOCLI_REQ3` |
| `Requirement.Run` | `GOCLI_REQ4` |
| `Requirement.Usage` | `GOCLI_REQ5` |
