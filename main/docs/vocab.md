# 語彙

## この文書が決めること

語彙のファイルの読み込み方（「読み込み」「語彙の名前空間」）と、語彙のプラグインが配る語彙の一覧（「語彙のプラグインが配る語彙」）。

**hozoc が同梱する語彙は、ない**（決定 MAIN_ADR294）。語彙の宣言と解説の持ち主は、それぞれの語彙のプラグインが配るファイル。

## 読み込み

hozoc が読む語彙のファイルは、プラグインのマニフェストの `vocabulary` の `.hozo`（`plugins/language/docs/plugin-protocol.md`「マニフェスト」。決定 MAIN_ADR292、LANG_ADR385、LANG_ADR99、MAIN_ADR294）。プロジェクトのファイルの一部として読む（順序は `plugins/language/docs/ir.md`「原則」。`Span.file` の形は `plugins/language/docs/ir.md`「Program」）。

読むのは、次の三つのプラグインのものだけ。同じプラグインの語彙は、一度だけ読む。

1. 使うプラグイン（そのプラグインのトランスパイラが、どれかの単位の `transpilers` に書かれている。`plugins/language/docs/plugin-protocol.md`「探索」）。
2. 使うトランスパイラが、マニフェストの `requires` に、名前を書いたプラグイン（プラグインへの依存。`main/docs/config.md`「基底と相乗り」）。`go-http` を並べれば、`go-http` が `requires` に書いた、語彙のプラグイン `http` の語彙を読む。
3. 設定の `[hozo].vocabularies` に、名前を書いたプラグイン。語彙を使うのに、それを実装するトランスパイラを並べていないプロジェクト（設計だけの段階の仕様など）が、語彙を読むための道。名前は、入っているプラグインの名前で、そのマニフェストが `vocabulary` を一つ以上持つこと（そうでなければ CFG_REQ20）。同じ名前を二度書けば CFG_REQ3。

- **入っているだけのプラグインの語彙は、読まない。** 入れただけで、使っていないプラグインの宣言がプロジェクトの名前に加わらないようにするため（名前の衝突は NS_REQ3 / RES_REQ6）。
- **読んでいない語彙のデコレータを書けば、RES_REQ1**（`@http.get` を書いたのに、三つのどれにも当たらない）。設定のないプロジェクト（`hozo.toml` がない）は、プラグインを探さないので、語彙を読めない。
- **語彙の名前空間には、仕様から、宣言を足せない**（「語彙の名前空間」。RES_REQ8）。出発点の例（§3.2、§6.5: `valid` に、自前の制約を足す）は、書けない: 自前の宣言は、自分の名前空間に置く（決定 LANG_ADR291、VALID_ADR2）。語彙のファイルどうしは、同じ名前空間に宣言できる（プラグインの語彙が、標準の語彙の名前空間に足す。名前が当たれば RES_REQ6 / NS_REQ3）。
- 語彙のファイルは `hozoc lsp` の定義へジャンプの飛び先になる。内容を読み取り専用の仮想文書として返す（`main/spec/lsp.hozo` の `Requirement.Project`）。

## 語彙の名前空間

**語彙の名前空間**は、語彙のファイル（`Span.file` が `hozo:` で始まる。`plugins/language/docs/ir.md`「Program」）が、`namespace` のブロックで宣言した名前空間と、その下の名前空間。語彙のプラグインが配る語彙（`http`、`browser`、`cli`、`prd` など）は、どれも、同じに数える。

**語彙の名前空間は、閉じている**（決定 LANG_ADR291）: プロジェクトの仕様のファイルは、語彙の名前空間と、その下に、宣言も、名前空間も、足せない（`namespace http { … }`、`namespace browser.shop { … }` は RES_REQ8。`main/docs/resolve.md`「名前空間の併合と重複」）。使うこと（`@http.post`、`throws http.BadRequest`、単位の `namespace = "http"`）は、できる。

