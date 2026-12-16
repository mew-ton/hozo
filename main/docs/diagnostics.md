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
