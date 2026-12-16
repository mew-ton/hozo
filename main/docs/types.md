# 型

## この文書が決めること

値がどの位置に渡せるか（互換）、形の語と型の対応、継承した model、値を有限に作れない型、分類のケースでの絞り込み、式の型の決め方、呼び出しの引数の照合。`plugins/language/docs/ir.md` の `Type` の上で定義する。違反はこの文書の「診断」の `TYPE_REQ*`。

## 型の種類

`plugins/language/docs/ir.md`「型」の通り。加えて、式にだけある型が四つある。IR の `Type` にはならない。

| 式の型 | 中身 |
|---|---|
| `none` の型 | `none` の型。どの `optional` にも入る |
| レコードリテラルの型 | フィールド名と値の型の組の列。model に照合して初めて型が決まる |
| 「値がない」 | 値を返さない（`void` の）op の呼び出しと、効果の呼び出し（`createOrder(order)`、`orders.post(order)`）の型。デコレータの本体の、包んだ関数の呼び出し（`next()`）も、「値がない」: 包んだ op が値を返しても、本体からは、受け取れない（`main/docs/grammar.md`「デコレータの本体」） |
| 「返らない」 | 決して値を返さない式の型: `never` を返す op の呼び出し、アームの本体の `throw`、すべてのアームが返らない `match`（「式の型」） |

この節の細部は、決定 MAIN_ADR229 が決めた。

### never

`never` は、値が一つもない型。意味は、これ一つ（決定 LANG_ADR267）。書ける所は、四つで、どれも、この意味から読む。

| 書く所 | 読み方 | 決まりの持ち主 |
|---|---|---|
| 戻り値（`fn denied(): never throws Unauthorized;`） | 返る値がない: 返らない | `main/docs/check.md`「never を返す op」 |
| `override f: never;` | そのフィールドに入る値がない: フィールドがない | 「継承した model」の「フィールド」「本体に書けるもの」 |
| `classify C of never { … }` | 分類する値がない: 対象のない分類 | `main/docs/check.md`「分類」の「対象のない分類」 |
| `case of never` | 対象のない分類の、ケース | `main/docs/grammar.md`「decorator の宣言」 |

ほかの型の位置（フィールド、引数、`val`、`as` など）には、書けない。IR に現れる所は `plugins/language/docs/ir.md`「型」。

### unknown

`unknown` は、形を、仕様が知らない値の型（決定 LANG_ADR316）。核の型の一つ（`main/docs/grammar.md`「型」）。

- **`ambient` の型とその並びのほか、どの型の値でも、入る**（「互換」の 15）。`unknown` の値を渡せるのは、`unknown` の位置だけ。
- **仕様は、受け取って、渡すことだけができる。** フィールドを読めない（RES_REQ3）。`for` で回せない（TYPE_REQ16）。分類できない（下の、書けない位置）。
- **通信の上では、どんな JSON の値でもよい**（オブジェクト、配列、文字列、数、真偽）。値がないことは、ほかの型と同じに、`unknown?` で言う。
- **書ける所**: model のフィールド、引数、戻り値、状態の型、`T?` と `T[]` の中、インデックスの model の値（`model Options { [key: string]: unknown; }`）。
- **書けない位置**（TYPE_REQ20）。どれも、値を、中身で分ける位置。

  | 位置 | 例 |
  |---|---|
  | `scalar` の元 | `scalar X extends unknown;` |
  | 値の分類の対象 | `classify C of unknown { … }`、`classify C of unknown? { … }` |
  | union（`arms`）のアームの型 | `union U { A: unknown; B: string; }` |

- 語彙が、値の中身を読む位置に書けるかは、その語彙と、それを実装するプラグインが決める。

  | 位置 | 今 | 持ち主 |
  |---|---|---|
  | request body と、結果の JSON | 書ける | `plugins/language/spec/language.hozo` の `Base.JSON` |
  | ヘッダ、クエリ | 書けない（HTTP_REQ10） | `plugins/http/spec/requirements.hozo` の `Requirement.HTTP_REQ10`（ヘッダかクエリから読むフィールドの型は、文字列一つから読める型） |
  | 表の列 | `@db.json` だけ（ほかは GOSQL_REQ17） | `plugins/go-sqlite/spec/go-sqlite.hozo` の `Requirement.GOSQL_REQ3` |
  | 制約（`@valid.*`） | 付けられない（VALID_REQ3） | `plugins/valid/spec/requirements.hozo` の `Requirement.VALID_REQ3`（制約は、付けられる先に付ける） |
  | コマンドラインの引数 | 書けない（CLI_REQ3） | `plugins/cli/spec/requirements.hozo` の `Requirement.CLI_REQ3` |
- その言語の型に写すのは、基底（Go は `plugins/go/spec/go.hozo` の `Requirement.GO_REQ4`）。
- 型は、名前ではなく性質で扱い、`unknown` も、ほかの型と同じ位置に書ける（決定 LANG_ADR462）。TYPE_REQ20 を欠番にし、この節を、型の性質の決まりに書き直すのは、作業 #261。上の表の、語彙が断る位置は、その語彙の、型の性質についての決まり。
- `unknown` を、ハーネスの段でどう見せるか。ふつうのアプリの仕様で書いたら warning にするか（未決: #149）。

この節の細部は、決定 LANG_ADR386 が決めた（決定 LANG_ADR462 が一部を直した）。

### ambient の型

`ambient` の型（`ambient scalar 名前;`、`ambient scalar 名前 extends 元;`。決定 LANG_ADR456。構文は `main/docs/grammar.md`「scalar」）は、設計で表せない、固有の型。設計は、その型の中を知らない。IR では、`ambient: true` の scalar（`plugins/language/docs/ir.md`「model / scalar / union」）。

- **できるのは、受け取って、渡すことだけ。** 書ける所は、op・`read`・効果・デコレータの引数と戻り値、`val`、`ambient` の値の型。その中の `T?` と `T[]` も。
- **値が来る道**は、`ambient` の値、人が実装する葉の op の戻り値、外から呼ばれる入口の op の引数（入口の語彙が許すとき）だけ。リテラルは、渡せない（「互換」の「渡せないもの」の、リテラルの型の値を `scalar` の位置に渡すこと。TYPE_REQ1）。
- **中を見る式は、書けない**: フィールドを読めない（RES_REQ3）。`for` で回せない（TYPE_REQ16）。分類できない（下の、書けない位置）。ほかの型の位置に渡せるのは、`extends` の元の型の位置だけ（「互換」の 11。`unknown` の位置には、その並びも、渡せない: 同 15）。
- **`extends`**: 省ける。書くなら、元は、別の `ambient` の型。設計で表せる型（核の型、`ambient` でない scalar）を元にできず、`ambient` でない scalar の元にも、なれない（TYPE_REQ9）。`extends` で書いた型の値は、元の型の位置に渡せ、逆は、渡せない。
- **書けない位置**（TYPE_REQ24）。中を知らないので、値を書き出せず、中身で分けられない。`T?` と `T[]` の中に書いても、同じ。

  | 位置 | 例 |
  |---|---|
  | model のフィールドの型（`override` の型も）と、インデックスの model の値の型 | `model Placed { tree: Tree; }` |
  | 状態の型 | `state trees: Tree[];` |
  | union（`arms`）のアームの型 | `union Read { Tree: Tree; }` |
  | 例外の引数の型 | `exception Broken(tree: Tree);` |
  | 値の分類の対象 | `classify Size of Tree { Big; }` |

