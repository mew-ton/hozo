# 本体 hozoc のパッケージ

## この文書が決めること

本体 hozoc の Go のパッケージ（`main/hozotest` と、`main/internal/` の下）の、責務と、主な API。ディレクトリ、モジュール、依存の向きの持ち主は `docs/packages.md` の、同じ名前の見出し。外へ出すパッケージの形を約束しないこと（決定 LANG_ADR76）は、同「パッケージ」。

## `main/hozotest`（外へ出す）

プラグインの統合テストの補助（決定 REPO_ADR122。使い方は `docs/testing.md`「プラグインの統合テスト」）。小さなプロジェクトを、hozoc と同じに解析して、hozoc がプラグインに渡すのと同じ入力を返す。プラグインは、起動しない。本体が外へ出す、ただ一つのパッケージで、import してよいのは、テストのファイルだけ（`docs/packages.md`「依存の向き」）。

```go
type Options struct {
    PluginDirs   []string // hozo.toml の plugin_dirs のほかに、プラグインを探すディレクトリ（HOZO_PLUGIN_PATH と同じ）
    Vocabularies []string // Spec が足す設定の [hozo].vocabularies
    Sources      []string // Spec が読む、dir の直下のファイルの名前。空なら、直下の .hozo のすべて
}

// dir のプロジェクト（hozo.toml と .hozo）の、View の列。単位の順、その中は名前空間の辞書順
func Views(t testing.TB, dir string, opts Options) []*ir.View
// dir の直下の .hozo（opts.Sources があれば、その名前のファイルだけ）を、単位のないプロジェクトとして読んだ、仕様。dir の hozo.toml は、読まない
func Spec(t testing.TB, dir string, opts Options) *ir.Spec
// 仕様の、名前空間 namespace（と、その下）の例外のうち、デコレータ error の付いたもの: 例外の FQN、表示するエラーコード
// （error が指す要求のケースの名前）、要求の FQN、重さが warning か（plugins/language/docs/requirements.md「誤りは、要求に反した例外」）
func ErrorCodes(spec *ir.Spec, namespace string) []ErrorCode
```

- 仕様が検査を通らなければ、テストを落とす（`View` が一つもないときも）。
- プラグインを探すのは、プロジェクトの `plugin_dirs` と、`PluginDirs` だけ。ホームと、環境変数は、見ない（`docs/testing.md`「環境からの独立」）。
- 形は、約束しない（`docs/packages.md`「パッケージ」の、外へ出すパッケージの決まりと同じ。決定 LANG_ADR76）。

リポジトリのルートの `tests/`（本体と、全部のプラグインを通すテスト。`docs/testing.md`「テストの置き場」）のための、段取りの口も持つ（決定 REPO_ADR123）。どれも、読むだけか、置くだけ。`hozoc` を走らせる口は、置かない（そのテストは、実行ファイルで走らせる）。

```go
// 設定（hozo.toml）を、今の hozoc と同じ読み方で読む。problems が空でなければ、今の hozoc は、まだ読めない
func LoadConfig(path string) (cfg *Config, problems []string)             // Config: PluginDirs、Units（Index、Transpilers、Out）
// マニフェスト（hozo-plugin.toml）を、同じく読む
func LoadManifest(path string) (m *Manifest, problems []string)           // Manifest: Wasm、Transpilers（Name、Language、Base）
// 代役のプラグインの WASM を置く（ファイルも warning も返さない。tests/samples/README.md「飛ばす条件」）
func PlaceStandIn(t testing.TB, path string)
// 本体が決めている名前
const ConfigFile, ManifestFile, OutputsFile, PluginPathEnv, Protocol, StandInWasm
```

## `main/internal/source`

ファイルの集合と位置。

```go
type FileSet struct{ ... }
func (fs *FileSet) Add(path string, content []byte) FileID
type Span struct { File FileID; Start, End Offset }      // バイトのオフセット
func (fs *FileSet) Position(FileID, Offset) Pos          // 1 始まりの行・列（コードポイント）
func (fs *FileSet) Offset(FileID, Pos) Offset            // Position の逆。行の先頭は Add が作った行の表から引く（行数によらず一定の手間）
func (fs *FileSet) Path(FileID) string
func (fs *FileSet) Content(FileID) []byte
func (fs *FileSet) Len() int
```

