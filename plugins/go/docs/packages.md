# 基底のトランスパイラ go のパッケージ

## この文書が決めること

基底のトランスパイラ go が外へ出す Go のパッケージ（`plugins/go/golang`、`plugins/go/runtime`）の、責務と、主な API。プラグインの `main` と `internal/` の下は `docs/packages.md`「`plugins/<名前>`」。ディレクトリ、モジュール、依存の向きの持ち主は `docs/packages.md` の、同じ名前の見出し。外へ出すパッケージの形を約束しないこと（決定 LANG_ADR76）は、同「パッケージ」。

## `plugins/go/golang`（外へ出す）

`plugins/go/spec/go.hozo` の形の規則の写し。基底 `go` と、それに相乗りする Go のトランスパイラが共有する: 相乗りは、基底の出力を見ずに、ここの関数で基底の置き場と名前を求める（`plugins/language/docs/plugin-protocol.md`「相乗りが基底の形を知る方法」）。規則の持ち主は `plugins/go/spec/go.hozo` で、このパッケージは、どの見出しを写したかをコメントに書く。公開の関数はここに並べたものがすべて。

```go
// 名前（`plugins/go/spec/go.hozo` の `Requirement.GO_REQ3`（名前））
func TypeName(fqn, namespace string) string       // namespace は宣言した名前空間。合成 model（`.`）の連結を含む
func FieldName(name string) string                // model のフィールドと、例外の引数（例外の構造体のフィールド。同「exception」）の名前
func MethodName(name string) string               // op、read、効果の名前から、メソッドの名前。export の有無によらず、先頭を大文字に
func BuiltinMethod(operation string) string       // 直に呼ぶ組み込みの効果の、状態の単位のメソッド: post から Post（同「状態の単位」）
func LocalName(name string, reserved map[string]bool) string   // op・read・効果の引数名と、val・for の変数の名前。Go の予約語か事前宣言の識別子か reserved にあれば末尾に _
func EffectConst(name string) string
func CaseConst(classify, caseName string) string
func StateUnitName(stateOrClassify string) string // <状態>State
func DepName(namespace string) (typeName, param string)   // 別の名前空間の口: StoreOps と store
func SeamMethod(opName, decorator string) string  // 継ぎ目のメソッド: login と rate.limited から LoginRateLimited（同「名前」「継ぎ目」）
func WrapMethod(opName, decorator string) string  // 本体のあるデコレータの外側のメソッド: logout と server.audited から logoutServerAudited（同「本体のあるデコレータ」）
func SeamCasesName(decorator string) string       // デコレータのテストの口の名前 <D>: rate.limited から RateLimited（同「デコレータのテストの口」）
func SeamDecorators(s *Shape) []string            // デコレータのテストの口の対象: s.Seams にメソッドを持つデコレータ（最初に出てくる順）
func BodyName(opName string) string               // 基底が出す中身のメソッド: loginBody
func Capitalize(s string) string                  // 先頭の一文字を大文字に
func IsKeyword(name string) bool                  // Go の予約語か
func IsPredeclared(name string) bool              // Go の事前宣言の識別子（error、string、nil、len など）か
func PackageName(namespace string) string

// 型（同「型」）
func GoType(t ir.Type, imports *Imports) string   // 型の文字列。必要な import を imports に足す
func IsNillable(t ir.Type, p *ir.Program) bool    // Go の零値 nil が「なし」を表せる型か（array、インデックスの model、union）。optional(T) を *T にしない型
func Zero(t ir.Type, imports *Imports) string     // 零値の式（同「呼び出し」）
func TypeDisplay(t ir.Type) string                // コメントの中の型（同「コメント」の「型の表示」）
func RowDisplay(e *ir.Effect) string              // コメントの中の行の遷移（同「コメント」の「行の遷移の表示」）。行の遷移を持たない効果は ""
func NarrowedParamsDisplay(e *ir.Effect) string   // コメントの中の、絞り込んだ引数（同「コメント」の「絞り込んだ引数の表示」）。なければ ""

// 置き場（同「配置」）
func ModuleOf(cfg ir.NamespaceConfig) (string, error) // 出力の設定の、Go のモジュールの名前（基底へのオプション module。同「マニフェスト」）。なければ ErrNoModule（GO_REQ22）
func ImportPath(module, dir string) string        // module に、dir（プロジェクトのルートからの相対パス）を `/` でつないだもの。ファイルは、読まない
var ErrNoModule error
type Layout struct {                              // 一つの出力 (U, N) の置き場
    Namespace string
    Dir       string                              // Dir(U, N)。入口のパッケージのディレクトリ
    EntryPath, EntryName string                   // 入口のパッケージの import パスと名前
    HasInner  bool                                // 内側のフォルダを持つか（N の op に内部の op がある）
    DefDir, DefPath, DefName string               // 定義のパッケージ（HasInner なら <Dir>/inner と "inner"、そうでなければ入口と同じ）
    HasTypes  bool                                // 型のパッケージを、分けて持つか（N が、op、read、効果、状態の宣言を持つ。同「型のパッケージ」）
    TypesDir, TypesPath, TypesName string         // 型のパッケージ（HasTypes なら <Dir>/types と "types"、そうでなければ入口と同じ）
    TestDir, TestPath, TestName string            // テストのパッケージ（<Dir>/<EntryName>test と "<EntryName>test"。同「単体テストの口」の「テストのパッケージ」）
}
func LayoutOf(view *ir.View) (*Layout, error)                               // この View の出力の置き場。module がなければ ErrNoModule
func HomeOf(view *ir.View, namespace string) (*Layout, bool, error)         // view の単位から見た、別の名前空間の型の置き場（main/docs/config.md「型の置き場」）。なければ false
type Imports struct{ … }                          // 一つのファイルの import。名前の決め方は同「パッケージと import パス」
func NewImports(view *ir.View, layout *Layout, inDef bool) *Imports   // inDef は、書くファイルが定義のパッケージのものか（入口のものなら、N の型は入口の名前で修飾なし）
func NewTypesImports(view *ir.View, layout *Layout) *Imports          // 型のパッケージ（`plugins/go/spec/go.hozo` の `Requirement.GO_REQ2`（配置）の「型のパッケージ」）のファイルの import。N の型は、修飾なし
func NewTestImports(view *ir.View, layout *Layout) *Imports           // テストのパッケージのファイルの import。N の宣言も、入口のパッケージの名前で修飾し、その import は、いつも名前を書く
func (*Imports) Reserve(names ...string)              // このファイルの import の名前に使わせない名前を足す（ファイルを書くトランスパイラが、関数の本体の中で決まった名前で使う識別子。
                                                      // 基底の o、ctx、err）。基底の非公開の名前 ops と ptr は、Reserve しなくても、どのファイルでも使わせない
func (*Imports) Add(pkgPath, pkgName string) string   // import に足し、修飾に使う名前を返す
func (*Imports) Name(pkgPath string) string           // 修飾に使う名前。足していなければ ""
func (*Imports) Names() []string                      // 修飾に使う名前のすべて（辞書順）。局所の名前が避ける名前
func (*Imports) Paths() []string
func (*Imports) Render() string                       // import のブロック
func (*Imports) Qualifier(namespace string) string    // その名前空間の宣言を、このファイルから書くときの前置き（N なら ""。NewTestImports のものなら、N も、入口を import して `<名前>.`。別の名前空間なら、置き場の、型のパッケージを import して `<名前>.`。NewTestImports のものなら、置き場の入口）
func (*Imports) Canonical() *Imports                  // 同じ import を、文書の決まりの順（名前空間の FQN の辞書順）で足し直したもの。ファイルを一度作って import の集まりを知り、これで作り直すと、名前が決まりどおりになる
func (*Imports) Err() error                           // GoType / Zero / Qualifier が、型の置き場を求められなかった名前空間があれば、その誤り

// op と口の形（同「op の形」「実装を受け取る口」）
type Shape struct {                               // 一つの出力の、op と口のすべて
    Ops      []OpShape                            // N の op（単位の対象の op と、本体のない op として出すもの）。宣言順
    Leaves   []string                             // Leaves のメソッドになる op の FQN
    States   []StateUnit                          // 状態の単位（基底の状態と、述語で決まる状態の分類）。宣言順
    Classify []string                             // New が述語を受け取る、値の分類と op の分類の FQN（辞書順）: 単位の対象の配線が match に使うものと、N の効果の入口の確かめが使うもの
    Deps     []Dep                                // 別の名前空間の口（FQN の辞書順）
    Seams    []Seam                               // Seams のメソッド（op の宣言順、その中はデコレータの書かれた順）。空なら Seams も New の引数 seams もない（同「継ぎ目」）
    New      []Param                              // New の引数（名前と Go の型）。ops のフィールドも同じ
}
type OpShape struct {
    FQN, Method string
    Exported   bool
    Place      Place                              // Wiring / Never / Leaf（同「op の置き場」の 1〜3）
    Seams      []string                           // この op の継ぎ目のデコレータの FQN（書かれた順。先頭が最も外側）。空なら継ぎ目を持たない
    Layers     []Layer                            // この op の中身を包むデコレータ（書かれた順）: 継ぎ目（Seams と同じもの）と、本体のあるデコレータ
    Body       string                             // 包むデコレータを持ち、基底が中身を出す op（Wiring / Never）の、中身のメソッドの名前。それ以外は ""
}
type Layer struct {                               // op の中身を包むデコレータ一つ（同「継ぎ目」「本体のあるデコレータ」）
    Decorator string                              // デコレータの FQN
    Bodied    bool                                // 本体のあるデコレータか。真なら Method は外側のメソッド（WrapMethod）、偽なら継ぎ目のメソッド（SeamMethod）
    Method    string
    Args      []ir.Arg                            // その適用の引数
}
type StateUnit struct {                           // 状態の単位一つ（同「状態の単位」）。メソッドの並びは、形で決まる問い合わせ、Builtins、Reads、Effects
    FQN, TypeName, Param string
    Shape      string                             // 基底の状態の形。状態の分類なら ""
    Builtins   []string                           // 形で決まる命令: 単位の対象の配線が直に呼ぶ操作（post、put、delete の順）
    Reads      []string                           // この状態を読む read の FQN（宣言順）
    Effects    []string                           // この単位を宛先にする効果の FQN（宣言順）
    Predicates []string                           // 状態の分類のケースの述語（宣言順）
}
type Dep struct { Namespace, TypeName, Param string; Ops []string }
type Seam struct { Op, Decorator, Transpiler, Method string }   // 継ぎ目一つ: op の FQN、デコレータの FQN、宣言したトランスパイラ（View.config.seams の値）、Seams のメソッドの名前
type Param struct { Name, Type string }
func ShapeOf(view *ir.View) *Shape
func Signature(op *ir.Op, imports *Imports, reserved map[string]bool) (params, results string)   // op のメソッドの引数と戻り値のテキスト（いつも、最初に ctx、最後に error）
func ReadSignature(r *ir.Read, imports *Imports, reserved map[string]bool) (params, results string)       // read のメソッド（いつも ctx を取り、結果と error を返す）
func EffectSignature(e *ir.Effect, imports *Imports, reserved map[string]bool) (params, results string)   // 効果のメソッド（いつも ctx を取り、error を返す）
func BuiltinSignature(s *ir.State, operation string, imports *Imports) (params, results string)           // 形で決まる命令のメソッド（値を取る操作は value <要素の型>）
func BuiltinTakesValue(operation string) bool    // 形で決まる命令が、値（value 一つ）を取るか: post と put は取り、delete は取らない（main/docs/check.md「直に呼ぶ組み込みの効果」の表）
func SeamSignature(op *ir.Op, imports *Imports, reserved map[string]bool) (params, results string)   // 継ぎ目のメソッドの引数（op の引数の後ろに body）と戻り値のテキスト
func SeamBodyParam(op *ir.Op, reserved map[string]bool) string   // 継ぎ目のメソッドの最後の引数の名前: body。op の引数の局所の名前と当たれば、末尾に _ を足したもの

// 絞り込んだ型の確かめ（同「効果の入口の確かめ」「単体テストの口」）
type CheckedParam struct { Param, Classify string; Cases []string }   // 入口で確かめる引数一つ: 引数の名前、分類の FQN、型が言うケース
func CheckedParams(p *ir.Program, e *ir.Effect) []CheckedParam        // 効果 e の、入口で確かめる引数（宣言順）。なければ空
func PredicateNarrowing(p *ir.Program, t ir.Type) (classify string, cases []string, ok bool)   // t が、そのまま、述語で決まる値の分類か op の分類で絞り込んだ型なら、その分類と、ケース
func CheckedUnitName(stateOrClassify string) string                   // 入口の確かめを持つ単位を包む、非公開の型: checked<状態>State

// 定義のパッケージの公開の名前（`plugins/go/spec/go.hozo` の `Requirement.GO_REQ16`（生成する名前は、当たらない））
type PublicName struct {
    Name   string                                 // Go の名前
    Kind   PublicKind                             // PublicType / PublicArm / PublicEffect / PublicClassify / PublicCase / PublicClassifyFunc / PublicCases /
                                                  // PublicStateUnit / PublicOps / PublicNew / PublicLeaves / PublicSeams / PublicDep
    Decl   string                                 // その名前を生んだ宣言の FQN（状態の単位なら、状態か状態の分類）。診断の位置に使う。Ops、New、Leaves、Seams と、別の名前空間の口なら ""
    Detail string                                 // PublicArm ならアーム名、PublicCase ならケース名、PublicDep なら名前空間の FQN
    What   string                                 // その名前を生んだものの、診断のメッセージ用の言い方（`model store.Schema`、`インターフェース Ops`）
}
func PublicNames(view *ir.View) []PublicName      // 出力 (U, N) の定義のパッケージの公開の名前のすべて。当たる名前も、そのまま二つ返す

// テストのパッケージの、基底の公開の名前（同「単体テストの口」の「テストのパッケージ」）
type TestName struct {
    Name string                                   // Go の名前
    Decl string                                   // その名前を生んだ宣言の FQN（葉の op か、分類）。診断の位置に使う。まとめの LeafCases と RunLeaves なら ""
    What string                                   // その名前を生んだものの、診断のメッセージ用の言い方（`op server.newSession のケースの口 NewSessionCases`）
}
func PublicTestNames(view *ir.View) []TestName    // 出力 (U, N) の、テストのパッケージに、基底が出す公開の名前のすべて。口も、にせものも、ない出力では、空
func TestFakeNames(view *ir.View) []TestName      // そのうち、fakes.go の名前: にせものの型（New の引数の順）、Fakes、NewOps。fakes.go を持たない出力では、空
func TestKitOf(view *ir.View) (*TestKit, error)   // 出力 (U, N) の、テストのにせものと、テストの中の組み立ての形（`plugins/go/spec/go.hozo` の `Requirement.GO_REQ13`（テストのにせもの））。module のない出力の Layout は nil で、そのときは、TestKit と一緒に、ErrNoModule を返す
type TestKit struct {
    Namespace, Dir string                         // 出力する名前空間と、Dir(U, N)
    Shape  *Shape                                 // その出力の、op と口（別の単位の出力なら、その単位の in を省いたものとして求めた形）
    Layout *Layout                                // その出力の置き場
    Blocked string                                // テストの中の組み立てを、作れない理由（作れるなら ""）。作れない出力は、fakes.go を持たない
    Params []KitParam                             // New の引数ごとの、NewOps が渡すもの（New の引数の順）
    Reals  []KitReal                              // NewOps が、f の後ろに取る、人が書いたもの
}
func (k *TestKit) HasFakes() bool                 // fakes.go を持つか
func (k *TestKit) Fakes() []KitParam              // にせものの型を持つ Param（本物を通す出力を除く）
type KitParam struct {
    Kind  KitKind                                 // KitLeaves、KitState、KitClassify、KitExternal、KitUnit（本物を通す、別の名前空間の出力）、KitSeams
    Param, Field string                           // New の引数の名前と、Fakes のフィールドの名前（フィールドがなければ ""）
    FQN   string                                  // 状態、分類、別の名前空間の FQN
    Fake  string                                  // にせものの型の名前（KitUnit なら ""）
    Unit  *TestKit                                // KitUnit のとき、本物を通す出力
    Entry bool                                    // KitExternal が、通す出力のある名前空間の、入口の op の並びか（`plugins/go/spec/go.hozo` の `Requirement.GO_REQ13`（テストのにせもの）の「別の名前空間」）
}
func ThrowSources(view *ir.View, kit *TestKit, entry string) []ThrowSource   // view の出力の入口 entry の、例外の出どころ（View.entries の、その入口の sources の順）を、kit のにせものに当てたもの（`plugins/go/spec/go.hozo` の `Requirement.GO_REQ13`（テストのにせもの）の「求めるケースを、にせものに当てる」）。入口が View.entries になければ nil
func CaughtSources(view *ir.View, kit *TestKit, entry string) []ThrowSource  // 同じ入口の、受ける道（View.entries の caught の順）
type ThrowSource struct {
    Exception string                              // 例外の FQN（受ける道なら、受けられる例外）
    Kind  ir.EntrySourceKind                      // 出どころの種類（plugins/language/docs/ir.md「その名前空間から見た IR」の EntrySource.kind）
    Label, Ident string                           // テストの名前の <出どころ> と、口のメソッドの名前の、出どころの部分
    Made  bool                                    // Hozo が、ケースを作れるか
    Steps []FakeStep                              // 作れるとき、正常のケースの用意の後に、にせものに言うこと（順に）
    Why   string                                  // 作れないとき、その理由
}
type FakeStep struct {
    Path []string                                 // 入口の出力の Fakes から、にせもの（のフィールド）までの、フィールドの名前
    Verb StepVerb                                 // StepThrows、StepReturnsNone、StepReturnsBool、StepIs
    Exception string; Bool bool; Classify, Case string   // 種類ごとの中身
}
type KitReal struct {
    Name string                                   // NewOps の引数の名前（import の名前は、書く側が避ける）
    Kind KitKind                                  // KitLeaves か KitClassify
    Namespace, Classify string                    // その口を持つ出力の名前空間と、分類の FQN（葉なら ""）
}
func TestMap(path, src string) ([]plugin.RequiredTest, error)   // 整形した後の Go のソース src（置き場は path）の、走らせる関数の中のテスト（`plugins/go/spec/go.hozo` の `Requirement.GO_REQ12`（単体テストの口）の「テストの対応表」）。行の順。約束の形でない t.Run があれば error
func ReadCoverProfile(content string) (profile *CoverProfile, recognized bool, err error)   // go test -coverprofile の形を読む（同「カバレッジを読む」）。頭の行が違えば recognized が false
func (p *CoverProfile) Lines(name string) (lines [][2]int, measured bool)   // <import パス>/<ファイル名> の、実行された行の範囲。一行もなければ measured が false
```

