package leanbase

import (
	"fmt"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
)

// writer は、Spec.lean の型を、使われる型を先に、一度ずつ書く（LEAN_REQ2）。
type writer struct {
	program *ir.Program
	ns      string
	types   strings.Builder
	written map[string]bool
	open    map[string]bool
	errs    []plugin.Diagnostic
}

// subject は、印の付いた分類の対象の型を書き、その Lean の型を返す。書けなければ、診断を足して false。
func (w *writer) subject(p proof) (string, bool) {
	c := p.classify
	var t ir.Type
	switch s := c.Subject.(type) {
	case ir.TypeSubject:
		t = s.Type
	case ir.OpSubject:
		t = s.Type
	}
	if _, predicate := c.DecidedBy.(ir.DecidedByPredicate); !predicate || t == nil {
		w.errs = append(w.errs, plugin.Diagnostic{Code: codeClassify, At: ir.Opt(p.at),
			Message: fmt.Sprintf("印 lean.designProof を付けられるのは、述語で決まる、値の分類と op の分類だけ: %s", p.at)})
		return "", false
	}
	w.open = map[string]bool{}
	s, ok := w.typ(t, p.at)
	return s, ok
}

func (w *writer) typ(t ir.Type, at string) (string, bool) {
	switch t := t.(type) {
	case ir.CoreType:
		switch t.Name.(type) {
		case ir.CoreNameString:
			return "String", true
		case ir.CoreNameInt:
			return "Int", true
		case ir.CoreNameFloat:
			return "Float", true
		case ir.CoreNameBoolean:
			return "Bool", true
		}
	case ir.OptionalType:
		if s, ok := w.typ(t.Of, at); ok {
			return "(Option " + s + ")", true
		}
		return "", false
	case ir.ArrayType:
		if s, ok := w.typ(t.Of, at); ok {
			return "(List " + s + ")", true
		}
		return "", false
	case ir.RefType:
		if w.decl(t.Target, at) {
			return ident(strings.TrimPrefix(t.Target, w.ns+".")), true
		}
		return "", false
	}
	if c, ok := t.(ir.CoreType); ok {
		return w.reject(at, ir.Text(c.Name))
	}
	return w.reject(at, ir.KindOf(t))
}

// decl は、N の model か scalar を、まだなら書く。
func (w *writer) decl(fqn, at string) bool {
	if w.written[fqn] {
		return true
	}
	if w.open[fqn] {
		_, ok := w.reject(at, fqn+"（自分に戻る型）")
		return ok
	}
	name, inN := strings.CutPrefix(fqn, w.ns+".")
	if !inN || strings.Contains(name, ".") {
		_, ok := w.reject(at, fqn+"（"+w.ns+" の外の型）")
		return ok
	}
	w.open[fqn] = true
	defer delete(w.open, fqn)
	switch d := w.program.Lookup(fqn).(type) {
	case ir.Model:
		if d.Index != nil {
			break
		}
		fields := make([]string, len(d.Fields))
		for i, f := range d.Fields {
			s, ok := w.typ(f.Type, at)
			if !ok {
				return false
			}
			fields[i] = fmt.Sprintf("  %s : %s\n", ident(f.Name), bare(s))
		}
		w.written[fqn] = true
		fmt.Fprintf(&w.types, "structure %s where\n%s\n", ident(name), strings.Join(fields, ""))
		return true
	case ir.Scalar:
		if d.Base == nil {
			break
		}
		s, ok := w.typ(d.Base, at)
		if !ok {
			return false
		}
		w.written[fqn] = true
		fmt.Fprintf(&w.types, "abbrev %s := %s\n\n", ident(name), bare(s))
		return true
	}
	_, ok := w.reject(at, fqn)
	return ok
}

// bare は、型の外側の括弧を外す。
func bare(s string) string {
	return strings.TrimSuffix(strings.TrimPrefix(s, "("), ")")
}

func (w *writer) reject(at, what string) (string, bool) {
	w.errs = append(w.errs, plugin.Diagnostic{Code: codeType, At: ir.Opt(at),
		Message: fmt.Sprintf("%s の対象の型に、Lean に書けない型がある: %s", at, what)})
	return "", false
}

// keywords は、Lean で名前にできない語。名前がこれなら «» で囲む。
var keywords = map[string]bool{
	"abbrev": true, "at": true, "by": true, "calc": true, "class": true, "def": true, "deriving": true, "do": true, "else": true,
	"end": true, "example": true, "for": true, "from": true, "fun": true, "have": true, "if": true, "import": true, "in": true,
	"inductive": true, "instance": true, "let": true, "match": true, "mutual": true, "namespace": true, "open": true,
	"return": true, "section": true, "show": true, "structure": true, "then": true, "theorem": true, "universe": true,
	"variable": true, "where": true, "with": true, "Type": true, "Prop": true, "Sort": true,
}

func ident(name string) string {
	if keywords[name] {
		return "«" + name + "»"
	}
	return name
}
