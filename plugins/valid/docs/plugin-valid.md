# valid の語彙のプラグイン

## この文書が決めること

語彙のプラグイン `valid`（`plugins/language/docs/plugin-protocol.md`「語彙のプラグイン」。プラグインは `plugins/valid/`）が持つ、`valid` の語彙の、**言語に依らない決まり**のうち、制約の読み方: 何を見るか（「対象」）、制約を付けられる先を決める、元の型（「制約」）、値一つを制約で確かめる方法（「値一つを確かめる」）、診断の補足と、前の ID との対応（「診断」）。決まりを読み解くコードは、Go のライブラリ `plugins/valid/validvocab`（`plugins/valid/docs/packages.md`「`plugins/valid/validvocab`（外へ出す）」）で、このプラグインと、`valid` の制約を読むプラグイン（`go-valid`、`go-cli`、語彙のプラグイン `http`）が、同じものを使う。

ほかのことの持ち主（決定 VALID_ADR5）:

- 制約が、どの値を通すかと、違反の名前、形式（言語に依らない約束）: `plugins/valid/spec/valid.hozo` の分類 `valid.contracts.Constraint`。どの型の値を確かめるか、確かめる順、違反の道（同じく約束）: 同じファイルの分類 `valid.contracts.Check`。
- マニフェスト: `plugins/valid/hozo-plugin.toml`。
- 語彙の宣言（五つのデコレータ）: `plugins/valid/spec/valid.hozo`。
- 語彙を使う仕様が守る、使い方の決まり（反した仕様を断る。エラーコードと、条件と、重さ）: `plugins/valid/spec/requirements.hozo` の要求 `hozo.valid.Requirement` と、それを指す例外。「診断」が指す。
- ある言語への出し方（確かめる関数の形）: その言語のトランスパイラ（Go は `plugins/go-valid/spec/go-valid.hozo`、Rust は `plugins/rust-valid/spec/rust-valid.hozo`）。

## 対象

仕様の、すべての名前空間の scalar と、model のフィールド（出力の単位がない名前空間のものも、含む。決定 HTTP_ADR5）に付いた、**標準の制約**: `@valid.min`、`@valid.max`、`@valid.length`、`@valid.pattern`、`@valid.format`。

- **制約は、型に一度だけ書く、型の性質。** それ自体は、何も起こさない。いつ確かめるか（HTTP の request を受けたとき、コマンドの引数を読んだとき）は、境界の語彙を出すトランスパイラが決める（Go は `plugins/go-valid/docs/plugin-go-valid.md`「ほかの相乗りとの約束」）。
- **標準でない `valid` の制約**（名前空間 `valid` に、ほかのプラグインの語彙のファイルが宣言したデコレータ。仕様からは、足せない: `main/docs/vocab.md`「語彙の名前空間」）は、このプラグインは、読まない: 診断にも、しない。確かめる中身を、人が書くもので、受け取る形を持つかは、言語のトランスパイラが決める（`go-valid` は GOVALID_REQ9）。制約と形式を、利用者が足す道: 未決: #355
- 継承した model は、展開済みのフィールド（受け継いだデコレータを含む）で見る。受け継いだ制約に誤りがあれば、受け継いだ model にも、同じ診断が出る。

この節の細部は、決定 VALID_ADR4、GOVALID_ADR6 が決めた。

## 制約

**元の型**は、scalar なら、その継承を辿った核の型。フィールドなら、その型から省略可能（`T?`）を外したもの（scalar なら、同じに辿る）。

制約の使い方の決まりは、四つ。条件の持ち主は、`plugins/valid/spec/requirements.hozo` の要求で、反した仕様は、その要求が断る:

| 決まり | 要求 |
|---|---|
| 制約を付けられる先 | `Requirement.VALID_REQ3`（制約は、付けられる先に付ける） |
| 制約の引数 | `Requirement.VALID_REQ4`（制約の引数は、そろっていて、付けた先に合う） |
| `pattern` の正規表現 | `Requirement.VALID_REQ5`（`pattern` の `regex` は、RE2 で解釈できる） |
| `format` の名前 | `Requirement.VALID_REQ6`（`format` の `name` は、決まった四つの形式の名前のどれか） |

