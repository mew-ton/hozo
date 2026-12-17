# IR

## この文書が決めること

IR（中間表現）の原則、正規化、JSON での形、「その名前空間から見た IR」の組み立て規則、版の方針を決める。IR を正とし、表面の構文は糖衣を許すが、IR は一つの形に正規化する。

IR の構造（どの型がどのフィールドを持つか、JSON の項目名と順序）のただ一つの正（SSOT）は仕様 `plugins/language/spec/ir.hozo`（名前空間 `language.ir`。決定 LANG_ADR76）であり、この文書には構造を書き写さない。Go の型（`plugins/language/go/ir/types.go`）は `ir.hozo` から生成し、JSON スキーマ（`plugins/language/schema/ir.schema.json`）はその型から生成する（`CONTRIBUTING.md`「生成物と自己生成（`make generate`）」）。

構文の形は `main/docs/grammar.md`、名前の解決は `main/docs/resolve.md`、型の互換は `main/docs/types.md`、IR の上で計算する集合（例外・効果）は `main/docs/check.md`「計算」が持ち主。この文書はそれらの結果を IR のどこに置くかを決める。

## 原則

- **参照はすべて完全修飾名（FQN）**。`server.User` のように、ルートからの名前空間のパスと宣言名を `.` でつないだ文字列。グローバルの宣言は宣言名だけ（`db`）。表面の構文の「同じ名前空間なら修飾しない」は IR に残さない。
- **宣言の順序は出現順**。ファイルの順は、ユーザーのファイルをパスの辞書順に並べ、その後に語彙のファイル（`Span.file` が `hozo:` のもの）を同じく辞書順に並べたもの。ファイルの中は位置順。同じ名前空間が複数の場所にあれば、この順で並べて一つにする（§3.2）。出力の決定性（`spec/requirements.hozo`「品質の要件」）のため、IR のどの列も集合ではなく順序付きの列。診断の並び（`main/spec/diagnostics.hozo`「順序」）もこのファイルの順に従う。
- **すべての宣言は位置（`span`）を持つ**。言語サーバーと診断のため。JSON にも出す。
- **計算した結果も IR に持つ**。例外の集合・効果の集合・読む状態の集合・純粋かどうか・`bind` で埋まる位置は、プラグインが自分で計算しなくて済むように、`main/docs/check.md` の計算結果を IR に置く。宣言から決まること（状態の形、分類が型で決まるか、アームの中で絞り込まれた型）も同じ。

## 構造

型とフィールド定義の正本は `plugins/language/spec/ir.hozo`（名前空間 `language.ir`）。生成された JSON スキーマは `plugins/language/schema/ir.schema.json`、Go の型は `plugins/language/go/ir/types.go`。

以下の各節は、`ir.hozo` の対応する型と、型定義だけでは言い切れない意味の補足だけを示す（省略可能 `?` の JSON での扱いは「JSON」）。

### Program

正本: `ir.hozo` の `Program`、`Project`、`Namespace`、`Decl`、`DeclBase`、`Span`、`Pos`。

- グローバル名前空間は `name: ""` の `Namespace` として `Program.namespaces` の先頭に置く。
- `Pos` は 1 始まり。`col` は UTF-8 のバイト数ではなく Unicode のコードポイント数。

### Doc

正本: `ir.hozo` の `Doc`、`DocParam`、`DocThrows`。

- デコレータのタグ（`main/docs/grammar.md`「ドキュメンテーションコメント」）は `Doc.body` ではなく、その宣言の `decorators` に適用として入る。

### 型

正本: `ir.hozo` の `Type`（`CoreType`、`RefType`、`OptionalType`、`ArrayType`、`CaseType`、`LiteralType`、`NeverType`）、`CoreName`。

