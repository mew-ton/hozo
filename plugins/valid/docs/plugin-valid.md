# valid の語彙のプラグイン

## この文書が決めること

語彙のプラグイン `valid`（`plugins/language/docs/plugin-protocol.md`「語彙のプラグイン」。プラグインは `plugins/valid/`）が持つ、`valid` の語彙の、**言語に依らない決まり**のうち、書いたものの整合に当たるもの: 制約を、何に付けられるか（「対象」「制約」）、値一つを制約で確かめる方法（「値一つを確かめる」）、診断の補足（「診断」）。決まりを読み解くコードは、Go のライブラリ `plugins/valid/validvocab`（`plugins/valid/docs/packages.md`「`plugins/valid/validvocab`（外へ出す）」）で、このプラグインと、`valid` の制約を読むプラグイン（`go-valid`、`go-cli`、語彙のプラグイン `http`）が、同じものを使う。

ほかのことの持ち主（決定 VALID_ADR5）:

- 制約が、どの値を通すかと、違反の名前、形式（言語に依らない約束）: `plugins/valid/spec/valid.hozo` の分類 `valid.contracts.Constraint`。
- マニフェスト: `plugins/valid/hozo-plugin.toml`。
- 語彙の宣言（五つのデコレータ）: `plugins/valid/spec/valid.hozo`。
- 診断（VALID-*）の ID と条件と重さ: `main/spec/diagnostics/valid.hozo`（「診断」）。
- ある言語への出し方（確かめる関数の形）: その言語のトランスパイラ（Go は `plugins/go-valid/spec/go-valid.hozo`）。

## 対象

仕様の、すべての名前空間の scalar と、model のフィールド（出力の単位がない名前空間のものも、含む。決定 HTTP_ADR5）に付いた、**標準の制約**: `@valid.min`、`@valid.max`、`@valid.length`、`@valid.pattern`、`@valid.format`。

- **制約は、型に一度だけ書く、型の性質。** それ自体は、何も起こさない。いつ確かめるか（HTTP の要求を受けたとき、コマンドの引数を読んだとき）は、境界の語彙を出すトランスパイラが決める（Go は `plugins/go-valid/docs/plugin-go-valid.md`「ほかの相乗りとの約束」）。
- **標準でない `valid` の制約**（名前空間 `valid` に、ほかのプラグインの語彙のファイルが宣言したデコレータ。仕様からは、足せない: `main/docs/vocab.md`「語彙の名前空間」）は、このプラグインは、読まない: 診断にも、しない。確かめる中身を、人が書くもので、受け取る形を持つかは、言語のトランスパイラが決める（`go-valid` は GOVALID_REQ9）。
- 継承した model は、展開済みのフィールド（受け継いだデコレータを含む）で見る。受け継いだ制約に誤りがあれば、受け継いだ model にも、同じ診断が出る。

この節の細部は、決定 VALID_ADR4、GOVALID_ADR6 が決めた。

## 制約

**元の型**は、scalar なら、その継承を辿った核の型。フィールドなら、その型から省略可能（`T?`）を外したもの（scalar なら、同じに辿る）。

| 制約 | 付けられる先 |
|---|---|
| `min(value)`、`max(value)` | 元の型が `int` か `float` |
| `length(min?, max?)` | 元の型が `string` か、型が配列（`T[]`、`T[]?`）のフィールド |
| `pattern(regex)`、`format(name)` | 元の型が `string` |

それぞれの制約が、どの値を通すかと、違反の名前の持ち主は、`plugins/valid/spec/valid.hozo` の `Constraint.Passes`。

- 表の「付けられる先」に合わない制約は VALID-1。配列のフィールドに付けられるのは `length` だけで、インデックスの model（`main/docs/types.md`「インデックスの model」）を型に持つフィールドには、どの制約も付けられない（制約を付けるのは、値の型）。どちらも VALID-1。
- 元の型が `int` の先に付けた `min` / `max` の `value` は、整数（整数のリテラルの範囲: 64 ビット符号付き。`main/docs/types.md`「診断」の LIT-1）。小数のリテラルでも、値が、その範囲の整数なら、よい（`1.0`）。整数でないか、範囲の外なら VALID-2。値は、丸めずに読む（決定 VALID_ADR3）。`length` は、`min` か `max` の、少なくとも一方を書く。どちらもなければ VALID-2。
- **配列の要素に制約を掛ける道は、一つ**（決定 VALID_ADR1）: 要素の型を scalar にして、そちらに付ける（`@valid.length(min: 1, max: 20) scalar Tag extends string;` と `@valid.length(max: 10) tags: Tag[];`）。warning も、出さない。
- RE2（正規表現の文法。`plugins/valid/spec/valid.hozo` の `Constraint.Passes`）で解釈できない `regex` は VALID-3。
- `format(name)` の `name` が、`plugins/valid/spec/valid.hozo` の `Constraint.Formats` の四つでなければ VALID-4。
- 一つの先に、制約をいくつ付けてもよい。制約どうしの食い違い（`min` が `max` より大きい、など）は、確かめない。

## 値一つを確かめる

境界のデコレータが補う値（`@http.default`、`@cli.default`）は、そのフィールドの制約で、生成の前に確かめる（`plugins/http/docs/plugin-http.md`「補う値と制約」、`plugins/go-cli/docs/plugin-go-cli.md`「補う値と制約」）。確かめ方は、一つ（`plugins/valid/validvocab` の `CheckLiteral`）:

- 確かめる制約は、標準の制約のうち、フィールドの型の scalar（と、その元の scalar）に付いたものと、フィールドに付いたもの。順は、元の scalar から、自分の scalar へ、その後にフィールド。それぞれ、書かれた順。省略可能なフィールドは、中の型で見る。
- 値が制約を通るかは、`plugins/valid/spec/valid.hozo` の `Constraint.Passes` の表の「通す値」で決める。
- 確かめられないものは、合わないとは言わない: 値の型に当たらない制約と、解釈できない正規表現（VALID-1、VALID-3 が、別に知らせる）、標準でない `valid` の制約。

## 診断

`read` の応答の `errors` で返す（`plugins/language/docs/plugin-protocol.md`「read」）。順は、名前空間の IR の順、その中は、宣言順、フィールドの順、制約の書かれた順。位置は、制約の付いた scalar か、フィールドを持つ model の FQN。warning は、返さない。

この見出しの診断の、ID と条件と重さの持ち主は、`main/spec/diagnostics/valid.hozo` の分類 `hozo.diagnostics.Valid` のケース。

- **どの診断も、書いたものの整合の検査**: 制約が言ったことと、付けた先の型が食い違っていれば、error にする。
- **VALID-* は、`go-valid` の GOVALID-1 を、四つに分けて移したもの。** 分け方の表は `plugins/go-valid/docs/plugin-go-valid.md`「診断」の「欠番」。
- 仕様が、検査の前提を欠くとき（要求に `spec` がない）は、診断にせず、異常終了する（`Crashed`。`plugins/language/docs/plugin-protocol.md`「起動」）。

この節の細部は、決定 VALID_ADR4 が決めた。
