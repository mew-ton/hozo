// Package dbvocab は語彙 db の言語・保存先非依存な読み解きと検査（DB_REQ*）を行う。
package dbvocab

import (
	"fmt"
	"strconv"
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

// tables は @db.table 状態から表と model を構築する（DB_REQ11 / DB_REQ12）。
func (r *Reading) tables(ns *ir.Namespace) {
	// 診断で落とした状態も含めて数え、DB_REQ21 の重複報告を抑止する
	perModel := map[string]int{}
	for _, d := range ns.Decls {
		st, ok := ir.As[ir.State](d)
		if !ok || len(applications(st.Decorators, Table)) == 0 {
			continue
		}
		r.Marked++
		r.marked[st.Name] = true
		var decl *ir.Model
		if ref, isRef := st.Element.(ir.RefType); isRef {
			decl, _ = ir.As[ir.Model](r.p.Lookup(ref.Target))
		}
		if decl != nil {
			perModel[decl.Name]++
		}
		valid := true
		if st.Shape != ir.StateList {
			r.errorf(CodeShape, st.Name, "@db.table の状態 %s の形が %s（表にできるのは list だけ。一行だけの表の形は、まだ決めていない）", st.Name, st.Shape)
			valid = false
		}
		if decl == nil {
			r.errorf(CodeElement, st.Name, "@db.table の状態 %s の要素の型 %s が、model でない（表の列は、要素の model のフィールドから作る）",
				st.Name, display(st.Element))
			valid = false
		} else if decl.Index != nil {
			r.errorf(CodeElement, st.Name, "@db.table の状態 %s の要素の型 %s が、インデックスの model（表の列は、要素の model のフィールドから作る。インデックスの model は、フィールドを持たない）",
				st.Name, display(st.Element))
			valid = false
		}
		if !valid {
			continue
		}
		t := &TableState{State: st, Name: short(st.Name)}
		m := r.byModel[decl.Name]
		if m == nil {
			m = &Model{Decl: decl}
			r.byModel[decl.Name] = m
			r.Models = append(r.Models, m)
			r.columns(m)
		}
		t.Model = m
		r.Tables = append(r.Tables, t)
		r.byState[st.Name] = t
	}
	r.refs(perModel)
}

func (r *Reading) columns(m *Model) {
	for i := range m.Decl.Fields {
		f := &m.Decl.Fields[i]
		c := &Column{Name: f.Name, Type: f.Type}
		for _, a := range f.Decorators {
			switch a.Decorator {
			case Key:
				c.Key = true
			case Unique:
				c.Unique = true
			case Ref:
				if targets := refsArg(a, "target"); len(targets) > 0 {
					c.Ref = targets[0]
				}
			}
		}
		_, c.Nullable = f.Type.(ir.OptionalType)
		m.Columns = append(m.Columns, c)
	}
}

// ClassOf は optional を外した型の種類（核型名・"array"・"model"）を返す。
func ClassOf(p *ir.Program, t ir.Type) string {
	for depth := 0; depth < 64 && p != nil; depth++ {
		switch x := t.(type) {
		case ir.CaseType:
			t = x.Of
			continue
		case ir.CoreType:
			return ir.Text(x.Name)
		case ir.ArrayType:
			return "array"
		case ir.RefType:
			switch d := p.Lookup(x.Target).(type) {
			case ir.Scalar:
				t = d.Base
				continue
			case ir.Model:
				return "model"
			}
		}
		break
	}
	return ""
}

// refs は @db.ref(M2) の参照先を一意な表・単一 @db.key 列に解決する（DB_REQ21）。
func (r *Reading) refs(perModel map[string]int) {
	tablesOf := map[string][]*TableState{}
	for _, t := range r.Tables {
		tablesOf[t.Model.Decl.Name] = append(tablesOf[t.Model.Decl.Name], t)
	}
	for _, m := range r.Models {
		for _, c := range m.Columns {
			if c.Ref == "" {
				continue
			}
			switch n := perModel[c.Ref]; {
			case n == 0:
				r.errorf(CodeRef, m.Decl.Name, "model %s のフィールド %s の @db.ref(%s) の指す先が決まらない: 名前空間 %s に、要素の型が %s の @db.table の状態がない",
					m.Decl.Name, c.Name, c.Ref, r.Name, c.Ref)
				continue
			case n > 1:
				r.errorf(CodeRef, m.Decl.Name, "model %s のフィールド %s の @db.ref(%s) の指す先が決まらない: 名前空間 %s に、要素の型が %s の @db.table の状態が %d 個ある",
					m.Decl.Name, c.Name, c.Ref, r.Name, c.Ref, n)
				continue
			}
			targets := tablesOf[c.Ref]
			if len(targets) != 1 {
				continue // 先の状態が、表にならなかった（DB_REQ11 か DB_REQ12 を返している）
			}
			keys := targets[0].Model.Keys()
			if len(keys) != 1 {
				r.errorf(CodeRef, m.Decl.Name, "model %s のフィールド %s の @db.ref(%s) の指す先が決まらない: model %s の @db.key が %d 個（ちょうど一つ要る）",
					m.Decl.Name, c.Name, c.Ref, c.Ref, len(keys))
				continue
			}
			c.RefTable, c.RefColumn = targets[0].Name, keys[0].Name
		}
	}
}

// tableOf は状態 state の表を返す（未登録は DB_REQ13、既に DB_REQ11/12 済みの状態は重ねない）。
func (r *Reading) tableOf(state, what, at string) *TableState {
	if t := r.byState[state]; t != nil {
		return t
	}
	if !r.marked[state] {
		r.errorf(CodeTable, at, "%s %s が、名前空間 %s の表の状態でない（@db.table が付いていない）", what, state, r.Name)
	}
	return nil
}

func (r *Reading) columnOf(t *TableState, name, what, at string) *Column {
	if c := t.Model.Column(name); c != nil {
		return c
	}
	r.errorf(CodeName, at, "%s が、表 %s の model %s のフィールドにない（列は、引数の名前とデコレータの column で名指しする）", what, t.State.Name, t.Model.Decl.Name)
	return nil
}

// paramConditions は引数を列条件に対応付ける（DB_REQ14 / DB_REQ15）。
func (r *Reading) paramConditions(t *TableState, params []ir.OpParam, what, at string) []Condition {
	var out []Condition
	for i := range params {
		p := &params[i]
		c := r.columnOf(t, p.Name, what+" の引数 "+p.Name, at)
		if c == nil {
			continue
		}
		out = append(out, Condition{Column: c, Param: p})
		if ir.TypeEqual(p.Type, c.Type) {
			continue
		}
		if o, optional := c.Type.(ir.OptionalType); optional && ir.TypeEqual(p.Type, o.Of) {
			continue
		}
		r.errorf(CodeParams, at, "%s の引数 %s の型 %s が、列 %q の型 %s に合わない（列の型と等しいか、列が T? なら T）",
			what, p.Name, display(p.Type), c.Name, display(c.Type))
	}
	return out
}

// reads は db デコレータ付き read を検証する。
func (r *Reading) reads(ns *ir.Namespace) {
	for _, d := range ns.Decls {
		decl, ok := ir.As[ir.Read](d)
		if !ok {
			continue
		}
		kinds := applications(decl.Decorators, Find, List)
		wheres := applications(decl.Decorators, Where)
		latests := applications(decl.Decorators, Latest)
		if len(kinds)+len(wheres)+len(latests) == 0 {
			continue
		}
		fqn := decl.Name
		switch {
		case len(kinds) > 1:
			r.errorf(CodeBoth, fqn, "read %s が、@db.find と @db.list の両方を持つ（一行を引くか、行の並びを引くかの、どちらか一つ）", fqn)
			continue
		case len(kinds) == 0:
			extra := latests
			if len(wheres) > 0 {
				extra = append([]ir.Application{wheres[0]}, latests...)
			}
			r.errorf(CodeNeither, fqn, "read %s に %s が付いているが、@db.find も @db.list も付いていない（条件と並べ方は、引くものを言うデコレータに足す）",
				fqn, decoratorNames(extra))
			continue
		}
		x := &ReadDecl{Decl: decl, Kind: kinds[0].Decorator, Apps: kinds}
		if len(wheres) > 0 {
			x.Apps = append(x.Apps, wheres[0])
		}
		x.Apps = append(x.Apps, latests...)
		r.Reads[fqn] = x
		before := len(r.Errors)
		what := "read " + fqn
		x.Table = r.tableOf(ir.Val(decl.State), what+" の reads の状態", fqn)
		if x.Table == nil {
			continue
		}
		m := x.Table.Model

		x.Conds = r.paramConditions(x.Table, decl.Params, what, fqn)
		named := len(decl.Params) + len(wheres) // 条件が名指しした列の数（フィールドになかったものを含む）
		for _, w := range wheres {
			name, lit := stringArg(w, "column"), literalArg(w, "value")
			c := r.columnOf(x.Table, name, what+" の @db.where の列 "+strconv.Quote(name), fqn)
			if c == nil {
				continue
			}
			x.Conds = append(x.Conds, Condition{Column: c, Literal: lit})
			if !r.literalFits(lit, c) {
				r.errorf(CodeLiteral, fqn, "read %s の @db.where の列 %q に、リテラル %s を渡せない（列の型は %s。%s）",
					fqn, name, LiteralText(lit), display(c.Type), r.literalHint(c))
			}
		}
		seen, twice := map[*Column]bool{}, map[*Column]bool{}
		for _, cond := range x.Conds {
			if seen[cond.Column] && !twice[cond.Column] {
				twice[cond.Column] = true
				r.errorf(CodeTwice, fqn, "read %s の条件が、列 %q を二度名指ししている（一つの列に書ける条件は、引数か @db.where の、どちらか一つ）", fqn, cond.Column.Name)
			}
			seen[cond.Column] = true
		}

		if len(latests) > 0 {
			name := stringArg(latests[0], "column")
			x.Latest = r.columnOf(x.Table, name, what+" の @db.latest の列 "+strconv.Quote(name), fqn)
		}

		row := ir.Ref(m.Decl.Name)
		want := ir.Type(ir.ArrayType{Of: row})
		if x.Kind == Find {
			want = ir.OptionalType{Of: row}
		}
		if !ir.TypeEqual(decl.Returns, want) {
			r.errorf(CodeReturns, fqn, "read %s の結果の型 %s が、@%s の言うもの（%s。表 %s の model の行）でない", fqn, display(decl.Returns), x.Kind, display(want), x.Table.State.Name)
		}

		// DB_REQ19: 条件列に未解決（DB_REQ14）がある場合は行の一意性を重ねて報告しない
		if x.Kind == Find && len(latests) == 0 && len(x.Conds) == named && !single(m, seen) {
			r.errorf(CodeSingle, fqn, "read %s（@db.find）が、一行に決まらない: 条件の列が、model %s の @db.key のすべても、@db.unique の列も含まず、@db.latest もない（並びを引くなら @db.list）",
				fqn, m.Decl.Name)
		}
		x.OK = len(r.Errors) == before
	}
}

// single は条件列が全 @db.key または任意の @db.unique を含むか返す。
func single(m *Model, cols map[*Column]bool) bool {
	keys := m.Keys()
	all := len(keys) > 0
	for _, k := range keys {
		all = all && cols[k]
	}
	if all {
		return true
	}
	for c := range cols {
		if c.Unique {
			return true
		}
	}
	return false
}

// literalFits は @db.where リテラルが列の型（scalar は元核型、optional は外す）に渡せるか返す。
func (r *Reading) literalFits(lit ir.Literal, c *Column) bool {
	class := r.columnClass(c)
	switch lit.(type) {
	case ir.StringLiteral:
		return class == "string"
	case ir.IntLiteral:
		return class == "int" || class == "float"
	case ir.FloatLiteral:
		return class == "float"
	case ir.BooleanLiteral:
		return class == "boolean"
	}
	return false
}

func (r *Reading) columnClass(c *Column) string {
	inner := c.Type
	if o, ok := inner.(ir.OptionalType); ok {
		inner = o.Of
	}
	return ClassOf(r.p, inner)
}

func (r *Reading) literalHint(c *Column) string {
	switch r.columnClass(c) {
	case "string":
		return "渡せるのは文字列のリテラル"
	case "int":
		return "渡せるのは整数のリテラル"
	case "float":
		return "渡せるのは整数か小数のリテラル"
	case "boolean":
		return "渡せるのは true か false"
	}
	return "この型の列に渡せるリテラルはない"
}

// LiteralText はリテラルの hozo 表記を返す（小数は常に小数点付き）。
func LiteralText(lit ir.Literal) string {
	switch l := lit.(type) {
	case ir.StringLiteral:
		var b strings.Builder
		b.WriteByte('"')
		for _, r := range l.Value {
			switch {
			case r == '"' || r == '\\':
				b.WriteByte('\\')
				b.WriteRune(r)
			case r == '\n':
				b.WriteString(`\n`)
			case r == '\t':
				b.WriteString(`\t`)
			case r == '\r':
				b.WriteString(`\r`)
			case r < 0x20 || r == 0x7f || r == 0x2028 || r == 0x2029:
				b.WriteString(`\u{` + strconv.FormatInt(int64(r), 16) + `}`)
			default:
				b.WriteRune(r)
			}
		}
		b.WriteByte('"')
		return b.String()
	case ir.IntLiteral:
		return strconv.FormatInt(l.Value, 10)
	case ir.FloatLiteral:
		s := strconv.FormatFloat(l.Value, 'f', -1, 64)
		if !strings.Contains(s, ".") {
			s += ".0"
		}
		return s
	case ir.BooleanLiteral:
		return strconv.FormatBool(l.Value)
	case ir.DurationLiteral:
		return l.Duration().String()
	}
	return "?"
}

// effects は db デコレータ付き効果を検証する。
func (r *Reading) effects(ns *ir.Namespace) {
	for _, d := range ns.Decls {
		decl, ok := ir.As[ir.Effect](d)
		if !ok {
			continue
		}
		apps := applications(decl.Decorators, Insert, Update, Delete)
		fqn := decl.Name
		conflicts := applications(decl.Decorators, Conflict)
		if len(conflicts) > 0 && len(applications(decl.Decorators, Insert, Update)) == 0 {
			r.errorf(CodeConflictOn, fqn, "効果 %s の @db.conflict は、@db.insert か @db.update と一緒に付ける（一意の制約に当たりうるのは、行を足す文と、書き換える文だけ）", fqn)
			continue
		}
		if len(apps) == 0 {
			continue
		}
		if len(apps) > 1 {
			r.errorf(CodeEffect, fqn, "効果 %s が、効果のデコレータを二つ以上持つ（%s。@db.insert / @db.update / @db.delete のうち、高々一つ）", fqn, decoratorNames(apps))
			continue
		}
		x := &EffectDecl{Decl: decl, Kind: apps[0].Decorator}
		r.Effects[fqn] = x
		before := len(r.Errors)
		what := "効果 " + fqn
		r.conflict(x, conflicts)

		target, builtin := decl.Target.(ir.BuiltinTarget)
		if !builtin {
			r.errorf(CodeTarget, fqn, "効果 %s の @%s が、効果の宛先と合わない: 宛先が、分類の遷移（どの表に何をするかが、宣言から決まらない。この効果は、デコレータを付けずに、人が書く）", fqn, x.Kind)
			continue
		}
		want := map[string]ir.Operation{Insert: ir.OpPost, Update: ir.OpPut, Delete: ir.OpDelete}[x.Kind]
		if target.Operation != want {
			r.errorf(CodeTarget, fqn, "効果 %s の @%s が、効果の宛先 %s.%s の操作と合わない（@%s は %s）", fqn, x.Kind, target.State, target.Operation, x.Kind, want)
		}
		x.Table = r.tableOf(target.State, what+" の宛先の状態", fqn)
		if x.Table == nil {
			continue
		}
		m := x.Table.Model

		switch x.Kind {
		case Delete:
			if len(decl.Params) == 0 {
				r.errorf(CodeDeleteAll, fqn, "効果 %s（@db.delete）が、引数を一つも持たない（すべての行を消す形は、まだ決めていない。消す行を、引数の名前の列で選ぶ）", fqn)
			}
			x.Conds = r.paramConditions(x.Table, decl.Params, what, fqn)
		default:
			if len(decl.Params) != 1 || !ir.TypeEqual(uncase(decl.Params[0].Type), ir.Ref(m.Decl.Name)) {
				r.errorf(CodeParams, fqn, "効果 %s の引数（%s）が、@%s の受け取るもの（表 %s の model %s の行一つ）でない", fqn, paramsDisplay(decl.Params), x.Kind, x.Table.State.Name, m.Decl.Name)
			}
		}

		if x.Kind == Update {
			switch keys := len(m.Keys()); {
			case keys == 0:
				r.errorf(CodeUpdate, fqn, "効果 %s の @db.update の表 %s の model %s が、@db.key を一つも持たない（書き換える行を選べない）", fqn, x.Table.State.Name, m.Decl.Name)
			case keys == len(m.Columns):
				r.errorf(CodeUpdate, fqn, "効果 %s の @db.update の表 %s の model %s が、キーでない列を一つも持たない（書き換えるものがない）", fqn, x.Table.State.Name, m.Decl.Name)
			}
		}
		// DB_REQ27: @db.update は渡った行をそのまま書くため、後のケースは前のケースの並びに含まれる必要がある
		if row := decl.Row; x.Kind == Update && row != nil && row.To != nil {
			if from, ok := rowParamCases(decl); ok && !contains(from, ir.Val(row.To)) {
				r.errorf(CodeRow, fqn, "効果 %s の @db.update が、行の遷移（%s、%s）と合わない: 渡る行は、前のケースにあり、@db.update は、その行を、そのまま書くので、書いた後の行は %s.%s にならない（行をそのケースにする書き方は、宣言から決まらない。この効果は、デコレータを付けずに、人が書く）",
					fqn, narrowedParams(decl), "as "+ir.Val(row.Classify)+"."+ir.Val(row.To), ir.Val(row.Classify), ir.Val(row.To))
			}
		}
		x.OK = len(r.Errors) == before
	}
}

func uncase(t ir.Type) ir.Type {
	if c, ok := t.(ir.CaseType); ok {
		return c.Of
	}
	return t
}

// rowParamCases は行の引数が絞り込んだケース列を返す（未絞り込みなら false）。
func rowParamCases(decl *ir.Effect) ([]string, bool) {
	for _, p := range decl.Params {
		if p.Name != decl.Row.Param {
			continue
		}
		if c, ok := p.Type.(ir.CaseType); ok && c.Classify == ir.Val(decl.Row.Classify) {
			return c.Cases, true
		}
	}
	return nil, false
}

func narrowedParams(e *ir.Effect) string {
	var parts []string
	for _, p := range e.Params {
		c, ok := p.Type.(ir.CaseType)
		if !ok {
			continue
		}
		cases := make([]string, len(c.Cases))
		for i, name := range c.Cases {
			cases[i] = c.Classify + "." + name
		}
		parts = append(parts, p.Name+" on "+strings.Join(cases, " | "))
	}
	return strings.Join(parts, "、")
}

// conflict は @db.conflict の例外を検証して x.Conflict を決める（DB_REQ29）。
func (r *Reading) conflict(x *EffectDecl, conflicts []ir.Application) {
	if len(conflicts) == 0 {
		return
	}
	fqn := x.Decl.Name
	for _, exc := range refsArg(conflicts[0], "error") {
		decl, _ := ir.As[ir.Exception](r.p.Lookup(exc))
		switch {
		case !contains(x.Decl.Throws, exc):
			r.errorf(CodeConflictExc, fqn, "効果 %s の @db.conflict の例外 %s が、その効果の throws にない（effect fn %s(…): throws %s effects … と書く）", fqn, exc, short(fqn), short(exc))
		case decl != nil && len(decl.Params) > 0:
			r.errorf(CodeConflictExc, fqn, "効果 %s の @db.conflict の例外 %s は、引数を持つ（@db.conflict は、値を埋める書き方を持たない。この効果は、デコレータを付けずに、人が書く）", fqn, exc)
		default:
			x.Conflict = exc
		}
		break // 例外は、効果ごとに一つ（ユニオンを渡しても、最初の一つ）
	}
}

func contains(list []string, name string) bool {
	for _, c := range list {
		if c == name {
			return true
		}
	}
	return false
}

func paramsDisplay(params []ir.OpParam) string {
	if len(params) == 0 {
		return "なし"
	}
	parts := make([]string, len(params))
	for i, p := range params {
		parts[i] = p.Name + ": " + display(p.Type)
	}
	return strings.Join(parts, ", ")
}
