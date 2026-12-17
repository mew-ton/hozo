# Hozo の文法

## この文書が決めること

`.hozo` の字句と構文を決める。パーサー（`main/internal/syntax`）とシンタックスハイライトの文法（`editors/vscode/syntaxes/`）はこの文書から書く。構文の意味（何が正しい宣言か）の持ち主は、この文書が節ごとに名指しする文書（`main/docs/check.md`、`main/docs/types.md`、`main/docs/resolve.md`）。この文書で決めた構文上の判断と理由は「決めたこと」にまとめる。

記法は EBNF。`=` で定義、`|` で選択、`[ ]` は省略可、`{ }` は 0 回以上の繰り返し、`" "` は終端記号、`( )` はまとまり。

## 字句

### 空白とコメント

空白と改行は区切りとしてだけ意味を持つ。文の終わりは `;` で、改行では終わらない。

```
LineComment  = "//" { 改行以外の文字 } ;
BlockComment = "/*" { "*/" 以外 } "*/" ;              (* 入れ子にできない *)
DocComment   = "/**" { "*/" 以外 } "*/" ;
```

`LineComment` と `BlockComment` は捨てる（§3.4「`//` と `/* ... */` はただのコメントで、IR に入らない」）。`DocComment` は字句として残し、直後の宣言・フィールド（`override` のメンバーを含む。「model」）・ユニオンのメンバー・分類のケースに付く（§3.4「直後の宣言の『説明』として IR に入る」）。付く先がない `DocComment` は構文エラー（「決めたこと」）。

### 識別子

```
Ident         = ( 英字 | "_" ) { 英字 | 数字 | "_" } ;
QualifiedName = Ident { "." Ident } ;
FieldName     = Ident | 予約語 ;
Path          = Ident { "." FieldName } ;
DecoratorName = Ident | 予約語 ;
DecoratorRef  = [ QualifiedName "." ] DecoratorName ;
```

- 英字と数字は ASCII に限る（「決めたこと」）。予約語は `Ident` にならない。
- `FieldName` はフィールド名を書く位置の名前で、予約語も書ける（`op: string;`、`{ op: x }`、`res.op`）。使う位置は、model のフィールド（「model」の `Field`。その場で書く model も同じ）、`override` の後ろの名前（「model」の `Override`）、インデックスの model のキーの名前（「model」の `Index`。決定 LANG_ADR259）、レコードリテラルのキー、値のパスの二つ目以降の要素（「配線」）。理由は「決めたこと」。
- `DecoratorName` はデコレータの名前を書く位置の名前で、予約語も書ける（`decorator effects(…)`、`decorator default(…)`）。`DecoratorRef` はデコレータを指す位置の名前で、最後の要素にだけ予約語を書ける（`@http.default`。同じ名前空間の中なら `@effects(…)`）。使う位置は、デコレータの宣言の名前、適用の `@` の後ろ、別名の `=` の後ろ（「decorator の宣言」）、ドキュメンテーションコメントの `@see` の後ろ。理由は「決めたこと」。
- `Path` は値を書く位置の名前。先頭は束縛か引数か状態の名前（`Ident`）、残りはその値のフィールド名。構文木の形は `QualifiedName` と同じ。何を指すかは `main/docs/resolve.md`「手続き」。
- 字句解析は、先頭が予約語でなければ `.` で続く要素を予約語も含めて一つの字句にまとめ、`QualifiedName` か `Path` かは構文解析が位置で決める。`QualifiedName` の位置で二つ目以降の要素が予約語なら構文エラー。`DecoratorRef` の位置では、最後の要素だけが予約語でよく、要素が一つで予約語のとき（`@effects`）は、その予約語の字句をそのまま名前として読む。

### 予約語

構文の骨になる語を予約する。宣言の頭、宣言やフィールドの前に置く修飾、節の頭、文の頭、リテラル。予約語は `Ident` の位置（デコレータを除く宣言の名前、引数の名前、束縛の名前、名前空間や型の名前の要素、呼び出す op・`read`・効果の名前）には書けず、`FieldName` と `DecoratorName` の位置にだけ書ける（「識別子」）。

| 種類 | 語 |
|---|---|
| 宣言の頭 | `namespace` `model` `scalar` `union` `state` `fn` `op` `exception` `effect` `read` `classify` `decorator` `bind` `ambient` |
| 修飾 | `export` `override` |
| 節の頭 | `extends` `of` `on` `to` `by` `for` `as` `effects` `reads` `throws` `calls` `prevents` `keeps` `catches` `recovers` `halts` `ignores` `any` `case` |
| 文の頭と値 | `val` `return` `match` `disjoint` `collect` `default` `else` `none` `throw` `try` `catch` |
| リテラル | `true` `false` |

`fn` は、関数の宣言の頭。型の位置に書けるのは、一か所だけ: 本体のある `decorator fn` の、最初の引数（包んだ関数の引数。「デコレータの本体」）。`read` と `effect` は、その前に書く、関数の種類の語（「関数の宣言」）。`op` は、種類の名前で、宣言の頭には書かない: 書くのは、デコレータの宣言の、付ける先の並び（`for model, state, op`）と `any op`（「decorator の宣言」）。関数に付けるデコレータの宣言の頭は、`decorator fn`（同）。

`for` と `of` は、節の頭（デコレータの宣言の `for`、`classify` の `of`）のほかに、配線の繰り返し（「配線」の `For`）の頭にも書く、同じ字句。`case` は、デコレータの宣言で、分類のケースを言う語（「decorator の宣言」の `CaseKind`）。`calls` は、op の `calls` 節（「op」）と、デコレータの宣言の `implicit calls` 節（「decorator の宣言」）の頭（決定 LANG_ADR430、LANG_ADR444）。

`default` は、どの生成規則も使わない予約語: 書けるのは `FieldName` と `DecoratorName` の位置（`@http.default(1)`）だけ。予約したままにする理由は「決めたこと」。

**核の型と形の名前は、予約語ではない**（決定 LANG_ADR259）。`string` `boolean` `int` `float` `datetime` `date` `time` `duration` `unknown` `void` `never` `list` `nullable` `single` の 14 語は、はじめから宣言されている、型の名前で、字句としては `Ident`。型の位置でだけ、その型になり（「型」）、名前の位置（引数、`val`、関数、状態、名前空間の要素）には、ふつうの名前として書ける（`fn f(date: date)`、`val time = …`、`fn list()`）。同じ名前の型と分類は、宣言できない（`main/docs/resolve.md`「診断」の RES_REQ7）。

次の語は予約しない。決まった位置でだけ意味を持ち、それ以外では `Ident` になる（文脈キーワード）。

| 語 | 位置 |
|---|---|
| `outer` | デコレータの宣言の節の頭（`outer throws …`。「decorator の宣言」）。直後が `throws` のときだけ、この意味 |
| `implicit` | 宣言の頭で、直後が `fn`、`read`、`effect`、`decorator` のとき（`implicit fn`、`implicit read fn`、`implicit effect fn`、`implicit decorator fn`）と、デコレータの宣言の節の頭で、直後が `calls` のとき（`implicit calls …`）（決定 LANG_ADR430、LANG_ADR281） |
| `field` `variant` `param` | デコレータの `for` の対象（`field`、`param`。決定 LANG_ADR281）と `any` の種類（`variant`）。`for` の対象の `effect` と `read` は予約語（宣言の頭）で、その位置でも同じ字句 |
| `post` `put` `delete` | `effect ... on 状態.操作`、`any effect on 状態.操作`、`effects` の要素に直に書く `状態.操作`（「op」）、配線で直に呼ぶ `状態.操作(…)`（「配線」）、`calls` の要素に直に書く `状態.操作`（「op」）の操作 |

`@repeatable`、`@entry`、`@hint` は予約語でもデコレータの宣言でもなく、核の印。デコレータの宣言の上にだけ書ける（「decorator の宣言」）。`@extern` も核の印で、op の宣言の上にだけ書ける（「op」。決定 LANG_ADR444）。

`reads` `read` `as` `never` `throw` `override` `export` の七つは仮の綴りで、後で別の語に変えうる（「決めたこと」）。`is` と `omit` は予約語ではない（`model A is B omit …` をなくしたときに外した。「model」）。`const` も予約語ではない（配線の束縛を `val` に替えたときに外した。「配線」）。

### リテラル

```
String   = Quoted | TextBlock ;
Quoted   = '"' { '"' と "\" 以外の文字 | Escape } '"' ;
TextBlock = '"""' { 空白 } 改行 { 中身の行 改行 } 字下げ '"""' ;
Escape   = "\" ( '"' | "\" | "n" | "t" | "r" ) | "\u{" 16進数 { 16進数 } "}" ;
Int      = [ "-" ] 数字 { 数字 } ;
Float    = [ "-" ] 数字 { 数字 } "." 数字 { 数字 } ;
Bool     = "true" | "false" ;
Duration = 数字 { 数字 } ( "ms" | "s" | "m" | "h" | "d" ) ;
Literal  = String | Int | Float | Bool | Duration ;
```

`TextBlock`（字句）は、複数行の文字列（決定 LANG_ADR295）。`Quoted` と同じ `String` で、型も、書ける位置も、同じ（デコレータの引数、配線の値、リテラルの型）。値の作り方:

- 開きの `"""` の後ろは、空白だけで、行が終わる。値は、次の行から始まる。
- 閉じの `"""` は、行の頭から、空白（スペースとタブ）だけを前に置いて、書く。その空白が、**字下げ**。
- 中身の行は、どれも、字下げと同じ文字の並びで始まる。値は、各行から字下げを取り除き、行の間を改行（`\n`）でつないだもの。閉じの `"""` の前の改行は、値に入らない。空白だけの行は、字下げより短くてよく、空の行になる。
- 字下げで始まらない、空白だけでない行があれば、構文エラー。開きの `"""` の後ろに、空白のほかの文字があっても、行の途中に、エスケープしない `"""` があっても、構文エラー。閉じないまま、ファイルが終わっても、構文エラー。
- 中身では、`Escape` が、`Quoted` と同じに効く。`"` と `""` は、そのまま書ける。`"""` を値に入れるときは、`\"""` と書く。改行の `\r\n` は、`\n` として読む。

```
@adr.context("""
  一行目。
    字下げを残した行。
  三行目。
  """)
```

値は `一行目。\n  字下げを残した行。\n三行目。`。説明のコメントの中のタグ（「ドキュメンテーションコメント」）は、そのまま残る。タグと `TextBlock` の引数は、同じ意味の、二つの書き方。

`Duration`（字句）は、時間の長さのリテラル（`5m`、`30s`）で、型は、核の型 `duration`（「型」）。単位の選び方と、`datetime`、`date`、`time` のリテラルがないことは「決めたこと」。

### 記号

```
"{" "}" "(" ")" "[" "]" "<" ">" ":" ";" "," "." "=" "?" "|" "@" "*" "**" "=>" "->" "..."
```

`T[]` の `[]` は `"["` `"]"` の並び。`**` は `bind` の対象（§5.3 `server.**`）でだけ、`...` はデコレータの宣言の残りの引数（「decorator の宣言」）でだけ使う。

## ファイルと宣言

```
File = { Decl } ;

Decl = [ DocComment ] { Decorator } Declaration
     | [ DocComment ] NamespaceDecl
     | BindDecl ;

Declaration = ModelDecl | ScalarDecl | UnionDecl | StateDecl | OpDecl
            | ExceptionDecl | EffectDecl | ReadDecl | ClassifyDecl | DecoratorDecl
            | AmbientDecl ;

NamespaceDecl = "namespace" QualifiedName "{" { Decl } "}" ;
```

- `namespace` の外の宣言はグローバル（§3.2）。
- `namespace server.admin { }` と `namespace server { namespace admin { } }` はどちらも書ける（§3.2）。同じ名前の `namespace` は何度でも書ける。
- デコレータはどの `Declaration` の前にも書けるが、付けられる対象はデコレータ宣言の `for` で決まる（DEC_REQ1）。宣言のほか、フィールド（「model」）と分類のケース（「classify」）にも付けられる。
  - `namespace` と `bind` には付けられない（文法で閉じる。`namespace` の理由は「決めたこと」、将来の拡張方針は決定 LANG_ADR281 / 作業 #265）。
- `DocComment` → デコレータ → 宣言の順（§3.4）。デコレータの後ろに `DocComment` は置けない。
- **`export` を書ける宣言は 3 種類**: op（種類を書かない `fn`）、型宣言（`model`・`scalar`・`ambient scalar`・`union`・`exception`・`classify`）、デコレータ宣言（3 形式すべて。「decorator の宣言」）。
  - `DocComment` とデコレータ（デコレータ宣言なら核の印）の後ろ、宣言の先頭語（`fn`、`model`、`decorator`、`ambient` 等）の直前に 1 回だけ書く（例: `export model User { … }`、`@repeatable export decorator fn traced();`、`export ambient scalar Element;`）。
  - それ以外の宣言（`state`、`read fn`、`effect fn`、`ambient` の値、`namespace`、`bind`）に付ければ構文エラー（SYN_REQ3）。意味は `main/docs/check.md`「export」。

