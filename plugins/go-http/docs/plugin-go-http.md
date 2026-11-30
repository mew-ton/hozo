# go-http プラグイン

## この文書が決めること

トランスパイラ `go-http`（プラグインは `plugins/go-http/`）が、どの op をハンドラにし、何を受け付けないか（「対象」）と、診断の補足（「診断」）。`go-http` は、`http` の語彙の付いた op を、`net/http` のハンドラにし、Go の基底 `go`（`plugins/go/spec/go.hozo`）と、検証の `go-valid`（`plugins/go-valid/spec/go-valid.hozo`）に相乗りする。

ほかのことの持ち主（決定 HTTP_ADR18）:

- 生成する Go のコード（ハンドラ、補助）、オプション、制約の検査、インテグレーションテストの口: `plugins/go-http/spec/go-http.hozo` の要求 `hozo.gohttp.Requirement`。
- 通信の上の形（request と応答の形。言語に依らない約束）: `plugins/http/spec/http.hozo` の分類 `http.contracts.Wire`。go-http の単体テストが、これも満たす。
- `http` の語彙の使い方の検査（HTTP-*）: `plugins/http/docs/plugin-http.md`「対象」「診断」。
- マニフェスト: `plugins/go-http/hozo-plugin.toml`。
- 診断（GOHTTP-*）の ID と条件と重さ: `main/spec/diagnostics/go-http.hozo`（「診断」）。

## 対象

N の単位の対象の op（`main/docs/config.md`「in」）のうち、**経路の op**（`@http.get` か `@http.post` の付いた op。定義と、入力の model の決まりの持ち主は `plugins/http/docs/plugin-http.md`「対象」）を、ハンドラにする。一つもなければ、ファイルを一つも出さず warning を一つ返す。

- **経路の op は、基底の入口の `Ops`（`export` の op だけ）のメソッドとして呼ぶ。** 経路の op が `export` を持つことは、HTTP-1 が確かめている（`plugins/http/docs/plugin-http.md`「診断」）。
- **経路の op の結果の型は、省略可能な配列（`T[]?`）でも、省略可能な、インデックスの model（`Attrs?`。`main/docs/types.md`「インデックスの model」）でもいけない。** そうなら GOHTTP-16。Go では、どちらも `nil` が「値がない」を表すので、補助は、実行時に、値がない（204）ことと、空である（200）ことを見分けられない（二つの応答の持ち主は `plugins/http/spec/http.hozo` の `Wire.Success`）。省略可能な model と scalar（`type.Order?`）は、結果にできる。
- 値のない配列（Go の `nil`）は、空の配列で、`[]` を返す。値のない、インデックスの model（Go の `nil` のマップ）は、空の構造で、`{}` を返す。
- 経路にない要求（404）と、メソッドの合わない要求（405）は、`net/http` の既定の応答（JSON ではない）。
- `http` の語彙を、自分では読み解かない: 経路、入力の読み方、通信に出る union は、語彙のプラグインと同じライブラリ `plugins/http/httpvocab` で求める（`plugins/http/docs/packages.md`「`plugins/http/httpvocab`（外へ出す）」）。

## 診断

`emit` の応答の `errors` で返す。検査だけの実行（`hozoc build --no-emit`）も、同じ応答の診断を使う（`plugins/language/docs/plugin-protocol.md`「起動」「emit」）: `hozoc build --no-emit` で出て、`hozoc build` は、どのファイルも書く前に、止まる。位置は、ケースの説明に書いた宣言の FQN。

**`http` の語彙の使い方の誤りは、go-http の診断にない。** 語彙のプラグイン `http` が、HTTP-* で返す（`plugins/http/docs/plugin-http.md`「診断」）。その検査を通った仕様だけが、このトランスパイラに届く（`plugins/language/docs/plugin-protocol.md`「語彙のプラグイン」）。

この見出しの診断の、ID と条件と重さの持ち主は、`main/spec/diagnostics/go-http.hozo` の分類 `hozo.diagnostics.GoHttp` のケース。