- 境界の語彙（HTTP の本文と場所、DB、CLI の入力）は、model のフィールドから値を読み書きするので、`ambient` の型の値は、上の書けない位置の決まりで、届かない。
- 標準の分類（`nullable`、`list`）で、`Tree?` と `Tree[]` を分けることは、書ける: 分けるのは、値があるか、並びが空かで、`ambient` の型の値の中ではない。
- その言語の型に写すのは、基底（Rust は `plugins/rust/spec/rust.hozo` の `Requirement.RUST_REQ4`、Go は `plugins/go/spec/go.hozo` の `Requirement.GO_REQ4`）。

この節の細部は、決定 LANG_ADR456、LANG_ADR501 が決めた。

### 絞り込んだ型

`T on C.K` は、分類のケースで絞り込んだ型: 「`T` で、分類 `C` の、ケース `K` にあるもの」（決定 LANG_ADR268。綴りは `main/docs/grammar.md`「型」の `OnType`）。いくつかのケースを `|` で並べた `T on C.K1 | C.K2` は、「`K1` か `K2` にあるもの」。IR では `case(C, Ks, T)`（`plugins/language/docs/ir.md`「型」）。

- 型は、`T` のまま。絞り込みは、検査のための情報で、出力する言語では、ただの `T` になる。
- 並べるケースは、どれも、同じ分類 `C` のもので、同じケースを、二度は書かない。`C` は、値の分類か、op の分類（`main/docs/check.md`「分類」の「対象」。状態の分類と、対象のない分類は RES_REQ4）。`T` は、`C` の対象の型（値の分類は `subject` の型、op の分類はその op の `returns`）に渡せること。どれかが合わなければ TYPE_REQ12。
- 渡し方は「互換」の 4 と 5: 絞り込みを捨てて `T` の位置に渡せ、ケースが収まるなら、同じ分類の、より広い絞り込みの位置に渡せる。`T` の値は、`T on C.K` の位置に渡せない。
- この型の値が作られるのは、`match (x by C)` のアームの中の対象（「絞り込み」の「アームの中の対象の型」）。引数、`val`、`for` の変数、戻り値、フィールドに、この型を書けば、その先へ運べる。
- 診断のメッセージと、ホバーは、この型を、仕様の綴りで出す（`Order on Stage.Draft | Stage.Accepted`。診断は、分類を FQN で）。`optional` と `array` の中にあるときは、`nullable<T on C.K>`、`list<T on C.K>`（`on` の後ろに `?` と `[]` を続けられないため。`main/docs/grammar.md`「型」）。

この節の細部は、決定 MAIN_ADR229 が決めた。

### リテラルの型

リテラルの型は、値が、そのリテラル一つだけの型（`plugins/language/docs/ir.md`「型」の `literal`。決定 LANG_ADR297）。リテラルの式の型（「式の型」）と、型の位置に書いたリテラル（`main/docs/grammar.md`「型」の `LiteralType`）は、同じ型。

- **種類は四つ**: 文字列（`"error"`）、整数（`0`、`-1`）、小数（`1.5`）、真偽（`true`、`false`）。`duration` のリテラル（`5m`）の型は、式にだけあり、型の位置には書けない（`main/docs/grammar.md`「決めたこと」）。
- **対応する核の型**: 文字列は `string`、整数は `int`、小数は `float`、真偽は `boolean`、`duration` のリテラルは `duration`。
- **書ける所**: `Type` を書けるどの位置にも（フィールド、引数、戻り値、union のアーム、`T?` と `T[]` の中）。`scalar X extends "a"` は書けない（TYPE_REQ9: `scalar` の元は、核の型か `scalar`）。
- **値の集まり**は、リテラルの型をアームに持つ union（`arms`）で書く（`union Severity { Error: "error"; Warning: "warning"; }`）。一つの union の、二つのアームが、等しいリテラルの型を持てば UNION_REQ2: 値から、どちらのアームかを、決められない。
- **閉じた型**: `boolean`（値は `true` と `false` の二つ）と、union（`arms`）は、値の種類が、宣言で尽きる。リテラルの型で分類できるのは、閉じた型だけ（`main/docs/check.md`「ケースの型」の CLS_REQ11）。
- 値が、そのリテラルであることを、どこで確かめるかは、出力する側が決める（Go は `plugins/go/spec/go.hozo` の `Requirement.GO_REQ4`）。

この節の細部は、決定 LANG_ADR374 が決めた。

## 形の書き方

型の、もとの形は、形の語（`main/docs/grammar.md`「型」）で書いた `single<T>`、`nullable<T>`、`list<T>`。`T`、`T?`、`T[]` は、その省略形（決定 LANG_ADR259、LANG_ADR265）。どの `Type` の位置にも、どちらでも書け、同じ型になり、IR には一つの形だけが残る（`plugins/language/docs/ir.md`「正規化」）。

| もとの形 | 省略形 | IR |
|---|---|---|
| `single<T>` | `T` | T そのもの |
| `nullable<T>` | `T?` | `optional(T)` |
| `list<T>` | `T[]` | `array(T)` |

- その場で書く union（`T | null`、`T | none`）は、ない: 値がないことは、`nullable<T>` か、その省略の `T?` で言う。
- デコレータの引数の、省ける印の `?`（`main/docs/grammar.md`「decorator の宣言」の `ParamType`）も、同じ省略: `who: any case of Order?` は、引数の型の全体を、`nullable` で包んだ形。

- 入れ子も同じ規則で読む: `single<T?>` は `T?`、`nullable<T?>` は `T??` で、`T?` に正規化される（`optional` は入れ子にしない）。`list<T>?` と `nullable<list<T>>` は同じ `optional(array(T))`。
- 状態の型（`state 名前: Type;` の `Type`）も同じ。状態の形（`list` / `nullable` / `single`）は、この型の最も外側から決まる（`main/docs/check.md`「状態の形」）。
- 型の表示（診断、ホバー）は `T?` と `T[]` で書く。状態の宣言の見出しだけは形の語で書く（`main/spec/lsp.hozo` の `Requirement.Hover`）。

## 等しい

二つの `Type` は、構造が等しければ等しい。`ref` は FQN が等しいとき。`case` は `classify` と `cases` の集合と `of` が等しいとき。`literal` は、リテラルの種類と値が等しいとき（整数の `1` と、小数の `1.0` は、等しくない）。

この節の細部は、決定 LANG_ADR375 が決めた。

## 互換

S の値を T の位置に渡せるのは、次のどれかを満たすとき。再帰的に適用する。