### デコレータの適用

```
Decorator = "@" DecoratorRef [ Args ] ;
Args      = "(" [ Arg { "," Arg } ] ")" ;
Arg       = [ Ident ":" ] ArgValue ;
ArgValue  = ArgTerm { "|" ArgTerm }
          | "[" [ ArgValue { "," ArgValue } ] "]" ;
ArgTerm   = Literal | QualifiedName ;
```

- 位置で渡す引数（`@http.status(401)`）と名前で渡す引数（`@http.header(name: "Authorization")`）を混ぜられる（`@browser.page.route("/orders", from: query, onInvalid: transitionToOrders)`）。名前で渡す引数の後ろに位置で渡す引数は書けない（「決めたこと」）。
- `ArgTerm` の `|` は、一つの引数に渡す、その場で書いた union（`http.NetworkError | http.ServerError`: 「このどれか」。§11.2。決定 LANG_ADR259）。名前を付けた union（`union U { A; B; }`）を渡すのと、同じ意味。引数の並びの `,` は引数を区切るので、一つの引数の中の union は `|` で書く（節の並びの区切りは `,`。「op」）。`[ ]` はリスト（`["orders", query]`。§11.1）。
- `QualifiedName` が何を指すか（宣言、op の引数、デコレータの引数、ユニオンのアーム、分類のケース）は名前の解決が決める。分類のケースは、分類の名前に続けて書く（`@prd.usecase.of(Actor.Customer)`）。
- 宣言が残りの引数（「decorator の宣言」の `RestParam`）を持つデコレータには、ほかの引数の数を超えて位置で渡した値が、書いた順に、残りの引数に入る（`decorator effects(...targets: any effect)` に `@effects(createOrder, notifyUser)`）。0 個でもよい。残りの引数には、名前では渡せない（DEC_REQ11。`main/docs/types.md`「デコレータの引数」）。

### model

```
ModelDecl   = [ "export" ] "model" Ident [ "extends" QualifiedName ] ModelBody ;
ModelBody   = "{" ( { Member } | Index ) "}" ;
Member      = Field | Override ;
Index       = "[" FieldName ":" Type "]" ":" Type ";" ;
Field       = [ DocComment ] { Decorator } FieldName ":" Type ";" ;
Override    = [ DocComment ] { Decorator } "override" FieldName [ ":" ( Type | "never" ) ] ";" ;
```

- 省略可能なフィールドは型の `?` で書く（`token: Token?`）。名前に `?` を付ける書き方はない（「決めたこと」）。
- フィールドに既定値は書けない（`page: PosInt = 1`。なくした書き方。「決めたこと」）。パーサーは、型の直後に `=` が来たら、値がないときに何を入れるかは境界のデコレータで言うこと（`@http.default(1)`、`@cli.default(1)`）をメッセージで示して SYN_REQ3 にする。
- `extends` を持つ model は、既存の model を継承した別の型（`model PublicUser extends User { override hash: never; }`）。本体が空でもよい（`model Admin extends User { }`）。何を受け継ぎ、本体に何を書けるかは `main/docs/types.md`「継承した model」。
- `Override` は、元の model のフィールドに触れるメンバー。形は三つ。

  | 形 | 意味 |
  |---|---|
  | `@db.key override id;` | 型を変えず、デコレータを足す |
  | `override status: StatusOrPending;` | 型を変える（変えられる形は `main/docs/types.md`「継承した model」） |
  | `override hash: never;` | そのフィールドをなくす: 入る値が一つもない型（`never`）にするので、フィールドがない（`main/docs/types.md`「型の種類」の「never」） |

- メンバーの頭（`DocComment` とデコレータの後ろ）の `override` は、直後が `:` ならフィールドの名前（`override: string;`。`FieldName` は予約語も書ける）、そうでなければ `Override` の頭。`override override: never;` は、`override` という名前のフィールドをなくす。
- `Override` は文法ではどの `ModelBody` にも書けるが、`extends` のない model と、その場で書く model（「union」）には元の model がないので、検査でエラーになる（TYPE_REQ10。`main/docs/types.md`「診断」）。
- `Index` を書いた model は、**インデックスの model**: キーが決まっていない構造で、キーから、値を引く（`model Attrs { [name: string]: string[]; }`。決定 LANG_ADR259）。`[` の後ろの名前は、キーが何かを言う、説明のための名前（JSON にも、生成するコードにも、出ない）で、予約語も書ける（`model Seams { [decorator: string]: string; }`。`FieldName`）。型の規則は `main/docs/types.md`「インデックスの model」。
- 本体に書けるのは、`Member` の並びか、`Index` 一つの、どちらか。`Index` と `Member` を混ぜる、`Index` を二つ書く、`Index` にデコレータか `DocComment` を付ける、`extends` を持つ model に `Index` を書く、その場で書く model（「union」の `ArmType`）に `Index` を書く、は、どれも SYN_REQ3。
- `Record<K, V>` は書けない（なくした書き方。「決めたこと」）。パーサーは、型の位置に、`Record` という名前と、その直後の `<` が来たら、インデックスの model を宣言して、その名前を書くことをメッセージで示して SYN_REQ3 にする。`Record` は、予約語ではなく、ふつうの名前として宣言できる。
- `model A is B omit f;` は書けない（なくした書き方。「決めたこと」）。パーサーは、`model` の名前の直後に `is` という識別子が来たら、`extends` と `override f: never;` で書くことをメッセージで示して SYN_REQ3 にする。

### scalar

```
ScalarDecl = [ "export" ] "scalar" Ident "extends" Type ";"
           | [ "export" ] "ambient" "scalar" Ident [ "extends" Type ] ";" ;
```

- 頭に `ambient` を書いた scalar は、`ambient` の型（決定 LANG_ADR456）: 設計で表せない、固有の型で、設計は、その中を知らない。`extends` を省ける。意味と、書ける所と、`extends` に書ける型は `main/docs/types.md`「型の種類」の「ambient の型」。
- `ambient` を書かない scalar の `extends` は、省けない（SYN_REQ3。決定 LANG_ADR501）。
- `ambient` の次の字句が `scalar` なら、この宣言。値の宣言は、「ambient」の `AmbientDecl`。

```
namespace html {
  ambient scalar Element;
  ambient scalar AnchorElement extends Element;
}
```

### union

```
UnionDecl   = [ "export" ] "union" Ident "{" { UnionMember } "}" ;
UnionMember = [ DocComment ] ( Ident ":" ArmType ";" | QualifiedName ";" ) ;
ArmType     = Type | ModelBody ;
```

`Ready: { userName: string; }`（アームと型）、`Unavailable: OrdersUnavailable;`（アームと宣言済みの model）、`server.Unauthorized;`（例外や効果の集合。§6.4）の三つの書き方。

決まった値の集まり（列挙）は、アームの型に、リテラルの型（「型」の `LiteralType`）を書く。アームの名前が、値の名前になる。同じ値のリテラルの型を、二つのアームに書けば UNION_REQ2（`main/docs/types.md`「リテラルの型」）。

```
union Severity {
  Error:   "error";
  Warning: "warning";
}
```

### state

```
StateDecl = "state" Ident ":" Type ";" ;
```

状態は、その名前空間が持つ、型 `Type` の値。`state users: list<User>;`、`state token: nullable<Token>;`、`state title: single<string>;` のように形の語（「型」）で書け、`state token: Token?;`（`nullable<Token>` と同じ）、`state title: string;`（`single<string>` と同じ）とも書ける。形（`list` / `nullable` / `single`）は型から決まる（`main/docs/check.md`「状態の形」）。

### 関数の宣言

```
FnDecl     = OpDecl | ReadDecl | EffectDecl ;       (* OpDecl は「op」。ReadDecl と EffectDecl は「exception / effect / read」 *)
FnHead     = "fn" Ident OpParams ;
OpParams   = "(" [ OpParam { "," OpParam } ] ")" ;
OpParam    = { Decorator } Ident ":" Type ;         (* 引数へのデコレータは決定 LANG_ADR281 *)
ReturnType = Type | "void" | "never" ;
```

op、`read`、効果は、どれも関数で、同じ形で宣言する（決定 LANG_ADR187）: 種類の語、`fn`、名前、引数の並び（`FnHead`）と、その後ろの、関数の型。違うのは、`fn` の前に書く種類の語と、関数の型に書ける節。プラグインがランタイムに本物を持ち、デコレータの `implicit calls` からだけ呼べる関数は、頭に文脈キーワード `implicit` を付ける（`implicit fn`、`implicit read fn`、`implicit effect fn`。決定 LANG_ADR430）。

**関数の型**は、`)` の後ろの、`:` から始まる部分: 戻り値と、節（投げるもの、読むもの、変えるもの、呼ぶ先）。

- `)` の後ろに、戻り値か節を書くなら、`:` で始め、戻り値、節の順に書く（`fn register(in: Input): User throws Taken reads users`）。
- 戻り値は省けて、省けば `void`（`fn save(item: Item): throws Broken { … }`、`fn pay(id: OrderId): calls loadOrder, capture;`）。`: void throws Broken` と書いても、同じ（IR で同じ。§7.1）。
- 何も書かなければ、`:` も書かない（`fn ping();`、`fn clearAll() { … }`）。`:` の後ろに、戻り値も節もない形（`fn f():;`）は、構文エラー。

| 種類 | 頭 | 戻り値 | 節と、その後ろ |
|---|---|---|---|
| op | `fn`（別の名前空間から呼べるものは `export fn`、暗黙に呼ばれるものは `implicit fn`） | 省ける。型、`void`、`never` | `throws`、`reads`、`effects`、`calls` を、いくつでも。その後ろに、`;` か本体（「op」）。`implicit fn` は `throws` のみで、後ろは `;` |
| `read` | `read fn`（暗黙に呼ばれるものは `implicit read fn`） | 型。省けない（TYPE_REQ17） | `reads 状態` を、ちょうど一つ（`implicit read fn` は書かない）。その後ろに `;`（「exception / effect / read」） |
| 効果 | `effect fn`（暗黙に呼ばれるものは `implicit effect fn`） | 省く。`void` と書いてもよい（TYPE_REQ17） | `throws` を、書くなら一つ。その後ろに、`effects 宛先` を、ちょうど一つ（`implicit effect fn` は `effects` を書かない）。その後ろに `;`（同上） |

```
export fn login(in: LoginInput): Session throws InvalidCredentials { … }
export fn pay(orderId: OrderId): Payment calls loadOrder, capture;
fn findUser(email: Email): User?;
fn ping();
read fn userByEmail(email: Email): User? reads users;
effect fn createUser(user: User): effects users.post;
effect fn addUser(user: User): throws EmailTaken effects users.post;
implicit fn where(column: string, value: string | int | float | boolean): Cond;
implicit read fn list(conds: Cond[]): unknown[];
implicit effect fn put(row: unknown);
```

- 種類を書かない `fn` は、op。`op fn f()` とは書かない。
- 種類ごとに書ける節は文法で閉じる: `read fn` と `effect fn` に本体は書けず、`read fn` に `throws` は書けない。`read fn` の `reads` と `effect fn` の `effects` は直に触れる先の宣言であり要素は 1 つだけ。
  - `implicit` 付き関数の制約（決定 LANG_ADR430）: `implicit read fn` は `reads`/`throws`/`effects` 不可、`implicit effect fn` は `reads`/`effects` 不可、`implicit fn` は `reads`/`effects`/`calls`/本体不可。
- `effect fn` の `throws` は、その効果が投げる、仕様の例外（決定 LANG_ADR187。意味は `main/docs/check.md`「状態に触れるもの」の「read と効果」）。`effects` の前に、一つだけ書ける。要素は op の `throws` と同じ（「decorator の宣言」の `ExcRef`）で、関係の節（`prevents effects`、`keeps effects`）は書けない: 投げたとき、その効果は、いつも、起きていない。
- `reads` と `effects` は、どの種類でも、同じ関係を言う: その関数が、状態を読むこと、変えること（`main/docs/check.md`「状態に触れるもの」）。`read fn` と `effect fn` では、その関数が直に触れる先。op では、本体または `calls` が呼ぶものの合わせたもので、葉（本体のない op。`@extern` を除く）には書けない（STATE_REQ5。「op」）。
- 引数がなくても、`()` を書く（配線から `名前()` と呼ぶものだから）。
- 効果が返せるのは `void` だけで、`read` は `void` と `never` を返せない（TYPE_REQ17。`main/docs/types.md`「診断」）。
- なくした書き方は、新しい書き方をメッセージで示して SYN_REQ3 にする:

  | なくした書き方 | 新しい書き方 |
  |---|---|
  | 頭に `fn` のない宣言（`op f()`、`read r()`、`effect e()`） | `fn f()`、`read fn r()`、`effect fn e()` |
  | `op fn f()` | `fn f()`（種類を書かない `fn` が op） |
  | 節の前に `:` のない形（`fn f() throws E`、`effect fn e() effects s.post`） | `fn f(): throws E`、`effect fn e(): effects s.post` |
  | `read fn r(): T on s;`、`effect fn e() on s.post;`（`on`） | `read fn r(): T reads s;`、`effect fn e(): effects s.post;` |