- `HomeOf` が返す、別の単位の出力の `HasInner` と `DefDir` / `DefPath` / `DefName` は、その単位の `in` を省いたものとして求めた値（`View` は、ほかの単位の `in` を持たない）。別の名前空間の型を import するのは、型のパッケージ（`Layout` の `TypesDir` / `TypesPath`。`HasTypes` が偽なら、入口と同じ）で、それは、名前空間の宣言だけから決まる（`in` に依らない）ので、import には効かない。
- `Param.Type` は、定義のパッケージの中での書き方。別の名前空間の分類の述語（`<C>Cases`）は修飾なしの名前で、書く側が `Imports.Qualifier` で修飾する。
- 継ぎ目を宣言した相乗りは、`ShapeOf(view).Seams` のうち `Transpiler` が自分の名前のものについて、メソッドを出す。基底も同じ値から `Seams` を出すので、二つは合う。
- 状態の単位を満たす型を出す相乗り（`go-sqlite`）は、`ShapeOf(view).States` の `Builtins`、`Reads`、`Effects` から、単位のメソッドの並びを、`ReadSignature`、`EffectSignature`、`BuiltinSignature` から、その形を求める。メソッドの名前は、`read` と効果が `MethodName(<FQN>)`、形で決まる命令が `BuiltinMethod(<操作>)`。N の `read` と効果は、どれも、ちょうど一つの単位の `Reads` / `Effects` にある（`read` は `Read.state` の単位、効果は宛先の単位。`plugins/go/spec/go.hozo` の `Requirement.GO_REQ7`（実装を受け取る口）の「状態の単位」の「効果の宛先の単位」）ので、ある `read` か効果がどの単位のメソッドかは、`States` を走査して求める。`Reads` と `Effects` は、単位の対象（`in`）によらず、配線が呼んでいるかにもよらない。`Builtins` だけが、単位の対象の配線が直に呼ぶ操作で決まる。
- op のメソッドは、どれも、最初に `ctx` を取り、最後に `error` を返す（`plugins/go/spec/go.hozo` の `Requirement.GO_REQ6`（op の形））。op を呼ぶ相乗りは、op ごとに確かめずに、`ctx` を渡し、`error` を受ける。これまでの `OpShape.Ctx` / `OpShape.Err`（op ごとに、取るか、返すか）は、いつも真なので、なくした。
- op の置き場（`OpShape.Place`）は三つだけで、状態の単位に op のメソッドはない: `Shape.Leaves` は、置き場が `Leaf` の op のすべて。これまでの、状態の単位の `Queries` / `Commands`、`Shape.Shared`（`SharedState`）、`OpShape.Unit`、置き場 `StateCommand` / `SharedCommand` / `StateQuery` / `SharedQuery`、`PublicShared` は、なくした（決定 GO_ADR21）。
- 例外の値を作るか読む相乗り（`go-http`、`go-cli`、サンプルの `go-ratelimit`）は、例外の構造体のフィールドを、`Exception.params` の順に、`FieldName(<引数名>)` で求める（型は `GoType(<引数の型>)`、タグは `json:"<引数名>"`、省略可能なら `,omitempty`）。引数のない例外は `struct{}`。値を一つに包むフィールド `Value` は、もうない。
- これまでの `Resolver`（複製した型をローカルにする判断）はなくした。別の名前空間の型は、いつも置き場の入口のパッケージ。
- 当たる名前（GO_REQ16）と import の循環（GO_REQ17）を見つけるのは基底のプラグイン（`plugins/go/internal/gobase`）で、このパッケージは、当たらない前提で名前を返す。
- `PublicNames` は、`plugins/go/spec/go.hozo` の `Requirement.GO_REQ16`（生成する名前は、当たらない）が並べる、定義のパッケージの公開の名前の、ただ一つの写し。並びは、N の宣言順（宣言ごとに、型、アームを包む型。分類は、列挙の型、ケースの定数、判定関数、述語のインターフェース）、状態の単位（宣言順）、`Ops`、`New`、`Leaves`、`Seams`、別の名前空間の口（FQN の辞書順）。基底は、この一覧の中で名前が当たれば GO_REQ16 を返す。入口か定義のパッケージに公開の名前を足す相乗り（`go-sqlite` の GOSQL_REQ14、`go-http` の GOHTTP_REQ11、サンプルの `go-ratelimit` の GORATE-2）は、自分の名前がこの一覧の名前と当たるかを確かめる（入口のパッケージは、定義のすべての名前を再公開するので、どちらに足す名前も、当たる相手はこの一覧）。一覧を自分で書き写さない。
- `PublicTestNames` は、テストのパッケージの、基底の公開の名前（`plugins/go/spec/go.hozo` の `Requirement.GO_REQ12`（単体テストの口）: `LeafCases`、`RunLeaves`、葉ごとの `<Op>Cases` と `<Op>Case`、分類ごとの `<C>Examples` と `Run<C>`。同「テストのにせもの」: にせものの型、`Fakes`、`NewOps`）の、ただ一つの写し。基底は、この一覧の中で名前が当たれば GO_REQ16 を返す。テストのパッケージにファイルを足す相乗り（`go-http` の GOHTTP_REQ14）は、自分の名前が、この一覧の名前と当たるかを確かめる。空かどうかは、基底が、テストのパッケージを作るかどうか。
- `TestKitOf` は、テストのにせものと、テストの中の組み立て（`plugins/go/spec/go.hozo` の `Requirement.GO_REQ13`（テストのにせもの））の、ただ一つの写し。基底は、ここから `fakes.go` を作り、組み立てを使う相乗り（`go-http` の `RunHTTP`）は、同じ値から、`Fakes` のフィールドの名前と、`NewOps` の引数を求める。別の単位の出力の形は、`HomeOf` と同じに、その単位の `in` を省いたものとして求める。