- `void` は型ではなく、`Op.returns` がないこと。
- `never` は、値が一つもない型（意味と、書ける所は `main/docs/types.md`「型の種類」の「never」）。IR で現れるのは、`Op.returns`、対象のない分類の対象（`Classify.subject.type`）、デコレータの宣言の `CaseKind.subject` だけ。ほかの位置（フィールド、引数、`as` など）には現れない。`override f: never;` は、型として載らず、`Model.extends.removed` になる。
- 形の語（`list<T>` / `nullable<T>` / `single<T>`）は IR にない。`array(T)` / `optional(T)` / T になる（「正規化」）。
- その場で書いた model（`{ ... }`）は IR にはない（「正規化」）。

### model / scalar / union

正本: `ir.hozo` の `Model`、`ModelIndex`、`ModelExtends`、`Field`、`Scalar`、`Union`、`UnionVariant`、`UnionArm`、`UnionMember`。

### state / exception / effect

正本: `ir.hozo` の `State`、`StateShape`、`Exception`、`Ambient`、`Effect`、`EffectTarget`、`BuiltinTarget`、`Operation`、`TransitionTarget`、`CaseSet`、`AnyCases`、`ListedCases`、`RowTransition`。

`exception`、`effect`、`read`（次の節）は、op が使う最小の単位で、どれも引数の並び `params` を持つ（`main/docs/grammar.md`「exception / effect / read」）。

- `RowTransition` は、行の遷移を、生成したテストで確かめる段階（`spec/requirements.hozo`「段階」）が要るものを持つ: 状態と操作（`Effect.target`）、行の引数（その型が、前のケース）、分類、後のケース。
- `row` を持たない効果の意味は、操作から決まる（`main/docs/check.md`「行の遷移」の「操作ごとに書ける形」の「`as` を書かない」の列）。

### read

正本: `ir.hozo` の `Read`。

### classify

正本: `ir.hozo` の `Classify`、`ClassifySubject`（`TypeSubject`、`OpSubject`、`StatesSubject`、`ExceptionSubject`）、`DecidedBy`、`ClassifyCase`、`CaseTyping`、`NarrowBy`。

### decorator

正本: `ir.hozo` の `Decorator`、`DecoratorAlias`、`DecoratorTarget`、`CaseKind`、`Param`、`ParamType`（`TypeParam`、`AnyParam`）、`AnyOf`、`EffectOn`、`ThrowsClause`、`Relation`、`RelationKind`、`CatchesClause`、`CatchMode`。

### op

正本: `ir.hozo` の `Op`、`OpParam`、`Carried`、`CarriedCalls`、`CarriedCall`、`CarriedFrom`（`DeclOrigin`、`ParamOrigin`）、`ReadRef`（`NamedRead`、`DirectRead`）、`EffectRef`（`NamedEffect`、`DirectEffect`）、`Signature`、`SignatureRelation`、`SuccessEffect`、`EffectState`。

### 配線

正本（`ir.hozo`）:
- ブロック・文: `Wiring`、`Statement`（`ValStmt`、`AssignStmt`、`CollectStmt`、`ReturnStmt`、`CallStmt`、`MatchStmt`、`DisjointStmt`、`ForStmt`、`TryStmt`、`ThrowStmt`）、`Catch`、`ThrowBody`、`Arm`
- 式・呼び出し: `Expr`（`CallExpr`、`MatchExpr`、`AtomExpr`）、`Call`、`CallArg`、`ArmRef`、`BoundPosition`、`Callee`（`OpCallee`、`ReadCallee`、`EffectCallee`、`ProceedCallee`）
- 値・リテラル: `Atom`（`NameAtom`、`StateAtom`、`LiteralAtom`、`NoneAtom`、`RecordAtom`、`ListAtom`、`ListItem`、`CoalesceAtom`、`AmbientAtom`、`CaughtAtom`）、`RecordField`、`Literal`（`StringLiteral`、`IntLiteral`、`FloatLiteral`、`BooleanLiteral`、`DurationLiteral`）
- match・絞り込み: `Match`、`MatchSubject`（`ValueSubject`、`ClassifyOwnedSubject`、`CaughtSubject`）、`MatchArm`、`ArmBody`（`NoneBody`、`BlockBody`）、`Narrowing`