それぞれの制約が、どの値を通すかと、違反の名前の持ち主は、`plugins/valid/spec/valid.hozo` の `Constraint.VALID_REQ1`（通す値と、違反の名前）。

- 元の型が `int` の先に付けた `min` / `max` の `value` の、整数の範囲は、整数のリテラルの範囲（64 ビット符号付き。`main/docs/types.md`「診断」の LIT_REQ1）。値は、丸めずに読む（決定 VALID_ADR3）。
- **配列の要素に制約を掛ける道は、一つ**（決定 VALID_ADR1）: 要素の型を scalar にして、そちらに付ける（`@valid.length(min: 1, max: 20) scalar Tag extends string;` と `@valid.length(max: 10) tags: Tag[];`）。warning も、出さない。
- 一つの先に、制約をいくつ付けてもよい。制約どうしで、通る値がなくなる組み合わせ（`min` が `max` より大きい、など）を断る決まりは、決定 VALID_ADR7（作業: #365）。

## 値一つを確かめる

境界のデコレータが補う値（`@http.default`、`@cli.default`）は、そのフィールドの制約で、生成の前に確かめる（`plugins/http/docs/plugin-http.md`「補う値と制約」、`plugins/go-cli/docs/plugin-go-cli.md`「補う値と制約」）。確かめ方は、一つ（`plugins/valid/validvocab` の `CheckLiteral`）:

- 確かめる制約は、標準の制約のうち、フィールドの型の scalar（と、その元の scalar）に付いたものと、フィールドに付いたもの。順は、元の scalar から、自分の scalar へ、その後にフィールド。それぞれ、書かれた順。省略可能なフィールドは、中の型で見る。
- 値が制約を通るかは、`plugins/valid/spec/valid.hozo` の `Constraint.VALID_REQ1`（通す値と、違反の名前） の表の「通す値」で決める。
- 確かめられないものは、合わないとは言わない: 値の型に当たらない制約と、解釈できない正規表現（`Requirement.VALID_REQ3`（制約は、付けられる先に付ける）と、`Requirement.VALID_REQ5`（`pattern` の `regex` は、RE2 で解釈できる）が、別に断る）、標準でない `valid` の制約。

## 診断

`read` の応答の `errors` で返す（`plugins/language/docs/plugin-protocol.md`「read」）。順は、名前空間の IR の順、その中は、宣言順、フィールドの順、制約の書かれた順。位置は、制約の付いた scalar か、フィールドを持つ model の FQN。warning は、返さない。

この見出しの診断の、エラーコードと条件と重さの持ち主は、`plugins/valid/spec/requirements.hozo` の、断る要求のケース（`Requirement.VALID_REQ3`〜`VALID_REQ6`）と、それを指す例外（書き方は `plugins/language/docs/requirements.md`「誤りは、要求に反した例外」）。エラーコードは、要求のケースの名前。

- **どの診断も、書いたものの整合の検査**: 制約が言ったことと、付けた先の型が食い違っていれば、error にする。
- 仕様が、検査の前提を欠くとき（頼みごとに `spec` がない）は、診断にせず、異常終了する（`Crashed`。`plugins/language/docs/plugin-protocol.md`「起動」）。

この節の細部は、決定 VALID_ADR4 が決めた。

### 前の ID

エラーコードは、前は、診断の ID（`VALID-3` の形）だった。前の ID は、コミットの記録や、認めた決定の本文に出てくる。

| 前の ID | 今 |
|---|---|
| VALID-1 | `VALID_REQ3` |
| VALID-2 | `VALID_REQ4` |
| VALID-3 | `VALID_REQ5` |
| VALID-4 | `VALID_REQ6` |

語彙の約束の分類 `valid.contracts.Constraint`（`plugins/valid/spec/valid.hozo`）のケースの名前も、前は、中身を言う名前だった:

| 前の名前 | 今 |
|---|---|
| `Constraint.Passes` | `VALID_REQ1` |
| `Constraint.Formats` | `VALID_REQ2` |

VALID-1〜VALID-4 は、`go-valid` の GOVALID-1 を、四つに分けて移したものだった。分け方の表は `plugins/go-valid/docs/plugin-go-valid.md`「前の ID」。