IR の `Span`（行・列）は `Position` で作る。構文木はバイトのオフセットで持つ。行・列とオフセットの変換はこのパッケージだけが持つ: IR の `Span` やプラグインの `"file:line:col"` を診断の位置に戻すとき（`main/internal/check` の `FileSetLocator`、`main/internal/project` の `Locate`）も `Offset` を使い、自分では数えない。

## `main/internal/diag`

`main/docs/diagnostics.md` の `Diagnostic`、`Severity`、並べ替え（`Sort`）、text と JSON の表示。表示の形の持ち主はこのパッケージだけで、ほかのパッケージは診断を自分で文字列にしない。

```go
type Rendered struct { Severity, Code, Message, File string; Start, End *RenderedPos; Related []RenderedRelated; Data map[string]any }
                                                         // 表示する形にした診断（位置は行と列）。JSON にすると main/docs/diagnostics.md「json」の要素
type Report struct { Diagnostics []Rendered; Errors, Warnings int }   // 同「json」の全体
func Render(diags []Diagnostic, fs *source.FileSet) []Rendered
func NewReport(diags []Rendered) Report
func WriteRenderedText(w io.Writer, diags []Rendered) error           // 同「text」
func WriteText(w io.Writer, diags []Diagnostic, fs *source.FileSet) error   // Render して WriteRenderedText
func WriteJSON(w io.Writer, diags []Diagnostic, fs *source.FileSet) error   // Render して NewReport
func Count(diags []Diagnostic) (errors, warnings int)
```

`main/internal/app` の `Presenter` は、`main/spec/cli.hozo` の model `Diagnostic`（位置は既に行と列）を `Rendered` に写して `WriteRenderedText` と `Report` を使う（`main/internal/app`（パッケージ `app` の説明））。

## `main/internal/syntax/token`、`main/internal/syntax/ast`、`main/internal/syntax`

`main/docs/grammar.md`。

```go
// token
type Kind int                        // 予約語、記号、Ident、リテラル、DocComment、EOF
var Keywords map[string]Kind         // 予約語の一覧（main/docs/grammar.md「予約語」）。docs/testing.md の一致テストの元
var Contextual = []string{"field", "variant", "post", "put", "delete"}

// ast: 文法の非終端記号ごとの構造体。すべて Span を持つ。DocComment は付いた先の節が持つ
// syntax
func Parse(fs *source.FileSet, f source.FileID) (*ast.File, []diag.Diagnostic)
```

パーサーは再帰下降。誤りからの回復は、宣言の中なら次の `;` か `}` まで、ブロックの中なら次の `;` まで読み飛ばし、`SYN_REQ3` を一つ出して続ける。読めた宣言は `ast.File` に残す（`main/docs/lsp.md`「機能と、本体への前提条件」の前提条件）。

## `main/internal/sema`

解決（`main/docs/resolve.md`）、型（`main/docs/types.md`）、正規化（`plugins/language/docs/ir.md`）。

```go
type Result struct {
    Program *ir.Program
    Refs    []Ref            // トークンの Span → 解決先。定義へジャンプとホバーが使う
    Diags   []diag.Diagnostic
}
type Ref struct { Span source.Span; Target Target }
type Target struct { Kind TargetKind; Decl string; Name string; Span source.Span }
// TargetKind: 宣言、フィールド、ユニオンのアーム、classify のケース、デコレータの Param、val、for の変数、op の引数、名前空間
func Analyze(fs *source.FileSet, files []*ast.File) *Result   // Op.Signature と Call.Bound は空のまま（main/internal/check が埋める）。設定は見ない
func AnalyzeWith(fs *source.FileSet, files []*ast.File, opts Options) *Result   // Analyze に、別のプロジェクトから読んだ宣言の扱い（main/docs/config.md「別の場所の定義」）を足したもの
// Options: どのファイルが、どの相手のものか（External）、読む側のファイルから名前で書けない宣言（Hidden）、Program.projects（Projects）、設定のファイル（ConfigFile）
```

解決と型の誤りがあっても `Program` は作る。作れなかった宣言は落とす。解決できなかった参照（型、`throws` / `effects` の要素、デコレータの適用、呼び出しなど）は、IR に残さず、その参照を落とす（診断は RES_REQ* で出ている）。未解決の印を IR に置くことはしていない。

## `main/internal/check`

`main/docs/check.md`。

