# 診断

## この文書が決めること

検査・解析・設定・プラグインが報告する診断の構造、表示の形式、終了コード。Go の型は `main/internal/diag`。

## 構造

```go
type Severity int // Error, Warning

type Diagnostic struct {
    Severity Severity
    Code     string          // エラーコード。要求のケースの名前（"RES_REQ1"、"SYN_REQ3"、"GOVALID_REQ8"）
    Message  string          // 一文。何が、どこで、どう違うか。名前は FQN で
    Span     *source.Span    // 位置（バイトのオフセット。main/docs/packages.md「`main/internal/source`」）。位置がなければ nil
    File     string          // Span が nil のときのファイル（hozo.toml など）。空なら全体
    Related  []Related       // 関連する位置（重複の相手、例外の出どころの行など）
    Data     map[string]any  // 機械が読む補足。項目は、断り方の例外の引数（下の箇条）。JSON に出し、コードアクション（main/docs/lsp.md「段階 4 の後」）が使う
}

type Related struct {
    Span    source.Span
    Message string
}
```

- `Code` は、エラーコード: 破られた要求のケースの名前（`<接頭語>_REQ<番号>`。書き方の持ち主は `plugins/language/docs/requirements.md`「誤りは、要求に反した例外」）。要求の持ち主は、診断を出すもので決まる。
  - 本体（hozoc）が出す診断: 仕様の名前空間 `hozo.diagnostics` の、分類 `Rule`（言語と設定の規則。`main/spec/diagnostics/rule.hozo`）と `Hozoc`（マニフェスト、プラグインの応答、`hozoc tests`、言語サーバー、構文、ファイルの読み込み。`main/spec/diagnostics/hozoc.hozo`）のケース（決定 LANG_ADR412）。
  - プラグインが返した診断: そのプラグインの仕様の、要求のケース（`GOVALID_REQ8`）。トランスパイラが `emit` の応答の、語彙のプラグインが `read` の応答の、`errors` で返したコードと、`warnings` の要素に付けたコード（`plugins/language/docs/plugin-protocol.md`「emit」「read」）は、そのまま `Code` になる。
  - 要求のケースの名前でないコードは、「要求のケースの名前でないコード」の一つだけ。
- `Severity` は、断り方の例外に付けたデコレータ `error` の、二つめの引数（書かなければ error。warning は `error.Severity.Warning`）。例外を持たない要求は、診断を出さない（計算や正規化で守るもの、文法で閉じるもの、ほかの要求が断るもの）。
- 本体のコードが出しうる `Code` が、どれも `hozo.diagnostics` のケースにあり、重さが、そのケースの例外と合っていることは `main/tests/codes_test.go` が確かめる（`GO-INTERNAL` は、除く。プラグインの分を確かめる所は `docs/testing.md`「文書とコードの一致」）。
- `Message` は、`docs/` の文書の言葉で書く。例: BIND_REQ4 → `openOrders の呼び出しで必須の入力 token が明示でも bind でも埋まっていない`。
- `Message` は、設計書（`docs/README.md`「設計書という呼び名」）と、その節番号（「§n」）を引かない。設計書は仕様の持ち主ではなく、利用者が読んで確かめる先にならない。文書を引くなら、`docs/` の文書と見出しを引く（`main/docs/check.md`「残りのケース」）。
- `Data` の項目は、断り方の例外の引数（`exception NameNotFound(candidates: string[]);` なら、`data` は `{ "candidates": [...] }`）。引数のない例外の診断は、`Data` を持たない。

### 要求のケースの名前でないコード

本体と、このリポジトリのプラグイン（`plugins/`）が出すコードのうち、要求のケースの名前でないのは、Go の基底の不具合の `GO-INTERNAL`（持ち主は `plugins/go/docs/plugin-go.md`「診断」）と、Rust の基底の `RUST-INTERNAL`（決定 RUST_ADR18）だけ。

### 前の ID

本体のエラーコードは、前は、診断の ID（`RES-1` の形）と、番号のない三つのコード（`SYNTAX`、`IO`、`PLUGIN`）だった。前の ID は、コミットの記録や、認めた決定の本文に出てくる。今のコードの番号は、分野ごとに振り直してあり、前の番号と同じとは限らない（`CFG-26` は `CFG_REQ19`。決定 LANG_ADR412）。「なくなった」は、前の形のうちに欠番にした ID で、今のコードを持たない。