1. S と T が等しい。
2. T が `optional(T')` で、S が T' に渡せる。
3. S が `none` の型で、T が `optional`。
4. S が `case(C, cases, of)` で、T が `of`（絞り込みを捨てる）。
5. S が `case(C, s, of)`、T が `case(C, t, of)` で、s ⊆ t（§10.2「まとめたアームではケースの和の型」。狭い方は広い方に渡せる）。
6. S が `array(S')`、T が `array(T')` で、S' が T' に渡せる。
7. （欠番。`Record<K, V>` どうしの規則だった。なくした: キーが決まっていない構造は、インデックスの model で、ほかの model と同じに、名前で比べる。「インデックスの model」）
8. （欠番。model から model への射影の規則だった。なくした。下の「渡せないもの」）
9. S がレコードリテラルで、T が model への `ref`（または model の `optional`）で、リテラルが T に**当てはまる**（下）。
10. S がリテラルの型（「リテラルの型」）で、T が対応する核の型（`string`→`string`、`int`→`int` または `float`、`float`→`float`、`boolean`→`boolean`、`duration`→`duration`）。リテラルの式を渡すときも、リテラルの型の値（`severity: "error"` のフィールドの値）を渡すときも、同じ。`datetime`、`date`、`time` には、リテラルがない（`main/docs/grammar.md`「決めたこと」）。
11. S が `scalar` への `ref` で、S の `base` が T に渡せる（`Email` を `string` に。値の型は元の型の部分集合）。
12. S が `optional(S')`、T が `optional(T')` で、S' が T' に渡せる（6 と同じことを、`optional` に。`nullable<Order on Stage.Draft>` を `Order?` に: 型を書いたケースのアームと `none` のアームを持つ `match` の値を、`T?` の位置に渡せる。「match の型」の 7）。
13. S が整数のリテラルの型で、T が、同じ値の、小数のリテラルの型（`1` を `1.0` の位置に。10 の `int`→`float` と同じ向き）。種類も値も同じリテラルの型は、等しい（1）ので、リテラルの式 `"error"` は、型 `"error"` の位置に渡せる。
14. **union に入れる**（決定 LANG_ADR299）: T（か、`optional(T)` の中の型）が、アームを持つ union（`arms`）への `ref` で、S が、そのアームの**ちょうど一つ**の型に、規則 1〜13 で渡せる（`union Severity { Error: "error"; Warning: "warning"; }` の位置に、リテラルの式 `"error"`。`union Pet { D: Dog; C: Cat; }` の位置に、`Dog` の値と、`Dog` に当てはまるレコードリテラル）。どのアームに入るかは、値の型から決まる（下の「union に入れる」）。

15. **unknown に入れる**（決定 LANG_ADR316）: T が `unknown` で、S が、`optional` でなく、`ambient` の型（「型の種類」の「ambient の型」。決定 LANG_ADR501）でも、それを要素に持つ並び（`Element[]`、`Element[][]`）でもない型（「型の種類」の「unknown」）。`string` も、model も、`string[]` も、union の値も、絞り込んだ型の値も、リテラルの式も、`unknown` の位置に渡せる。`T?` の値は、`unknown?` の位置に（12）、`T[]` の値は、`unknown[]` の位置にも（6）渡せる。レコードリテラルは、渡せない（照合する model がないので、型が決まらない）。
16. **並びのリテラルを当てはめる**（決定 LANG_ADR304、LANG_ADR418）: S が並びのリテラルで、T が `array(T')`（または `array(T')` の `optional`）で、要素の一つずつが、T' の位置に渡せる（要素ごとに、規則 1〜15 を使う。レコードリテラルの要素は T' に当てはめ、union の T' には、要素ごとに入れる: 「union に入れる」）。下の「並びのリテラル」。

規則の番号は使い回さない（ほかの文書とコードが番号で引くため）。

渡せないもの（明示）:

- model の値を、別の model の位置に渡す。フィールドが同じでも、一方がもう一方を継承していても（「継承した model」）、別の型で、どちらの向きにも渡せない（引数なら TYPE_REQ4、`return` なら TYPE_REQ3）。設計書 §7.1「出力は宣言した型に自動で射影される」はやめた（決定 LANG_ADR403）。別の model の値が要るところでは、写す op を呼ぶ: 仕様の上では普通の葉の op（`fn toPublicUser(user: User): PublicUser;`）で、人が中身を書く。
- 核の型の値を `scalar` の位置に渡す（TYPE_REQ1。§6.5「元の型の値を値の型の位置に渡すには、検証を通す必要がある」）。配線でその手段になるのは、述語の要る絞り込み（「絞り込み」。`string` の対象を `Email` にするケース）だけで、それ以外の位置では常にエラー。
- 核の型の値を、リテラルの型の位置に渡す（`string` の値を `"error"` の位置に）。値が違うリテラルの型どうしも、渡せない（`"warning"` を `"error"` の位置に）。引数なら TYPE_REQ4、`return` なら TYPE_REQ3。
- リテラルの型の値を `scalar` の位置に渡す（TYPE_REQ1。核の型の値と同じ）。
- `scalar` の値を別の `scalar` の位置に渡す（`Token` を `UserId` に）。元の型が同じでも別の型。
- `union`（`arms`）の位置に、アームの**二つ以上**の型に渡せる値を渡す（TYPE_REQ19。下の「union に入れる」）。アームの、どの型にも渡せない値は、ほかの型と同じ（引数なら TYPE_REQ4、`return` なら TYPE_REQ3）。前は、アームの型の値を、union の位置に、直接は渡せなかった（配線に、union の値を作る手段がなかった）: 決定 LANG_ADR299 が、置き換えた。
- `unknown` の値を、`unknown` でない型の位置に渡す（`unknown` の値を `string` の位置に）。形を知らない値を、形の決まった位置に入れる手段は、配線にはない: 中身を確かめて、形の決まった値を返す、葉の op を呼ぶ。
- `T?` の値を、`unknown` の位置に渡す（値がないことがあるなら、`unknown?` の位置に）。
- `ambient` の型の値と、その並び（`Element[]`）の値を、`unknown` の位置に渡す（「型の種類」の「ambient の型」）。`unknown` の値は、通信の上で、JSON の値になるが、`ambient` の型の値は、書き出せない。
- `union`（`set`）は値の型ではない。型の位置に書いたら RES_REQ4。

この節の細部は、決定 LANG_ADR375 が決めた。

### union に入れる

規則 14 の細部（決定 LANG_ADR299）。

- **入れられる位置**は、値を、型の決まった位置に置く所: 呼び出しの引数（op、`read`、効果、`throw` の例外の引数）、`return` の式、レコードリテラルのフィールドの値、並びのリテラルの要素（当てはめる先の要素の型の位置）、`??` の右（左の型 `T?` の `T` の位置。渡せなければ `T?` の位置。下の「??」）、型を書いた `val` に入れる式（宣言の式と、値を入れる文）、型を書いた `val` に集める式、デコレータの引数、受ける側の型が union の位置に置いた `match` の、アームの本体（「match の型」の 8）。
- **入れない所**: `match` のアームの本体を、`match` の型にそろえるとき（「match の型」の 5 と 6）と、型を書いていない `val` の型を、入れる式からそろえるとき（「val の型」）は、規則 14 を使わない。受ける側の型が union の位置に置いた `match` は、アームの本体を一つずつ入れる（「match の型」の 8。決定 LANG_ADR420）ので、`match` の全体を入れることは、ない。絞り込みの検査（「絞り込める型」）、分類の対象の型の検査（MATCH_REQ6、TYPE_REQ12）にも、使わない。
- **アームの決め方**: union のアームを、宣言の順に見て、S が、規則 1〜13 で渡せる型のアームを数える。レコードリテラルは、アームの型（`optional` を外した型）が model で、その model に当てはまる（下の「当てはまる」の 1 と 3: フィールドがあり、値が渡せる。必須のフィールドが埋まっているかは、アームが決まった後に見る: BIND_REQ4）ものを数える。
  - ちょうど一つなら、そのアームに入る。
  - 二つ以上なら TYPE_REQ19（位置は、渡した値。メッセージに、当たったアームの名前を並べる）。`union U { A: string; B: "x"; }` の位置の `"x"` は、`A` にも `B` にも渡せるので、TYPE_REQ19。
  - 一つもなければ、渡せない（今までの診断: TYPE_REQ4、TYPE_REQ3、TYPE_REQ16、DEC_REQ7 など）。
