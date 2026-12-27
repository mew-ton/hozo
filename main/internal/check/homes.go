package check

import (
	"fmt"
	"slices"

	"github.com/mew-ton/hozo/main/internal/config"
	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

func CheckHomes(p *ir.Program, cfg *config.Config, units []Unit) []diag.Diagnostic {
	return Checker{}.CheckHomes(p, cfg, units)
}

// CheckHomes は CFG_REQ15（出力が使う他名前空間 M に同じ基底の出力がない。別プロジェクトなら相手の単位を、語彙の名前空間なら語彙の持ち主の単位も引く）。
// 基底未定の単位（CFG_REQ13）は対象外。Compute 済みの Program を前提とする。
func (c Checker) CheckHomes(p *ir.Program, cfg *config.Config, units []Unit) []diag.Diagnostic {
	if p == nil || cfg == nil {
		return nil
	}
	file := cfg.Path
	if file == "" {
		file = config.FileName
	}
	ix := newIndex(p)
	outs := outputs(p, cfg, units)
	// has[B][M]: 名前空間 M が基底 B の出力を持つか
	has := map[string]map[string]bool{}
	for i := range cfg.Units {
		if i >= len(units) || units[i].Base == "" {
			continue
		}
		if has[units[i].Base] == nil {
			has[units[i].Base] = map[string]bool{}
		}
		for _, name := range outs[i] {
			has[units[i].Base][name] = true
		}
	}
	// 語彙の名前空間は、語彙の持ち主の単位の出力も、置き場になる（Program.vocabularyOwners の名前空間は、語彙が宣言するものだけ）
	for _, o := range p.VocabularyOwners {
		for name, list := range o.Namespaces {
			for _, nc := range list {
				if has[nc.Base] == nil {
					has[nc.Base] = map[string]bool{}
				}
				has[nc.Base][name] = true
			}
		}
	}
	var diags []diag.Diagnostic
	for i := range cfg.Units {
		if i >= len(units) || units[i].Base == "" {
			continue
		}
		u := &cfg.Units[i]
		reported := map[string]bool{}
		for _, name := range outs[i] {
			for _, use := range uses(ix, name, units[i].Files) {
				if use.Project != nil {
					key := sprintf("%d\x00%s", *use.Project, use.Namespace)
					if reported[key] || int(*use.Project) >= len(p.Projects) {
						continue
					}
					other := &p.Projects[*use.Project]
					if hasBase(other.Namespaces[use.Namespace], units[i].Base) {
						continue
					}
					reported[key] = true
					diags = append(diags, diag.Diagnostic{Severity: diag.Error, Code: "CFG_REQ15", File: file,
						Message: fmt.Sprintf("%d 番目の [[emit]]（namespace = %q）は、projects で読んだ %s の %s を使うが、%s に、%s を出力する %s の単位がない。"+
							"%s の hozo.toml に、[[emit]] namespace = %q、transpilers = [%q] の単位を足す",
							u.Index, u.Namespace, other.Dir, use.Decl, other.Dir, displayNamespace(use.Namespace), units[i].Base, other.Dir, use.Namespace, units[i].Base)})
					continue
				}
				if has[units[i].Base][use.Namespace] || reported[use.Namespace] {
					continue
				}
				reported[use.Namespace] = true
				diags = append(diags, diag.Diagnostic{Severity: diag.Error, Code: "CFG_REQ15", File: file,
					Message: fmt.Sprintf("%d 番目の [[emit]]（namespace = %q）は %s を使うが、%s を出力する %s の単位がない。"+
						"[[emit]] namespace = %q、transpilers = [%q] の単位を足す",
						u.Index, u.Namespace, use.Decl, displayNamespace(use.Namespace), units[i].Base, use.Namespace, units[i].Base)})
			}
		}
	}
	return diags
}

func hasBase(confs []ir.NamespaceConfig, base string) bool {
	for i := range confs {
		if confs[i].Base == base {
			return true
		}
	}
	return false
}

func displayNamespace(ns string) string {
	if ns == "" {
		return "グローバルの名前空間"
	}
	return ns
}

// uses は名前空間 nsName の出力が使う、別の名前空間（か、別のプロジェクト）の宣言を、名前空間ごとに、最初の一つずつ返す。
// op は、files にあるものだけを数える。
func uses(ix *index, nsName string, files []string) []ir.Use {
	ns := ix.p.Namespace(nsName)
	if ns == nil {
		return nil
	}
	var out []ir.Use
	seen := map[string]bool{}
	for _, d := range ns.Decls {
		if d == nil {
			continue
		}
		if o, ok := d.(ir.Op); ok && !contains(files, o.Span.File) {
			continue
		}
		for _, u := range usesOf(d) {
			key := u.Namespace
			if u.Project != nil {
				key = sprintf("%d\x00%s", *u.Project, u.Namespace)
			}
			if seen[key] {
				continue
			}
			seen[key] = true
			out = append(out, u)
		}
	}
	return out
}

func usesOf(d ir.Decl) []ir.Use {
	switch x := d.(type) {
	case ir.Model:
		return x.Uses
	case ir.Scalar:
		return x.Uses
	case ir.Union:
		return x.Uses
	case ir.Exception:
		return x.Uses
	case ir.State:
		return x.Uses
	case ir.Read:
		return x.Uses
	case ir.Effect:
		return x.Uses
	case ir.Classify:
		return x.Uses
	case ir.Op:
		return x.Uses
	}
	return nil
}

// withUses は宣言 d の Uses を埋めた宣言を返す。Uses を持たない種類は、そのまま返す。
func withUses(ix *index, nsName string, d ir.Decl) ir.Decl {
	found := declUses(ix, nsName, d)
	switch x := d.(type) {
	case ir.Model:
		x.Uses = found
		return x
	case ir.Scalar:
		x.Uses = found
		return x
	case ir.Union:
		x.Uses = found
		return x
	case ir.Exception:
		x.Uses = found
		return x
	case ir.State:
		x.Uses = found
		return x
	case ir.Read:
		x.Uses = found
		return x
	case ir.Effect:
		x.Uses = found
		return x
	case ir.Classify:
		x.Uses = found
		return x
	case ir.Op:
		x.Uses = found
		return x
	}
	return d
}

// declUses は名前空間 nsName の宣言 d の出力が使う、別の名前空間（か、別のプロジェクト）の宣言（最初に出た順で、一度ずつ）。
func declUses(ix *index, nsName string, d ir.Decl) []ir.Use {
	out := []ir.Use{}
	if ir.Base(d).Project != nil {
		return out
	}
	seen := map[string]bool{}
	// 指した宣言（同じ名前空間のものも含む）。最初に出た順
	var reached []string
	decl := func(fqn string) {
		target, known := ix.decls[fqn]
		if !known {
			return
		}
		if !slices.Contains(reached, fqn) {
			reached = append(reached, fqn)
		}
		m := ix.namespaceOf(fqn)
		project := ir.Base(target).Project
		if project == nil && m == nsName {
			return
		}
		if seen[fqn] {
			return
		}
		seen[fqn] = true
		out = append(out, ir.Use{Decl: fqn, Namespace: m, Project: project})
	}
	var typ func(t ir.Type)
	typ = func(t ir.Type) {
		switch x := t.(type) {
		case ir.RefType:
			decl(x.Target)
		case ir.OptionalType:
			typ(x.Of)
		case ir.ArrayType:
			typ(x.Of)
		case ir.CaseType:
			typ(x.Of)
		}
	}
	params := func(ps []ir.OpParam) {
		for _, p := range ps {
			typ(p.Type)
		}
	}
	signature := func(o *ir.Op) {
		params(o.Params)
		typ(o.Returns)
	}
	// 述語で決まる分類で絞り込んだ型は、基底が判定関数を呼ぶため分類の名前空間を使う
	narrowing := func(t ir.Type) {
		if c, ok := t.(ir.CaseType); ok {
			if cl, ok := ir.As[ir.Classify](ix.decls[c.Classify]); ok && cl.DecidedBy == ir.DecidedPredicate {
				if _, isState := cl.SubjectStates(); !isState {
					decl(cl.Name)
				}
			}
		}
	}
	inside := func(d ir.Decl) {
		switch x := d.(type) {
		case ir.Model:
			for _, f := range x.Fields {
				typ(f.Type)
			}
			if x.Index != nil {
				typ(x.Index.Key)
				typ(x.Index.Value)
			}
		case ir.Scalar:
			typ(x.Base)
		case ir.Union:
			for _, a := range x.Arms {
				typ(a.Type)
			}
		case ir.Exception:
			params(x.Params)
			if x.Shape != nil {
				decl(*x.Shape)
			}
		}
	}
	switch x := d.(type) {
	case ir.Model, ir.Scalar, ir.Union, ir.Exception:
		inside(d)
	case ir.State:
		typ(x.Type)
	case ir.Read:
		params(x.Params)
		typ(x.Returns)
	case ir.Effect:
		params(x.Params)
		for _, e := range x.Throws {
			decl(e)
		}
		for _, p := range x.Params {
			narrowing(p.Type)
		}
	case ir.Classify:
		typ(x.SubjectType())
		for _, cs := range x.Cases {
			for _, as := range cs.As {
				typ(as.Type)
			}
		}
	case ir.Op:
		signature(&x)
		for _, e := range x.Signature.Exceptions {
			decl(e)
		}
		if x.Body == nil {
			narrowing(x.Returns)
			break
		}
		eachStep(x.Body, steps{
			call: func(c *ir.Call) {
				if callee := ix.op(c.CalledOp()); callee != nil {
					signature(callee)
				}
			},
			val: typ,
			throw: func(t *ir.ThrowBody) {
				// 受けた例外の投げ直しは、例外を名指さない
				decl(t.Exception)
				if thrown, ok := ir.As[ir.Exception](ix.decls[t.Exception]); ok {
					params(thrown.Params)
				}
			},
		})
		eachMatch(x.Body, func(m *ir.Match) {
			cl, ok := ir.As[ir.Classify](ix.decls[m.Classify])
			if !ok {
				return
			}
			if _, isState := cl.SubjectStates(); cl.DecidedBy == ir.DecidedPredicate && !isState {
				decl(cl.Name)
			}
			for _, arm := range m.Arms {
				for _, cs := range cl.Cases {
					if !slices.Contains(arm.Cases, cs.Name) {
						continue
					}
					for _, e := range cs.Exceptions {
						decl(e)
					}
				}
			}
		})
		// 本体で作る値と読む値の型は、指した型の中を辿った先にもある
		for i := 0; i < len(reached); i++ {
			inside(ix.decls[reached[i]])
		}
	}
	return out
}

// steps は、配線の本体の文から拾うもの: 呼び出し、val の型、throw。
type steps struct {
	call  func(c *ir.Call)
	val   func(t ir.Type)
	throw func(t *ir.ThrowBody)
}

// eachStep は配線の本体の、呼び出し、val の型、throw を、書いた順に渡す。match は、アームを書いた順に、ブロックのアームは、中の文の順に辿る。
// val は、入れる式の後に、型。
func eachStep(w *ir.Wiring, to steps) {
	var stmts func(list []ir.Statement)
	var expr func(e ir.Expr)
	expr = func(e ir.Expr) {
		switch x := e.(type) {
		case ir.CallExpr:
			to.call(&x.Call)
		case ir.MatchExpr:
			for j := range x.Match.Arms {
				switch body := x.Match.Arms[j].Body.(type) {
				case ir.CallExpr:
					to.call(&body.Call)
				case ir.ThrowBody:
					to.throw(&body)
				case ir.BlockBody:
					stmts(body.Statements)
					if body.Value != nil {
						expr(body.Value)
					}
				}
			}
		}
	}
	stmts = func(list []ir.Statement) {
		for _, st := range list {
			switch s := st.(type) {
			case ir.DisjointStmt:
				for _, arm := range s.Arms {
					stmts(arm.Statements)
				}
			case ir.ForStmt:
				stmts(s.Body)
			case ir.TryStmt:
				stmts(s.Body)
				stmts(s.Catch.Body)
			case ir.ThrowStmt:
				to.throw(&s.Throw)
			default:
				if e, _, ok := stmtExpr(st); ok {
					expr(e)
				}
				if v, isVal := st.(ir.ValStmt); isVal {
					to.val(v.Type)
				}
			}
		}
	}
	stmts(w.Statements)
}

func eachMatch(w *ir.Wiring, fn func(m *ir.Match)) {
	walkStmts(w.Statements, func(st ir.Statement, _ []int) {
		if e, _, ok := stmtExpr(st); ok {
			if m, isMatch := e.(ir.MatchExpr); isMatch {
				fn(&m.Match)
			}
		}
	})
}