| 前の ID | 今 |
|---|---|
| NS-1 | `NS_REQ1` |
| NS-2 | `NS_REQ2` |
| NS-3 | `NS_REQ3` |
| NS-4 | なくなった。「`classify` は、宣言した名前空間の中でだけ使える」。分類の置き場を自由にしたとき（決定 LANG_ADR399） |
| NS-5 | `NS_REQ4` |
| NS-6 | `NS_REQ5` |
| NAME-1 | `NAME_REQ1` |
| DOC-1 | `DOC_REQ1` |
| DOC-2 | `DOC_REQ2` |
| UNION-1 | `UNION_REQ1` |
| UNION-2 | `UNION_REQ2` |
| STATE-1 | `STATE_REQ1` |
| STATE-2 | `STATE_REQ2` |
| STATE-3 | `STATE_REQ3` |
| STATE-4 | `STATE_REQ4` |
| STATE-5 | `STATE_REQ5` |
| STATE-6 | `STATE_REQ6` |
| STATE-7 | `STATE_REQ7` |
| STATE-8 | `STATE_REQ8` |
| STATE-9 | なくなった。「配線が、矢印の前にケースを並べた行の遷移を持つ効果を、そのケースにあると分かっていない行で呼んだ」。前のケースを、行の引数の型で言うようにしたとき（決定 LANG_ADR269）。型の検査（今の `TYPE_REQ4`、`MATCH_REQ4`）が断る |
| EFF-1 | `EFF_REQ1` |
| EFF-2 | なくなった。「配線の op に書いた `effects` が、計算した効果と食い違う」。節を、その関数が足すものにしたとき（決定 LANG_ADR272） |
| EFF-3 | なくなった。「葉の op が自分で書いた `effects` が二つ以上」。葉の op が `reads` / `effects` の節を書けなくなったとき（今の `STATE_REQ5`） |
| EFF-4 | `EFF_REQ2` |
| READS-1 | `READS_REQ1` |
| READS-2 | なくなった。「配線の op に書いた `reads` が、計算した読む状態と食い違う」。節を、その関数が足すものにしたとき（決定 LANG_ADR272） |
| READS-3 | `READS_REQ2` |
| THROWS-1 | なくなった。「`throws` の節を書いた配線の op が、本体から出る例外を、その節に書いていない」。節を、その関数が足すものにしたとき（決定 LANG_ADR272） |
| THROWS-2 | なくなった。「配線の op は、`throws` の節に、多めに書いた例外を、許す」（診断なし）。節を、その関数が足すものにしたとき（決定 LANG_ADR272）に、同じ ID のまま意味を広げていたので、欠番にして、広げた意味に THROWS-4（今の `THROWS_REQ2`）を振った（決定 LANG_ADR293） |
| THROWS-3 | `THROWS_REQ1` |
| THROWS-4 | `THROWS_REQ2` |
| REL-1 | `REL_REQ1` |
| REL-2 | `REL_REQ2` |
| REL-3 | なくなった。`prevents` / `keeps` の目的語に、効果の名前を個別に書いたら warning。目的語を `effects` だけにしたとき（決定 LANG_ADR394） |
| REL-4 | `REL_REQ3` |
| REL-5 | `REL_REQ4` |
| REL-6 | なくなった。`prevents` / `keeps` の目的語に書いた効果の名前が、その op の効果にない。目的語を `effects` だけにしたとき（決定 LANG_ADR394） |
| DEC-1 | `DEC_REQ1` |
| DEC-2 | `DEC_REQ2` |
| DEC-3 | `DEC_REQ3` |
| DEC-4 | `DEC_REQ4` |
| DEC-5 | `DEC_REQ5` |
| DEC-6 | `DEC_REQ6` |
| DEC-7 | `DEC_REQ7` |
| DEC-8 | `DEC_REQ8` |
| DEC-9 | `DEC_REQ9` |
| DEC-10 | `DEC_REQ10` |
| DEC-11 | `DEC_REQ11` |
| DEC-12 | `DEC_REQ12` |
| DEC-13 | `DEC_REQ13` |
| DEC-14 | なくなった。「`external` なデコレータが `throws` を持たない」（warning）。`@external` をなくしたとき（決定 LANG_ADR277） |
| DEC-15 | なくなった。「`@external` がデコレータの宣言以外に付いている」。`@external` をなくしたとき（決定 LANG_ADR277） |
| DEC-16 | `DEC_REQ14` |
| DEC-17 | なくなった。「`reads` か `effects` の節を持つデコレータが、配線の op に付いている」。運ぶ節を持つデコレータを、配線の op にも付けられるようにしたとき（決定 LANG_ADR188） |
| DEC-18 | なくなった。「デコレータの宣言の、分類のケースで、名前と `of never` の両方を書いたのに、その名前の分類が、対象のない分類でない」。両方を書く形をなくしたとき（決定 LANG_ADR251） |
| DEC-19 | `DEC_REQ15` |
| DEC-20 | `DEC_REQ16` |
| DEC-21 | `DEC_REQ17` |
| DEC-22 | `DEC_REQ18` |
| DEC-23 | `DEC_REQ19` |
| DEC-24 | `DEC_REQ20` |
| DEC-25 | `DEC_REQ21` |
| DEC-26 | `DEC_REQ22` |
| DEC-27 | `DEC_REQ23` |
| DEC-28 | `DEC_REQ24` |
| DEC-29 | `DEC_REQ25` |
| WIRE-1 | `WIRE_REQ1` |
| WIRE-2 | `WIRE_REQ2` |
| WIRE-3 | `WIRE_REQ3` |
| WIRE-4 | `WIRE_REQ4` |
| WIRE-5 | `WIRE_REQ5` |
| WIRE-6 | `WIRE_REQ6` |
| WIRE-7 | `WIRE_REQ7` |
| WIRE-8 | `WIRE_REQ8` |
| WIRE-9 | `WIRE_REQ9` |
| WIRE-10 | `WIRE_REQ10` |
| WIRE-11 | `WIRE_REQ11` |
| WIRE-12 | `WIRE_REQ12` |
| WIRE-13 | `WIRE_REQ13` |
| WIRE-14 | `WIRE_REQ14` |
| WIRE-15 | `WIRE_REQ15` |
| WIRE-16 | `WIRE_REQ16` |
| DISJ-1 | `DISJ_REQ1` |
| DISJ-2 | `DISJ_REQ2` |
| DISJ-3 | `DISJ_REQ3` |
| CLS-1 | `CLS_REQ1` |
| CLS-2 | `CLS_REQ2` |
| CLS-3 | `CLS_REQ3` |
| CLS-4 | `CLS_REQ4` |
| CLS-5 | `CLS_REQ5` |
| CLS-6 | `CLS_REQ6` |
| CLS-7 | `CLS_REQ7` |
| CLS-8 | `CLS_REQ8` |
| CLS-9 | `CLS_REQ9` |
| CLS-10 | `CLS_REQ10` |
| CLS-11 | `CLS_REQ11` |
| MATCH-1 | `MATCH_REQ1` |
| MATCH-2 | `MATCH_REQ2` |
| MATCH-3 | `MATCH_REQ3` |
| MATCH-4 | `MATCH_REQ4` |
| MATCH-5 | `MATCH_REQ5` |
| MATCH-6 | `MATCH_REQ6` |
| MATCH-7 | `MATCH_REQ7` |
| MATCH-8 | なくなった。「アームの本体の `throw E` の `E` が、値を運ぶ例外」。`throw` が例外の引数に値を渡せるようになったとき |
| MATCH-9 | `MATCH_REQ8` |
| MATCH-10 | `MATCH_REQ9` |
| BIND-1 | `BIND_REQ1` |
| BIND-2 | `BIND_REQ2` |
| BIND-3 | `BIND_REQ3` |
| BIND-4 | `BIND_REQ4` |
| BIND-5 | `BIND_REQ5` |
| BIND-6 | `BIND_REQ6` |
| RES-1 | `RES_REQ1` |
| RES-2 | `RES_REQ2` |
| RES-3 | `RES_REQ3` |
| RES-4 | `RES_REQ4` |
| RES-5 | `RES_REQ5` |
| RES-6 | `RES_REQ6` |
| RES-7 | `RES_REQ7` |
| RES-8 | `RES_REQ8` |
| TYPE-1 | `TYPE_REQ1` |
| TYPE-2 | `TYPE_REQ2` |
| TYPE-3 | `TYPE_REQ3` |
| TYPE-4 | `TYPE_REQ4` |
| TYPE-5 | `TYPE_REQ5` |
| TYPE-6 | `TYPE_REQ6` |
| TYPE-7 | `TYPE_REQ7` |
| TYPE-8 | `TYPE_REQ8` |
| TYPE-9 | `TYPE_REQ9` |
| TYPE-10 | `TYPE_REQ10` |
| TYPE-11 | `TYPE_REQ11` |
| TYPE-12 | `TYPE_REQ12` |
| TYPE-13 | なくなった。「既定値のリテラルが、フィールドの型に渡せない」。フィールドの既定値を言語からなくしたとき（決定 LANG_ADR405） |
| TYPE-14 | `TYPE_REQ13` |
| TYPE-15 | `TYPE_REQ14` |
| TYPE-16 | `TYPE_REQ15` |
| TYPE-17 | `TYPE_REQ16` |
| TYPE-18 | `TYPE_REQ17` |
| TYPE-19 | `TYPE_REQ18` |
| TYPE-20 | `TYPE_REQ19` |
| TYPE-21 | `TYPE_REQ20` |
| LIT-1 | `LIT_REQ1` |
| CFG-1 | なくなった。名前空間ごとの設定のテーブルの規則。設定を、名前空間ごとのテーブルから、出力の単位の一覧に変えたとき（決定 MAIN_ADR307） |
| CFG-2 | なくなった。設定に使えない名前の規則。設定を、名前空間ごとのテーブルから、出力の単位の一覧に変えたとき（決定 MAIN_ADR307） |
| CFG-3 | なくなった。名前空間の設定の継承の規則。設定を、名前空間ごとのテーブルから、出力の単位の一覧に変えたとき（決定 MAIN_ADR307） |
| CFG-4 | なくなった。名前空間の `language` とプラグインの照合の規則。設定を、名前空間ごとのテーブルから、出力の単位の一覧に変えたとき（決定 MAIN_ADR307） |
| CFG-5 | `CFG_REQ1` |
| CFG-6 | `CFG_REQ2` |
| CFG-7 | `CFG_REQ3` |
| CFG-8 | なくなった。「単位の `namespace` が語彙の名前空間である、または `state` も `op` も持たない」。型を基底ごとに一度だけ出力する形にしたとき（決定 MAIN_ADR32、MAIN_ADR35） |
| CFG-9 | なくなった。`plugins` の名前の探索の規則。設定を、名前空間ごとのテーブルから、出力の単位の一覧に変えたとき（決定 MAIN_ADR307） |
| CFG-10 | `CFG_REQ4` |
| CFG-11 | なくなった。「単位の言語が `ts` だが、TS の既定の出力がない」。出力をトランスパイラに任せたとき（決定 MAIN_ADR33） |
| CFG-12 | `CFG_REQ5` |
| CFG-13 | `CFG_REQ6` |
| CFG-14 | `CFG_REQ7` |
| CFG-15 | `CFG_REQ8` |
| CFG-16 | `CFG_REQ9` |
| CFG-17 | `CFG_REQ10` |
| CFG-18 | `CFG_REQ11` |
| CFG-19 | `CFG_REQ12` |
| CFG-20 | `CFG_REQ13` |
| CFG-21 | `CFG_REQ14` |
| CFG-22 | `CFG_REQ15` |
| CFG-23 | `CFG_REQ16` |
| CFG-24 | `CFG_REQ17` |
| CFG-25 | `CFG_REQ18` |
| CFG-26 | `CFG_REQ19` |
| CFG-27 | `CFG_REQ20` |
| CFG-28 | `CFG_REQ21` |
| SYN-1 | `SYN_REQ1` |
| SYN-2 | `SYN_REQ2` |
| PAGE-1 | `PAGE_REQ1` |
| PAGE-2 | `PAGE_REQ2` |
| MAN-1 | なくなった。「マニフェストの `[emit]` の `entry` も `decorate` も空」。`[emit]` を `[[transpiler]]` に替えたとき（決定 LANG_ADR11） |
| MAN-2 | `MAN_REQ1` |
| MAN-3 | `MAN_REQ2` |
| MAN-4 | `MAN_REQ3` |
| MAN-5 | `MAN_REQ4` |
| MAN-6 | `MAN_REQ5` |
| MAN-7 | `MAN_REQ6` |
| PLG-1 | `PLG_REQ1` |
| PLG-2 | `PLG_REQ2` |
| PLG-3 | なくなった。「`emit` の応答の `select` が、選べない宣言を指している」。`select` をなくしたとき（決定 LANG_ADR17） |
| PLG-4 | `PLG_REQ3` |
| TESTS-1 | `TESTS_REQ1` |
| TESTS-2 | `TESTS_REQ2` |
| TESTS-3 | `TESTS_REQ3` |
| LSP-1 | `LSP_REQ1` |
| LSP-2 | `LSP_REQ2` |
| GOEMIT-1 | なくなった。本体に組み込んだ Go の出力の規則で、出力を基底のプラグインに移したとき。行き先は `plugins/go/docs/plugin-go.md`「前の ID」 |
| GOEMIT-2 | なくなった。本体に組み込んだ Go の出力の規則で、出力を基底のプラグインに移したとき。行き先は `plugins/go/docs/plugin-go.md`「前の ID」 |
| GOEMIT-3 | なくなった。本体に組み込んだ Go の出力の規則で、出力を基底のプラグインに移したとき。行き先は `plugins/go/docs/plugin-go.md`「前の ID」 |
| GOEMIT-4 | なくなった。本体に組み込んだ Go の出力の規則で、出力を基底のプラグインに移したとき。行き先は `plugins/go/docs/plugin-go.md`「前の ID」 |
| GOEMIT-5 | なくなった。本体に組み込んだ Go の出力の規則で、出力を基底のプラグインに移したとき。行き先は `plugins/go/docs/plugin-go.md`「前の ID」 |
| GOEMIT-6 | なくなった。本体に組み込んだ Go の出力の規則で、出力を基底のプラグインに移したとき。行き先は `plugins/go/docs/plugin-go.md`「前の ID」 |
| GOEMIT-INTERNAL | なくなった。本体に組み込んだ Go の出力の規則で、出力を基底のプラグインに移したとき。行き先は `plugins/go/docs/plugin-go.md`「前の ID」 |
| SYNTAX | `SYN_REQ3` |
| IO | `IO_REQ1` |
| PLUGIN | `PLG_REQ4` |
## 位置

