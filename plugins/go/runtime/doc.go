// Package runtime は、hozoc が生成した Go のコードが import する型と関数を持つ（決定 GO_ADR63。持ち主は、このパッケージ）。
//
// Violation、ValidationError、CheckFormat の形は plugins/go-valid/spec/go-valid.hozo の Requirement.GOVALID_REQ6、DBTxKey は plugins/go-sqlite/spec/go-sqlite.hozo の Requirement.GOSQL_REQ8。
// 生成したコードのヘッダに書く版（plugins/go/spec/go.hozo の Requirement.GO_REQ2 の「ファイル」）と合わせて互換を保つので、API を変えるときは
// そちらも見る。標準ライブラリにだけ依存する（docs/packages.md「依存の向き」）。
//
// # Go の基底の出力が使うもの
//
// 生成したコードが import する `github.com/mew-ton/hozo/plugins/go/runtime`。基底の出力が使うのは、次のものと、核の型 `date`・`time` の値の型（下の表）。
//
//	type Effect string
//	type Exception interface { error; HozoException() string }
//	type ClassificationError struct { Classify string; Hits []string }   // 分類の誤り（判定関数と、型で決まる分類の match が返す）。Error() を持つ
//	type CaseError struct { Effect, Param, Classify string; Want []string; Got string }   // 効果の入口の確かめの失敗（plugins/go/spec/go.hozo の Requirement.GO_REQ7 の「効果の入口の確かめ」）。Error() を持つ
//	type PredicateMismatchError struct { Classify, Case string }   // 述語の食い違い（plugins/go/spec/go.hozo の Requirement.GO_REQ8 の「絞り込んだ値」の「述語が、宣言と食い違うケースを返したとき」）。MustNarrow と MustNarrowTo の、panic の値。Error() を持つ
//	func MustNarrow(ok bool, classify, cases string)   // 述語で決まる分類のアームの頭の確かめ: ok が偽なら、*PredicateMismatchError で panic する
//	func MustNarrowTo[T any](v any, classify, cases string)   // 同じ確かめ: v が、union のアームの Go の型 T の値でなければ、panic する
//	func PresentList[S ~[]E, E any](xs S) S                  // 省略可能でない配列の値を、省略可能な位置に置く値にする: nil を、長さ 0 の nil でないスライスにする
//	func PresentIndex[M ~map[K]V, K comparable, V any](m M) M // 同じことを、インデックスの model のマップに（nil を、空の nil でないマップに）
//
// 値の JSON の読み書き（plugins/go/spec/go.hozo の Requirement.GO_REQ5。形の約束は plugins/language/spec/language.hozo の
// language.contracts.Base）。基底の型の値を、JSON で読み書きする者（HTTP の本文、IR の受け渡し）は、encoding/json の代わりに、これを呼ぶ。
// 表は、基底が出したパッケージの init が、登録する。UnmarshalJSON は、どの型の値も、約束の読み方で読む: 省略可能でないフィールド
// （タグに omitempty のないフィールド）のキーがない JSON と、nil を持てない Go の型の位置の null は、error（読み方の全体は、
// 同じ要求の「読む側の決まり」）。
//
// JSON を何で読むか（Requirement.GO_REQ5 の「何で読むか」。決定 LANG_ADR167、GO_ADR97）: 読み手は、Go の標準ライブラリの
// encoding/json。UnmarshalJSON は、初めに json.Valid で、JSON として正しいことを確かめ、文字列（キーを含む）、数、真偽、日時の型の値と、
// unknown の値の全体を、encoding/json で読む。構造体、インデックスの model のマップ、union のアームのオブジェクトは、UnmarshalJSON が自分で、キーと
// 値に分ける。文字列の中の、字にならない並び（片方だけのサロゲート、UTF-8 として正しくないバイト）と、入れ子の深さの上限は、
// encoding/json の扱い。同じキーを二度持つオブジェクトは、後の値を読み、前の値は、型で読まずに捨てる（union のアームを決める、
// 印のキーと決め手のキーも。unknown の値の中は、encoding/json が、後の値を残す）。
//
//	func MarshalJSON(v any) ([]byte, error)          // v を JSON にする（書く側の決まりは、Requirement.GO_REQ5 の「書く側の決まり」。決定 GO_ADR95）
//	func UnmarshalJSON(data []byte, dst any) error   // JSON の data を、dst（ポインタ）の指す先に読む。読めない値は、error
//	type JSONArm struct { Type reflect.Type; Keys []string; Tag, Value string; Wrap bool }   // union のアーム一つと、見分け方
//	type JSONConst struct { At int; Key, Value string }                                      // リテラルの型のフィールド一つ
//	func RegisterJSONUnion(union reflect.Type, arms []JSONArm)
//	func RegisterJSONConsts(model reflect.Type, consts []JSONConst)
//	func RegisterJSONScalar(scalar, base reflect.Type)
//	func JSONUnionOf(union reflect.Type) (arms []JSONArm, ok bool)   // 登録した表を読む口（JSON Schema を作る道具など）
//	func JSONConstsOf(model reflect.Type) []JSONConst
//
// テストのにせもの（plugins/go/spec/go.hozo の Requirement.GO_REQ13）が使うのは、次の二つ。`testing` は、import しない。
//
//	type Fake[A, R any] struct { Calls []A; … }    // 値を返すメソッド一つのにせもの
//	func (f *Fake[A, R]) Returns(v R)               // これからの呼び出しが、v を返す（本物は、呼ばない）
//	func (f *Fake[A, R]) Throws(err error)          // これからの呼び出しが、R の零値と、err を返す（本物は、呼ばない）
//	func (f *Fake[A, R]) ReturnsAt(n int, v R)      // n 回目の呼び出しだけが、v を返す
//	func (f *Fake[A, R]) ThrowsAt(n int, err error) // n 回目の呼び出しだけが、R の零値と、err を返す
//	func (f *Fake[A, R]) Call(args A, impl func() (R, error)) (R, error)
//
//	type FakeVoid[A any] struct { Calls []A; … }   // 値を返さないメソッド一つのにせもの
//	func (f *FakeVoid[A]) Returns()                 // これからの呼び出しが、何もせずに、正常に終わる（本物は、呼ばない）
//	func (f *FakeVoid[A]) Throws(err error)         // これからの呼び出しが、err を返す（本物は、呼ばない）
//	func (f *FakeVoid[A]) ReturnsAt(n int)          // n 回目の呼び出しだけが、何もせずに、正常に終わる
//	func (f *FakeVoid[A]) ThrowsAt(n int, err error) // n 回目の呼び出しだけが、err を返す
//	func (f *FakeVoid[A]) Call(args A, impl func() error) error
//
// - `Call` は、生成したコードが呼ぶ: `args` を `Calls` に足し（呼ばれた順）、`Returns` か `Throws` が言われていれば、そのとおりに返す。言われていなくて、`impl` が `nil` でなければ、`impl` を呼んで、その結果を返す。`nil` なら、零値を返す（失敗は、ない）。
// - `Returns` と `Throws` は、後に言った方が、効く。どちらも、すべての呼び出しに、同じ結果を返す。
// - **呼び出しごとに、違う結果を返させるには、`ReturnsAt` と `ThrowsAt`**（`Fake` には、`ReturnsAt(n int, v R)` と `ThrowsAt(n int, err error)`。決定 GO_ADR29）。`n` は、何回目の呼び出しか（1 から数える）。その回だけ、言われた結果を返し、本物は、呼ばない。ほかの回は、`Returns` か `Throws`、どちらも言われていなければ、本物か、零値（今までどおり）。同じ回に、二度言えば、後に言った方が、効く。同じ流れの端を、二度呼ぶ流れ（`try` の外と中。繰り返しの中）で、「一度目は成功、二度目は失敗」を、言うためのもの。
// - 零値のまま、使える。同時に呼ばれることは、守らない（テストの中で、一つの流れが呼ぶためのもの）。
//
// - 核の型 `date` と `time` の値の型も、ここに置く（plugins/go/spec/go.hozo の Requirement.GO_REQ4）。どちらも、時刻帯を持たず、`==` で比べられ、`encoding/json` では、文字列になる（`MarshalText` / `UnmarshalText`）。
//
//	| 型 | 核の型 | 零値 | 文字列の形 | 作る・読む | 取り出す |
//	|---|---|---|---|---|---|
//	| `Date` | `date` | `0001-01-01` | `2006-01-02` | `NewDate(年, 月, 日)`、`DateOf(time.Time)`、`ParseDate(文字列)` | `Year` / `Month` / `Day`、`In(時刻帯)`（その日の 0 時）、`Compare`、`String` |
//	| `TimeOfDay` | `time` | `00:00:00` | `15:04:05`。秒より細かい部分は、末尾の 0 を除いた小数部（読むときは、0〜9 桁） | `NewTimeOfDay(時, 分, 秒, ナノ秒)`、`TimeOfDayOf(time.Time)`、`ParseTimeOfDay(文字列)` | `Hour` / `Minute` / `Second` / `Nanosecond`、`SinceMidnight`、`Compare`、`String`、`Fixed`（小数部を、いつも 9 桁で書く） |
//
// - `Effect` と `Exception` は `types.go`、`ClassificationError` は `classify.go` と `wiring.go` が使う。`MustNarrow` と `MustNarrowTo` は、`wiring.go` の、述語で決まる分類のアームの頭が使う（決定 GO_ADR92）。`CaseError` は、`states.go` の、入口の確かめが使う: `Effect` は効果の FQN、`Param` は引数の名前、`Classify` は分類の FQN、`Want` は、引数の型が言うケース（型に書かれた順）、`Got` は、判定関数が返したケース。仕様の例外ではない（`Exception` を満たさない）。`ops.go` と `states.go` が `runtime` を import するのは、関数の引数か戻り値に、`date` か `time` があるときと、`states.go` が、入口の確かめを持つとき。
// - `MissingError` はなくした（plugins/go/spec/go.hozo の Requirement.GO_REQ7）。
// - `runtime` には、標準の相乗りが使う型も置く: `Violation`、`ValidationError`、`CheckFormat` は `go-valid` のもの（持ち主は plugins/go-valid/spec/go-valid.hozo の Requirement.GOVALID_REQ6）。`DBTxKey`（`ctx` が運ぶ DB のトランザクションの鍵。`struct { DB *sql.DB }`）は `go-sqlite` のもの（持ち主は plugins/go-sqlite/spec/go-sqlite.hozo の Requirement.GOSQL_REQ8）。Go の出力が import するライブラリを一つにするため。`DBTxKey` は、それに加えて、同じ DB を使う二つの名前空間の出力が、同じ鍵を使うため（出力のパッケージごとの型では、共有できない）。
// - API を変えるときは、生成したコードのヘッダに書く版（plugins/go/spec/go.hozo の Requirement.GO_REQ2 の「ファイル」）と合わせて互換を保つ。
package runtime
