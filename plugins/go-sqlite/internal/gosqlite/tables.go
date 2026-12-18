package gosqlite

import (
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/db/dbvocab"
	"github.com/mew-ton/hozo/plugins/go/golang"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// 表の列格納形式（@db.text 等）の検査と CREATE TABLE 生成（GOSQL_REQ2 / GOSQL_REQ3 / GOSQL_REQ13 / GOSQL_REQ16 / GOSQL_REQ17）。

type storage struct {
	decorator string // デコレータの FQN
	helper    string // しまい方の補助の名前（Requirement.GOSQL_REQ9（補助））
	sqlType   string // SQLite の列の型
	fits      string // 合うフィールドの型（診断のメッセージ用）
	classes   []string
}

// storages は格納形式の定義一覧（補助出力順も兼ねる: GOSQL_REQ3）。
var storages = []*storage{
	{decorator: "db.text", helper: "dbText", sqlType: "TEXT", fits: "string", classes: []string{"string"}},
	{decorator: "db.int", helper: "dbInt", sqlType: "INTEGER", fits: "int、duration", classes: []string{"int", "duration"}},
	{decorator: "db.float", helper: "dbFloat", sqlType: "REAL", fits: "float", classes: []string{"float"}},
	{decorator: "db.bool", helper: "dbBool", sqlType: "INTEGER", fits: "boolean", classes: []string{"boolean"}},
	{decorator: "db.datetime", helper: "dbDatetime", sqlType: "TEXT", fits: "datetime", classes: []string{"datetime"}},
	{decorator: "db.date", helper: "dbDate", sqlType: "TEXT", fits: "date", classes: []string{"date"}},
	{decorator: "db.time", helper: "dbTime", sqlType: "TEXT", fits: "time", classes: []string{"time"}},
	{decorator: "db.json", helper: "dbJSON", sqlType: "TEXT", fits: "array、model（インデックスの model を含む）、unknown", classes: []string{"array", "model", "unknown"}},
}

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
		var stores []*storage
		for _, a := range f.Decorators {
			for _, s := range storages {
				if s.decorator == a.Decorator {
					stores = append(stores, s)
				}
			}
		}
		if len(stores) == 1 {
			c.store = stores[0]
		}
		inner := f.Type
		if o, ok := f.Type.(ir.OptionalType); ok {
			inner = o.Of
		}
		union := e.hasUnion(inner, map[string]bool{})
		if union {
			e.errorf(codeSQLColumn, m.decl.Name, "model %s のフィールド %s の型 %s は、どのしまい方でも列にできない（union と、union を中に持つ型。JSON での union の形を、まだ決めていない）",
				m.decl.Name, f.Name, golang.TypeDisplay(f.Type))
		}
		// GOSQL_REQ21: 基底構造体がリテラル型フィールドを持たないため JSON 格納等でも表現できない
		literal := !union && e.hasLiteralField(inner, map[string]bool{})
		if literal {
			e.errorf(codeSQLLiteral, m.decl.Name, "model %s のフィールド %s の型 %s は、列にできない（リテラルの型のフィールドを持つ model を中に持つ型。JSON での、リテラルの型の形を、まだ決めていない）",
				m.decl.Name, f.Name, golang.TypeDisplay(f.Type))
		}
		switch {
		case len(stores) == 0:
			e.errorf(codeSQLStorage, m.decl.Name, "model %s のフィールド %s が、しまい方のデコレータ（%s）を持たない（表の model のフィールドは、ちょうど一つ要る）",
				m.decl.Name, f.Name, storageNames(storages))
		case len(stores) > 1:
			e.errorf(codeSQLStorage, m.decl.Name, "model %s のフィールド %s が、しまい方のデコレータを二つ以上持つ（%s。ちょうど一つ要る）",
				m.decl.Name, f.Name, storageNames(stores))
		case !union && !literal && !fits(c.store, dbvocab.ClassOf(e.p, inner)):
			e.errorf(codeSQLFit, m.decl.Name, "model %s のフィールド %s のしまい方 @%s が、型 %s に合わない（@%s に合う型は %s）",
				m.decl.Name, f.Name, c.store.decorator, golang.TypeDisplay(f.Type), c.store.decorator, c.store.fits)
		}
		m.cols = append(m.cols, c)
	}
}

