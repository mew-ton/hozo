# 語彙

## この文書が決めること

語彙のファイルの読み込み方（「読み込み」「語彙の名前空間」）と、語彙のプラグインが配る語彙の一覧（「語彙のプラグインが配る語彙」）。

**hozoc が同梱する語彙は、ない**（決定 MAIN_ADR1）。語彙の宣言と解説の持ち主は、それぞれの語彙のプラグインが配るファイル。

## 読み込み

hozoc が読む語彙のファイルは、プラグインのマニフェストの `vocabulary` の `.hozo`（`plugins/language/spec/plugin-protocol.hozo`「マニフェスト `hozo-plugin.toml`」。決定 MAIN_ADR307、LANG_ADR57、MAIN_ADR1）。プロジェクトのファイルの一部として読む（順序は `plugins/language/spec/ir-spec.hozo`「原則」。`Span.file` の形は `plugins/language/spec/ir-spec.hozo`「Program」）。

読むのは、次の三つのプラグインのものだけ。同じプラグインの語彙は、一度だけ読む。

1. 使うプラグイン（そのプラグインのトランスパイラが、どれかの単位の `transpilers` に書かれている。`plugins/language/spec/plugin-protocol.hozo`「探索」）。
2. 使うトランスパイラが、マニフェストの `requires` に、名前を書いたプラグイン（プラグインへの依存。`main/docs/config.md`「基底と相乗り」）。`go-http` を並べれば、`go-http` が `requires` に書いた、語彙のプラグイン `http` の語彙を読む。
3. 設定の `[hozo].vocabularies` に、名前を書いたプラグイン。語彙を使うのに、それを実装するトランスパイラを並べていないプロジェクト（設計だけの段階の仕様など）が、語彙を読むための道。名前は、入っているプラグインの名前で、そのマニフェストが `vocabulary` を一つ以上持つこと（そうでなければ CFG_REQ20）。同じ名前を二度書けば CFG_REQ3。

- **入っているだけのプラグインの語彙は、読まない。** 入れただけで、使っていないプラグインの宣言がプロジェクトの名前に加わらないようにするため（名前の衝突は NS_REQ3 / RES_REQ6）。
- **読んでいない語彙のデコレータを書けば、RES_REQ1**（`@http.get` を書いたのに、三つのどれにも当たらない）。設定のないプロジェクト（`hozo.toml` がない）は、プラグインを探さないので、語彙を読めない。
- **語彙の名前空間には、仕様から、宣言を足せない**（「語彙の名前空間」。RES_REQ8）。出発点の例（§3.2、§6.5: `valid` に、自前の制約を足す）は、書けない: 自前の宣言は、自分の名前空間に置く（決定 LANG_ADR291、VALID_ADR1）。語彙のファイルどうしは、同じ名前空間に宣言できる（プラグインの語彙が、標準の語彙の名前空間に足す。名前が当たれば RES_REQ6 / NS_REQ3）。
- 語彙のファイルは `hozoc lsp` の定義へジャンプの飛び先になる。内容を読み取り専用の仮想文書として返す（`main/spec/lsp.hozo` の `Requirement.Project`）。

## 語彙の名前空間

**語彙の名前空間**は、語彙のファイル（`Span.file` が `hozo:` で始まる。`plugins/language/spec/ir-spec.hozo`「Program」）が、`namespace` のブロックで宣言した名前空間と、その下の名前空間。語彙のプラグインが配る語彙（`http`、`browser`、`cli`、`prd` など）は、どれも、同じに数える。

**語彙の名前空間は、閉じている**（決定 LANG_ADR291）: プロジェクトの仕様のファイルは、語彙の名前空間と、その下に、宣言も、名前空間も、足せない（`namespace http { … }`、`namespace browser.shop { … }` は RES_REQ8。`main/docs/resolve.md`「名前空間の併合と重複」）。使うこと（`@http.post`、`throws http.BadRequest`、単位の `namespace = "http"`）は、できる。

- 理由: 語彙に宣言を足しても、仕様が、重複（RES_REQ6）で壊れない（足すのは、小さい版: `plugins/language/spec/ir-spec.hozo`「版」）。
- 語彙が宣言したのが、下の名前空間だけなら、上は、閉じない（プラグインの語彙が `namespace acme.auth` を宣言しても、仕様は `namespace acme` を書ける）。
- 語彙のファイルどうしが、同じ名前空間を宣言したときは、今は、併合する。二つのプラグインが同じ名前空間を持てば、読み込むときに error にすると決めた（決定 LANG_ADR301）。実装は、まだ（#134）。

