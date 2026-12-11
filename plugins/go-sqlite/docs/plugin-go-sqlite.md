# go-sqlite プラグイン

## この文書が決めること

トランスパイラ `go-sqlite`（プラグインは `plugins/go-sqlite/`）の、診断の補足（「診断」）と、前の診断の ID との対応（「前の ID」）。`go-sqlite` は、`db` の語彙の付いた状態を、SQLite の表と、その上の読み書きにし、Go の基底 `go`（`plugins/go/spec/go.hozo`）に相乗りする。

ほかのことの持ち主（決定 DB_ADR21）:

- 生成する Go のコード（表を作る SQL、状態の単位の実装、継ぎ目の実装、補助）と、しまい方の決まり: `plugins/go-sqlite/spec/go-sqlite.hozo` の要求 `hozo.gosqlite.Requirement`。
- 保存先によらない約束（`read` と効果が、表に何をするか。条件に合う行、トランザクション）: `plugins/db/spec/db.hozo` の分類 `db.contracts.Storage`。go-sqlite の単体テストが、これも満たす。
- `db` の語彙の、言語にも保存先にも依らない決まりと、その検査（DB_REQ*）: `plugins/db/docs/plugin-db.md`。
- マニフェスト: `plugins/go-sqlite/hozo-plugin.toml`。
- 仕様を断る決まりと、warning で知らせる決まり（エラーコードと、条件と、重さ）: 「診断」が指す。

## 診断

`emit` の応答の `errors`（重さが warning のものは、`warnings`）で返す。検査だけの実行（`hozoc build --no-emit`）も、同じ応答の診断を使う（`plugins/language/docs/plugin-protocol.md`「起動」「emit」）。

この見出しの診断の、エラーコードと条件と重さの持ち主は、`plugins/go-sqlite/spec/go-sqlite.hozo` の、断る要求のケース（`Requirement.GOSQL_REQ13`〜`GOSQL_REQ21`）、warning で知らせる要求のケース（`GOSQL_REQ22`）と、それを指す例外（書き方は `plugins/language/docs/requirements.md`「誤りは、要求に反した例外」）。エラーコードは、要求のケースの名前。同じフィールドに、どの診断を重ねて出さないかも、要求の説明が言う。

- **`go-sqlite` は、`db` の語彙の検査（DB_REQ*。`plugins/db/docs/plugin-db.md`「診断」）を通っていない仕様を受け取ったら、診断にせず、異常終了する**（`Crashed`。`plugins/language/docs/plugin-protocol.md`「起動」）。hozoc からは、起きない: 語彙のプラグイン `db` が error を返せば、`emit` は頼まれず、入っていなければ CFG_REQ18（`plugins/go-sqlite/hozo-plugin.toml`）。見るのは、N の検査だけ（ほかの名前空間の DB_REQ* は、見ない）。
- **断る要求は、このトランスパイラが、出すときに要るもの**（語彙のプラグイン `db` に移さなかったもの。「前の ID」）:

  | 要るわけ | 要求 |
  |---|---|
  | しまい方。語彙のプラグイン `db` は、しまい方を確かめない（`plugins/db/docs/plugin-db.md`「しまい方」） | GOSQL_REQ13（表の model のフィールドの型は、union を、中に持たない）、GOSQL_REQ16（しまい方のデコレータは、ちょうど一つ）、GOSQL_REQ17（しまい方は、フィールドの型に合う）、GOSQL_REQ18（`@db.latest` の列のしまい方は、新しい順に並べられるもの）、GOSQL_REQ21（表の model のフィールドの型は、リテラルの型のフィールドを持つ model を、中に持たない） |
  | 出力の形と設定 | GOSQL_REQ14（go-sqlite の公開の名前は、ほかの名前と当たらない）、GOSQL_REQ15（設定は、キーを持たない） |
  | このトランスパイラが出せないもの | GOSQL_REQ19（`@db.transaction` の付いた op を持つ名前空間は、表の状態を持つ）、GOSQL_REQ20（効果の `throws` は、`@db.conflict` が名指しした例外だけ） |

- **warning は一つ**: GOSQL_REQ22（go-sqlite を並べた単位の名前空間は、表の状態を持つ）。応答の `warnings` で、コードを付けて返す（表示は `warning[GOSQL_REQ22]: …`。`plugins/language/docs/plugin-protocol.md`「emit」）。`db` のデコレータを付けていない `read` と効果には、warning を出さない（`plugins/go-sqlite/spec/go-sqlite.hozo` の `Requirement.GOSQL_REQ4`（状態ごとの型））。
- 基底のオプション `module` がないことは、基底が報告する（GO_REQ22。`plugins/go/docs/plugin-go.md`「診断」）。このトランスパイラは、型のパッケージの import パスを求められないので、ファイルを返さず、GO_REQ22 も重ねて返さない。上の診断は、そのときも返す。
- `@db.table` は、どの保存先かを言わない。同じ `@db.table` の状態を別の保存先にするのは、別のトランスパイラを並べた別の単位（か、人が書く実装）。`@db.key` / `@db.unique` / `@db.ref` の意味（重なれば失敗する、など）は、このトランスパイラの出力にしかなく、ほかの実装が同じ振る舞いをすることは、仕様からは言えない。`@db.transaction` の約束（`plugins/db/spec/db.hozo` の `Storage.DB_REQ10`（すべて起きるか、どれも起きない））は、語彙を出すトランスパイラが満たすもので、人が書く実装が同じ振る舞いをすることは、仕様からは言えない。

