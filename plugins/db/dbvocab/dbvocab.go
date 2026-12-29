// Package dbvocab は語彙 db の言語・保存先非依存な読み解きと検査（DB_REQ*）を行う。
package dbvocab

import (
	"fmt"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// Namespace は語彙 db の名前空間。
const Namespace = "db"

const (
	Table       = "db.table"
	Text        = "db.text"
	Int         = "db.int"
	Float       = "db.float"
	Bool        = "db.bool"
	Datetime    = "db.datetime"
	Date        = "db.date"
	Time        = "db.time"
	JSON        = "db.json"
	Key         = "db.key"
	Unique      = "db.unique"
	Ref         = "db.ref"
	Find        = "db.find"
	List        = "db.list"
	Where       = "db.where"
	Latest      = "db.latest"
	Insert      = "db.insert"
	Update      = "db.update"
	Delete      = "db.delete"
	Conflict    = "db.conflict"
	Transaction = "db.transaction"
)

// 診断コード（DB_REQ11〜DB_REQ29）。
const (
	CodeElement     = "DB_REQ11" // @db.table の状態の要素の型が、model でないか、インデックスの model
	CodeShape       = "DB_REQ12" // @db.table の状態の形が list でない
	CodeTable       = "DB_REQ13" // read の reads の状態か、効果の宛先の状態が、N の表の状態でない
	CodeName        = "DB_REQ14" // 列を名指しするものが、表の model のフィールドにない
	CodeParams      = "DB_REQ15" // 引数が、デコレータの言うものと合わない
	CodeReturns     = "DB_REQ16" // read の結果の型が、デコレータの言うものと合わない
	CodeTarget      = "DB_REQ17" // 効果のデコレータが、効果の宛先と合わない
	CodeEffect      = "DB_REQ18" // 一つの効果が、効果のデコレータを二つ以上持つ
	CodeSingle      = "DB_REQ19" // @db.find の read が、一行に決まらない
	CodeUpdate      = "DB_REQ20" // @db.update の表の model が、キーか、キーでない列を持たない
	CodeRef         = "DB_REQ21" // @db.ref の指す先が、一つに決まらない
	CodeBoth        = "DB_REQ22" // 一つの read が、@db.find と @db.list の両方を持つ
	CodeNeither     = "DB_REQ23" // @db.where か @db.latest の付いた read が、@db.find も @db.list も持たない
	CodeTwice       = "DB_REQ24" // 一つの read の条件が、同じ列を二度名指ししている
	CodeLiteral     = "DB_REQ25" // @db.where のリテラルが、列の型に渡せない
	CodeDeleteAll   = "DB_REQ26" // @db.delete の効果が、引数を一つも持たない
	CodeRow         = "DB_REQ27" // @db.update の効果の行の遷移の、後のケースが、前のケースの並びにない
	CodeConflictOn  = "DB_REQ28" // @db.conflict を付けた効果が、@db.insert も @db.update も持たない
	CodeConflictExc = "DB_REQ29" // @db.conflict の例外が、効果の throws にないか、引数を持つ
)

// Column は表の model の列情報（格納表現デコレータは保持せず元フィールドを参照する）。
type Column struct {
	Name        string
	Type        ir.Type
	Nullable    bool
	Key, Unique bool
	// Ref は @db.ref の対象 model FQN、RefTable / RefColumn は解決先の表と列（未解決時は "": DB_REQ21）。
	Ref, RefTable, RefColumn string
}

type Model struct {
	Decl    *ir.Model
	Columns []*Column
}

func (m *Model) Keys() []*Column {
	var out []*Column
	for _, c := range m.Columns {
		if c.Key {
			out = append(out, c)
		}
	}
	return out
}

func (m *Model) Column(name string) *Column {
	for _, c := range m.Columns {
		if c.Name == name {
			return c
		}
	}
	return nil
}

type TableState struct {
	State *ir.State
	Name  string
	Model *Model
}

// Condition は列に対する引数または @db.where リテラルの一致条件。
type Condition struct {
	Column  *Column
	Param   *ir.OpParam // 引数の条件。@db.where なら nil
	Literal ir.Literal  // @db.where のリテラル。引数の条件なら nil
}

// ReadDecl は @db.find / @db.list を持つ read の解析結果。
type ReadDecl struct {
	Decl   *ir.Read
	Apps   []ir.Application
	Kind   string
	Table  *TableState
	Conds  []Condition
	Latest *Column
	OK     bool
}

// EffectDecl は @db.insert / @db.update / @db.delete を持つ効果の解析結果。
type EffectDecl struct {
	Decl     *ir.Effect
	Kind     string
	Table    *TableState
	Conds    []Condition
	Conflict string
	OK       bool
}

// Reading は名前空間 1 つ分の読み解き結果。
type Reading struct {
	Name string
	// Marked は @db.table 付き状態の数（診断により表にならなかったものも含む）。
	Marked  int
	Tables  []*TableState
	Models  []*Model
	Reads   map[string]*ReadDecl
	Effects map[string]*EffectDecl
	Errors  []plugin.Diagnostic

	p       *ir.Program
	byState map[string]*TableState
	byModel map[string]*Model
	marked  map[string]bool
}

func (r *Reading) TableOf(state string) *TableState { return r.byState[state] }

func (r *Reading) ModelOf(model string) *Model { return r.byModel[model] }

func (r *Reading) errorf(code, at, format string, args ...any) {
	r.Errors = append(r.Errors, plugin.Diagnostic{Code: code, At: ir.Opt(at), Message: fmt.Sprintf(format, args...)})
}

// Check は全名前空間の db 検査診断（DB_REQ*）を重複なしで返す。
func Check(p *ir.Program) []plugin.Diagnostic {
	if p == nil {
		return nil
	}
	var out []plugin.Diagnostic
	seen := map[[3]string]bool{}
	for i := range p.Namespaces {
		for _, d := range ReadNamespace(p, p.Namespaces[i].Name).Errors {
			if k := sdk.DiagnosticKey(d); !seen[k] {
				seen[k] = true
				out = append(out, d)
			}
		}
	}
	return out
}

// ReadNamespace は指定名前空間の表・参照・read・効果を読み解く。
func ReadNamespace(p *ir.Program, name string) *Reading {
	r := &Reading{
		Name: name, p: p,
		Reads: map[string]*ReadDecl{}, Effects: map[string]*EffectDecl{},
		byState: map[string]*TableState{}, byModel: map[string]*Model{}, marked: map[string]bool{},
	}
	if p == nil {
		return r
	}
	ns := p.Namespace(name)
	if ns == nil {
		return r
	}
	r.tables(ns)
	r.reads(ns)
	r.effects(ns)
	return r
}

func applications(apps []ir.Application, names ...string) []ir.Application {
	var out []ir.Application
	for _, a := range apps {
		for _, n := range names {
			if a.Decorator == n {
				out = append(out, a)
				break
			}
		}
	}
	return out
}

func decoratorNames(apps []ir.Application) string {
	names := make([]string, len(apps))
	for i, a := range apps {
		names[i] = "@" + a.Decorator
	}
	return strings.Join(names, "、")
}

func refsArg(a ir.Application, param string) []string {
	for _, arg := range a.Args {
		if arg.Param != param {
			continue
		}
		switch v := arg.Value.(type) {
		case ir.RefValue:
			return []string{v.Target}
		case ir.RefsValue:
			return v.Targets
		}
	}
	return nil
}

func literalArg(a ir.Application, param string) ir.Literal {
	for _, arg := range a.Args {
		if l, ok := arg.Value.(ir.LiteralValue); ok && arg.Param == param {
			return l.Literal
		}
	}
	return nil
}

func stringArg(a ir.Application, param string) string {
	if s, ok := literalArg(a, param).(ir.StringLiteral); ok {
		return s.Value
	}
	return ""
}

func short(fqn string) string {
	if i := strings.LastIndexByte(fqn, '.'); i >= 0 {
		return fqn[i+1:]
	}
	return fqn
}

func display(t ir.Type) string {
	if t == nil {
		return ""
	}
	return ir.Text(t)
}
