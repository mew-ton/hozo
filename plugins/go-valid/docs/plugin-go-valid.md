# go-valid プラグイン

## この文書が決めること

トランスパイラ `go-valid`（プラグインは `plugins/go-valid/`）について、`Validate` を呼ぶ相乗りが守ること（「ほかの相乗りとの約束」）と、診断の補足（「診断」）。`go-valid` は、`valid` の語彙の制約を確かめる Go の関数を出し、Go の基底 `go`（`plugins/go/spec/go.hozo`）に相乗りする。

ほかのことの持ち主（決定 VALID_ADR5）:

- 生成する Go のコード（どの型が `Validate` を持つか、`validate.go` の形、制約の条件の Go の式、違反の形）: `plugins/go-valid/spec/go-valid.hozo` の要求 `hozo.govalid.Requirement`。
- 制約が、どの値を通すかと、どの型の値を、どの順に確かめ、違反をどう返すか（言語に依らない約束）: `plugins/valid/spec/valid.hozo` の分類 `valid.contracts.Constraint` と `valid.contracts.Check`。go-valid の単体テストが、これも満たす。
- 制約を何に付けられるかと、その検査（VALID_REQ*）: `plugins/valid/docs/plugin-valid.md`。
- マニフェスト: `plugins/go-valid/hozo-plugin.toml`。
- 仕様を断る決まり（エラーコードと、条件と、重さ）: 「診断」が指す。

## ほかの相乗りとの約束

- `Validate` を呼ぶ相乗りは、`requires` に `go-valid` を書く。**呼ぶコードの形を、相手の型が `Validate` を持つかどうかで変えない**（`plugins/language/docs/requirements.md`「出力を推論しない」）: どの入力にも同じ補助の呼び出しを出し、補助が、実行時に、値が `Validate() error` を持つかを見る（`plugins/go-http/spec/go-http.hozo` の `Requirement.GOHTTP_REQ3`、`plugins/go-cli/spec/go-cli.hozo` の `Requirement.GOCLI_REQ2`）。自分の単位は `go-valid` を並べている（CFG_REQ12）ので、N の、`Validate` を持つ型のメソッドは必ずある。
- どの型が `Validate` を持つか（`govalid.HasValidate(program, <型の FQN>)`。`plugins/language/docs/plugin-protocol.md`「相乗りが基底の形を知る方法」）を相乗りが使うのは、書いたものの整合の検査だけ: **別の名前空間 M の型**が `Validate` を持つのに、M の型の置き場の単位が `go-valid` を並べていなければ、その値は、確かめられないまま通る。呼ぶ側が自分の診断にする（`go-http` の GOHTTP_REQ12、`go-cli` の GOCLI_REQ14）。確かめ方は、`go-valid` と同じ `govalid.Unlisted(view, <名前空間>)`。
- 違反を自分の語彙の形にするのは、呼ぶ側（`plugins/http/spec/http.hozo` の `Wire.HTTP_REQ6`（op を呼ぶ前の失敗））。

## 診断

`emit` の応答の `errors` で返す。検査だけの実行（`hozoc build --no-emit`）も、同じ応答の診断を使う（`plugins/language/docs/plugin-protocol.md`「起動」「emit」）。

この見出しの診断の、エラーコードと条件と重さの持ち主は、`plugins/go-valid/spec/go-valid.hozo` の、断る要求のケース（`Requirement.GOVALID_REQ7`〜`GOVALID_REQ11`）と、それを指す例外（書き方は `plugins/language/docs/requirements.md`「誤りは、要求に反した例外」）。エラーコードは、要求のケースの名前。

- **`go-valid` は、VALID_REQ* の検査を通っていない仕様を受け取ったら、診断にせず、異常終了する**（`Crashed`。`plugins/language/docs/plugin-protocol.md`「起動」）。hozoc からは、起きない: 語彙のプラグイン `valid` が error を返せば、`emit` は頼まれず、入っていなければ CFG_REQ18（`plugins/go-valid/hozo-plugin.toml`）。
- 基底のオプション `module` がないとき（同じ単位の基底が GO_REQ22 を返し、何も書き出されない。`plugins/go/docs/plugin-go.md`「診断」）は、ファイルを返さず、GO_REQ22 も重ねて返さない。置き場を求められないので、GOVALID_REQ7 は確かめない。ほかの診断は、そのときも返す。
- 生成器の不具合（`View` が欠けている、生成したコードを `go/format` で整形できない）は、診断にせず、異常終了する（`Crashed`。`plugins/language/docs/plugin-protocol.md`「起動」）。

この節の細部は、決定 VALID_ADR4、GOVALID_ADR6 が決めた。

### 前の ID

エラーコードは、前は、診断の ID（`GOVALID-3` の形）だった。前の ID は、コミットの記録や、認めた決定の本文に出てくる。

| 前の ID | 今 |
|---|---|
| GOVALID-1 | なくなった。制約の使い方の誤りで、言語に依らないので、語彙のプラグイン `valid` の診断（`plugins/valid/docs/plugin-valid.md`「診断」の VALID_REQ3〜VALID_REQ6）に、四つに分けて移した（下の表） |
| GOVALID-2 | なくなった。「フィールドの既定値が、その型かフィールドの制約に合わない」という規則で、フィールドの既定値を言語からなくしたので、確かめるものがない（決定 MAIN_ADR317）。値を入れるデコレータ（`@http.default`、`@cli.default`）の値は、それを読む相乗りが、生成するときに制約で確かめる（`plugins/http/docs/plugin-http.md`「補う値と制約」）。 |
| GOVALID-3 | `GOVALID_REQ7` |
| GOVALID-4 | `GOVALID_REQ8` |
| GOVALID-5 | `GOVALID_REQ9` |
| GOVALID-6 | `GOVALID_REQ10` |
| GOVALID-7 | `GOVALID_REQ11` |

要求の分類 `hozo.govalid.Requirement` の、形と振る舞いのケースの名前も、前は、中身を言う名前だった:

| 前の名前 | 今 |
|---|---|
| `Requirement.HasValidate` | `GOVALID_REQ1` |
| `Requirement.Output` | `GOVALID_REQ2` |
| `Requirement.Scalars` | `GOVALID_REQ3` |
| `Requirement.Models` | `GOVALID_REQ4` |
| `Requirement.Conditions` | `GOVALID_REQ5` |
| `Requirement.Violations` | `GOVALID_REQ6` |

GOVALID-1 を分けた先:

| GOVALID-1 の条件 | 移した先 |
|---|---|
| 制約が元の型に合わない。配列のフィールドに `length` のほかの制約が付いている。インデックスの model を型に持つフィールドに制約が付いている | VALID_REQ3 |
| 元の型が `int` の `min` / `max` の `value` が整数でない。`length` に `min` も `max` もない | VALID_REQ4 |
| `pattern` が RE2 でない | VALID_REQ5 |
| `format` の名前を知らない | VALID_REQ6 |