- **重ねない**: アームの型に渡せるかは、規則 1〜13 だけで見る（規則 14 を、もう一度は使わない）。アームの型が、別の union でも、その中のアームまでは、辿らない（`Dog` は、`union Pet { A: Animal; }`、`union Animal { D: Dog; }` の `Pet` の位置には、渡せない）。`array` の要素（`Dog[]` を `Pet[]` に）と、`optional` どうし（`Dog?` を `Pet?` に）にも、広げない: 規則 6 と 12 の中では、規則 14 を使わない。`Dog` を `Pet?` の位置に渡すのは、規則 14 の「`optional(T)` の中の型」で、入る。
- **IR**: 入れた位置は、どのアームに入るかを、`arm`（`plugins/language/docs/ir.md`「配線」の `ArmRef`）で持つ。プラグインは、型から、アームを計算し直さない。デコレータの引数（`Application.args`）は、値だけを持ち、`arm` を持たない。
- 逆の向き（union の値を、アームの型に絞る）は、今までどおり、`match` の絞り込みだけ（「絞り込める型」）。

この節の細部は、決定 LANG_ADR379、LANG_ADR380、LANG_ADR381 が決めた。

### 当てはまる（レコードリテラルを model T に）

- リテラルの各フィールドが T にあり、値の型が T のフィールドの型に渡せる。T にないフィールドがあれば TYPE_REQ5。
- T の必須のフィールド（`optional` でない）が、リテラルにあるか、`bind` で埋まる位置（`Call.bound` のパス）である。なければ BIND_REQ4（`main/docs/check.md`）。
- 同じフィールドが二度あれば TYPE_REQ6。

## 継承した model

`model D extends B { ... }`（`main/docs/grammar.md`「model」）の D を**継承した model**、B を D の**元の model**と呼ぶ。D は B とは別の型で、D と B の間に互換はない（「互換」の「渡せないもの」）。元の model になれるのは `model` の宣言（別の名前空間のもの、語彙のもの、継承した model でもよい）。その場で書いた model は名前で書けないので、元の model になれない。

型 X が型 Y を**継承している**とは、次のどちらか。X と Y が等しいときは含まない。

- X と Y が model で、X の元の model を一回以上辿ると Y に着く。
- X が `scalar` で、X の `extends` を一回以上辿ると Y（`scalar` か核の型）に着く。

### フィールド

D のフィールド（`Model.fields`）は、次の順に作る。IR には作った後の並びだけが残る（`plugins/language/docs/ir.md`「正規化」）。

1. B のフィールドを B の並びのまま写す（B が継承した model なら、B の作った後の並び）。
2. D の本体の `Override` を当てる: なくす（`never`）ならそのフィールドを除く。型を書いていれば、その位置のまま型を差し替える。デコレータは、その位置のフィールドに足す。説明は、`Override` に書いたものに置き換える（書いていなければ、説明なしになる）。
3. D の本体の `Field`（足すフィールド）を、書かれた順に末尾に足す。

受け継ぐもの:

| もの | 扱い |
|---|---|
| フィールドの名前と型 | 受け継ぐ |
| フィールドのデコレータ | 受け継ぐ。外せない。`Override` に付けたデコレータは、受け継いだものの後ろに、書かれた順に足す（同じデコレータを重ねれば DEC_REQ13） |
| フィールドの説明（`DocComment`） | `Override` していないフィールドだけが受け継ぐ。`Override` したフィールドは受け継がない: `Override` に `DocComment` があればそれが説明になり、なければ説明なし。説明だけを変える `Override` は書けない（TYPE_REQ15） |
| model の説明、model に付いたデコレータ | 受け継がない。D に書いたものだけ |

### 本体に書けるもの

| 書いたもの | 条件 | 満たさないとき |
|---|---|---|
| `Field`（`f: T;`） | f が B のフィールドにない（足すフィールド） | TYPE_REQ13（元と同じ名前は `override` を書く） |
| `Override`（どの形でも） | f が B のフィールドにある。D の本体で f への `Override` は一度だけ | B にない（`extends` のない model、その場で書いた model を含む）なら TYPE_REQ10。二度目は TYPE_REQ15 |
| `override f;`（型を書かない） | デコレータが一つ以上付いている | TYPE_REQ15（何も変えない。説明だけを変えるのも、ここに当たる） |
| `override f: T;` | T が、f の元の型から「変えられる型」（下）。T が元の型と等しいなら、デコレータが一つ以上付いている | 変えられない型は TYPE_REQ14。等しい型で何も足さなければ TYPE_REQ15 |
| `override f: never;` | デコレータも `DocComment` も付いていない | TYPE_REQ15（なくすフィールドには何も足せない） |

「B のフィールド」は、B の作った後の並び。B がなくしたフィールドは B にないので、D で同じ名前の `Field` を足せる。

### 変えられる型

元の型 O を N に変えられるのは、次のどれか。4 と 5 は再帰的に適用する。

1. N が O と等しい（型は変わらない。デコレータを足すために型も書いた場合）。
2. **広げる**: N が union（`arms`）への `ref` で、そのアームのどれかの型が O と等しい。
3. **差し替える**: N が O を継承している（上の定義。N と O が model への `ref`、または N が `scalar` への `ref` で O が `scalar` への `ref` か核の型）。
4. O が `optional(O')`、N が `optional(N')` で、O' を N' に 2〜5 で変えられる。
5. O が `array(O')`、N が `array(N')` で、O' を N' に 2〜5 で変えられる。
6. （欠番。`Record<K, V>` の値の型を変える規則だった。なくした: 「インデックスの model」）

これ以外の変更（必須を省略可能にする、省略可能を必須にする、関係のない型にする、union から元の型に戻す、など）は TYPE_REQ14。

### 循環

`extends` を辿って自分に戻れば TYPE_REQ10（位置は `extends` の後ろの名前）。循環に入った model は、元の model を持たないものとして残りの検査を続け、その本体の `Override` は重ねて報告しない。

## インデックスの model

本体にインデックスを書いた model（`model Attrs { [name: string]: string[]; }`。`main/docs/grammar.md`「model」）は、キーが決まっていない構造: キーから、値を引く。`Record<K, V>` の置き換え（決定 LANG_ADR264）。

- **キーの型**は、`string` か、元が `string` の `scalar`。違えば TYPE_REQ11。**値の型**は、どの型でもよい（`[sku: Sku]: int?;`）。入れ子にするときは、値の型に、別のインデックスの model の名前を書く。
- **フィールドを持たない。** `x.f` のパス（「式の型」）は、インデックスの model の値の先には、書けない（RES_REQ3: そのフィールドは、ない）。`for` の並びにも、`match (x by list)` の対象にも、ならない（並びではない: TYPE_REQ16、MATCH_REQ7）。配線に、キーで値を引く書き方は、ない: 引くのは、葉の op の中身。
- **ほかの model と同じに、名前で比べる。** 別の model の位置には、キーと値の型が同じでも、渡せない（「互換」の「渡せないもの」）。
- **レコードリテラルは、空（`{}`）だけが、当てはまる**（空の構造）。フィールドを書いたリテラルは、T にないフィールドなので、TYPE_REQ5（「当てはまる」）。
- **継承できない。** インデックスの model を、`extends` の元にすれば、TYPE_REQ10。`extends` を持つ model の本体に、インデックスは書けない（SYN_REQ3。`main/docs/grammar.md`「model」）。
- デコレータは、model の宣言に付ける（`for model`）。インデックスそのものには、付けられない。

この節の細部は、決定 LANG_ADR344 が決めた。

## 値を、有限に作れない型

