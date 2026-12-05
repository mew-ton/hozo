# サンプル

## この文書が決めること

サンプルとは何か、置き方、テストがそれをどう使うか。これらの事実の持ち主はこの文書（`docs/testing.md`「トランスパイラのテスト」がここを指す）。

## サンプルとは

**（Hozo の仕様、完成したコード）の組**を、手で書いたもの。トランスパイラのプロトコルと、生成するコードの形についての問いは、具体的な組がなければ決められない。サンプルはその具体例で、二つの役目を持つ。

- **トランスパイラの仕様**。サンプルの入力に `hozoc build` を掛けた出力が、サンプルの期待する出力とバイト単位で同じにならなければならない（ブラックボックスのテスト。`docs/testing.md`「トランスパイラのテスト」）。トランスパイラより先に書く。
- **今の設計の点検**。理想のコードを書く途中で、今の設計（基底の形、プロトコル、語彙）が与えてくれなかったものを、サンプルの `README.md`「分かったこと」に残す。

期待するコードは、本当にコンパイルできて動くものにする。動かないコードは、仕様として信用できない。

完成したコードを持たないサンプルも置ける。その形と、二つの役目のうちどちらを持つかは「仕様だけのサンプル」。

生成するコードの規則の持ち主は、トランスパイラごとの設計文書（`plugins/go/spec/go.hozo` など）。サンプルは、その規則を当てはめた実物で、規則を自分では持たない。文書とサンプルが食い違ったら、どちらが正しいかを決めてから、正しくない方を直す。

## 仕様だけのサンプル

**仕様だけのサンプル**は、完成したコードを持たないサンプル: 仕様（`.hozo` と `hozo.toml`）と `README.md` だけを置き、期待する出力を持たないことを、`sample.json` の `"specOnly": true` で申告する。役目は「今の設計の点検」だけで、トランスパイラの仕様にはならない: 言語と語彙で、設計をどこまで書けるかを、本物の大きさの仕様で確かめ、書けなかったものを `README.md` に残す。`order-app` の出力がコンパイルできることを確かめ続けるテストは、ない（未決: #359）。

- 出力の単位（`[[emit]]`）を、`hozo.toml` に置かない。Go のモジュール（`go.mod`）にもしない。どちらかがあれば、`TestSamples` は、そのサンプルを失敗にする: 確かめられない出力か、走らせないコードを持つサンプルを、`check` だけで通さないため。
- `hozo.toml` は、今の hozoc が読める書き方で書く（読めなければ失敗）。まだないトランスパイラを待つ理由がないので、「飛ばす条件」の、設定を読めないときの扱いは当たらない。
- 語彙は、標準の語彙と、サンプルの中の `.hozo` に宣言したものを使う。サンプルの中のプラグインの語彙は、単位がないので読まれない（`main/docs/vocab.md`「読み込み」）。
- テストが確かめるのは `check` だけ（「テスト」）。

## 置き方

```
tests/samples/<名前>/
  README.md      ファイルごとの出どころ、「分かったこと」
  hozo.toml      本物の設定。単位の transpilers には、まだないトランスパイラの名前を書いてもよい
  *.hozo         仕様
  sample.json    トランスパイラごとの、出すファイル（下）。仕様だけのサンプルは、その申告だけ
  go.mod, go.sum サンプル自身の Go のモジュール（基底が go の単位があるとき）
  Cargo.toml, Cargo.lock
                 サンプル自身の Rust のクレート（基底が rust の単位があるとき。下の「Rust のクレート」）
  gen/<言語>/    期待する出力。単位の out は、どれも、この下（gen/go/server、gen/rust/server）。<言語> は、単位の基底の名前。
                 各トランスパイラのファイルと、出力先ごとの記録 .hozoc-outputs.json
  gen/rust/lib.rs
                 Rust のクレートのルートのファイル（人が書く。下の「Rust のクレート」）
  <plugin_dirs>/ サンプルの中のプラグイン（あれば）。hozo.toml の plugin_dirs に書いたディレクトリの下に、プラグインごとに
                 マニフェスト、語彙、実装（下の「サンプルの中のプラグイン」）
  それ以外       人が書くコード（葉の op の本体、準備、main、テスト）
```