`Span` はバイトのオフセットで持ち、表示するときに `source.FileSet.Position`（`main/docs/packages.md`「`main/internal/source`」）で 1 始まりの行と、Unicode のコードポイントで数えた 1 始まりの列にする（`plugins/language/docs/ir.md` の `Pos` と同じ）。`End` は含まない。テキスト表示は `Start` だけを使う。

## 表示

### text（既定）

```
examples/orders.hozo:42:5: error[DISJ_REQ3]: disjoint で、二つのアームが、同じ状態 store.orders に、効果を持つ: …（同じ行に書くと、順で、結果が変わる。直列に書く）
  examples/orders.hozo:44:5: note: store.orders に書く
hozo.toml: error[CFG_REQ5]: 2 番目の [[emit]]（namespace = "server"）に out がない
2 errors, 0 warnings
```

- 一行目は `ファイル:行:列: 重さ[コード]: メッセージ`。位置がなければ `ファイル: ` か、ファイルもなければ `hozoc: `。
- `Related` は二つのスペースで字下げし、`note:`。
- 最後に件数の行: `<error の数> errors, <warning の数> warnings`。数が 1 のときだけ、単数（`1 error`、`1 warning`）。どちらも、0 でも出す（`0 errors, 0 warnings`）。
- 色は付けない（段階 4 の後に、標準出力が端末のときだけ付けることを検討する）。