決定 LANG_ADR276。値を、有限に作れない型の宣言は、TYPE_REQ18。`model A { a: A; }` の値は、必ず、もう一つの `A` を持つので、終わりがない。どの言語に出すかに、よらない。

**有限の値を持てるか**は、型ごとに、次の表で決まる。

| 型 | 有限の値を、持てるか |
|---|---|
| 核の型、scalar | 持てる |
| `T?`、`T[]` | 持てる（値がない。空の並び） |
| インデックスの model（「インデックスの model」） | 持てる（空の構造） |
| model（その場で書いた合成 model を含む） | 省略できないフィールドの型が、どれも持てれば、持てる |
| アームを持つ union | アームの型の、どれか一つが持てれば、持てる |
| 絞り込んだ型 `T on C.Ks` | `T` が持てれば、持てる |

- **決め方**: はじめは、どの model と union も、「持てない」とする。上の表で、「持てる」と決まるものを、変わるものがなくなるまで、「持てる」に移す。残った model と union が、有限の値を持てない型。辿る回数の上限は、置かない: 型は、宣言したものだけなので、辿る先は、宣言の数で止まる。
- **名前空間を、またぐかは、見ない**（`a.X { y: b.Y; }` と `b.Y { x: a.X; }` も、同じ理由で、持てない）。
- **有限に作れる型は、輪があっても、書ける**: `model A { a: A?; }`、`model Node { children: Node[]; }`、`union Tree { Leaf: {}; Fork: { left: Tree; right: Tree; }; }`（`Leaf` で終われる）。そういう型を、扱えないプラグインは、自分の診断で止める（基底 `go` は、型どうしが、名前空間をまたいで輪になると、GO_REQ17: `plugins/go/spec/go.hozo` の `Requirement.GO_REQ2` の「パッケージと import パス」）。
- **報告は、互いに辿り合える宣言のまとまりごとに、一つ。** 持てない型が、省略できないフィールドと、アームを辿って、互いに行き着けるまとまり（輪が、いくつ重なっていても、一つ）ごとに、TYPE_REQ18 を一つ出す。位置は、そのまとまりの中で、最初に現れる宣言の名前（その場で書いた model なら、その本体）。メッセージは、そこから、自分に戻る、いちばん短い道（フィールドとアームの名前）を示し、`Related` に、その道の上の宣言を並べる。輪に入らず、持てない型を、省略できないフィールドに持つだけの宣言（`model B { a: A; }`）には、重ねて出さない。
- **見ないもの**: 例外や効果の集合の union（値の型でない）、アームを一つも持たない union、解決できなかった型の参照（RES_REQ* が出ている）、`extends` の循環（TYPE_REQ10。「継承した model」の「循環」）。

この節の細部は、決定 LANG_ADR354 が決めた。

## 絞り込み

分類のケースが `対象 as T`（`main/docs/grammar.md`「classify」の `CaseTyping`）を持つとき、そのケースのアームの中で、対象は T の型になる。分類の側の規則（どの対象に書けるか、ケースがどう判定されるか）は `main/docs/check.md`「分類」。ここは型の規則。

### 絞り込める型

対象の型を S とする: 値の分類なら `subject` の型、op の分類ならその op の `returns`、状態の分類ならその状態の型（`State.type`）。`as` に書ける T は、次のどちらか。どちらでもなければ CLS_REQ6（`main/docs/check.md`「classify / match」）。

1. T が S に渡せる（「互換」）。
2. S から `optional` を外した型が union（`arms`）への `ref` で、T がそのアームのどれかの型と等しい。アームの型は union の位置に渡せない（「互換」の「渡せないもの」）ので、絞り込みに限って認める。

T がリテラルの型のときは、加えて、S が、その型で分けられる型でなければならない（CLS_REQ11。`main/docs/check.md`「ケースの型」）。

### 型で決まる絞り込み

S を T に絞り込むとき、当たっているかを値の型だけで判定できるものを**型で決まる絞り込み**と呼ぶ。次の三つ。

| 名前（`CaseTyping.by`） | 条件 | 当たるとき |
|---|---|---|
| `presence` | S が `optional(T)` | 値がある |
| `variant` | S が union（`arms`）への `ref` で、T がそのアームのどれかの型と等しい（T が、リテラルの型のアームでも、同じ） | 値が、型 T のアーム |
| `literal` | S から `optional` を外した型が `boolean` で、T が `true` か `false`（「リテラルの型」） | 値が、そのリテラル |

それ以外（`string` を `Email` に、`string?` を `Email` に、`Item` を `Item on Kind.Yamada` に、対象と同じ型に、など）は**述語の要る絞り込み**（`by` は `predicate`）: 型からは判定できず、そのケースの述語が真であることが根拠になる。

型の代わりに `else` を書いた `対象 as else`（残りのケース。`main/docs/check.md`「残りのケース」）は、絞り込む先の型を書かない。`by` は `else` で、当たるのは、値が、ほかのケースの型で決まる絞り込みのどれにも当たらないとき。

型の代わりに `none` を書いた `対象 as none`（ない側のケース。`main/docs/check.md`「ない側のケース」）も、絞り込む先の型を書かない。`by` は `none` で、当たるのは、値がないとき。

この節の細部は、決定 LANG_ADR378 が決めた。

### 残りのケースでの対象の型

残りのケース（`main/docs/check.md`「残りのケース」）と、`as none` のケース（同「ない側のケース」）が成り立つときの、対象の型（`CaseTyping.type`）。S は対象の型で、絞り込みは、その分類のほかのケースのもの。

| 絞り込み | 型 |
|---|---|
| `presence`（`as none` のケースは、いつもこの行） | S のまま。値がないことを表す型はない（標準の分類 `nullable` の `None` と同じ） |
| `variant` で、残りのアームがちょうど一つ | そのアームの型 |
| `variant` で、残りのアームが二つ以上 | S のまま。union の一部のアームだけを表す型はない |
| `literal` | S のまま（残りが、もう一方の真偽の値だけでも） |

残りのアームは、型が、ほかのケースが `as` に書いた型のどれとも等しくないアーム（`main/docs/check.md`「残りのケース」）。

この節の細部は、決定 LANG_ADR378 が決めた。

### アームの中の対象の型

`match` のアームの中での対象の型。アームが受けるケースの並びを Ks とする: 名前で並べたアームなら並べたケース、`else` のアームなら、ほかのアームが並べなかったケース（`main/docs/check.md`「アームが受けるケース」）。対象は、値を対象にした `match`（値の分類、op の分類、標準の分類）ならその `Atom`、状態の分類での `match (by C)` なら C の対象の状態のそれぞれ。対象の、アームの外での型を X とする。上から順に、最初に当たるもの。

1. 標準の分類で、`by nullable` の Ks が `Some` だけ → X が `optional(T)` なら T。それ以外（`None` のアーム、二つのケースを並べたアーム、`by list`）→ X のまま（空でない並びの型はない）。
2. 状態の分類で、Ks のすべてのケースがその状態の `as` を持ち、その型がすべて等しい（T とする）→ T。ただし X が T に渡せるなら X のまま。そうでなければ X のまま。`as` の型は、型を書いたケースなら書いた型、残りのケース（`as else`）と `as none` のケースなら「残りのケースでの対象の型」。
3. 値の分類か op の分類 → `case(C, Ks, B)`（`B on C.Ks`。「型の種類」の「絞り込んだ型」。決定 LANG_ADR270）。もとの型 B は、X から絞り込みを捨てた型を X′ として:
   1. `else` のアームで、Ks が二つ以上 → X′。
   2. Ks のすべてのケースが対象の `as` を持ち、その型がすべて等しい（T とする）→ T。ただし X′ が T に渡せるなら X′（既に同じか、より狭い）。`as` の型の決め方は、2 と同じ。T が、もう、絞り込んだ型（`Passed: Order as Order on Stage.Accepted;`）なら、アームの中の対象の型は、`case(C, Ks, …)` にせず、T そのもの。
   3. それ以外 → X′。

