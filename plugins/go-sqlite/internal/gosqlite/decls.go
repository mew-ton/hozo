package gosqlite

import (
	"strconv"
	"strings"

	"github.com/mew-ton/hozo/plugins/db/dbvocab"
	"github.com/mew-ton/hozo/plugins/go/golang"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// dbvocab の read / effect 解析結果を SQLite の表・列・状態単位型（`<状態>Table`）に結び付ける（GOSQL_REQ4〜7 / GOSQL_REQ18 / GOSQL_REQ20）。

type condition struct {
	column  *column
	param   *ir.OpParam // 引数の条件。@db.where なら nil
	literal ir.Literal  // @db.where のリテラル。引数の条件なら nil
}

type read struct {
	decl   *ir.Read
	apps   []ir.Application
	kind   string
	table  *table
	conds  []condition
	latest *column
	ok     bool
}

type effect struct {
	decl     *ir.Effect
	kind     string
	table    *table
	conds    []condition
	conflict string
	ok       bool
}

func conditions(t *table, conds []dbvocab.Condition) []condition {
	var out []condition
	for _, c := range conds {
		out = append(out, condition{column: t.model.column(c.Column.Name), param: c.Param, literal: c.Literal})
	}
	return out
}

// collectReads は db デコレータ付き read を収集し @db.latest の格納型制約（GOSQL_REQ18）を検査する。
func (e *emitter) collectReads() {
	for _, d := range e.ns.Decls {
		decl, ok := ir.As[ir.Read](d)
		if !ok {
			continue
		}
		v := e.vocab.Reads[decl.Name]
		if v == nil {
			continue
		}
		r := &read{decl: decl, apps: v.Apps, kind: v.Kind, table: e.byState[v.Table.State.Name], ok: v.OK}
		r.conds = conditions(r.table, v.Conds)
		e.reads[decl.Name] = r
		if v.Latest == nil {
			continue
		}
		r.latest = r.table.model.column(v.Latest.Name)
		if s := r.latest.store; s != nil && s.decorator != dbvocab.Datetime && s.decorator != dbvocab.Date && s.decorator != dbvocab.Time && s.decorator != dbvocab.Int && s.decorator != dbvocab.Float {
			r.ok = false
			e.errorf(codeSQLLatest, decl.Name, "read %s の @db.latest の列 %q のしまい方が @%s（新しい順に並べられるのは @db.datetime / @db.date / @db.time / @db.int / @db.float の列）", decl.Name, r.latest.name, s.decorator)
		}
	}
}

// goLiteral は @db.where リテラルの Go 表記を返す（@db.float 列の整数は `1.0` 形式）。
func goLiteral(lit ir.Literal, c *column) string {
	float := func(v float64) string {
		s := strconv.FormatFloat(v, 'g', -1, 64)
		if !strings.ContainsAny(s, ".e") {
			s += ".0"
		}
		return s
	}
	switch l := lit.(type) {
	case ir.StringLiteral:
		return strconv.Quote(l.Value)
	case ir.IntLiteral:
		if c.store != nil && c.store.decorator == "db.float" {
			return float(float64(l.Value))
		}
		return strconv.FormatInt(l.Value, 10)
	case ir.FloatLiteral:
		return float(l.Value)
	case ir.BooleanLiteral:
		return strconv.FormatBool(l.Value)
	}
	return "nil"
}

// collectEffects は db デコレータ付き効果を収集し @db.conflict 外の throws 例外（GOSQL_REQ20）を検査する。
func (e *emitter) collectEffects() {
	for _, d := range e.ns.Decls {
		decl, ok := ir.As[ir.Effect](d)
		if !ok {
			continue
		}
		v := e.vocab.Effects[decl.Name]
		if v == nil {
			continue
		}
		x := &effect{decl: decl, kind: v.Kind, table: e.byState[v.Table.State.Name], conflict: v.Conflict, ok: v.OK}
		x.conds = conditions(x.table, v.Conds)
		e.effects[decl.Name] = x
		for _, exc := range decl.Throws {
			if exc == v.Conflict {
				continue
			}
			x.ok = false
			e.errorf(codeSQLThrows, decl.Name, "効果 %s の throws の例外 %s を、このトランスパイラは投げられない（db のデコレータで中身を作る効果が投げるのは、@db.conflict が名指しした例外だけ）", decl.Name, exc)
		}
	}
}

// unit は生成する `<状態>Table` 型の構成（GOSQL_REQ4）。
type unit struct {
	goName   string // 型の名前
	fqn      string // 状態の FQN
	iface    string // 基底の口の名前（<状態>State）
	table    *table
	builtins []string
	// missing は db デコレータ未付与で自動生成できない read / effect の FQN。
	reads   []*read
	effects []*effect
	missing []string
}

// complete は基底状態単位の全メソッドを実装するか（`var _` 出力判定）。
func (u *unit) complete() bool { return len(u.missing) == 0 }

// collectUnits は基底の表状態単位に対応する生成型一覧を構築する（非表状態・述語状態分類は人手実装）。
func (e *emitter) collectUnits() {
	for _, su := range e.shape.States {
		t := e.byState[su.FQN]
		if t == nil {
			continue
		}
		u := &unit{goName: golang.Capitalize(short(su.FQN)) + "Table", fqn: su.FQN, iface: su.TypeName, table: t, builtins: su.Builtins}
		if len(u.builtins) > 0 {
			t.model.usesArgs = true
		}
		for _, fqn := range su.Reads {
			if r := e.reads[fqn]; r != nil {
				u.reads = append(u.reads, r)
			} else {
				u.missing = append(u.missing, fqn)
			}
		}
		for _, fqn := range su.Effects {
			x := e.effects[fqn]
			if x == nil {
				u.missing = append(u.missing, fqn)
				continue
			}
			u.effects = append(u.effects, x)
			if x.ok && x.kind != decoratorDelete {
				t.model.usesArgs = true
			}
		}
		e.units = append(e.units, u)
	}
}