### exception / effect / read

```
ExceptionDecl = [ "export" ] "exception" Ident [ "(" OpParam { "," OpParam } ")" ] ( ";" | ":" Type Block ) ;   (* 形と本体は、両方を書くか、どちらも書かない *)
EffectDecl    = "effect" FnHead ":" [ ReturnType ] [ EffectThrows ] "effects" ( BuiltinEffect [ RowClause ] | Transition ) ";"
              | "implicit" "effect" FnHead [ ":" ( ReturnType [ EffectThrows ] | EffectThrows ) ] ";" ;        (* FnHead と ReturnType は「関数の宣言」。implicit は決定 LANG_ADR430 *)
EffectThrows  = "throws" ExcRef { "," ExcRef } ;        (* ExcRef は「decorator の宣言」。関係の節（Relation）は書けない *)
ReadDecl      = "read" FnHead ":" [ ReturnType ] "reads" QualifiedName ";"
              | "implicit" "read" FnHead ":" ReturnType ";" ;
BuiltinEffect = QualifiedName "." StateOp ;
StateOp       = "post" | "put" | "delete" ;                 (* 文脈キーワード *)
Transition    = QualifiedName "as" CaseSet "->" CaseSet ;
CaseSet       = "any" | Ident { "," Ident } ;
RowClause     = "as" ( RowCase | "else" ) ;                 (* 効果の後の、行のケース *)
RowCase       = QualifiedName ;                             (* 分類の名前 "." ケースの名前: Stage.Accepted *)
```

三つは、op が使う最小の単位で、同じ形で書く: 名前、引数の並び（`OpParams` と `OpParam` は「関数の宣言」）、宛先（`read` は `reads` の状態、効果は `effects` の宛先。例外には、ない）。ドキュメンテーションコメントとデコレータを付けられる（対象 `exception` / `effect` / `read`。「decorator の宣言」）。`effect` と `read` は、本体を持たない。意味は `main/docs/check.md`「状態に触れるもの」と「op の宣言と本体」の「throw」。

`exception` は、**形**（`:` の後ろの型）と、形の値を作る**本体**（`Block`）を、持てる（決定 LANG_ADR280）。引数は、例外の作り方で、形は、例外が運ぶ値。

```
model HttpError { status: Status; message: string; }

exception NotFound(message: string?): HttpError {
  return { status: Status.NotFound, message: message ?? defaultMessage };
}
exception Gone: HttpError {
  return { status: Status.Gone, message: defaultMessage };
}
```

- 形と本体は、両方を書くか、どちらも書かない（文法で閉じる）。本体のある例外は、引数がなくてもよい（`exception Gone: HttpError { … }`。投げるときは `throw Gone`）。
- 形に書けるのは、model への参照だけ。本体に書ける文と、形の意味は `main/docs/check.md`「例外の形と本体」。
- 形と本体を省いた例外（`exception Busy(wait: duration);`）は、引数を、同じ名前と型のフィールドにした形を持つ（同）。

| 宣言 | 例 | 引数 | 結果 |
|---|---|---|---|
| `exception` | `exception InvalidCredentials;`、`exception LimitExceeded(wait: duration);`、`exception NotFound(message: string?): HttpError { … }` | その例外の作り方（形と本体を省いたときは、運ぶ値そのもの） | 形と本体を書いたときの、形 |
| `effect` | `effect fn createOrder(order: Order): effects orders.post;`、`effect fn clearCart(): effects carts as HasItems -> Empty;`、`effect fn startProduction(order: Order on Stage.Accepted): effects orders.put as Stage.InProduction;`、`effect fn createUser(user: User): throws EmailTaken effects users.post;` | その効果が受け取る値 | なし |
| `read` | `read fn userByEmail(email: Email): User? reads users;`、`read fn allOrders(): Order[] reads orders;` | 読むときに受け取る値 | `:` の後ろの型。省けない（「関数の宣言」） |

- `effect fn` と `read fn` は、引数がなくても `()` を書く（「関数の宣言」）。`exception` は、引数がなければ括弧を書かない（`throw InvalidCredentials` と投げ、`throws` に名前で並べるもの）。`exception X();` は構文エラー（同じ意味の書き方を二つ持たない）。
- 効果の宛先は一つだけで、`effects` の後ろに書く。基底の状態の組み込みの効果（`effects carts.post`）か、状態の遷移（`effects Checkout as Shopping -> Ordered`）。`Transition` の `QualifiedName` は、状態を対象にした `classify` か、組み込みの分類を持つ基底の状態（`effect fn clearCart(): effects carts as HasItems -> Empty;`）。
- 宛先の `QualifiedName` の最後の要素が `StateOp`（`post` / `put` / `delete`）なら `BuiltinEffect`、そうでなければ `Transition`。最後の要素が `post` / `put` / `delete` の名前の状態や分類は、状態の遷移の宛先に書けない（`effects ns.delete as A -> B` は、状態 `ns` の `delete` と、行の遷移として読み、行の遷移に矢印は書けないので、SYN_REQ3 になる）。
- **`as` の後ろは、いつも、ケース。** 宛先が `状態.操作` なら、行の遷移（`RowClause`）: 効果の後の、行のケースを、一つ書く。宛先が、状態か、状態の分類なら、状態の遷移（`Transition` の `CaseSet`）: 前と後を、矢印で書く。行の遷移は、分類の名前から書き（`Stage.Draft`）、状態の遷移は、宛先が分類を決めているので、ケースの名前だけを書く（`HasItems`）。行の遷移に矢印がないのは、前のケースを、行の引数の型（「型」の `OnType`）で言うから。状態の遷移は、引数を持たないので、前も、ここに書く。
- `CaseSet` のケースの並びの区切りは `,`（`effect fn touchCheckout(): effects Checkout as Shopping, Ordered -> any;`）。`match` のアーム（「配線」の `MatchArm`）と同じ区切り。
- `RowClause` は**行の遷移**: 組み込みの効果の後、受け取った行（状態の要素一つ）が、どのケースにあるかを言う。宛先（どこに、何の操作で書くか）とは別のことで、`BuiltinEffect` の後ろにだけ書ける（`Transition` は、それ自身が `as` を持つ。文法で閉じる）。意味、操作ごとに書ける形、分類と引数の結びつきは `main/docs/check.md`「行の遷移」。

  | 形 | 例 | 読み方 |
  |---|---|---|
  | `as <後>` | `effect fn startProduction(order: Order on Stage.Accepted): effects orders.put as Stage.InProduction;` | 効果の後、行は `<後>` にある |
  | `as else` | `effect fn revise(order: Order on Stage.Accepted): effects orders.put as else;` | 後のケースは、決まっていない |

- `RowCase` は、行の分類の名前と、そのケースの名前を `.` でつないだもの（`Stage.Accepted`。別の名前空間の分類なら `ordering.Stage.Accepted`）。要素が一つだけの名前（`Accepted`）は構文エラー: どの分類のケースかを、いつも書く。
- 効果の前の、行のケースは、ここには書かない。行の引数の型で言う（`order: Order on Stage.Draft | Stage.Accepted`。「型」の `OnType`）。
- `else` は、どのケースになるかは決まっていない、と言う（`as else`）。分類を名指ししない。
- ケースを二つ以上並べた `as A, B;` は構文エラー。
- `read fn` の `reads` の後ろは基底の状態一つで、操作（`.get` のようなもの）は書かない: 状態を読むことは一種類しかない。
- `sessions.post` は字句では一つの `QualifiedName` になる（`post` は文脈キーワードで、字句としては `Ident`）。`EffectDecl`（`effects sessions.post`）と `AnyType`（`on location.put`）では、構文解析で最後の要素を `StateOp` として切り出す。`effects` の要素（「op」の `EffectElem`）と、配線の呼び出し（「配線」の `Call`）では切り出さず、名前の解決が決める。
- なくした書き方は、新しい書き方をメッセージで示して SYN_REQ3 にする（関数の頭と、`:`、`on` は「関数の宣言」の表）:

  | なくした書き方 | 新しい書き方 |
  |---|---|
  | `exception X: T;`（本体のない形） | 運ぶ値は、引数で書く（`exception X(value: T);`）か、形と一緒に、形の値を作る本体を書く（`exception X: T { return …; }`） |
  | `effect fn e: effects s.post;`（名前の直後に、引数の括弧がない） | `effect fn e(): effects s.post;` |
  | `effects Checkout: Shopping -> Ordered`（宛先の後ろの `:`） | 状態の遷移は `as` で書く: `effects Checkout as Shopping -> Ordered` |
  | `effects Checkout as Shopping \| Ordered -> any`（`CaseSet` のケースの後ろの `\|`） | 区切りは `,`: `effects Checkout as Shopping, Ordered -> any` |
  | `effects orders.put as Stage.Draft -> Stage.Accepted`、`as Stage.Draft, Stage.Accepted -> …`（行の遷移の矢印と、前のケース） | 前のケースは、行の引数の型で言い、`as` は、後のケースだけ: `effect fn accept(order: Order on Stage.Draft): effects orders.put as Stage.Accepted;` |
  | `effects orders.put as any -> Stage.Shipped`、`effects orders.post as any`（行の遷移の `any`） | 前がどのケースでもよければ、行の引数を絞り込まない。後を言わないなら、`as` を書かない（`put` で、後のケースを約束しないなら `as else`） |

### ambient

```
AmbientDecl = "ambient" Ident ":" Type ";" ;
```

`ambient 名前: 型;` は、名前と型だけを宣言し、値は、実装（仕様の外）が与える、プログラムが動く間、一つに決まった値（決定 LANG_ADR456）。値は、書けない（`ambient x: string = "…";` は、構文エラー）。

```
ambient defaultMessage: string;
```

- 書けるのは、名前空間の中（ほかの宣言と同じ）。ドキュメンテーションコメントを付けられる。デコレータは、付けられない（付けられる対象に `ambient` がない: DEC_REQ1）。
- 型の水準の `ambient`（`ambient scalar`）は、「scalar」。
- 読めるのは、同じ名前空間の、配線と、例外の本体（「配線」の `Path`）。意味は `main/docs/check.md`「ambient」。

### classify

```
ClassifyDecl    = [ "export" ] "classify" Ident "of" ClassifySubject "{" { ClassifyCase } "}" ;
ClassifyCase    = [ DocComment ] { Decorator } Ident [ ":" CaseTyping { "," CaseTyping } ] ";" ;
CaseTyping      = Type "as" ( Type | "else" | "none" )
                | "any" "exception" "as" ( ExcRef { "|" ExcRef } | "else" ) ;   (* 例外の分類のケース。ExcRef は「decorator の宣言」 *)
ClassifySubject = "never" | "any" "exception" | Type { "," Type } ;
```

対象は、`never` か、`any exception` か、三つの種類のどれか。三つの種類は、名前の解決で決まる（`main/docs/resolve.md`「位置ごとに受け付ける種類」）。合わない並びはエラー（検査 CLS_REQ3）。

| 対象 | 例 | 分類の種類 |
|---|---|---|
| 一つで、型を指す | `classify WarrantyKind of server.Item { ... }`、`classify Presence of nullable<User> { ... }` | 値の分類（§10.1） |
| 一つで、op を指す | `classify Registration of findUser { ... }` | op の分類（その op が返した値の分類） |
| すべてが今の名前空間の状態の名前 | `classify Checkout of carts, orders { ... }` | 状態の分類 |
| `never` | `classify Actor of never { Customer; Staff; }` | 対象のない分類（当たる値がない。`main/docs/check.md`「分類」の「対象のない分類」） |
| `any exception` | `classify Failure of any exception { Refused: any exception as psp.Declined \| psp.Expired; Other: any exception as else; }` | 例外の分類（受けた例外を、型で分ける。同「例外の分類」） |