```go
func Compute(p *ir.Program)                                  // Signature と Call.bound を埋める
type Locator func(ir.Span) (source.Span, bool)               // IR の行・列を FileSet のバイトの位置に戻す
func FileSetLocator(fs *source.FileSet) Locator
type Checker struct { Locate Locator }
func (c Checker) Check(p *ir.Program, cfg *config.Config) []diag.Diagnostic   // Compute を呼んでから規則を検査する。Locate が nil なら Span は nil で File だけ
func (c Checker) CheckUnsupported(p *ir.Program, ns string, files []string, unsupported []string) []diag.Diagnostic   // CFG_REQ2。files は単位の in に合ったファイル、unsupported はマニフェストから
func (c Checker) CheckUninterpreted(p *ir.Program, ns string, files []string, interpreted map[string]bool) []diag.Diagnostic   // CFG_REQ19。interpreted は、設定が解釈するデコレータ（すべての単位のトランスパイラの interprets と seams）
type Unit struct { Language, Base string; Seams map[string]string; Files []string }   // 設定の外で決まる単位の情報: 言語と基底の名前、単位の継ぎ目（デコレータの FQN → 宣言したトランスパイラ。どれもマニフェストから）と、in に合ったファイル
func (c Checker) CheckHomes(p *ir.Program, cfg *config.Config, units []Unit) []diag.Diagnostic   // CFG_REQ15
func Views(p *ir.Program, cfg *config.Config, units []Unit) []map[string]*ir.View   // 単位ごと（cfg.Units と同じ順）の、出力する名前空間 → View
func NamespaceConfigs(p *ir.Program, cfg *config.Config, units []Unit) ir.NamespaceConfigs   // 出力のあるすべての名前空間の、単位ごとの設定（View.namespaces と同じもの）。Program.projects の namespaces を作るのに使う
func (c Checker) OuterSignatures(p *ir.Program) map[string]ir.Signature   // export の op の、名前空間の外から見た署名。p を projects で読む側の Checker.Outer になる（main/docs/config.md「別の場所の定義」）
func DirectRefs(w *ir.Wiring) BodyRefs   // デコレータ（と例外）の本体が名指しする宣言: 呼ぶ op、効果、read、触れる状態、例外、分類、union、ambient、型（main/docs/check.md「op の宣言と本体」の「export」）。NS_REQ6 と、projects で渡す宣言が使う
```

設定に関わる検査のうち、プログラムが要る CFG_REQ4 は `Check` が（`cfg` を見て）出す。CFG_REQ2 は `CheckUnsupported`、CFG_REQ19 は `CheckUninterpreted`、CFG_REQ15 は `CheckHomes`（`main/docs/config.md`「型の置き場」の表を写す）。

規則ごとに一つのファイル（`throws.go`、`bind.go`、…）。各関数のコメントに、規則のエラーコード。

## `main/internal/config`

`main/docs/config.md`。

```go
type Config struct { Root, Path string; Hozo HozoTable; Options map[string]map[string]any; Units []Unit }   // Options は、プロジェクト全体の [options.<名前>]（書かれたまま）
type Unit struct { Index int; In []string; Namespace string; Transpilers []string; Out string; Options map[string]map[string]any }   // [[emit]] 一つ。Index は何番目か（1 始まり）。In は省略なら nil。Options は [emit.options.<名前>] に、プロジェクト全体のオプションを混ぜたもの（main/docs/config.md「プロジェクト全体のオプション」。なければ空）
func Load(path string) (*Config, []diag.Diagnostic)        // CFG_REQ3 / CFG_REQ5 / CFG_REQ10 / CFG_REQ14 / CFG_REQ17 はここで出る。Config は常に返す（既定値で補う。CFG_REQ3 か CFG_REQ5 の単位は Units に入れない）
func Find(startDir string) (string, bool)
func Default(root string) *Config                           // hozo.toml がないとき（Project.NoConfig）
func (c *Config) Covering(namespace string) []int           // 名前空間を対象にする単位（Units の添字、設定の順）。CFG_REQ6（main/docs/config.md「単位の対象」）
func (c *Config) Dir(unit int, namespace string) string     // Dir(U, N)。ルートからの相対パス
func (c *Config) UnitNamespaces() []string                  // 単位の namespace（重複なし、辞書順）。CFG_REQ4 のため
func CleanRel(p string) string                              // ルートからの相対パスを比べられる形に（/ 区切り、./ や余分な / を除く。ルートは ""）
func Under(a, dir string) bool                              // 相対パス a が dir の下（真に深い）か。CFG_REQ10、PLG_REQ1、.hozoc-outputs.json の判定
```

