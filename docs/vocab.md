# 標準の語彙

## この文書が決めること

語彙のファイルの読み込み方（「読み込み」「語彙の名前空間」）と、hozoc が同梱して常に読み込む語彙（`vocab/*.hozo`: `browser`、`fs`、`prd`。「同梱する語彙」）。同梱する語彙の宣言の持ち主は、この文書と `vocab/*.hozo`。出どころは、設計書 §4.2 と `examples/hozoc.hozo`（`docs/README.md`「設計書という呼び名」）で、そこから変えたものがある。

語彙 `http`、`db`、`valid` の宣言と解説の持ち主は、それぞれの語彙のプラグインが配るファイル（「語彙のプラグインが配る語彙」。決定 D819）。

## 読み込み

hozoc が読む語彙のファイルは、二種類（決定 D815、D819）。どちらも、プロジェクトのファイルの一部として読む（順序は `docs/ir.md`「原則」。`Span.file` の形は `docs/ir.md`「Program」）。

- **同梱の語彙**（`vocab/*.hozo`）: hozoc のバイナリに埋め込み（Go の `embed`）、`hozoc build --no-emit` / `emit` / `lsp` が、いつも読む。設定も、プラグインも、要らない。
- **プラグインの語彙**（プラグインのマニフェストの `vocabulary` の `.hozo`。`docs/plugin-protocol.md`「マニフェスト」）: 読むのは、次の三つのプラグインのものだけ。同じプラグインの語彙は、一度だけ読む。
  1. 使うプラグイン（そのプラグインのトランスパイラが、どれかの単位の `transpilers` に書かれている。`docs/plugin-protocol.md`「探索」）。
  2. 使うトランスパイラが、マニフェストの `requires` に、名前を書いたプラグイン（プラグインへの依存。`docs/config.md`「基底と相乗り」）。`go-http` を並べれば、`go-http` が `requires` に書いた、語彙のプラグイン `http` の語彙を読む。
  3. 設定の `[hozo].vocabularies` に、名前を書いたプラグイン。語彙を使うのに、それを実装するトランスパイラを並べていないプロジェクト（設計だけの段階の仕様など）が、語彙を読むための道。名前は、入っているプラグインの名前で、そのマニフェストが `vocabulary` を一つ以上持つこと（そうでなければ CFG-27）。同じ名前を二度書けば CFG-7。
- **入っているだけのプラグインの語彙は、読まない。** 入れただけで、使っていないプラグインの宣言がプロジェクトの名前に加わらないようにするため（名前の衝突は NS-3 / RES-6）。
- **読んでいない語彙のデコレータを書けば、RES-1**（`@http.get` を書いたのに、上の三つのどれにも当たらない）。設定のないプロジェクト（`hozo.toml` がない）は、プラグインを探さないので、読めるのは、同梱の語彙だけ。
- **語彙の名前空間には、仕様から、宣言を足せない**（「語彙の名前空間」。RES-8）。出発点の例（§3.2、§6.5: `valid` に、自前の制約を足す）は、書けない: 自前の宣言は、自分の名前空間に置く（決定 D456、D463）。語彙のファイルどうしは、同じ名前空間に宣言できる（プラグインの語彙が、標準の語彙の名前空間に足す。名前が当たれば RES-6 / NS-3）。
- 語彙のファイルは `hozoc lsp` の定義へジャンプの飛び先になる。内容を読み取り専用の仮想文書として返す（`docs/lsp.md`）。

## 語彙の名前空間

**語彙の名前空間**は、語彙のファイル（`Span.file` が `hozo:` で始まる。`docs/ir.md`「Program」）が、`namespace` のブロックで宣言した名前空間と、その下の名前空間。同梱の語彙（`browser`、`browser.page`、`prd` など）も、プラグインの語彙（`http`、`valid`、`cli` など）も、同じに数える。

**語彙の名前空間は、閉じている**（決定 D456）: プロジェクトの仕様のファイルは、語彙の名前空間と、その下に、宣言も、名前空間も、足せない（`namespace http { … }`、`namespace browser.shop { … }` は RES-8。`docs/resolve.md`「名前空間の併合と重複」）。使うこと（`@http.post`、`throws http.BadRequest`、単位の `namespace = "http"`）は、できる。

- 理由: 語彙に宣言を足しても、仕様が、重複（RES-6）で壊れない（足すのは、小さい版: `docs/ir.md`「版」）。
- 語彙が宣言したのが、下の名前空間だけなら、上は、閉じない（プラグインの語彙が `namespace acme.auth` を宣言しても、仕様は `namespace acme` を書ける）。
- 語彙のファイルどうしが、同じ名前空間を宣言したときは、今は、併合する（決めていない点: `docs/open.md`「語彙とプラグイン」）。

