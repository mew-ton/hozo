package tssql

import (
	"fmt"

	"github.com/mew-ton/hozo/plugins/db/dbvocab"
	"github.com/mew-ton/hozo/plugins/db/sqlite"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
	"github.com/mew-ton/hozo/plugins/ts/tslang"
)

// 診断コード（TSSQL_REQ4〜8・14・15・17・18、warning は TSSQL_REQ9）。
const (
	codeUnion     = "TSSQL_REQ4"  // どのしまい方でも列にできない型（union を中に持つ）のフィールドがある
	codeStorage   = "TSSQL_REQ5"  // フィールドが、しまい方のデコレータを、ちょうど一つ持たない
	codeFit       = "TSSQL_REQ6"  // しまい方が、フィールドの型に合わない
	codeLiteral   = "TSSQL_REQ7"  // リテラルの型のフィールドを持つ model を中に持つ型のフィールドがある
	codeOption    = "TSSQL_REQ8"  // [emit.options.ts-sqlite] に知らないキーがある
	codeNoTables  = "TSSQL_REQ9"  // warning: N に、表の状態が一つもない
	codeLatest    = "TSSQL_REQ14" // @db.latest の列のしまい方が、新しい順に並べられない
	codeThrows    = "TSSQL_REQ15" // db のデコレータで中身を作る効果の throws に、@db.conflict の名指ししない例外がある
	codeAsync     = "TSSQL_REQ17" // @db.transaction の付いた op が非同期
	codeTxNoTable = "TSSQL_REQ18" // @db.transaction の付いた op があるのに、N に表の状態が一つもない
)

// FileName は、出すファイルの名前（TSSQL_REQ1）。
const FileName = "sqlite.ts"

type emitter struct {
	view  *ir.View
	p     *ir.Program
	vocab *dbvocab.Reading
	// stores は、表の model の FQN から、フィールドごとのしまい方（ちょうど一つでなければ nil）。
	stores map[string][]*sqlite.Storage
	// list は、ts-sqlite が宣言したシーム（TSSQL_REQ16）。
	list []seam
	errs []plugin.Diagnostic
}

func (e *emitter) errorf(code, at, format string, args ...any) {
	e.errs = append(e.errs, plugin.Diagnostic{Code: code, At: ir.Opt(at), Message: fmt.Sprintf(format, args...)})
}

// Emit は、出力 (U, N) の sqlite.ts を出す（仕様の誤りでない異常だけ error を返す）。
func Emit(req *sdk.TranspileRequest) (*plugin.TranspilerResult, error) {
	view := req.View
	if view.Program.Namespace(view.Viewer) == nil {
		return nil, fmt.Errorf("emit: View に、名前空間 %q の Program がない", view.Viewer)
	}
	e := &emitter{view: view, p: &view.Program, stores: map[string][]*sqlite.Storage{}}
	var none struct{}
	unknown, err := sdk.Options(req, &none)
	if err != nil {
		e.errorf(codeOption, "", "[emit.options.ts-sqlite] を読めない: %v", err)
	}
	for _, key := range unknown {
		e.errorf(codeOption, "", "%d 番目の [[emit]] の [emit.options.ts-sqlite] に、知らないキー %s がある（ts-sqlite にオプションはない）", int(view.Config.Index), key)
	}
	e.vocab = dbvocab.ReadNamespace(e.p, view.Viewer)
	if errs := e.vocab.Errors; len(errs) > 0 {
		return nil, fmt.Errorf("emit: db の語彙の検査（%s）を通っていない仕様を受け取った: %s", errs[0].Code, errs[0].Message)
	}
	for _, m := range e.vocab.Models {
		e.columns(m)
	}
	e.checkDecls()
	e.list = e.seams()
	async, err := tslang.AsyncOf(view)
	if err != nil {
		return nil, fmt.Errorf("emit: %w", err)
	}
	e.checkSeams(async)
	if len(e.errs) > 0 {
		return &plugin.TranspilerResult{Errors: e.errs}, nil
	}
	if e.vocab.Marked == 0 {
		return &plugin.TranspilerResult{Warnings: []plugin.Warning{{
			Code: ir.Opt(codeNoTables), At: ir.Opt(view.Viewer), Message: fmt.Sprintf("名前空間 %s に @db.table の付いた状態がないので、%s を出していない", view.Viewer, FileName),
		}}}, nil
	}
	content, err := e.render()
	if err != nil {
		return nil, fmt.Errorf("emit: %w", err)
	}
	return &plugin.TranspilerResult{Files: []plugin.File{{Path: view.Config.Dir + "/" + FileName, Content: content}}}, nil
}