- 3 は、型を書いたケース（`Draft: Order? as Order;`）のアームにも掛かる: 対象は `Order on Life.Draft`。絞り込みを捨てて、`Order` の位置にも渡せる（「互換」の 4）。
- Ks がちょうど一つの `else` のアームは、そのケースを名前で書いたアームと同じ（3.2、3.3）: `match (user by Registration) { Unregistered => throw NotFound; else => greet(user); }` の `else` は `Registered` だけを受け、`user` は、`Registered` のアームと同じ型。
- 3.1 の `else` のアームは、Ks のすべてが同じ型の `as` を持っていても、もとの型を変えない: `else` は、どのケースかを書いていないので、ケースを足したときに、アームの中の、もとの型が黙って変わらないようにする。変わるのは、受けるケースの並びだけで、分類にケースを足せば、並びが広がり、足りていた呼び出しが、渡せなくなる（TYPE_REQ4、MATCH_REQ4。黙って通ることはない）。
- X が、もう、別の分類で絞り込んだ型のとき、前の絞り込みは、残らない（3 は、絞り込みを捨てた X′ から作る）。二つの分類の絞り込みを、同時に持つ型は、ない: `order: Order on Stage.Accepted` を、`match (order by Urgency)` のアームの中で、`Order on Stage.Accepted` の引数に、渡せない（MATCH_REQ4）。渡すなら、`match` の外で渡すか、別の `val` に受けてから `match` する。二つの絞り込みを同時に持てるようにするか（未決: #269）。
- 残りのケースだけのアームは、3.2 の `as` の型が、絞り込みが `presence` なら X のまま、`variant` で残りのアームがちょうど一つなら、そのアームの型になる（「残りのケースでの対象の型」）。
- 絞り込みが掛かるのは、アームの本体（アームのブロックなら、ブロックの中のすべての文）の中の、対象と同じ `Atom`（同じ `val`・`for` の変数・引数・状態を指し、パスが等しいもの）と、それを先頭に持つ、より長いパス（`session.token`）。より長いパスの型は、絞り込まれた型から「式の型」の規則で辿る（`case` は `of` に戻してから）。呼び出しの引数のレコードリテラルの中の値にも掛かる。
- 対象が名前でない `Atom`（リテラル、レコードリテラル、`none`）なら、絞り込みは何にも掛からない。
- `bind` で埋まる位置（`Call.bound`）には掛からない。
- 状態を対象にした絞り込み（対象の `Atom` が状態、または `match (by C)`）では、アームの中のその状態の名前は、`match` が読んだ値を指す。
- 絞り込まれた型は `Match.arms[].narrowed`（`plugins/language/docs/ir.md`「配線」）に置く。

この節の細部は、決定 LANG_ADR349 が決めた。

### ケースが分かっている値

配線の値（`Atom`）が、分類 C の**ケース Ks にあると分かっている**のは、その値の型が `case(C, Ks, …)` のとき。道は、型の一つだけ（決定 LANG_ADR270）。行の引数を絞り込んだ効果を呼べるかも、これで決まる（`main/docs/check.md`「行の遷移」の「呼ぶ側」）。

- その型を持つのは、`match (x by C)` のアームの中の対象（「アームの中の対象の型」の 3）と、その型を書いた `val`、`for` の変数、引数（`fn f(order: Order on Stage.Accepted)`）。
- より長いパス（`shipment.order`）や、対象から作った別の値（葉の op の戻り値）は、型が `case(C, …)` でなければ、分かっていない。検査器は、配線の行をまたいで値を追わない。
- アームのブロックの中の `match` のアームでは、外のアームの絞り込みの上に、内側のアームの絞り込みを重ねる。同じ対象なら、内側の型（「アームの中の対象の型」の 3 は、外の絞り込みを捨てた型から作る）。

## 式の型

| 式 | 型 |
|---|---|
| `val` の名前 | 下の「val の型」 |
| `for` の変数（`for (val v of 並び)`） | 並びの型が `list<T>` なら `T`。`list` でなければ（`optional` の並びを含む）TYPE_REQ16 |
| 引数名 | 引数の型 |
| 状態の名前（今の名前空間の状態。`main/docs/resolve.md`「手続き」） | その状態の型（`State.type`）: `list<T>` は `T[]`、`nullable<T>` は `T?`、`single<T>` は `T` |
| フィールド参照 `x.f` | x の型が model への `ref` なら、そのフィールドの型。x の型が `optional(model)` なら `optional(フィールドの型)`。それ以外は RES_REQ3。x は `val`・`for` の変数・引数・状態のどれでもよい |
| リテラル | リテラルの型 |
| `none` | `none` の型 |
| 並びのリテラル | 下の「並びのリテラル」 |
| `a ?? b` | 下の「??」 |
| 列挙のアームの値（`Status.NotFound`。決定 LANG_ADR415） | そのアームのリテラルの型（`404` と書いたのと同じ）。アームの型がリテラルの型でないアーム（`Pet.D`）は、値がないので、書けない（RES_REQ9） |
| `ambient` の名前（決定 LANG_ADR416） | 宣言の型。フィールド参照は、ほかの値と同じ |
| 受けた例外の値 `e.f`（決定 LANG_ADR417） | `e` でありうる例外の、どれもが、形に持つフィールド `f` の型（`main/docs/check.md`「例外を受ける」）。`e.f.g` は、ほかの値のフィールド参照と同じ |
| レコードリテラル | 当てはめる先が決まるまで未定。引数の位置、`return` の位置、型を書いた `val` に入れる位置（`val x: T = { … }`、`x = { … }`、`xs collect { … }`。当てはめる先は、「val の型」の 1）、`match` のアーム（下の「match の型」の 5・6）で決まる。位置が決まらない（型を書かない `val x = { ... }`）なら TYPE_REQ7 |
| op の呼び出し | 呼び出した op の `returns`。なければ（void）「値がない」（WIRE_REQ2 で区別する）。`never` なら「返らない」 |
| `read` の呼び出し（`userByEmail(email)`） | その `read` の結果の型（`Read.returns`） |
| 効果の呼び出し（`effect` の宣言、直に呼ぶ `状態.操作(…)`） | 「値がない」 |
| `throw E`、`throw E(…)`（アームの本体、アームのブロックと `catch` のブロックの最後の文） | 「返らない」 |
| `match` | 下の「match の型」 |

アームの中では、対象の型は「絞り込み」の「アームの中の対象の型」。

「返らない」式は、どの型の位置の `return` にも書ける（`return unauthorized();`、すべてのアームが `throw` の `return match ...`）。`val` には受けられず（`=`、`collect` も）、文として書けるのは、本体（いちばん外のブロック）と、`catch` のブロックとアームのブロックの最後だけ（WIRE_REQ2、WIRE_REQ9。`main/docs/check.md`「配線」）。

### 並びのリテラル

並びのリテラル（`[a, b]`。決定 LANG_ADR304、LANG_ADR418）の型。

