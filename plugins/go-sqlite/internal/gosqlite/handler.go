// Package gosqlite は go-sqlite プラグインの中身（plugins/go-sqlite/spec/go-sqlite.hozo）。
//
// Handler が sdk.Handler を実装し、View（出力ごとに一つ。見る側は出力する名前空間 N）から、N の入口のパッケージの db.go を
// 作る: @db.table の付いた状態（表の状態）ごとの表（Schema、CreateTables）と、基底 go の状態の単位（<状態>State）を満たす型
// （<状態>Table）と、@db.transaction の継ぎ目の実装（DbSeams）。出すものは、付ける先で二つに分かれる（plugins/language/spec/plugin-requirements.hozo
// 「出力を推論しない」）: op 以外（状態、表の model のフィールド、read、効果）は、宣言の全体から中身を作り、デコレータは、宣言が
// 言っていないことだけを言う。op（@db.transaction）は、中身を決めず、前後にトランザクションの始めと終わりを足すだけで、出すコードは
// 型に依らない。基底の形（置き場、名前、型、状態の単位のメソッド、継ぎ目）は、公開の SDK plugins/go/golang で求める。基底の応答は
// 見ない（plugins/language/spec/plugin-protocol.hozo「相乗りが基底の形を知る方法」）。
package gosqlite

import (
	"fmt"

	"github.com/mew-ton/hozo/plugins/language/go/plugin"

	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// TranspilerName は、このプラグインが提供するただ一つのトランスパイラの名前（plugins/go-sqlite/hozo-plugin.toml）。
const TranspilerName = "go-sqlite"

// FileName は、このトランスパイラが、入口のパッケージに置くファイルの名前（plugins/go/spec/go.hozo の Requirement.GO_REQ2 の「相乗りのファイル」）。
const FileName = "db.go"

// Handler は go-sqlite の sdk.Handler。emit と、emit と同じ検査で答える check を実装する。
type Handler struct {
}

var _ sdk.Handler = Handler{}

// Emit は View.viewer の名前空間の db.go を作る（plugins/go-sqlite/spec/go-sqlite.hozo）。診断（GOSQL_REQ*）があれば Files は空で、Errors に
// それを入れる。要求の transpiler が [TranspilerName] でなければ sdk.ErrUnsupported（code "unsupported"）。
func (h Handler) Emit(req *sdk.TranspileRequest) (*plugin.TranspilerResult, error) {
	if req == nil || req.View == nil {
		return nil, fmt.Errorf("emit: request has no view")
	}
	if req.Transpiler != TranspilerName {
		return nil, fmt.Errorf("transpiler %q is not provided by go-sqlite (it provides %q): %w", req.Transpiler, TranspilerName, sdk.ErrUnsupported)
	}
	return Emit(req)
}

// Import は実装しない。
func (Handler) Import(*plugin.ImportRequest) (*plugin.ImportResponse, error) {
	return nil, sdk.ErrUnsupported
}

// Coverage は実装しない（カバレッジを読むのは、基底）。
func (Handler) Coverage(*plugin.CoverageRequest) (*plugin.CoverageResponse, error) {
	return nil, sdk.ErrUnsupported
}
