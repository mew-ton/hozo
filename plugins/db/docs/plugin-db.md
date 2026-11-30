# db の語彙のプラグイン

## この文書が決めること

語彙のプラグイン `db`（`plugins/language/docs/plugin-protocol.md`「語彙のプラグイン」。プラグインは `plugins/db/`）が持つ、`db` の語彙の、**言語にも、保存先の製品にも依らない決まり**: どの状態が表で、どのフィールドが列か（「対象」「表」「キーと参照」）、`read` と効果のデコレータが、宣言の何と合っていなければならないか（「read」「効果」「列と引数の型」）、診断の補足と、前の ID との対応（「診断」）。決まりを読み解くコードは、Go のライブラリ `plugins/db/dbvocab`（`plugins/db/docs/packages.md`「`plugins/db/dbvocab`（外へ出す）」）で、このプラグインと、`db` の語彙を SQLite と Go に出す `go-sqlite` が、同じものを使う。

ほかのことの持ち主（決定 DB_ADR21）:

- 保存の上の約束（`read` と効果が、表に何をするか。条件に合う行、トランザクション。言語にも保存先にも依らない約束）: `plugins/db/spec/db.hozo` の分類 `db.contracts.Storage`。
- マニフェスト: `plugins/db/hozo-plugin.toml`。
- 語彙の宣言（デコレータの一覧と、その意味）: `plugins/db/spec/db.hozo`。
- 語彙を使う仕様が守る、使い方の決まり（反した仕様を断る。エラーコードと、条件と、重さ）: `plugins/db/spec/requirements.hozo` の要求 `hozo.db.Requirement` と、それを指す例外。この文書の、それぞれの見出しと「診断」が指す。
- ある保存先と言語への出し方（列の型、SQL、メソッドの形）: そのトランスパイラ（SQLite と Go は `plugins/go-sqlite/spec/go-sqlite.hozo`）。

## 対象

仕様の、すべての名前空間（出力の単位がない名前空間も、含む。決定 HTTP_ADR5）を、一つずつ見る。以下、見ている名前空間を N とする。

- **表の状態**は、N に宣言した、`@db.table` の付いた状態。
- **`read` と効果**は、N に宣言したもののうち、`db` のデコレータの付いたもの。`read` の `reads` の状態も、効果の宛先の状態も、N の状態（`main/docs/check.md`「read の宛先」「効果の宛先」）。付いていない `read` と効果は、見ない（中身は、人が書く）。
- **`@db.transaction`**（op に付ける）は、このプラグインは、確かめない: op の中身を決めないデコレータで、書いたものどうしの整合が、ない。どこまでがトランザクションに入るかは、語彙を出すトランスパイラが決める（`plugins/go-sqlite/spec/go-sqlite.hozo` の `Requirement.GOSQL_REQ8`）。
- **しまい方のデコレータ**（`@db.text` など）は、このプラグインは、確かめない（「しまい方」）。
- 表の model でない model のフィールドに付いた `@db.key`、`@db.unique`、`@db.ref` は、読まない（確かめない）。
- `db` のデコレータを、付けられない宣言に付けたとき（`@db.find` を op に、など）は、hozoc が先に DEC-1 を返す（`main/docs/check.md`「デコレータ」）。

この節の細部は、決定 DB_ADR18 が決めた。

## 表

- 表の状態ごとに、表一つ。**表の model** M は、状態の要素の型（`State.element`。`@db.table state orders: list<type.Order>;` なら `type.Order`）で、列は、M のフィールド（フィールドごとに列一つ。名前は、フィールドの名前）。要素の型が、フィールドを持つ model でない仕様は、`Requirement.DB_REQ11`（`@db.table` の付いた状態の要素の型は、フィールドを持つ model）が断る。
- 表の状態の形は `list` だけ: ほかの形の状態に `@db.table` を付けた仕様は、`Requirement.DB_REQ12`（`@db.table` の付いた状態の形は、`list`）が断る。
- 列が、値を持たなくてよいかは、フィールドの型の `?`（`plugins/db/spec/db.hozo`「表と、しまい方」）。

この節の細部は、決定 GOHTTP_ADR10 が決めた。

## しまい方