この節の細部は、決定 GO_ADR34、DB_ADR17、GOSQL_ADR21 が決めた。

### 前の ID

エラーコードは、前は、診断の ID（`GOSQL-3` の形）だった。前の ID は、コミットの記録や、認めた決定の本文に出てくる。

| 前の ID | 今 |
|---|---|
| GOSQL-1、GOSQL-2 | なくなった。語彙のプラグイン `db` の診断に移した（下の表） |
| GOSQL-3 | `GOSQL_REQ13` |
| GOSQL-4 | `GOSQL_REQ14` |
| GOSQL-5 | なくなった。「状態の単位のメソッドの名前が、`db.go` の型のフィールド `db` と当たる（op `db`）」という規則で、起きない: メソッドの名前は先頭を大文字にしたもの（`Db`。`plugins/go/spec/go.hozo` の `Requirement.GO_REQ3`）で、フィールド `db` とは別の名前 |
| GOSQL-6 | `GOSQL_REQ15` |
| GOSQL-7〜GOSQL-13 | なくなった。語彙のプラグイン `db` の診断に移した（下の表） |
| GOSQL-14 | なくなった。「op が、`db` の op のデコレータ（`@db.reads`、`@db.effects`）の言う以外のものを読み書きする」という規則で、op の中身を言うデコレータを、なくした（op は、`read` と効果を呼ぶ配線。決定 DB_ADR9〜DB_ADR12） |
| GOSQL-15 | なくなった。語彙のプラグイン `db` の診断に移した（下の表） |
| GOSQL-16 | `GOSQL_REQ16` |
| GOSQL-17 | `GOSQL_REQ17` |
| GOSQL-18、GOSQL-19 | なくなった。「`@db.nullable` と、フィールドの型（省略可能かどうか）が食い違う」という規則で、`@db.nullable` をなくした（値がなくてよいかは、フィールドの型の `?`） |
| GOSQL-20 | なくなった。語彙のプラグイン `db` の診断に移した（下の表） |
| GOSQL-21 | なくなった。「`read` のデコレータの表が、`read` の読む状態でない」という規則で、デコレータは、表を引数に取らなくなった（表は、`reads` の状態） |
| GOSQL-22 | なくなった。語彙のプラグイン `db` の診断に移した（下の表） |
| GOSQL-23 | なくなった。「`@db.reads` に、`read` を二つ以上並べている」という規則（決まるまでの間だけのもの）で、`@db.reads` をなくした |
| GOSQL-24〜GOSQL-26 | なくなった。語彙のプラグイン `db` の診断に移した（下の表） |
| GOSQL-27 | `GOSQL_REQ18` |
| GOSQL-28 | なくなった。語彙のプラグイン `db` の診断に移した（下の表） |
| GOSQL-29 | `GOSQL_REQ19` |
| GOSQL-30〜GOSQL-32 | なくなった。語彙のプラグイン `db` の診断に移した（下の表） |
| GOSQL-33 | `GOSQL_REQ20` |
| GOSQL-34 | `GOSQL_REQ21` |
| （ID なし。表の状態が一つもないことの warning） | `GOSQL_REQ22` |

要求の分類 `hozo.gosqlite.Requirement` の、形と振る舞いのケースの名前も、前は、中身を言う名前だった:

| 前の名前 | 今 |
|---|---|
| `Requirement.Output` | `GOSQL_REQ1` |
| `Requirement.Tables` | `GOSQL_REQ2` |
| `Requirement.Storing` | `GOSQL_REQ3` |
| `Requirement.StateTypes` | `GOSQL_REQ4` |
| `Requirement.Reads` | `GOSQL_REQ5` |
| `Requirement.Effects` | `GOSQL_REQ6` |
| `Requirement.Conditions` | `GOSQL_REQ7` |
| `Requirement.Transaction` | `GOSQL_REQ8` |
| `Requirement.Helpers` | `GOSQL_REQ9` |
| `Requirement.Comments` | `GOSQL_REQ10` |
| `Requirement.ForeignKeysOn` | `GOSQL_REQ11` |
| `Requirement.NestedRollback` | `GOSQL_REQ12` |

**語彙のプラグイン `db` の診断に移した 19 個**（`plugins/db/docs/plugin-db.md`「診断」。決定 LANG_ADR57）: `db` の語彙の、デコレータと宣言の整合の検査で、言語にも、保存先にも依らない。規則は、同じ。メッセージも同じで、変えたのは、型の書き方（言語の綴り）と、DB_REQ29 の「引数を持つ」の言い方だけ。

| 前の ID | 移した先 | 前の ID | 移した先 | 前の ID | 移した先 | 前の ID | 移した先 |
|---|---|---|---|---|---|---|---|
| GOSQL-1 | DB_REQ11 | GOSQL-2 | DB_REQ12 | GOSQL-7 | DB_REQ13 | GOSQL-8 | DB_REQ14 |
| GOSQL-9 | DB_REQ15 | GOSQL-10 | DB_REQ16 | GOSQL-11 | DB_REQ17 | GOSQL-12 | DB_REQ18 |
| GOSQL-13 | DB_REQ19 | GOSQL-15 | DB_REQ20 | GOSQL-20 | DB_REQ21 | GOSQL-22 | DB_REQ22 |
| GOSQL-24 | DB_REQ23 | GOSQL-25 | DB_REQ24 | GOSQL-26 | DB_REQ25 | GOSQL-28 | DB_REQ26 |
| GOSQL-30 | DB_REQ27 | GOSQL-31 | DB_REQ28 | GOSQL-32 | DB_REQ29 |  |  |