語彙の名前空間も、単位の `namespace` に書ける（`docs/config.md`「単位の対象」）。語彙の型（`http` の例外、`browser.page.Route` など）を使う出力は、その語彙の名前空間に、同じ基底の単位を要る（`docs/config.md`「型の置き場」）。語彙のファイルの宣言は、単位の `in` によらず、いつも単位の対象の宣言（`docs/config.md`「in」）。デコレータだけの語彙（`valid`、`db`、`cli` など）は、型を持たないので、単位は要らない。

この節の細部は、決定 D735 が決めた。

## 同梱する語彙

| ファイル | 中身 | 出典 |
|---|---|---|
| `vocab/browser.hozo` | `namespace browser { localStorage }` と、その下の `namespace page { Aborted / Route / Query / path / query / route / dialog / fallback / interaction }`（FQN は `browser.page.*`） | §4.2。出典は、グローバルの `localStorage` と、名前空間 `page`。`browser` の下に動かした（決定 D455、D462） |
| `vocab/fs.hozo` | `namespace fs { files }` | `examples/hozoc.hozo` |
| `vocab/prd.hozo` | `namespace prd { ref }` と、その下の `namespace actor { human / bot / ai }`、`namespace usecase { of }`、`namespace business { flow }`（FQN は `prd.actor.*`、`prd.usecase.*`、`prd.business.*`） | 決定 D364、D366、D377、D378。三つを `prd` の下に動かした（同 455） |

- **ファイルは、いちばん外側の名前空間ごとに、一つ**（`browser.hozo` が `browser` と `browser.page`、`prd.hozo` が `prd` と、その下の三つ）。下の名前空間は、入れ子の `namespace` で書く。
- 各ファイルの中身は出典の宣言をそのまま写す。ドキュメンテーションコメントも写す（ホバーに出るため）。ただし、出典の書き方のうち、言語からなくしたものは直す: 省略可能な引数の `x?: T` は `x: T?` に（`length(min: int?, max: int?)`、`route(path: string, from: any state?, onInvalid: any effect?)`）、節に並べるものの区切りの `|` は `,` に（`decorator fn get(path: string): throws ServerError, NetworkError;`。決定 S25）。どちらも `docs/grammar.md`「決めたこと」。
- `prd` と、その下の `prd.actor`、`prd.usecase`、`prd.business` は、設計書にはない。設計の図（ユースケース図、業務フロー図、要求の文書）から決めたもので、中身は「設計の図の語彙」。
- `fs` は `examples/hozoc.hozo` では同じファイルの中に語彙として書かれているが、hozoc 自身の境界（ファイル）なので標準に入れる。`spec/cli.hozo` からは、その宣言を外す（二重に宣言すると RES-6）。
- 出典の `examples/hozoc.hozo` の語彙 `proc`（外部プロセスの起動: `stdio`、`Crashed`、`MalformedOutput`）は、標準に入れない（決定 D434）: プラグインは、hozoc の中の WASM の実行環境で動き、外部プロセスを起動しない。二つの例外は、hozoc 自身の仕様の、名前空間 `hozo.compiler` の例外（`spec/cli.hozo` の `Crashed`、`MalformedOutput`）。

この節の細部は、決定 D603、D613 が決めた。

### 設計の図の語彙

設計の図で描いたもののうち、言語に書き方がないものを、仕様に残すためのデコレータ（`docs/ide-chain.md`「書けない作図の、反映の先」）。どれも、製品の要求（PRD）に書く中身なので、名前空間 `prd` の下に置く（決定 D455）。`prd` の直下に、要求を指す印があり、下の三つの名前空間は、図ごとに分けてある。

| 名前空間 | 図 | 言うこと | 決定 |
|---|---|---|---|
| `prd.actor` | ユースケース図 | 担い手の種類（人、ボット、AI） | 決定 D255、D270、D364 |
| `prd.usecase` | ユースケース図 | その op が、ユースケース（担い手の、一つの操作）であることと、行う担い手 | 同 364、365 |
| `prd.business` | 業務フロー図 | その op が、業務フロー（操作の op を、順に行う）であること | 同 366 |
| `prd` | 要求の文書、要求トレーサビリティマトリクス | その宣言が、どの要求のためのものか | 同 264、265、377 |

- **同梱する理由**: 図と検査が、プラグインを入れていなくても、担い手、ユースケース、フロー、要求を、読めるようにする（同 364）。
- **担い手と、要求は、対象のない分類（`classify … of never`）のケース**（`docs/check.md`「分類」の「対象のない分類」）。使う人が、自分の名前空間に宣言する。語彙が持つのは、それに付けるデコレータと、それを指すデコレータだけ。なので、どのデコレータも、対象で絞る形（`case of never`）で、ケースを受ける（`docs/grammar.md`「decorator の宣言」）。
- **名前は、仮**。図に対応するデコレータの名前は、後で変えてよい（同 364）。
- **検査が見るのは、付ける先（DEC-1）と、引数のケース（DEC-7）だけ。** 読むトランスパイラは「語彙の意味の実装」。
- **六つのデコレータは、核の印 `@hint` を持つ**（「解釈されなくてよいデコレータ」）。