**このプラグインは、しまい方のデコレータ（`@db.text` / `@db.int` / `@db.float` / `@db.bool` / `@db.datetime` / `@db.date` / `@db.time` / `@db.json`。意味の持ち主は `plugins/db/spec/db.hozo`「表と、しまい方」）を、読まない。** 表の model のフィールドが、しまい方を持つか、それが型に合うかは、その表を、保存先に出すトランスパイラが確かめる（`plugins/go-sqlite/spec/go-sqlite.hozo` の `Requirement.GOSQL_REQ3` の GOSQL_REQ13、GOSQL_REQ16、GOSQL_REQ17、GOSQL_REQ18）。

- 理由: しまい方は、列を、保存先に、どうしまうかで、表を出すときに、要る。設計だけの段階の仕様（出力の単位がない名前空間）は、表、キー、参照、引き方までを言い、しまい方を、まだ言わない（サンプル `tests/samples/order-app` の `domain/`）。このプラグインが、しまい方を求めると、その段階の仕様が、通らない。
- 線の引き方: このプラグインが、単位に依らず求めるのは、論理の決まり（表、キー、参照、`read` と効果の条件）。物理の決まり（列へのしまい方）は、保存先を出すトランスパイラが求める（決定 DB_ADR15）。

## キーと参照

- `@db.key` は、行を一つに決める列（の組）。`@db.unique` は、その列だけで行が一つに決まる列（意味の持ち主は `plugins/db/spec/db.hozo`「表と、しまい方」）。
- **`@db.ref(M2)` の指す先**は、要素の型が M2 の表の状態が N に**ちょうど一つ**あり、M2 が `@db.key` をちょうど一つ持つとき、その表の、その列。指す先が、一つに決まらない仕様は、`Requirement.DB_REQ21`（`@db.ref` の指す先は、一つに決まる）が断る。

## read

`@db.find` か `@db.list` を付けた `read` は、宣言の全体が、引くものを言う。以下、宣言の `reads` の状態を T、その表の model を M とする。

**宣言から読むもの**（デコレータは、これをもう一度言わない。`plugins/db/spec/db.hozo`「read と効果」）:

| 宣言の部分 | 読むこと | 合わない仕様を断る要求（`plugins/db/spec/requirements.hozo`） |
|---|---|---|
| `reads T` | 表。T は、N の表の状態 | `Requirement.DB_REQ13`（`reads` の状態と、効果の宛先の状態は、N の表の状態） |
| 引数（`Read.params`） | **条件**。引数ごとに、その名前の列が、引数の値と同じ。引数の名前は、M のフィールドの名前で、型は、その列に合う（「列と引数の型」） | 名前は `Requirement.DB_REQ14`（列を名指しするものは、表の model のフィールドの名前）、型は `Requirement.DB_REQ15`（`read` と効果の引数は、デコレータの言うものに合う） |
| 結果の型（`Read.returns`） | 引くもの。`@db.find` なら `M?`、`@db.list` なら `M[]` | `Requirement.DB_REQ16`（`read` の結果の型は、デコレータの言うもの） |

**デコレータの決まり**:

| デコレータ | 決まり |
|---|---|
| `@db.find`、`@db.list` | `Requirement.DB_REQ22`（一つの `read` に、`@db.find` と `@db.list` の両方は、付けない）。`Requirement.DB_REQ19`（`@db.find` の `read` は、一行に決まる） |
| `@db.where("c", v)`（何度でも）、`@db.latest("c")` | `Requirement.DB_REQ23`（`@db.where` と `@db.latest` は、`@db.find` か `@db.list` の付いた `read` にだけ付ける）。c は、`Requirement.DB_REQ14`（列を名指しするものは、表の model のフィールドの名前）。v は、`Requirement.DB_REQ25`（`@db.where` のリテラルは、列の型に渡せる）。`@db.latest` の c のしまい方が、新しい順に並べられるものかは、トランスパイラが確かめる（`plugins/go-sqlite/spec/go-sqlite.hozo` の `Requirement.GOSQL_REQ5` の GOSQL_REQ18） |

- **条件**は、引数（宣言の順）の後ろに、`@db.where`（書いた順）を並べたもの。`Requirement.DB_REQ24`（一つの `read` の条件は、一つの列を、一度だけ名指しする）。
- **一行に決まる**とは、条件に合う行が、高々一つであること。どういう条件なら、一行に決まるか（`@db.key` のすべて、`@db.unique` の列、`@db.latest`）の持ち主は、`Requirement.DB_REQ19`。
- 列は引数の名前なので、仕様の予約語（`main/docs/grammar.md`「予約語」）と同じ名前のフィールドの列は、引数の条件にできない（フィールドの名前には予約語を書けるが、引数の名前には書けない）。その列で引くなら、フィールドの名前を変えるか、その `read` を人が書く。`@db.where` と `@db.latest` の `column` は文字列なので、名指しできる。`@db.delete` の効果の引数も同じ。

