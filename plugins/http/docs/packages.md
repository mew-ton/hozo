# 語彙のプラグイン http のパッケージ

## この文書が決めること

語彙のプラグイン http が外へ出す Go のパッケージ（`plugins/http/httpvocab`）の、責務と、主な API。プラグインの `main` と `internal/` の下は `docs/packages.md`「`plugins/<名前>`」。ディレクトリ、モジュール、依存の向きの持ち主は `docs/packages.md` の、同じ名前の見出し。外へ出すパッケージの形を約束しないこと（決定 LANG_ADR76）は、同「パッケージ」。

## `plugins/http/httpvocab`（外へ出す）

`plugins/http/docs/plugin-http.md`「対象」「診断」と、使い方の決まり（`plugins/http/spec/requirements.hozo` の要求 `hozo.http.Requirement`）と、`plugins/language/spec/language.hozo` の `Base.UnionJSON` の写し: 語彙 `http` の、言語に依らない読み解き。語彙のプラグイン `http`（`plugins/http`）と、`http` の語彙をある言語に出すトランスパイラ（`go-http`）が共有する（決定 LANG_ADR66）。読むのは `ir.Program` だけで、単位にも、言語にも、依らない。

```go
const Namespace = "http"                               // この語彙の名前空間
const Get, Post, Header, Query, Body, HeaderObj, QueryObj, BodyObj, Required, Default, Status   // 読むデコレータの FQN
func Check(p *ir.Program) []plugin.Diagnostic          // すべての名前空間の経路を読み解いた診断（HTTP_REQ*）。名前空間の IR の順、その中は op の宣言順
type Reader struct { … }                               // 仕様一つを読み解く。入力の model と union は、一度だけ調べ、診断も、一度だけ
func NewReader(p *ir.Program) *Reader
func (r *Reader) Routes(namespace string, target func(op *ir.Op) bool) []Route   // その名前空間の op のうち、target が真のもの（nil なら、すべて）の経路。診断を集める。HTTP_REQ14 は、この呼び出しが見た経路の中で比べる
func (r *Reader) Errors() []plugin.Diagnostic          // ここまでに読み解いたものの診断（HTTP_REQ*）
func (r *Reader) Unions() []*Union                     // ここまでに読み解いた経路の、通信に出せる union（最初に現れた順）
type Route struct { Op *ir.Op; Method, Path string; Model *ir.Model; Inputs []Input }   // 経路一つ。Model は入力の model（なければ nil）
func (r *Route) HasBody() bool
type Input struct { Field *ir.Field; Decorator string; Place Place; Whole bool; Name string; Required bool; Default ir.Literal }   // フィールド一つの読み方（デコレータが言ったことだけ）
func (in *Input) Location() string                     // 通信の上の場所（header.<名前>、body など）
type Place int                                         // InHeader / InQuery / InBody。Word() は header / query / body
func (r *Reader) LiteralModels() []*ir.Model           // ここまでに読み解いた経路の、通信に出る型の中の、リテラルの型のフィールドを持つ model（最初に現れた順）
type Union struct { Decl *ir.Union; Arms []Arm; Tag string }   // 通信に出せる union。Tag は、印のキー（なければ ""）
type Arm struct { Name string; Model *ir.Model; Literal ir.Literal; Keys []string; TagValue ir.Literal }   // model のアームは Model、リテラルの型のアームは Literal。Keys は、決め手。TagValue は、印の値
func LiteralJSON(lit ir.Literal) string                // リテラルの JSON（「通信の形」の表の、リテラルの型の行）
func Statuses(p *ir.Program, routes []Route) []ExceptionStatus    // 経路の op が投げうる例外のうち、@http.status を持つもの（最初に現れた順）
type ExceptionStatus struct { Exception *ir.Exception; Code int64 }
```

- トランスパイラは、`Routes` を、自分の出力の op だけに絞って呼ぶ（`target`）。`Errors` が空でなければ、語彙のプラグインの検査を通っていない仕様で、トランスパイラは、診断にせず、異常終了する（`plugins/go-http/docs/plugin-go-http.md`「診断」）。
- `@http.default` の値を、制約で確かめるのは `plugins/valid/validvocab` の `CheckLiteral`（HTTP_REQ21）。
