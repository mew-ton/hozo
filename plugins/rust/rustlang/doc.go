// Package rustlang は、Rust の基底のトランスパイラ rust の、名前と置き場の規則の写し（決定 RUST_ADR5）。基底 rust（plugins/rust/internal/rustbase）と、
// それに相乗りするトランスパイラが、同じ関数で、基底の出力の名前と置き場を求める（plugins/language/spec/plugin-protocol.hozo「相乗りが基底の形を
// 知る方法」）。規則の持ち主は plugins/rust/spec/rust.hozo で、関数ごとに、どの要求のどの見出しを写したかを、コメントに書く。
// import してよいのは、マニフェストの requires に rust を書いたプラグイン（docs/packages.md「依存の向き」）。
//
// 公開の関数と型は、次で、すべて。
//
//	// 名前（Requirement.RUST_REQ3（名前））
//	func Words(name string) []string                  // 語に切る（`HTTPServer` は `HTTP` と `Server`）
//	func TypeForm(name string) string                 // 型の形（`userId` → `UserId`）
//	func FuncForm(name string) string                 // 関数の形（`checkPassword` → `check_password`）
//	func ConstForm(name string) string                // 定数の形（`createUser` → `CREATE_USER`）
//	func Ident(name string) string                    // フィールド、引数、メソッドの名前: 関数の形。予約語なら末尾に _
//	func IsKeyword(name string) bool                  // Rust の予約語か（同「予約語」）
//	func IsPrelude(name string) bool                  // 基底のファイルが修飾なしで書く、Rust が初めから見せている名前か（Requirement.RUST_REQ16）
//	func TypeName(fqn, namespace string) string       // 宣言の型の名前（修飾なし）。namespace は宣言した名前空間。合成 model の連結を含む
//	func EffectConst(fqn string) string               // 効果の定数（EFFECT_CREATE_USER）
//	func StateUnitName(stateOrClassify string) string // 状態の単位の trait（UsersState）
//	func CheckedUnitName(stateOrClassify string) string // 入口の確かめを持つ単位を包む型（CheckedUsersState）
//	func DraftName(typeName string) string            // model の下書きの構造体（UserDraft）
//	func ClassifyFunc(fqn string) string              // 分類の判定の関数（classify_warranty_kind）
//	func CasesName(typeName string) string            // 分類の述語の trait（<C>Cases）
//	func DepName(namespace string) (trait, param string) // 別の名前空間の口（StoreOps）と、Impl::new の引数の名前の元（store。当たれば、基底が _ を足す）
//	func SeamMethod(opName, decorator string) string  // 継ぎ目のメソッド（login_rate_limited）
//	func BodyMethod(opName string) string             // 継ぎ目を持つ op の中身のメソッド（login_body）
//	func RustString(s string) string                  // Rust の文字列リテラル（Requirement.RUST_REQ8（配線の本体）の「値」）
//	const OpsTrait, LeavesTrait, SeamsTrait, ImplType // 基底が決めた名前 Ops、Leaves、Seams、Impl（Requirement.RUST_REQ7（実装を受け取る口））
//
//	// 置き場（Requirement.RUST_REQ2（配置）の「モジュールとパス」「ファイル」「相乗りのファイル」）
//	const OptionSourceDir, OptionCrate, DefaultSourceDir // オプション source_dir と crate と、source_dir の既定の値 src
//	var Options []string                              // オプションのキーのすべて（Requirement.RUST_REQ19）
//	var BaseModules []string                          // 基底のファイルのモジュールの名前（classify、ops、states、types、wiring）
//	func IsBaseOrTestModule(name string) bool         // 基底のファイル（BaseModules）か、テストのモジュール（TestModule）の名前か
//	const AmbientModule                               // 人が ambient の型を書く、クレートのルートのモジュール ambient（Requirement.RUST_REQ4（型）の「ambient の型」）
//	func AmbientPath(namespace, typeName string) string // ambient の型の、人が書く置き場のパス（crate::ambient::hozo::analyzer::Tree）
//	func IsReservedCrate(name string) bool            // 基底が予約しているクレートの名前（基底のファイルが完全なパスの頭に書く）か（Requirement.RUST_REQ17）
//	func SourceDirOf(cfg ir.NamespaceConfig) (dir string, raw any, ok bool) // 出力の設定の source_dir（整えたもの）。使えない値なら ok は偽
//	func ModulesOf(sourceDir, dir string) ([]string, bool) // 出力先 dir の、source_dir より下のモジュールの名前
//	func ModuleNameProblem(name string) string        // ディレクトリの名前が、モジュールの名前にできない理由。できれば ""
//	func CrateNameProblem(name string) string         // オプション crate にできない理由。できれば ""
//	func CrateOf(cfg ir.NamespaceConfig) (name string, raw any, ok bool, why string) // 出力の設定の crate。書かれていなければ ""。使えない値なら ok は偽
//	type Layout struct{ … }                           // 一つの出力 (U, N) の置き場: Namespace、Config、Dir、SourceDir、Modules、Crate、Project
//	func LayoutOf(view *ir.View) (*Layout, error)     // この View の出力の置き場。作れなければ *Error（RUST_REQ20）。使えない crate（RUST_REQ20）と名前の誤り（RUST_REQ17）は、置き場と一緒に返す
//	func HomeOf(view *ir.View, namespace string) (*Layout, error) // view の単位から見た、別の名前空間の型の置き場（main/spec/config.hozo「型の置き場」）
//	func HomeOfDecl(view *ir.View, namespace string, d ir.Decl) (*Layout, error) // 宣言 d の型の置き場: 別のプロジェクトから読んだ宣言なら、相手の単位の出力（決定 RUST_ADR84）。そうでなければ HomeOf
//	func (*Layout) Path() string                      // 自分のクレートの中から書く、出力のパス（crate::generated::shop）
//	func (*Layout) PathFrom(from *Layout) (string, error) // 出力 from のファイルから書く、この出力のパス（別のクレートなら <crate>::…）。書けなければ *Error（RUST_REQ20）
//	func PiggybackModule(transpiler string) string    // 相乗りのモジュールの名前（rust-http → rust_http）
//	func (*Layout) PiggybackFile(transpiler string) string // 相乗りのファイルのパス（<Dir>/rust_http.rs）
//	type Error struct{ Code, Message string }         // 設定から置き場を作れないこと。Code は、基底が返すエラーコード
//	func Errors(err error) []*Error                   // err に含まれる *Error（errors.Join したものを、並びのまま）
//	var ErrNoHome error                               // 型の置き場がない（hozoc の CFG_REQ15 が通したはずの形）
//
//	// 型（Requirement.RUST_REQ4（型）の表）
//	func CoreType(name ir.CoreName) string            // 核の型の Rust の型
//	type Types struct{ … }                            // 一つの出力のファイルから、型を書く道具
//	func NewTypes(view *ir.View, own *Layout) *Types
//	func (*Types) Ref(fqn string) (string, error)     // 宣言の型の書き方: N の型は修飾なし、別の名前空間の型は完全なパス
//	func (*Types) Module(namespace string) (string, error) // 名前空間の、型の置き場の出力のパス（N なら own の Path）
//	func (*Types) Home(fqn string) (*Layout, error)   // 宣言の型の置き場（N の宣言なら own。別のプロジェクトから読んだ宣言なら、相手の単位の出力）
//	func (*Types) ModuleOf(fqn string) (string, error) // 宣言の、型の置き場の出力のパス（述語で決まる分類の、判定の関数を指す）
//	func (*Types) Type(t ir.Type) (string, error)     // 型の書き方（Option、Vec、case の of）。リテラルの型と never は、書けない（誤り）
//	func (*Types) Qualified() *Types                  // N の型も、完全なパスで書く道具（テストのモジュールのファイル）
//
//	// テスト（Requirement.RUST_REQ12（単体テストの口）の「テストのモジュール」「テストの対応表」）
//	const TestModule                                  // テストのモジュールの名前 testkit
//	func (*Layout) TestDir() string                   // テストのモジュールのディレクトリ（<Dir>/testkit）
//	func TestMap(file, content string) ([]plugin.RequiredTest, error) // 出したファイルのテキストから、テストの対応表のテストを作る
package rustlang
