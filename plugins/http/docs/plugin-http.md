# http の語彙のプラグイン

## この文書が決めること

語彙のプラグイン `http`（`plugins/language/docs/plugin-protocol.md`「語彙のプラグイン」。プラグインは `plugins/http/`）が確かめる、`http` の語彙の使い方: どの op が経路か（「対象」）、補う値と制約（「補う値と制約」）、診断の補足（「診断」）。決まりを読み解くコードは、Go のライブラリ `plugins/http/httpvocab`（`plugins/http/docs/packages.md`「`plugins/http/httpvocab`（外へ出す）」）。

ほかのことの持ち主（決定 HTTP_ADR18）:

- 通信の上の形（request と応答の形。言語に依らない約束）: `plugins/http/spec/http.hozo` の分類 `http.contracts.Wire`。
- マニフェスト: `plugins/http/hozo-plugin.toml`。
- 語彙の宣言（デコレータ、例外、model）と、その意味: `plugins/http/spec/http.hozo`。
- 診断（HTTP-*）の ID と条件と重さ: `main/spec/diagnostics/http.hozo`（「診断」）。
- ある言語への出し方（ハンドラ、テストの口）: その言語のトランスパイラ（Go は `plugins/go-http/spec/go-http.hozo`）。

## 対象

仕様の op（どの名前空間のものも。出力の単位がない名前空間と、外の仕組みの名前空間の op も、含む）のうち、`@http.get` か `@http.post` の付いたものが**経路の op**。経路は、op に付いた `@http.get` / `@http.post` ごとに一つ（両方が付いた op は、書かれた順に二つの経路を持つ）。経路の op が一つもなければ、このプラグインは、何も返さない。

**`http` のデコレータを、読むトランスパイラのない印として付けておくことは、できない**: このプラグインが入っていれば、下の決まりは、どの経路の op にも掛かる。足りないもの（`export`、入力の model、場所のデコレータ）も、設計だけの段階の仕様と、外の仕組みの op に、同じに求める（決定 HTTP_ADR5）。

- **経路の op は `export` が付いていなければならない。** 経路の op は、名前空間の外からの呼び出しが届く入口。付いていなければ HTTP-1。黙ってその経路を飛ばすことはしない（仕様に書いた経路が、気づかないうちにサーバーから消える）。`@http.*` が付いていれば `export` と見なすこともしない（語彙のデコレータが、本体の検査の結果を変えることになる）。
- 経路の op の引数は、0 個か、model 一つ（**入力の model**）。それ以外は HTTP-2。インデックスの model（`main/docs/types.md`「インデックスの model」）は、フィールドを持たないので、入力の model にできない（HTTP-2）。
- 入力の model の各フィールドは、要求のどこから読むかを言う六つのデコレータのどれかを、**ちょうど一つ**持つ。そうでなければ HTTP-3。六つは、三つの場所（ヘッダ、クエリ、本文）ごとの、**項目の形**（`@http.header` / `@http.query` / `@http.body`）と、**全体の形**（`@http.headerObj` / `@http.queryObj` / `@http.bodyObj`）。意味の持ち主は `plugins/http/spec/http.hozo`で、そこが言う二つの決まりを、このプラグインが確かめる:
  - 全体の形は、型が、フィールドを持つ model のフィールドにだけ付けられる（省略可能な model、配列、インデックスの model には、付けられない）。そうでなければ HTTP-9。
  - 全体の形は、一つの場所に高々一つで、同じ場所の項目の形とは一緒に書けない（`@http.bodyObj` と `@http.body` を、一つの入力の model に書けない）。そうでなければ HTTP-10。
- **要求に項目がないときの扱い**を言う二つのデコレータ（`@http.required`、`@http.default`。意味の持ち主は `plugins/http/spec/http.hozo`）について、このプラグインが確かめる決まりは四つ:
  - 二つのデコレータを付けられるのは、項目の形（`@http.header` / `@http.query` / `@http.body`）を持つフィールドだけ。そうでなければ HTTP-11。全体の形のフィールドにも、全体の形で受け取る model の中のフィールドにも、付けられない: 全体の形の中の項目は、なければ、いつも零値のまま（扱いを言いたい項目は、項目の形で書く）。
  - 省略可能なフィールド（`T?`）には、どちらも付けられない。付いていれば HTTP-12。型は「なくてよい」と言っている: なければ誤りにするなら、また、なければ値を入れるなら、省略可能にしない。
  - 一つのフィールドに、両方は付けられない。付いていれば HTTP-13。
  - `@http.default` のリテラルは、フィールドの型（scalar は元の核の型）に渡せなければならない（`main/docs/types.md`「互換」の 10: 整数のリテラルは `float` にも渡せる）。渡せなければ HTTP-14。