`vocab/prd.hozo` の全文は次のとおり。

```ts
/** 製品の要求（PRD）の語彙: 要求を指す印と、担い手（prd.actor）、ユースケース（prd.usecase）、業務フロー（prd.business） */
namespace prd {
  /**
   * この宣言は、この要求のためのもの（要求の文書、要求トレーサビリティマトリクス）。要求は、対象のない分類のケース。
   *
   * @param requirements 指す要求。対象のない分類のケース
   */
  @hint
  decorator ref(...requirements: any case of never) for op, model, state, effect, read;

  /** 担い手の種類の語彙（ユースケース図）。担い手は、対象のない分類のケースで、種類は、そのケースに付ける */
  namespace actor {
    /** 人が、呼び出す */
    @hint
    decorator human for case of never;

    /** 機械的な動機で、呼び出す（外の仕組みからの知らせ、時刻で動く処理） */
    @hint
    decorator bot for case of never;

    /** 生成 AI の判断で、呼び出す */
    @hint
    decorator ai for case of never;
  }

  /** ユースケースの語彙（ユースケース図） */
  namespace usecase {
    /**
     * この op は、ユースケース（担い手の、一つの操作）。actors が、行う。
     *
     * @param actors 行う担い手。対象のない分類のケース
     */
    @hint
    decorator fn of(...actors: any case of never);
  }

  /** 業務フローの語彙（業務フロー図） */
  namespace business {
    /** この op は、業務フロー。操作の op（ユースケース）を、順に行う */
    @hint
    decorator fn flow();
  }
}
```

使う側の例:

```ts
namespace design {
  classify Actor of never {
    /** 店で買う人 */
    @prd.actor.human Customer;
    /** 決済代行 */
    @prd.actor.bot PaymentProvider;
  }
  classify Requirement of never {
    /** 同じ申し込みを、二度送っても、注文は一つ */
    PRD_001;
  }
}

namespace web {
  /** 客が、注文を確定する */
  @prd.usecase.of(design.Actor.Customer)
  @prd.ref(design.Requirement.PRD_001)
  export fn order(): Order { … }
}

namespace flows {
  /** 選んでから、注文するまで */
  @prd.business.flow
  fn selectAndOrder(item: web.Item): web.Order { … }
}
```

- **`prd.actor.human` / `prd.actor.bot` / `prd.actor.ai`** は、担い手のケースに付ける。分けるのは、何が、処理を呼び出すことを決めるか（`docs/ide-chain.md`「ユースケース図」）。
- **`prd.usecase.of`** は、op に付ける。担い手は、一つのユースケースに、いくつでも書ける。
- **`prd.business.flow`** は、op に付ける。その op の配線が呼べるのは、操作の op（`@prd.usecase.of` を付けた op）だけ、という決まり（同「業務フロー図」）は、検査器は見ない。見るのは、この語彙を読むプラグイン（`go-design` の GODESIGN-3。`docs/plugin-go-design.md`「フローの op の決まり」）。
- **`prd.ref`** は、op、model、状態、効果、`read` に付ける。辿るための印で、テストの中身は、ここから作らない（決定 D377）。
- 使う人は、`prd` と、その下の名前空間に、宣言を足せない（「語彙の名前空間」。RES-8）。要求に関する、自前の印は、自分の名前空間に宣言する（サンプル `order-app` の `@pact.promise`）。

### 解釈されなくてよいデコレータ

標準の語彙で、核の印 `@hint`（`docs/grammar.md`「decorator の宣言」）を持つのは、設計の図の語彙の六つ: `prd.ref`、`prd.actor.human`、`prd.actor.bot`、`prd.actor.ai`、`prd.usecase.of`、`prd.business.flow`（決定 D433）。読むトランスパイラ（`go-design`）を並べていない設定で書いても、warning（CFG-26。`docs/config.md`「解釈するトランスパイラ」）は、出ない。

- 理由: 六つは、振る舞いにも、出力の中身にも効かず、設計を説明するだけ。読まれなくても、落ちるものがない。
- ほかの標準のデコレータ（`db`、`http`、`valid`、`browser`、`browser.page`、`fs`）は、持たない。状態の置き場（`fs.files`、`browser.localStorage`）も、振る舞いに効くので、持たない: 解釈するトランスパイラのいない設定で、単位の対象に書けば、CFG-26 が出る（人が中身を書いている、という事実の提示）。

## 語彙のプラグインが配る語彙

