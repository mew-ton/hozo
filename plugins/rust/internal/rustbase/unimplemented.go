package rustbase

import (
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// 未実装の形を当て推量で出力せず RUST-INTERNAL で断る安全網（仕様上拒否する形は noform.go）。

func (e *emitter) notYet(d ir.Decl, what string) {
	name := ir.NameOf(d)
	e.errorf(codeInternal, name, "まだ実装していない: %s（%s %s）", what, ir.KindOf(d), name)
}

func (e *emitter) checkUnimplemented() {
	for _, o := range e.ops {
		d := ir.Decl(*o)
		if sig := e.view.Signature(o.Name); sig != nil && len(sig.Bound) > 0 {
			e.notYet(d, "bind で埋まる引数を持つ op")
		}
	}
}

// reaches は型循環検出の辺（model フィールド・union アーム・optional・case。array / インデックス / scalar は辿らない）で target へ戻るか返す（RUST_REQ4）。
func (e *emitter) reaches(t ir.Type, target string, visited map[string]bool) bool {
	switch x := t.(type) {
	case ir.OptionalType:
		return e.reaches(x.Of, target, visited)
	case ir.CaseType:
		return e.reaches(x.Of, target, visited)
	case ir.RefType:
		if x.Target == target {
			return true
		}
		if visited[x.Target] {
			return false
		}
		visited[x.Target] = true
		switch d := e.lookup(x.Target).(type) {
		case ir.Model:
			if d.Index != nil {
				return false
			}
			for _, f := range d.Fields {
				if e.reaches(f.Type, target, visited) {
					return true
				}
			}
		case ir.Union:
			for _, a := range d.Arms {
				if e.reaches(a.Type, target, visited) {
					return true
				}
			}
		}
	}
	return false
}