語彙の名前空間も、単位の `namespace` に書ける（`main/docs/config.md`「単位の対象」）。語彙の型（`http` の例外、`browser.page.Route` など）を使う出力は、その語彙の名前空間に、同じ基底の単位を要る（`main/docs/config.md`「型の置き場」）。語彙のファイルの宣言は、単位の `in` によらず、いつも単位の対象の宣言（`main/docs/config.md`「in」）。デコレータだけの語彙（`valid`、`db`、`cli` など）は、型を持たないので、単位は要らない。

## 語彙のプラグインが配る語彙

語彙の宣言と意味解説、および出典からの変更点の正本は、各語彙プラグインがマニフェストの `vocabulary` で配るファイル（決定 LANG_ADR57、MAIN_ADR1）。読み込み規則は「読み込み」。

| プラグイン | ファイル | 名前空間 | 本体（確かめる決まり） |
|---|---|---|---|
| `http` | `plugins/http/spec/http.hozo` | `http`（宣言と解説）、`http.contracts`（実装するトランスパイラが満たす約束） | 持つ（使い方の決まり: `plugins/http/spec/requirements.hozo` の要求 `hozo.http.Requirement`。HTTP_REQ7〜） |
| `db` | `plugins/db/spec/db.hozo` | `db`、`db.contracts` | 持つ（使い方の決まり: `plugins/db/spec/requirements.hozo` の要求 `hozo.db.Requirement`。DB_REQ11〜） |
| `valid` | `plugins/valid/spec/valid.hozo` | `valid`、`valid.contracts` | 持つ（使い方の決まり: `plugins/valid/spec/requirements.hozo` の要求 `hozo.valid.Requirement`。VALID_REQ3〜） |
| `cli` | `plugins/cli/spec/cli.hozo` | `cli`、`cli.contracts`（決定 CLI_ADR1） | 持つ（使い方の決まり: `plugins/cli/spec/requirements.hozo` の要求 `hozo.cli.Requirement`。CLI_REQ1〜） |
| `design` | `plugins/design/spec/prd.hozo`、`plugins/design/spec/adr.hozo` | `prd` と配下の `prd.actor`・`prd.usecase`・`prd.business`（設計図の語彙）、`prd.contracts`（要求テストの口の約束。決定 DESIGN_ADR7）、`adr`（決定記録の語彙。決定 DESIGN_ADR20） | 持たない |
| `browser` | `plugins/browser/spec/browser.hozo` | `browser` と、その下の `browser.page` | 持たない |
| `fs` | `plugins/fs/spec/fs.hozo` | `fs` | 持たない |
| `language` | `plugins/language/spec/language.hozo`、`ir.hozo`、`plugin.hozo`、`error.hozo` | `language.contracts`（基底の約束。決定 LANG_ADR102）、`language.ir`（IR）、`language.plugin`（プロトコル。決定 LANG_ADR76）、デコレータ `error` と `error.Severity`（決定 LANG_ADR109。書き方は `plugins/language/spec/plugin-requirements.hozo`「誤りは、要求に反した例外」） | 持たない |

- **語彙のプラグインが語彙を持つ**: 宣言（デコレータ・例外・model）と実装非依存の意味は語彙プラグインが定義し、言語実装側プラグイン（`go-http`、`go-sqlite`、`go-valid`、`go-cli`、`go-design`）がその上に言語・保存先固有の意味を重ねる。
- **検証ロジックを持たない語彙プラグインは本体を持たない**: マニフェストには `vocabulary` だけを書き `wasm` を省略する（`plugins/language/spec/plugin-protocol.hozo`「マニフェスト `hozo-plugin.toml`」）。起動されない。
- **ファイル分割**: 原則として最外の名前空間ごとに 1 ファイルとし（`browser.hozo`、`prd.hozo`）、子名前空間は入れ子の `namespace` で書く。
  - 大きい語彙は子名前空間ごとに分割してよい（`language` は `language.hozo`・`ir.hozo`・`plugin.hozo` に分割。`error.hozo` はグローバルなデコレータ `error` と名前空間 `error` を持つ例外）。
- **約束の置き場**: `<語彙>.contracts` 配下に置く（唯一の例外はグローバルな `@error`。重さのみ名前空間 `error` 配下）。語彙を使うだけの仕様は `<語彙>.contracts` を使わない。
- 標準プラグインのラインナップは実装を進めながら決める。配布方法は未決: #147。
- 通信の運び方（標準入出力 JSON・JSON-RPC 等）や設定ファイル形式（TOML 等）を記述する語彙はまだない（未決: #337、#340）。
- **約束の名前空間はどの単位の対象にもならない**: 語彙プラグインがマニフェストの `contracts` に明記する（`plugins/language/spec/plugin-protocol.hozo`「マニフェスト `hozo-plugin.toml`」）。
  - 単位の `namespace = "http"` は子名前空間も対象とするが、`http.contracts` は出力されない。名前で参照すること（`go-design` のオプション `requirements` 等）は可能。