## 効果

`@db.insert` / `@db.update` / `@db.delete` を付けた効果は、宣言の全体が、表にすることを言う。表 T は、効果の宛先の状態で、M は、その表の model。

| デコレータ | 効果の宛先 | 引数 |
|---|---|---|
| `@db.insert` | `T.post` | M の行一つ（引数は一つで、型は M そのものか、M を分類のケースで絞り込んだ型 `M on C.K`: 行の引数。`main/docs/check.md`「行の遷移」の「行と、行の分類」） |
| `@db.update` | `T.put` | M の行一つ（同じ） |
| `@db.delete` | `T.delete` | **条件**: 引数ごとに、その名前の列が、引数の値と同じ（「read」と同じ読み方。型は「列と引数の型」） |

使い方の決まりは、次の要求（`plugins/db/spec/requirements.hozo`）。条件の持ち主は、要求の説明で、反した仕様は、その要求が断る:

| 何の決まりか | 要求 |
|---|---|
| 宛先 | `Requirement.DB_REQ13`（`reads` の状態と、効果の宛先の状態は、N の表の状態）、`Requirement.DB_REQ17`（効果のデコレータは、効果の宛先に合う） |
| デコレータの数 | `Requirement.DB_REQ18`（一つの効果が持つ `@db.insert`、`@db.update`、`@db.delete` は、高々一つ） |
| 引数 | `Requirement.DB_REQ15`（`read` と効果の引数は、デコレータの言うものに合う）、`Requirement.DB_REQ14`（列を名指しするものは、表の model のフィールドの名前）、`Requirement.DB_REQ26`（`@db.delete` の効果は、引数を一つ以上持つ） |
| `@db.update` | `Requirement.DB_REQ20`（`@db.update` の表の model は、`@db.key` を一つ以上と、キーでない列を一つ以上持つ）、`Requirement.DB_REQ27`（`@db.update` を付けた効果の、行の遷移の後のケースは、行の引数の型が言う、前のケースの並びにある） |
| `@db.conflict(E)`（`@db.insert` か `@db.update` と一緒に付ける。`plugins/db/spec/db.hozo`「read と効果」） | `Requirement.DB_REQ28`（`@db.conflict` は、`@db.insert` か `@db.update` を持つ効果にだけ付ける）、`Requirement.DB_REQ29`（`@db.conflict` の例外は、その効果の `throws` にあり、引数を持たない） |

- **未決: 引数のない `@db.delete`**。「引数がなければ、すべての行」は、`@db.list` では決めたが、消す方では決めていない（書き忘れた引数が、表を空にする）。決まるまで、`Requirement.DB_REQ26` が断る。
- **`@db.delete` は、行の遷移を持つ効果に、付けられない**: 行の遷移を持つ効果は、行を引数に取る（STATE-7）。`@db.delete` の引数は、列の条件で、行の引数の名前の列は、ない（`Requirement.DB_REQ14` が断る）。**未決: 行を受け取る `@db.delete`**（キーが、引数の行と同じ行を消す）。決まるまで、今の規則のまま。

この節の細部は、決定 GOSQL_ADR13 が決めた。

## 列と引数の型

値を、名前の同じ列と比べるところ（`read` と、`@db.delete` の効果の、引数の条件）のすべてに掛かる、ただ一つの規則（決定 GOSQL_ADR1）:

**引数の型は、列の型（M のそのフィールドの型）と等しくなければならない。列の型が union なら、引数は、その一部でよい。** `T?` は「T」と「値がない」の union と数える。向きは一方だけで、列より広い引数の仕様は、`Requirement.DB_REQ15`（`read` と効果の引数は、デコレータの言うものに合う）が断る。

条件に合う行（引数に値がないときを含む）の持ち主は、`plugins/db/spec/db.hozo` の `Storage.DB_REQ9`（条件に合う行）。

- 「等しい」は `main/docs/types.md`「等しい」。scalar は名前で比べる（`type.Token` の列に `string` の引数は渡せない）。
- 今、列にできる union は `T?` だけ（アームを持つ union の列を、しまえるトランスパイラは、ない。`plugins/go-sqlite/spec/go-sqlite.hozo` の `Requirement.GOSQL_REQ3` の GOSQL_REQ13）。
- この規則は、書いたものの整合の検査で、出力を変えない（条件の出し方は、トランスパイラの仕様: `plugins/go-sqlite/spec/go-sqlite.hozo` の `Requirement.GOSQL_REQ7`）。