- 理由: 語彙に宣言を足しても、仕様が、重複（RES_REQ6）で壊れない（足すのは、小さい版: `plugins/language/docs/ir.md`「版」）。
- 語彙が宣言したのが、下の名前空間だけなら、上は、閉じない（プラグインの語彙が `namespace acme.auth` を宣言しても、仕様は `namespace acme` を書ける）。
- 語彙のファイルどうしが、同じ名前空間を宣言したときは、今は、併合する。二つのプラグインが同じ名前空間を持てば、読み込むときに error にすると決めた（決定 LANG_ADR301）。実装は、まだ（#134）。

語彙の名前空間も、単位の `namespace` に書ける（`main/docs/config.md`「単位の対象」）。語彙の型（`http` の例外、`browser.page.Route` など）を使う出力は、その語彙の名前空間に、同じ基底の単位を要る（`main/docs/config.md`「型の置き場」）。語彙のファイルの宣言は、単位の `in` によらず、いつも単位の対象の宣言（`main/docs/config.md`「in」）。デコレータだけの語彙（`valid`、`db`、`cli` など）は、型を持たないので、単位は要らない。

この節の細部は、決定 LANG_ADR369 が決めた。

## 語彙のプラグインが配る語彙

語彙の宣言と、その意味の解説と、出典から変えたところの持ち主は、語彙のプラグインが、マニフェストの `vocabulary` で配るファイル（決定 LANG_ADR385、MAIN_ADR294）。読み込みは「読み込み」。

| プラグイン | ファイル | 名前空間 | 本体（確かめる決まり） |
|---|---|---|---|
| `http` | `plugins/http/spec/http.hozo` | `http`（宣言と解説）、`http.contracts`（実装するトランスパイラが満たす約束） | 持つ（使い方の決まり: `plugins/http/spec/requirements.hozo` の要求 `hozo.http.Requirement`。HTTP_REQ7〜） |
| `db` | `plugins/db/spec/db.hozo` | `db`、`db.contracts` | 持つ（使い方の決まり: `plugins/db/spec/requirements.hozo` の要求 `hozo.db.Requirement`。DB_REQ11〜） |
| `valid` | `plugins/valid/spec/valid.hozo` | `valid`、`valid.contracts` | 持つ（使い方の決まり: `plugins/valid/spec/requirements.hozo` の要求 `hozo.valid.Requirement`。VALID_REQ3〜） |
| `cli` | `plugins/cli/spec/cli.hozo` | `cli`、`cli.contracts`（決定 CLI_ADR1） | 持つ（使い方の決まり: `plugins/cli/spec/requirements.hozo` の要求 `hozo.cli.Requirement`。CLI_REQ1〜。決定 CLI_ADR2） |
| `design` | `plugins/design/spec/prd.hozo`、`plugins/design/spec/adr.hozo` | `prd` と、その下の `prd.actor`、`prd.usecase`、`prd.business`（設計の図の語彙）、`prd.contracts`（要求のテストの入れ物の口を出すトランスパイラが満たす約束。決定 DESIGN_ADR42）。`adr`（決定の記録の語彙。決定 DESIGN_ADR28） | 持たない |
| `browser` | `plugins/browser/spec/browser.hozo` | `browser` と、その下の `browser.page` | 持たない |
| `fs` | `plugins/fs/spec/fs.hozo` | `fs` | 持たない |
| `language` | `plugins/language/spec/language.hozo`、`ir.hozo`、`plugin.hozo`、`error.hozo` | `language.contracts`（言語の基底のトランスパイラが満たす約束。決定 LANG_ADR102）、`language.ir`（IR）、`language.plugin`（プラグインとのやり取り）。プラグインを呼ぶ側と、プラグインが、どちらも知る、口の形（決定 LANG_ADR103）。デコレータは、`error` 一つ（仕様を断るときの例外に付ける。重さは `error.Severity`。決定 LANG_ADR109。書き方は `plugins/language/docs/requirements.md`「誤りは、要求に反した例外」） | 持たない |