- フィールドの型（scalar は元の核の型で見る）。全体の形では、その model のフィールドの一つずつを、同じ場所の項目として見る:

| 場所 | 受け付ける型 | それ以外 |
|---|---|---|
| ヘッダ | `string`、その省略可能 | HTTP-4 |
| クエリ | `string` / `int` / `float` / `boolean`、その省略可能 | HTTP-4 |
| 本文 | JSON にできる型（下の「JSON にできる型」） | HTTP-5 |

- `@http.get` の op は、本文のデコレータ（`@http.body`、`@http.bodyObj`）のフィールドを持てない（HTTP-6）。
- パスは、`/` で始まる、決まった文字列。`{` か `}` を含むパス（パスの中の値）は、それを入力のフィールドに結ぶ語彙がまだないので HTTP-7。
- **一つの名前空間の中で、同じメソッドとパスの組が二つあれば HTTP-8。** 別の名前空間の経路とは、比べない（別のサーバーでありうる）。
- **例外の、応答の形のデコレータ**（`@http.status`、`@http.badRequest`。意味は`plugins/http/spec/http.hozo` の `Wire.Failure`）について、このプラグインが確かめる決まりは三つ。経路の op が投げるかどうかによらず、`http` のデコレータの付いた、どの例外にも掛かる:
  - 一つの例外に、`@http.status` と `@http.badRequest` の両方は付けられない。付いていれば HTTP-17。
  - `@http.badRequest` の n は、400 から 499 まで。そうでなければ HTTP-18。
  - `@http.badRequest` の m の中の `{<名前>}` は、その例外の、型が `string`（scalar は元の核の型で見る）の引数を、名前で指さなければならない。指していない名前、型が `string` でない引数、閉じていない `{` か、開いていない `}` は HTTP-19。
- **JSON にできる型**: 核の型、scalar、リテラルの型、model（インデックスの model を含む）、`optional`、`array`、通信に出せる union（`plugins/language/spec/language.hozo` の `Base.UnionJSON`）と、それらの組み合わせ。通信に出せない union（`arms`）と、それを中に持つ型は、本文（`@http.body`、`@http.bodyObj`）、結果、`@http.status` を持つ例外の引数の型のどこに現れても HTTP-5。
- **本文の項目（`@http.body`）のフィールドの型が、リテラルの型そのもの**なら HTTP-16: 入力の model の、項目を、リテラルの型で読む形を、まだ決めていない（`docs/open.md`「語彙とプラグイン」）。リテラルの型のフィールドを持つ model を、本文の全体（`@http.bodyObj`）か、項目の型にすることは、できる。ヘッダとクエリのフィールドの型が、リテラルの型なら、HTTP-4。
- **入力の model の検査は、model ごとに一度。** 二つの経路の op が、同じ model を入力にしていても、その model の診断（HTTP-3、HTTP-4、HTTP-9〜HTTP-15）は、一度だけ返す。

この節の細部は、決定 GOHTTP_ADR10、HTTP_ADR9 が決めた。

## 補う値と制約

`@http.default` の値は、そのフィールドの制約（`@valid.*`。フィールドに付いたものと、型の scalar に付いたもの）で確かめる。合わなければ HTTP-15。書いたものどうしの矛盾なので、実行時の検査（合わなければ、その項目のない要求がいつも 400 になる）には任せない。サーバーが、入力の制約を確かめる設定かどうかに、よらない。確かめ方の持ち主は `plugins/valid/docs/plugin-valid.md`「値一つを確かめる」で、`go-cli` の `@cli.default` も、同じに確かめる（`plugins/go-cli/docs/plugin-go-cli.md`「補う値と制約」）。

## 診断

`read` の応答の `errors` で返す（`plugins/language/docs/plugin-protocol.md`「read」）。位置は、ケースの説明に書いた宣言の FQN。warning は、返さない。

この見出しの診断の、ID と条件と重さの持ち主は、`main/spec/diagnostics/http.hozo` の分類 `hozo.diagnostics.Http` のケース。

- **どの診断も、書いたものの整合の検査**: デコレータが言ったことと、model と op の宣言が食い違っていれば、error にする。出し方を、型に合わせて変える言語のトランスパイラは、ない（`plugins/language/docs/requirements.md`「出力を推論しない」）。
- **HTTP-* は、`go-http` の診断から移したもの。** どの GOHTTP-n が、どの HTTP-n になったかの表は `plugins/go-http/docs/plugin-go-http.md`「診断」の「欠番」。
- 仕様が、検査の前提を欠くとき（要求に `spec` がない）は、診断にせず、異常終了する（`Crashed`。`plugins/language/docs/plugin-protocol.md`「起動」）。

この節の細部は、決定 HTTP_ADR11 が決めた。