### デコレータの適用

正本: `ir.hozo` の `Application`、`Arg`、`ArgValue`（`LiteralValue`、`RefValue`、`RefsValue`、`VariantValue`、`CaseValue`、`ListValue`）。

- **同じ FQN の `Decorator` が複数並びうる**（付け先ごとに同名で宣言したもの。決定 LANG_ADR281）。ただし `targets` は互いに重複しない（重複時は RES_REQ6。`main/docs/resolve.md`「名前空間の併合と重複」）。
- `Application.decorator` は FQN だけを持ち、どの宣言を指すかは `Application` の置き場で一意に決まる: `OpParam.decorators` は `"param"`、`Classify.cases[].decorators` は `"case"`、model のフィールドは `"field"`、宣言の `decorators` はその宣言の `kind`（`"op"`、`"read"` など）を `targets` に持つただ一つの宣言。
- `DeclBase.decorators` は書かれた順（上から下）に並ぶ。`repeatable` なデコレータは付けた数だけ同じ `decorator` の `Application` を入れ子にせず順序付きの列で表す。実行時に op を包む順の持ち主は、約束 `language.contracts.Base.DecoratorOrder`。

### bind

正本: `ir.hozo` の `Bind`、`BindTarget`。

## 正規化

表面の構文から IR を作るときに行うこと。一つの意味は一つの形になる。