func storageNames(list []*storage) string {
	names := make([]string, len(list))
	for i, s := range list {
		names[i] = "@" + s.decorator
	}
	return strings.Join(names, " / ")
}

func fits(s *storage, class string) bool {
	for _, c := range s.classes {
		if c == class {
			return true
		}
	}
	return false
}

// hasLiteralField は型内にリテラル型フィールド付き model が含まれるか返す（union は GOSQL_REQ13 で先に弾くため辿らない）。
func (e *emitter) hasLiteralField(t ir.Type, seen map[string]bool) bool {
	switch x := t.(type) {
	case ir.OptionalType:
		return e.hasLiteralField(x.Of, seen)
	case ir.ArrayType:
		return e.hasLiteralField(x.Of, seen)
	case ir.CaseType:
		return e.hasLiteralField(x.Of, seen)
	case ir.RefType:
		if d, ok := ir.As[ir.Model](e.p.Lookup(x.Target)); ok && !seen[d.Name] {
			seen[d.Name] = true
			for _, f := range d.Fields {
				if _, direct := f.Type.(ir.LiteralType); direct || e.hasLiteralField(f.Type, seen) {
					return true
				}
			}
			if d.Index != nil {
				return e.hasLiteralField(d.Index.Value, seen)
			}
		}
	}
	return false
}

func (e *emitter) hasUnion(t ir.Type, seen map[string]bool) bool {
	switch x := t.(type) {
	case ir.OptionalType:
		return e.hasUnion(x.Of, seen)
	case ir.ArrayType:
		return e.hasUnion(x.Of, seen)
	case ir.CaseType:
		return e.hasUnion(x.Of, seen)
	case ir.RefType:
		switch d := e.p.Lookup(x.Target).(type) {
		case ir.Union:
			return true
		case ir.Model:
			if seen[d.Name] {
				return false
			}
			seen[d.Name] = true
			for _, f := range d.Fields {
				if e.hasUnion(f.Type, seen) {
					return true
				}
			}
			if d.Index != nil {
				return e.hasUnion(d.Index.Key, seen) || e.hasUnion(d.Index.Value, seen)
			}
		}
	}
	return false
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

func quote(name string) string { return `"` + name + `"` }

func columnList(m *model) string {
	names := make([]string, len(m.cols))
	for i, c := range m.cols {
		names[i] = quote(c.name)
	}
	return strings.Join(names, ", ")
}

func (e *emitter) hasRefs() bool {
	for _, t := range e.tables {
		for _, c := range t.model.cols {
			if c.ref != "" {
				return true
			}
		}
	}
	return false
}

// schema は全表の CREATE TABLE IF NOT EXISTS SQL を生成する（GOSQL_REQ2）。
func (e *emitter) schema() string {
	var b strings.Builder
	for _, t := range e.tables {
		keys := t.model.keys()
		var lines []string
		for _, c := range t.model.cols {
			def := quote(c.name) + " " + c.store.sqlType
			if !c.nullable {
				def += " NOT NULL"
			}
			if c.key && len(keys) == 1 {
				def += " PRIMARY KEY"
			}
			if c.unique {
				def += " UNIQUE"
			}
			if c.ref != "" {
				def += " REFERENCES " + quote(c.refTable) + " (" + quote(c.refColumn) + ")"
			}
			lines = append(lines, "  "+def)
		}
		if len(keys) > 1 {
			names := make([]string, len(keys))
			for i, k := range keys {
				names[i] = quote(k.name)
			}
			lines = append(lines, "  PRIMARY KEY ("+strings.Join(names, ", ")+")")
		}
		b.WriteString("CREATE TABLE IF NOT EXISTS " + quote(t.name) + " (\n" + strings.Join(lines, ",\n") + "\n);\n")
	}
	return b.String()
}
