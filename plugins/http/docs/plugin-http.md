# http の語彙のプラグイン

## この文書が決めること

語彙のプラグイン `http`（`plugins/language/docs/plugin-protocol.md`「語彙のプラグイン」。プラグインは `plugins/http/`）が読む、`http` の語彙の使い方: どの op が経路かと、使い方の決まりを言う言葉（「対象」）、補う値と制約（「補う値と制約」）、診断の補足と、前の ID との対応（「診断」）。決まりを読み解くコードは、Go のライブラリ `plugins/http/httpvocab`（`plugins/http/docs/packages.md`「`plugins/http/httpvocab`（外へ出す）」）。

ほかのことの持ち主（決定 HTTP_ADR18）:

- 通信の上の形（request と応答の形。言語に依らない約束）: `plugins/http/spec/http.hozo` の分類 `http.contracts.Wire`。
- マニフェスト: `plugins/http/hozo-plugin.toml`。
- 語彙の宣言（デコレータ、例外、model）と、その意味: `plugins/http/spec/http.hozo`。
- 語彙を使う仕様が守る、使い方の決まり（反した仕様を断る。エラーコードと、条件と、重さ）: `plugins/http/spec/requirements.hozo` の要求 `hozo.http.Requirement` と、それを指す例外。「対象」と「診断」が指す。
- ある言語への出し方（ハンドラ、テストの口）: その言語のトランスパイラ（Go は `plugins/go-http/spec/go-http.hozo`）。

## 対象

仕様の op（どの名前空間のものも。出力の単位がない名前空間と、外の仕組みの名前空間の op も、含む）のうち、`@http.get` か `@http.post` の付いたものが**経路の op**。経路は、op に付いた `@http.get` / `@http.post` ごとに一つ（両方が付いた op は、書かれた順に二つの経路を持つ）。経路の op が一つもなければ、このプラグインは、何も返さない。

**`http` のデコレータを、読むトランスパイラのない印として付けておくことは、できない**: このプラグインが入っていれば、下の決まりは、どの経路の op にも掛かる。足りないもの（`export`、入力の model、場所のデコレータ）も、設計だけの段階の仕様と、外の仕組みの op に、同じに求める（決定 HTTP_ADR5）。

決まりを言う言葉:

- **入力の model** は、経路の op の、ただ一つの引数の型の model。
- **場所**は、三つ（ヘッダ、クエリ、本文）。入力の model のフィールドを、request のどこから読むかを言うデコレータは、六つで、場所ごとに、**項目の形**（`@http.header` / `@http.query` / `@http.body`）と、**全体の形**（`@http.headerObj` / `@http.queryObj` / `@http.bodyObj`）。意味の持ち主は `plugins/http/spec/http.hozo`。
- **JSON にできる型**は、核の型、scalar、リテラルの型、model（インデックスの model を含む）、`optional`、`array`、通信に出せる union（`plugins/language/spec/language.hozo` の `Base.UnionJSON`）と、それらの組み合わせ。JSON にできない型は、通信に出せない union と、それを中に持つ型だけで、通信に出る型（本文から読むフィールドの型、結果の型、`@http.status` を持つ例外の引数の型）にある仕様は、`Requirement.HTTP_REQ11`（通信に出る型の中の union は、通信に出せる union）が断る。

**使い方の決まり**は、次の表の要求（`plugins/http/spec/requirements.hozo` の `hozo.http.Requirement`）。条件の持ち主は、要求の説明で、反した仕様は、その要求が断る:

| 何の決まりか | 要求 |
|---|---|
| 経路の op | `Requirement.HTTP_REQ7`（経路の op は、`export` を持つ）、`Requirement.HTTP_REQ8`（経路の op の引数は、0 個か、フィールドを持つ model 一つ）、`Requirement.HTTP_REQ12`（`@http.get` の op の入力は、本文から読むフィールドを持たない） |
| 経路のパス | `Requirement.HTTP_REQ13`（経路のパスは、`/` で始まる、決まった文字列）、`Requirement.HTTP_REQ14`（一つの名前空間の中の経路は、メソッドとパスの組が、どれも違う） |
| 入力の model のフィールドの、場所のデコレータ | `Requirement.HTTP_REQ9`（ちょうど一つ持つ）、`Requirement.HTTP_REQ15`（全体の形を付けるフィールドの型は、フィールドを持つ model）、`Requirement.HTTP_REQ16`（一つの場所に、全体の形は、高々一つで、項目の形とは、一緒に書かない） |
| 項目が request にないときの扱いを言うデコレータ（`@http.required`、`@http.default`。意味の持ち主は `plugins/http/spec/http.hozo`） | `Requirement.HTTP_REQ17`（項目の形を持つフィールドにだけ付ける）、`Requirement.HTTP_REQ18`（省略可能なフィールドに付けない）、`Requirement.HTTP_REQ19`（一つのフィールドに、両方は、付けない）、`Requirement.HTTP_REQ20`（`@http.default` のリテラルは、フィールドの型に渡せる）、`Requirement.HTTP_REQ21`（`@http.default` の値は、フィールドの制約に合う。「補う値と制約」） |
| フィールドの型と、通信に出る型 | `Requirement.HTTP_REQ10`（ヘッダかクエリから読むフィールドの型は、文字列一つから読める型）、`Requirement.HTTP_REQ11`（通信に出る型の中の union は、通信に出せる union）、`Requirement.HTTP_REQ22`（本文の項目のフィールドの型は、リテラルの型そのものでない） |
| 例外の、応答の形のデコレータ（`@http.status`、`@http.badRequest`。意味の持ち主は `plugins/http/spec/http.hozo` の `Wire.HTTP_REQ5`（失敗の応答）） | `Requirement.HTTP_REQ23`（一つの例外に、両方は、付けない）、`Requirement.HTTP_REQ24`（`@http.badRequest` のステータスは、400 から 499 まで）、`Requirement.HTTP_REQ25`（文言の中の `{<名前>}` は、その例外の、型が `string` の引数を指す） |

