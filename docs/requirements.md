# Hozo の実装の要件

## この文書が決めること

Hozo の実装（`hozoc`、言語サーバー、エディタの対応、プラグイン）を作るための要件と、実装のために決めることを一覧にする。プラグインの要件と、プラグインを書く側が守る原則の持ち主は `plugins/language/docs/requirements.md`、言語サーバーの機能の持ち主は `main/docs/lsp.md`「機能と、本体への前提条件」、シンタックスハイライトの持ち主は `editors/vscode/docs/editors.md`「シンタックスハイライト」（決定 REPO_ADR128）。言語の意味（何が正しい Hozo か）はこの文書では決めない。持ち主は、`docs/README.md`「読む順」に並ぶ、それぞれの文書（文法は `main/docs/grammar.md`、検査は `main/docs/check.md` など）。

この文書の「設計書」と「§n」は、出発点のアイデア集と、その節番号（`docs/README.md`「設計書という呼び名」）。考えの出どころを指すだけで、仕様の持ち主ではない。

## 価値と位置づけ

**Hozo は、アプリの設計の、ただ一つの正（SSOT）になる言語。**

- 要件や設計を AI が書いても、**人が UI でレビューし、手直しできる**。
- レビューしたものが、**そのままコードの枠とハーネスになる**。
- それによって、**アプリ開発で人が責任を持つ範囲**を、はっきりさせる。人が責任を持つのは仕様で、中身は AI に任せられる。

コードの品質を軽んじるわけではない。生成するコードは、その言語の作法に従う。中身が仕様から外れないことは、ハーネスが確かめる（「ハーネス」）。

決定の番号は、決定 REPO_ADR25。

この価値にした理由: 要件定義や設計の手法が、今どれだけ実際に行われているかは、はっきりしない。その多くは、AI に任されるようになっている。今すぐ要るのは、そうして書かれた設計を、UI でレビュー（と手直し）しやすくし、そのままコードとハーネスにする仕組み。

人が責任を持つ範囲の線（どこまでを仕様に書くか）は、まだ決めていない（「仕様に書く範囲」）。

### 名前

決定 REPO_ADR53。

**Hozo は、枘（ほぞ）。** ほぞ接ぎは、木の部材を、中身ではなく、合わさる所の形だけを合わせて、組む。Hozo も、中身は書かず、部品と部品が合わさる所の形（何を受け取り、何を返すか。何を読み書きするか。何を、どの順に呼ぶか）だけを、決める。

「臍（ほぞ）を固める」（決心して、迷わない）に掛ける読み方は、採らない。

### もとの考えと、Hozo が守るもの

決定 REPO_ADR35〜REPO_ADR37、REPO_ADR180、LANG_ADR208、LANG_ADR28、LANG_ADR29、LANG_ADR31〜LANG_ADR33、LANG_ADR35、REPO_ADR45。

もとの考え（仮説）:

- **世の中のシステムは、極端に抽象化すれば、関数とその配線、末端の状態への読み書き、そして例外の伝播で表現できる。**
- **設計をシステムが認識できれば、抽象度の高い全体像を作り出せる。** そこから、実装をどこまで言い当てられるか。Hozo はその実験でもある。
- 今の Hozo は、AI が先に立つ開発の起点で、設計をハーネスにすることを主にしている。根本は変わっていない。

Hozo が守るもの:

- **設計によって作れるハーネスの、段を、示すこと。** 段に、数字を付ける。最大は、テストを、完全に作れる状態。その下に、枠だけ、何もなし、などの段がある。
- 段を示すことで、**設計の手法ごとに、どれだけ効果があるか**を、出せる。
- **Hozo が守る品質と、人が持つ責任を、それぞれ、明言する。** 一つの言い方に、まとめない。
- **テストについて、Hozo が担保するのは、必要なテストケースが、用意されていて、それが、通っていること**（同 REPO_ADR45）。テストの中身は、実装と同じ扱い: 作れるなら、作る。作れない分だけ、人か AI が書く。人が責任を持つのは、人か AI が書いた分だけで、デコレータなどの組み合わせから、機械的に作れたものには、人の責任は、要らない。担保は、確かめる所で、三つに分かれる（同 LANG_ADR42）: ケースが欠けていないことは、コンパイル。求めるケースが走ったことは、カバレッジとの突き合わせ（`hozoc tests`）。走ったケースが通ったことは、テストの実行の結果。段と、作る役と、この三つの持ち主は、`docs/test-conventions.md`。

op の配線は、概念的な流れ（決定 LANG_ADR208、LANG_ADR28、LANG_ADR29、LANG_ADR31〜LANG_ADR33、LANG_ADR35、LANG_ADR36）:

- **op の中で、別の op を呼び、その結果を、別の op に渡し、分類で分かれる、という記述（配線）は、実体のコードではなく、おおまかな、呼ぶ順などの、設計。** 概念的な、処理の流れを示す。
- **実際のコードは、流れは同じでも、細かいところで、手直しが出る。** 処理の順と、依存関係は、テストになる: 何を、どの順に呼び、何を渡して、何が返ったかを、テストから追える。
- **条件は、流れではなく、中身。** 「どの場合に、何をするか」は、配線が言う。「どうやって、その場合だと分かるか」は、言わない。配線にも、言語の核にも、条件の式は、書かない。
- **配線の op のコードは、既定では、仕様から、そのまま作る。op ごとに、手で書くことを、選べる。**
  - 手で書いた範囲を、どう示して、どう残すかの仕組み（下の、`generated` と `slot`）は、**後で、考え直す**（LANG_ADR36）。トランスパイルの上での課題が、多い（未決: #288）。下の箇条と例は、考え直す前の、今の案。
  - hozoc が作った範囲は、関数ごとに、対のコメントで囲む: `// <hozoc: generated>` から、`// </hozoc: generated>` まで。
  - 人が、手で直したい範囲は、その中の、`// <hozoc: slot>` から、`// </hozoc: slot>` までの対で囲む。範囲は、関数の中身の、一部でよい。
  - `slot` の中は、作り直しの対象にしない。`slot` の外は、作り直す。
  - `slot` を置けるのは、op の処理を写した部分だけ。デコレータを写した部分は、いつも、上書きし、そこに `slot` があれば、エラーにする。今の基底 `go` では、op の処理を写した部分が、中身（`<op>Body`）で、デコレータを写した部分が、外側の関数の全体。
  - 仕様が変わって、`slot` の周りを作り直すときは、`slot` の前後の、作った行を、手がかりにして、同じ間に戻す: 新しく作った中身と、今のファイルの、`slot` の外の行を、並びで突き合わせる。突き合わせられなければ、エラーにして、人が、置き直す。`slot` のコメントに、手がかりは、書かない。
  - 作ったままのコードに、`slot` の対は、ない。手で書いた op は、`slot` の対のある op。
  - hozoc が作るはずの関数に、`generated` の対が、揃っていなければ（外れている。開きか、閉じの、片方だけ）、エラーにして、止める。`slot` の対が、片方だけのときも、同じ。
  - 手で書いた op は、流れのテストで確かめる。

  op `login` の例（Go。今の基底の形）。デコレータ（`@rate.limited`）を写すのは、外側の `Login`。op の処理を写すのは、中身の `loginBody` で、その一部を、手で直している（`slot` の中の `…` は、人が書いたコード）:

  ```go
  // <hozoc: generated>
  func (o *ops) Login(ctx context.Context, in LoginInput) (LoginOk, error) {
  	return o.seams.LoginRateLimited(ctx, in, o.loginBody)
  }
  // </hozoc: generated>
  ```

  ```go
  // <hozoc: generated>
  func (o *ops) loginBody(ctx context.Context, in LoginInput) (LoginOk, error) {
  	user, err := o.store.FindUser(ctx, in.Body.Email)
  	if err != nil {
  		return LoginOk{}, err
  	}
  	// match (user by store.Registration)
  	if user != nil {
  		// Registered: user は type.User
  		return o.IssueSession(ctx, *user, in.Body.Password)
  	}
  	// <hozoc: slot>
  	// Unregistered
  	…
  	// </hozoc: slot>
  }
  // </hozoc: generated>
  ```

- 作る場合も、流れのテストを、完全に作る場合も、ハーネスの段は、4。

Hozo が、約束しないもの:

- **完全なハーネス。**
- **すべての開発の現場に合う設計。**

そのうえでの、位置づけ: 設計そのものを、プラグインにし、共通の言語にする。AI が先に立つ開発で、人が持つべき責任を、どこまで、設計の段階に引き寄せられるかの、実験の場。

ハーネスの段（決定 REPO_ADR37）。分けるのは、人の責任が、どこに残るか:

| 段 | 名前 | Hozo が守ること | 人に残る責任 |
|---|---|---|---|
| 4 | 作られる | 中身そのものか、中身を確かめるテストが、仕様から、完全に作られる | 設計だけ |
| 3 | テストの規約 | 必要なテストケースが決まり、用意されていて、走っていること（通ったかは、テストの実行の結果が言う。`docs/test-conventions.md`「担保すること」）。作れる中身は、作る | 設計と、人か AI が書いた、テストの中身（それが、設計を確かめているか） |
| 2 | 枠 | コードの形。欠ければ、コンパイルエラー | 中身の正しさの、すべて |
| 1 | 印だけ | 何も縛らない。設計の文書としては、残る | すべて |
| 0 | 書けない | 仕様に、書く場所がない | すべて。設計も、仕様の外 |

- 中身が作られる場合と、テストが、完全に作られる場合は、同じ段。どちらも、人に残る責任は、設計だけ。
- **仕様の中のつながりの検査**（例外と効果の伝播、状態の持ち主、など。「ハーネス」）は、段に入れない。中身ではなく、設計そのものの整合を守るもので、どの段にも、同じように掛かる。
- 段が言うのは、設計から、何が作れるか。今の `hozoc` が、それを作っているかは、別（作っているのは、テストの口と、例外の出どころごとのテスト。行の遷移の保証は、まだない。「ハーネス」）。

この節の細部は、決定 LANG_ADR83、LANG_ADR84 が決めた。

### ただ一つの正

要件: 設計を言うものは、仕様（`.hozo`）だけ。レビューで見せる形（図を含む。「レビューで見せる形」）、生成するコードの枠、テストは、どれも仕様から作る。設計を言うものを、仕様の横に、手で保守しない（決定 REPO_ADR26）。hozoc の要求としては、`main/spec/cli.hozo` の `Requirement.SingleSource`（コマンド `build` に結んである）。

今の状態: 仕様から作っているのは、コードと、テストの口（`hozoc build`。`main/spec/cli.hozo` の `write`。口の持ち主は、「ハーネス」の表）。レビューで見せる形と、行の遷移の保証は、まだ作っていない（「段階」）。

### 書く人と、読む人

`.hozo` の文面を書くのは、主に AI（と、エンジニア）。人は、UI で読み、手直しする（「UI での手直し」）。hozoc を呼ぶ担い手（設計する人、文面を書く AI とエンジニア、CI）の一覧と、どの担い手が、どのコマンドを呼ぶかの持ち主は、`main/spec/cli.hozo` の分類 `Actor` と `@prd.usecase.of`。だから、文面は、長く、厳密でよい: 手で書きやすいことより、検査が、曖昧なく確かめられることを取る（決定 REPO_ADR27）。

AI の下書きを読む流れのほかに、人が、先に置く流れも、要件にする: マネージャー（PdM、PjM）が、UI で、配線のない fn（ユースケース）を置き、開発者が、それをつないで、設計の正にする。細部は、決めていない（未決: #160）。

この節の細部は、決定 MAIN_ADR264 が決めた。

### 検査が求める完全さ