// columns は、表の model m のフィールドのしまい方を確かめる（TSSQL_REQ4〜7。条件は go-sqlite の GOSQL_REQ13・16・17・21）。
func (e *emitter) columns(m *dbvocab.Model) {
	stores := make([]*sqlite.Storage, len(m.Decl.Fields))
	for i, f := range m.Decl.Fields {
		found := sqlite.Of(f)
		inner := f.Type
		if o, ok := f.Type.(ir.OptionalType); ok {
			inner = o.Of
		}
		union := sqlite.HasUnion(e.p, inner)
		if union {
			e.errorf(codeUnion, m.Decl.Name, "model %s のフィールド %s の型 %s は、どのしまい方でも列にできない（union と、union を中に持つ型。JSON での union の形を、まだ決めていない）",
				m.Decl.Name, f.Name, ir.Text(f.Type))
		}
		literal := !union && sqlite.HasLiteralField(e.p, inner)
		if literal {
			e.errorf(codeLiteral, m.Decl.Name, "model %s のフィールド %s の型 %s は、列にできない（リテラルの型のフィールドを持つ model を中に持つ型。go-sqlite が読む JSON の形を、まだ決めていない）",
				m.Decl.Name, f.Name, ir.Text(f.Type))
		}
		switch {
		case len(found) == 0:
			e.errorf(codeStorage, m.Decl.Name, "model %s のフィールド %s が、しまい方のデコレータ（%s）を持たない（表の model のフィールドは、ちょうど一つ要る）",
				m.Decl.Name, f.Name, sqlite.Names(sqlite.Storages))
		case len(found) > 1:
			e.errorf(codeStorage, m.Decl.Name, "model %s のフィールド %s が、しまい方のデコレータを二つ以上持つ（%s。ちょうど一つ要る）",
				m.Decl.Name, f.Name, sqlite.Names(found))
		case !union && !literal && !found[0].Fit(dbvocab.ClassOf(e.p, inner)):
			e.errorf(codeFit, m.Decl.Name, "model %s のフィールド %s のしまい方 @%s が、型 %s に合わない（@%s に合う型は %s）",
				m.Decl.Name, f.Name, found[0].Decorator, ir.Text(f.Type), found[0].Decorator, found[0].Fits)
		default:
			stores[i] = found[0]
		}
	}
	e.stores[m.Decl.Name] = stores
}

// checkDecls は、db のデコレータで中身を作る read と効果を検査する（TSSQL_REQ14・15）。
func (e *emitter) checkDecls() {
	for _, d := range e.p.Namespace(e.view.Viewer).Decls {
		if r, ok := ir.As[ir.Read](d); ok {
			v := e.vocab.Reads[r.Name]
			if v == nil || v.Latest == nil {
				continue
			}
			if s := e.store(v.Table.Model, v.Latest.Name); s != nil && !s.Orderable() {
				e.errorf(codeLatest, r.Name, "read %s の @db.latest の列 %q のしまい方が @%s（新しい順に並べられるのは @db.datetime / @db.date / @db.time / @db.int / @db.float の列）",
					r.Name, v.Latest.Name, s.Decorator)
			}
		}
		if f, ok := ir.As[ir.Effect](d); ok {
			v := e.vocab.Effects[f.Name]
			if v == nil {
				continue
			}
			for _, exc := range f.Throws {
				if exc != v.Conflict {
					e.errorf(codeThrows, f.Name, "効果 %s の throws の例外 %s を、ts-sqlite は投げられない（db のデコレータで中身を作る効果が投げるのは、@db.conflict が名指しした例外だけ）", f.Name, exc)
				}
			}
		}
	}
}

// store は、表の model m の列 name のしまい方（ちょうど一つでなければ nil）。
func (e *emitter) store(m *dbvocab.Model, name string) *sqlite.Storage {
	for i, c := range m.Columns {
		if c.Name == name {
			return e.stores[m.Decl.Name][i]
		}
	}
	return nil
}
