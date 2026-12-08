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

この節の細部は、決定 GOHTTP_ADR18、GOHTTP_ADR20、HTTP_ADR8 が決めた。

### 前の ID

エラーコードは、前は、診断の ID（`GOHTTP-9` の形）だった。前の ID は、コミットの記録や、認めた決定の本文に出てくる。

| 前の ID | 今 |
|---|---|
| GOHTTP-1〜GOHTTP-8 | なくなった。`http` の語彙の使い方の検査のうち、言語に依らないもので、語彙のプラグイン `http` の診断（`plugins/http/docs/plugin-http.md`「診断」）に移した（決定 LANG_ADR57。下の表） |
| GOHTTP-9 | `GOHTTP_REQ10` |
| GOHTTP-10 | `GOHTTP_REQ11` |
| GOHTTP-11 | `GOHTTP_REQ12` |
| GOHTTP-12〜GOHTTP-15 | なくなった。GOHTTP-1〜GOHTTP-8 と同じく、語彙のプラグイン `http` の診断に移した（下の表） |
| GOHTTP-16 | `GOHTTP_REQ13` |
| GOHTTP-17〜GOHTTP-19 | なくなった。GOHTTP-1〜GOHTTP-8 と同じく、語彙のプラグイン `http` の診断に移した（下の表） |
| GOHTTP-20 | `GOHTTP_REQ14` |
| GOHTTP-21 | `GOHTTP_REQ15` |
| （ID なし。経路の op が一つもないことの warning） | `GOHTTP_REQ16` |
| （ID なし。テストの中の組み立てを作れないことの warning） | `GOHTTP_REQ17` |

要求の分類 `hozo.gohttp.Requirement` の、形と振る舞いのケースの名前も、前は、中身を言う名前だった:

| 前の名前 | 今 |
|---|---|
| `Requirement.Options` | `GOHTTP_REQ1` |
| `Requirement.Output` | `GOHTTP_REQ2` |
| `Requirement.Validation` | `GOHTTP_REQ3` |
| `Requirement.IntegrationPort` | `GOHTTP_REQ4` |
| `Requirement.BodyLimit` | `GOHTTP_REQ5` |
| `Requirement.NullIsAbsent` | `GOHTTP_REQ6` |
| `Requirement.FiniteFloat` | `GOHTTP_REQ7` |
| `Requirement.InternalErrorHook` | `GOHTTP_REQ8` |
| `Requirement.ScalarJSON` | `GOHTTP_REQ9` |

前の ID のうち、なくなったものの、移した先:

| なくなった ID | 移した先（`plugins/http/docs/plugin-http.md`「診断」） | 言語に依らない理由 |
|---|---|---|
| GOHTTP-1 | HTTP_REQ7 | 経路の op が、名前空間の外から呼ばれる入口であること |
| GOHTTP-2 | HTTP_REQ8 | 入力の形（引数は、0 個か、入力の model 一つ） |
| GOHTTP-3 | HTTP_REQ9 | フィールドを、request のどこから読むか |
| GOHTTP-4 | HTTP_REQ10 | ヘッダとクエリに載る型（通信の上の形） |
| GOHTTP-5 | HTTP_REQ11 | 通信に出せる union の条件（通信の上の形） |
| GOHTTP-6 | HTTP_REQ12 | GET の request は、request body を持たない |
| GOHTTP-7 | HTTP_REQ13 | パスの形 |
| GOHTTP-8 | HTTP_REQ14 | 経路の重なり |
| GOHTTP-12 | HTTP_REQ15 | 全体の形を付けられる型 |
| GOHTTP-13 | HTTP_REQ16 | 一つの場所の、全体の形と項目の形 |
| GOHTTP-14 | HTTP_REQ17 | 項目がないときの扱いを、付けられるフィールド |
| GOHTTP-15 | HTTP_REQ18 | 同上（省略可能なフィールド） |
| GOHTTP-17 | HTTP_REQ19 | 同上（両方を付けたフィールド） |
| GOHTTP-18 | HTTP_REQ20 | 補う値のリテラルと、フィールドの型 |
| GOHTTP-19 | HTTP_REQ21 | 補う値と、フィールドの制約 |

残した ID（今の GOHTTP_REQ10〜GOHTTP_REQ15）が、Go に固有である理由:

| 今のコード | Go に固有の理由 |
|---|---|
| GOHTTP_REQ10 | このトランスパイラのオプション |
| GOHTTP_REQ11 | Go のパッケージの、公開の名前の当たり |
| GOHTTP_REQ12 | Go のメソッド `Validate` の置き場（単位の `transpilers`） |
| GOHTTP_REQ13 | Go では、`nil` が「値がない」と「空」の両方を表すこと。通信の上の形は、二つを分けられる（`plugins/http/spec/http.hozo` の `Wire.HTTP_REQ4`（成功の応答）） |
| GOHTTP_REQ14、GOHTTP_REQ15 | Go のテストのパッケージの、名前と置き場 |

この節の細部は、決定 HTTP_ADR8 が決めた。