検査は、定義する所に、完全さを求める: 葉の op と、効果の `throws` は、その関数が投げうる例外の、すべて。配線の op（中身を書く関数）の例外、読む状態、効果の、完全さは、計算が受け持つ: 検査器が、本体と、デコレータから計算し、節（`throws`、`reads`、`effects`）は、書かなくてよい（決定 LANG_ADR271）。節に書くのは、その関数が、自分で足す分で、計算した分に、足される。書いた節と、計算した分を、過不足で照合することは、しない（同 LANG_ADR272。決まりの持ち主は `main/docs/check.md`「状態に触れるもの」の「節に書く要素」）。確かめるのは、関係を付けた `throws`（`prevents effects` / `keeps effects`）が、計算した関係と合っていること（REL_REQ3）。

完全さが摩擦になる場面は、二つ（決定 REPO_ADR27）。

| 場面 | 摩擦 | 今の状態 |
|---|---|---|
| AI が下書きした仕様を、検査に掛ける | 下書きは、分かっていることだけを先に宣言したもの（§2「設計は分かっていることだけを先に宣言する」）で、不完全。足りない宣言は、どれも error になる。配線の op の `throws` は、もう、これに当たらない（書かなくてよい: LANG_ADR271） | 足りない宣言は、道具の側で埋める: 診断が持つ `Data`（`main/docs/diagnostics.md`「構造」）から、足りない宣言を自動で足す操作を、言語サーバーと UI が提供する。言語サーバーの操作（コードアクション）は、段階 4 の後で、まだない（`main/docs/lsp.md`「機能と、本体への前提条件」）。不完全な仕様を、不完全なまま受け付ける方法は、**ない**（未決: #150） |
| 人が、仕様をレビューする | 完全に書いた文面は、長い（「書く人と、読む人」）。そのまま見せれば、検査のために書いた宣言のすべてを、レビューする人が読むことになる | 見せるものは選ばず、仕様にあるものを、すべて見せる。見せる形そのものが、まだない（「レビューで見せる形」） |

### レビューで見せる形

設計の手法や図に合わせることは、目的ではない。図は、仕様を、レビューする人に見せる形の候補（決定 REPO_ADR28）。

候補にする図と、その材料になる仕様の記述:

| 見せる形の候補（UML の図） | 材料になる仕様の記述 |
|---|---|
| クラス図 | `model` / `scalar` / `union` |
| コンポーネント図 | 名前空間と、状態の持ち主（§5.1） |
| ステートマシン図 | 状態の分類と、効果の遷移（`main/docs/check.md`「状態の形」）。表の一行（注文、支払いなど）の進み具合は、値の分類と、効果の行の遷移（同「行の遷移」） |
| アクティビティ図 | 配線と `match`（§9、§10.2） |
| シーケンス図 | 名前空間をまたぐ op の呼び出しと、例外の伝播（§7.2） |
| ユースケース図 | 人の操作を表す op（「モデルが先」） |

この表が言うのは、どの記述が、どの図の材料になりうるかだけ。図を実際に出して確かめたものではなく、仕様が、それぞれの図をどこまで表せるかは、言っていない。

今の状態: 仕様を、レビューのために表示するものは、まだ何もない（図も、画面も）。見せるのは、IDE のレビューの場（`web/ide/spec/ide.hozo` の名前空間 `hozo.ide.review`）。見せるものは選ばず、仕様にあるものをすべて見せる。

### UI での手直し

要件: 人は、UI で仕様を手直しでき、その結果を、`.hozo` の文面に書き戻す。段階の外に置く将来の目標ではなく、価値から導く要件（決定 REPO_ADR29）。

UI が変えるのは、文面と同じ IR（`plugins/language/docs/ir.md`「この文書が決めること」の「IR を正とし」: 文面は、IR の表し方の一つ）。書き戻しは、変えた IR から `.hozo` の文面を作ること。書き戻しについて決めてあること（書き換える範囲、UI で編集している間の文面の扱い）は、「モデルが先」の「決まったこと」。

今の状態: UI も、書き戻しも、ない（書き戻しの仕組みは、未決: #356）。`//` のコメントは IR に入らない（§3.4）ので、書き戻しでの扱いが要る（決めた扱いは、「モデルが先」の「決まったこと」）。作る段階は、割り当てていない（「段階」）。

### ハーネス

価値の言うハーネスは、中身（op の中身のコード）が仕様から外れないことを確かめる仕組みの全体。次の部分から成り、それぞれの中身は、持ち主の文書と見出しが持つ（決定 REPO_ADR30）。

| 部分 | 持ち主 |
|---|---|
| 仕様の中のつながりの検査（例外と効果の伝播、状態の持ち主、`bind`） | `main/docs/check.md`「計算」「診断」 |
| op の中身に立ち入らない: 守るのは、仕様に書いたこと | `plugins/language/docs/requirements.md`「op の中身に立ち入らない」 |
| 出力を推論しない: op から作るのは関数の枠だけで、デコレータは包むだけ | `plugins/language/docs/requirements.md`「出力を推論しない」 |
| 実装の漏れは、コンパイルエラーになる | `plugins/go/spec/go.hozo` の `Requirement.GO_REQ7`（Go の基底） |
| 閉じた分類: 宣言したケースの外の値は、誤り | `main/docs/check.md`「閉じた分類」。動かしたときの扱いは、約束 `language.contracts.Base.ClassificationError` |
| 行の遷移: 宣言と、呼ぶ側の検査 | `main/docs/check.md`「行の遷移」 |
| テストの口（求めるケースが欠ければ、コンパイルエラー）と、例外の出どころごとのテスト | 言語の約束 `language.contracts.Base.UnitTests`、`language.contracts.Base.DecoratorTests`（`plugins/language/spec/language.hozo`）、`plugins/go/spec/go.hozo` の `Requirement.GO_REQ12`、`plugins/rust/spec/rust.hozo` の `Requirement.RUST_REQ12`、`plugins/go-http/spec/go-http.hozo` の `Requirement.GOHTTP_REQ4`、`plugins/go-design/spec/go-design.hozo` の `Requirement.GODESIGN_REQ3`、`Requirement.GODESIGN_REQ4`、`plugins/rust-design/spec/rust-design.hozo` の `Requirement.RUSTDESIGN_REQ10`、`Requirement.RUSTDESIGN_REQ3` |
| テストの生成の残り（行の遷移の保証、アサーション）。**まだない** | 「段階」 |

### PRD の水準の記述

目指す向き（要件ではない）: PRD の水準の記述（誰に、何を約束するか）も、Hozo の中に書けるようにする。ここで言う約束は、要求と、同じもの（決定 DESIGN_ADR12）。要求の書き方は、`plugins/design/spec/prd.hozo`「設計の図の語彙」（要求から設計へ進む流れは、未決: #254）。ただ一つの正であること（「ただ一つの正」）と、向きが合う（決定 REPO_ADR32）。

今、書けるもの:

- op と、概念を表す宣言（名前空間、model、状態など）の、名前と説明（`main/docs/grammar.md`「ドキュメンテーションコメント」）。
- 印のデコレータ（「モデルが先」の「何も生成しないデコレータ」）。サンプル `order-app` の `@pact.promise(whom, what)` は、約束を、それを守る op に結ぶ（`tests/samples/order-app/README.md`「語彙」）。

約束の中身を、確かめられる形で言う書き方は、ない。印は、約束と op を結ぶだけで、検査器は、中身を確かめない。PRD の取り込みと、PRD の文と仕様の要素を結ぶ仕組みも、ない（「段階」）。未決: #151

## モデルが先

仕様は、コードを生成しない部分を含んでよい。設計のただ一つの正（「価値と位置づけ」）は、人の操作や外部の仕組みのような、コードにしない部分も持つため。設計書（§1「一つの定義から…生成・検証できるようにする」）が生成を前提に書いている点を広げる。

| 要件 | 中身 | 今の状態 |
|---|---|---|
| 出力しない op | op は、どの言語にも出力されなくてよい。ブラウザを操作する利用者の行動のような、人の操作を op として書ける | 書ける。出力するのは、単位の対象の op だけ（単位を置かない名前空間の op と、`in` で外した op は出力しない。`main/docs/config.md`「単位の対象」「in」）。人そのものを担い手とする名前空間は、`hozo.toml` のどの単位の対象にもしなければ出力されない（「決まったこと」） |
| 出力しない名前空間 | 名前空間は、出力先を持たなくてよい。検査は出力する名前空間と同じに掛かる | 「決まったこと」 |
| 何も生成しないデコレータ | どのトランスパイラからも読まれないデコレータを、印として付けられる。要求（PRD）、ドメイン、分かれた文脈（境界づけられたコンテキスト）の管理に使う | 書ける。基底はデコレータについて何も生成せず、意味を形にするのは、それを読む相乗りだけ（`plugins/go/spec/go.hozo` の `Requirement.GO_REQ9`）。付ける先は宣言で、名前空間には付けられない（「決まったこと」） |
| 設定なしの検査 | 設計だけの段階では、`hozo.toml` がなくても `hozoc build --no-emit` できる | できる（`main/docs/config.md`。`hozoc build` は CFG_REQ3）。言語サーバーも設定なしで動く（`main/spec/lsp.hozo` の `Requirement.Project`） |

### 決まったこと

| 決めたこと | 持ち主 |
|---|---|
| `hozo.toml` は出力の単位（`[[emit]]`）の一覧で、単位はトランスパイラを名前で選ぶ。プラグインは入れるもので、トランスパイラを提供する | `main/docs/config.md`「単位」、`plugins/language/docs/plugin-protocol.md`「この文書が決めること」「マニフェスト」 |
| どの単位の対象でもない名前空間は出力しない。エラーにもしない | `main/docs/config.md`「単位の対象」 |
| 出力するものは、設定だけで決まる。基底は、出力する名前空間の型のすべてと、単位の対象の op のすべてを出す。コードにしたくない op は、単位を置かない名前空間に書くか、`in` で外す | `main/docs/config.md`「in」「型の置き場」、言語の約束 `language.contracts.Base.Targets`（`plugins/language/spec/language.hozo`） |
| どのトランスパイラも読まないデコレータは印で、何も生成しない。`throws` / `catches` を宣言していても同じ | `plugins/go/spec/go.hozo` の `Requirement.GO_REQ9` |
| デコレータは名前空間には付けられない。印は中の宣言（op、model など）に付ける（理由は持ち主の文書） | `main/docs/grammar.md`「ファイルと宣言」「決めたこと」 |
| 人の操作を、担い手ごとの名前空間として書くか、op に印を付けて書くかは、言語が決めない。書いてみて分かりやすい方を選ぶ | — |
| `hozo.toml` がなくても `hozoc build --no-emit` できる | `main/docs/config.md`「置き場と探し方」 |
| 書き戻しは、変えた宣言の範囲だけを書き換え、ほかの文面には触れない。それができない場合は、ファイル全体を IR から作り直してよい（`//` のコメントは失われる）。UI で編集している間は、文面を手で直していないものとみなす | —（書き戻しを作るときに持ち主の文書を決める） |

## 型の仕組みは、出力先の語彙を持たない

言語の決まり（決定 LANG_ADR382）。型の仕組み（核の型、`model`、`scalar`、`union`、`classify`、`fn` の引数と結果の型）は、**変換後の言語や、保存先の語彙を持たない**。型が言うのは、値の形と意味だけで、ある言語でどの型になるか、JSON や SQL でどう書くかは、言わない。

