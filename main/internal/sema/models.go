package sema

import (
	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/main/internal/source"
	"github.com/mew-ton/hozo/main/internal/syntax/ast"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// modelJob は model 本体の仕上げ仕事。継承元フィールドをデコレータごと写すため、全宣言とデコレータ適用を下ろした後に実行する。
type modelJob struct {
	sym       *symbol // インライン model では nil
	model     *ir.Model
	body      *ast.ModelBody
	extends   *ast.QualifiedName
	sc        *scope
	overrides [][]ir.Application // body.Overrides と同じ順
	base      *modelJob
	cyclic    bool
	done      bool
}

func (a *analyzer) addModelJob(j *modelJob) {
	if j.body != nil {
		j.overrides = make([][]ir.Application, len(j.body.Overrides))
		for i, o := range j.body.Overrides {
			if o != nil {
				a.addSite(o.Decorators, siteField, j.sc, &j.overrides[i])
			}
		}
	}
	a.bodies = append(a.bodies, j)
}

// finalizeModels は model 継承を展開し、循環・override・フィールド衝突を検査する（TYPE_REQ10 / TYPE_REQ13 / TYPE_REQ14 / TYPE_REQ15）。
func (a *analyzer) finalizeModels() {
	byName := map[string]*modelJob{}
	for _, j := range a.bodies {
		byName[j.model.Name] = j
	}
	for _, j := range a.bodies {
		if j.extends == nil || j.sym == nil {
			continue
		}
		r, ok := a.resolve(*j.extends, j.sc, acModel)
		if !ok {
			continue
		}
		j.base = byName[r.sym.fqn]
		if j.base != nil && j.base.model.Index != nil {
			a.errorf("TYPE_REQ10", j.extends.Span, "model %s の extends の元 %s は、インデックスの model で、継承できない", j.model.Name, j.base.model.Name)
			j.base = nil
		}
	}
	// extends が循環する model は継承元なしとして続行し、後続の override エラーを重ねない。
	for _, j := range a.bodies {
		for b, steps := j.base, 0; b != nil && steps <= len(a.bodies); b, steps = b.base, steps+1 {
			if b == j {
				j.cyclic = true
				break
			}
		}
	}
	for _, j := range a.bodies {
		if j.cyclic {
			a.errorf("TYPE_REQ10", j.extends.Span, "model %s の extends が循環している（%s）", j.model.Name, j.base.model.Name)
		}
	}
	for _, j := range a.bodies {
		if j.cyclic {
			j.base = nil
		}
	}
	for _, j := range a.bodies {
		a.finalizeModel(j)
	}
}

func (a *analyzer) finalizeModel(j *modelJob) {
	if j.done {
		return
	}
	j.done = true
	if j.base == nil {
		a.rejectOverrides(j)
		return
	}
	a.finalizeModel(j.base)
	base := j.base.model
	own := j.model.Fields
	name := j.model.Name

	fields := make([]ir.Field, len(base.Fields))
	for i, f := range base.Fields {
		f.Decorators = append([]ir.Application(nil), f.Decorators...)
		fields[i] = f
	}
	spans := map[string]source.Span{}
	for _, f := range base.Fields {
		spans[f.Name] = a.fields[base.Name][f.Name]
	}

	ext := &ir.ModelExtends{Base: base.Name}
	touched := map[string]source.Span{}
	for i, o := range j.body.Overrides {
		if o == nil {
			continue
		}
		bf := findField(base, o.Name.Name)
		if bf == nil {
			a.errorf("TYPE_REQ10", o.Name.Span, "元の model %s にフィールド %s はないので override できない（足すフィールドには override を書かない）", base.Name, o.Name.Name)
			continue
		}
		a.addRef(o.Name.Span, Target{Kind: TargetField, Decl: base.Name, Name: o.Name.Name, Span: a.fields[base.Name][o.Name.Name]})
		if first, dup := touched[o.Name.Name]; dup {
			a.errorf("TYPE_REQ15", o.Name.Span, "model %s でフィールド %s への override が二度ある", name, o.Name.Name).Related = []diag.Related{related(first, "最初の override")}
			continue
		}
		touched[o.Name.Name] = o.Name.Span
		at := fieldIndex(fields, o.Name.Name)
		if at < 0 {
			continue
		}
		if o.Never {
			if len(o.Decorators) > 0 || o.Doc != nil {
				a.errorf("TYPE_REQ15", o.Name.Span, "なくすフィールド %s には、デコレータも説明も付けられない", o.Name.Name)
			}
			fields = append(fields[:at], fields[at+1:]...)
			delete(spans, o.Name.Name)
			ext.Removed = append(ext.Removed, o.Name.Name)
			continue
		}
		f := &fields[at]
		changed, bad := false, false
		if o.Type != nil {
			t, ok := a.lowerType(o.Type, j.sc)
			if ok {
				a.rejectAmbient(t, o.Type, "model のフィールド "+j.model.Name+"."+o.Name.Name+" の override の型")
			}
			switch {
			case !ok || bf.Type == nil:
				bad = true
			default:
				_, can := a.changeable(bf.Type, t)
				switch {
				case !can:
					a.errorf("TYPE_REQ14", o.Type.NodeSpan(), "フィールド %s の型 %s を %s には変えられない（変えられるのは、元の型をアームに持つ union に広げるか、元の型を継承した型に差し替えるか。main/spec/types.hozo「変えられる型」）", o.Name.Name, typeName(bf.Type), typeName(t))
					bad = true
				case !ir.TypeEqual(bf.Type, t):
					f.Type = t
					changed = true
				}
			}
		}
		if bad && len(o.Decorators) == 0 {
			continue
		}
		if !changed && len(o.Decorators) == 0 {
			what := "型を書かない override には、デコレータが一つ以上要る"
			if o.Type != nil {
				what = "元と等しい型の override には、デコレータが一つ以上要る"
			}
			a.errorf("TYPE_REQ15", o.Name.Span, "フィールド %s への override は何も変えない（%s。説明だけを変えることはできない）", o.Name.Name, what)
			continue
		}
		a.appendOverrideDecorators(f, o, j.overrides[i])
		// 説明は override 側の記述で置き換える（未記載なら消える）。
		f.Description = nil
		if o.Doc != nil {
			f.Description = a.lowerDoc(o.Doc, docContext{ns: j.sc.ns, span: o.Name.Span})
		}
		f.Span = a.irSpan(o.Span)
		spans[o.Name.Name] = o.Name.Span
		ext.Overridden = append(ext.Overridden, o.Name.Name)
	}

	inherited := len(fields)
	for _, f := range own {
		if findField(base, f.Name) != nil {
			span := a.fields[name][f.Name]
			a.errorf("TYPE_REQ13", span, "フィールド %s は元の model %s にある。元のフィールドに触れるときは override を書く（override %s ...）", f.Name, base.Name, f.Name)
			continue
		}
		// 継承フィールドとの大文字小文字・_ のみの違いを検査する（RES_REQ12）。
		for _, bf := range fields[:inherited] {
			if a.reportMemberName("フィールド", memberName{f.Name, a.fields[name][f.Name]}, memberName{bf.Name, spans[bf.Name]}, false) {
				break
			}
		}
		fields = append(fields, f)
		spans[f.Name] = a.fields[name][f.Name]
	}
	j.model.Fields = fields
	j.model.Extends = ext
	a.fields[name] = spans
}

func (a *analyzer) rejectOverrides(j *modelJob) {
	if j.body == nil || j.cyclic {
		return
	}
	for _, o := range j.body.Overrides {
		if o == nil {
			continue
		}
		what := "extends のない model"
		if j.sym == nil {
			what = "その場で書いた model"
		}
		a.errorf("TYPE_REQ10", o.Name.Span, "%s %s には元の model がないので、override は書けない", what, j.model.Name)
	}
}

// appendOverrideDecorators は override のデコレータを継承元の後ろに追加する（重複は DEC_REQ13）。
func (a *analyzer) appendOverrideDecorators(f *ir.Field, o *ast.Override, apps []ir.Application) {
	inherited := map[string]bool{}
	for _, app := range f.Decorators {
		inherited[app.Decorator] = true
	}
	for _, app := range apps {
		if inherited[app.Decorator] {
			a.errorf("DEC_REQ13", a.decoratorSpan(o.Decorators, app), "デコレータ %s は、フィールド %s が元の model から受け継いでいる（同じデコレータは重ねられない）", app.Decorator, o.Name.Name)
			continue
		}
		f.Decorators = append(f.Decorators, app)
	}
}

func (a *analyzer) decoratorSpan(decos []*ast.Decorator, app ir.Application) source.Span {
	for _, d := range decos {
		if a.irSpan(d.Span) == app.Span {
			return d.Name.Span
		}
	}
	if len(decos) > 0 {
		return decos[0].Name.Span
	}
	return source.Span{}
}

func fieldIndex(fields []ir.Field, name string) int {
	for i := range fields {
		if fields[i].Name == name {
			return i
		}
	}
	return -1
}

// changeable は override で型 o を n に変更できるかを返す（widened は union への拡張を含むか）。
func (a *analyzer) changeable(o, n ir.Type) (widened, ok bool) {
	if ir.TypeEqual(o, n) {
		return false, true
	}
	return a.changeableStrict(o, n)
}

func (a *analyzer) changeableStrict(o, n ir.Type) (widened, ok bool) {
	if a.armOf(n, o) {
		return true, true
	}
	if a.inherits(n, o) {
		return false, true
	}
	switch ov := o.(type) {
	case ir.OptionalType:
		if nv, isOpt := n.(ir.OptionalType); isOpt {
			return a.changeableStrict(ov.Of, nv.Of)
		}
	case ir.ArrayType:
		if nv, isArr := n.(ir.ArrayType); isArr {
			return a.changeableStrict(ov.Of, nv.Of)
		}
	}
	return false, false
}

// inherits は x が y を 1 段以上継承しているかを返す（model / scalar 継承。同一型は含まない）。
func (a *analyzer) inherits(x, y ir.Type) bool {
	xr, ok := x.(ir.RefType)
	if !ok {
		return false
	}
	if a.models[xr.Target] != nil {
		yr, ok := y.(ir.RefType)
		if !ok {
			return false
		}
		for j, steps := a.modelJobOf(xr.Target), 0; j != nil && j.base != nil && steps <= len(a.bodies); steps++ {
			j = j.base
			if j.model.Name == yr.Target {
				return true
			}
		}
		return false
	}
	seen := map[string]bool{}
	for s := a.scalarSym(xr.Target); s != nil && !seen[s.fqn]; {
		seen[s.fqn] = true
		sc, ok := a.lower(s).(*ir.Scalar)
		if !ok || sc.Base == nil {
			return false
		}
		if ir.TypeEqual(sc.Base, y) {
			return true
		}
		r, ok := sc.Base.(ir.RefType)
		if !ok {
			return false
		}
		s = a.scalarSym(r.Target)
	}
	return false
}

func (a *analyzer) modelJobOf(fqn string) *modelJob {
	for _, j := range a.bodies {
		if j.model.Name == fqn {
			return j
		}
	}
	return nil
}
