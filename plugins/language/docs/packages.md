# 語彙のプラグイン language のパッケージ

## この文書が決めること

語彙のプラグイン language が外へ出す Go のパッケージ（`plugins/language/go/ir`、`plugins/language/go/plugin`、`plugins/language/go/sdk`）の、責務と、主な API。プラグインの `main` と `internal/` の下は `docs/packages.md`「`plugins/<名前>`」。ディレクトリ、モジュール、依存の向きの持ち主は `docs/packages.md` の、同じ名前の見出し。外へ出すパッケージの形を約束しないこと（決定 LANG_ADR76）は、同「パッケージ」。

## `plugins/language/go/ir`（外へ出す）

IR の型。**型（`types.go`）は、仕様 `plugins/language/spec/ir.hozo` から、基底 `go` が出したもの**（プロジェクト `plugins/language/hozo.toml` の単位。決定 LANG_ADR101、REPO_ADR120）で、手では書かない。形は、基底の出力の形（`plugins/go/spec/go.hozo` の `Requirement.Types`）:

- union（`Type`、`Decl`、`Statement` など）は、インターフェースで、アームは、値（`CoreType`、`Op`。ポインタではない）。JSON の印（`kind`）は、Go の項目を持たない。
- 決まった値の集まり（`CoreName`、`Operation` など）も、union: 値は、アームの型の値（`CoreNameString{}`）。
- 省略可能な項目は、ポインタ（`*string`、`*Doc`）。整数は `int64`。

同じパッケージの、ほかのファイルは、手で書いた補助（決定 LANG_ADR106）: 下の関数と、決まった値の名前（`values.go`: `ir.CoreString`、`ir.OpPost` など。値の文字列 `String()` も）。

**JSON は、`ir.Marshal` と `ir.Unmarshal` で読み書きする**（`encoding/json` に、IR の型を、直に渡さない: 印 `kind` と、決まった値が、出ない）。中身は、パッケージ `runtime` の読み書き（`plugins/go/spec/go.hozo` の `Requirement.JSONTables`）。

**宣言は、値**（決定 LANG_ADR105）: `Lookup` や `Decls` から取り出した宣言は、写しで、書き換えても、`Program` には反映しない。反映するには、`Replace` で戻す。型で取り出すときは、`ir.As[ir.Op](d)`（写しへのポインタ）か、`d.(ir.Op)`。`d.(*ir.Op)` は、決して当たらない（コンパイルは通る）ので、書かない: `tests/irdecl_test.go` が、確かめる。

```go
func Marshal(v any) ([]byte, error)                // IR の値を、plugins/language/docs/ir.md「JSON」の形の JSON にする
func MarshalIndent(v any, prefix, indent string) ([]byte, error)
func Unmarshal(data []byte, dst any) error         // JSON を、dst（ポインタ）の指す先に読む
func VersionAccepts(host, plugin string) bool      // 版 host の hozoc が、版 plugin を話すプラグインを動かせるか（plugins/language/docs/plugin-protocol.md「版の合わせ方」）。hozoc も SDK も、これで確かめる
func (p *Program) Lookup(fqn string) Decl          // 宣言を引く。なければ nil。戻り値は、値（写し）
func (p *Program) Replace(d Decl) bool             // d と同じ FQN の宣言を、d に置き換える（写しに書いたことを、Program に戻す）
func As[T Decl](d Decl) (*T, bool)                 // 宣言 d が、種類 T なら、その写しへのポインタ
func Must[T Decl](d Decl) *T                       // 同じ。種類が違えば、panic
func Base(d Decl) DeclBase                         // 宣言に共通の部分（名前、説明、デコレータ、位置）
func NameOf(d Decl) string                         // 宣言の FQN
func KindOf(v any) string                          // 宣言、呼び出し先、リテラルの、JSON での印（"model"、"op"、"string"）
func Text(v any) string                            // 決まった値は、JSON での値。型、reads と effects の要素、呼び出し先は、その表示（String）
func Parse[T any](s string) (T, bool)              // 文字列から、決まった値（ir.Parse[ir.CoreName]("int")）。MustParse は、なければ panic
func Opt(s string) *string                         // 省略可能な文字列の項目に入れる形: 空なら nil。Val は、その逆（nil なら ""）
func (p *Program) Namespace(fqn string) *Namespace
func (v *View) Signature(op string) *ViewedSignature   // なければ nil。戻り値は、写しを指す
func Viewed(sig Signature, params []OpParam, bound []BoundPosition) ViewedSignature
func (v *View) Split() (*Spec, *OutputView)       // View を、出力に依らない部分と、出力ごとの部分に分ける（plugins/language/docs/ir.md「まとめた形」）。synthesized は、viewer の decls の末尾の、合成した model
func (s *Spec) View(o *OutputView) *View           // 二つを合わせた View（同「まとめた形」の「合わせ方」）。s.Program は、変えない
func (v *View) InUnit(fqn string) bool             // viewer の名前空間の宣言で、単位の対象か（span.file が View.files にある。main/docs/config.md「in」）
func (o *Op) DirectReads() []ReadRef               // 葉の op が直に読むもの: Reads の後ろに Carried.Reads（重複は最初の出現に寄せる）。検査を通った仕様では、
                                                   // 葉の Reads は空（STATE-5）なので、Carried.Reads と同じ（main/docs/check.md「デコレータが運ぶ reads と effects」）
func (o *Op) DirectEffects() []EffectRef           // 葉の op が直に持つ効果: Effects の後ろに Carried.Effects（同上）
func (c Call) CalledOp() string                    // 呼び出し先が op なら、その FQN。read か効果の呼び出しなら ""（plugins/language/docs/ir.md「配線」の Callee）
func (p *Program) ReadState(r ReadRef) string      // 要素が読む基底の状態の FQN: named なら read の宣言の state、direct ならその state。宣言がなければ ""
func (p *Program) ReadStates(rs []ReadRef) []string   // 要素ごとの ReadState を同じ順に並べ、重複を最初の出現に寄せたもの。op が直に読む状態は p.ReadStates(o.DirectReads())
func (p *Program) EffectWrites(e EffectRef) []string  // 効果が書き込む基底の状態の FQN: named なら effect の宣言の writes、direct ならその state。宣言がなければ nil
func NamedReads(fqns ...string) []ReadRef          // read の宣言の FQN の列から、named の要素の列
func StateReads(states ...string) []ReadRef        // 基底の状態の FQN の列から、direct の要素の列
func NamedEffects(fqns ...string) []EffectRef      // effect の宣言の FQN の列から、named の要素の列
```