- **出力先ごとの補足は、語彙が持つ**: SQL でどの列の型にするかは、しまい方のデコレータ（`@db.datetime`。`plugins/db/spec/db.hozo`「表と、しまい方」）、JSON でどう書くかは、言語の基底への約束（`plugins/language/spec/language.hozo` の `Base.JSON`）、HTTP が足す分は、`http` の語彙の通信の形（`plugins/http/spec/http.hozo` の `Wire`）。トランスパイラは、その決まりを、出力先の言語の型によらずに守る: 言語の型が、その形を、ひとりでに作れなくても（Go の名前付きの型は、元の型の JSON の読み書きを引き継がない）、合わせるのは、トランスパイラの側。
- **ある言語の中だけの型の表し方**（Go の中で、`time.Time` そのものを使いたい、など）が要るなら、それも型の仕組みには入れず、その言語の語彙のデコレータで書く。今は、そういう語彙を、持たない（未決: #241）。
- 型の名前も、同じ: `scalar Stamp extends datetime` は、`datetime` の値に名前を付けたもので、どの言語の、どの型かは、言わない。

## 書き方の指針

仕様の書き方についての勧め。言語の規則ではなく、検査はしない。

状態を、どの名前空間に置くか（バックエンドと DB を一つの名前空間にするか、状態だけの名前空間に切り出すか）は、書く人が決める。ここでは、勧めも、縛りもしない。このリポジトリの文書のサンプルコードは、フロントエンド、バックエンド、DB を、別の名前空間に分けて書く: 文書のサンプルをそろえるための決まりで、勧めではない（決定 REPO_ADR148）。

| 指針 | 理由 |
|---|---|
| 配線は、ロジックを、言葉で説明するように書く。一つの本体は、「何のために、何と何をして、どうまとめるか」を、数個の動作として読める形にする（画面を作るには、注文の詳細と明細が要る: `disjoint { order = orderDetail(id); lines = orderLines(id); }` と `return toViewModel(order, lines);` の三つの動作。決定 REPO_ADR170） | 仕様は、設計を言葉にしたもので、読む人が、動作の並びとして、そのまま読めることが、価値になる。深い入れ子は、言葉で説明できない形で、点数の warning（WIRE_REQ18。`main/docs/check.md`「入れ子の深さ」）が知らせる |
| op は、守りたい強さに合わせて **葉・`calls`・配線** の三つを使い分ける（決定 REPO_ADR136、LANG_ADR443、LANG_ADR445、LANG_ADR502）。依存がない計算や外部 I/O は**葉**、呼ぶ先と境界（例外・状態・効果）だけを守りたい op は **`calls`**、呼ぶ順・分岐・例外と効果の前後関係まで業務の約束として守りたい op は**配線**にする | 詳しく書くほど、仕様から作れるテストが増え、ハーネスの段（決定 LANG_ADR443）が上がる。一方、手順の細部まで配線で無理に書くと、仕様が実装の都合を持ち、読めなくなる。`calls` が合うのは次の四つ: (1) 走査・検証・集約のように、依存は設計だが走査順やエラー蓄積の制御はアルゴリズムに委ねたいとき（アナライザーのエラーチェックなど）、(2) 新規設計で、まず名前空間と `calls` で依存グラフ・例外伝播・状態の読み書きを固めてから、重要な op だけを順に配線へ落とすとき、(3) 再帰や状態機械など、配線の構文（`match`、`for`、`disjoint`、`try`）で書くと却って読めなくなる制御の安全弁として、依存境界だけは基底が渡す口で型チェックしたいとき、(4) 既存コード（モノリスなど）を `@extern` と `calls` で段階的に Hozo へ書き起こすとき。逆に、順序・分岐・`prevents effects` の関係そのものが業務の約束のとき、流れのテストや失敗注入テスト（決定 LANG_ADR117〜LANG_ADR119）で縛りたいとき、状態遷移の前提条件（決定 LANG_ADR449）を静的に守りたいときは、配線を書き、詳しくする |
| `match` を、入れ子にしない。複数の条件の組み合わせのために入れ子にするのは、結果を分類できていないこと: 条件を持つ一つのオブジェクトを対象に、結果の数だけのケースを持つ分類を宣言する（`classify Mode of BuildInput { Verify; Preview; Write; }`）。事柄ごとの結果の分類はできていて、それを入れ子でつなぐのは、関数を分けられていないこと: 内側の分かれ道を、その事柄の名前を持つ関数に分ける（決定 REPO_ADR170） | `match` は、ある事柄の、結果の分類を言う。分かれ方を分類に名前として出せば、どの組み合わせがどのケースかは、分類の判定が持ち、判定には、ケースごとの単体テストが求められる（決定 LANG_ADR40）。文法は入れ子を許す（決定 LANG_ADR421）が、勧めない |
| `disjoint` のアームは、それぞれ、一つの動作にする。アームの中で、例外を受けたり（`try`）、分かれたり（`match`）するなら、それを含めて、名前を持つ関数に分け、アームは、それを呼ぶ（決定 REPO_ADR170） | `disjoint` は、互いに触れない動作を並べる文で、アームの中に、受ける道や分かれ道があると、並べた動作が、言葉で読めなくなる |
| 状態を持つ名前空間が、外に見せる（`export fn`）のは、業務の操作（`placeOrder`: 注文と、通知の記録を、一緒に足す）。`read` と効果を、一つずつ、そのまま渡すだけの `export fn` を、並べない | 外に見せる単位は、`read` や効果の一つずつではなく、それらをまとめた `export fn` で、取引（`@db.transaction`）を付ける所も、そこ。`read` と効果に、`export` を付けられないのは、このため（決定 LANG_ADR319）。一つを呼ぶだけの `export fn` が並ぶのは、表の操作を、そのまま、外に見せている印で、同じ操作に、名前を二つ（`userByEmail` と `findUser`）、考えることになる |
| 語るのは、値があるかどうかではなく、その状態が、どういう分類であるか（決定 LANG_ADR317）。分岐には標準の分類（`by nullable`、`by list`）を使えるが、場合に業務の名前を付けた分類を、その都度宣言する方がよい（`classify Registration of findUser { Registered: findUser as User; Unregistered: findUser as else; }`） | 「値がある」ではなく「登録済み」と読める。判定は同じ（`main/docs/check.md`「ケースの判定」） |
| 分類のケースには、仕様が使う場合だけを宣言し、どのケースにも、その場合の名前を付ける。仕様が使わない場合（相手が送ってくる、ほかの種類の通知など）は、宣言しない: 宣言したケースの外の値は、分類の誤りになる（約束 `language.contracts.Base.ClassificationError`）。残りが意味のある状態なら、名前を付ける: 述語で決まる分類は、もう一つのケースを宣言し（`classify Gathered of Shipment { Complete; Awaiting; }`）、型で決まる分類は、残りのケースを書く（`Unregistered: findUser as else;`。`main/docs/check.md`「残りのケース」） | 二つに分かれる分類は、たいてい、どちらの側も状態（そろった / 待っている、登録済み / 未登録）で、名前がなければ、`match` のアームと遷移を読んでも、何の場合かが分からない。使わない場合を「その他」のケースで受けると、来るはずのない値が来たときに、黙って「その他」の扱いになる。宣言しなければ、その値は誤りとして見える（決定 LANG_ADR190、REPO_ADR21）。当たらない値に対して何かをしたい（無視する、定義した例外を投げる）なら、それは分類できるということなので、ケースとして宣言して、枝に書く。分類の誤りは、仕様が扱わない、ありえないことが起きた誤り（同 REPO_ADR23） |
| `match` の `else` のアームは、多くのケースから一つ（か、少し）を取り出して、ほかをまとめて同じに扱うときに使う（五つのケースが「1 : 4」に分かれる: `Pending => replaceSession(order, payment, returnTo); else => throw AlreadySecured;`）。ケースがいくつかの組に分かれるとき（「1 : 2 : 2」）は、`else` を使わず、どのアームにもケースを名前で並べる（`Held => capture(payment, fee); Prepaid, Settled => none; Pending, Released => throw NotSecured;`） | `else` は「取り出したもの以外」と読める。組が二つ以上あるのに、その一つを `else` にすると、その組がどの場合かを、分類の宣言から引き算しないと読めない。名前で並べてあれば、分類にケースを足したときに、MATCH_REQ2 が、どの組に入れるかを尋ねる（`main/docs/check.md`「アームが受けるケース」。決定 REPO_ADR21） |
| 表の一行の進み具合（注文、支払い、仕事、出荷）は、その行の型の分類と、効果の行の遷移で書く（`effect fn startProduction(order: Order on Stage.Accepted): effects orders.put as Stage.InProduction;`。`main/docs/check.md`「行の遷移」）。行の状態を変えない書き換えは、`as` を書かない `put`。`as else` は、後のケースを本当に約束できない効果にだけ使う | どの効果が、どのケースからどのケースへ進めるかが、効果の宣言から読める。`put` は、`as` がなければ行のケースを変えないので、行のケースが変わる道は、宣言した行の遷移だけになる。`-> else` を逃げ道にすると、その約束が消える |
| 履歴や記録が要るものは、消さない: 消す代わりに、ケースを持たせる（取り消した注文は `Cancelled`）。消す（`delete` の効果）のは、なくなることそのものが意味であるもの（下書き、期限の切れたセッション、カートの行）。なくなることを名前のある状態として扱うときだけ、`T?` を対象にした分類に、ない側のケースを書く（`Absent: Order? as none;`。`main/docs/check.md`「行がないこと」） | 消した行は、後から、あったことも、なぜなくなったかも言えない。ケースなら、遷移として宣言でき、読める。消すものまでケースにすると、もう意味のない行が残り、どの `read` も、それを除く条件を持つことになる（決定 REPO_ADR23） |
| 語彙のデコレータ（`@db.key` など）は、複数の担い手が共有する型のフィールドに書いてよい。どこに何を書くかは設計する人が決める。別の名前空間でだけ注釈を足したいときは、型を継承して足す（`main/docs/types.md`「継承した model」） | 言語は注釈の置き場を縛らない |
| 別のプロセスや外部の仕組みを使う op には、その仕組みの語彙のデコレータを付ける（外部のサービスならそのサービスの語彙、SMTP なら `@smtp.sendMail` のように） | デコレータの付いた op は純粋でなくなり（`main/docs/check.md`「純粋」）、その op が外部に触れることが仕様から読める |
| デコレータは、原則として、op の入力と出力の値を変えない。デコレータが足すのは、op の前後の処理（確かめる、数える、記録する、待つ、やり直す）と、宣言した例外。値を変えたいなら、その変換を op として書き、配線で呼ぶ | op の引数と戻り値の型は、op の宣言に書いたもので、デコレータを読んでも変わらない。値が途中で変わると、配線を読んでも流れる値が分からなくなる。デコレータを読むトランスパイラ（継ぎ目の中身を出すもの。`main/docs/config.md`「継ぎ目」）を書く人への勧めでもある。継ぎ目の中で何をするかは、そのトランスパイラが決め、hozoc も基底も確かめない |
| 配線の op（本体を持つ関数）には、`throws`、`reads`、`effects` の節を、書かない。葉の op と、効果には、`throws` を書く（決定 LANG_ADR271、LANG_ADR272）。`calls` の op も、呼ぶ先から計算される分は書かず、その op 自身が投げる `throws` や、既存コードから書き起こす途中の未抽出の `reads` / `effects` だけにとどめる（決定 LANG_ADR502）。配線の op が節を書くのは、例外と効果の関係を言うとき（`throws psp.HoldExpired prevents effects`）だけにし、その節には、関係を言う例外だけを書く。呼ぶ先から伝わってくる例外を、関係なしで書くこと（`throws http.NetworkError`）と、本体・`calls`・呼ぶ先・デコレータのどれにもない例外を書くことは、通るが、勧めない。計算した分にない状態、効果を書けば、warning（READS_REQ2、EFF_REQ2。決定 LANG_ADR288、LANG_ADR502） | 配線と `calls` の op の例外、読む状態、効果は、検査器が、本体または `calls` と、デコレータから計算する（`main/docs/check.md`「状態に触れるもの」の「節に書く要素」）。伝わってくるものを書いても、何も変わらず、呼ぶ先が変わったときに、消し忘れる。本体や `calls` にないものを書けば、作られる本体や呼ぶ先が行わないことを、その関数のものとして、呼び元に伝える（効果と状態は、呼び出しの書き忘れか移行の途中状態かを知らせる）。計算した結果は、ホバー（`main/spec/lsp.hozo` の `Requirement.Hover`）が見せ、例外が増えれば、入口のテストのケースが足りなくなり、コンパイルできない（`docs/test-conventions.md`） |
| 失敗しうる呼び出しを、`for`（`main/docs/check.md`「繰り返し」）の中で繰り返すと、一つの失敗が、残りの回を止める（約束 `language.contracts.Base.Failure`）。止めては困るもの（外の仕組みを、並びの一つずつに呼ぶ op）は、失敗した事項と、その理由を、状態に残す: 繰り返しの中で呼ぶ op が、想定した失敗を、受けて、効果で残す（例外を受ける文 `try { … } catch (e) { … }`）。後で、やり直すか、人に見直させる。握りつぶすのは、呼ぶ人のいない op（時計や、届いた通知で動く op）だけにし、人が呼ぶ op は、例外を、そのまま返す。受けた後も、出る例外は、想定していない失敗なので、止まってよい。前の回の効果を、残すか、すべて破棄するかも、設計で決める | 受けなければ、例外は、繰り返しを止める（決定 LANG_ADR236）。失敗を残す勧めは、決定 REPO_ADR44。例外を受ける文は、`main/docs/check.md`「例外を受ける」（決定 LANG_ADR280、LANG_ADR282）。例は、サンプル `order-app` の `payment.prepayExpiring` と `payment.prepay`。確かめた記録は、`docs/wiring-trial.md`「分かったこと」の W5 |
| `@db.transaction` の op の中から、外部の仕組み（単位の外の op）を呼ばない。外部に届けることは、トランザクションが確定した後に行う | 外部の仕組みにしたことは、トランザクションが取り消されても、取り消されない。検査は、断らず、知らせない（決定 DB_ADR31）。確定の後に届けることを書く語彙（`eventstorming` の `policy`。決定 DESIGN_ADR31）は、まだない（未決: #280） |