### json

診断一つの形:

```json
{ "severity": "error", "code": "MATCH_REQ2", "message": "...",
  "file": "examples/orders.hozo", "start": { "line": 42, "col": 3 }, "end": { "line": 42, "col": 13 },
  "related": [ { "file": "...", "start": { "line": 44, "col": 16 }, "end": { "line": 44, "col": 23 }, "message": "..." } ],
  "data": { "missing": ["Registered"], "extra": [] } }
```

位置のないものは `start` / `end` を省く。`file` もなければ `file` も省く。

診断の並びを入れる外側は、終わり方で違う（`hozoc build --no-emit` の場合。包み方の持ち主は `plugins/cli/spec/cli.hozo` の `cli.contracts.Run.Outcome` の既定の表示（Go の書き方は `plugins/go-cli/spec/go-cli.hozo` の `Requirement.GOCLI_REQ4` の JSONPresenter）、中身の型の持ち主は `main/spec/cli.hozo` の `CheckResult` と、例外 `CheckFailed`、`ConfigInvalid`、`LanguageMismatch`）:

| 終わり方（「終了コード」） | 出す先 | 形 |
|---|---|---|
| error の診断がない（0） | 標準出力 | `{ "warnings": [診断, …] }` |
| error の診断がある（1、2） | 標準エラー | `{ "error": "hozo.compiler.CheckFailed", "value": { "diagnostics": [診断, …], "errors": 2, "warnings": 1 } }`。`error` は、例外の名前。`diagnostics` は、warning も含む |