`ReadRef` と `EffectRef`（`plugins/language/docs/ir.md`「op」）は、具体型が値型（`NamedRead`、`DirectRead`、`NamedEffect`、`DirectEffect`）の interface で、`==` で比べられ、写像のキーにできる。`Callee`（同「配線」）も同じ形で、具体型は `OpCallee`、`ReadCallee`、`EffectCallee`。`String()` は表示のための文字列: 名前で書いた要素は宣言の FQN、直に書いた要素は `<状態の FQN>`（読む方）か `<状態の FQN>.<操作>`（効果）。

TS の SDK は、ない（決定 REPO_ADR48 で、外した）。

## `plugins/language/go/plugin` と `plugins/language/go/sdk`（外へ出す）

プラグインの SDK。二つの層から成る（決定 LANG_ADR108）。

- **やり取りの形**（生成物）: 要求と応答の型（`types/`。`plugin.EmitRequest` などの名前でも使える）と、頼みごとの口 `Leaves`（`ops.go`）、そのテストの入れ物（`plugintest/`）。仕様 `plugins/language/spec/plugin.hozo`（名前空間 `language.plugin`）から、基底 `go` が出す（プロジェクト `plugins/language/hozo.toml` の単位）。置き場は `go/plugin/`（パッケージ `plugin`）。JSON の形は `plugins/language/docs/plugin-protocol.md`「要求と応答」。頼みごと一つが、要求の全体を受けて、応答の全体を返す。
- **プラグインが書く口**（手書き。`go/sdk/`、パッケージ `sdk`）: `Handler`、`Reader`、`Run`。`Run` が、やり取りの口（`Leaves`）を満たして、`emit` の要求を、出力ごと、トランスパイラごとにばらし、`Handler` を呼ぶ。

型は、基底の出力の形: 省略可能な項目はポインタ（診断の `At` は `*string`。`ir.Opt` / `ir.Val`）、整数は `int64`、要求の `direction` は、Go の項目を持たない（決まった値として、読み書きが確かめる）。診断を、同じかどうかで比べるときは、値どうしの `==` ではなく、`DiagnosticKey`（`At` がポインタなので、`==` は番地の比べになる）。