- 期待する出力は、`hozo.toml` の単位の `out` のディレクトリそのものに置く。`hozoc build` が書き出す場所と同じで、置いたままコンパイルできる。
- **単位の `out` は、どれも、`gen/<その単位の基底の名前>/` の下**（`gen/go/store`、`gen/rust/store`。決定 REPO_ADR159）。一つのサンプルの、同じ仕様から、二つ以上の言語の出力を、並べて置ける: 一つの名前空間を、言語ごとに、別の単位が出す。どの言語の単位を置くかは、サンプルが決める。言語が一つだけのサンプルも、同じ置き方。人が書くコードと、言語のパッケージの定義（`go.mod`、`Cargo.toml`）は、`gen/` の外。例外は、`sample.json` の `handwritten` に書くファイルだけ（「sample.json」）。
- 期待する出力のファイルは、どれも、どれかのトランスパイラのもの（hozoc 本体はコードを出力しない。`plugins/language/docs/plugin-protocol.md`「この文書が決めること」）。どのトランスパイラのものかは `sample.json` が決める。どれも人が書き、`hozoc build` の出力で書き直さない。
- **サンプルの中のプラグイン**: サンプルは、自分のプラグインを持てる（プロジェクトの中のプラグイン。`main/docs/config.md`「継ぎ目」）。サンプルの `hozo.toml` の `plugin_dirs` のディレクトリに、ふつうのプラグインと同じ形で置く（`plugins/language/docs/plugin-protocol.md`「マニフェスト」）。期待する出力と同じく、マニフェストと語彙と、そのトランスパイラの期待する出力を、実装より先に書く。実装は、サンプルのモジュールの中の `main` パッケージ（マニフェストのディレクトリ）で、マニフェストの `wasm` は、それを WASM にビルドした `plugin.wasm`（リポジトリには入れず、テストがビルドする: `docs/testing.md`「プラグインの WASM」）。プラグインの規則（何を出すか）は、サンプルの `README.md` が持つ。プラグインの統合テストも、そのディレクトリに置く（サンプルの `go` が走らせる）。入力は、リポジトリのプラグインと同じく `testdata/<名前>/` の小さなプロジェクトで、`View` は、本体の、テストの補助（`main/hozotest`）が、その場で作る（`docs/testing.md`「プラグインの統合テスト」。その入力は、リポジトリの `plugins/` と、そのプラグインを置いた `plugin_dirs` のディレクトリからプラグインを探す）。
- サンプルは自分の `go.mod` を持つ、このリポジトリの外のモジュール（module は `example.com/...`）にする。リポジトリの `make build` / `make vet` / `make test` はサンプルの Go を見ない（サンプルだけが使う依存を、リポジトリのモジュールに入れないため）。生成したコードが import する `runtime` は、モジュール `github.com/mew-ton/hozo/plugins/go/runtime` を `require` し、`replace` で `../../../plugins/go/runtime` を指す（サンプルの中のプラグインが使うモジュールも、同じ形。`docs/packages.md`「モジュール」）。`gofmt -l .` はモジュールを見ないので、サンプルの Go も整形しておく。
- **Rust のクレート**（決定 REPO_ADR160）: 基底が `rust` の単位（`out` が `gen/rust/` の下）を持つサンプルは、サンプルのルートに、自分の `Cargo.toml` と `Cargo.lock` を持つ、一つの Rust のクレートでもある。なければ、`files` が失敗する（単位がないのに `Cargo.toml` があっても、失敗する）。
  - クレートのルートのファイルは `gen/rust/lib.rs`（`Cargo.toml` の `[lib]` の `path`）で、`hozo.toml` の `[options.rust]` の `source_dir` は `gen/rust`: 出力のパスは、`crate::<out の、gen/rust/ より下>`（`plugins/rust/spec/rust.hozo` の `Requirement.RUST_REQ2` の「モジュールとパス」）。`lib.rs` は、人が書く（`rust` は、出力先より上の `mod` の宣言を、出さない）。中身は、`mod` の宣言だけにし、`sample.json` の `handwritten` に書く。
  - 生成したコードが使うクレート `hozo-runtime` は、`path` で `../../../plugins/rust/runtime` を指す。`Cargo.toml` には、空の `[workspace]` を書く（リポジトリの、ほかのクレートの workspace に、入らない）。
  - 人が書く Rust のコード（状態の単位の実装、テスト）は、`gen/` の外に置き、`Cargo.toml` の `[[test]]` に、ファイルごとに書く（`shop-server` は `app-rust/`）。`cargo fmt` で整形しておく（期待する出力は、`cargo fmt` で変わらない: `plugins/rust/spec/rust.hozo` の `Requirement.RUST_REQ2` の「ファイル」の「整形」）。
  - リポジトリの `make build` / `make vet` / `make test` は、サンプルのクレートを、じかには、見ない（サンプルの Go と同じ）。動かすのは、サブテスト `rust`（「テスト」）。

## sample.json

