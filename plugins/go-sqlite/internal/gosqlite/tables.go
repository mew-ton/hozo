package gosqlite

import (
	"strconv"

	"github.com/mew-ton/hozo/plugins/db/dbvocab"
	"github.com/mew-ton/hozo/plugins/db/sqlite"
	"github.com/mew-ton/hozo/plugins/go/golang"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// 表の列格納形式（@db.text 等）の検査と CREATE TABLE 生成（GOSQL_REQ2 / GOSQL_REQ3 / GOSQL_REQ13 / GOSQL_REQ16 / GOSQL_REQ17）。

type storage struct {
	*sqlite.Storage
	helper string // しまい方の補助の名前（Requirement.GOSQL_REQ9（補助））
}

// storages は、しまい方と、その補助（補助を出す順も兼ねる: GOSQL_REQ3）。
var storages = func() []*storage {
	helpers := map[string]string{
		"db.text": "dbText", "db.int": "dbInt", "db.float": "dbFloat", "db.bool": "dbBool",
		"db.datetime": "dbDatetime", "db.date": "dbDate", "db.time": "dbTime", "db.json": "dbJSON",
	}
	out := make([]*storage, len(sqlite.Storages))
	for i, s := range sqlite.Storages {
		out[i] = &storage{Storage: s, helper: helpers[s.Decorator]}
	}
	return out
}()

type column struct {
	name                string   // 列の名前（= フィールドの名前）
	field               string   // Go のフィールドの名前
	typ                 ir.Type  // フィールドの型（省略可能なら optional のまま）
	store               *storage // しまい方（ちょうど一つでなければ nil。GOSQL_REQ16）
	nullable            bool     // フィールドの型が省略可能（T?）: 列は、値がなくてよい
	key                 bool     // @db.key
	unique              bool     // @db.unique
	ref                 string   // @db.ref の指す model の FQN。なければ ""
	refTable, refColumn string
}

type model struct {
	decl               *ir.Model
	cols               []column
	table              string // その model を要素に持つ、最初の表の状態の、表の名前（補助のコメントに書く）
	argsName, scanName string
	usesArgs           bool
}

func (m *model) keys() []*column {
	var out []*column
	for i := range m.cols {
		if m.cols[i].key {
			out = append(out, &m.cols[i])
		}
	}
	return out
}

func (m *model) column(name string) *column {
	for i := range m.cols {
		if m.cols[i].name == name {
			return &m.cols[i]
		}
	}
	return nil
}

type table struct {
	state *ir.State
	name  string // 表の名前（= 状態の名前）
	model *model
}

// collectTables は dbvocab の表・model に Go フィールド名と格納形式を付与する。
func (e *emitter) collectTables() (marked int) {
	for _, vm := range e.vocab.Models {
		m := &model{decl: vm.Decl}
		e.byModel[vm.Decl.Name] = m
		e.models = append(e.models, m)
		e.columns(m, vm)
	}
	for _, vt := range e.vocab.Tables {
		t := &table{state: vt.State, name: vt.Name, model: e.byModel[vt.Model.Decl.Name]}
		if t.model.table == "" {
			t.model.table = t.name
		}
		e.tables = append(e.tables, t)
		e.byState[vt.State.Name] = t
	}
	e.nameHelpers()
	return e.vocab.Marked
}

// columns は各フィールドの格納形式と型適合を検査する（GOSQL_REQ13 / GOSQL_REQ16 / GOSQL_REQ17 / GOSQL_REQ21）。
func (e *emitter) columns(m *model, vm *dbvocab.Model) {
	for i, f := range m.decl.Fields {
		vc := vm.Columns[i]
		c := column{
			name: vc.Name, field: golang.FieldName(vc.Name), typ: vc.Type,
			nullable: vc.Nullable, key: vc.Key, unique: vc.Unique, ref: vc.Ref, refTable: vc.RefTable, refColumn: vc.RefColumn,
		}
		found := sqlite.Of(f)
		if len(found) == 1 {
			for _, s := range storages {
				if s.Storage == found[0] {
					c.store = s
				}
			}
		}
		inner := f.Type
		if o, ok := f.Type.(ir.OptionalType); ok {
			inner = o.Of
		}
		union := sqlite.HasUnion(e.p, inner)
		if union {
			e.errorf(codeSQLColumn, m.decl.Name, "model %s のフィールド %s の型 %s は、どのしまい方でも列にできない（union と、union を中に持つ型。JSON での union の形を、まだ決めていない）",
				m.decl.Name, f.Name, golang.TypeDisplay(f.Type))
		}
		// GOSQL_REQ21: 基底構造体がリテラル型フィールドを持たないため JSON 格納等でも表現できない
		literal := !union && sqlite.HasLiteralField(e.p, inner)
		if literal {
			e.errorf(codeSQLLiteral, m.decl.Name, "model %s のフィールド %s の型 %s は、列にできない（リテラルの型のフィールドを持つ model を中に持つ型。JSON での、リテラルの型の形を、まだ決めていない）",
				m.decl.Name, f.Name, golang.TypeDisplay(f.Type))
		}
		switch {
		case len(found) == 0:
			e.errorf(codeSQLStorage, m.decl.Name, "model %s のフィールド %s が、しまい方のデコレータ（%s）を持たない（表の model のフィールドは、ちょうど一つ要る）",
				m.decl.Name, f.Name, sqlite.Names(sqlite.Storages))
		case len(found) > 1:
			e.errorf(codeSQLStorage, m.decl.Name, "model %s のフィールド %s が、しまい方のデコレータを二つ以上持つ（%s。ちょうど一つ要る）",
				m.decl.Name, f.Name, sqlite.Names(found))
		case !union && !literal && !c.store.Fit(dbvocab.ClassOf(e.p, inner)):
			e.errorf(codeSQLFit, m.decl.Name, "model %s のフィールド %s のしまい方 @%s が、型 %s に合わない（@%s に合う型は %s）",
				m.decl.Name, f.Name, c.store.Decorator, golang.TypeDisplay(f.Type), c.store.Decorator, c.store.Fits)
		}
		m.cols = append(m.cols, c)
	}
}

// nameHelpers は model ごとの dbArgs<Model> / dbScan<Model> 名を衝突回避付きで割り当てる。
func (e *emitter) nameHelpers() {
	taken := map[string]bool{}
	for _, m := range e.models {
		base := e.typeName(m.decl.Name)
		name := base
		for i := 2; taken[name]; i++ {
			name = base + strconv.Itoa(i)
		}
		taken[name] = true
		m.argsName, m.scanName = "dbArgs"+name, "dbScan"+name
	}
}

func quote(name string) string { return sqlite.Quote(name) }

// sqlTable は、表の状態 t の表を、共有の規則の形にする。
func sqlTable(t *table) sqlite.Table {
	out := sqlite.Table{Name: t.name}
	for _, c := range t.model.cols {
		var store *sqlite.Storage
		if c.store != nil {
			store = c.store.Storage
		}
		out.Columns = append(out.Columns, sqlite.Column{Name: c.name, Store: store, Nullable: c.nullable,
			Key: c.key, Unique: c.unique, RefTable: c.refTable, RefColumn: c.refColumn})
	}
	return out
}

// sqlTables は、表の状態の表を、共有の規則の形にする。
func (e *emitter) sqlTables() []sqlite.Table {
	out := make([]sqlite.Table, len(e.tables))
	for i, t := range e.tables {
		out[i] = sqlTable(t)
	}
	return out
}

func (e *emitter) hasRefs() bool { return sqlite.HasRefs(e.sqlTables()) }

// schema は全表の CREATE TABLE IF NOT EXISTS SQL を生成する（GOSQL_REQ2）。
func (e *emitter) schema() string { return sqlite.Schema(e.sqlTables()) }
