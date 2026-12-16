# go-sqlite プラグイン

## この文書が決めること

トランスパイラ `go-sqlite`（プラグインは `plugins/go-sqlite/`）の、診断の補足（「診断」）。`go-sqlite` は、`db` の語彙の付いた状態を、SQLite の表と、その上の読み書きにし、Go の基底 `go`（`plugins/go/spec/go.hozo`）に相乗りする。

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
- **断る要求は、このトランスパイラが、出すときに要るもの**（語彙のプラグイン `db` に移さなかったもの）:

  | 要るわけ | 要求 |
  |---|---|
  | しまい方。語彙のプラグイン `db` は、しまい方を確かめない（`plugins/db/docs/plugin-db.md`「しまい方」） | GOSQL_REQ13（表の model のフィールドの型は、union を、中に持たない）、GOSQL_REQ16（しまい方のデコレータは、ちょうど一つ）、GOSQL_REQ17（しまい方は、フィールドの型に合う）、GOSQL_REQ18（`@db.latest` の列のしまい方は、新しい順に並べられるもの）、GOSQL_REQ21（表の model のフィールドの型は、リテラルの型のフィールドを持つ model を、中に持たない） |
  | 出力の形と設定 | GOSQL_REQ14（go-sqlite の公開の名前は、ほかの名前と当たらない）、GOSQL_REQ15（設定は、キーを持たない） |
  | このトランスパイラが出せないもの | GOSQL_REQ19（`@db.transaction` の付いた op を持つ名前空間は、表の状態を持つ）、GOSQL_REQ20（効果の `throws` は、`@db.conflict` が名指しした例外だけ） |

- **warning は一つ**: GOSQL_REQ22（go-sqlite を並べた単位の名前空間は、表の状態を持つ）。応答の `warnings` で、コードを付けて返す（表示は `warning[GOSQL_REQ22]: …`。`plugins/language/docs/plugin-protocol.md`「emit」）。`db` のデコレータを付けていない `read` と効果には、warning を出さない（`plugins/go-sqlite/spec/go-sqlite.hozo` の `Requirement.GOSQL_REQ4`（状態ごとの型））。
- 基底のオプション `module` がないことは、基底が報告する（GO_REQ22。`plugins/go/docs/plugin-go.md`「診断」）。このトランスパイラは、型のパッケージの import パスを求められないので、ファイルを返さず、GO_REQ22 も重ねて返さない。上の診断は、そのときも返す。
- `@db.table` は、どの保存先かを言わない。同じ `@db.table` の状態を別の保存先にするのは、別のトランスパイラを並べた別の単位（か、人が書く実装）。`@db.key` / `@db.unique` / `@db.ref` の意味（重なれば失敗する、など）は、このトランスパイラの出力にしかなく、ほかの実装が同じ振る舞いをすることは、仕様からは言えない。`@db.transaction` の約束（`plugins/db/spec/db.hozo` の `Storage.DB_REQ10`（すべて起きるか、どれも起きない））は、語彙を出すトランスパイラが満たすもので、人が書く実装が同じ振る舞いをすることは、仕様からは言えない。

この節の細部は、決定 DB_ADR17、GOSQL_ADR21 が決めた。