```json
{
  "transpilers": {
    "go":           { "files": ["gen/go/server/doc.go", "gen/go/server/ops.go"] },
    "go-http":      { "files": ["gen/go/server/http.go"] },
    "go-ratelimit": { "files": ["gen/go/server/ratelimit.go"] }
  },
  "tests": { "skip": "^TestFlows$", "missing": ["go-design: flows.signInAndOrder"] }
}
```

- `transpilers` のキーは、`hozo.toml` の単位に書いたトランスパイラの名前（リポジトリのプラグインのものも、サンプルの中のプラグインのものも）。単位に書いた名前はすべてここに要り、ここに書いた名前はどれかの単位が使っていなければならない。`all` という名前は使えない（サブテスト `transpilers/all` と当たる）。
- `files` は、期待する出力のうち、そのトランスパイラが出すファイル（サンプルのルートからの相対パス）。単位の `out` の下のファイルは、出力先ごとの記録と、`handwritten` のファイルを除いて、どれかのトランスパイラの `files` になければならない。
- `handwritten` は、`gen/` の下に、人が書いて置くファイル（サンプルのルートからの相対パス。`"handwritten": ["gen/go/client/types/ambient.go", "gen/rust/lib.rs"]`）。トランスパイラの出力ではなく、出力のコードがコンパイルされるために、人が足すもの: 単位の `out` の下に置く、基底 `go` の `ambient` の値（`plugins/go/spec/go.hozo` の `Requirement.GO_REQ4` の「exception」。決定 GO_ADR69）と、単位の `out` の外に置く、Rust のクレートのルートのファイル（「置き方」の「Rust のクレート」。決定 REPO_ADR160）。どのトランスパイラの `files` にも書かず、出力先の記録にも載らない。書いたファイルは、どれもなければならない。なければ、書かない（決定 REPO_ADR130）。
- **仕様だけのサンプル**（「仕様だけのサンプル」）の `sample.json` は、`{ "specOnly": true }` だけを書く。`transpilers` は書けない（書けば失敗）。`specOnly` を書かないか `false` のサンプルは、今までどおり `transpilers` が要る。
- `tests` は、サブテスト `tests` の `missing` の入力（「テスト」）: `skip` は、除いて走らせる Go のテストのパターン（`go test -skip` に渡す）。`missing` は、そのとき、走っていないと名指しされるはずのテスト（`<トランスパイラの名前>: <テストの名前>`）で、ちょうど、この集まりが名指しされる。期待する出力に、テストの対応表があるサンプルは、書く（なければ失敗）。対応表がないサンプルは、書けない。
- ほかのキーはない（書けば、読むところで失敗する）。選ぶ宣言を代役に伝える `select` と、保留にするサブテストを書く `pending` は、なくした（`docs/testing.md`「サンプル」）。まだ通せないサブテストは、サンプルが申告するのではなく、テストが、足りないものを自分で調べて飛ばす（下の「飛ばす条件」）。

この節の細部は、決定 REPO_ADR90 が決めた。

## テスト

`tests/samples_test.go` の `TestSamples` が、`tests/samples/*/sample.json` のあるディレクトリをサンプルとして見つけ（足せば自動で入る）、サンプルごとに次を確かめる。

| サブテスト | 確かめること |
|---|---|
| `check` | サンプルの仕様と設定が、本物の `hozo.toml` と、サンプルの中のプラグインと、リポジトリの `plugins/` のプラグインで、`hozoc build --no-emit` を error なしで通る |
| `files` | hozoc を動かさずに確かめられること: 単位の `out` が、どれも、`gen/<その単位のトランスパイラの名前の一つ>/` の下にあり（「置き方」。基底かどうかは、プラグインがまだないと分からないので、名前だけを見る）、`out` が `gen/rust/` の下の単位があることと、サンプルのルートに `Cargo.toml` があることが、同じで（「置き方」の「Rust のクレート」）、単位に書いたトランスパイラと `sample.json` のトランスパイラが同じ集合で、単位の `out` の下のファイルは、記録を除いてどれも `sample.json` のどれかのトランスパイラの `files` にあり、`files` のファイルはどれもあり、記録 `.hozoc-outputs.json` は、その出力先の下のファイルのパスを辞書順に並べたものと同じ |
| `go` | **サンプルが動く**: サンプルのモジュールで `go vet ./...` と `go test ./...` が通る（期待する出力がコンパイルでき、人が書いたコードと合わせて仕様の通りに動く） |
| `rust` | **サンプルの Rust の出力が動く**: サンプルのクレートで、warning を誤りにして（`RUSTFLAGS=-D warnings`）、`cargo test --locked` が通る（Rust の期待する出力がコンパイルでき、人が書いたコードと合わせて仕様の通りに動く）。サンプルのルートに `Cargo.toml` がなければ、作らない（決定 REPO_ADR160） |
| `transpilers/<名前>` | **トランスパイラごとのブラックボックスのテスト**: `hozoc build` の出力のうち、`sample.json` のそのトランスパイラの `files` が、期待する出力とバイト単位で同じ（足りないファイル、内容の違いを、ファイルごとに示す）。サンプルの中のプラグインのトランスパイラも、同じに一つ持つ |
| `transpilers/all` | `hozoc build` の出力の全体が、期待する出力と同じ: どのトランスパイラの `files` にもないファイルが書かれていない。期待する出力のファイルが、すべて書かれている。記録が同じ |
| `tests` | **求めるテストが、走ったと分かる**（`main/spec/cli.hozo` の `confirmTests`）: サンプルのモジュールで、カバレッジを取りながらテストを走らせ（`go test -coverprofile=<一時ファイル> -coverpkg=./... ./...`）、サンプルのディレクトリで `hozoc tests --coverage <一時ファイル>` が、終了コード 0 で、期待する出力の対応表（`hozo-tests.<トランスパイラの名前>.json`）のテストを、すべて、走ったと言う（`all`）。`sample.json` の `tests.skip` の、Go のテストを除いて走らせる（`go test -skip <パターン>`。口を渡す一行を、書かなかったのと、同じカバレッジになる）と、`tests.missing` のテストが、どれも、走っていないと名指しされ、終了コードが 4（`missing`）。期待する出力に対応表が一つもないサンプルには、作らない |