| 表面 | IR |
|---|---|
| `namespace a.b { }` と `namespace a { namespace b { } }`、複数回の `namespace a { }` | `name: "a.b"` の一つの `Namespace`。`decls` は出現順に連結 |
| 修飾なしの参照 | FQN |
| 戻り値の型の省略 | `returns` がない |
| `T??` | `T?`（`optional` は入れ子にしない） |
| `list<T>` / `nullable<T>` / `single<T>`（どの型の位置でも） | `array(T)` / `optional(T)` / T（`main/docs/types.md`「形の書き方」）。`nullable<T?>` と `single<T?>` は `optional(T)` |
| `state s: T;`（形の語でも、`?` / `[]` でも） | `type` に正規化した型を置き、`shape` と `element` をそこから決める |
| `model D extends B { override a: never; override b: T; c: U; }` | `fields` に、`B` の `fields` を写して `Override` を当て、足したフィールドを末尾に足したもの（`main/docs/types.md`「継承した model」の「フィールド」）。`extends` に `base`、`removed`、`overridden` を記録。受け継いだフィールドのデコレータ・説明も写す |
| `export fn f()`、`export model M { … }` など、宣言の前の `export` | その宣言の `exported: true`。`export` を付けられない宣言（`state`、`effect`、`read`、`ambient`）は、`exported` を持たない |
| `reads a, b`、複数の `reads` | `ReadRef` の列一つ（重複は最初の出現に寄せる）。`read` の宣言の名前は `named`、状態の名前は `direct` |
| ケースの `X as T` | `as` の `CaseTyping`。`X` が状態なら `state` にその FQN、型か op なら `state` を持たない |
| ケースの `X as else`（残りのケース） | `as` の `CaseTyping`。`by` は `else`、`type` は、そのケースでの対象の型（`main/docs/types.md`「残りのケースでの対象の型」）。`state` は上の行と同じ。そのケースは、ほかのケースと同じに `cases` に入る |
| 配線の値の位置の、状態の名前（`f(token)`、`token.value`、`match (token by nullable)`） | `Atom` の `state`。修飾して書いても同じ |
| `val a, b: T;`（名前を並べた、空の宣言） | 名前ごとの `val` の文（書かれた順）。`span` は、それぞれの名前（と、書いた型） |
| `disjoint` の、文の一つのアーム（`a = f(x);`） | `statements` が一つで、`block` が `false` の `Arm`。ブロックで書いた、文が一つのアーム（`{ a = f(x); }`）は、`block` が `true` |
| ケースの `X as none`（ない側のケース） | `as` の `CaseTyping`。`by` は `none`、`type` は対象の型のまま。`Classify.absent` に、そのケースの名前。ない側のケースを `X as else` で書いた分類（`main/docs/check.md`「ない側のケース」の表の二行目）も、`absent` を持つ（`by` は `else` のまま） |
| `effect fn e(o: T on C.A \| C.B): effects s.put as C.D` | `row` に `{ param: "o", classify: C の FQN, to: "D" }`。前のケースは、`params` の `o` の型（`case(C, ["A", "B"], T)`）にある |
| `effect fn e(o: T): effects s.post as C.X` | `row` に `{ param: "o", classify: C の FQN, to: "X" }` |
| `effect fn e(o: T): effects s.put as else` | `row` に `{ param: "o" }`（`classify` も `to` も持たない） |
| `effect fn e(o: T): effects s.delete as C.N` | `row` に `{ param: "o", classify: C の FQN, to: "N" }` |
| アームの `A, B => …` | `cases: ["A", "B"]`（書かれた順）、`else: false` |
| アームの `else => …` | `cases` に、ほかのアームが並べなかったケースを宣言の順で、`else: true`。受けるケースがなければ（MATCH_REQ8）`cases: []` |
| アームの本体の `none` | `body` の `none`（`atom` にはしない） |
| ユニオンのアームのその場の model `Ready: { ... }` | `<ユニオンの FQN>.Ready` という FQN の `Model`（`synthesizedFrom` にユニオンの FQN）を同じ名前空間に足し、アームの型を `ref` にする。宣言の位置はユニオンの直後 |
| `exception X;` | `params: []` |
| 配線の呼び出し `f(a)`、`r(a)`、`e(a)`、`s.post(a)` | `Call`。`callee` は、行き着いた宣言の種類で決まる（`main/docs/resolve.md`「呼び出しの読み分け」）: `op`、`read`、`effect` の `named`、`effect` の `direct` |
| `throw E(a, b)` | `body` の `throw`。`args` は例外の `params` に対応付け |
| `Unavailable: Unavailable` | そのまま `ref`（新しい model は作らない） |
| ユニオンのメンバーにユニオン | メンバーを展開して平らにする |
| `throws A, B` にユニオン | 例外の FQN に展開 |
| `effects a, b`、複数の `effects` | `EffectRef` の列一つ（書かれた順に連結）。`effect` の宣言の名前は `named`（ユニオンは展開）、`状態.操作` は `direct` |
| `@redirectToLogin`（名前付き） | `decorator: "client.redirectOn"`、`via: "client.redirectToLogin"`、`args` は固定した引数 |
| デコレータの位置で書いた引数 | `param` に対応付け |
| 残りの引数に渡した値（`decorator effects(...targets: any effect)` に `@effects(a, b)`） | 残りの引数の名前の `Arg` 一つ。`value` は `list` で、`items` は渡した値を書いた順に（一つずつ `ref` か `refs`） |
| デコレータの宣言の `reads a, b`、`effects a, b`、複数の節 | `Decorator.reads` / `Decorator.effects` の列一つずつ（書かれた順に連結。効果のユニオンは展開。引数名は `$param:名前`） |
| op に付いたデコレータの `reads` / `effects` の節 | `Op.carried`（`$param:` を適用の引数で置き換えたもの）。`Op.reads` / `Op.effects` には足さない |
| `{ item }` | `{ item: item }` |
| 呼び出しと `throw` の引数（位置だけ。`main/docs/grammar.md`「配線」） | 順に、呼び出し先の引数の名前（`param`）に対応付け |
| 複数行の `throws` | `ThrowsClause` の列（まとめない。`Relation` が節ごとに違うため） |
| `5m` | `duration` のナノ秒 |

正規化しないもの:

- op の引数の並び（§7.1「引数の並び（名前と型の組）で、IR もそのまま持つ」）。
- デコレータの `throws` と `catches` の節の順序。差し引きは `Signature` に計算結果として置く。

## その名前空間から見た IR

トランスパイラに渡す IR（§4.6「その名前空間から見た IR」）は、`Program` 全体に「見る側」の情報を足したもの。単位（`main/docs/config.md`「単位」）と、その単位が出力する名前空間の組ごとに一つ作る。

正本: `ir.hozo` の `View`、`Entry`、`EntrySource`、`EntrySourceKind`、`EntryStep`、`EntryStepVerb`、`EntryTargetKind`、`NamespaceConfig`、`NamespaceConfigs`、`TranspilerOptions`、`Options`、`Seams`、`ViewedSignature`、`ViewedSignatures`。

- `Program` 全体を渡すのは、トランスパイラが参照先（別の名前空間の型、語彙の宣言、`in` の外の宣言）を自分で探さなくて済むようにするため。何を出力するかは、基底が `View` だけから決める（言語の約束 `language.contracts.Base.Targets`（`plugins/language/spec/language.hozo`））。`View` のうち、相乗りが基底の形を知るのに使う項目は `plugins/language/docs/plugin-protocol.md`「相乗りが基底の形を知る方法」。
- `config.seams` と `config.languageOptions` は、仕様（`Program`）からではなく、単位のトランスパイラのマニフェストから作る。同じ名前空間でも、単位ごとに違いうる（`namespaces[N]` の要素ごとに、その単位のものを持つ）。
- `files` は、トランスパイラが単位の対象の宣言を見分けるための最小の情報。宣言ごとの印を `Program` に足さないのは、`Program` を単位によらず同じにするため。合成した model（`<viewer>.<op 名>$<引数名>`）の `span` は元の引数のもので、op と同じファイルになる。
- `namespaces` に入るのは、どれかの単位が出力する名前空間（`main/docs/config.md`「単位の対象」「in」）。同じ名前空間を複数の単位が出力していれば、値は複数の要素を持つ。
  - `namespaces[viewer]` のうち `index` が `config.index` と一致する要素がこの View の単位のもの。
  - 別の名前空間の型の置き場（`main/docs/config.md`「型の置き場」）は、`namespaces[M]` のうち `index` が `config.index` と一致するもの、なければ `base` が `config.base` と一致する最初のもの。
- `ViewedSignature.params` と、それが合成する model（`<viewer>.<op 名>$<引数名>`）は、`bind` で埋まる位置を呼ぶ側の引数から消した形が要るトランスパイラ（別のプロセスの op を呼ぶ口を作るもの）のためのもの。Go の基底は使わない（`plugins/go/spec/go.hozo` の `Requirement.GO_REQ1`）。
- `ops` の `Signature` は `main/docs/check.md`「計算」の Sig(O, viewer)。viewer が op の名前空間と同じなら `Program` の `signature` と一致する。`reads` と `pure` は viewer によらず、`Program` の `signature` と同じ値。
- `ops` は、`export` の有無によらずすべての op を持つ。viewer が呼べる op かどうかは `Op.exported` と名前空間から分かる（`main/docs/check.md`「export」）。
- `params` に反映する `bind` は `viewer` の名前空間の `Bind` だけ（`bind` は呼び出す側の宣言。§5.3）。
- `viewer` が同じなら、`config`・`files`・`entries` 以外は単位によらず同じ。
- `entries` は単位ごとに違いうる。単位の対象の op と通す出力が単位で決まるため（`main/docs/check.md`「入口ごとの、求めるケース」の「入口」「流れ」）。`Entry`・`EntrySource`・`EntryStep` のフィールドはどれも省略しない（値がなければ `""` か `[]`）。

### まとめた形

プラグインへの要求（`plugins/language/docs/plugin-protocol.md`「emit」）は一つの要求に複数の出力を並べる（決定 LANG_ADR58）ため、`View` をそのまま並べず、**出力に依らない部分**（`Spec`）と**出力ごとの部分**（`OutputView`）に分けて送る。`View` はこの二つを合わせたもので中身は変わらず、トランスパイラには SDK が合成した `View` を渡す。正本は `ir.hozo` の `Spec`、`OutputView`。