この節の細部は、決定 REPO_ADR88、REPO_ADR91 が決めた。

## 仕様に書く範囲

仕様が、どこまでを書くかの指針（決定 REPO_ADR19、REPO_ADR31、REPO_ADR136）。言語の規則ではなく、検査はしない。

仕様に書いたことは、人がレビューして、責任を持つ。書かなかったことは、中身で、AI に任せられる（「価値と位置づけ」）。だから、どこまでを書くかの線は、規則で一律に引かず、**その節をどれだけ守りたいかを、ハーネスの段（中身の強度と、設計を守る強度。決定 LANG_ADR443）で見て、人が決める**（決定 REPO_ADR136）。

- 仕様は、最低限、PRD の水準の概念と、その境界（入口と、それが読む状態、起こす効果、返す失敗）を定める。
- それより先は、要るようになったときにだけ足す。粗い書き方（既存のコードに紐付けた入口の `@extern`、呼ぶ先と境界だけを言う `calls`。決定 LANG_ADR444、LANG_ADR445、LANG_ADR502）から、詳しい書き方（配線、分類の `by` と例。決定 LANG_ADR439、LANG_ADR440）まで、同じ言語で書け、詳しく書くほど、仕様から作れるテストが増え、段が上がる。
- `calls` は、移行途中の仮置きに限らず、「依存関係と境界は設計として型で縛りたいが、走査や制御の細部は実装に任せたい」op の最終形としても使える（「書き方の指針」）。
- 役の分け（マネージャーが要求と入口の境界までを持ち、開発者がそこから先を詰める）でも、どこまで来ているかがハーネスの段として見える。

## 作るもの

このリポジトリはモノレポで、Hozo の実装をすべて持つ。

| 成果物 | 役割 | 出どころ（設計書の節）か、持ち主 |
|---|---|---|
| 本体のライブラリ | パーサー、IR、検査器、設定の解決、プラグインの起動。特定の言語のコードは出力しない（`plugins/language/docs/plugin-protocol.md`「この文書が決めること」）。`hozoc` と言語サーバーが共有する | §2 |
| `hozoc` | CLI。サブコマンドは `build`（検査して、書き出す。`--no-emit` で、検査だけ。前の `check` / `emit`。決定 MAIN_ADR139）/ `tests` / `import` / `extract` と、言語サーバーとして動く `lsp` | §17.1 |
| 言語サーバー | `hozoc lsp`。文面のエディタに診断・定義へのジャンプ・ホバーなどを提供する（LSP） | `main/docs/lsp.md`「機能と、本体への前提条件」 |
| エディタの対応 | シンタックスハイライトの文法と、`hozoc lsp` に接続する薄いクライアント。最初は VS Code | `editors/vscode/docs/editors.md`「シンタックスハイライト」「VS Code 拡張」 |
| IDE | エンジニアでない人が、プロジェクトを開いて設計する道具。画面は、ブラウザで動く `web/ide/`（決定 REPO_ADR167）。**まだない** | `web/ide/spec/ide.hozo` |
| MCP サーバー | AI が仕様を扱うための口。**まだない** | クレート `apps/mcp/`（決定 REPO_ADR166）。設計は、まだない |
| プラグイン | 展開・取り込みのプログラム。「標準入出力で JSON をやり取りする実行ファイル」（§4.6）から、形を変えた: モノレポの中で、一つずつ、別の main パッケージとして作り、WASM にビルドしたものを、hozoc が、サンドボックスの中で動かす（`plugins/language/docs/plugin-protocol.md`「起動」）。プラグインはトランスパイラ（`hozo.toml` の単位が名前で選ぶ変換）を提供し、トランスパイラは自分のファイルを返す（`plugins/language/docs/plugin-protocol.md`）。トランスパイラは、言語ごとの基底と、それに相乗りするものに分かれる（`main/docs/config.md`「基底と相乗り」）。Go は、基底 `go`（`plugins/go/spec/go.hozo`）と、相乗りの `go-valid`（`plugins/go-valid/spec/go-valid.hozo`）、`go-sqlite`（`plugins/go-sqlite/spec/go-sqlite.hozo`）、`go-http`（`plugins/go-http/spec/go-http.hozo`）、`go-cli`（`plugins/go-cli/docs/plugin-go-cli.md`） | §4.3、§4.6 |
| 標準の語彙 | `valid` などの語彙の `.hozo` | §4.2、§6.5 |
| プラグイン SDK | プラグインが IR を受け取り、ファイルと warning と error を返すための型と読み書き。Go（`plugins/language/go/` の下の `ir`、`plugin`、`sdk`）。TS の SDK は、外した（決定 REPO_ADR48） | `plugins/language/docs/requirements.md`「プラグインの書き方」 |
| 生成したコードと Go のプラグインが使う公開のパッケージ | `plugins/go/runtime`（生成した Go のコードが import する型）、`plugins/go/golang`（Go の基底の形の規則。基底と相乗りが共有する）、`plugins/go-valid/govalid`（`go-valid` の形の規則） | パッケージ `runtime` の説明（`plugins/go/runtime/doc.go`）、`plugins/go/spec/go.hozo` の `Requirement.GO_REQ2` の「相乗りのファイル」、`plugins/go/docs/packages.md`「`plugins/go/golang`（外へ出す）」 |

## 自己展開

hozoc は自分自身の境界（コマンド、ファイル、プラグインとのやり取り）を `.hozo` で書き、そこから Go の CLI の骨組みを生成する。設計書の `examples/hozoc.hozo` がその叩き台で、§14「合わないものは境界（入力・出力・所有する状態）だけをこの型で書き、中身は別の仕様手段に任せる」の考えで、解析や検査の中身は書かない。

進め方は三つ:

1. **仮の CLI**: 手で書いた Go で、`.hozo` を解析・検査し、Go のコード（§4.3 の、言語ごとの既定の出力。今は基底のプラグイン `plugins/go/` が出す）を書き出せるところまで作る。`cli` の語彙（`examples/hozoc.hozo` の `cli.command` / `cli.arg` / `cli.flag` / `cli.env` / `cli.exitCode`）を Go の CLI の骨組み（サブコマンドの振り分け、フラグと環境変数の読み取り、終了コード）にするプラグイン `plugins/go-cli/` もここで作る。
2. **hozoc を `.hozo` で書く**: `examples/hozoc.hozo` を元に、`main/spec/cli.hozo` と、`main/hozo.toml` を書く。`lsp` サブコマンドもここに op として入れる。仮の CLI の `check` を通す。
3. **置き換え**: 仮の CLI が `main/spec/cli.hozo` から Go を生成し、`main/cmd/hozoc-old` の手書きの骨組みをそれで置き換える。葉の op（解析、検査、展開、プラグインの呼び出し、言語サーバー）の中身は手で書いたものをつなぐ。以降、CLI の骨組みの変更は `main/spec/cli.hozo` を変えて生成し直す。

この順番にする理由は、最初の利用者を hozoc 自身にして、基底の出力とプラグインのプロトコルを本物の入力で確かめるため。`examples/hozoc.hozo` が「書けなかったもの」として挙げた三つを、どう書いたかは、`main/spec/cli.hozo` の `outputs`、`check`、`runEmit` の説明。

## リポジトリの構成

本体（`main/`）と、プラグイン（`plugins/<名前>/`）ごとに、Go のモジュールを分け、それぞれに、役割ごとのパッケージを置く。リポジトリのルートは、モジュールではない。一覧と依存の向きは `docs/packages.md`「ディレクトリ」「モジュール」「依存の向き」。

## 段階

| 段階 | 入口 | 終わったと言える条件 |
|---|---|---|
| 0 | 詳細設計 | `docs/README.md` に並ぶ設計文書がそろい、実装の判断を残さない。決定は、持ち主ごとの `spec/decisions/` にある（`spec/decisions/README.md`「持ち主と置き場」） |
| 1 | 仮の CLI（「自己展開」の 1） | `main/tests/corpus/` の設計書の例（`docs/testing.md`「コーパス」）がすべて `check` を通り、「検査の規則の一覧」のうち語彙に固有でない規則が `docs/testing.md`「規則ごとのテスト」の形で確かめられている。`hozo.toml`（`main/docs/config.md`）を読み、Go のコード（`plugins/go/spec/go.hozo`）を書き出せる。プラグインのプロトコル（`plugins/language/docs/plugin-protocol.md`）で `plugins/go-cli/` を呼べる |
| 2 | hozoc を `.hozo` で書く（「自己展開」の 2） | `main/spec/cli.hozo` が仮の CLI の `check` を通る |
| 3 | 置き換え（「自己展開」の 3） | `main/cmd/hozoc-old` の骨組みが `main/spec/cli.hozo` から生成したもので、`hozoc build --no-emit` と `hozoc build` が生成後も同じ結果を返す。生成物が `main/spec/cli.hozo` から遅れていないことをテストで確かめる |
| 4 | `hozoc lsp`、シンタックスハイライト | `main/docs/lsp.md`「機能と、本体への前提条件」の段階 4 の機能が VS Code で動き、`.hozo` に色が付く |
| 5 | TS の基底のプラグインと、TS 向けの一次プラグイン | 言語が `ts` の単位（設計書の例の `browser`）に対して、react-router などの最初のトランスパイラが一つ動く。TS の単位でも、出力の衝突（CFG_REQ1）・単位の言語の不一致（CFG_REQ9）・`unsupported` の warning（CFG_REQ2）が Go の単位と同じに働く（`main/docs/config.md`「診断」） |
| 6 | `hozoc import` / `hozoc extract`、§12 のアサーションとカバレッジ | 段階 5 が終わってから要件を書く |