warning（コードは `PLUGIN`）は二つ: 経路の op が一つもない。N の出力の、テストの中の組み立てを、作れない（`plugins/go-http/spec/go-http.hozo` の `Requirement.GOHTTP_REQ4`（インテグレーションテストの口）の「置き場と名前」。メッセージに、理由を入れる。テストのパッケージの `http.go` と、対応表は、出さない）。

- GOHTTP-11 と GOHTTP-16 は、書いたものの整合の検査: 書いたものが、Go の出力と食い違っていれば、出力を型に合わせて変えずに error にする（`plugins/language/docs/requirements.md`「出力を推論しない」）。
- 基底のオプション `module` がないとき（同じ単位の基底が GO-8 を返し、何も書き出されない。`plugins/go/docs/plugin-go.md`「診断」）は、ファイルを返さず、GO-8 も重ねて返さない。上の診断は、GOHTTP-21 のほかは、そのときも返す。
- 生成器の不具合（`View` が欠けている、`http` の語彙の検査（HTTP-*）を通っていない仕様を受け取った、生成したコードを `go/format` で整形できない）は、診断にせず、異常終了する（`Crashed`。`plugins/language/docs/plugin-protocol.md`「起動」）。

この節の細部は、決定 GOHTTP_ADR18、GOHTTP_ADR20、HTTP_ADR8 が決めた。

### 欠番

言語に依らない検査は、語彙のプラグイン `http` に移し、ID を HTTP-* にした（決定 LANG_ADR57）。移した GOHTTP-* は欠番で、別の意味に使い回さない。残したのは、Go の出力（名前、置き場、Go の値の形）か、このトランスパイラのオプションにだけ関わるもの。

| 欠番 | 移した先（`plugins/http/docs/plugin-http.md`「診断」） | 言語に依らない理由 |
|---|---|---|
| GOHTTP-1 | HTTP-1 | 経路の op が、名前空間の外から呼ばれる入口であること |
| GOHTTP-2 | HTTP-2 | 入力の形（引数は、0 個か、入力の model 一つ） |
| GOHTTP-3 | HTTP-3 | フィールドを、要求のどこから読むか |
| GOHTTP-4 | HTTP-4 | ヘッダとクエリに載る型（通信の上の形） |
| GOHTTP-5 | HTTP-5 | 通信に出せる union の条件（通信の上の形） |
| GOHTTP-6 | HTTP-6 | GET の要求は、本文を持たない |
| GOHTTP-7 | HTTP-7 | パスの形 |
| GOHTTP-8 | HTTP-8 | 経路の重なり |
| GOHTTP-12 | HTTP-9 | 全体の形を付けられる型 |
| GOHTTP-13 | HTTP-10 | 一つの場所の、全体の形と項目の形 |
| GOHTTP-14 | HTTP-11 | 項目がないときの扱いを、付けられるフィールド |
| GOHTTP-15 | HTTP-12 | 同上（省略可能なフィールド） |
| GOHTTP-17 | HTTP-13 | 同上（両方を付けたフィールド） |
| GOHTTP-18 | HTTP-14 | 補う値のリテラルと、フィールドの型 |
| GOHTTP-19 | HTTP-15 | 補う値と、フィールドの制約 |

| 残した ID | Go に固有の理由 |
|---|---|
| GOHTTP-9 | このトランスパイラのオプション |
| GOHTTP-10 | Go のパッケージの、公開の名前の当たり |
| GOHTTP-11 | Go のメソッド `Validate` の置き場（単位の `transpilers`） |
| GOHTTP-16 | Go では、`nil` が「値がない」と「空」の両方を表すこと。通信の上の形は、二つを分けられる（`plugins/http/spec/http.hozo` の `Wire.Success`） |
| GOHTTP-20、GOHTTP-21 | Go のテストのパッケージの、名前と置き場 |

この節の細部は、決定 HTTP_ADR8 が決めた。