- **語彙のプラグインが、語彙を持つ**: 宣言（デコレータ、例外、model）と、実装に依らない範囲の意味を、語彙のプラグインが言う。語彙を実装するプラグイン（`go-http`、`go-sqlite`、`go-valid`、`go-cli`、`go-design`）の仕様は、その上に、その言語と保存先での具体の意味を重ねる。実装するプラグインを使う人は、そのプラグインの仕様を読む。
- **確かめる決まりを持たない語彙のプラグインは、本体を持たない**: マニフェストは、`vocabulary` だけを書き、`wasm` を省く（`plugins/language/docs/plugin-protocol.md`「マニフェスト `hozo-plugin.toml`」）。起動されない。
- **ファイルは、いちばん外側の名前空間ごとに、一つ**（`browser.hozo` が `browser` と `browser.page`、`prd.hozo` が `prd` と、その下の三つ）。下の名前空間は、入れ子の `namespace` で書く。大きい語彙は、下の名前空間ごとに、ファイルを分けてよい（`language` は、`language.hozo`、`ir.hozo`、`plugin.hozo` の三つ。`error.hozo` は、別: 名前空間のないデコレータ `error` と、名前空間 `error`。前の三つは、どれも、いちばん外側は `language`）。
- 出典（設計書 §4.2 と `examples/hozoc.hozo`。`docs/README.md`「設計書という呼び名」）にある語彙は、ファイルの中身に、出典の宣言を、そのまま写す。ドキュメンテーションコメントも写す（ホバーに出るため）。ただし、出典の書き方のうち、言語からなくしたものは直す: 省略可能な引数の `x?: T` は `x: T?` に（`length(min: int?, max: int?)`、`route(path: string, from: any state?, onInvalid: any effect?)`）、節に並べるものの区切りの `|` は `,` に（`decorator fn get(path: string): throws ServerError, NetworkError;`。決定 LANG_ADR406）。どちらも `main/docs/grammar.md`「決めたこと」。
- **約束は、語彙の名前空間の下の `<語彙>.contracts` に置く**: 語彙のプラグインが配るものは、自分の名前空間の下にある。例外は、デコレータ `error` だけ: 名前空間の下に置かず、`@error` と書く（重さの値は、名前空間 `error` の下。決定 LANG_ADR109）。語彙を使うだけの仕様は、`<語彙>.contracts` を使わない。
- どの語彙を、標準のプラグインとして配るかは、プラグインを作りながら決める。今の並びは、出発点の例から来たもの。プラグインの配り方は、未決: #147。
- やり取りの運び方（標準入出力の JSON、JSON-RPC など）を言う語彙と、ファイルの形（TOML）と鍵を省いたときの値を言う語彙は、ない（未決: #337、#340）。
- **約束の名前空間は、どの単位の対象にもならない**: 語彙のプラグインが、マニフェストの `contracts` に書く（`plugins/language/docs/plugin-protocol.md`「マニフェスト `hozo-plugin.toml`」）。単位の `namespace = "http"` は、下の名前空間も対象にするが（`main/docs/config.md`「単位の対象」）、`http.contracts` は、出力されない: `http` の型の置き場の単位を持つプロジェクトに、約束の出力が出ない。名前で指すこと（実装するプラグインのプロジェクトの、`go-design` のオプション `requirements`）は、できる。

### 解釈されなくてよいデコレータ

語彙のプラグインが配る語彙で、核の印 `@hint`（`main/docs/grammar.md`「decorator の宣言」）を持つのは、語彙のプラグイン design が配る二つの語彙: 設計の図の語彙の七つ（`prd.ref`、`prd.retired`、`prd.actor.human`、`prd.actor.bot`、`prd.actor.ai`、`prd.usecase.of`、`prd.business.flow`。決定 DESIGN_ADR18、DESIGN_ADR29）と、決定の記録の語彙 `adr` の、すべて。読むトランスパイラ（`go-design`、`rust-design`）を並べていない設定で書いても、warning（CFG_REQ19。`main/docs/config.md`「解釈するトランスパイラ」）は、出ない。