段階 5 と 6 の設計は、未決: #234。

段階 0 が済むまで実装に入らない。段階 1 からの各パッケージは、その説明（置き場は `docs/packages.md`「パッケージ」の表）が指す設計文書を写す。

**行の遷移の保証は、まだ作っていない、次の段階。** 行の遷移（`main/docs/check.md`「行の遷移」）を宣言する目的は、宣言した遷移（`A -> B`、`B -> C`）のほかの向きに行のケースが変わらないことと、`as` のない `put` が行のケースを変えないことを、生成したテストで保証できるようにすること。今あるのは、宣言と、呼ぶ側の、型の検査（`main/docs/check.md`「行の遷移」の「呼ぶ側」）と、テストが要るもの（状態、操作、行の引数と、その型が言う前のケース、分類、後のケース）を IR に持つこと（`plugins/language/docs/ir.md`「state / exception / effect」の `RowTransition`）まで。テストの生成（何を、どの担い手に、どう出すか）は、設計していない（未決: #145）。段階の番号と要件は、作るときに書く（決定 LANG_ADR200）。

**次のものは、まだない。断りのないものは、作る段階も割り当てていない。** どれも、「価値と位置づけ」が要件（PRD は、目指す向き）として持つもので、段階の外に置く将来の目標ではない。段階の番号と条件は、作るときに書く。

- レビューと手直しの UI（IDE）。仕様をレビューのために見せる形と、文面への書き戻しを含む（「レビューで見せる形」「UI での手直し」）。次に作るのは、これ（決定 REPO_ADR34）。場の分け方は `web/ide/spec/ide.hozo`。
- PRD の取り込みと、PRD の文と仕様の要素を結ぶ仕組み（「PRD の水準の記述」）。
- 不完全な（AI が下書きした）仕様を受け付ける方法（「検査が求める完全さ」）。
- テストの生成。行の遷移の保証は、この節の「行の遷移の保証は、まだ作っていない」の段落（決定 LANG_ADR200）で、段階を割り当てていない。§12 のアサーションは、段階 6（要件は、段階 5 が終わってから書く）。

トランスパイラは、テストを先に書いて作る（`docs/testing.md`「トランスパイラのテスト」）。

### 作り直しの段階

段階 4 までを作った後で、サンプル（`tests/samples/README.md`）を書きながら決めたこと（`tests/samples/README.md`「P の番号との対応」）を、二つの段階（R1、R2）に分けて入れた。R3 は、その後に決めたこと（デコレータで言う読み書きと、型に依らない出力）を入れる段階。R4 は、さらにその後に決めたこと（例外、効果、`read` を同じ書き方にし、状態に触れるのをその二つだけにする。op のデコレータは包むだけ）を入れる段階。R5 は、その後に決めた原則（`plugins/language/docs/requirements.md`「op の中身に立ち入らない」）を、基底 `go` の関数の形に入れる段階。R6 は、IDE の設計の検討から出た、言語と語彙の変更を、一つにまとめて入れる段階。どれも、上の表の段階 5 より前に置く（TS の基底は、ここで決めた基底と相乗りの形の上に作る）。済んだ段階の行は、その段階が終わったときの記録: R3 の行にある、op に付ける `db` のデコレータ、`db.nullable`、`SharedState` と、見出し `plugins/db/spec/db.hozo`「read と効果」、`plugins/go-sqlite/docs/plugin-go-sqlite.md`「op の中身」は、R4 が置き換えた（今の形と見出しは、R4 の行）。R3 の行にある DEC-17 は、前の ID で、その後に、なくした（`main/docs/diagnostics.md`「前の ID」）。

| 段階 | 入口 | 終わったと言える条件 |
|---|---|---|
| R1 | 言語の変更（決定 LANG_ADR396〜LANG_ADR404） | 済み。`reads`、純粋さ、op の分類、ケースの型、`throw`、`never`、状態の参照、形の型、model の継承、`export` を、解析・検査・IR が持つ |
| R2 | 基底と相乗りのプラグイン | 済み。hozoc 本体が、特定の言語のコードを持たない（`internal/emit` がない）。Go のコードは、基底 `go` と、相乗りの `go-valid`、`go-sqlite`、`go-http`、`go-cli` が出す。サンプル `shop-server` の `TestSamples` が、飛ばしも、言語の検査だけへの落としもなく、すべて通る（サンプルの中のプラグイン `go-ratelimit` の分を含む）。hozoc 自身の骨組み（`main/internal/gen/`）を、`go` + `go-valid` + `go-cli` で生成し直してある。文書とコードの一致を見るテスト（`docs/testing.md`「文書とコードの一致」）が通る |
| R3 | デコレータで言う読み書きと、型に依らない出力（同「設計書から離れた決定」LANG_ADR405 ほか） | 済み。文書とサンプルを先に書き、その後に実装を入れた。条件: 言語（デコレータの対象 `effect`、`reads` / `effects` の節、残りの引数、予約語のデコレータ名、DEC-17、`Op.carried`、版 0.5。フィールドの既定値がないこと）を、解析・検査・IR・スキーマ・SDK が持つ。語彙のファイルが、文書の形になる: `vocab/db.hozo`（`plugins/db/spec/db.hozo`「read と効果」の全文）、`vocab/http.hozo`（同「`http` の語彙」）、`plugins/go-cli/cli.hozo`（`plugins/go-cli/cli.hozo`）。三つとも、値がないときの扱いのデコレータ（`db.nullable`、`http.required` / `http.default`、`cli.required` / `cli.default`）を持つ。今の語彙で書いてある仕様を、それに合わせて直す: リポジトリ直下の `main/spec/cli.hozo` と、その写し（`main/docs/cli.md`「cli.hozo」の `@cli.arg(1)`）、コーパスと規則ごとのテストとプラグインの単体テストの入力のうち、`@db state …`、引数のない `@cli.arg`、一つの `@http.body` を「本文そのもの」と読ませているもの、フィールドの既定値（`= 1`）、`@db.nullable` のない省略可能な列、`@http.required` / `@cli.required` を書かずに「なければ誤り」を当てにしているもの。基底 `go` が op の置き場を直に持つ効果と読む状態で決め（`SharedState` の命令）、`New<Model>` を出さず、`go-sqlite`、`go-http`、`go-cli` が、それぞれの文書の通りに出す（`plugins/go-sqlite/spec/go-sqlite.hozo` の `Requirement.GOSQL_REQ3`「op の中身」、`Requirement.GOSQL_REQ9`（補助）、`plugins/go-http/spec/go-http.hozo` の `Requirement.GOHTTP_REQ2`、`Requirement.GOHTTP_REQ2` の「入力の読み方」「通信の形」、`plugins/go-cli/spec/go-cli.hozo` の `Requirement.GOCLI_REQ2`、`Requirement.GOCLI_REQ3`）。`go-valid` が GOVALID-2 を返さない。hozoc 自身の骨組み（`main/internal/gen/`）を、生成し直してある。すべてのプラグインのマニフェスト（サンプルの中の `go-ratelimit` を含む）の `protocol` が 0.5 になる。サンプル `shop-server` の `TestSamples` が、飛ばしなしで、すべて通る（`tests/samples/README.md`「移行の間」）。残っていた二点は決めた（決定 GOHTTP_ADR7） |
| R4 | 例外、効果、`read` を同じ書き方にする（同「決めたこと」LANG_ADR184、LANG_ADR23 の（a）、LANG_ADR24、LANG_ADR187、DB_ADR9〜DB_ADR12、GOSQL_ADR8、GO_ADR21、GOSQL_ADR9、GOHTTP_ADR8、REPO_ADR16、GOSQL_ADR11、「設計書から離れた決定」LANG_ADR406〜LANG_ADR409） | 済み。文書とサンプルを先に書き、その後に実装を入れた。条件: 言語（節の区切りの `,`、引数を持つ `exception` / `effect` / `read` の宣言、配線からの `read` と効果の呼び出しと、直に呼ぶ組み込みの効果、引数を持つ `throw`、葉の op が `reads` / `effects` を書けないこと、核の印 `@repeatable`、版）を、解析・検査・IR・スキーマ・SDK が持つ（`main/docs/grammar.md`「exception / effect / read」「decorator の宣言」「配線」、`main/docs/check.md`「状態に触れるもの」、`plugins/language/docs/ir.md`「版」）。語彙のファイルが、文書の形になる: `vocab/db.hozo`（`plugins/db/spec/db.hozo`の全文）、`vocab/http.hozo`（同「同梱する語彙」の `BadRequest`）。今の語彙と言語で書いてある、サンプル `shop-server` の外の、すべての仕様（リポジトリ直下の `main/spec/cli.hozo` と、その写し `main/docs/cli.md`「cli.hozo」、コーパス、規則ごとのテスト、プラグインの単体テストの入力と、その `views.json`。サンプルの中の `go-ratelimit` の `views.json` と、それに合わせる `testdata/seams/behavior_test.go` を含む）を、新しい書き方と版に直す。基底 `go` が、`read` と効果を状態の単位のメソッドにし、配線からそれを呼び、`SharedState` を出さず、例外を引数ごとのフィールドで出す（`plugins/go/spec/go.hozo` の `Requirement.GO_REQ7` の「op の置き場」、`Requirement.GO_REQ7` の「状態の単位」、`Requirement.GO_REQ8` の「呼び出し」、`Requirement.GO_REQ4` の「exception」）。`go-sqlite` が、`read` と効果の中身を宣言から作り、`@db.transaction` の継ぎ目を宣言して、その実装を出す（`plugins/go-sqlite/hozo-plugin.toml`、`plugins/go-sqlite/spec/go-sqlite.hozo` の `Requirement.GOSQL_REQ5`（read の中身）、`Requirement.GOSQL_REQ6`（効果の中身）、`Requirement.GOSQL_REQ8`「診断」）。`go-http` と `go-cli` が、例外の値を、引数の名前をキーにしたオブジェクトで返す（`plugins/http/spec/http.hozo` の `Wire.HTTP_REQ5`（失敗の応答）、`plugins/go-cli/spec/go-cli.hozo` の `Requirement.GOCLI_REQ4`）。hozoc 自身の骨組み（`main/internal/gen/`）を、生成し直してある。すべてのプラグインのマニフェスト（サンプルの中の `go-ratelimit` を含む）の `protocol` が、`plugins/language/docs/ir.md`「版」の今の版になる。サンプル `shop-server` の `TestSamples` が、飛ばしなしで、すべて通る（`tests/samples/README.md`「移行の間」） |
| R5 | op の中身に立ち入らない: 基底 `go` の関数の形を一通りにする（同「決めたこと」LANG_ADR25、GO_ADR22、GO_ADR23） | 済み。文書とサンプルを先に書き、その後に実装を入れた。条件: 基底 `go` が、仕様の宣言を写した関数（op、`read` と効果のメソッド、分類の述語と判定関数、継ぎ目のメソッドと `body`）のすべてに、最初の引数 `ctx context.Context` と、最後の戻り値 `error` を出し、純粋さで形を分けない。判定の誤りを `panic` にするコードを出さない（`plugins/go/spec/go.hozo` の `Requirement.GO_REQ6`、`Requirement.GO_REQ8` の「呼び出し」、`Requirement.GO_REQ8` の「分類」）。`plugins/go/golang` が、その形を写す（`plugins/go/docs/packages.md`「`plugins/go/golang`（外へ出す）」）。相乗り（`go-valid`、`go-sqlite`、`go-http`、`go-cli`、サンプルの中の `go-ratelimit`）の出力と入力が、その形に合う。hozoc 自身の骨組み（`main/internal/gen/`）を生成し直し、`main/internal/app` の葉が `ctx` を取る（`main/internal/app`（パッケージ `app` の説明））。`hozoc` の外から見える振る舞い（コマンド、フラグ、環境変数、終了コード、出力）は変わらない。サンプル `shop-server` の `TestSamples` が、飛ばしなしで、すべて通る |
| R6 | IDE の設計から出た、言語と語彙の変更（同「決めたこと」DESIGN_ADR1、LANG_ADR201、DESIGN_ADR7、LANG_ADR202、LANG_ADR203〜LANG_ADR205、DESIGN_ADR9、DESIGN_ADR12、REPO_ADR38、LANG_ADR206〜LANG_ADR208、LANG_ADR28、DESIGN_ADR13、REPO_ADR39、LANG_ADR210〜LANG_ADR215、LANG_ADR218、LANG_ADR219 ほか） | **まだ。** 二つに分けて入れる（同 REPO_ADR41）: 言語の部分と、プラグインの部分。言語の部分は、文書、サンプル、実装が、入った（下の「R6 の、言語の部分」。終わったと言える条件は、案のまま。未決: #235）。プラグインの部分は、設計が決まり、四つの段が、入った: ユースケースと、フローと、テスト用の単位が出す形は、決まった（同 DESIGN_ADR14〜DESIGN_ADR16、GODESIGN_ADR1）。効果の入口の確かめの形も、決まった（同 LANG_ADR38、GO_ADR27）。テストの段と、作る役（単体テストは基底、インテグレーションテストと E2E テストは、デコレータを読むプラグイン）と、必要なケースの数え方も、決まった（同 REPO_ADR45、LANG_ADR39〜LANG_ADR41）。要求のテストの形（要求ごとに、入れ物を一つ）も、決まった（同 DESIGN_ADR17）。終わったと言える条件は、下の「R6 の、プラグインの部分」（同 REPO_ADR46）。四つの段は、すべて、入った: 段 1（条件と、標準の語彙）、段 2（基底 `go`: 単体テストの口と、効果の入口の確かめ）、段 3（`go-http`: インテグレーションテストの口）、段 4（テストのプラグイン `go-design` と、サンプル）。条件の一つずつを、どこが満たしているかは、同じ見出しの「条件を満たしている所」。残るのは、利用者が、聞かずに決めた細部（持ち主ごとの `spec/decisions/` の、`@adr.proposed` の決定）と、言語の部分の条件を、確かめること。どちらも、文書とサンプルを先に書き、その後に実装を入れる。入れるものは、下の「R6 に入れるもの」 |