1. **当てはめる先があれば**、その型。当てはめる先は、レコードリテラルと同じ位置（引数、`return`、型を書いた `val` に入れる式、レコードリテラルのフィールドの値、並びのリテラルの要素、`??` の右）で決まる。先の型は `T[]` か `T[]?` で（でなければ、その位置の診断: TYPE_REQ4、TYPE_REQ3、TYPE_REQ16）、要素を、一つずつ、`T` の位置に置く（「互換」の 16）。
2. **当てはめる先がなければ**（型を書かない `val`、`for` の並び、`match` の対象、`??` の左）、要素の型を、「match の型」の 5、6、7 と同じにそろえた型 `T` の、`T[]`（6 は、リテラルの要素に当てる: 絞り込んだ `string on C.A` の値と、リテラル `"x"` の並びは、`string[]`。決定 LANG_ADR486）。型が決まらない並び（空の並び、レコードリテラルと `none` だけの並び、要素の型がそろわない並び）は、TYPE_REQ7。

### ??

`a ?? b`（決定 LANG_ADR414）の型。

1. `a` の型は、省略可能な型 `T?`。分類で絞り込んだ型（`T? on C.K`）なら、絞り込みを捨てた型で見る（式の型は、その絞り込みを持たない。決定 LANG_ADR482）。省略可能な型でなければ TYPE_REQ22。
2. `b` は、`T` か `T?` の位置に渡せる（レコードリテラルと並びのリテラルは、`T` に当てはめる）。どちらにも渡せなければ TYPE_REQ22。
3. 式の型は、`b` が `T` に渡せれば `T`、そうでなければ（`b` が `T?` の値か `none`）`T?`。
4. `a ?? b ?? c` は `a ?? (b ?? c)` で、`(b ?? c)` の型を、`b` の型として読む。

### val の型

`val`（`main/docs/check.md`「値の入れ物」）の型は、宣言に書いた型か、入れる式の型。書いた型に渡せない式と、型を書かない `val` に入る、型の等しくない式は TYPE_REQ16。

1. **型を書いた `val`**（`val x: T;`、`val x: T = 式;`）の型は、T。
   - 値と一緒の宣言と、値を入れる文（`x = 式;`）の式の型は、T に渡せる（「互換」）。レコードリテラルは、T に当てはめる。
   - 集める文（`x collect 式;`）があれば、T は `list<U>` で、式の型は、U に渡せる。レコードリテラルは、U に当てはめる。
2. **型を書かない `val`** の型は、入れる式の型。入る式がいくつかあれば、どの式の型も等しく、式の型から、別の型を導かない。
   - 値と一緒の宣言（`val x = 式;`）と、値を入れる文なら、その式の型。レコードリテラルは、当てはめる先がないので TYPE_REQ7。`none` は、型が決まらないので TYPE_REQ23（決定 LANG_ADR477）。
   - 分かれ道（`match` のアーム、`try` と `catch`。`main/docs/check.md`「値の入れ物」の「代入が済んでいるか」）の別々の道が、値を入れる文を持つなら、道ごとの式の型は、等しい（「等しい」。リテラルの式の型は、そのリテラルの型。渡せるだけでは、足りない: `T` と `T?`、`T on C.A` と `T on C.B`、`"a"` と `"b"` は、等しくない）。等しくなければ TYPE_REQ16: `val` の型を、道ごとの式の型から導かないので、`val` に型を書く（決定 LANG_ADR478）。道ごとに、値の違うリテラルを入れる形（`true` と `false`、`1` と `2`）も、同じに断る: 値を入れた `val` は、リテラルの型を持つ（決定 LANG_ADR483）。
   - 集める文なら、`list<U>`。U は、集める式の、要素としての型: 式の型。ただし、リテラルの式は、対応する核の型（`"a"` も `"b"` も `string`、`true` も `false` も `boolean`。当てはめる先のない「並びのリテラル」の要素と同じ）。その `val` に集める文がいくつかあれば、要素としての型は、どれも等しい（「等しい」。渡せるだけでは、足りない: `T` と `T?`、`1`（`int`）と `1.5`（`float`）、リテラルの式 `"a"`（`string`）と、リテラルの型 `"a"` の値は、等しくない）。等しくなければ TYPE_REQ16: `val` に型を書く（`val xs: T[];`。決定 LANG_ADR479）。レコードリテラルは TYPE_REQ7。`none` は、ほかに何を集めていても TYPE_REQ23（決定 LANG_ADR480）。
3. 値を入れる文も、集める文もない、空の `val` は、型が決まらない（WIRE_REQ12）。

- `val` を読めるのは、代入が済んだ後（WIRE_REQ10）なので、読む所では、型は、決まっている。
- 絞り込んだ型（`case(C, Ks, T)`）の式を入れた `val` は、その型を持つ（「ケースが分かっている値」）。

この節の細部は、決定 LANG_ADR335 が決めた（決定 LANG_ADR479 が一部を直した）。

### match の型

1. アームごとに本体の型を決める: `Call` は呼び出しの型（op、`read`、効果のどれでも、上の表）、`Atom` はその型（そのアームの絞り込みを掛けた後）、`Throw` は「返らない」。アームのブロック（`ArmBlock`）は、最後の文が `return 式;` なら、その式を本体と見て、この 1 を当てる（`Atom` なら、リテラル、レコードリテラル、`none` も、5 と 6 で同じに扱う。式が `match` なら、その `match` の型）。最後の文が `throw` の文か、「返らない」式の文なら「返らない」。どちらでもなければ（文としての `match` のアーム）「値がない」（`main/docs/check.md`「値を返すアーム」）。
2. 「返らない」アームを除く。一つも残らなければ、`match` の型は「返らない」。
3. 残りに値のある本体（値のある呼び出し、`none` 以外の `Atom`）が一つもなければ（「値がない」と `none` だけなら）、`match` の型は「値がない」。
4. 値のある本体と「値がない」が混ざれば TYPE_REQ8。
5. そろえる型 T を決める。上から順に、最初に当たるもの。
   1. 型の決まった本体（値のある呼び出し、名前の `Atom`）があれば、それらの型のうち、ほかのすべてが渡せる型（「互換」。等しい型は一つと数え、複数あればアームの順で最初のもの）。そういう型がなければ、それぞれの型から絞り込みを捨てた型で、同じことをする（`T on C.A` と `T on C.B` のアームは `T` にそろう）。型が並びなら、要素の絞り込みも捨てる（`list<T on C.A>` と `list<T on C.B>` のアームは `T[]` に。要素が並びなら、その要素にも。省略可能な型の中の絞り込みは、捨てない。決定 LANG_ADR487）。それでもなければ TYPE_REQ8。
   2. リテラルの本体があり、リテラルの種類がすべて同じなら、対応する核の型（`string` / `int` / `float` / `boolean` / `duration`）。種類が混ざれば TYPE_REQ8（`int` と `float` も別の種類）。
   3. レコードリテラルと `none` しかなく、`match` が `return` の式なら、op の `returns` から `optional` を外した型。型を書いた `val` に入れる式（「val の型」の 1）なら、その当てはめる先の型から `optional` を外した型。どちらでもなければ TYPE_REQ7。