## 順序

ファイルの順（`plugins/language/docs/ir.md`「原則」。ファイルのない診断はすべての先頭）、同じファイルでは位置のないものが先、次に `Start` の順、`Code` の辞書順、`Message` の辞書順。ここまでが同じ診断は、並べる前の順のまま（重さと、範囲の終わりは、順に関わらない）。同じ入力から同じ出力になる。辞書順は、どれも、文字列の、バイトごとの順（`SYN_REQ10` は `SYN_REQ2` より先）。設定のファイル（`hozo.toml`）のように、仕様のファイルでないものは、ユーザーのファイルと同じに、パスの辞書順に入る。

## 終了コード

`main/spec/cli.hozo`（`main/docs/cli.md`）の例外の `@cli.exitCode` と、`cli` の語彙の既定（`plugins/cli/spec/cli.hozo` の `cli.contracts.Run.Outcome`）で決まる。64 と 70 は `sysexits` の慣習（`EX_USAGE`、`EX_SOFTWARE`）。

| コード | 例外 | 中身 |
|---|---|---|
| 0 | — | 成功。warning はあってよい |
| 1 | `CheckFailed` | error の診断が一つ以上で、設定とマニフェストの error（下の 2）がない。トランスパイラと、語彙のプラグインの `errors`（GO_REQ*、GOVALID_REQ*、GOSQL_REQ*、GOHTTP_REQ*、GOCLI_REQ*、HTTP_REQ*、DB_REQ*、VALID_REQ* など。それぞれのプラグインの文書の「診断」）を含む |
| 2 | `ConfigInvalid` / `LanguageMismatch` | 設定とマニフェストの error の診断が一つ以上: エラーコードが `CFG_REQ` で始まるもの（CFG_REQ1 を除く。`main/docs/config.md`「診断」）と、`MAN_REQ` で始まるもの（`plugins/language/docs/plugin-protocol.md`「診断」）。それがすべて CFG_REQ9 なら `LanguageMismatch`、そうでなければ `ConfigInvalid`（`main/spec/cli.hozo` の `check` の手順の 5） |
| 3 | `OutputConflict` | CFG_REQ1 |
| 4 | `TestsNotRun` | 求めるテストのうち、走ったと確かめられないものがある（TESTS_REQ1。`main/spec/cli.hozo` の `confirmTests`） |
| 5 | `CoverageUnusable` | カバレッジを、求めるテストと突き合わせられない（TESTS_REQ2、TESTS_REQ3。同） |
| 64 | `UnknownNamespace`、使い方の誤り | 引数・フラグの解釈の失敗と、`main/spec/cli.hozo` で 64 を付けた例外 |
| 70 | `Crashed` / `MalformedOutput`、宣言にない例外 | プラグインの異常終了（`Crashed`）、プラグインの応答の誤り（`MalformedOutput`: JSON でない、形が違う、PLG_REQ1、PLG_REQ2。診断にはならず、例外のメッセージで示す。`plugins/language/docs/plugin-protocol.md`「起動」「応答の形」「診断」）、`cli.exitCode` のない例外 |

`hozoc build --no-emit` は、error が一つもなければ 0。warning を error に格上げするフラグは持たない（必要になったら足す）。