R6 に入れるもの（決定 REPO_ADR38、LANG_ADR206〜LANG_ADR208、LANG_ADR28、DESIGN_ADR13、REPO_ADR39、LANG_ADR210〜LANG_ADR215、LANG_ADR218、LANG_ADR219 ほか）。一つずつ足すと、互いの整合が、点ごとに決まってしまうので、部分（言語、プラグイン）ごとにまとめて、一度に見る。それぞれの、決まっていることと、決めていないことの持ち主は、右の列:

| 入れるもの | 何のため | 持ち主 | 部分 |
|---|---|---|---|
| 対象のない分類（`classify … of never`。LANG_ADR239、LANG_ADR240） | 要求と、担い手を、名前を持つものとして宣言する | `main/docs/check.md`「分類」の「対象のない分類」 | 言語 |
| 分類のケースへのデコレータ。デコレータの引数で、ケースを指すこと。宣言では、`case of …` と書く（`of` の後ろは、`any`、型、分類の名前。LANG_ADR242、LANG_ADR251、LANG_ADR254） | 担い手の種類。設計から、要求への、紐づけ | 同上 | 言語 |
| ユースケース図の語彙（`prd.actor`、`prd.usecase`）と、業務フロー図の語彙（`prd.business`）と、要求を指す語彙（`prd`）。どれも、標準の語彙で、もう、ある（DESIGN_ADR14、DESIGN_ADR16、REPO_ADR46。`plugins/design/spec/prd.hozo`「設計の図の語彙」）。テスト用の単位と、テストのプラグイン（E2E テストを受け取る口。GODESIGN_ADR1）。フローの名前空間を、テスト用の単位だけの対象にすることは、今の設定の決まりで言えるので、言語は、変えない | 操作の op（ユースケース）を、実装のコードに出す（DESIGN_ADR15）。フローの op から、E2E テストを決める | `plugins/design/spec/prd.hozo`「設計の図の語彙」「担い手の種類と、フローの名前空間」、`docs/test-conventions.md` | プラグイン |
| 配線の、「並列にできる」アームを並べる書き方（`disjoint`）と、その検査（LANG_ADR210〜LANG_ADR215、LANG_ADR218、LANG_ADR225）。並びの一つずつの繰り返し（TS 風の `for` 文。既定で、直列。結果は、外の、並びの `val` に、`collect` で集める。`disjoint for` で、「並列にできる」を言う。中に、`return` は、書けない。LANG_ADR221、LANG_ADR222、LANG_ADR228、LANG_ADR231〜LANG_ADR233、LANG_ADR235） | アクティビティ図 | `main/docs/grammar.md`「配線」 | 言語 |
| 配線の束縛（今の `const`）を、値が一度だけ入る入れ物の宣言（`val`）に、替える（LANG_ADR223、LANG_ADR224、LANG_ADR226）。未代入の `val` は、読めない（LANG_ADR234）。今の仕様とサンプルの `const` の、書き換え | 配線は、値を受けて渡す意図を書くもので、束縛は、定数でも変数でもない。ブロックの外に、値を出す | `main/docs/grammar.md`「配線」 | 言語 |
| 配線の `;` を、文の終わりを明示する印にする: 文が `}` で終われば、省ける（LANG_ADR227） | ブロックで終わる文（`disjoint`、`for`、文として書く `match`）の、終わりの書き方を、一つの決まりにする | `main/docs/grammar.md`「配線」 | 言語 |
| `match` の頭の全体に、丸括弧を付ける（LANG_ADR229、LANG_ADR230）。今の仕様とサンプルの `match` の、書き換え | 配線の、ブロックを持つ文の頭を、同じ見え方にする | `main/docs/grammar.md`「配線」 | 言語 |
| 効果の入口の確かめ（効果の validator）: 絞り込んだ引数を持つ効果は、入口で、引数が、言ったとおりのケースにあるかを、今ある判定の口で確かめる（LANG_ADR38、GO_ADR27） | 想定していない遷移を、動いているときに、仕様の例外でない失敗にする | 言語の約束 `language.contracts.Base.EntryCheck`（`plugins/language/spec/language.hozo`） | プラグイン |
| 単体テストを受け取る口（基底が出す）: 人か AI が中身を書く関数（葉の op、分類の判定）に、結果ごとのケース（LANG_ADR39、LANG_ADR40）。インテグレーションテストを受け取る口（入口のデコレータのプラグインが出す。HTTP なら `go-http`）: 入口の op に、結果ごとのケース（LANG_ADR41）。走らせる所と、結果が、そのケースのものであることの確かめは、Hozo が作る（REPO_ADR45） | 必要なテストケースが、用意されていて、通っていることを、担保する | `docs/test-conventions.md` | プラグイン |
| テストのラベル: テストの名前（E2E テストは、フローの名前。GODESIGN_ADR1。要求のテストは、要求の名前。DESIGN_ADR17）。要求のテストを受け取る口（テストのプラグインが出す）: 要求ごとに、入れ物を一つ。中のケースの数は、決めない。要求を指す印（`@prd.ref`）は、辿るためのもので、テストの中身は、そこから作らない（DESIGN_ADR17） | 書かなければならないテストと、テストコードを、結ぶ。要求を足したら、テストが要ることを、担保する | `docs/test-conventions.md`「要求のテスト」、`plugins/design/spec/prd.hozo`「設計の図の語彙」 | プラグイン |
| 配線の op を、手で書く道（仕組みは、後で、考え直す。LANG_ADR36。R6 に入れるかは、そのとき決める）: hozoc が作った範囲（`generated`）と、人が手直しした範囲（`slot`）を示す、対のコメント。`slot` の中を、作り直さないこと。流れのテストの生成 | 実際のコードの、細かい手直しを、受ける | 「もとの考えと、Hozo が守るもの」 | 決めていない（LANG_ADR36） |

R6 に、入れないと決めたもの: 名前空間の種類（決定 REPO_ADR39）。判定の語彙（同 GO_ADR27: 述語の中身と、行の遷移を持つ効果の中身を、デコレータから作れるようにする語彙。要件として残し、形は、決めていない）。プラグインが読む、コメントのタグ（同 LANG_ADR241: 言語と IR に、足すものが、ない）。

プラグインの部分の、終わったと言える条件と、整合を見た点は、「R6 の、プラグインの部分」。言語の部分は、「R6 の、言語の部分」。

R2 の成果物:

| 成果物 | 文書 |
|---|---|
| 設定: `[emit.options]`、プロジェクト全体の `[options]`（CFG_REQ17）、基底と相乗り（CFG_REQ12〜CFG_REQ14）、型の置き場（CFG_REQ15）、継ぎ目（CFG_REQ16）、語彙の名前空間の単位 | `main/docs/config.md` |
| プロトコル: 版 0.4（`requires`、`seams`、`View.config` の `index` / `base` / `options` / `seams`、`select` の廃止） | `plugins/language/docs/plugin-protocol.md`、`plugins/language/docs/ir.md`「その名前空間から見た IR」 |
| 外へ出すパッケージ: `plugins/language/go/sdk`（`Options`）、`plugins/go/golang`（形の規則）、`plugins/go-valid/govalid` | `plugins/language/docs/packages.md`、`plugins/go/docs/packages.md`、`plugins/go-valid/docs/packages.md` |
| プラグイン `plugins/go`、`plugins/go-valid`、`plugins/go-sqlite`、`plugins/go-http`、`plugins/go-cli`（作り直し） | `plugins/go/spec/go.hozo`、`plugins/go-valid/spec/go-valid.hozo`、`plugins/go-sqlite/spec/go-sqlite.hozo`、`plugins/go-http/spec/go-http.hozo`、`plugins/http/docs/plugin-http.md`、`plugins/valid/docs/plugin-valid.md`、`plugins/db/docs/plugin-db.md`、`plugins/go-cli/docs/plugin-go-cli.md` |
| `emit` の手順（本体は出力を作らない）、`main/spec/cli.hozo` と `hozo.toml`、`main/internal/app` | `main/docs/cli.md` |
| 語彙: `http.BadRequest` | `plugins/http/spec/http.hozo` |
| テスト: サンプルのサブテスト、コーパスのゴールデンの作り直し、`select` のコーパスと `pick` の削除 | `docs/testing.md`、`tests/samples/README.md` |
| サンプルの中のプラグイン `go-ratelimit`（継ぎ目の中身を出す、プロジェクトの中のプラグインの例）の実装 | `tests/samples/shop-server/README.md`「サンプルの中のプラグイン」 |

#### R6 の、言語の部分

R6 のうち、言語（解析、検査、IR）が変わる部分。「R6 に入れるもの」の表の、部分が「言語」の行を、入れる。プラグインの部分より先に、実装まで進める（決定 REPO_ADR41）。