## 診断

`read` の応答の `errors` で返す（`plugins/language/docs/plugin-protocol.md`「read」）。順は、名前空間の IR の順。一つの名前空間の中は、表の状態（宣言順）、`@db.ref`（表の model の順、フィールドの順）、`read`（宣言順）、効果（宣言順）。同じ診断（エラーコード、位置、メッセージが同じ）は、一度だけ。位置は、例外の説明に書いた宣言の FQN。warning は、返さない。

この見出しの診断の、エラーコードと条件と重さの持ち主は、`plugins/db/spec/requirements.hozo` の、断る要求のケース（`Requirement.DB_REQ11`〜`DB_REQ29`）と、それを指す例外（書き方は `plugins/language/docs/requirements.md`「誤りは、要求に反した例外」）。エラーコードは、要求のケースの名前。

- **どの診断も、書いたものの整合の検査**: デコレータと宣言が食い違っていれば、error にする（`plugins/language/docs/requirements.md`「出力を推論しない」）。
- **一つの食い違いを、重ねて報告しない**: 表にならなかった状態（DB_REQ11 か DB_REQ12 を返した）を `reads` の状態か宛先にする `read` と効果に、DB_REQ13 は出さない。DB_REQ18、DB_REQ22、DB_REQ23 を返した宣言と、宛先が分類の遷移の効果（DB_REQ17）は、ほかの検査をしない（デコレータが何を言っているのかが、決まらない）。DB_REQ28 を返した効果も、同じ。条件の列がフィールドになかった（DB_REQ14）`@db.find` に、DB_REQ19 は出さない（一行に決まるかどうかを、言えない）。一つの `read` が同じ列を三度名指ししていても、DB_REQ24 は、列ごとに一つ。
- **メッセージの型は、言語の綴り**（`main/docs/grammar.md`「型」。絞り込んだ型は `T on C.K`）。
- 仕様が、検査の前提を欠くとき（頼みごとに `spec` がない）は、診断にせず、異常終了する（`Crashed`。`plugins/language/docs/plugin-protocol.md`「起動」）。

この節の細部は、決定 DB_ADR17、DB_ADR19 が決めた。

### 前の ID

エラーコードは、前は、診断の ID（`DB-3` の形）だった。前の ID は、コミットの記録や、認めた決定の本文に出てくる。

| 前の ID | 今 | 前の ID | 今 | 前の ID | 今 | 前の ID | 今 |
|---|---|---|---|---|---|---|---|
| DB-1 | `DB_REQ11` | DB-2 | `DB_REQ12` | DB-3 | `DB_REQ13` | DB-4 | `DB_REQ14` |
| DB-5 | `DB_REQ15` | DB-6 | `DB_REQ16` | DB-7 | `DB_REQ17` | DB-8 | `DB_REQ18` |
| DB-9 | `DB_REQ19` | DB-10 | `DB_REQ20` | DB-11 | `DB_REQ21` | DB-12 | `DB_REQ22` |
| DB-13 | `DB_REQ23` | DB-14 | `DB_REQ24` | DB-15 | `DB_REQ25` | DB-16 | `DB_REQ26` |
| DB-17 | `DB_REQ27` | DB-18 | `DB_REQ28` | DB-19 | `DB_REQ29` |  |  |

語彙の約束の分類 `db.contracts.Storage`（`plugins/db/spec/db.hozo`）のケースの名前も、前は、中身を言う名前だった:

| 前の名前 | 今 | 前の名前 | 今 |
|---|---|---|---|
| `Storage.Find` | `DB_REQ1` | `Storage.Update` | `DB_REQ6` |
| `Storage.List` | `DB_REQ2` | `Storage.Delete` | `DB_REQ7` |
| `Storage.Where` | `DB_REQ3` | `Storage.Conflict` | `DB_REQ8` |
| `Storage.Latest` | `DB_REQ4` | `Storage.Match` | `DB_REQ9` |
| `Storage.Insert` | `DB_REQ5` | `Storage.Atomic` | `DB_REQ10` |

DB-1〜DB-19 は、`go-sqlite` の診断（GOSQL-n）のうち、言語にも保存先にも依らないものを、移したものだった。番号の対応は `plugins/go-sqlite/docs/plugin-go-sqlite.md`「診断」の「前の ID」。