- **合わせ方**: `View` の `version` と `namespaces` は `Spec` から、`viewer`・`config`・`files`・`entries`・`ops` は `OutputView` から取る。`View.program` は `Spec.program` の `viewer` 名前空間の `Namespace.decls` 末尾に `synthesized` をそのまま足したもの（他の名前空間・項目は `Spec.program` のまま）。
- 分け方の理由: `program`（仕様全体）と `namespaces` はどの出力でも同一で要求サイズの大半を占める。一方 `ops` と `synthesized` は `viewer` で決まり、`config`・`files`・`entries` は単位ごとに変わる。
- `Spec` と `OutputView` のフィールドはどれも省略しない（値がなければ `[]` か `{}`）。JSON での並びは `ir.hozo` のフィールド順、`ops` のキーは FQN の辞書順。

## JSON

- フィールド名は `plugins/language/spec/ir.hozo` の通り（lowerCamelCase）、`kind` が判別子。読み書きの規則は言語の基底への約束（`plugins/language/spec/language.hozo` の `language.contracts.Base` の `JSON` と `UnionJSON`）に従い、IR では書き出し側を以下のように絞る。
- 省略可能（`?`）フィールドは値がなければキーごと省略し、空の列は `[]` で出す。`null` は出さない（決定 LANG_ADR80: `Op.returns` が void、または `Op.body` が葉の場合も同様にキーごと省略）。読み取り側は `null` をキーなしと同等に扱う。
- 数値は JSON の number。`duration` は整数（ナノ秒）。`int` は 64 ビット範囲に収まることを検査 LIT_REQ1（`main/docs/types.md`「診断」）で保証する。
- 列の順序はこの文書の「原則」の通りで、同じ入力から同じバイト列になる。`ops` のキーは FQN の辞書順。
- 版の照合は `plugins/language/docs/plugin-protocol.md`「要求と応答」。

## 版

`Program.version` と `View.version` は同じ値で、現行版は `"0.38"`（決定 LANG_ADR63）。次のいずれかが変わったときに版を上げる。

- `Program` / `View` の構造、またはプラグインとのやり取りの形（`plugins/language/docs/plugin-protocol.md`「要求と応答」）
- IR が決める名前のうち、プラグインがその値で出力を分岐するもの（核の型名、標準の分類のケース名）

構造もやり取りの形も変わらず値の意味だけが変わる変更では版を上げない（例: 配線の op の `Op.carried` が空でないことがあり、その `Signature` が運ばれたものを含む変更は 0.6 の中で行った）。

- **版が覆う範囲**: IR の構造とやり取りの形に加え、マニフェストのキー（`plugins/language/docs/plugin-protocol.md`「マニフェスト `hozo-plugin.toml`」）と、語彙プラグインが配る語彙宣言（`main/docs/vocab.md`「語彙のプラグインが配る語彙」）。キーや宣言の追加はマイナー版を、削除や意味変更はメジャー版を上げる（1.0 以降で有効）。
- **0.x の運用**: `1.0` は最初の外部公開版が名乗る。それまでの 0.x ではあらゆる変更で版を上げ、hozoc とプラグインの版を完全一致させる（`plugins/language/docs/plugin-protocol.md`「版の合わせ方」）。
- **1.0 以降の上げ方**: `<major>.<minor>` 形式。追加のみの変更（フィールド・値の種別・direction の追加）はマイナー版を上げ、破壊的変更（削除・意味変更・分岐に使う名前の変更）のみメジャー版を上げてマイナー版を 0 に戻す。互換性の照合と未知フィールドの扱いは `plugins/language/docs/plugin-protocol.md`「版の合わせ方」。

過去の版ごとの変更履歴は git の履歴に残す。