- ケースは、どれも名前を持つ（`classify Role of Member { Admin; Regular; }`）。宣言したケースが、その分類のすべて（`main/docs/check.md`「閉じた分類」）。
- `CaseTyping` は、そのケースのときに対象が何の型になるかを書く（`Registered: findUser as type.User;`）。`as` の前は対象の一つで、宣言の `of` の後ろと同じに書く（値の分類なら同じ型、op の分類ならその op、状態の分類なら対象の状態の一つ）。`as` の後ろはそのケースでの型。意味と、書ける型は `main/docs/check.md`「分類」と `main/docs/types.md`「絞り込み」。
- `as` の後ろの `else` は、型の代わりに「残り」を言う（`Unregistered: findUser as else;`）: 対象が、ほかのケースが `as` に書いた型のどれにも当たらないとき。`else` は予約語で、書けるのは、この位置と、`match` の最後のアームの頭（「配線」の `ElseArm`）と、行の遷移の矢印の後ろ（「exception / effect / read」の `RowClause`）だけ。書ける分類と意味は `main/docs/check.md`「分類」の「残りのケース」。
- `as` の後ろの `none` は、型の代わりに「値がない」を言う（`Absent: Order? as none;`）: 対象に値がないとき。`none` は、配線の値（「配線」の `Atom`）と同じ予約語。書ける分類と意味は `main/docs/check.md`「分類」の「ない側のケース」。
- 状態の分類は、一つのケースに複数の対象の型を `,` で並べられる（`Ready: token as Token, profile as Profile;`）。
- 例外の分類のケースは、`any exception as` の後ろに、そのケースに当たる例外を、`|` で並べる（`Refused: any exception as psp.Declined | psp.Expired;`）。例外のユニオンの名前も書け、その要素に展開する。残りを言うケースは `any exception as else;`。`as none` は、書けない（構文エラー: 受けた例外に、「値がない」は、ない）。ケースごとに、`as` は一つで、省けない（`main/docs/check.md`「分類」の「例外の分類」）。
- 対象のない分類は、`of` を省かず、`of never` と書く。ケースは、名前だけ（`CaseTyping` を書けば CLS_REQ9）。その分類は、名前を並べるだけで、型にも、`match` にも、効果の遷移にも、書けない（書けない所と診断は `main/docs/check.md`「分類」の「対象のない分類」）。
- ケースの前に、デコレータを書ける（`@prd.actor.human Customer;`）。順は、`DocComment` → デコレータ → ケースの名前。どの種類の分類のケースにも書け、付けられるデコレータは、宣言の `for` が、分類のケース（「decorator の宣言」の `CaseKind`）を並べたもの（検査 DEC_REQ1）。
- なくした書き方は、新しい書き方をメッセージで示して SYN_REQ3 にする: ケースの位置の `default;`（名前のないケース。ケースには名前を付ける。値がない側や、union の残りのアームなら、残りのケース `<名前>: <対象> as else;`）、宣言の頭の `condition C of T;`（両側に名前を付けた `classify C of T { <成り立つ側>; <成り立たない側>; }` と書く）。

### decorator の宣言

```
DecoratorDecl = { CoreMark } [ "export" ] [ "implicit" ] "decorator" "fn" DecoratorName FnParams [ ":" DecoratorClause { DecoratorClause } ] ( ";" | Block )
              | { CoreMark } [ "export" ] "decorator" DecoratorName [ Params ] "for" Target { "," Target } [ ":" ImplicitCallsClause { ImplicitCallsClause } ] ";"
              | [ "export" ] "decorator" DecoratorName "=" DecoratorRef Args ";" ;
CoreMark      = "@repeatable" | "@entry" | "@hint" | "@fakeable" ;   (* 核の印。それぞれ一度まで。@entry は、一つ目の形（decorator fn）にだけ。@fakeable は決定 LANG_ADR281 *)

Params    = "(" [ Param { "," Param } [ "," RestParam ] | RestParam ] ")" ;
FnParams  = "(" [ WrappedParam [ "," ParamList ] | ParamList ] ")" ;   (* decorator fn の引数。ParamList は、Params の括弧の中 *)
WrappedParam = Ident ":" "fn" ;                       (* 包んだ関数の引数。最初に一つだけ。本体のあるデコレータだけが持つ *)
Param     = Ident ":" ParamType ;
RestParam = "..." Ident ":" RestType ;                 (* 残りの引数。最後に一つだけ *)
ParamType = AnyType [ "?" ] | Type { "|" Type } ;      (* 省略可能は型の ? で書く。any の種類にも付けられる（from: any state?） *)
RestType  = AnyType | Type { "|" Type } ;              (* 渡す値一つの型。? も [] も付けない *)
AnyType   = "any" AnyKind [ "on" QualifiedName "." StateOp ] ;
AnyKind   = "exception" | "effect" | "state" | "op" | "model" | "variant" | CaseKind ;   (* variant は文脈キーワード *)
Target    = "op" | "field" | "state" | "exception" | "scalar" | "model" | "union" | "effect" [ "fn" ] | "read" [ "fn" ]
          | "param" | "classify" | "decorator" | CaseKind ;   (* field と param は文脈キーワード。for read fn / for effect fn は決定 LANG_ADR281（作業: #298） *)
CaseKind  = "case" [ "of" ( "any" | "never" | Type ) ] ;   (* 分類のケース。Type は、型か、分類の名前 *)

DecoratorClause     = ThrowsClause | CatchesClause | DecoReadsClause | DecoEffectsClause | ImplicitCallsClause ;
ThrowsClause        = [ "outer" ] "throws" ExcRef { "," ExcRef } { Relation } ;   (* outer は文脈キーワード *)
Relation            = ( "prevents" | "keeps" ) "effects" ;
CatchesClause       = "catches" ExcRef { "," ExcRef } ( "recovers" | "halts" QualifiedName | "ignores" ) ;
ExcRef              = QualifiedName ;
DecoReadsClause     = "reads" ReadElem { "," ReadElem } ;       (* ReadElem と EffectElem は「op」 *)
DecoEffectsClause   = "effects" EffectElem { "," EffectElem } ;
ImplicitCallsClause = "implicit" "calls" CallTarget { "," CallTarget } ;   (* implicit は文脈キーワード。CallTarget は「op」。決定 LANG_ADR430 *)
```

宣言の形は、三つ（決定 LANG_ADR281）。

| 形 | 書き方 | 付ける先 | 節 | 本体 |
|---|---|---|---|---|
| 関数に付けるデコレータ | `decorator fn limited(): throws LimitExceeded prevents effects;` | op（種類を書かない `fn`）だけ | 書ける（`implicit calls` は本体なしのみ） | 書ける（`implicit decorator fn` は不可） |
| そのほかのデコレータ | `decorator table for state;`、`decorator list for read fn: implicit calls internal.list;` | `for` の後ろに並べた種類 | `implicit calls` のみ（付け先がすべて `op` / `read fn` / `effect fn` / `param` のとき） | 書けない |
| 名前付きのデコレータ | `decorator redirectToLogin = redirectOn(server.Unauthorized, transitionToLogin);` | 汎用の側の宣言に従う | 書けない | 書けない |

- **関数に付けるデコレータは `decorator fn` と書く。** `fn` が付け先（op）を表すため `for` は書かない。
  - 引数がなくても `()` を書き、節を書くときは `:` で始める（節がなければ `:` も書かない）。戻り値は書かない（包んだ op の結果がそのまま返る）。`:` なしの節や `:` の後に節がない形は SYN_REQ3。
- **`decorator` の直後の `fn` は、いつも、この頭**: `fn` という名前のデコレータは、宣言できない（`DecoratorName` に書ける予約語の、ただ一つの例外）。
- **本体のないものは、プラグインが解釈する**（同 LANG_ADR281）。op を包む糖衣は `implicit decorator fn` と書く（本体と包んだ関数の引数は書けない）。
- **本体のあるものは、包み方が、仕様にある。** 本体は、配線のブロック（「配線」の `Block`）で、包んだ関数を、最初の引数（`WrappedParam`）で受け取り、その中身が動く所に、その引数の呼び出し（`next();`）を書く（下の「デコレータの本体」）。
- **op だけに付けるデコレータの `for` 形は廃止した**（旧 `decorator x for op …;` / `for` 省略形）。パーサーは `decorator fn x(…)` を示して SYN_REQ3 とし `decorator fn` として読み進める。
  - op と他種別の両方に付けるもの（`for model, state, op`）や `read fn`/`effect fn` に付けるもの（`for read fn`・`for effect fn`、作業 #298）は `for` 形を使う。
- **`for` 形は本体も `throws` / `catches` / `reads` / `effects` 節も持てない**（文法で閉じ、書けば SYN_REQ3）。
  - `for` 形が持てる節は `: implicit calls …` のみで、付け先がすべて関数・引数（`op`・`read fn`・`effect fn`・`param`）の宣言に限る（それ以外の付け先を含めば DEC_REQ26。決定 LANG_ADR430）。
- **`implicit calls` 節**（決定 LANG_ADR430、LANG_ADR444）は、本体のない `decorator fn`（`implicit decorator fn` を含む）と上記 `for` 形に何度でも書ける（`,` 区切り、重複は初出寄せ）。本体あり `decorator fn`（DEC_REQ26）・`@hint` 付き（DEC_REQ22）・名前付き別名には書けない。規則は `main/docs/check.md`「デコレータが運ぶ implicit calls」。
- `@repeatable`、`@entry`、`@hint` は核の印（`CoreMark`）で、デコレータの宣言にだけ付く。宣言の頭（`decorator`。`export` があれば、`export`）の直前に置き、引数を取らず、別名の形には付けられない。並べてよく、順は問わない。同じ印を二度書く、ほかの位置に書く、は構文エラー。
  - `@entry`: このデコレータの付いた fn は、境界の入口（決定 LANG_ADR113）。プラグインが、その境界を知るための印。付けられるのは、`decorator fn` だけ（`for` の形に付けたら、SYN_REQ3）。節や本体の有無は、問わない。画面の操作の入口（語彙 `html` の `onClick` など）も、`@entry` の付いた `decorator fn`（決定 BROWSER_ADR9。語彙の書き直しは #396）。
  - `@hint`: このデコレータは、解釈されなくても、よい（同 LANG_ADR281。読める道具が、読めばよい印）。本体のないデコレータを、設定のどのトランスパイラも解釈しないときの warning（CFG_REQ19。`main/docs/config.md`「解釈するトランスパイラ」）を、出さない。振る舞いを言う節（`throws`、`outer throws`、`catches`、`reads`、`effects`）か、本体を持つ宣言と、`@entry` の宣言には、付けられない（DEC_REQ22。`main/docs/check.md`「デコレータ」）。
  - **`@external` は、なくした**（同 LANG_ADR113）。パーサーは、`@external` を、新しい書き方（節 `outer throws`）をメッセージで示して SYN_REQ3 にし、その宣言の `throws` の節を、`outer throws` として読み進める。
- **`throws E` と `outer throws E`**（決定 LANG_ADR113）:
  - `throws E` は包むことでその fn が `E` を投げる。`outer throws E` は fn 自体は投げないが境界の外側（別の名前空間からの呼び出し）で起きうる例外を表す（`main/docs/check.md`「計算」手順 i、DEC_REQ10。境界を名前空間で決めるかは未決: #388）。
  - 関係（`prevents effects` / `keeps effects`）はどちらにも書ける（省略時は「分からない」）。両方を併記可（例: `decorator fn post(path: string): throws TooLarge outer throws ServerError, NetworkError;`）。`outer` は節先頭の `throws` 直前でのみ文脈キーワード。
  - `@repeatable`: そのデコレータを、一つの宣言に何度でも付けられる（`@repeatable decorator where(column: string, value: string | int | float | boolean) for read;`）。印のないデコレータは、一つの宣言に一度だけ（DEC_REQ13。`main/docs/check.md`「デコレータ」）。何度も付けた適用は、書いた順に IR に並ぶ（`plugins/language/spec/ir-spec.hozo`「デコレータの適用」）。
- 三つ目の形が名前付きのデコレータ（§8.1 `decorator redirectToLogin = redirectOn(server.Unauthorized, transitionToLogin);`）。`for` も節も持たない（汎用の側の宣言に従う。汎用の側に、付け先ごとに重ねた宣言があるときは、未決: #679）。
- `ExcRef` は例外、例外のユニオン、またはデコレータの引数の名前（`catches error recovers`。§4.2）。
- `|` は、union を、その場で書く記号で、「A か B」を言う（決定 LANG_ADR259、LANG_ADR190）。宣言の中で書けるのは、デコレータの引数の型（`value: int | float`。§4.2 `valid.min`）と、絞り込んだ型の `on` の後ろのケース（「型」の `OnType`）。model のフィールドや、関数の引数の、型そのものには、書けない。適用の側の `|` は「デコレータの適用」の `ArgValue`。
- `for` の後ろは、型ではなく、付ける先の種類の一覧で、区切りは `,`（`for scalar, field`）。節の並び（`throws`、`catches`、`reads`、`effects`。「op」）と、同じ決まり。パーサーは、`for` の対象の後ろに `|` が来たら、区切りは `,` であることをメッセージで示して SYN_REQ3 にし、`,` として読み進める（なくした書き方。「決めたこと」）。
- `any` は、「どれでも」を言う語（決定 LANG_ADR259）。`for` の後ろに書くのは、種類（`for effect`）。`:` の後ろに書くのは、型。`any <種類>` は、種類から、型を作る: その種類の宣言なら、どれでも（`error: any exception`）。なので、付ける先には `any` を書かず、引数の種類には、書く。
- `ThrowsClause` と `CatchesClause` の順序と回数は文法では縛らない（`catches X recovers throws Y`。§8.1）。差し引きは検査が計算する（DEC_REQ6）。
- `Target` の `param` は、関数（op、`exception`、`effect`、`read`）の引数に付けるデコレータ（`OpParam` の `Decorator`。決定 LANG_ADR281）。付け先ごとに、同じ名前で、引数の並びの違う宣言を並べられる（付け先が重なれば RES_REQ6。付けた所で、どの宣言を選ぶかは `main/docs/resolve.md`「位置ごとに受け付ける種類」の、デコレータの適用の名前の行）:

  ```
  @repeatable decorator where(column: string, value: string | int | float | boolean) for read fn: implicit calls internal.where;
  decorator where(column: string) for param: implicit calls internal.where;

  @where("deleted", false) read fn sessionsOf(@where("user_id") userId: UserId): Session[] reads sessions;
  ```

