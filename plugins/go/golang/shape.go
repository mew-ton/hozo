package golang

import (
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// Place は op の実装配置（GO_REQ7）。状態操作は read / effect に属するため op の配置は 3 通り。
type Place int

const (
	// Wiring は単位対象の配線（生成された wiring.go）。
	Wiring Place = iota + 1
	// Never は never op（ops.go に例外返却のみ生成）。
	Never
	// Leaf は葉および単位対象外の配線（Leaves で実装。Op.carried があっても変わらない）。
	Leaf
)

// Shape は出力 (U, N) の op・状態単位・分類・他名前空間依存・継ぎ目・New 引数の構成（GO_REQ1 / GO_REQ7 / GO_REQ10）。
type Shape struct {
	// Ops は単位対象の op と、それらから呼ばれる単位対象外の自名前空間 op（宣言順）。
	Ops []OpShape
	// Leaves は Leaves インターフェースのメソッドとなる op FQN（宣言順）。
	Leaves []string
	// States は基底状態と述語状態分類の状態単位一覧（宣言順）。
	States []StateUnit
	// Classify は New が述語を受け取る値分類・op 分類の FQN（辞書順、他名前空間含む）。
	Classify []string
	// Deps は配線が呼ぶ他名前空間依存一覧（FQN 辞書順）。
	Deps []Dep
	// Seams は Seams インターフェースのメソッド一覧（op 宣言順→デコレータ記述順）。
	Seams []Seam
	// Ambient は Ambient インターフェースのメソッド一覧（FQN 辞書順）。
	Ambient []AmbientRead
	// New は New の引数・ops 構造体フィールド一覧（leaves→状態単位→分類→他名前空間→ambient→seams）。
	New []Param
}

// OpShape は op 1 件のメソッド構成（GO_REQ6 / GO_REQ7 / GO_REQ10）。
type OpShape struct {
	FQN, Method string
	Exported    bool
	Place       Place
	// Seams は継ぎ目デコレータの FQN（記述順、先頭が最外層）。
	Seams []string
	// Layers は op を包む全デコレータ層（継ぎ目 + 本体付き、記述順: GO_REQ11）。
	Layers []Layer
	// Body は包む層を持つ Wiring / Never op の本体メソッド名。
	Body string
	// Calls は Leaves メソッドが `<Op>Calls` を受け取るか（単位対象の非 extern 葉で Op.calls 非空: GO_REQ7）。
	Calls bool
}

// Layer は op を包むデコレータ 1 層（GO_REQ10 / GO_REQ11）。
type Layer struct {
	Decorator string
	Bodied    bool
	Method    string
	Args      []ir.Arg
}

// StateUnit は状態単位インターフェース `<State>State` の構成（GO_REQ7）。
type StateUnit struct {
	FQN, TypeName, Param string
	Shape                string
	// Builtins は配線が直接呼ぶ組み込み効果操作（post / put / delete の順）。
	Builtins []string
	// Reads はこの状態を読む N の全 read（呼び出し有無を問わず宣言順）。
	Reads []string
	// Effects はこの単位宛ての N の全効果（呼び出し有無を問わず宣言順）。
	Effects []string
	// Predicates は状態分類の述語ケース名（宣言順）。
	Predicates []string
}

// Dep は他名前空間依存 `<M>Ops`（GO_REQ7）。
type Dep struct {
	Namespace, TypeName, Param string
	Ops                        []string
}

// Seam は継ぎ目メソッド 1 件（GO_REQ10）。
type Seam struct {
	Op, Decorator, Transpiler, Method string
}

// Param は New の引数 1 件（他名前空間の `<C>Cases` は出力時に Imports.Qualifier で修飾する）。
type Param struct {
	Name, Type string
}

// ShapeOf は view から出力 (U, N) の Shape を組み立てる。
func ShapeOf(view *ir.View) *Shape {
	if view == nil {
		return &Shape{}
	}
	return shapeOf(&view.Program, view.Viewer, fileSet(view.Files), view.Config.Seams)
}
