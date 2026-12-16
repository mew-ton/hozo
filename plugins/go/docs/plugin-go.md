# go プラグイン（Go の基底）

## この文書が決めること

Go の基底のトランスパイラ `go`（`main/docs/config.md`「基底と相乗り」。プラグインは `plugins/go/`）の、診断の補足（「診断」）。

ほかのことの持ち主（決定 GO_ADR63）:

- どんな仕様に対しても、何を出すか（置き場、名前、型、op の形、実装を受け取る口、配線の本体、継ぎ目、テストの口、コメント）: `plugins/go/spec/go.hozo` の要求 `hozo.gobase.Requirement`。
- マニフェストと、オプション `module`: `plugins/go/hozo-plugin.toml`。
- 生成したコードが import するパッケージ `runtime`: そのパッケージの説明（`plugins/go/runtime/doc.go`）。
- 仕様を断る決まり（エラーコードと、条件と、重さ）: 「診断」が指す。

## 診断

`emit` の応答の `errors` で返す。検査だけの実行（`hozoc build --no-emit`）も、同じ応答の診断を使う（どれも error の診断になり、`CheckFailed`。`plugins/language/docs/plugin-protocol.md`「起動」「emit」）。位置は、例外の説明に書いた宣言の FQN。

この見出しの診断の、エラーコードと条件と重さの持ち主は、`plugins/go/spec/go.hozo` の、断る要求のケース（`Requirement.GO_REQ16`〜`GO_REQ24`）と、それを指す例外（書き方は `plugins/language/docs/requirements.md`「誤りは、要求に反した例外」）。エラーコードは、要求のケースの名前。

- **`GO-INTERNAL` は、生成器の不具合**（利用者の仕様の誤りではない）: 生成したコードを `go/format` で整形できない、検査を通った IR には来ないはずの形、`View` が欠けている、型の置き場がない（CFG_REQ15 が通したはずのもの）。仕様の誤りではないので、要求も、例外も、持たない。コードは、この綴りのまま。重さは、失敗。
- warning は返さない。`catches` を持つデコレータが配線の op に付いているときの warning は、やめた（基底はデコレータの節を見ない。`plugins/go/spec/go.hozo` の `Requirement.GO_REQ9`（デコレータ））。

この節の細部は、決定 GO_ADR42、GO_ADR50、GO_ADR57 が決めた。