- `Target` の `effect` は、効果の宣言に付けるデコレータ（`@db.insert effect fn createOrder(order: Order): effects orders.post;`）。`read` は、`read` の宣言に付けるデコレータ（`@db.find read fn userByEmail(email: Email): User? reads users;`）。`exception` は、例外の宣言に付けるデコレータ（`@http.status(401) exception Unauthorized;`）。
- `CaseKind` は、分類のケースを言う（決定 LANG_ADR281）。`for` の後ろに書けば、ケースに付けるデコレータ（`decorator human for case of never;`）、`any` の後ろに書けば、ケースを受け取る引数（`decorator fn of(actor: any case of never);`）。もとの形は、`case of …` で、`of` の後ろが、絞り。

  | 書き方 | 言うもの |
  |---|---|
  | `case of any` | どの分類でもよい。そのケース（対象が、op や状態の分類も含む） |
  | `case` | `case of any` の省略。同じ意味 |
  | `case of never` | 対象のない分類（「classify」）の、ケース |
  | `case of Order` | 対象の型が `Order` の分類の、ケース。当たるのは、値の分類で、対象の型が、書いた型と等しいもの（`main/docs/types.md`「型」の「等しい」） |
  | `case of Actor` | 分類 `Actor` の、ケース（別の名前空間の分類は、修飾して書く） |

  - `of` の後ろの名前が、型か、分類かは、名前の解決が決める（`main/docs/resolve.md`「位置ごとに受け付ける種類」）。op や、状態の名前は、書けない。
  - ここの `any` は、型ではなく、「どの型でも」を言う語（遷移の `as any`、`-> any` と、同じ役）。ほかの型の位置（フィールド、引数、戻り値）に、`any` は書けない。
  - **引数種類の末尾の `?` は省略可能の印**（`ParamType` の `?`）: `any case?`、`any case of any?`、`any case of never?`、`any case of Order?` はいずれも省略可能引数。`any case of Order?` の `?` は対象の型ではなく引数型全体の `nullable`（`main/docs/types.md`「形の書き方」）。内側の `?`（`any case of Order?[]`）は型の一部。
  - **型で絞る形の対象に、省略可能な型は、書けない**（いちばん外が `?` か、`nullable<…>` の型。SYN_REQ3）: 付ける先の `for case of Order?`、`for case of nullable<Order>`、引数の種類の `any case of nullable<Order>`、`any case of Order??`。省略可能な型を対象にする分類（`classify Known of User?`）のケースは、名前で絞る（`case of Known`）。メッセージは、その書き方を示す。
- **`union`・`classify`・`decorator` の宣言にも付けられる**（決定 LANG_ADR281）: 付け先にこれらを書いたデコレータは各宣言の前に置ける（例: `decorator decided(...decisions: any case of never) for union, classify, decorator;`）。`namespace` と `bind` には引き続き付けられない（「ファイルと宣言」）。
  - デコレータ宣言に付けた印はその宣言自身に付くだけで、そのデコレータの適用先には移らない。自己適用や相互適用も可。
  - 核の印（`CoreMark`）は宣言頭の直前に置くため、`for decorator` のデコレータは核の印より前に書く（`@decided(Decision.D1) @hint decorator marked for model;`）。
- 分類そのものを引数種類にする形（`any classify`）は未対応（`AnyKind` 位置の `classify` は SYN_REQ3）。`Target` 位置の `classify` は付け先だが、直後に `case`・`of`・名前が続く旧記法（`classify case` 等）は新記法（`case of …`）を示して SYN_REQ3。
- `DecoReadsClause` / `DecoEffectsClause` はデコレータ処理が読む状態・持つ効果を表す節（例: `decorator fn limit(counter: any state, by: any effect): reads counter effects by;`）。要素は `ReadElem`/`EffectElem` か `any state`/`any effect` 引数名で複数回書ける（意味: `main/docs/check.md`「デコレータが運ぶ reads と effects」）。
- `Relation` の `effects` は、直前の `prevents` / `keeps` の目的語。`DecoEffectsClause` の頭の `effects` と字句は同じだが、`prevents` / `keeps` の直後かどうかで分かれる（`throws X prevents effects effects e` は、`Relation` の後ろに `DecoEffectsClause`）。
- `RestParam` は**残りの引数**: 適用が、ほかの引数の後ろに位置で渡した 0 個以上の値を、まとめて受け取る（`decorator fn effects(...targets: any effect): effects targets;`）。型は、渡す値一つの型を書く。引数の並びの最後に一つだけ書け、省略可能にはできない（文法で閉じる）。節の中で名前を書けば、渡した値のすべてを指す。

#### デコレータの本体

決定 LANG_ADR281。`decorator fn` の本体は、配線のブロックに、包んだ関数の呼び出しを足したもの。

```
decorator fn limited(next: fn, max: int): throws LimitExceeded {
  val allowance = currentAllowance(max);
  match (allowance by Allowance) {
    Allowed => next();
    Denied  => throw LimitExceeded;
  }
}

decorator fn audited(next: fn) {
  next();
  recordAudit();
}

@limited(10)                 // 付ける側は、包んだ関数の引数を書かない
@audited
export fn post(in: PostInput): PostOk { … }
```

- **本体のあるデコレータは、包んだ関数を、最初の引数で受け取る**（`WrappedParam`。同 LANG_ADR281）。見分けるのは、型の位置の `fn` で、名前は、書く人が付ける（上の例は `next`）。付ける側は、この引数を書かない: 引数の数、位置、名前の対応（`main/docs/types.md`「呼び出しの引数」、`main/docs/check.md`「デコレータ」）は、この引数を数えずに決まり、IR の `Decorator.params` にも入らない（`plugins/language/spec/ir-spec.hozo`「decorator」）。
- **本体があるなら、この引数を、必ず書く。本体がないなら、書けない**（`main/docs/check.md`「デコレータ」の DEC_REQ24）。本体のないデコレータは、プラグインが解釈するので、呼ぶ所がない。ほかの引数と同じ名前も、付けられない（同）。
- **`fn` を型の位置に書けるのは、ここだけ**: `decorator fn` の、最初の引数。二つ目以降の引数、残りの引数、`for` の形のデコレータの引数、関数の引数、フィールド、`val` の型に書けば、SYN_REQ3（Hozo に、関数を値として渡す書き方は、ない）。`?` も `[]` も、付けられない（同）。
- **この引数の呼び出し（`next()`）が、包んだ op の中身を呼ぶ。** 二つ以上のデコレータを重ねた op での、外と内の順の持ち主は、約束 `language.contracts.Base.DecoratorOrder`。
- **本体の中では、この名前が、同じ名前の op、`read`、効果を隠す**（`main/docs/resolve.md`「手続き」の 1.1）。本体の外では、この名前に、何の意味もない。`proceed` も、ふつうの名前（前は、`proceed()` という決まった書き方だった。同 LANG_ADR281 が、なくした）。
- **包んだ関数呼び出し（`next()`）を書ける位置は 2 箇所だけ**: 文（アームのブロック内を含む）と `match` アーム本体（`Allowed => next();`）。引数は書けず、値も返さない。
  - `val` への代入・`return`・呼び出し引数・非呼び出し位置（`val x = next;`）・`for`/`disjoint`/`catch` 内には書けない（DEC_REQ15）。`try` ブロック内に書くなら先頭の文のみ。
- **本体に、`return` は、書けない**（同 DEC_REQ17）。op の結果は、そのまま、呼び元に返る。
- **どの道も、包んだ関数を、ちょうど一度呼ぶか、例外を投げる**（同 DEC_REQ16）。
- **本体の中の名前は、デコレータを宣言した名前空間で、解決する**（`main/docs/resolve.md`「スコープ」）。包んだ関数の引数のほかの引数のうち、値の型のもの（`max: int`）は、本体の中で、値として読める。`any <種類>` の引数は、本体では、まだ、使えない（同 DEC_REQ19）。本体で、まだ書けないもの（`any` の引数、例外を受けて別の振る舞いにする処理、包んだ関数を何度も呼ぶこと、包んだ op の引数と結果を読むこと）を、書けるようにするか（未決: #292）。
- 本体の意味（付けた所で、広げたものとして計算する）の持ち主は、`main/docs/check.md`「デコレータの本体」。

### op

```
OpDecl     = [ OpMark ] [ "export" ] FnHead [ ":" ( ReturnType { OpClause } | OpClause { OpClause } ) ] ( ";" | Block )
           | "implicit" FnHead [ ":" ( ReturnType { ThrowsClause } | ThrowsClause { ThrowsClause } ) ] ";" ;   (* FnHead と ReturnType は「関数の宣言」。implicit fn は決定 LANG_ADR430 *)
OpClause   = "effects" EffectElem { "," EffectElem }
           | "reads" ReadElem { "," ReadElem }
           | "calls" CallTarget { "," CallTarget }       (* 決定 LANG_ADR444 *)
           | ThrowsClause ;
EffectElem = QualifiedName ;      (* 効果の名前か、直に書く「状態.操作」。どちらかは名前の解決が決める *)
ReadElem   = QualifiedName ;      (* read の名前か、直に書く状態の名前。同上 *)
CallTarget = QualifiedName ;      (* 関数（op / read / effect / ambient fn）の名前か、直に書く「状態.操作」。同上 *)
OpMark     = "@extern" "(" Quoted ")" ;   (* 核の印。引数は、既存のコードの場所。決定 LANG_ADR444 *)
```

- `;` で終わり `calls` 節を持たなければ葉（`@extern` 付き op を除く: 決定 LANG_ADR444）、`calls` 節を持てば `calls` の op、`Block` を持てば配線（`calls` 節と `Block` は両立不可: WIRE_REQ19）。
  - 葉は人が中身を書く op で状態に触れないため、`reads`/`effects` 節は書けない（STATE_REQ5）。`throws` は書ける。
- **核の印 `@extern("<既存のコードの場所>")`**（`OpMark`。決定 LANG_ADR444）は既存コードにある入口を仕様に書き起こした op の印。
  - `export`（なければ `fn`）の直前に置き、デコレータ適用はその前に書く（`@extern` の後ろにデコレータを置けば SYN_REQ3）。引数は 1 行文字列 1 つ（形式は言語では縛らない）。
  - op 以外（`implicit fn`・他宣言・引数）への付与や重複付与は SYN_REQ3。本体・`calls`・`reads`・`effects`・`throws` は書ける（意味: `main/docs/check.md`「核の印 `@extern` の付いた op」）。

  ```
  @http.post("/pay")
  @extern("legacy/handlers/payment.go:PlaceOrder")
  export fn pay(orderId: OrderId): Payment throws Declined reads payments effects payments.put;
  ```

- `implicit fn`（決定 LANG_ADR430）は、プラグインのランタイムが本物を持ち、デコレータの `implicit calls` からだけ呼べる関数。`export`、`reads`、`effects`、`calls`、本体は書けない。`throws` は書ける。
- `never` は、決して値を返さない op（`fn unauthorized(): never throws Unauthorized;`）。宣言の規則は `main/docs/check.md`「never を返す op」。
- `export` は、別の名前空間から呼べる op の印（`export fn login(in: LoginInput): LoginOk`）。書く位置と、op のほかに `export` を書ける宣言は、「ファイルと宣言」。意味は `main/docs/check.md`「export」。
- `throws`、`effects`、`reads`、`calls` の四つは、その op を呼んだときに起きうること・呼ぶ先の並びで、区切りはどれも `,`（`throws Unauthorized, NotFound`、`effects createOrder, notifyUser`、`reads users, sessions`、`calls loadOrder, capture`）。どの節も何度でも書け、同じ要素の重複は一つと数える（初出寄せ）。
- 配線と `calls` の op の `throws`、`effects`、`reads` は、書かなくてよい: 本体の呼び出し、`calls` の呼ぶ先、およびデコレータから決まる。節に書いたものは、それに、足される（照合は、しない。決まりの持ち主は `main/docs/check.md`「状態に触れるもの」の「節に書く要素」）。葉の op は、`throws` を書く（そこが、定義）。
- `effects` の要素（`EffectElem`）は、`effect` の宣言の名前（効果のユニオンの名前でもよい）か、基底の状態の組み込みの効果を直に書いた `状態.操作`（`effects users.post`）。分類の遷移は、直には書けない（名前の付いた `effect` の宣言にだけ書ける）。
- `reads` の要素（`ReadElem`）は、`read` の宣言の名前か、直に書いた状態の名前（`reads users`）。
- `calls` の要素（`CallTarget`）は、配線の呼び出しと同じく、op、`ambient fn`、`read` の宣言、`effect` の宣言、または同じ名前空間の基底の状態の組み込みの効果 `状態.操作`（決定 LANG_ADR444）。
- 要素が名前か、直に書いたものかは、名前の解決が決める（`main/docs/resolve.md`「位置ごとに受け付ける種類」）。節の要素と、配線の本体・`calls` が行ったものとの対応は `main/docs/check.md`「節に書く要素」、`reads` の意味は同「reads」。
- パーサーは、`throws` / `catches` / `effects` / `reads` / `calls` の並びの要素の後ろに `|` が来たら、区切りは `,` であることをメッセージで示して SYN_REQ3 にし、`,` として読み進める（なくした書き方。「決めたこと」）。
- `ThrowsClause` は何度でも書ける（§7.3「状態の違う例外は `throws` を複数行に分けて書く」）。`Relation` は、その節に並べた例外すべてに掛かる。

