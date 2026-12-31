// Package sqlite は、SQLite のアドオン（go-sqlite、ts-sqlite）が共有する、表としまい方の規則（GOSQL_REQ2、GOSQL_REQ3）。
// 同じ DB を、どの言語のアドオンも、同じ表と同じ列の値で読み書きするため、一か所に置く。
package sqlite

import (
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// Storage は、しまい方（@db.text など）。
type Storage struct {
	Decorator string   // デコレータの FQN
	SQLType   string   // SQLite の列の型
	Fits      string   // 合うフィールドの型（診断のメッセージ用）
	Classes   []string // 合うフィールドの型の種類（dbvocab.ClassOf）
}

// Storages は、しまい方の一覧（GOSQL_REQ3 の表の順）。
var Storages = []*Storage{
	{Decorator: "db.text", SQLType: "TEXT", Fits: "string", Classes: []string{"string"}},
	{Decorator: "db.int", SQLType: "INTEGER", Fits: "int、duration", Classes: []string{"int", "duration"}},
	{Decorator: "db.float", SQLType: "REAL", Fits: "float", Classes: []string{"float"}},
	{Decorator: "db.bool", SQLType: "INTEGER", Fits: "boolean", Classes: []string{"boolean"}},
	{Decorator: "db.datetime", SQLType: "TEXT", Fits: "datetime", Classes: []string{"datetime"}},
	{Decorator: "db.date", SQLType: "TEXT", Fits: "date", Classes: []string{"date"}},
	{Decorator: "db.time", SQLType: "TEXT", Fits: "time", Classes: []string{"time"}},
	{Decorator: "db.json", SQLType: "TEXT", Fits: "array、model（インデックスの model を含む）、unknown", Classes: []string{"array", "model", "unknown"}},
}

// Of は、フィールド f に付いた、しまい方（付けた順）。
func Of(f ir.Field) []*Storage {
	var out []*Storage
	for _, a := range f.Decorators {
		for _, s := range Storages {
			if s.Decorator == a.Decorator {
				out = append(out, s)
			}
		}
	}
	return out
}

// Fit は、型の種類 class のフィールドを、しまい方 s でしまえるか（GOSQL_REQ17）。
func (s *Storage) Fit(class string) bool {
	for _, c := range s.Classes {
		if c == class {
			return true
		}
	}
	return false
}

// Names は、しまい方の名前を `@db.text / @db.int` の形で並べる（診断のメッセージ用）。
func Names(list []*Storage) string {
	names := make([]string, len(list))
	for i, s := range list {
		names[i] = "@" + s.Decorator
	}
	return strings.Join(names, " / ")
}

// HasUnion は、型 t が union か、union を中に持つ array・model か（GOSQL_REQ13）。
func HasUnion(p *ir.Program, t ir.Type) bool { return hasUnion(p, t, map[string]bool{}) }

func hasUnion(p *ir.Program, t ir.Type, seen map[string]bool) bool {
	switch x := t.(type) {
	case ir.OptionalType:
		return hasUnion(p, x.Of, seen)
	case ir.ArrayType:
		return hasUnion(p, x.Of, seen)
	case ir.CaseType:
		return hasUnion(p, x.Of, seen)
	case ir.RefType:
		switch d := p.Lookup(x.Target).(type) {
		case ir.Union:
			return true
		case ir.Model:
			if seen[d.Name] {
				return false
			}
			seen[d.Name] = true
			for _, f := range d.Fields {
				if hasUnion(p, f.Type, seen) {
					return true
				}
			}
			if d.Index != nil {
				return hasUnion(p, d.Index.Key, seen) || hasUnion(p, d.Index.Value, seen)
			}
		}
	}
	return false
}

// HasLiteralField は、型 t が、リテラルの型のフィールドを持つ model を中に持つか（GOSQL_REQ21。union は GOSQL_REQ13 が先に断るので、たどらない）。
func HasLiteralField(p *ir.Program, t ir.Type) bool { return hasLiteralField(p, t, map[string]bool{}) }

func hasLiteralField(p *ir.Program, t ir.Type, seen map[string]bool) bool {
	switch x := t.(type) {
	case ir.OptionalType:
		return hasLiteralField(p, x.Of, seen)
	case ir.ArrayType:
		return hasLiteralField(p, x.Of, seen)
	case ir.CaseType:
		return hasLiteralField(p, x.Of, seen)
	case ir.RefType:
		if d, ok := ir.As[ir.Model](p.Lookup(x.Target)); ok && !seen[d.Name] {
			seen[d.Name] = true
			for _, f := range d.Fields {
				if _, direct := f.Type.(ir.LiteralType); direct || hasLiteralField(p, f.Type, seen) {
					return true
				}
			}
			if d.Index != nil {
				return hasLiteralField(p, d.Index.Value, seen)
			}
		}
	}
	return false
}

// Column は、表の列。
type Column struct {
	Name                string
	Store               *Storage
	Nullable            bool
	Key, Unique         bool
	RefTable, RefColumn string // @db.ref の指す先。なければ空
}

// Table は、表の状態の表。
type Table struct {
	Name    string
	Columns []Column
}

// HasRefs は、どれかの表が、外部キーを持つか。
func HasRefs(tables []Table) bool {
	for _, t := range tables {
		for _, c := range t.Columns {
			if c.RefTable != "" {
				return true
			}
		}
	}
	return false
}

// Quote は、名前を SQL の識別子にする。
func Quote(name string) string { return `"` + name + `"` }

// Schema は、表ごとの CREATE TABLE IF NOT EXISTS を並べた SQL（GOSQL_REQ2）。
func Schema(tables []Table) string {
	var b strings.Builder
	for _, t := range tables {
		var keys []string
		for _, c := range t.Columns {
			if c.Key {
				keys = append(keys, Quote(c.Name))
			}
		}
		var lines []string
		for _, c := range t.Columns {
			def := Quote(c.Name) + " " + c.Store.SQLType
			if !c.Nullable {
				def += " NOT NULL"
			}
			if c.Key && len(keys) == 1 {
				def += " PRIMARY KEY"
			}
			if c.Unique {
				def += " UNIQUE"
			}
			if c.RefTable != "" {
				def += " REFERENCES " + Quote(c.RefTable) + " (" + Quote(c.RefColumn) + ")"
			}
			lines = append(lines, "  "+def)
		}
		if len(keys) > 1 {
			lines = append(lines, "  PRIMARY KEY ("+strings.Join(keys, ", ")+")")
		}
		b.WriteString("CREATE TABLE IF NOT EXISTS " + Quote(t.Name) + " (\n" + strings.Join(lines, ",\n") + "\n);\n")
	}
	return b.String()
}
