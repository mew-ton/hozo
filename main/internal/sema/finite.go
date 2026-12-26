package sema

import (
	"sort"
	"strings"

	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/main/internal/source"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

type finiteNode struct {
	fqn   string
	span  source.Span
	model *ir.Model
	union *ir.Union
	ok    bool // 有限の値を持てるか
}

type finiteEdge struct {
	step string
	to   *finiteNode
}

// finiteNodes は model（合成 model を含む）とアームを持つ union を、FQN の表と宣言順の並びで返す。
func (a *analyzer) finiteNodes() (map[string]*finiteNode, []*finiteNode) {
	nodes := map[string]*finiteNode{}
	bodySpan := map[*ir.Model]source.Span{}
	for _, j := range a.bodies {
		if j.body != nil {
			bodySpan[j.model] = j.body.Span
		}
	}
	for fqn, m := range a.models {
		n := &finiteNode{fqn: fqn, model: m}
		if s := a.syms[fqn]; s != nil {
			n.span = s.nameSpan
		} else if sp, ok := bodySpan[m]; ok {
			n.span = sp
		} else {
			continue
		}
		nodes[fqn] = n
	}
	for fqn, s := range a.syms {
		if s.kind != kindUnion {
			continue
		}
		if u, ok := s.decl.(*ir.Union); ok && u.Variant == ir.UnionArms && len(u.Arms) > 0 {
			nodes[fqn] = &finiteNode{fqn: fqn, span: s.nameSpan, union: u}
		}
	}
	order := make([]*finiteNode, 0, len(nodes))
	for _, n := range nodes {
		order = append(order, n)
	}
	sort.Slice(order, func(i, j int) bool {
		x, y := order[i], order[j]
		if fx, fy := a.fileOrder[x.span.File], a.fileOrder[y.span.File]; fx != fy {
			return fx < fy
		}
		if x.span.Start != y.span.Start {
			return x.span.Start < y.span.Start
		}
		return x.fqn < y.fqn
	})
	return nodes, order
}

// checkFiniteTypes は TYPE_REQ18（必須フィールド・union アーム経由で自己循環し有限値を作れない型）を検査する。
// 不動点計算で有限値を持てる型を確定し、残った強連結成分ごとに先頭の宣言で 1 件だけ報告する。
func (a *analyzer) checkFiniteTypes() {
	nodes, order := a.finiteNodes()
	target := func(t ir.Type) *finiteNode {
		for {
			switch tt := t.(type) {
			case ir.CaseType:
				t = tt.Of
				continue
			case ir.RefType:
				return nodes[tt.Target]
			}
			return nil
		}
	}
	edges := func(n *finiteNode) (out []finiteEdge, free bool) {
		if n.model != nil {
			if n.model.Index != nil {
				return nil, false // インデックス型 model は空マップで有限値を持てる
			}
			for _, f := range n.model.Fields {
				if to := target(f.Type); to != nil {
					out = append(out, finiteEdge{step: n.fqn + "." + f.Name, to: to})
				}
			}
			return out, false
		}
		for _, arm := range n.union.Arms {
			to := target(arm.Type)
			if to == nil {
				free = true
				continue
			}
			out = append(out, finiteEdge{step: n.fqn + "." + arm.Name, to: to})
		}
		return out, free
	}

	for changed := true; changed; {
		changed = false
		for _, n := range order {
			if n.ok {
				continue
			}
			out, free := edges(n)
			ok := true
			if n.union != nil {
				ok = free
				for _, e := range out {
					ok = ok || e.to.ok
				}
			} else {
				for _, e := range out {
					ok = ok && e.to.ok
				}
			}
			if ok {
				n.ok, changed = true, true
			}
		}
	}

	stuck := func(n *finiteNode) []finiteEdge {
		var out []finiteEdge
		all, _ := edges(n)
		for _, e := range all {
			if !e.to.ok {
				out = append(out, e)
			}
		}
		return out
	}
	reported := map[*finiteNode]bool{}
	for _, start := range order {
		if start.ok || reported[start] {
			continue
		}
		path := finiteCycle(start, stuck)
		if path == nil {
			continue
		}
		for n := range finiteReach(start, stuck) {
			if finiteReach(n, stuck)[start] {
				reported[n] = true
			}
		}
		steps := make([]string, 0, len(path)+1)
		rel := make([]diag.Related, 0, len(path))
		at := start
		for _, e := range path {
			steps = append(steps, e.step)
			rel = append(rel, related(at.span, "輪の上の宣言: %s", at.fqn))
			at = e.to
		}
		// インライン model はアーム名と同じ FQN を持つため末尾の重複を避ける。
		if steps[len(steps)-1] != start.fqn {
			steps = append(steps, start.fqn)
		}
		a.errorf("TYPE_REQ18", start.span,
			"%s %s は、値を、有限に作れない（%s と辿って、自分に戻る）。輪の上のフィールドを、省略できる型（T?）か、並び（T[]）にするか、union に、戻らないアームを足す",
			finiteKind(start), start.fqn, strings.Join(steps, " → ")).Related = rel
	}
}

// checkNarrowedCycles は TYPE_REQ25（絞り込んだ型から自分に戻る宣言）を検査する。
// TYPE_REQ18 と違い、T? と T[] とインデックスの値も辿る。
func (a *analyzer) checkNarrowedCycles() {
	nodes, order := a.finiteNodes()
	target := func(t ir.Type) (to *finiteNode, narrowed bool) {
		for {
			switch tt := t.(type) {
			case ir.CaseType:
				t, narrowed = tt.Of, true
			case ir.OptionalType:
				t = tt.Of
			case ir.ArrayType:
				t = tt.Of
			case ir.RefType:
				return nodes[tt.Target], narrowed
			default:
				return nil, false
			}
		}
	}
	links := func(n *finiteNode, narrowedOnly bool) (out []finiteEdge) {
		add := func(name string, t ir.Type) {
			if to, narrowed := target(t); to != nil && (narrowed || !narrowedOnly) {
				out = append(out, finiteEdge{step: n.fqn + "." + name, to: to})
			}
		}
		if n.model != nil {
			for _, f := range n.model.Fields {
				add(f.Name, f.Type)
			}
			if x := n.model.Index; x != nil {
				add("["+x.Name+"]", x.Value)
			}
			return out
		}
		for _, arm := range n.union.Arms {
			add(arm.Name, arm.Type)
		}
		return out
	}
	all := func(n *finiteNode) []finiteEdge { return links(n, false) }

	reported := map[*finiteNode]bool{}
	for _, n := range order {
		for _, e := range links(n, true) {
			if e.to != n && !finiteReach(e.to, all)[n] {
				continue
			}
			at := n
			if n.model != nil && n.model.SynthesizedFrom != nil {
				at = nodes[*n.model.SynthesizedFrom]
			}
			if at != nil && !reported[at] {
				reported[at] = true
				a.errorf("TYPE_REQ25", at.span,
					"%s %s は、%s の絞り込んだ型（T on C.K）から辿って、自分に戻る。輪の中には、絞り込んだ型を書けない。絞り込む前の型で持ち、絞り込みは op の引数に書く",
					finiteKind(at), at.fqn, e.step)
			}
			break
		}
	}
}

func finiteKind(n *finiteNode) string {
	if n.union != nil {
		return "union"
	}
	return "model"
}

func finiteReach(start *finiteNode, stuck func(*finiteNode) []finiteEdge) map[*finiteNode]bool {
	seen := map[*finiteNode]bool{}
	queue := []*finiteNode{start}
	for len(queue) > 0 {
		n := queue[0]
		queue = queue[1:]
		for _, e := range stuck(n) {
			if !seen[e.to] {
				seen[e.to] = true
				queue = append(queue, e.to)
			}
		}
	}
	return seen
}

// finiteCycle は start から start に戻る最短の循環辺列を BFS で返す。
func finiteCycle(start *finiteNode, stuck func(*finiteNode) []finiteEdge) []finiteEdge {
	type item struct {
		n    *finiteNode
		path []finiteEdge
	}
	seen := map[*finiteNode]bool{}
	queue := []item{{n: start}}
	for len(queue) > 0 {
		it := queue[0]
		queue = queue[1:]
		for _, e := range stuck(it.n) {
			path := append(append([]finiteEdge{}, it.path...), e)
			if e.to == start {
				return path
			}
			if !seen[e.to] {
				seen[e.to] = true
				queue = append(queue, item{n: e.to, path: path})
			}
		}
	}
	return nil
}