### bind

```
BindDecl = "bind" Ident "to" QualifiedName "." ( "*" | "**" ) ";" ;
```

## 型

```
Type        = TypePrefix { "[" "]" | "?" } [ OnType ] ;
TypePrefix  = CoreType
            | LiteralType
            | ( "list" | "nullable" | "single" ) "<" Type ">"
            | QualifiedName ;
LiteralType = String | Int | Float | Bool ;                 (* リテラルの型。値が、そのリテラル一つだけの型: "error"、0、-1、1.5、true *)
OnType      = "on" CaseRef { "|" CaseRef } ;               (* 絞り込み。ケースは、どれも、同じ分類のもの *)
CaseRef     = QualifiedName ;                              (* 分類の名前 "." ケースの名前: Stage.Accepted *)
CoreType    = "string" | "boolean" | "int" | "float" | "datetime" | "date" | "time" | "duration" | "unknown" ;
```

`CoreType` の九つの語と、形の語（`list`、`nullable`、`single`）、`void`、`never` は、字句としては `Ident`（「予約語」）。上の規則は、型の位置で、その綴りの `Ident` を読む。

- **型の位置では、要素が一つの名前が核の型・形の名前（「予約語」の 14 語）なら常にその型**とし、名前解決を通らない（同名の型・分類は宣言不可: RES_REQ7）。
  - 要素が 2 つ以上の名前（`time.Slot`）は通常の `QualifiedName`。型の位置以外では 14 語も通常の `Ident`（例: `fn f(date: date)`）。分類の対象位置（`classify … of` / `as` の前）も型の位置なので、14 語と同名の op・状態は修飾して書く（`classify K of a.time { … }`）。
- 核の型は、言語が持つ、素の型で、どれも小文字（決定 LANG_ADR259）。大文字で始まる型は、宣言された型。日時の四つの意味:

  | 核の型 | 意味 |
  |---|---|
  | `datetime` | ある瞬間 |
  | `date` | 日付（暦の一日。時刻帯を持たない） |
  | `time` | 一日の中の時刻（時刻帯を持たない） |
  | `duration` | 時間の長さ。リテラル `5m`、`30s` の型（「字句」の `Duration`） |

  その言語の型、通信の上の形、保存の形に写すのは、基底とプラグイン（Go は `plugins/go/spec/go.hozo` の `Requirement.GO_REQ4`、`plugins/go-http/spec/go-http.hozo`、`plugins/go-sqlite/spec/go-sqlite.hozo` の `Requirement.GOSQL_REQ3`）。
- **`unknown`** は、形を、仕様が知らない値の型（決定 LANG_ADR259）。意味、渡し方、書けない位置は `main/docs/types.md`「型の種類」の「unknown」。
- `Time` と `Duration` は、核の型の名前ではなくなった。ふつうの名前として読み、宣言がなければ、RES_REQ1 が、今の語を示す（`main/docs/resolve.md`「手続き」の 1.7）。
- **リテラルの型**（`LiteralType`）は値がそのリテラル一つだけの型（`severity: "error";`、`fn retry(times: 3): void;`）。文字列・整数・小数・真偽のリテラルを任意の `Type` 位置に書ける（`Duration` は不可: SYN_REQ3）。意味は `main/docs/types.md`「リテラルの型」、値の集まりは `union` で書く（「union」）。
- 形の語で書いた `single<T>`、`nullable<T>`、`list<T>` が、もとの形で、`T`、`T?`、`T[]` は、その省略形（決定 LANG_ADR259）。`Type` を書けるどの位置にも、どちらでも書け、IR では同じ型になる（`main/docs/types.md`「形の書き方」）。
- 型の中に、その場で書ける、構造を持つ型は、形の語だけ。キーが決まっていない構造は、インデックスの model を宣言して、その名前を書く（「model」）。

- `T on C.K` は、分類のケースで**絞り込んだ型**: 「`T` で、分類 `C` の、ケース `K` にあるもの」（`fn capture(payment: Payment on Standing.Held)`。決定 LANG_ADR190）。いくつかのケースは、`|` で並べる（`Payment on Standing.Held | Standing.Prepaid`: 「`Held` か `Prepaid`」）。意味と、渡し方は `main/docs/types.md`「型の種類」「互換」。
- `on` は、型の後ろ（`[]` と `?` の後ろ）に、一度だけ書ける。`on` の後ろには、`[]` も `?` も続けない: 絞り込んだ型の並びは、`list<Order on Stage.Draft>` と書く。`CaseRef` は、分類の名前と、ケースの名前を `.` でつないだもの（要素が一つだけの名前は、構文エラー）。
- `on` の後ろの `|` は、「A か B」（「decorator の宣言」の `|` と、同じ読み方）。型そのものの union（`x: A | B`、`x: "a" | "b"`）は、書けない（SYN_REQ3）: `T on K1 | K2` は、型は `T` のままで、出力する言語では、ただの `T` になる。型の集まりは、名前を付けた `union` で書く（「union」）。
- `T on C.K` は書けない（なくした書き方。「決めたこと」）。パーサーは、型の位置に、名前と、その直後の `<` が来たら、`T on C.K` と書くことをメッセージで示して SYN_REQ3 にする。`<>` は、形の語（`list<T>`、`nullable<T>`、`single<T>`）だけのもの。
- その場で書く model（`ModelBody`）は `Type` ではなく、`ArmType`（ユニオンのアーム）にだけ置ける。
- `void` は `ReturnType` にだけ書ける。
- `never` は、値が一つもない型。書ける所は、四つ: `ReturnType`、`Override` の型（「model」）、`classify` の対象（「classify」）、`CaseKind` の `of` の後ろ（「decorator の宣言」）。どれも、同じ意味から読む（`main/docs/types.md`「型の種類」の「never」）。
- `match` の `by` の後ろの `list` / `nullable` は型ではなく標準分類の名前（「配線」）。要素が 1 つの `list`/`nullable` はこの位置でも常に標準分類となる。
  - `match`/`catch` の `by` の後ろは構文上は任意の修飾名として受け取り（決定 LANG_ADR500）、分類でない名前（`single` 等）の検出は名前解決で行う（`main/docs/resolve.md`「位置ごとに受け付ける種類」。`single` のコードは未決: #646）。

## 配線

```
Block = "{" { Stmt } "}" ;
Stmt  = ValDecl | Assign | Collect
      | "return" Expr End
      | Call End
      | Match End
      | Disjoint End
      | [ "disjoint" ] For End
      | Try End ;

ValDecl = "val" ValName { "," ValName } End          (* 空で宣言する。名前を並べられる *)
        | "val" Ident [ ":" Type ] "=" Expr End ;    (* 値と一緒に宣言する *)
ValName = Ident [ ":" Type ] ;
Assign  = Ident "=" Expr End ;                       (* 空で宣言した val に、値を入れる *)
Collect = Ident "collect" Expr End ;                 (* 並びの val に、繰り返しの中から、値を集める *)
End     = [ ";" ] ;                                  (* 省けるのは、直前の字句が "}" のときだけ *)

Expr  = Call | Match | Atom ;
Call  = QualifiedName "(" [ Atom { "," Atom } ] ")" ;      (* op、read、効果の名前か、直に呼ぶ「状態.操作」 *)
Atom  = Primary [ "??" Atom ] ;                             (* "??" は、間を空けない二つの "?"。右へ結ぶ *)
Primary     = Path | Literal | "none" | RecordLit | ListLit ;
RecordLit   = "{" [ RecordField { "," RecordField } [ "," ] ] "}" ;
ListLit     = "[" [ Atom { "," Atom } [ "," ] ] "]" ;
RecordField = FieldName ":" Atom | Ident ;

Match    = "match" "(" [ Atom ] "by" ( QualifiedName | "list" | "nullable" ) ")" "{" MatchArm { MatchArm } [ ElseArm ] "}" ;
MatchArm = Ident { "," Ident } "=>" ArmBody ";" ;
ElseArm  = "else" "=>" ArmBody ";" ;
ArmBody  = Call | Atom | Throw | ArmBlock ;
ArmBlock = "{" { Stmt } [ Throw ";" ] "}" ;                   (* アームのブロック。最後にだけ、throw の文を書ける *)
Throw    = "throw" QualifiedName [ "(" Atom { "," Atom } ")" ] ;   (* 例外の名前か、catch が受けた例外の名前（throw e） *)

Disjoint = "disjoint" "{" Arm Arm { Arm } "}" ;      (* アームは二つ以上 *)
Arm      = Block End | ArmStmt ;
ArmStmt  = Assign | Collect | Call End | Match End | Disjoint End | [ "disjoint" ] For End ;
For      = "for" "(" "val" Ident "of" Atom ")" Block ;

Try        = "try" Block "catch" "(" Ident [ "by" QualifiedName ] ")" ( CatchBlock | CatchArms ) ;
CatchBlock = "{" { Stmt } [ Throw ";" ] "}" ;                 (* by を書かないとき。最後にだけ、throw の文を書ける *)
CatchArms  = "{" MatchArm { MatchArm } [ ElseArm ] "}" ;      (* by を書いたとき。match のアームを、そのまま並べる *)
```

文は八つ。意味の持ち主は、右の列。

| 文 | 例 | 意味の持ち主 |
|---|---|---|
| 値の入れ物の宣言（`ValDecl`） | `val session = authenticate(token);`、`val held;`、`val held: Held;`、`val user, latest, orders;` | `main/docs/check.md`「値の入れ物」 |
| 値を入れる（`Assign`） | `held = holdStock(stock);` | 同上 |
| 集める（`Collect`） | `summaries collect summarize(order);` | `main/docs/check.md`「繰り返し」 |
| `return` | `return place(order, held, credit);` | `main/docs/check.md`「op の宣言と本体」 |
| 呼び出しの文、`match` の文。値があれば、捨てる（決定 LANG_ADR224。呼ぶ意味のない呼び出しだけを、Lint のルールで注意する: 決定 MAIN_ADR391。作業: #334） | `createOrder(order);`、`recalculate(order);`、`match (offer by nullable) { … }` | 同上 |
| 互いに触れないアームの並び（`Disjoint`） | `disjoint { a = f(x); b = g(x); }` | `main/docs/check.md`「disjoint」 |
| 繰り返し（`For`）。前に `disjoint` を書ける | `for (val line of order.lines) { … }`、`disjoint for (val order of orders) { … }` | `main/docs/check.md`「繰り返し」「disjoint」 |
| 例外を受ける（`Try`） | `try { send(notice); } catch (e) { note(notice); throw e; }`、`try { … } catch (e by Failure) { Refused => …; Other => throw e; }` | `main/docs/check.md`「例外を受ける」 |

- **`val` は値が一度だけ入る入れ物の宣言。** 初期化と同時（`val x = 式;`）か、空で宣言して（`val x;`）後から一度だけ代入する（`x = 式;`）。
  - 空宣言は `,` で複数並べられる（`val user, latest, orders;`）。初期化付きは 1 文に 1 つ（`val a = f(), b = g();` は構文エラー）。
  - 型は名前ごとに任意で書ける（`val held: Held, credit;`、`val x: T = f();`）。省略時は入れる式から導く（`main/docs/types.md`「式の型」）。
