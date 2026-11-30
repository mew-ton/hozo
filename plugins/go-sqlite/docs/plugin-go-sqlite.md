# go-sqlite プラグイン

## この文書が決めること

トランスパイラ `go-sqlite`（プラグインは `plugins/go-sqlite/`）の、診断の補足（「診断」）。`go-sqlite` は、`db` の語彙の付いた状態を、SQLite の表と、その上の読み書きにし、Go の基底 `go`（`plugins/go/spec/go.hozo`）に相乗りする。

ほかのことの持ち主（決定 DB_ADR21）:

- 生成する Go のコード（表を作る SQL、状態の単位の実装、継ぎ目の実装、補助）と、しまい方の決まり: `plugins/go-sqlite/spec/go-sqlite.hozo` の要求 `hozo.gosqlite.Requirement`。
- 保存先によらない約束（`read` と効果が、表に何をするか。条件に合う行、トランザクション）: `plugins/db/spec/db.hozo` の分類 `db.contracts.Storage`。go-sqlite の単体テストが、これも満たす。
- `db` の語彙の、言語にも保存先にも依らない決まりと、その検査（DB-*）: `plugins/db/docs/plugin-db.md`。
- マニフェスト: `plugins/go-sqlite/hozo-plugin.toml`。
- 診断（GOSQL-*）の ID と条件と重さ: `main/spec/diagnostics/go-sqlite.hozo`（「診断」）。

## 診断

`emit` の応答の `errors` で返す。検査だけの実行（`hozoc build --no-emit`）も、同じ応答の診断を使う（`plugins/language/docs/plugin-protocol.md`「起動」「emit」）。

この見出しの診断の、ID と条件と重さの持ち主は、`main/spec/diagnostics/go-sqlite.hozo` の分類 `hozo.diagnostics.GoSqlite` のケース。

- **`go-sqlite` は、`db` の語彙の検査（DB-*。`plugins/db/docs/plugin-db.md`「診断」）を通っていない仕様を受け取ったら、診断にせず、異常終了する**（`Crashed`。`plugins/language/docs/plugin-protocol.md`「起動」）。hozoc からは、起きない: 語彙のプラグイン `db` が error を返せば、`emit` は頼まれず、入っていなければ CFG-25（`plugins/go-sqlite/hozo-plugin.toml`）。見るのは、N の検査だけ（ほかの名前空間の DB-* は、見ない）。
- **残した診断は、このトランスパイラが、出すときに要るもの**: しまい方（GOSQL-3、GOSQL-16、GOSQL-17、GOSQL-27、GOSQL-34。語彙のプラグイン `db` は、しまい方を確かめない: `plugins/db/docs/plugin-db.md`「しまい方」）、出力の形と設定（GOSQL-4、GOSQL-6）、このトランスパイラが出せないもの（GOSQL-29: 継ぎ目の実装を置くファイルがない。GOSQL-33: 投げるコードを出せない例外）。
- GOSQL-3 か GOSQL-34 を返したフィールドに、GOSQL-17 は、重ねて出さない。GOSQL-3 を返したフィールドに、GOSQL-34 は、重ねて出さない。
- warning（コードは `PLUGIN`）は一つ: 表の状態が一つもない（GOSQL-29 のときは出さない）。`db` のデコレータを付けていない `read` と効果には、warning を出さない（`plugins/go-sqlite/spec/go-sqlite.hozo` の `Requirement.GOSQL_REQ4`（状態ごとの型））。
- 基底のオプション `module` がないことは、基底が報告する（GO-8。`plugins/go/docs/plugin-go.md`「診断」）。このトランスパイラは、型のパッケージの import パスを求められないので、ファイルも診断も返さない。
- `@db.table` は、どの保存先かを言わない。同じ `@db.table` の状態を別の保存先にするのは、別のトランスパイラを並べた別の単位（か、人が書く実装）。`@db.key` / `@db.unique` / `@db.ref` の意味（重なれば失敗する、など）は、このトランスパイラの出力にしかなく、ほかの実装が同じ振る舞いをすることは、仕様からは言えない。`@db.transaction` の約束（`plugins/db/spec/db.hozo` の `Storage.Atomic`）は、語彙を出すトランスパイラが満たすもので、人が書く実装が同じ振る舞いをすることは、仕様からは言えない。

この節の細部は、決定 GO_ADR34、DB_ADR17、HTTP_ADR11 が決めた。

### 欠番

番号は別の意味に使い回さない（欠番は、`main/spec/diagnostics/` のケースの `@retired`）。

- **言語にも、保存先にも依らない 19 個は、語彙のプラグイン `db` の診断に移した**（`plugins/db/docs/plugin-db.md`「診断」。決定 LANG_ADR57）。規則は、同じ。メッセージも同じで、変えたのは、型の書き方（言語の綴り）と、DB-19 の「引数を持つ」の言い方だけ。

  | 欠番 | 移した先 | 欠番 | 移した先 | 欠番 | 移した先 | 欠番 | 移した先 |
  |---|---|---|---|---|---|---|---|
  | GOSQL-1 | DB-1 | GOSQL-2 | DB-2 | GOSQL-7 | DB-3 | GOSQL-8 | DB-4 |
  | GOSQL-9 | DB-5 | GOSQL-10 | DB-6 | GOSQL-11 | DB-7 | GOSQL-12 | DB-8 |
  | GOSQL-13 | DB-9 | GOSQL-15 | DB-10 | GOSQL-20 | DB-11 | GOSQL-22 | DB-12 |
  | GOSQL-24 | DB-13 | GOSQL-25 | DB-14 | GOSQL-26 | DB-15 | GOSQL-28 | DB-16 |
  | GOSQL-30 | DB-17 | GOSQL-31 | DB-18 | GOSQL-32 | DB-19 |  |  |

- そのほかの欠番:

| 欠番 | 規則だったもの | なくなった理由 |
|---|---|---|
| GOSQL-5 | 状態の単位のメソッドの名前が、このファイルの型のフィールド `db` と当たる（op `db`） | 起きない: メソッドの名前は先頭を大文字にしたもの（`Db`。`plugins/go/spec/go.hozo` の `Requirement.Names`）で、フィールド `db` とは別の名前 |
| GOSQL-14 | op が、`db` の op のデコレータ（`@db.reads`、`@db.effects`）の言う以外のものを読み書きする | op の中身を言うデコレータを、なくした（op は、`read` と効果を呼ぶ配線） |
| GOSQL-18、GOSQL-19 | `@db.nullable` と、フィールドの型（省略可能かどうか）の食い違い | `@db.nullable` をなくした（値がなくてよいかは、フィールドの型の `?`） |
| GOSQL-21 | `read` のデコレータの表が、`read` の読む状態でない | デコレータは、表を引数に取らない（表は、`reads` の状態） |
| GOSQL-23 | `@db.reads` に、`read` を二つ以上並べている（決まるまでの間だけの規則） | `@db.reads` をなくした |
