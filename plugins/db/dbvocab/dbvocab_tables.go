package dbvocab

import (
	"strconv"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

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