ルートからの相対パスの正規化と「下にあるか」の判定はこのパッケージだけが持つ（`out`、`plugin_dirs`、glob、書き出すファイルのパス、`.hozoc-outputs.json` のパスのどれも `CleanRel` を通す）。

設定に関わる検査（CFG_REQ*）を出すパッケージは、何が要るかで分かれる:

| 規則 | 出すパッケージ | 要るもの |
|---|---|---|
| CFG_REQ3、CFG_REQ5、CFG_REQ10、CFG_REQ14、CFG_REQ17 | `main/internal/config`（`Load`） | `hozo.toml` だけ |
| CFG_REQ4 | `main/internal/check`（`Check`） | プログラム（名前空間） |
| CFG_REQ2 | `main/internal/check`（`CheckUnsupported`。呼ぶのは `main/internal/project`） | プログラムと、マニフェストの `unsupported` |
| CFG_REQ19 | `main/internal/check`（`CheckUninterpreted`。呼ぶのは `main/internal/project`） | プログラムと、すべての単位のトランスパイラの、マニフェストの `interprets` と `seams` |
| CFG_REQ15 | `main/internal/check`（`CheckHomes`。呼ぶのは `main/internal/project`） | プログラムと、単位ごとの基底と `in` に合ったファイル |
| CFG_REQ7〜CFG_REQ9、CFG_REQ11〜CFG_REQ13、CFG_REQ16 | `main/internal/project` | マニフェストと、読んだファイル |
| CFG_REQ22〜CFG_REQ24 | `main/internal/project` | 設定の `projects` の相手の解析の結果と、`imports` で読んだファイル |
| CFG_REQ1 と、設定なしで `emit` したときの CFG_REQ3 | `main/internal/app` | 書き出すファイルの一覧 |

設定なし（`Project.NoConfig`）のときは、`main/internal/project` が CFG_REQ* をまとめて除く。

## `main/internal/vocab`

`main/docs/vocab.md`「読み込み」。プラグインの語彙を、`PluginFiles(plugin, dir, rels)` / `AddPluginTo` で読む。パスは `hozo:plugin/<プラグイン名>/<相対パス>`。hozoc が同梱する語彙は、ない（決定 MAIN_ADR294）。テストの補助は `main/internal/vocab/vocabtest`。

## `main/internal/plugin`

ホスト側。`plugins/language/docs/plugin-protocol.md`。

```go
type Manifest struct{ ...; Transpilers []Transpiler; Read Read; Coverage Coverage }   // Coverage.Enabled は [coverage] enabled。Read.Namespaces は [read] の namespaces（空でなければ、語彙のプラグイン: HasRead）
type Transpiler struct { Name, Language string; Requires, Unsupported, Seams, Interprets, RequiresVocabulary []string }  // [[transpiler]] 一つ。Requires が空なら基底。Seams は継ぎ目を要るデコレータの FQN。Interprets は、解釈するデコレータの FQN（Seams のものを除く。合わせたものは Interpreted()）。RequiresVocabulary は、語彙のプラグインを要る語彙の名前空間
func LoadManifest(path string) (*Manifest, []diag.Diagnostic)                           // MAN_REQ1 / MAN_REQ3
type Plugin struct { Name, Dir string; Manifest *Manifest; Mismatch []diag.Diagnostic } // 入っているプラグイン一つ。Dir は絶対パス。Mismatch は MAN_REQ1（使うときにだけ報告する）
type SearchEnv struct { PluginPath, Home string }                                       // 探索が見るプロジェクトの外の場所（HOZO_PLUGIN_PATH の値、ホーム）。呼ぶ側が渡す。零値なら plugin_dirs だけ
func Discover(cfg *config.Config, env SearchEnv) ([]*Plugin, []diag.Diagnostic)         // 入っているプラグインのすべて（plugins/language/docs/plugin-protocol.md「探索」の順）。MAN_REQ2 / MAN_REQ3。プロセスの環境は読まない
func (m *Manifest) WasmPath(dir string) string                                          // マニフェストの wasm を、マニフェストのディレクトリ dir からのパスにしたもの
type Runner struct { Stderr io.Writer; Context context.Context; CacheDir string }       // Context で、動いているプラグインを止める（止める口を持つ Context を渡した起動だけが、途中で止められる形の WASM で動き、遅い）。CacheDir は、機械の言葉に直したものの置き場（"" なら、os.UserCacheDir の下の hozo）
func (r Runner) Run(name, wasm string, req any, resp any) error                         // WASM のファイル wasm を、サンドボックスの中で動かして、JSON をやり取り（plugins/language/docs/plugin-protocol.md「起動」）。name は、プラグインの名前。resp が *sdk.EmitResponse か *sdk.CoverageResponse なら応答の形も確かめる（同「応答の形」）
func MountForTest(wasm, dir string) (undo func())                                       // テストだけの口: wasm のプラグインに、dir を見せる（docs/testing.md「環境からの独立」）。テストのプロセスでなければ panic
var ErrCrashed, ErrMalformedOutput error                                                // errors.Is で判定。*PluginError は exit 2 の code を持ち、MAN_REQ1 / MAN_REQ4 の診断にする
```