- 理由: どれも、振る舞いにも、出力の中身にも効かず、設計を説明するだけ。読まれなくても、落ちるものがない。
- 語彙のプラグイン language が配るデコレータ `error` も、`@hint` を持つ。理由は、別: 読むのは、プラグインのテスト（`main/hozotest` の `ErrorCodes`）で、トランスパイラではない。
- ほかの語彙のデコレータ（`db`、`http`、`valid`、`cli`、`browser`、`browser.page`、`fs`）は、持たない。状態の置き場（`fs.files`、`browser.localStorage`）も、振る舞いに効くので、持たない: 解釈するトランスパイラのいない設定で、単位の対象に書けば、CFG_REQ19 が出る（人が中身を書いている、という事実の提示）。

## 語彙のプラグインが配らない語彙

- `cache`（§4.2）: 今のスコープでは考えない（決定 REPO_ADR116）。

## 語彙の意味の実装

語彙の宣言は名前と説明と関係だけ（§2）。意味をコードにするのは:

| 語彙 | 実装 |
|---|---|
| `valid`（言語に依らない決まり: 制約の意味、使い方の検査） | 語彙のプラグイン `valid`（制約の意味は `plugins/valid/spec/valid.hozo`、使い方の検査は `plugins/valid/docs/plugin-valid.md`） |
| `valid` の標準の制約（確かめる関数） | `go-valid`（`plugins/go-valid/spec/go-valid.hozo`） |
| `cli`（言語に依らない決まり: 引数の解釈、終了コード、表示、使い方） | 語彙のプラグイン `cli`（`plugins/cli/spec/cli.hozo` の約束 `cli.contracts.Run`） |
| `cli`（Go の CLI） | `go-cli`（`plugins/go-cli/spec/go-cli.hozo`。hozoc 自身は、`main/hozo.toml` の単位の `transpilers = ["go", "go-valid", "go-cli"]` で使う） |
| `fs` | 語彙を実装するプラグインはない。`@fs.files` は読むトランスパイラがなく、印のまま（`plugins/go/spec/go.hozo` の `Requirement.GO_REQ9`）。解釈するトランスパイラがないので、単位の対象に書けば、CFG_REQ19 の warning が出る（hozoc 自身の仕様で、二か所。「解釈されなくてよいデコレータ」） |
| `http`（言語に依らない決まり: 経路、通信の上の形、使い方の検査） | 語彙のプラグイン `http`（`plugins/http/docs/plugin-http.md`） |
| `http`（サーバー） | `go-http`（`plugins/go-http/spec/go-http.hozo`） |
| `db` | `go-sqlite`（`plugins/go-sqlite/spec/go-sqlite.hozo`） |
| `http`（クライアント）/ `browser.localStorage` / `browser.page` | 段階 5 のプラグイン |
| `prd`（言語に依らない決まり: 要求のテストの入れ物の口の、どのケースが要求か、指している設計、二つの warning。フローの E2E テストの口の、どの op がフローか、口の振る舞い、フローを断る条件） | 語彙のプラグイン `design`（`plugins/design/spec/prd.hozo` の約束 `prd.contracts.RequirementTests`、`prd.contracts.FlowTests`） |
| `prd.usecase` / `prd.business` / `prd` | `go-design`（`plugins/go-design/docs/plugin-go-design.md`）: `prd.business.flow` の op に、E2E テストの口。`prd.usecase.of` は、フローが呼べる op の印。`prd.ref` は、要求を指している設計の一覧（要求ごとの、テストの入れ物の口のコメントと、どこからも指されていない要求の warning）。Rust は `rust-design`（`plugins/rust-design/spec/rust-design.hozo`）: 同じ二つの口を、Rust で出す。どちらも並べない単位では、印のまま |
| `prd.actor` | まだ、ない。読むトランスパイラがなく、印のまま（`@hint` を持つので、CFG_REQ19 は出ない。「解釈されなくてよいデコレータ」） |