- **仕様だけのサンプル**（「仕様だけのサンプル」）には、`check` だけを作る。`files`、`go`、`transpilers/*` は、飛ばすのではなく、作らない: 期待する出力がないことは、足りないものではなく、サンプルの申告。申告と食い違うもの（`transpilers`、出力の単位、`go.mod`）があれば、サンプルごと失敗する。
- `check` と `transpilers/*` は、サンプルの入力（`hozo.toml`、`.hozo`、`go.mod`、`go.sum` と、`plugin_dirs` の下のすべて）を一時ディレクトリに写して走らせる。期待する出力（単位の `out` の下）と、人が書いたコードは写さない。リポジトリのプラグインは、`plugins/` を `HOZO_PLUGIN_PATH` として hozoc に渡す（`plugins/language/docs/plugin-protocol.md`「探索」の 2）。サンプルの中のプラグインは、写した `hozo.toml` の `plugin_dirs` から見つかる（同 1）。`hozoc build` は一度だけ走らせ、出力を `transpilers/*` が分けて比べる。
- 期待する出力は仕様なので、`-update` では書き直さない。
- `go` は、サンプルの `go.sum` の通りの依存をモジュールキャッシュから使う（`GOFLAGS=-mod=readonly`、`GOTOOLCHAIN=local`、`GOWORK=off`）。キャッシュにあればネットワークは要らない。なければ `go` が `GOPROXY` から取りに行き、取れなければ（オフラインなど）失敗する。先に取っておくには、サンプルのディレクトリで `GOTOOLCHAIN=local go mod download`。
- サンプルだけを手で確かめるには、サンプルのディレクトリで `GOTOOLCHAIN=local go vet ./... && GOTOOLCHAIN=local go test ./...`。
- `rust` は、`Cargo.lock` の通りの依存を使う（`--locked`）。cargo のキャッシュにあればネットワークは要らない。なければ cargo が取りに行き、取れなければ失敗する。ビルドしたものは、サンプルのディレクトリに置かない（`CARGO_TARGET_DIR` を、OS の一時ディレクトリの下の `hozo-samples-target/<サンプルの名前>` にする。二度目から、依存をビルドし直さない）。`cargo` がなければ、失敗する。手で確かめるには、サンプルのディレクトリで `RUSTFLAGS="-D warnings" cargo test --locked`（`target/` が、サンプルのディレクトリにできる。リポジトリには、入れない）。

この節の細部は、決定 REPO_ADR90、REPO_ADR160 が決めた。

### 飛ばす条件

テストは、最後の形で書いてある。サンプルは、まだないトランスパイラと、今の hozoc がまだ読めない書き方（設定、マニフェスト、言語）で書かれていてよく、その間は、通せないサブテストを、**足りないものを名指しして**飛ばす。足りないものがそろえば、テストもサンプルも変えずに走る。足りないものは、テストがサンプルごとに調べる。