- **`;` は、文の終わりを、明示する印**（`End`）。文の最後の字句が `}` なら、省ける（書いても、同じ意味）。そうでなければ、要る。`}` で終わるのは、`match`、`disjoint`、`for`、レコードリテラルで終わる文（`return { id, name }`）。`;` は、前の文の一部で、「何もしない文」は、ない（`;;` は、構文エラー）。改行に、意味はない。`MatchArm` と `ElseArm` の `;` は、文の終わりではなく、アームの終わりで、省けない。
- **`disjoint` は、互いに触れないアームを、二つ以上、並べる。** アームは、ブロック（`{ … }`）か、文の一つ（`ArmStmt`: 値を入れる、集める、呼び出し、`match`、`disjoint`、`for`）。文の一つのアームに、`val` の宣言と、`return` は、書けない（宣言は、ブロックのアームの中に書く）。アームが一つだけの `disjoint` は、構文エラー。`disjoint` は、式ではない（`val x = disjoint { … }` は、書けない）: 値は、外で宣言した `val` に、アームの中で入れて、渡す。
- **`for` は、並びの要素の一つずつに、ブロックを行う。** 頭は、`(val 名前 of 並び)` の形だけ。並びは `Atom`（呼び出しは、先に `val` に受ける）。数を増やしながら回す形（`for (初め; 条件; 増やし方)`）は、ない。前に `disjoint` を書くと、回どうしが、互いに触れない繰り返し（`disjoint for (…) { … }`）。
- **`try { … } catch (e) { … }` は例外を受ける文**（決定 LANG_ADR280。実行時の挙動は約束 `language.contracts.Base.Failure`）。
  - `e` は受けた例外の名前で、`match (e by 分類)` の対象、`throw e`、および分類アーム内のフィールド参照（`e.status`、`main/docs/check.md`「例外を受ける」）にのみ書ける。
  - `catch` ブロックは通常のブロックで、末尾の文にだけ `throw`（`throw e;`、`throw 例外;`、`throw 例外(値, …);`）を書ける。空ブロック（`catch (e) { }`）は受けて何もしない。
- **`catch (e by 分類) { ケース => 本体; … }` は、`catch (e) { match (e by 分類) { ケース => 本体; … } }` の、短い書き方。** 意味は、同じ。`by` の後ろは、例外の分類（「classify」）。波括弧の中は、`match` のアーム（`MatchArm`、`ElseArm`）で、文は書けない。
- **どの文も、どのブロックの中にも、書ける**（決定 LANG_ADR224）: op の本体、`for` のブロック、`disjoint` のアーム、`try` と `catch` のブロック、`match` のアームのブロック（`ArmBlock`）。`disjoint` の、文の一つのアーム（`ArmStmt`）にだけは、`try` と `val` と `return` が、ない（文法で閉じる: ブロックのアームに書く）。`finally` に当たる節は、ない。深すぎる入れ子は、warning（`main/docs/check.md`「入れ子の深さ」の WIRE_REQ18）。
- `return` は、`Block` のどこにでも、構文としては書けるが、書いてよいのは、二か所だけ: op の本体の、いちばん外（op から返る）と、値を返す `match` のアームのブロックの、いちばん外の、最後の文（下の「アームの本体」）。ほかの所の `return` は WIRE_REQ13（`main/docs/check.md`「値を返すアーム」）。
- 文の頭が `Ident` のときは、次の字句で分かれる: `=` なら `Assign`、`collect` なら `Collect`、ほか（`.` か `(`）なら `Call`。`disjoint` のアームの頭が `{` なら、ブロック（レコードリテラルは、文の頭に来ない）。
- なくした書き方は、新しい書き方をメッセージで示して SYN_REQ3 にする: 文の頭の `const 名前 = 式;`（`val 名前 = 式;` と書く）、丸括弧のない `match` の頭（`match x by C { … }`。頭の全体を、丸括弧で囲む: `match (x by C) { … }`）。

`match` の形は三つ（どれに当たるかの検査は MATCH_REQ7）。

| 形 | 対象 | 分類 |
|---|---|---|
| `match (item by WarrantyKind) { ... }`、`match (user by store.Registration) { ... }` | 値 | 値の分類か op の分類 |
| `match (carts by list) { ... }`、`match (in.token by nullable) { ... }` | 値。型が `list<T>`（`by list`）か `nullable<T>`（`by nullable`） | 標準の分類（ケースは、`by list` が `Empty` / `HasItems`、`by nullable` が `None` / `Some`。`main/docs/check.md`「分類」の「標準の分類」） |
| `match (by Checkout) { ... }` | 書かない（分類の宣言が対象を持つ） | 状態の分類 |

- `Atom` の `Path` は `val`・`for` 変数・op 引数・同名前空間の状態と `ambient`（およびそのフィールド `query.page`）、受けた例外のフィールド（`e.status`）、列挙のアーム値（`Status.NotFound`）のいずれかを指す。
  - 状態は名前で値として書ける（`f(token)`、`match (token by nullable) { ... }`）が、同名の `val`・`for` 変数・引数があればそちらが優先する（`main/docs/resolve.md`「手続き」「位置ごとに受け付ける種類」）。
- **列挙のアームの値**（決定 LANG_ADR297）: `Status.NotFound` は、アームの型がリテラルの型の union（「union」の列挙）の、そのアームのリテラルと同じ値（`404` と書いたのと同じ）。意味は `main/docs/types.md`「式の型」。
- **並びのリテラル**（`ListLit`。決定 LANG_ADR297）: `[]`、`[a, b]`。要素は `Atom`（呼び出しは、書けない）。型は、当てはめる先か、要素から決まる（`main/docs/types.md`「並びのリテラル」）。
- **`a ?? b`**（決定 LANG_ADR280）は、`a` に値があれば `a`、なければ `b`。両辺は `Atom` で、呼び出しは書けない。`a ?? b ?? c` は `a ?? (b ?? c)`。字句は、間を空けない二つの `?`（型の `T??` と同じ字句）で、`a ? ? b` は、構文エラー。型は `main/docs/types.md`「式の型」。
- 値を省いた `RecordField`（`{ item }`）は `{ item: item }` の略（§10.2 `server.addToCart({ item })`）で、`item` は `Atom` の `Path` と同じに解決する。予約語の名前の束縛や引数は作れないので、予約語のキーは `{ op: 値 }` と書く。
- `Call` の引数は `Atom` だけ（§9「呼び出しの引数に呼び出しは書けない（A 正規形）」）。文法で閉じる。
- `Call` の `QualifiedName` が指すものは四つで、どれかは名前の解決が決める（`main/docs/resolve.md`「呼び出しの読み分け」）。意味は `main/docs/check.md`「状態に触れるもの」の「配線からの呼び出し」。

  | 呼び出し | 例 | 式として |
  |---|---|---|
  | op | `val session = issueSession(user);` | その op の戻り値（`main/docs/types.md`「式の型」） |
  | `read` | `val user = userByEmail(email);`、`return userByEmail(email);` | その `read` の結果の型の値 |
  | 効果（`effect` の宣言） | `createOrder(order);` | 値がない（文か、アームの本体に書く） |
  | 組み込みの効果を直に（`状態.操作`） | `users.post(user);` | 値がない。名前を付けない効果。書ける形と引数は `main/docs/check.md`「直に呼ぶ組み込みの効果」 |

- 状態を名前で値として書くこと（上の `Atom` の `Path`）が、名前を付けない `read`。
- `match` の分類の名前は修飾できる（`by store.Registration`）。分類はどの名前空間からも使える（`main/docs/check.md`「分類」）。
- `MatchArm` は、受けるケースを名前で並べる。複数なら `,` で区切る（`Draft, Cancelled => throw NotAccepted;`）。
- `ElseArm` は、ほかのアームが並べなかったケースのすべてを受ける（`Accepted => ship(order); else => throw NotAccepted;`）。書けるのは、`MatchArm` を一つ以上書いた後ろに、最後に一つだけ（文法で閉じる）。受けるケースと規則は `main/docs/check.md`「アームが受けるケース」。
- なくした書き方は、新しい書き方をメッセージで示して SYN_REQ3 にする: `default => …`（`default` のアーム。受けるケースを名前で並べるか、最後のアームを `else => …` と書く）、`A | B => …`（ケースの後ろの `|`。区切りは `,`: `A, B => …`）。
- アームの本体（`ArmBody`）は四つのどれか一つ。文法で閉じる。

  | 本体 | 例 | 意味 |
  |---|---|---|
  | `Call` | `Registered => issueSession(user, in.body.password);` | 呼び出し一つ |
  | `Atom` | `LoggedIn => session;`、`None => none;`、`Standard => 1;` | 値そのもの。`none` もここに入る |
  | `Throw` | `Absent => throw type.Unauthorized;`、`Exceeded => throw rate.LimitExceeded(wait);` | その例外を投げる。引数は、例外の宣言の引数に、位置で渡す値。引数のない例外には括弧を書かない（`throw X()` は構文エラー）。書ける例外と引数の規則は `main/docs/check.md`「throw」 |
  | `ArmBlock` | `Delivery => { val zone = zoneOf(order.address); return feeFor(zone); };`、`Missing => { note(order); throw NotFound; };` | 文の並び（決定 LANG_ADR224）。中には、どの文も書ける。値を返す `match` のアームなら、最後の文は `return 式;`（書ける所は `main/docs/check.md`「値を返すアーム」。アームの値は、約束 `language.contracts.Base.Statements`） |

- アームの本体に、ブロックで囲まずに、`match`、`for`、`disjoint`、`try` は、書けない（文法で閉じる）。入れ子の `match` は、`A => { match (…) { … } };` と書く。
- `=>` の次が `{` なら、レコードリテラル（`Atom`）か `ArmBlock` で、その次の字句で分かれる: `}`（`{ }`）か、名前（予約語も）の後ろが `:`、`,`、`}` なら、レコードリテラル（`Packed => { shipment: shipment, parcel: packed };`、`A => { id };`）。ほかは `ArmBlock`。文は、名前と `:` で始まらず、名前一つだけの文もないので、読み分けは、一つに決まる。何もしないアームは、空のブロックではなく、`none` と書く（`{ }` は、空のレコードリテラル）。

- `Path` の直後が `(` なら `Call`、そうでなければ `Atom`。
- `throw` を書けるのは、アームの本体と、`catch` のブロックとアームのブロックの最後の文（`CatchBlock`、`ArmBlock`）だけ。ほかの文の位置や、`return` の式には書けない。`throw e` の `e` は、囲んでいる `catch` が受けた例外の名前（引数は、書けない）。
- `match` の頭は、全体を、丸括弧で囲む（`for` と同じ並び: キーワード、丸括弧に入った頭、ブロック）。`val warranty = match (…) { … }` の、`}` の後ろの `;` は、省ける（`End`）。

## ドキュメンテーションコメント

```
DocComment の中身 = { 本文の行 } { タグの行 } ;
タグの行 = "@param" Ident 説明 | "@throws" QualifiedName 説明 | "@see" ( QualifiedName | DecoratorRef )
         | "@" DecoratorRef 文章 ;   (* デコレータのタグ。DecoratorRef は、"." を一つ以上含む *)
```

- 各行の先頭の空白と `*` と、その後ろの空白一つを落としてから読む。
- 本文は Markdown で、最初の段落が要約（§3.4）。
- 言語のタグは `@param` / `@throws` / `@see` の三つ（§3.4）。`@param` を書けるのは、引数を持つ宣言（op、デコレータ、`exception`、`effect`、`read`）。タグの行の後ろに続くタグでない行は、直前のタグの説明の続き。
- **デコレータのタグ**（決定 DESIGN_ADR20、LANG_ADR295）: 行の頭が、`@` と、接頭語の付いた名前（`.` を一つ以上含む `DecoratorRef`: `@adr.context`）で、その後ろが、空白か、行の終わりなら、デコレータのタグ。後ろの文章（その行の残りと、続きの行。行の間は、改行でつなぐ）を、ただ一つの、文字列の引数にして、**その宣言に、`@名前("文章")` を付けたのと、同じ意味**になる（「デコレータの適用」）。並びの順は、ソースの順: コメントの中のタグが、宣言の前に書いた適用より、先。
  - 書けるデコレータの条件（`@hint` が付いていて、文字列を一つ取る）と、付けられる先の検査の持ち主は `main/docs/check.md`「デコレータ」の「コメントの中のタグ」。
  - 文章のないタグ（`@adr.context` だけの行）は、構文エラー（メッセージは、宣言の前に `@名前` と書くことを示す）。
  - デコレータを付けられない所の、説明のコメント（`namespace`、`union` のアーム）に書いたら、構文エラー。
  - 同じ名前空間のデコレータでも、接頭語を付けて書く。接頭語のない `@語`（言語のタグの三つのほか）で始まる行と、名前の直後が、空白でも行の終わりでもない行（`@http.post("/x") は…`）は、本文として扱う。
- 説明は省略できる。
- タグの形が崩れている行（名前がない、`@param` の名前が修飾されている、`@see` に説明がある）は構文エラーだが、宣言は捨てない。
- `bind` には付けられない（「ファイルと宣言」の `Decl`）。

## 決めたこと

この文書で決めたことと、その理由（関連 ADR は `plugins/language/spec/decisions/` に集約）。

