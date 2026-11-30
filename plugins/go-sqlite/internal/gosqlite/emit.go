package gosqlite

import (
	"errors"
	"fmt"
	"path"

	"github.com/mew-ton/hozo/plugins/db/dbvocab"
	"github.com/mew-ton/hozo/plugins/go/golang"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// エラーコード: 断る要求（plugins/go-sqlite/spec/go-sqlite.hozo の Requirement.GOSQL_REQ13〜GOSQL_REQ21）と、warning で知らせる要求（GOSQL_REQ22）の
// ケースの名前。
// 前の ID（GOSQL-3 の形）との対応は、plugins/go-sqlite/docs/plugin-go-sqlite.md「前の ID」。
// 重さが warning の例外のコード（GOSQL_REQ22）は、応答の warnings の要素の code で返す（plugins/language/docs/plugin-protocol.md「emit」）。
const (
	codeSQLColumn      = "GOSQL_REQ13" // どのしまい方でも列にできない型のフィールドがある
	codeSQLCollision   = "GOSQL_REQ14" // 公開の名前が当たる
	codeSQLOption      = "GOSQL_REQ15" // [emit.options.go-sqlite] に知らないキーがある
	codeSQLStorage     = "GOSQL_REQ16" // フィールドが、しまい方のデコレータを、ちょうど一つ持たない
	codeSQLFit         = "GOSQL_REQ17" // しまい方が、フィールドの型に合わない
	codeSQLLatest      = "GOSQL_REQ18" // @db.latest の列のしまい方が、@db.datetime / @db.date / @db.time / @db.int / @db.float のどれでもない
	codeSQLTransaction = "GOSQL_REQ19" // op に @db.transaction が付いているのに、N に表の状態が一つもない
	codeSQLThrows      = "GOSQL_REQ20" // db のデコレータで中身を作る効果の throws に、@db.conflict が名指ししていない例外がある
	codeSQLLiteral     = "GOSQL_REQ21" // リテラルの型のフィールドを持つ model を中に持つ型のフィールドがある
	codeSQLNoTables    = "GOSQL_REQ22" // warning: N に、表の状態が一つもない
)

// 出力で名指しする、db の語彙のデコレータの FQN（語彙の持ち主は plugins/db/dbvocab）。
const (
	decoratorFind        = dbvocab.Find
	decoratorInsert      = dbvocab.Insert
	decoratorUpdate      = dbvocab.Update
	decoratorDelete      = dbvocab.Delete
	decoratorConflict    = dbvocab.Conflict
	decoratorTransaction = dbvocab.Transaction
)

// Emit は、要求の View の出力 (U, N) の db.go を作る（plugins/go-sqlite/spec/go-sqlite.hozo）。読むのは、要求だけ（ファイルも、環境変数も、読まない）。
// 診断があれば、ファイルは返さない。誤り（error）を返すのは、利用者の仕様の誤りではないとき（View が欠けている、生成したコードを
// 整形できない、型の置き場がない）で、プラグインは終了コード 1 で終わる。
func Emit(req *sdk.TranspileRequest) (*plugin.TranspilerResult, error) {
	view := req.View
	if view == nil || view.Program.Namespace(view.Viewer) == nil {
		viewer := ""
		if view != nil {
			viewer = view.Viewer
		}
		return nil, fmt.Errorf("emit: View に、名前空間 %q の Program がない", viewer)
	}
	e := &emitter{view: view, p: &view.Program, ns: view.Program.Namespace(view.Viewer)}
	e.prepare()

	// GOSQL_REQ15: オプションはない
	var none struct{}
	unknown, err := sdk.Options(req, &none)
	if err != nil {
		e.errorf(codeSQLOption, "", "[emit.options.go-sqlite] を読めない: %v", err)
	}
	for _, key := range unknown {
		e.errorf(codeSQLOption, "", "%d 番目の [[emit]] の [emit.options.go-sqlite] に、知らないキー %s がある（go-sqlite にオプションはない）", int(view.Config.Index), key)
	}

	// db の語彙の、書いたものの整合の検査（DB_REQ*。plugins/db/docs/plugin-db.md「診断」）は、語彙のプラグイン db が、先に断る。その検査を
	// 通っていない仕様を受け取ったら、診断にせず、誤りで終わる（plugins/go-sqlite/docs/plugin-go-sqlite.md「診断」）
	e.vocab = dbvocab.ReadNamespace(e.p, view.Viewer)
	if errs := e.vocab.Errors; len(errs) > 0 {
		return nil, fmt.Errorf("emit: db の語彙の検査（%s）を通っていない仕様を受け取った: %s", errs[0].Code, errs[0].Message)
	}
	marked := e.collectTables()
	e.collectReads()
	e.collectEffects()
	e.collectSeams()
	if marked == 0 {
		// 表の状態が一つもない。継ぎ目の実装を出せないので、@db.transaction の付いた op があれば GOSQL_REQ19
		for _, s := range e.seams {
			e.errorf(codeSQLTransaction, s.Op, "op %s に @%s が付いているが、名前空間 %s に @db.table の付いた状態が一つもない（継ぎ目の実装を出す %s がない）",
				s.Op, s.Decorator, view.Viewer, FileName)
		}
		if len(e.errs) == 0 {
			// ファイルを出さず、warning を一つ（plugins/go-sqlite/spec/go-sqlite.hozo の Requirement.GOSQL_REQ22（go-sqlite を並べた単位の名前空間は、表の状態を持つ））
			return &plugin.TranspilerResult{Warnings: []plugin.Warning{{
				Code: ir.Opt(codeSQLNoTables), At: ir.Opt(view.Viewer), Message: fmt.Sprintf("名前空間 %s に @db.table の付いた状態がないので、%s を出していない", view.Viewer, FileName),
			}}}, nil
		}
	}
	e.collectUnits()
	e.checkNames()
	if len(e.errs) > 0 {
		return &plugin.TranspilerResult{Errors: e.errs}, nil
	}

	layout, err := golang.LayoutOf(view)
	if err != nil {
		if errors.Is(err, golang.ErrNoModule) {
			// 基底のオプション module がない。報告するのは基底（GO_REQ22。plugins/go/docs/plugin-go.md「診断」）で、ここは何も出さない
			return &plugin.TranspilerResult{}, nil
		}
		return nil, fmt.Errorf("emit: 名前空間 %s の出力先 %q の import パスを求められない: %w", view.Viewer, view.Config.Dir, err)
	}
	e.layout = layout
	content, err := e.generate()
	if err != nil {
		return nil, err
	}
	return &plugin.TranspilerResult{Files: []plugin.File{{Path: path.Join(layout.Dir, FileName), Content: content}}}, nil
}

// emitter は一つの出力 (U, N) の db.go を作る状態。
type emitter struct {
	view   *ir.View
	layout *golang.Layout
	shape  *golang.Shape
	p      *ir.Program
	ns     *ir.Namespace // N

	declNS map[string]string // 宣言の FQN → 宣言した名前空間

	vocab *dbvocab.Reading // N の、db の語彙の読み解き（表の状態、表の model、read と効果）

	tables  []*table          // 表の状態（宣言順）
	byState map[string]*table // 表の状態の FQN → tables の要素
	models  []*model          // 表の model（表の状態の順。同じ model は一度）
	byModel map[string]*model // model の FQN → models の要素

	reads   map[string]*read   // read の FQN → @db.find / @db.list の言うこと（db のデコレータを持つ read だけ）
	effects map[string]*effect // 効果の FQN → 効果のデコレータの言うこと（db のデコレータを持つ効果だけ）
	seams   []golang.Seam      // このトランスパイラが中身を出す継ぎ目（基底の Seams の並びのまま）
	// allSeams は、基底の Seams のメソッドが、すべて、このトランスパイラのものか（var _ Seams を出すか）。
	allSeams bool
	units    []*unit // 出す型（ファイルの中の順）

	errs []plugin.Diagnostic
}

func (e *emitter) errorf(code, at, format string, args ...any) {
	e.errs = append(e.errs, plugin.Diagnostic{Code: code, At: ir.Opt(at), Message: fmt.Sprintf(format, args...)})
}

// prepare は、View から、生成の間ずっと使う表を作る。
func (e *emitter) prepare() {
	e.shape = golang.ShapeOf(e.view)
	e.declNS = map[string]string{}
	for i := range e.p.Namespaces {
		for _, d := range e.p.Namespaces[i].Decls {
			if d == nil {
				continue
			}
			if _, dup := e.declNS[ir.Base(d).Name]; !dup {
				e.declNS[ir.Base(d).Name] = e.p.Namespaces[i].Name
			}
		}
	}
	e.byState, e.byModel = map[string]*table{}, map[string]*model{}
	e.reads, e.effects = map[string]*read{}, map[string]*effect{}
}

// collectSeams は、このトランスパイラが中身を出す継ぎ目（plugins/go-sqlite/spec/go-sqlite.hozo の Requirement.GOSQL_REQ8（トランザクション） の「対象」）: 基底の Seams の
// メソッド（golang.ShapeOf(view).Seams）のうち、宣言したトランスパイラが go-sqlite のもの（マニフェストが宣言する継ぎ目は
// @db.transaction だけ）。並びは、基底のまま。
func (e *emitter) collectSeams() {
	for _, s := range e.shape.Seams {
		if s.Transpiler == TranspilerName && s.Decorator == decoratorTransaction {
			e.seams = append(e.seams, s)
		}
	}
	e.allSeams = len(e.seams) == len(e.shape.Seams)
}

// short は FQN の最後のセグメント。
func short(fqn string) string {
	for i := len(fqn) - 1; i >= 0; i-- {
		if fqn[i] == '.' {
			return fqn[i+1:]
		}
	}
	return fqn
}

// typeName は宣言 fqn の Go の型の名前（修飾なし）。
func (e *emitter) typeName(fqn string) string { return golang.TypeName(fqn, e.declNS[fqn]) }

// decoratorNames は、適用の並び apps のデコレータの名前を、`@db.find、@db.list` の形でつないだもの。
func decoratorNames(apps []ir.Application) string {
	out := ""
	for i, a := range apps {
		if i > 0 {
			out += "、"
		}
		out += "@" + a.Decorator
	}
	return out
}