| 足りないもの | 調べ方 |
|---|---|
| 設計文書の版が、今の hozoc の版より先にある（言語か IR を変える決定を、文書とサンプルに先に入れた。サンプルは、文書の版の言語と出力で書く） | `plugins/language/docs/ir.md`「版」の「今の版」と、今の hozoc の版（`main/internal/plugin` の `Protocol`）が違う。理由には、二つの版を書く |
| 今の hozoc が、サンプルの `hozo.toml` を読めない | `main/internal/config` で読んで、診断（CFG_REQ3 など）が返る。理由には、その診断を書く |
| 今の hozoc が、サンプルの中のプラグインのマニフェストを読めない | `main/internal/plugin` で読んで、診断（MAN_REQ3、MAN_REQ1）が返る |
| トランスパイラがまだない | `sample.json` の名前のトランスパイラを、サンプルの `plugin_dirs` と、リポジトリの `plugins/` の、今の hozoc が読めるどのマニフェストも提供していない |
| プラグインの実装がまだない | マニフェストはあるが、マニフェストのディレクトリに、テストでない Go のファイルも、マニフェストの `wasm` のファイルもない（マニフェストと語彙だけを先に書いた、サンプルの中のプラグイン） |

文書の版が先にある間は、ほかの足りないものによらず、hozoc を走らせるサブテスト（`check` と `transpilers/*` と `tests`）を、どれも飛ばす。`check` を言語の検査に落とすこともしない: 仕様そのものが、今の hozoc の読めない書き方でよい。`files` と `go` と `rust` は、hozoc を使わないので、走る。下の表は、版がそろっているときのもの。

| サブテスト | 足りないものがあるとき |
|---|---|
| `go`、`rust` | **飛ばさない**（hozoc を使わない）。動くと確かめていないサンプルを、仕様として通さない |
| `files` | `hozo.toml` を読めないときだけ、飛ばす（単位の `out` と `transpilers` が分からない）。トランスパイラがないだけなら、走る |
| `check` | トランスパイラか、プラグインの実装がないだけなら、それを**代役**（下）に置き換えて、本物の `hozo.toml` で検査する。設定かマニフェストを読めないとき、代役を置けないときは、**言語の検査だけに落として通す**: すべての `.hozo`（サンプルの中のプラグインの語彙を含む）だけを写し、設定なしで `hozoc build --no-emit` を通す（設定がなければ、hozoc は設定の検査をしない。`main/docs/config.md`「置き場と探し方」）。落としたことと、足りないものは、ログに書く |
| `transpilers/<名前>` | そのトランスパイラが足りなければ、飛ばす。ほかのトランスパイラが足りないだけなら、それらを代役に置き換えて走る（基底 `go` ができれば、相乗りがそろう前から `transpilers/go` が通る）。設定かマニフェストを読めないとき、代役を置けないときは、どれも飛ばす |
| `transpilers/all` | **トランスパイラがそろった単位の出力先だけを比べる**: まだないトランスパイラを持つ単位の `out` の下は、比べず、その `out` を、ログに書く（その出力先の出力は、そろわないと同じにならない）。そろった単位が一つもなければ、飛ばす。設定かマニフェストを読めないとき、代役を置けないときも、飛ばす |
| `tests` | まだないトランスパイラのうち、期待する出力にテストの対応表を持つものか、サンプルの中の、実装のないプラグインのものがあれば、飛ばす（求めるテストは、対応表を持つトランスパイラがそろわないと、同じにならない。サンプルのディレクトリには、代役を置かない）。ほかの、まだないトランスパイラ（対応表を持たず、プラグインそのものがない）は、代役に置き換えて走る |

**代役**は、ファイルを返さないトランスパイラ（にせもののプラグインの WASM。`docs/testing.md`「環境からの独立」）。`hozoc build` は、一つのトランスパイラが起動できなければ何も書き出さないので、まだないトランスパイラを代役に置き換えて、あるトランスパイラの分を確かめられるようにする。置くのは、一時ディレクトリに写したプロジェクトにだけで、サンプルは変えない。

- マニフェストはあるが実装のないプラグイン（サンプルの中のプラグイン）は、写したマニフェストの `wasm` の場所に、代役の WASM を置く。マニフェストは、書き換えない: 語彙と、`requires`、`seams` は本物のまま（基底は、本物と同じ継ぎ目を出す）。
- プラグインそのものがないトランスパイラは、`HOZO_PLUGIN_PATH` に足した一時ディレクトリに、その単位の基底に相乗りするだけのマニフェストを作る（語彙も `seams` も持たない）。本物が語彙を提供するなら、その語彙が解決できず、`check` が落ちるので、そういうサンプルでは代役を置けたことにならない（言語の検査に落ちる）。
- **単位の基底そのものが、まだないとき**は、基底の代役を作る（決定 REPO_ADR161）: 単位の `out` は `gen/<その単位の基底の名前>/` の下にある（「置き方」）ので、その名前のトランスパイラが、プラグインそのものがないものなら、`requires` を持たないマニフェスト（言語は、その名前）を作る。その単位の、ほかの、まだないトランスパイラは、その代役に相乗りする。まだない基底を待つ間も、ほかの単位のトランスパイラは、本物の `hozo.toml` で確かめ続けられる（`shop-server` の、基底 `rust` の単位と、基底 `go` の単位）。
- 単位に、動かせる基底がなく、`out` からも、まだない基底が決まらなければ、代役は置けない。
- 代役を置いて走らせた `hozoc build` が、動かせるトランスパイラの `files` にないファイルを書けば、失敗（代役はファイルを返さない）。