## `plugins/go/runtime`（外へ出す）

パッケージ `runtime` の説明（`plugins/go/runtime/doc.go`）と `plugins/go-valid/spec/go-valid.hozo` の `Requirement.GOVALID_REQ6`、`plugins/go-sqlite/spec/go-sqlite.hozo` の `Requirement.GOSQL_REQ8`。`MissingError` はなくした。公開の名前はここに並べたものがすべて。

```go
type Effect string                                // 効果の名前（FQN）
type Exception interface { error; HozoException() string }   // 生成した例外の型が満たす
type ClassificationError struct { Classify string; Hits []string }   // 分類の判定の誤り。Error() を持つ
type CaseError struct { Effect, Param, Classify string; Want []string; Got string }   // 効果の入口の確かめの失敗（仕様の例外ではない）。Error() を持つ
type Violation struct { Path, Constraint string } // 制約への違反一つ。String() を持つ（go-valid）
type ValidationError struct { Violations []Violation }   // Validate が返す誤り。Error() を持つ（go-valid）
func CheckFormat(name, v string) bool             // valid.format(name) の四つの形式（`plugins/valid/spec/valid.hozo` の `Constraint.VALID_REQ2`）の、Go の実装
type DBTxKey struct { DB *sql.DB }                // ctx が運ぶ DB のトランザクション（*sql.Tx）の鍵。DB ごとに一つ（go-sqlite）

// 基底の型の値の、JSON の読み書き（plugins/go/spec/go.hozo の Requirement.GO_REQ5（JSON の表））
func MarshalJSON(v any) ([]byte, error)
func UnmarshalJSON(data []byte, dst any) error
type JSONArm struct { Type reflect.Type; Keys []string; Tag, Value string; Wrap bool }
type JSONConst struct { At int; Key, Value string }
func RegisterJSONUnion(union reflect.Type, arms []JSONArm)
func RegisterJSONConsts(model reflect.Type, consts []JSONConst)
func RegisterJSONScalar(scalar, base reflect.Type)
```

- `DBTxKey` は、`go-sqlite` の出力（`db.go`）が、`@db.transaction` のトランザクションを `ctx` に置き、引くときの鍵: `context.WithValue(ctx, runtime.DBTxKey{DB: db}, tx)` と `ctx.Value(runtime.DBTxKey{DB: db}).(*sql.Tx)`。型を、出力のパッケージごとでなく、ここに一つ置くのは、同じ `*sql.DB` を使う、すべての名前空間の出力が、同じ鍵でトランザクションを見つけるため（`plugins/go-sqlite/spec/go-sqlite.hozo` の `Requirement.GOSQL_REQ8` の「鍵を `runtime` に置く理由」）。関数は持たない: 始め方と終わり方は、`go-sqlite` の出力の補助（`dbTransaction`、`Conn`）にある。
- 依存は、標準ライブラリだけ（`docs/packages.md`「依存の向き」の表の `plugins/go/runtime` は「—」）。`DBTxKey` のために `database/sql` を import する。ドライバは import しない。