6. リテラルとレコードリテラルの本体は、T に渡せること（規則 9・10。レコードリテラルは T に当てはめる）。型の決まった本体から決めた T（5.1）が、絞り込んだ型 `U on C.K`（`case(C, Ks, U)`）で、渡せない本体があれば、T を、絞り込みを捨てた型 U に替えてから、確かめる（リテラルとレコードリテラルは、絞り込んだ型の位置に渡せない。決定 LANG_ADR481）。T（5.1）が、要素が絞り込んだ型の並び（`list<U on C.K>`）のときも、同じ: 渡せない本体（型の決まらない並びのリテラル `[none]` も）があれば、T を、要素の絞り込みを捨てた並び `U[]` に替えてから、確かめる（要素が並びなら、その要素にも。並びのリテラルそのものの型は、変わらない。決定 LANG_ADR485）。op の `returns` か、書いた型から決めた T（5.3）は、替えない。それでも渡せなければ、そのアームの位置に TYPE_REQ8（T が `scalar` でリテラルを渡したなら TYPE_REQ1）。
7. `match` の型を、T と、`none` の本体があるかで決める。上から順に、最初に当たるもの。
   1. `none` の本体がなければ、T。
   2. T が `optional` なら、T。
   3. T が、絞り込んだ `optional`（`U? on C.K`。`case(C, Ks, optional(U))`）なら、絞り込みを捨てた `U?`。`none` のアームを通った値が、ケース `K` にあるとは言えない（決定 LANG_ADR484）。
   4. どれでもなければ、`optional(T)`。
8. **受ける側の型が union の位置**（決定 LANG_ADR306、LANG_ADR420）: `match` が、`return` の式か、型を書いた `val` に入れる式（宣言の式、値を入れる文、集める文の要素）で、その型 P（から `optional` を外した型）が、アームを持つ union への `ref` なら、5〜7 を使わない。1〜4 の後、値のある本体を、一つずつ、P の位置に渡す（「互換」の 1〜14。どのアームに入るかは、本体ごとに決まる: IR の `MatchArm.arm`）。渡せなければ、その本体の位置に、その位置の診断（`return` なら TYPE_REQ3、`val` なら TYPE_REQ16、二つ以上のアームに当たれば TYPE_REQ19）。`match` の型は P。

5.1 は、すべての型が等しければその型になる（今までの規則と同じ結果）。`T` と `T?` のアームは `T?` に、絞り込んだ `case(C, [A], T)` と `T` のアームは `T` にそろう。絞り込んだ `string on C.A` のアームと、リテラル `"none"` のアームは、6 で `string` にそろう。

## 呼び出しの引数

配線の呼び出し（`main/docs/grammar.md`「配線」の `Call`）と、アームの本体の `throw E(…)` の引数は、呼び出し先の引数の並びに、位置で対応付ける。呼び出し先と、その引数の並び:

| 呼び出し先 | 引数の並び |
|---|---|
| op | `Op.params` |
| `read` | `Read.params` |
| 効果（`effect` の宣言） | `Effect.params` |
| 直に呼ぶ組み込みの効果（`状態.操作(…)`） | `main/docs/check.md`「直に呼ぶ組み込みの効果」の表: 値を取る操作は、型が状態の要素の型（`State.element`）の引数一つ（IR での名前は `value`）。`nullable` の `delete` は引数なし |
| `throw E(…)` | `Exception.params` |

どの呼び出し先でも、同じ規則で確かめる。

- 渡した値の数が引数の数を超えれば TYPE_REQ4（位置は、超えた最初の値）。
- 値の型が、対応する引数の型に渡せなければ TYPE_REQ4（「互換」。`scalar` の位置に核の型の値なら TYPE_REQ1。アームの中の対象をそのまま渡していれば MATCH_REQ4。`main/docs/check.md`「classify / match」）。
- 省略可能でない引数に値が渡されていなければ BIND_REQ4（`main/docs/check.md`「必須の入力」）。`bind` で埋まるのは op の引数だけ。
- レコードリテラルは、引数の型の model に当てはめる（「当てはまる」）。

## デコレータの引数

`Application.args` の値が `Param.type` に合うかの規則。`main/docs/resolve.md` で種類が決まった後に適用する。

- `any <種類>` は、その種類の宣言なら、どれでも、を受ける型（`any` は「どれでも」。`main/docs/grammar.md`「decorator の宣言」）。
- 一つの引数に `A | B` と渡した値（`refs`）は、その場で書いた union で、「A か B」（`main/docs/grammar.md`「デコレータの適用」）。名前を付けた union を渡したときと、同じに数える: どちらも、要素の並びに開く。

| `ParamType` | 受け付ける `ArgValue` |
|---|---|
| `type` の `Type` | `literal` で、リテラルの型が渡せるもの（`scalar` の位置には渡せない。TYPE_REQ1）。`list` は `array` の位置に。`ref` で op の引数（`$param:`。`main/docs/resolve.md`「手続き」1.3）なら、その引数の型が渡せること |
| `any exception` | `ref`（例外）、`refs`（その場で書いた、例外の union）、`ref`（`set` のユニオンで要素が例外。展開して `refs` にする） |
| `any effect` | `ref`（効果）、`refs`、ユニオン（同上） |
| `any effect on s.op` | 上のうち、すべての効果の宛先（`Effect.target`）が組み込みの効果で、その `state` が `s`、`operation` が `op` のもの。遷移の効果や、違う状態・操作なら DEC_REQ7 |
| `any state` | `ref`（状態） |
| `any op` | `ref`（op） |
| `any model` | `ref`（model） |
| `any variant` | `variant` |
| `any` の後ろの、分類のケース（`main/docs/grammar.md`「decorator の宣言」の `CaseKind`） | `case`（分類のケース。`Actor.Customer`）。絞りは、`of` の後ろ（`main/docs/grammar.md`「decorator の宣言」）。分類の名前（`any case of Actor`）なら、その分類のケース。型（`any case of Order`、`any case of never`）なら、値の分類で、対象の型が、その型と等しいもの（「型」の「等しい」）のケース: `of never` は、対象のない分類（`main/docs/check.md`「分類」の「対象のない分類」）。`any case` と `any case of any` は、どの分類のケースでも。合わなければ DEC_REQ7 |
| ユニオンへの `ref`（`error: ApiError`） | `ref` で、そのユニオンの `members` に含まれる例外か効果。`refs` なら全要素が含まれる。含まれなければ DEC_REQ7 |

引数の数と名前:

- 必須の `Param` が渡されていなければ DEC_REQ11。
- 宣言にない引数名、または位置で渡した引数が `Param` の数を超えれば DEC_REQ11。
- 宣言が**残りの引数**（`Param.rest`。`main/docs/grammar.md`「decorator の宣言」の `RestParam`）を持てば、ほかの `Param` の数を超えて位置で渡した値は、書いた順に、残りの引数の値になる（0 個でもよい。`Application.args` では一つの `list`。`plugins/language/docs/ir.md`「デコレータの適用」）。値は一つずつ、残りの引数の `ParamType` で上の表を当てる。残りの引数に名前で渡せば DEC_REQ11。
- 同じ引数に二度渡せば DEC_REQ11。

この節の細部は、決定 LANG_ADR338 が決めた。

## 診断

この見出しの診断の、エラーコードと条件と重さの持ち主は、`main/spec/diagnostics/rule.hozo` の分類 `hozo.diagnostics.Rule` の、要求のケースと、断り方の例外。

前の ID の TYPE-13（今のコードは、ない: `main/docs/diagnostics.md`「前の ID」）は、なくなった。「既定値のリテラルがフィールドの型（`scalar` なら元の型）に渡せない」という規則で、フィールドの既定値を言語からなくした（`main/docs/grammar.md`「決めたこと」）ときになくなった。

この節の細部は、決定 LANG_ADR339、LANG_ADR346、LANG_ADR376、LANG_ADR381 が決めた。