`check` を、落としてでも通すのは、仕様（`.hozo`）が今の言語で読めることを、設定が読めるようになる前から確かめ続けるため。

## 移行の間

この文書と `tests/samples_test.go` は、トランスパイラを作る段階（`docs/requirements.md`「作り直しの段階」の R2）の後の形で書いてある。その段階の実装は済んでいる。

**次の段階（同 R3: デコレータで言う読み書きと、型に依らない出力）は、文書とサンプルを、実装より先に書いた。** その間（設計文書の版が 0.5、hozoc の版が 0.4 だった間）は、`TestSamples` が、`check` と `transpilers/*` を、二つの版を名指しして飛ばしていた（「飛ばす条件」の一行目）。

その段階の実装も済み、hozoc と、すべてのプラグインのマニフェスト（サンプルの中の `go-ratelimit` を含む）が版 0.5 になって、サンプル `shop-server` の `TestSamples` は、テストもサンプルも変えずに、すべてのサブテストが、飛ばしも、代役もなく通った。

**その次の段階（同 R4: 例外、効果、`read` を同じ書き方にし、状態に触れるのを `read` と効果だけにする）も、文書とサンプルを、実装より先に書いた。** サンプル `shop-server` は、文書の版（`plugins/language/docs/ir.md`「版」）の言語で書いてあり、版 0.5 の hozoc は、その仕様を読めなかった（節の `,`、引数を持つ `read` と効果の宣言、それを呼ぶ配線）。実装が入るまでの `TestSamples` は、テストもサンプルも変えずに、次のとおりだった（その間の記録）。

| サブテスト | hozoc の版が、文書の版より前の間 | hozoc の版が、文書の版になった後 |
|---|---|---|
| `files`、`go` | 通る（hozoc を使わない。手で書いた期待する出力が、人が書いたコードと合わせて動く）。ただし `go` のうち、サンプルの中のプラグイン `go-ratelimit` の単体テストは、リポジトリの `ir` と `plugins/go/golang` で `views.json` を読むので、その二つだけが先に新しい版になっている間は、前の版の `views.json` を読めずに落ちる（下の箇条） | 通る |
| `check` | 飛ぶ（「飛ばす条件」の表の一行目。二つの版を名指しする） | 走る。プラグインのマニフェストの `protocol` が前の版のままなら、それを名指しして、言語の検査に落ちるか、代役が置かれる（同じ表の、マニフェストとトランスパイラの行） |
| `transpilers/*`（`go`、`go-valid`、`go-sqlite`、`go-http`、`go-ratelimit`、`all`） | 飛ぶ（同じ） | マニフェストの `protocol` が前の版のトランスパイラの分は、それを名指しして飛ぶ。上げた後は走り、基底 `go`（`read` と効果のメソッド、配線）、`go-sqlite`（宣言から作る中身と、`@db.transaction` の継ぎ目）、`go-http`（`httpThrown`）が文書の形を出すようになるまで、その `transpilers/<名前>` と `transpilers/all` は**落ちる**（飛ばない） |

- サンプルの中のプラグイン `go-ratelimit` の単体テストの入力（`shop-server/plugins/go-ratelimit/testdata/`）は、仕様（`.hozo`）だけを先に直してあり、`views.json` は前の版のままだった（`shop-server/README.md`「R4 で、まだないもの」）。hozoc が R4 の言語を読めるようになってから、`cd main && go test ./tests -run TestPluginViewFixtures -update` で置き直した。その後、`go-ratelimit` の、生成したコードを動かすテスト（`testdata/seams/behavior_test.go`）は、状態の単位の見立てが前の版のメソッドの名前のままで落ちていて、それを、基底 `go` の R4 の形（`read` と効果のメソッド）に直した。