## `main/internal/project`

一度の解析のすべて。CLI と言語サーバーの共通の入口。

```go
type Project struct {
    Config  *config.Config          // 設定なしなら既定値で、NoConfig が true
    NoConfig bool
    Files   *source.FileSet
    Sema    *sema.Result
    Plugins []*plugin.Plugin         // 入っているプラグイン（main/internal/plugin.Discover）
    Units   []Unit                   // 解決した単位（Config.Units と同じ順）
    Diags   []diag.Diagnostic        // 解析・解決・検査・設定と、プラグインの診断（emit の errors と warnings）のすべて。並べ替え済み
    Readers []*plugin.Plugin         // 頼む語彙のプラグイン（plugins/language/docs/plugin-protocol.md「語彙のプラグイン」: 仕様が、その語彙を使っている。名前の辞書順）。protocol の合わないものも含む
    Answers []Answer                 // プラグインから受け取った答え（`main/spec/cli.hozo` の `check` の手順の 4）。単位の設定の順、名前空間の IR の順、transpilers に書いた順。起動しなかったら、空
}
type Answer struct { Unit int; Namespace string; Transpiler Transpiler; Response *sdk.EmitResponse }   // トランスパイラ一つの、出力一つ（Units の添字と、名前空間）への答え
type Unit struct { *config.Unit; Language, Base string; Transpilers []Transpiler; Seams map[string]string; Files []string }   // 言語、基底の名前（CFG_REQ13 なら空）、解決できたトランスパイラ、単位の継ぎ目（デコレータの FQN → 宣言したトランスパイラ。CFG_REQ16 なら、設定の順で最初のもの）、in に合ったファイル（語彙のファイルを含む）
type Transpiler struct { Name string; Plugin *plugin.Plugin; Decl *plugin.Transpiler }
type Options struct {
    Root, ConfigPath string          // hozo.toml を探し始めるディレクトリと、--config / HOZO_CONFIG
    Overlay map[string][]byte        // ディスクの代わりに使う内容（言語サーバーの開いている文書）
    Stderr io.Writer; CacheDir string // プラグインの標準エラーの流し先と、WASM を、機械の言葉に直したものの置き場（HOZO_CACHE_DIR。"" なら、ふだんの置き場）
    PluginPath, Home string          // プラグインの探索が見るプロジェクトの外の場所（main/internal/plugin.SearchEnv）。空なら探さない
    NoPlugins bool                   // プラグインを、起動しない（`main/spec/cli.hozo` の `check` の手順の 4 を、しない）。仕様を読み直すだけの呼び出しと、言語サーバーの解析（`main/spec/lsp.hozo` の `Requirement.PluginDiagnostics`）
    Context context.Context          // プラグインの起動を、やめさせる口（言語サーバーの、裏の check）。nil なら、やめさせない。動いているプラグインも、その場で止まり（plugins/language/docs/plugin-protocol.md「起動」）、やめたら、Project.RunErr が、その誤り
}
func LoadWith(opts Options) *Project                                            // 解析の本体。NoConfig なら CFG_REQ* の診断を除く
func Load(root string, configPath string, overlay map[string][]byte) *Project   // LoadWith の短い形。プラグインは plugin_dirs だけから探し、起動しない
func (p *Project) Errors() int
func (p *Project) Views() []map[string]*ir.View                                 // 単位ごとの、出力する名前空間 → View（main/internal/check.Views）
func (p *Project) Spec() *ir.Spec                                               // 仕様の、出力に依らない部分（plugins/language/docs/ir.md「まとめた形」の Spec）。read の要求に入れる。単位がなければ、namespaces は空
func (p *Project) Covered(unit int) []string                                    // 単位の対象の名前空間（Program の順。in で出力しなくなったものも含む）
func (p *Project) ManifestPath(pl *plugin.Plugin) string                        // 診断の File に使う形のマニフェストのパス
func (p *Project) Locate(at string) (*source.Span, string)                      // プラグインの at（FQN か "file:line:col"）を診断の位置に
func (p *Project) Answer(unit int, namespace, transpiler string) *sdk.EmitResponse    // 単位 unit（Units の添字）の、名前空間 namespace の出力への、トランスパイラ transpiler の答え。なければ nil
func (p *Project) PluginDiagnostic(plugin string, d sdk.Diagnostic) diag.Diagnostic   // プラグインの診断（emit の errors）を診断に
func (p *Project) PluginWarning(transpiler string, w sdk.Warning) diag.Diagnostic     // トランスパイラの warning を診断に（コードは、warning の code。なければ PLG_REQ4）
```