- ヘッダとクエリのフィールドの型が、リテラルの型の仕様は、`Requirement.HTTP_REQ10` が断る（`Requirement.HTTP_REQ22` が見るのは、本文の項目だけ。読む形: 未決: #129）。
- パスの中の値（`/orders/{key}`）は、`Requirement.HTTP_REQ13` が断る（入力のフィールドに結ぶ語彙: 未決: #272）。
- **入力の model の検査は、model ごとに一度。** 二つの経路の op が、同じ model を入力にしていても、その model の診断（HTTP_REQ9、HTTP_REQ10、HTTP_REQ15〜HTTP_REQ21）は、一度だけ返す。

この節の細部は、決定 GOHTTP_ADR10、HTTP_ADR9 が決めた。

## 補う値と制約

`@http.default` の値は、そのフィールドの制約（`@valid.*`）で確かめる: 合わない仕様は、`plugins/http/spec/requirements.hozo` の `Requirement.HTTP_REQ21`（`@http.default` の値は、フィールドの制約に合う）が断る。確かめ方の持ち主は `plugins/valid/docs/plugin-valid.md`「値一つを確かめる」で、`go-cli` の `@cli.default` も、同じに確かめる（`plugins/go-cli/docs/plugin-go-cli.md`「補う値と制約」）。

## 診断

`read` の応答の `errors` で返す（`plugins/language/docs/plugin-protocol.md`「read」）。順は、名前空間の IR の順、その中は、op の宣言順。同じ診断（エラーコード、位置、メッセージが同じ）は、一度だけ。位置は、例外の説明に書いた宣言の FQN。warning は、返さない。

この見出しの診断の、エラーコードと条件と重さの持ち主は、`plugins/http/spec/requirements.hozo` の、断る要求のケース（`Requirement.HTTP_REQ7`〜`HTTP_REQ25`）と、それを指す例外（書き方は `plugins/language/docs/requirements.md`「誤りは、要求に反した例外」）。エラーコードは、要求のケースの名前。

- **どの診断も、書いたものの整合の検査**: デコレータが言ったことと、model と op の宣言が食い違っていれば、error にする。出し方を、型に合わせて変える言語のトランスパイラは、ない（`plugins/language/docs/requirements.md`「出力を推論しない」）。
- 仕様が、検査の前提を欠くとき（頼みごとに `spec` がない）は、診断にせず、異常終了する（`Crashed`。`plugins/language/docs/plugin-protocol.md`「起動」）。

この節の細部は、決定 HTTP_ADR11 が決めた。

### 前の ID

エラーコードは、前は、診断の ID（`HTTP-3` の形）だった。前の ID は、コミットの記録や、認めた決定の本文に出てくる。

| 前の ID | 今 | 前の ID | 今 | 前の ID | 今 | 前の ID | 今 |
|---|---|---|---|---|---|---|---|
| HTTP-1 | `HTTP_REQ7` | HTTP-2 | `HTTP_REQ8` | HTTP-3 | `HTTP_REQ9` | HTTP-4 | `HTTP_REQ10` |
| HTTP-5 | `HTTP_REQ11` | HTTP-6 | `HTTP_REQ12` | HTTP-7 | `HTTP_REQ13` | HTTP-8 | `HTTP_REQ14` |
| HTTP-9 | `HTTP_REQ15` | HTTP-10 | `HTTP_REQ16` | HTTP-11 | `HTTP_REQ17` | HTTP-12 | `HTTP_REQ18` |
| HTTP-13 | `HTTP_REQ19` | HTTP-14 | `HTTP_REQ20` | HTTP-15 | `HTTP_REQ21` | HTTP-16 | `HTTP_REQ22` |
| HTTP-17 | `HTTP_REQ23` | HTTP-18 | `HTTP_REQ24` | HTTP-19 | `HTTP_REQ25` |  |  |

語彙の約束の分類 `http.contracts.Wire`（`plugins/http/spec/http.hozo`）のケースの名前も、前は、中身を言う名前だった:

| 前の名前 | 今 |
|---|---|
| `Wire.Request` | `HTTP_REQ1` |
| `Wire.ValueJSON` | `HTTP_REQ2` |
| `Wire.Union` | `HTTP_REQ3` |
| `Wire.Success` | `HTTP_REQ4` |
| `Wire.Failure` | `HTTP_REQ5` |
| `Wire.BeforeOp` | `HTTP_REQ6` |

HTTP-1〜HTTP-15 は、`go-http` の診断（GOHTTP-n）から移したものだった。どの GOHTTP-n が、どれになったかの表は `plugins/go-http/docs/plugin-go-http.md`「診断」の「前の ID」。