**その段階の実装も、サンプルが使う分は入り**（hozoc と、すべてのプラグインのマニフェストが版 0.6。基底 `go`、`go-valid`、`go-sqlite`、`go-http`、サンプルの中の `go-ratelimit`）、サンプル `shop-server` の `TestSamples` は、すべてのサブテストが、飛ばしも、代役もなく通る。R4 の段階の全体（サンプルの外の条件を含む）が済んだかどうかの持ち主は、`docs/requirements.md`「作り直しの段階」の R4 の行。ここから、サブテストが飛ぶか、代役が置かれるなら、それは後戻り。

**その次の段階（同 R5: 基底は op の中身に立ち入らず、どの関数も `ctx` を取り、`error` を返す）も、文書とサンプルを、実装より先に書いた。** 言語も、文書の版も、変わらないので、飛ばすサブテストはない: 実装が入るまでの間は、`files` と `go`（手で書いた期待する出力と、人が書いたコード）が通り、`transpilers/go` と `transpilers/all` が、`gen/go/server/inner/ops.go`、`gen/go/server/inner/wiring.go`、`gen/go/server/ops.go` の違いで落ちる。実装が入った後は、すべてのサブテストが通る（`shop-server/README.md`「R5 で変えたこと」）。

**残りのケース（決定 MAIN_ADR46、REPO_ADR20）は、文書とサンプルと実装を、一緒に入れた。** 版は 0.7 になり（`CaseTyping.by` に `else`）、hozoc と、すべてのプラグインのマニフェスト（サンプルの中の `go-ratelimit` を含む）を、一緒に上げた。サンプル `shop-server` の期待する出力は、生成器より先に手で直し（`shop-server/README.md`「残りのケースで変えたこと」）、`TestSamples` は、すべてのサブテストが、飛ばしも、代役もなく通る。

**分類を閉じる決定（同 MAIN_ADR47〜MAIN_ADR51、LANG_ADR26、GO_ADR24、REPO_ADR21、REPO_ADR22）は、文書と仕様を先に直し、実装を後に入れた。** 版は 0.8 になり（`Classify.hasDefault` などをなくし、`MatchArm` に `else`）、hozoc と、すべてのプラグインのマニフェスト（サンプルの中の `go-ratelimit` を含む）を、一緒に上げた。サンプル `shop-server` は、仕様も、期待する出力も、変わらない（`shop-server/README.md`「分類を閉じたときに変えたこと」）。サンプル `order-app` は、仕様を直した（`order-app/README.md` の F44〜F49）。`TestSamples` は、すべてのサブテストが、飛ばしも、代役もなく通る。

**行の遷移（同 MAIN_ADR52〜MAIN_ADR56、LANG_ADR27、GO_ADR25、GOSQL_ADR12、REPO_ADR23、MAIN_ADR57、REPO_ADR24）は、文書と、仕様だけのサンプル `order-app` を先に直し、実装を後に入れた。** 版は 0.9 になり（`Effect.row`、`Classify.absent`、`CaseTyping.by` の `none`）、hozoc と、すべてのプラグインのマニフェスト（サンプルの中の `go-ratelimit` を含む）を、一緒に上げた。サンプル `order-app` は、実装が入るまでの間、`check` が落ちた（行の遷移の `as` と、ケースの `as none` が SYN_REQ3。そこから、効果が見つからない RES_REQ1 と、ケースが合わない MATCH_REQ2 が続いて、60 の error）。実装が入った後は、`0 errors, 0 warnings`。サンプル `shop-server` は、仕様も、期待する出力も、変わらない（`shop-server/README.md`「行の遷移で変えたこと」）。

**R6 の、言語の部分（同、旧 D294〜旧 D344（今の番号は spec/decisions/renumbered.md）。`docs/requirements.md`「R6 の、言語の部分」）も、文書とサンプルを、実装より先に書いた。** 文書の版は 0.10（配線の `val`、`=`、`collect`、`disjoint`、`for`。対象のない分類。分類のケースのデコレータ）。サンプル `shop-server` は、仕様を新しい書き方にし、新しい文を使う op を二つ足して、期待する出力を、手で書いた（`shop-server/README.md`「R6 で変えたこと」）。仕様だけのサンプル `order-app` も、新しい書き方にした（`order-app/README.md`）。実装は、その後に入った: hozoc の版は、文書の版（`plugins/language/docs/ir.md`「版」の「今の版」）と同じで、飛ぶサブテストは、ない。

## サンプルの一覧