### 解釈されなくてよいデコレータ

核の印 `@hint`（`main/docs/grammar.md`「decorator の宣言」）を持つ標準語彙デコレータは、語彙プラグイン `design` が配る次の 2 系統（決定 DESIGN_ADR18、DESIGN_ADR7）。

- 設計図の語彙の 7 つ: `prd.ref`、`prd.retired`、`prd.actor.human`、`prd.actor.bot`、`prd.actor.ai`、`prd.usecase.of`、`prd.business.flow`
- 決定記録の語彙 `adr` のすべてのデコレータ

これらを読むトランスパイラ（`go-design`、`rust-design`）を並べていない設定で使っても warning（CFG_REQ19。`main/docs/config.md`「解釈するトランスパイラ」）は出ない。

- 理由: どれも振る舞いや出力の中身に影響せず設計を説明するだけのため。
- 語彙プラグイン `language` の `@error` も `@hint` を持つ。これはトランスパイラではなくプラグインのテスト（`main/hozotest` の `ErrorCodes`）が読むため。
- その他の語彙のデコレータ（`db`、`http`、`valid`、`cli`、`browser`、`browser.page`、`fs`）は `@hint` を持たない。状態の置き場（`fs.files`、`browser.localStorage`）も振る舞いに効くため、解釈するトランスパイラがない設定で単位の対象に書けば CFG_REQ19 が出る（人が中身を書いている事実の提示）。

## 語彙のプラグインが配らない語彙

- `cache`（§4.2）: 今のスコープでは考えない。

## 語彙の意味の実装

語彙の宣言は名前と説明と関係だけ（§2）。意味をコードにするのは:

| 語彙 | 実装 |
|---|---|
| `valid`（言語に依らない決まり: 制約の意味、使い方の検査） | 語彙のプラグイン `valid`（制約の意味は `plugins/valid/spec/valid.hozo`、使い方の検査は `plugins/valid/spec/requirements.hozo`） |
| `valid` の標準の制約（確かめる関数） | `go-valid`（`plugins/go-valid/spec/go-valid.hozo`） |
| `cli`（言語に依らない決まり: 引数の解釈、終了コード、表示、使い方） | 語彙のプラグイン `cli`（`plugins/cli/spec/cli.hozo` の約束 `cli.contracts.Run`） |
| `cli`（Go の CLI） | `go-cli`（`plugins/go-cli/spec/go-cli.hozo`。hozoc 自身は、`main/hozo.toml` の単位の `transpilers = ["go", "go-valid", "go-cli"]` で使う） |
| `fs` | 語彙を実装するプラグインはない。`@fs.files` は読むトランスパイラがなく、印のまま（`plugins/go/spec/go.hozo` の `Requirement.GO_REQ9`）。解釈するトランスパイラがないので、単位の対象に書けば、CFG_REQ19 の warning が出る（hozoc 自身の仕様で、二か所。「解釈されなくてよいデコレータ」） |
| `http`（言語に依らない決まり: 経路、通信の上の形、使い方の検査） | 語彙のプラグイン `http`（`plugins/http/spec/requirements.hozo`） |
| `http`（サーバー） | `go-http`（`plugins/go-http/spec/go-http.hozo`） |
| `db` | `go-sqlite`（`plugins/go-sqlite/spec/go-sqlite.hozo`） |
| `http`（クライアント）/ `browser.localStorage` / `browser.page` | 段階 5 のプラグイン |
| `prd`（言語に依らない決まり: 要求のテストの入れ物の口の、どのケースが要求か、指している設計、二つの warning。フローの E2E テストの口の、どの op がフローか、口の振る舞い、フローを断る条件） | 語彙のプラグイン `design`（`plugins/design/spec/prd.hozo` の約束 `prd.contracts.RequirementTests`、`prd.contracts.FlowTests`） |
| `prd.usecase` / `prd.business` / `prd` | `go-design`（`plugins/go-design/spec/go-design.hozo`）: `prd.business.flow` の op に、E2E テストの口。`prd.usecase.of` は、フローが呼べる op の印。`prd.ref` は、要求を指している設計の一覧（要求ごとの、テストの入れ物の口のコメントと、どこからも指されていない要求の warning）。Rust は `rust-design`（`plugins/rust-design/spec/rust-design.hozo`）: 同じ二つの口を、Rust で出す。どちらも並べない単位では、印のまま |
| `prd.actor` | まだ、ない。読むトランスパイラがなく、印のまま（`@hint` を持つので、CFG_REQ19 は出ない。「解釈されなくてよいデコレータ」） |