| 決めたこと | 理由 |
|---|---|
| `to` を予約語にする | `bind x to ...` の節の頭だから。ほかの節の頭と同じ扱い |
| 予約語をフィールド名に書ける（`FieldName`） | `{ "op": "foo" }` のようなオブジェクトを返す API を、そのままの名前で書けるようにする。フィールド名の位置は `:` の前か `.` の後ろで、予約語が来ても構文があいまいにならない |
| `field` `variant` `post` `put` `delete` は文脈キーワード | 節の操作対象（名詞）で、識別子が来る位置と同じ。§6.1 の `model Violation { field: string; }` が通る |
| 形の語（`single<T>` / `nullable<T>` / `list<T>`）は型のもとの形で（`T`、`T?`、`T[]` は省略形）、型を書けるどの位置にも書ける。状態の宣言は `state 名前: Type;` | 形と型を揃えた。状態を名前で参照したときの型が宣言に書いた型そのものになる。以前の「空になりうる状態は `nullable<T>` とだけ書き `single<T?>` は不可」はなくした（`single<T?>` は `T?` = `nullable<T>` と同義） |
| 状態の分類での `match` は対象を書かない（`match (by C)`） | 対象は分類の宣言が持っていて、書かせると二か所になる |
| `prevents` / `keeps` の目的語は `effects` だけ | 効果を名前で書き分ける場面がない: 葉の op は自分では効果を持たず（STATE_REQ5）、配線の op の例外ごとの効果状態は検査器が計算する（REL_REQ3）。デコレータが運ぶ複数効果も名前では書き分けない |
| 予約語をデコレータの名前に書ける（`DecoratorName`） | 語彙のデコレータは `@http.default`・`@db.delete` のように動詞・名詞をそのまま名前にするため。位置は `decorator` の直後か `@` の後ろ（修飾時は末尾）で曖昧にならない |
| デコレータの宣言に `reads` / `effects` の節を書ける。要素と区切りは op の節と同じ | デコレータ処理（op の前後）が状態に触れることを引数から決められるようにする。`throws` と同じく op の関数型に加わる |
| 残りの引数は `...名前: 型` と書き、型は値一つの型。最後に一つだけ、省略可能にできない | 並べる数が決まらない引数（op が行う効果の並び）をリスト（`[a, b]`）で囲ませない。`any effect` のような配列にできない種類があるため値一つの型で書く |
| デコレータの対象は、op が使う三つの単位のどれも（`exception`、`effect`、`read`） | 宣言が、それを使う op の実装の材料を言えるようにする（`@http.status(401)`、`@db.insert`、`@db.find`） |
| デコレータは `namespace` に付けられない。`for namespace` という対象もない | 名前空間は複数ファイルの複数ブロックに分散して宣言でき、どのブロックに何が付くか直感的でないため。印は中の宣言に付ける |
| `@repeatable`、`@entry`、`@hint` は宣言ではなく核の印 | 語彙でも宣言できず、付く先がデコレータの宣言だけなので、文法で閉じる |
| `@external` をなくし、節 `outer throws` を足した | `@external` は「fn の外で起きる例外」と「境界の入口」を一つの印に詰めていたため、例外は `outer throws`、入口は `@entry` に分けた |
| 同じデコレータを一つの宣言に重ねられるのは、宣言が `@repeatable` を持つときだけ | 条件を足す語彙（`@db.where`）と重複が誤りになる語彙（`@http.status`）を宣言側で分ける。既定は 1 回まで（DEC_REQ13） |
| その場で書く model はユニオンのアームにだけ置ける | 合成する名前（`plugins/language/spec/ir-spec.hozo`「正規化」）がそこにしか決まらないため |
| 省略可能は型の `?` だけで表し、名前に付ける `x?: T` は書けない | 同じ意味の書き方を二つ持たない。型の `?` は `Item?[]` やインデックスの値型など名前のない位置でも必要なため、名前側を落とす |
| 識別子は ASCII | §3.3 の命名規則が ASCII の大文字小文字で書かれている |
| `duration` のリテラルの単位は `ms` `s` `m` `h` `d` | 例にある `m`・`s` に加え秒未満と日を追加。週以上は月・年が一定でないため持たない |
| `datetime`、`date`、`time` のリテラルはない | 例にない。日時を仕様に直接書く場面がない |
| リテラルの型を型の位置に書ける（文字列・整数・小数・真偽） | 決まった値を持つ項目や列挙を型として書くため。式の型として既に存在するため新概念を増やさず導入した |
| `Duration` のリテラルは型にならない | 長さが厳密に `5m` の値だけの型を使う場面がないため |
| リテラルの型の集まりは名前を付けた `union` で書く。行中の `"a" \| "b"` は足さない | 名前のない union を足すと型 union（`A \| B`）も書けるように見えるため。名前を付ければアーム名が分類ケースや生成コード名に使える |
| 付く先のない `DocComment` はエラー | 説明が IR から落ちることに気づけるようにする |
| `model A is B omit f;` をなくし、`model A extends B { override f: never; }` と書く。`is` と `omit` は予約語から外す | 継承した型でできること（追加・削除・型変更）を一つの書き方にまとめた |
| 本体が空の `model A extends B { }` は書ける | 継承した model は元の model とは別の型であり別名ではないため |
| `override` の型は省略でき、省略は「型を変えない」。なくす書き方は `override f: never;` | デコレータを足すだけのときに元の型を重複記述させない。`never` は「入る値がない」と読める |
| フィールドの既定値（`page: PosInt = 1`）をなくした | 値がないときの補完は境界の振る舞いであり、型ではなく境界デコレータ（`@http.default`、`@cli.default`）が担う |
| `reads` `read` `as` `throw` `override` `export` は予約語。`never` と合わせた 7 語の綴りは仮 | 予約語 6 つは構文の骨（宣言頭・節頭・文頭・修飾）であり名詞位置ではない。`override`・`read` はフィールド名にも書ける |
| `export` と `override` は予約語の表の「修飾」の行に置く | 宣言・フィールドの頭の前に置いて性質を足す語であり、シンタックスハイライトも分ける（`editors/vscode/spec/vscode.hozo`「TextMate の文法」） |
| `export` を書けるのは op・型宣言・デコレータ宣言の前だけ | op の `export` は他名前空間からの呼び出し許可、型・デコレータの `export` は他プロジェクトへの公開印。`read fn` / `effect fn` / `ambient` / `state` / `namespace` / `bind` には意味がないため文法で閉じる |
| `throws`・`catches`・`effects`・`reads` の並び区切りは `,`（`\|` は廃止） | いずれも「起きうることの集合」であり同じ区切りに統一。`\|` は型の選択（`int \| float`）、引数内の集合、`on` の後ろのケースに残す |
| `exception`・`effect`・`read` は引数を持つ同じ形で書く（`exception X: T;` や括弧なし `effect` は廃止） | 配線から op と同じ形で使えるようにするため。例外の運ぶ値も引数として並べる |
| `effect` と `read` は引数がなくても `()` を書き、`exception` は引数なしなら括弧を書かない | `effect`・`read` は呼び出すもの、例外は名前で並べて投げるものという性質に合わせ、二重記法を避ける |
| `read` の結果の型は省略できない。`reads` の後ろに操作は書かない | 読むことは値を得ることであり型が必須。状態を読む操作は 1 種類のみ |
| 名前を付けない形は配線にある（状態の名前参照、組み込み効果の直呼び出し） | 説明もデコレータも不要な読み書きに宣言を強制しない。分類遷移のみ可読性のため直書き不可 |
| `as` の前には対象を宣言の `of` の後ろと同じに書き、対象が一つでも省略できない | 複数対象の状態分類と同じ形で読めるようにする |
| `as` の後ろの `else` は予約語 | 型の位置に来るため予約しないと同名の型と区別できない |
| 分類のケースはすべて名前を持つ（`default;` と `condition` は廃止） | 宣言したケース外の値は分類エラー（`ClassificationError`）とし、正当な残りには名前を付ける |
| 核の型と形の名前の 14 語は予約語にしない（型の位置でだけその意味） | `time`・`date` などは引数や `val` 名で多用されるため。同名の型・分類は宣言禁止（RES_REQ7）にして曖昧さを防ぐ |
| `default` は予約語のまま。`condition` は予約語から外す | `default` は `Ident` 位置に書かれていたため予約を外すと旧記法が通ってしまう。`condition` は宣言頭なので予約を外しても判別できる |
| `match` の残りは `else => …`（`MatchArm` の後ろに末尾 1 つだけ） | 分類の `as else` と語を揃え、`else` のみの `match` や途中の `else` を文法で閉じる |
| ケースの並び区切りは `,`（`\|` はデコレータ引数型・値と `on` の後ろのケースのみ） | `\|` を「その場 union」に統一し、ケース列挙は節の並びと同じ `,` に揃える |
| 絞り込んだ型は `T on C.K`（複数ケースは `\|`） | `<>` は形の語専用とし、もとの型を先に置いて `on` でケースを絞る |
| 行の遷移は宛先後ろの `as` に後のケースだけを書く（前のケースは行引数の型で言う） | 前のケースを型で言えば呼ぶ側の検証が型検査 1 つで済む。状態遷移は引数を持たないため前後とも `as` に書く |
| 行の遷移のケースは分類名から書く（`Stage.Accepted`） | 絞り込んだ型と同じ綴りに揃え、複数の分類がある行でもどの分類か明示する |
| 行の遷移で後のケースを約束しないことは `as else` と書く（`any` 不可） | 後ろは「決まっていない残り」なので `else` に統一する |
| ケースの `as none` は「値がない」を言う | 既存の `none` を再利用し `null` を増やさない |
| `throw` を書けるのはアーム本体と `catch` / アームブロックの末尾だけ | 途中の `throw` による到達不能コードを防ぐ |
| `throw` は例外引数に `Atom` を位置渡しできる | 値を運ぶ例外も配線から投げられるようにし、呼び出し引数と同じ規則に揃える |
| アームの本体の値は `Atom` すべて | 呼び出し引数と同じ集合に揃える |
| `match` の分類名は修飾できる | 分類はどの名前空間からも使えるため |
| 名前付き引数の後ろに位置引数は書けない | 対応が読めなくなるため（TS・Python と同じ） |
| `return` の後ろに `Atom` も書ける | 束縛した値をそのまま返す配線を禁じる理由がないため |
| 配線の束縛は `val`（1 回代入、空宣言可、`const` は廃止） | `disjoint` や `for` から外へ値を渡すための空宣言を許す |
| `;` は直前が `}` なら省略可 | ブロックで終わる文（`match`・`disjoint`・`for`）の終端規則を字句だけで統一 |
| `match` の頭は全体を丸括弧で囲む | `for (…) { … }` とブロック文の見え方を揃える |
| 互いに触れないアームの並びは `disjoint`（アームに名前を付けない） | 実行手段（並列）でなく性質を表す語にし、値は外側の `val` 名で紐づける |
| 繰り返しは `for (val x of xs)`、収集は `xs collect 値;` | 並びの各要素への適用だけを表し、収集先を代入と同じ左辺に置く |
| `val`・`disjoint`・`collect`・`case` は予約語、`const` は予約語から外す | いずれも構文の骨。`const` は文頭位置のため予約を外しても旧記法として検出できる |
| 対象のない分類は `of never` と書く | 当たる値のない型 `never` の分類として捉え、対象の種類を増やさない |
| デコレータ宣言の分類ケースは `case of …`（`case` は `case of any` の略）。分類自体は `for classify` | 部分（`case`）と全体（`classify`）の語を分け、絞りを常に `of` の後ろに統一する |
| 関数宣言の頭は `fn`、種類（`read`・`effect`）はその前に置く | 基底を関数 1 つに統一し、状態に触れる末端だけに印を付ける |
| 関数の戻り値は `: 型`（省略時 `void`）、節があるときも `:` で始める | `:` を「〜の型」の意味に統一し、種類ごとの別扱いをなくす |
| 状態の読み書きはどの関数も `reads`・`effects` で書く（旧 `on` 廃止） | 同じ関係を同じ語で言い、`on` はデコレータ引数絞りと絞り込み型に残す |
| 状態遷移は宛先の後ろの `as` で書く（旧 `:` 廃止） | `as` をケース遷移に、`:` を型に統一する |
| 日時の核の型は小文字の `datetime`・`date`・`time`・`duration`（旧 `Time`・`Duration` 廃止） | 言語組み込みの型は小文字、宣言された型は大文字始まりに統一 |
| デコレータ宣言の付け先並びは `,` 区切り（旧 `\|` 廃止） | `for` の後ろは一覧なので節と揃え、`\|` をその場 union に統一 |
| 引数種類には `any` を書き、付け先には書かない | `any <種類>` で種類から型を作り、`for` の後ろ（種類）と `:` の後ろ（型）を区別する |
| キーが決まっていない構造はインデックスの model で書く（旧 `Record<K, V>` 廃止） | 構造型をすべて名前付き宣言にし、大文字始まりの言語語をなくす |
| 関数デコレータは `decorator fn`（本体可、包んだ関数は先頭引数 `next: fn`、`proceed()` と旧 `for op` 廃止） | op を受けて同じ結果を返す関数として `fn` と揃え、二重記法をなくす |
| 例外捕捉は `try { … } catch (e) { … }` / `catch (e by 分類)`、例外分類は `classify C of any exception` | ブロック文の頭を予約語で揃え、「受けて記録して投げ直す」を `match` なしで書けるようにする |