| サンプル | 中身 |
|---|---|
| [`order-app`](order-app/README.md) | **仕様だけのサンプル。** 注文を受けて、作って、そろえて、送る店のアプリ（サーバーの概念、HTTP の入口、外部の仕組み、客の画面、担当者の画面）を、27 の名前空間で書いたもの。三つの種類の商品（ダウンロード、受注製作、在庫）が一つの注文に混ざり、箱と送料が、品目がそろうまで決まらない。「仕様は、どこまで書くか」の事例と、言語と語彙で書けなかったものを、`README.md` に持つ |
| [`shop-server`](shop-server/README.md) | 共有の型 `type` と保存 `store` は、基底 `rust`（`plugins/rust/spec/rust.hozo`）も、Rust に出力する（`gen/rust/`。相乗りは、ない）。共有の型 `type`、保存 `store`、サーバー `server`、外部の配送 `mailer` の四つの名前空間を、基底 `go`（`plugins/go/spec/go.hozo`）と、それに相乗りする `go-valid`（`plugins/go-valid/spec/go-valid.hozo`）、`go-sqlite`（`plugins/go-sqlite/spec/go-sqlite.hozo`。`database/sql` の上の表と、`db` の語彙のデコレータを付けた `store` の `read` と効果の中身と、二つの効果を呼ぶ op を一つのトランザクションにする継ぎ目）、`go-http`（`plugins/go-http/spec/go-http.hozo`。`net/http` のハンドラ）が Go に出力する。同じ `server` を、SQLite の上とメモリの上に組み立てる。サンプルの中のプラグイン `go-ratelimit` が、語彙 `rate` と、デコレータ `@rate.limited` の継ぎ目（`plugins/go/spec/go.hozo` の `Requirement.GO_REQ10`）の中身を出す |

## P の番号との対応

サンプルを書きながら決めたこと P1〜P39 は、すべて文書に入れた。この節は、番号から移した先の決定（持ち主ごとの `spec/decisions/` のケース）を引くためのもの（サンプルとその `README.md` は、P の番号で引いている）。`docs/decisions.md` から移した（決定 REPO_ADR71）。きっかけは、サンプル `shop-server` の「分かったこと」25（人が書く葉の op が、保存先のトランスパイラの API に縛られる）。決定を当てはめた形は、サンプル `tests/samples/shop-server/`（仕様と、手で書いた期待する出力）。

文書に入れた分のうち、言語についての決定（MAIN_ADR308〜MAIN_ADR316、MAIN_ADR28、REPO_ADR8、MAIN_ADR29）は実装も済んでいる。プラグイン、設定、生成するコードの形についての決定（旧 D67〜旧 D88（今の番号は spec/decisions/renumbered.md））は、文書だけが先にあり、実装が追いつくまで、文書とコードの一致を見るテスト（`docs/testing.md`「文書とコードの一致」）は落ちる。

| P | 移した先 |
|---|---|
| P1、P19、P28 | MAIN_ADR308 |
| P2、P3 | MAIN_ADR309 |
| P4 | MAIN_ADR310 |
| P5、P23 | REPO_ADR8（書き方の指針） |
| P6 | MAIN_ADR311 |
| P7、P8 | MAIN_ADR32（P8 の「op は選ばれたものだけ」は、P11 が置き換えた: GO_ADR10） |
| P9 | MAIN_ADR33 |
| P10、P11 | GO_ADR10（GO_ADR68 を置き換えた） |
| P12 | MAIN_ADR312（基底が中身を出すことは GO_ADR10） |
| P13、P14 | MAIN_ADR313 |
| P15 | GOVALID_ADR1 |
| P16 | MAIN_ADR34 |
| P17、P18 | MAIN_ADR33 |
| P20、P21、P22 | MAIN_ADR314（P21 の「業務の名前を付けた分類が望ましい」は REPO_ADR8） |
| P24、P25、P26、P27 | MAIN_ADR315（基底が写す op の中身を出さないことは GO_ADR10） |
| P29 | GO_ADR11 |
| P30 | MAIN_ADR28（Go の関数の形は GO_ADR11。外部の入出力をする op の書き方は REPO_ADR8） |
| P31、P32 | GO_ADR12（P32 の「純粋で `throws` のない op は `error` を返さない」は GO_ADR11） |
| P33 | MAIN_ADR316（基底の `Ops` の形は GO_ADR13） |
| P34 | GO_ADR14 |
| P35 | GO_ADR13 |
| P36 | REPO_ADR11（テストが先であることは REPO_ADR7） |
| P37 | LANG_ADR18（GO_ADR15 を置き換えた。途中の案「基底が op の先頭か終端で人の書いた処理を呼ぶ」「生成で担保するかテストで担保するかを選ぶ」は採らなかった） |
| P38 | LANG_ADR19（Go での形は GO_ADR17） |
| P39 | REPO_ADR10 |

P8 と P18 は「仮の決定」として決めたもので、MAIN_ADR32 と MAIN_ADR33 に入れた後も、使ってみて見直す対象。
