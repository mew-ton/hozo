# go-design プラグイン

## この文書が決めること

トランスパイラ `go-design`（プラグインは `plugins/go-design/`）について、フローの op の決まりが、どの要求にあるか（「フローの op の決まり」）と、診断の補足（「診断」）。`go-design` は、設計の図の語彙（`plugins/design/spec/prd.hozo`「設計の図の語彙」）を読んで、テストを受け取る口を出し、Go の基底 `go`（`plugins/go/spec/go.hozo`）に相乗りする。

ほかのことの持ち主は、プラグインのファイル（決定 GODESIGN_ADR10）:

- 出す口の形と振る舞い、オプション `requirements` の意味: `plugins/go-design/spec/go-design.hozo` の要求 `hozo.godesign.Requirement`（`GODESIGN_REQ1`〜`GODESIGN_REQ5`）。
- マニフェスト: `plugins/go-design/hozo-plugin.toml`。
- 仕様を断る決まりと、warning で知らせる決まり（エラーコードと、条件と、重さ）: 「診断」が指す。

## フローの op の決まり

フローの op（`@prd.business.flow` の付いた op）が守ることは、四つ。条件と理由の持ち主は、語彙 `prd` の約束 `prd.contracts.FlowTests`（`plugins/design/spec/prd.hozo`。決定 DESIGN_ADR43）のケースで、エラーコードの持ち主は、それを名指す、`plugins/go-design/spec/go-design.hozo` の、断る要求のケース。反した仕様は、error（「診断」）。フローと、操作の op の役の持ち主は `plugins/design/spec/prd.hozo`「担い手の種類と、フローの名前空間」。

| 決まり | 約束のケース | 要求 |
|---|---|---|
| `export` を持つ | `FlowTests.Export` | `Requirement.GODESIGN_REQ6` |
| 本体を持ち（配線）、`never` を返さない | `FlowTests.Wiring` | `Requirement.GODESIGN_REQ7` |
| 配線が呼ぶのは、操作の op（`@prd.usecase.of` の付いた op）だけ | `FlowTests.Calls` | `Requirement.GODESIGN_REQ8` |
| フローを持つ名前空間は、操作の op を持たない | `FlowTests.Home` | `Requirement.GODESIGN_REQ9` |

この節の細部は、決定 GODESIGN_ADR4、GODESIGN_ADR7、DESIGN_ADR43 が決めた。

## 診断

`emit` の応答の `errors` と `warnings` で返す。検査だけの実行（`hozoc build --no-emit`）も、同じ応答の診断を使う（`plugins/language/docs/plugin-protocol.md`「起動」「emit」）。

この見出しの診断の、エラーコードと条件と重さの持ち主は、`plugins/go-design/spec/go-design.hozo` の、断る要求のケース（`Requirement.GODESIGN_REQ6`〜`GODESIGN_REQ12`）、warning で知らせる要求のケース（`GODESIGN_REQ13`、`GODESIGN_REQ14`）と、それを指す例外（書き方は `plugins/language/docs/requirements.md`「誤りは、要求に反した例外」）。エラーコードは、要求のケースの名前。

warning は二つ: GODESIGN_REQ13（go-design を並べた単位の名前空間は、フローか、要求を持つ）、GODESIGN_REQ14（要求は、どれかの設計から指される）。応答の `warnings` で、コードを付けて返す（表示は `warning[GODESIGN_REQ14]: …`。`plugins/language/docs/plugin-protocol.md`「emit」）。

- 基底のオプション `module` がないとき（同じ単位の基底が GO_REQ22 を返し、何も書き出されない。`plugins/go/docs/plugin-go.md`「診断」）は、ファイルを返さず、GO_REQ22 も重ねて返さない。置き場を求められないので、GODESIGN_REQ12 は確かめない（その要求の説明が言う）。ほかの診断は、そのときも返す。warning も、返す。
- 生成器の不具合（`View` が欠けている、生成したコードを `go/format` で整形できない）は、診断にせず、異常終了する（`Crashed`。`plugins/language/docs/plugin-protocol.md`「起動」）。

この節の細部は、決定 GOHTTP_ADR18 が決めた。

### 前の ID

エラーコードは、前は、診断の ID（`GODESIGN-3` の形）だった。前の ID は、コミットの記録や、認めた決定の本文に出てくる。欠番は、なかった。

| 前の ID | 今 |
|---|---|
| GODESIGN-1 | `GODESIGN_REQ6` |
| GODESIGN-2 | `GODESIGN_REQ7` |
| GODESIGN-3 | `GODESIGN_REQ8` |
| GODESIGN-4 | `GODESIGN_REQ9` |
| GODESIGN-5 | `GODESIGN_REQ10` |
| GODESIGN-6 | `GODESIGN_REQ11` |
| GODESIGN-7 | `GODESIGN_REQ12` |
| （ID なし。フローがなく、要求が一つもないことの warning） | `GODESIGN_REQ13` |
| （ID なし。どこからも指されていない要求の warning） | `GODESIGN_REQ14` |

要求のケースの名前も、前は、中身を言う名前だった。

| 前の名前 | 今 |
|---|---|
| `Requirement.Targets` | `Requirement.GODESIGN_REQ1` |
| `Requirement.Output` | `Requirement.GODESIGN_REQ2` |
| `Requirement.FlowPort` | `Requirement.GODESIGN_REQ3` |
| `Requirement.RequirementPort` | `Requirement.GODESIGN_REQ4` |
| `Requirement.Designs` | `Requirement.GODESIGN_REQ5` |