設計は、決まった。言語の文書（下の「書いた文書」）、サンプル、実装は、入った。下の条件は、どれも、満たしている（CI は、手元で、同じ確かめを走らせた結果）。終わったと言える条件は、案のまま（未決: #235）。

終わったと言える条件（案）。文書とサンプルを先に書き、その後に実装を入れた:

- 言語を、解析・検査・IR・スキーマ・SDK が持つ: 対象のない分類（`classify … of never`）、分類のケースへのデコレータ、デコレータの宣言の、分類のケース（`case of …`。付ける先と、引数の種類）、引数でケースを指すこと、配線の `val`、`=`、`disjoint`、`for`、`disjoint for`、`collect`、文の終わりの `;` の決まり、`match` の頭の丸括弧、それぞれの検査、版。
- 古い書き方（`const x = …`、丸括弧のない `match x by C { … }`）は、新しい書き方をメッセージで示す、SYN_REQ3 になる。
- リポジトリの `.hozo` のすべて（コーパス、規則ごとのテスト、単体テストの入力、サンプル、語彙、`main/spec/cli.hozo`）が、新しい書き方で、`check` を通る。
- 新しい検査の規則（`main/docs/check.md`「診断」の WIRE_REQ10〜WIRE_REQ14、DISJ_REQ1〜DISJ_REQ3、CLS_REQ9。`main/docs/types.md`「診断」の TYPE_REQ16）が、`docs/testing.md`「規則ごとのテスト」の形で、確かめてある。
- 基底 `go` が、新しい文（`val`、`=`、`disjoint`、`for`、`collect`）を出す。サンプル `shop-server` に、新しい文を使う op（`server.getMyPage`、`server.resendNotices`）を足し、手で書いた、期待する出力と、`TestSamples` が、飛ばしなく、一致する（決定 REPO_ADR42、REPO_ADR43）。
- 仕様だけのサンプル `order-app` の、五つの op（`docs/wiring-trial.md`「書き直し」）が、新しい文で、書き直してある（同 REPO_ADR42）。
- 対象のない分類に、基底 `go` は、何も出さない。
- 言語サーバーと、シンタックスハイライトが、新しい予約語と、ブロックの中の名前を、扱う（`main/spec/lsp.hozo` の `hozo.lsp.server.Requirement`、`editors/vscode/docs/editors.md`「TextMate の文法」）。
- hozoc と、すべてのプラグインのマニフェストが、新しい版になる。hozoc 自身の骨組み（`main/internal/gen/`）を、書き換えた `main/spec/cli.hozo` から、生成し直してある。
- 文書とコードの一致を見るテスト（`docs/testing.md`「文書とコードの一致」）と、CI（同「CI」）が通る。

条件に入れないもの: 実際に、並列に動かすこと（出力する言語のオプション）。TS の基底（「段階」の 5）。IDE の図。プラグインの部分と、その語彙を使う、サンプルの宣言（担い手、要求）。

書いた文書。決まりの持ち主は、これらの見出し（この見出しにあった、「決定から、導いたこと」と、細かい点の表は、そこへ移した）:

| 文書 | 書いたこと |
|---|---|
| `main/docs/grammar.md`「予約語」「classify」「decorator の宣言」「配線」「決めたこと」 | 予約語。`of never`。ケースの前のデコレータ。付ける先と、引数の種類の、分類のケース。配線の文法。なくした書き方 |
| `main/docs/check.md`「分類」の「対象のない分類」、「値の入れ物」「繰り返し」「disjoint」、「計算」の「Sig(O, v)」「reads」、「診断」 | 対象のない分類の決まり。`val`、`for`、`collect`、`disjoint` の決まりと、検査。入れ子と、繰り返しの、計算。新しい診断（WIRE_REQ10〜WIRE_REQ14、DISJ_REQ1〜DISJ_REQ3、CLS_REQ9） |
| `main/docs/resolve.md`「スコープ」「手続き」「位置ごとに受け付ける種類」 | ブロックの中の名前。`=` と `collect` の左。分類のケース |
| `main/docs/types.md`「式の型」「val の型」「デコレータの引数」「診断」 | `val` の型。`for` の変数の型。`any` の後ろの、分類のケース。TYPE_REQ16 |
| `plugins/language/docs/ir.md`「classify」「decorator」「配線」「デコレータの適用」「正規化」「版」 | 文の種類。ケースのデコレータ。`CaseKind`。引数の値の、ケース。版（R6 の言語の部分は 0.10。`CaseKind.subject` を型にした 0.11 は、同 LANG_ADR254。`Effect.throws` を足した 0.12 は、同 LANG_ADR257。核の型の名前を替えた 0.13 は、同 LANG_ADR263。型の種類 `record` をなくして、`Model.index` を足した 0.14 は、同 LANG_ADR264。標準の分類 `nullable` のケースの名前を替えた 0.15 は、同 LANG_ADR266。`RowTransition.from` をなくした 0.16 は、同 LANG_ADR269） |
| `plugins/go/spec/go.hozo` の `Requirement.GO_REQ8` の「文」、`Requirement.GO_REQ8` の「match」、`Requirement.GO_REQ8` の「分類」 | 新しい文の Go。`disjoint` は、直列。対象のない分類は、何も出さない |
| `main/spec/lsp.hozo` の `Requirement.Definition` の表、`docs/packages.md`、`main/docs/cli.md` | `val`、分類のケースの、飛び先。例の書き換え |


#### R6 の、プラグインの部分

R6 のうち、語彙と、基底・プラグインの出力が変わる部分。「R6 に入れるもの」の表の、部分が「プラグイン」の行を、入れる。言語の部分の後に、設計をすべて決め、整合を見てから、入れる（決定 REPO_ADR41）。

設計は、決まった（同 DESIGN_ADR14〜DESIGN_ADR16、GODESIGN_ADR1、LANG_ADR38、GO_ADR27、REPO_ADR45、LANG_ADR39〜LANG_ADR41、DESIGN_ADR17）。下の条件は、利用者が、全文を確かめた（同 REPO_ADR46）。入った段は、下の表の「状態」の列。

入れる順。どの段も、文書 → サンプルの期待する出力 → テスト → 実装の順:

| 段 | 入れるもの | 状態 |
|---|---|---|
| 1 | この見出しの条件と、標準の語彙（`prd` と、その下の `prd.actor`、`prd.usecase`、`prd.business`） | 入った |
| 2 | 基底 `go`: 単体テストの口と、効果の入口の確かめ | 入った（形の持ち主は `plugins/go/spec/go.hozo` の `Requirement.GO_REQ12`、`Requirement.GO_REQ7` の「効果の入口の確かめ」。聞かずに決めた細部は、持ち主ごとの `spec/decisions/` の、`@adr.proposed` の決定） |
| 3 | `go-http`: インテグレーションテストの口 | 入った（形の持ち主は `plugins/go-http/spec/go-http.hozo` の `Requirement.GOHTTP_REQ4`。聞かずに決めた細部は、持ち主ごとの `spec/decisions/` の、`@adr.proposed` の決定） |
| 4 | テストのプラグイン: フローの E2E テストの口と、要求の入れ物の口。サンプル `shop-server` に、担い手、操作の op、フロー、要求を足す | 入った（プラグインの名前は `go-design`。形の持ち主は `plugins/go-design/docs/plugin-go-design.md`。サンプルに足したものは `tests/samples/shop-server/README.md`「R6 のプラグインの部分で足したこと」。聞かずに決めた細部は、持ち主ごとの `spec/decisions/` の、`@adr.proposed` の決定） |

終わったと言える条件:

- **語彙**: `prd.actor`（`human`、`bot`、`ai`）、`prd.usecase.of`、`prd.business.flow`、`prd.ref` が、`plugins/design/spec/prd.hozo` にある。
- **基底 `go`、単体テスト**: 人か AI が中身を書く関数（葉の op、分類の判定）に、結果ごとの単体テストの口と、それを走らせる関数を出す。ケースが足りなければ、コンパイルできない（`docs/test-conventions.md`「単体テスト」）。
- **基底 `go`、入口の確かめ**: 絞り込んだ引数を持つ効果の入口で、引数のケースを確かめる。違えば、仕様の例外でない失敗を返す（同「ステートマシン図」）。
- **`go-http`**: `@http.*` の入口に、結果ごとのインテグレーションテストの口を出す。走らせる側は、HTTP の層を通して呼び、状態コードと、本文の形を確かめる（同「テストの規約」の「インテグレーションテスト」）。
- **テストのプラグイン**（仮の名前 `go-e2e`。決めた名前は `go-design`）、**フロー**: `@prd.business.flow` の op に、E2E テストの口を出す。フローが、操作の op のほかを呼んでいれば、診断を出す（同「E2E テスト」）。
- **テストのプラグイン、要求**: 要求ごとの、テストの入れ物の口を出す。どこからも指されていない要求を、診断で知らせる（同「要求のテスト」）。
- **サンプル**: `shop-server` に、担い手、操作の op の名前空間、フロー、要求を足す。四つの口の期待する出力を、手で書き、hozoc の出力と、一致する。
- **サンプルのテスト**: 四つの口を、すべて満たして、通る。口を一つ欠いた実装が、コンパイルできないことも、確かめる。
- **確かめ**: 文書とコードの一致を見るテスト（`docs/testing.md`「文書とコードの一致」）と、CI と同じ確かめ（同「CI」）が、通る。

条件を満たしている所（段 4 を入れたときに、一つずつ、確かめた）:

| 条件 | 満たしている所 |
|---|---|
| 語彙 | `plugins/design/spec/prd.hozo`（`prd` と、その下の `prd.actor`、`prd.usecase`、`prd.business`。語彙のプラグイン `design` が配る） |
| 基底 `go`、単体テスト | `plugins/go/spec/go.hozo` の `Requirement.GO_REQ12`。サンプルの `gen/go/server/servertest/leaves.go` |
| 基底 `go`、入口の確かめ | `plugins/go/spec/go.hozo` の `Requirement.GO_REQ7` の「効果の入口の確かめ」。`plugins/go` の単体テスト |
| `go-http` | `plugins/go-http/spec/go-http.hozo` の `Requirement.GOHTTP_REQ4`。サンプルの `gen/go/server/servertest/http.go` |
| テストのプラグイン、フロー | `plugins/go-design/spec/go-design.hozo` の `Requirement.GODESIGN_REQ3`。操作の op のほかを呼ぶフローは GODESIGN_REQ8（error） |
| テストのプラグイン、要求 | `plugins/go-design/spec/go-design.hozo` の `Requirement.GODESIGN_REQ4`。どこからも指されていない要求は、warning（同 `Requirement.GODESIGN_REQ14`（要求は、どれかの設計から指される）） |
| サンプル | `tests/samples/shop-server/` の `design.hozo`（担い手、要求）、`client.hozo`（操作の op）、`flows.hozo`（フロー）。四つの口の期待する出力は、`gen/go/server/servertest/leaves.go`（単体）、`gen/go/server/servertest/http.go`（インテグレーション）、`gen/go/flows/flowstest/design.go`（E2E と、要求）。`TestSamples` が、hozoc の出力と比べる |
| サンプルのテスト | `tests/samples/shop-server/app/` のテスト（`README.md`「R6 のプラグインの部分で足したこと」）。口を一つ欠いた実装が、コンパイルできないことは、サンプルでは、口のメソッドの数を、リフレクションで数え、コンパイルそのものは、プラグインの単体テストが確かめる（`plugins/go` の単体テスト、`plugins/go-http` の `TestIncompleteHTTPCasesDoNotCompile`、`plugins/go-design` の `TestIncompleteDoNotCompile`） |
| 確かめ | `docs/testing.md`「文書とコードの一致」「CI」の確かめを、手元で走らせた。`main` の先頭（`13e7633`）で、CI（GitHub Actions）も緑 |

