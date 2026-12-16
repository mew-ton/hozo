# go-http プラグイン

## この文書が決めること

トランスパイラ `go-http`（プラグインは `plugins/go-http/`）が、どの op をハンドラにするか（「対象」）と、診断の補足（「診断」）。`go-http` は、`http` の語彙の付いた op を、`net/http` のハンドラにし、Go の基底 `go`（`plugins/go/spec/go.hozo`）と、検証の `go-valid`（`plugins/go-valid/spec/go-valid.hozo`）に相乗りする。

ほかのことの持ち主（決定 HTTP_ADR18）:

- 生成する Go のコード（ハンドラ、補助）、オプション、制約の検査、インテグレーションテストの口: `plugins/go-http/spec/go-http.hozo` の要求 `hozo.gohttp.Requirement`。
- 通信の上の形（request と応答の形。言語に依らない約束）: `plugins/http/spec/http.hozo` の分類 `http.contracts.Wire`。go-http の単体テストが、これも満たす。
- `http` の語彙の使い方の検査（HTTP_REQ*）: `plugins/http/docs/plugin-http.md`「対象」「診断」。
- マニフェスト: `plugins/go-http/hozo-plugin.toml`。
- 仕様を断る決まりと、warning で知らせる決まり（エラーコードと、条件と、重さ）: 「診断」が指す。

## 対象

N の単位の対象の op（`main/docs/config.md`「in」）のうち、**経路の op**（`@http.get` か `@http.post` の付いた op。定義と、入力の model の決まりの持ち主は `plugins/http/docs/plugin-http.md`「対象」）を、ハンドラにする。一つもない仕様の扱いは、`plugins/go-http/spec/go-http.hozo` の `Requirement.GOHTTP_REQ16`（go-http を並べた単位の名前空間は、経路の op を持つ）。

- **経路の op は、基底の入口の `Ops`（`export` の op だけ）のメソッドとして呼ぶ。** 経路の op が `export` を持つことは、HTTP_REQ7 が確かめている（`plugins/http/docs/plugin-http.md`「診断」）。
- **ハンドラにできない結果の型がある。** 条件と理由は、`plugins/go-http/spec/go-http.hozo` の `Requirement.GOHTTP_REQ13`（結果の型は、省略可能な配列でも、省略可能な、インデックスの model でもない）。
- 結果の配列が Go の `nil` なら、空の配列 `[]` を返す。インデックスの model が `nil` のマップなら、空のオブジェクト `{}` を返す（結果の型は省略可能でないので、`nil` は「なし」でなく、空の値。`plugins/go/spec/go.hozo` の `Requirement.GO_REQ4`）。
- 経路にない request（404）と、メソッドの合わない request（405）は、`net/http` の既定の応答（JSON ではない）。
- `http` の語彙を、自分では読み解かない: 経路、入力の読み方、通信に出る union は、語彙のプラグインと同じライブラリ `plugins/http/httpvocab` で求める（`plugins/http/docs/packages.md`「`plugins/http/httpvocab`（外へ出す）」）。

## 診断

`emit` の応答の `errors`（重さが warning のものは、`warnings`）で返す。検査だけの実行（`hozoc build --no-emit`）も、同じ応答の診断を使う（`plugins/language/docs/plugin-protocol.md`「起動」「emit」）: `hozoc build --no-emit` で出て、error があれば、`hozoc build` は、どのファイルも書く前に、止まる。位置は、例外の説明に書いた宣言の FQN。

**`http` の語彙の使い方の誤りは、go-http の診断にない。** 語彙のプラグイン `http` が、HTTP_REQ* で返す（`plugins/http/docs/plugin-http.md`「診断」）。その検査を通った仕様だけが、このトランスパイラに届く（`plugins/language/docs/plugin-protocol.md`「語彙のプラグイン」）。

この見出しの診断の、エラーコードと条件と重さの持ち主は、`plugins/go-http/spec/go-http.hozo` の、断る要求のケース（`Requirement.GOHTTP_REQ10`〜`GOHTTP_REQ15`）、warning で知らせる要求のケース（`GOHTTP_REQ16`、`GOHTTP_REQ17`）と、それを指す例外（書き方は `plugins/language/docs/requirements.md`「誤りは、要求に反した例外」）。エラーコードは、要求のケースの名前。どれも、Go の出力（名前、置き場、Go の値の形）か、このトランスパイラのオプションにだけ関わる。

warning は二つ: GOHTTP_REQ16（go-http を並べた単位の名前空間は、経路の op を持つ）、GOHTTP_REQ17（テストの中の組み立ては、作れる）。応答の `warnings` で、コードを付けて返す（表示は `warning[GOHTTP_REQ16]: …`。`plugins/language/docs/plugin-protocol.md`「emit」）。

- 基底のオプション `module` がないとき（同じ単位の基底が GO_REQ22 を返し、何も書き出されない。`plugins/go/docs/plugin-go.md`「診断」）は、ファイルを返さず、GO_REQ22 も重ねて返さない。上の診断は、GOHTTP_REQ15 と GOHTTP_REQ17 のほかは、そのときも返す（この二つが返さないことは、その要求の説明が言う）。
- 生成器の不具合（`View` が欠けている、`http` の語彙の検査（HTTP_REQ*）を通っていない仕様を受け取った、生成したコードを `go/format` で整形できない）は、診断にせず、異常終了する（`Crashed`。`plugins/language/docs/plugin-protocol.md`「起動」）。

この節の細部は、決定 GOHTTP_ADR20、HTTP_ADR8 が決めた。