`hozoc` の検査の op `check`（`main/internal/app`。`hozoc build` と `hozoc tests` が、はじめに呼ぶ）と言語サーバー（`main/internal/lsp`）は `LoadWith` を呼ぶ。`Project` は `Root`、`Sources`、`RunErr`（プラグインが `Crashed` / `MalformedOutput` で終わったときの誤り）も持つ。`Covered` 以下の六つは、`main/internal/app` が `emit` の手順（`main/spec/cli.hozo` の `write`）で使うためのもの。

## `main/internal/testmap`

テストの対応表と、カバレッジの「実行された行」の突き合わせ（`main/spec/cli.hozo` の `confirmTests` の手順の 2 と 5）。言語も、カバレッジの形も、知らない。診断は作らない（`main/internal/app` が、結果から作る）。

```go
func IsMap(path string) bool                                          // 名前が hozo-tests.<…>.json か
func Parse(file sdk.File, transpiler string, files map[string]bool) (*sdk.TestMap, error)   // 形を確かめて読む。違えば error（PLG_REQ3 の文面）。files は、同じ応答の files の path
type Test struct { Transpiler string; sdk.RequiredTest }                  // 求めるテスト一つ
type Status int                                                       // Ran / NotRun（測ったが、行が実行されていない）/ Unmeasured（カバレッジが、そのファイルを測っていない）
func Match(tests []Test, covered []sdk.CoveredFile) []Status          // tests と同じ長さ、同じ順
```

## `main/internal/app`

持ち主は、パッケージ `app` の説明（`main/internal/app/app.go`）。葉の op と状態の単位の実装を持つ `App`（`*App` が生成した `compiler.Leaves` を満たし、`Sources()` / `Config()` / `Outputs()` / `OutputsSync()` が状態の単位の実装を返し、`Usecases()` がそれらを `compiler.New` に渡し、`Ops()` が、その結果を、コマンドの行の `New` に渡す。状態に触れる `read outputChanges` と効果 `syncOutputs` は、`Outputs()` と `OutputsSync()` が返す単位のメソッド）と、`cli.Presenter`（`main/internal/gen/hozo/cli/cli`）の実装 `Presenter`。引数の解釈は持たない（生成した `cli.Main`）。入口の `Main(ctx, a, args, env, stdout, stderr)` は、`cli.Main` を呼ぶ前に、古い名前のコマンド（`check`、`emit`）を見て、新しい書き方を示す（`Renamed(args)` が、その文を返す。`main/spec/cli.hozo` の `build` の説明の「古い名前」）。`App` はプロセスの環境を自分で読まない: ホームディレクトリは `App.Home`（`main/cmd/hozoc-old` が入れる）、環境変数は `main/spec/cli.hozo` の入力のフィールドで届く。特定の言語のコードは持たない: トランスパイラを起動し、返ったファイルを書き出すだけ（`main/spec/cli.hozo` の `write`）。

## `main/internal/lsp`

振る舞いの持ち主は `main/spec/lsp.hozo` の `hozo.lsp.server.Requirement`。`func Serve(in io.Reader, out io.Writer, opts Options) error`。`Options` は `Root`、`ConfigPath`、`Log` と、`main/internal/project.Options` にそのまま渡す `CacheDir`、`PluginPath`、`Home`。`main/internal/lsp/jsonrpc`（`Content-Length` 付きの JSON-RPC 2.0 の読み書き）と `main/internal/lsp/protocol`（LSP の型のうち使うもの）は、このパッケージの中だけで使う。