語彙 `http`、`db`、`valid` は、hozoc が同梱しない。宣言と、その意味の解説と、出典から変えたところの持ち主は、語彙のプラグインが、マニフェストの `vocabulary` で配るファイル（決定 D819）。読み込みは「読み込み」。

| 語彙 | ファイル | 名前空間 |
|---|---|---|
| `http` | `plugins/http/spec/http.hozo` | `http`（宣言と解説）、`http.contracts`（実装するトランスパイラが満たす約束） |
| `db` | `plugins/db/spec/db.hozo` | `db`、`db.contracts` |
| `valid` | `plugins/valid/spec/valid.hozo` | `valid`、`valid.contracts` |

- **語彙のプラグインが、語彙を持つ**: 宣言（デコレータ、例外、model）と、実装に依らない範囲の意味を、語彙のプラグインが言う。語彙を実装するプラグイン（`go-http`、`go-sqlite`、`go-valid`）の仕様は、その上に、その言語と保存先での具体の意味を重ねる。実装するプラグインを使う人は、そのプラグインの仕様を読む。
- **約束は、語彙の名前空間の下の `<語彙>.contracts` に置く**: 語彙のプラグインが配るものは、すべて、自分の名前空間の下にある。語彙を使うだけの仕様は、`<語彙>.contracts` を使わない。
- **約束の名前空間は、どの単位の対象にもならない**: 語彙のプラグインが、マニフェストの `contracts` に書く（`docs/plugin-protocol.md`「マニフェスト `hozo-plugin.toml`」）。単位の `namespace = "http"` は、下の名前空間も対象にするが（`docs/config.md`「単位の対象」）、`http.contracts` は、出力されない: `http` の型の置き場の単位を持つプロジェクトに、約束の出力が出ない。名前で指すこと（実装するプラグインのプロジェクトの、`go-design` のオプション `requirements`）は、できる。
- `browser`、`fs`、`prd` も、同じ形（語彙のプラグインが配る）に寄せる。今は、同梱のまま（`docs/open.md`「語彙とプラグイン」）。

## 同梱しない語彙

- `cli`（`examples/hozoc.hozo` の `namespace cli { command / arg / flag / env / exitCode }`）: go-cli プラグインが `vocabulary` で提供する（`plugins/go-cli/cli.hozo`。宣言の全文と、出典から変えたところ（`arg` の位置、`flag` と `env` の省ける名前、足した `required` と `default`）の持ち主は `plugins/go-cli/cli.hozo`）。`http` や `page` と同じく、意味をコードにするプラグインが語彙の持ち主になる。hozoc 自身は `hozo.toml` の単位の `transpilers = ["go", "go-valid", "go-cli"]` で読む。
- `cache`（§4.2）: 今のスコープでは考えない（決定 D792）。

## 語彙の意味の実装

語彙の宣言は名前と説明と関係だけ（§2）。意味をコードにするのは:

| 語彙 | 実装 |
|---|---|
| `valid`（言語に依らない決まり: 制約の意味、使い方の検査） | 語彙のプラグイン `valid`（制約の意味は `plugins/valid/spec/valid.hozo`、使い方の検査は `docs/plugin-valid.md`） |
| `valid` の標準の制約（確かめる関数） | `go-valid`（`plugins/go-valid/spec/go-valid.hozo`） |
| `cli`（go-cli の語彙） | `plugins/go-cli/`（`docs/plugin-go-cli.md`） |
| `fs` | 語彙を実装するプラグインはない。`@fs.files` は読むトランスパイラがなく、印のまま（`plugins/go/spec/go.hozo` の `Requirement.Decorators`）。解釈するトランスパイラがないので、単位の対象に書けば、CFG-26 の warning が出る（hozoc 自身の仕様で、二か所。「解釈されなくてよいデコレータ」） |
| `http`（言語に依らない決まり: 経路、通信の上の形、使い方の検査） | 語彙のプラグイン `http`（`docs/plugin-http.md`） |
| `http`（サーバー） | `go-http`（`plugins/go-http/spec/go-http.hozo`） |
| `db` | `go-sqlite`（`plugins/go-sqlite/spec/go-sqlite.hozo`） |
| `http`（クライアント）/ `browser.localStorage` / `browser.page` | 段階 5 のプラグイン |
| `prd.usecase` / `prd.business` / `prd` | `go-design`（`docs/plugin-go-design.md`）: `prd.business.flow` の op に、E2E テストの口。`prd.usecase.of` は、フローが呼べる op の印。`prd.ref` は、要求を指している設計の一覧（要求ごとの、テストの入れ物の口のコメントと、どこからも指されていない要求の warning）。`go-design` を並べない単位では、印のまま |
| `prd.actor` | まだ、ない。読むトランスパイラがなく、印のまま（`@hint` を持つので、CFG-26 は出ない。「解釈されなくてよいデコレータ」） |