```go
// プラグインが書く口（手書き）
type Handler interface {
    Emit(req *TranspileRequest) (*TranspilerResult, error)   // トランスパイラ一つが、出力一つに答える。要求の outputs と transpilers の並びは、Run が回す
    Import(req *ImportRequest) (*ImportResponse, error)
    Coverage(req *CoverageRequest) (*CoverageResponse, error)
}
type TranspileRequest struct { Protocol string; Transpiler string; View *ir.View }   // Emit の一回の呼び出し: 頼まれたトランスパイラの名前と、出力一つの View（Run が、要求の spec と、出力の view を合わせて作る）
type Reader interface { Read(req *ReadRequest) (*ReadResponse, error) }   // 語彙のプラグイン（plugins/language/docs/plugin-protocol.md「語彙のプラグイン」「read」）。Handler が、Reader も満たしていれば、Run が、direction "read" で呼ぶ
func ReadOnly(r Reader) Handler                                    // read だけを実装するプラグインの Handler（emit、import、coverage は ErrUnsupported）

// やり取りの形（生成物。plugins/language/spec/plugin.hozo）。プラグインの書き手が触るのは、答えの型（TranspilerResult、File、Warning、Diagnostic など）だけ
type Leaves interface {                                            // 頼みごとの口。Run が、Handler で満たす
    ReadVocabulary(ctx context.Context, req ReadRequest) (ReadResponse, error)
    Emit(ctx context.Context, req EmitRequest) (EmitResponse, error)
    Coverage(ctx context.Context, req CoverageRequest) (CoverageResponse, error)
    Import(ctx context.Context, req ImportRequest) (ImportResponse, error)
}
// EmitRequest（spec と outputs）、EmitOutput、EmitResponse、OutputResult、TranspilerResult、ReadRequest、ReadResponse、CoverageRequest、
// CoverageResponse、CoveredFile、LineRange、ImportRequest、ImportResponse、File、Warning、Diagnostic、Refusal、TestMap、RequiredTest

// 手書きの補助
func NewEmitRequest(views []*ir.View, transpilers [][]string) *EmitRequest   // 同じ仕様の View の並びと、View ごとに頼むトランスパイラの名前から、要求を作る（spec は、最初の View のもの）
func NewReadRequest(spec *ir.Spec) *ReadRequest
func (r *TranspileRequest) Batch() *EmitRequest                    // この一回の呼び出しだけを頼む要求（テストで、標準入出力から動かすとき）。応答は SingleResult で読む
func SingleResult(data []byte) (*TranspilerResult, error)
func DiagnosticKey(d Diagnostic) [3]string                         // 診断を、同じかどうかで比べる鍵（code、at、message）
func OpsWith(view *ir.View, decorator string) []string             // view.viewer の op のうち、単位の対象（View.InUnit）で、そのデコレータ（FQN。via も見る）が付いたものの FQN。相乗りが自分の対象を探す道具
func Options(req *TranspileRequest, into any) ([]string, error)    // req.View.Config.Options[req.Transpiler] を into（構造体へのポインタ。フィールドは json タグで結ぶ）に読む。
                                                                   // 書かれていなければ into はそのまま。戻り値は、into にないキー（辞書順）。型の違う値は error。
                                                                   // 知らないキーと error を診断にするのは呼ぶ側（main/docs/config.md「オプション」）
const Version = "0.0.0-dev"                                         // このリポジトリのプラグインの版。生成したファイルのヘッダに書く（`plugins/go/spec/go.hozo` の `Requirement.Layout` の「ファイル」）

// テストの対応表（plugins/language/docs/plugin-protocol.md「テストの対応表」。型 TestMap と RequiredTest は、生成物）
func TestMapName(transpiler string) string                          // "hozo-tests.<transpiler>.json"
func TestMapTranspiler(path string) (string, bool)                  // path の名前が、対応表のもの（hozo-tests.<名前>.json）なら、その <名前>
func TestMapFile(dir, transpiler string, tests []RequiredTest) File  // dir の下の、対応表のファイル。テスト一つを一行に書く（`plugins/go/spec/go.hozo` の `Requirement.UnitTestPort` の「テストの対応表」の並びと字下げ）

// Main は標準入力の要求を読み、protocol を確かめ、h を呼び、標準出力に応答を書く。終了コードを返す
// （plugins/language/docs/plugin-protocol.md「要求と応答」「起動」。文字列でない protocol も「合わない」で code "protocol"）。
// direction "emit" は、要求の outputs の順、その中は transpilers の順に、h.Emit を呼び、答えを、同じ並びで応答に置く。
// 要求の、知らない項目は、どの階層でも、読まずに無視する（同「要求と応答」）。
func Main(h Handler) int
func Run(h Handler, in io.Reader, out, errOut io.Writer) int   // Main の中身。テスト用
// 実装しない方向と、Emit で知らない Transpiler は ErrUnsupported を返す。Main は plugins/language/docs/plugin-protocol.md「起動」の code "unsupported" で終わる
var ErrUnsupported error
```

`Select`、`Wrap`、`EmitResponse.Select` はなくした（`plugins/language/docs/plugin-protocol.md`「選択をなくしたこと」）。`Handler` の `Check`、`CheckRequest`、`CheckResponse`、`CheckByEmit` も、なくした（同「検査のための頼みごとを、なくしたこと」）。