条件に入れないもの:

- 判定を、デコレータから作る語彙（要件にだけ、ある。決定 GO_ADR27）。
- 呼ぶ先の op を、にせものに差し替える単体テスト（目標。同 LANG_ADR40）。
- 仕様から決まる確かめ（後の状態など）を、どこまで作るか。入れるのは、結果の見分けと、通信の形まで。
- `go-cli` の入口のテスト。TS の基底（「段階」の 5）。要求ごとのファイルの雛形（同 DESIGN_ADR17）。IDE の画面。
- `order-app` への当てはめ。決めていない点が、二つある（画面の操作の入口は、`@entry` の付いたデコレータの付いた op。決定 BROWSER_ADR9）: 「含む」（ユースケースの op が、別のユースケースの op を呼ぶこと。未決: #270）。今の入口が、どの層に当たるか（未決: #308）。

整合を見た点:

- **テスト用の単位と、アプリの単位の、基底の違い**: 今回は、どちらも Go なので、当たらない。画面が、TS の基底で出るようになるときに、決める（使う型の名前空間は、同じ基底の出力を持つ、という決まりは `main/docs/config.md` の CFG_REQ15）。
- **入口の確かめと、`plugins/language/docs/requirements.md`「出力を推論しない」**: 確かめは、宣言（引数の型）から決まる。推論ではない。判定は、今ある口を使い、述語で決まる分類では、述語が正しければ、という前提が残る。
- **サンプルの期待する出力を、手で書く決まり**（`docs/testing.md`「トランスパイラのテスト」）: テストの口も、期待する出力に含める。
- **要求が、どのケースかを、どう見分けるか**: 段 4 で、設定で言う、と決めた（`go-design` のオプション `requirements`。`plugins/go-design/spec/go-design.hozo` の `Requirement.GODESIGN_REQ4`。利用者は、確かめていない: 決定 GODESIGN_ADR12）。

段を作るときに決める点（未決: #374）:

- 基底が、単体テストの口を、どのパッケージに出すか（`plugins/go/spec/go.hozo` の `Requirement.GO_REQ7`との関係）。op を包むデコレータと、継ぎ目を持つ op を、単体テストで、どう呼ぶか（段 2）。
- 相乗りするプラグイン（`go-http`）が、テストのコードを足すこと（段 3）。決めた形は、`plugins/go/spec/go.hozo` の `Requirement.GO_REQ2` の「相乗りのファイル」（テストのパッケージに、プラグインごとのファイル一つ）。
- E2E テストの口と、要求の入れ物の口の、置き場と名前（段 4）。決めた形は、`plugins/go-design/spec/go-design.hozo` の `Requirement.GODESIGN_REQ2`（フローの名前空間の、テストのパッケージに、`design.go`）。

手で書いた配線の op（`generated` と `slot`）は、この部分には、入れない（同 LANG_ADR36）。

#### R6 の、プラグインの部分の後に足したもの: 走ったかの確かめ

「R6 の、プラグインの部分」の口は、口を渡す一行を、人が書いたときにだけ、ケースの漏れを、コンパイルエラーにする。その穴を、カバレッジとの突き合わせで、ふさぐ（決定 LANG_ADR42）。上の、終わったと言える条件（同 REPO_ADR46）には、入れていない。

| 入れたもの | 持ち主 |
|---|---|
| テストの対応表（走らせる関数の、どの行が、どのテストか）を、口を出すトランスパイラ（基底 `go`、基底 `rust`、`go-http`、`go-design`）が、出力と一緒に出す | `plugins/language/docs/plugin-protocol.md`「テストの対応表」、`plugins/go/spec/go.hozo` の `Requirement.GO_REQ12` の「テストの対応表」、`plugins/rust/spec/rust.hozo` の `Requirement.RUST_REQ12` の「テストの対応表」 |
| カバレッジのファイルを読む direction `coverage`（基底のプラグインが実装する。Go は、`go test -coverprofile` の形。Rust は、LCOV の形） | `plugins/language/docs/plugin-protocol.md`「coverage」、`plugins/go/spec/go.hozo` の `Requirement.GO_REQ12` の「カバレッジを読む」、`plugins/rust/spec/rust.hozo` の `Requirement.RUST_REQ12` の「カバレッジを読む」 |
| コマンド `hozoc tests --coverage <パス>`（TESTS_REQ1〜TESTS_REQ3） | `main/spec/cli.hozo` の `confirmTests`、`main/docs/cli.md`「診断」 |
| 担保の言い方を、三つ（欠けていない、走った、通った）に分けること | `docs/test-conventions.md`「担保すること」 |
| サンプル `shop-server` の、対応表の期待する出力と、突き合わせのテスト | `tests/samples/README.md`、`docs/testing.md`「サンプル」 |

聞かずに決めた細部は、持ち主ごとの `spec/decisions/` の、`@adr.proposed` の決定。

## 最初に決めること

### 実装言語

決定（2026-11-09）: 本体と言語サーバーは **Go**。この節が言うのは、今の本体（`main/`）。作り直す hozoc は、Rust で実装する（決定 REPO_ADR149。作業: #410）。

§4.4「`hozoc` は特定の実行環境に依存しない」と、§16 で TypeSpec を廃案にした理由「Node.js の上で動き、特定の実行環境に依存しない方針と合わない」から、本体は実行環境を要求しない単一のバイナリにする。候補は Rust と Go で、どちらも満たす。

Go にした理由は `plugins/language/docs/requirements.md`「プラグインの書き方」に依る。設計書の例は最初から `browser` が TS、`server` が Go（§4.5）で、Go 向けの一次プラグインを初期から持つ。本体が Go なら、Go のプラグインは IR の型を本体から直接 import でき、SDK の生成は TS 向けだけで済み、モノレポのツールチェーンは Go と Node の二つで済む。Rust なら SDK を TS と Go の両方に生成し、ツールチェーンは三つになる。Rust の利点（WASM / napi で Node のプロセス内に本体を載せやすい）は、今は必要になっていない。

言語に関わるもの（解析、検査、展開、言語サーバー）はすべて Go の `hozoc` に集約する。エディタの対応は、そのエディタの拡張が要求する言語で書き、`hozoc lsp` を起動して接続する薄いクライアントにとどめて言語の知識を持たせない。初期は VS Code 拡張（TypeScript）だけ（`editors/vscode/docs/editors.md`「VS Code 拡張」）。

## 実装に要るものと、決めた文書

実装に要るものを、どの文書が決めたか。「設計書にあったもの」の列は、出発点のアイデア集（`docs/README.md`「設計書という呼び名」）にあった元の考えで、今の持ち主は「決めた文書」の列。決定は、持ち主ごとの `spec/decisions/`。

| 要るもの | 設計書にあったもの | 決めた文書 |
|---|---|---|
| 文法 | 例だけ | `main/docs/grammar.md` |
| IR の形と正規化、「その名前空間から見た IR」 | §2、§4.6 に方針だけ | `plugins/language/docs/ir.md` |
| 名前の解決の手続き | §3.2 に規則 | `main/docs/resolve.md` |
| 型の互換 | §6.5、§7.1 に方針 | `main/docs/types.md` |
| 検査の手続きと、例外・効果・`bind` の計算 | 各節に規則 | `main/docs/check.md` |
| `hozo.toml` の全体の設定と、出力の単位 | §4.5（名前空間ごとの設定と継承。単位の一覧に変えた。決定 MAIN_ADR307） | `main/docs/config.md` |
| 語彙の宣言の読み込み元 | なし | `main/docs/vocab.md` |
| プラグインの探索、マニフェストの追加項目（トランスパイラの一覧を含む）、語彙に固有の検査 | §4.6 に形だけ | `plugins/language/docs/plugin-protocol.md` |
| 言語ごとの出力の担い手と形 | §4.3 に方針 | 担い手は、言語ごとの基底のトランスパイラ（`main/docs/config.md`「基底と相乗り」）。本体は言語を知らない。Go の形は `plugins/go/spec/go.hozo`。TS は段階 5 |
| 語彙ごとの出力（検証、HTTP、DB） | §4.2、§4.3 に方針 | `plugins/go-valid/spec/go-valid.hozo`、`plugins/valid/spec/valid.hozo`（制約の意味）、`plugins/valid/docs/plugin-valid.md`（制約を付けられる先）、`plugins/go-http/spec/go-http.hozo`、`plugins/http/docs/plugin-http.md`（HTTP の通信の形）、`plugins/go-sqlite/spec/go-sqlite.hozo`、`plugins/db/docs/plugin-db.md`（表と、`read` と効果の決まり） |
| `cli` の語彙の意味 | `examples/hozoc.hozo` | `plugins/cli/spec/cli.hozo` |
| 診断の形と終了コード | `examples/hozoc.hozo` に一部 | `main/docs/diagnostics.md` |
| hozoc の振る舞いと `main/spec/cli.hozo` | `examples/hozoc.hozo` | `main/docs/cli.md` |
| 言語サーバー | なし | `main/spec/lsp.hozo` の `hozo.lsp.server.Requirement` |
| 命名規則の違反の強さ、束縛の数の閾値 | なし | `main/docs/check.md`（NAME_REQ1、WIRE_REQ6） |

### 検査の規則の一覧

検査の規則（エラーコード、条件、重さ）の持ち主は、仕様の、要求のケースと、それを指す例外（書き方は `plugins/language/docs/requirements.md`「誤りは、要求に反した例外」）。本体の分は、名前空間 `hozo.diagnostics`（`main/spec/diagnostics/` の下。決定 LANG_ADR384、LANG_ADR412）、プラグインの分は、それぞれのプラグインの仕様。実装の中のコメントと、テストの名前は、そのエラーコードを書く。

エラーコードは、なくしても、別の意味に使い回さない（決定 REPO_ADR5）。要求をなくすときは、ケースを消さずに、`@prd.retired` を付ける。前の形の ID（`RES-1` の形）と、今のエラーコードの対応は `main/docs/diagnostics.md`「前の ID」。

## 品質の要件

次の四つは、hozoc の要求で、要求の文面の持ち主は、hozoc 自身の仕様 `main/spec/cli.hozo` の分類 `Requirement` のケース（決定 REPO_ADR51）。どの宣言が、その要求のためのものかは、同じ仕様の `@prd.ref` が言う。ここに書くのは、理由と、仕様に書いていない補足だけ。

- 配布（`Requirement.SingleBinary`）: 出どころは §4.4。補足: VS Code 拡張は、対応する OS のバイナリを同梱するか、初回に取得する。
- 共有（`Requirement.SharedDiagnostics`）: 理由は、同じ入力に対する診断が、二つの入口（`hozoc build --no-emit` と `hozoc lsp`）で食い違わないため。
- 決定性（`Requirement.Deterministic`）: 理由は、生成物の差分がレビューできるため。
- 診断（`Requirement.NamedOmission`）: 出どころは §7.2「どれが漏れているかまで示す」。

次の二つは、作り方についての要求で、仕様（`main/spec/cli.hozo`）には、書いていない（結ぶ先の宣言がない。未決: #176）。

- テスト: 規則ごとに通る例と落ちる例があり、設計書の例が `hozoc build --no-emit` を通り、言語サーバーの診断が `hozoc build --no-emit` と一致する。置き場と書き方は `docs/testing.md`。
- 追跡: 規則を実装するコードとテストは ID を書く。規則が変わったとき、ID の表から変える場所を引けるようにするため。
