package lsp

import (
	"strings"

	"github.com/mew-ton/hozo/main/internal/sema"
	"github.com/mew-ton/hozo/main/internal/source"
	"github.com/mew-ton/hozo/main/internal/syntax"
	"github.com/mew-ton/hozo/main/internal/syntax/ast"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// declEntry は宣言側の名前トークン位置。sema.Ref は参照側しか持たないため構文木から引く。
type declEntry struct {
	span   source.Span
	target sema.Target
}

// fileAST は FileID の構文木を解析ごとにキャッシュする（Project は構文木を保持しないため）。
func (s *server) fileAST(id source.FileID) *ast.File {
	if f, ok := s.asts[id]; ok {
		return f
	}
	f, _ := syntax.Parse(s.proj.Files, id)
	s.asts[id] = f
	return f
}

func (s *server) declIndex(id source.FileID) []declEntry {
	if e, ok := s.declIdx[id]; ok {
		return e
	}
	var entries []declEntry
	add := func(span source.Span, t sema.Target) {
		t.Span = span
		entries = append(entries, declEntry{span: span, target: t})
	}
	// DocComment のタグは sema.Ref に残らないためここで収集し、@throws / @see は索引構築後に解決する。
	var tags []pendingTag
	docTags := func(doc *ast.DocComment, ns, owner string, params map[string]source.Span, paramKind sema.TargetKind) {
		if doc == nil {
			return
		}
		for i := range doc.Tags {
			tag := &doc.Tags[i]
			switch tag.Kind {
			case ast.DocParam:
				if sp, ok := params[tag.Name.String()]; ok {
					tags = append(tags, pendingTag{span: tag.Name.Span, target: &sema.Target{Kind: paramKind, Decl: owner, Name: tag.Name.String(), Span: sp}})
				}
			case ast.DocThrows, ast.DocSee:
				tags = append(tags, pendingTag{span: tag.Name.Span, ns: ns, name: tag.Name.String()})
			}
		}
	}
	declWithParams := func(ns string, name ast.Ident, ps []*ast.OpParam, doc *ast.DocComment) {
		fqn := joinNS(ns, name.Name)
		add(name.Span, sema.Target{Kind: sema.TargetDecl, Decl: fqn})
		params := map[string]source.Span{}
		for _, p := range ps {
			if p == nil {
				continue
			}
			add(p.Name.Span, sema.Target{Kind: sema.TargetOpParam, Decl: fqn, Name: p.Name.Name})
			params[p.Name.Name] = p.Name.Span
		}
		docTags(doc, ns, fqn, params, sema.TargetOpParam)
	}
	var walk func(decls []ast.Decl, ns string)
	walk = func(decls []ast.Decl, ns string) {
		for _, d := range decls {
			switch d := d.(type) {
			case *ast.NamespaceDecl:
				fqn := joinNS(ns, d.Name.String())
				prefix := ns
				for _, seg := range d.Name.Segments {
					prefix = joinNS(prefix, seg.Name)
					add(seg.Span, sema.Target{Kind: sema.TargetNamespace, Decl: prefix})
				}
				walk(d.Decls, fqn)
			case *ast.BindDecl:
				// bind の名前は状態参照であり sema.Refs に含まれる。
			case *ast.ModelDecl:
				docTags(d.Doc, ns, "", nil, sema.TargetDecl)
				fqn := joinNS(ns, d.Name.Name)
				add(d.Name.Span, sema.Target{Kind: sema.TargetDecl, Decl: fqn})
				if d.Body != nil {
					for _, f := range d.Body.Fields {
						add(f.Name.Span, sema.Target{Kind: sema.TargetField, Decl: fqn, Name: f.Name.Name})
					}
				}
			case *ast.ScalarDecl:
				docTags(d.Doc, ns, "", nil, sema.TargetDecl)
				add(d.Name.Span, sema.Target{Kind: sema.TargetDecl, Decl: joinNS(ns, d.Name.Name)})
			case *ast.UnionDecl:
				docTags(d.Doc, ns, "", nil, sema.TargetDecl)
				fqn := joinNS(ns, d.Name.Name)
				add(d.Name.Span, sema.Target{Kind: sema.TargetDecl, Decl: fqn})
				for _, m := range d.Members {
					if m.Arm != nil {
						add(m.Arm.Span, sema.Target{Kind: sema.TargetArm, Decl: fqn, Name: m.Arm.Name})
						if m.Type != nil && m.Type.Body != nil {
							inline := fqn + "." + m.Arm.Name
							for _, f := range m.Type.Body.Fields {
								add(f.Name.Span, sema.Target{Kind: sema.TargetField, Decl: inline, Name: f.Name.Name})
							}
						}
					}
				}
			case *ast.StateDecl:
				docTags(d.Doc, ns, "", nil, sema.TargetDecl)
				add(d.Name.Span, sema.Target{Kind: sema.TargetDecl, Decl: joinNS(ns, d.Name.Name)})
			case *ast.ExceptionDecl:
				declWithParams(ns, d.Name, d.Params, d.Doc)
			case *ast.EffectDecl:
				declWithParams(ns, d.Name, d.Params, d.Doc)
			case *ast.ReadDecl:
				declWithParams(ns, d.Name, d.Params, d.Doc)
			case *ast.ClassifyDecl:
				docTags(d.Doc, ns, "", nil, sema.TargetDecl)
				fqn := joinNS(ns, d.Name.Name)
				add(d.Name.Span, sema.Target{Kind: sema.TargetDecl, Decl: fqn})
				for _, c := range d.Cases {
					add(c.Name.Span, sema.Target{Kind: sema.TargetCase, Decl: fqn, Name: c.Name.Name})
				}
			case *ast.DecoratorDecl:
				fqn := joinNS(ns, d.Name.Name)
				add(d.Name.Span, sema.Target{Kind: sema.TargetDecl, Decl: fqn})
				params := map[string]source.Span{}
				for _, p := range d.Params {
					add(p.Name.Span, sema.Target{Kind: sema.TargetDecoratorParam, Decl: fqn, Name: p.Name.Name})
					params[p.Name.Name] = p.Name.Span
				}
				if wp := d.Wrapped; wp != nil {
					// 包んだ関数の引数は適用側が書く引数ではないため @param の解決対象には入れない。
					add(wp.Name.Span, sema.Target{Kind: sema.TargetDecoratorParam, Decl: fqn, Name: wp.Name.Name})
				}
				docTags(d.Doc, ns, fqn, params, sema.TargetDecoratorParam)
			case *ast.OpDecl:
				fqn := joinNS(ns, d.Name.Name)
				add(d.Name.Span, sema.Target{Kind: sema.TargetDecl, Decl: fqn})
				params := map[string]source.Span{}
				for _, p := range d.Params {
					add(p.Name.Span, sema.Target{Kind: sema.TargetOpParam, Decl: fqn, Name: p.Name.Name})
					params[p.Name.Name] = p.Name.Span
				}
				docTags(d.Doc, ns, fqn, params, sema.TargetOpParam)
				if d.Body != nil {
					var stmts func(list []ast.Stmt)
					stmts = func(list []ast.Stmt) {
						for _, st := range list {
							switch c := st.(type) {
							case *ast.ValStmt:
								add(c.Name.Span, sema.Target{Kind: sema.TargetBinding, Decl: fqn, Name: c.Name.Name})
							case *ast.DisjointStmt:
								for _, arm := range c.Arms {
									stmts(arm.Stmts)
								}
							case *ast.ForStmt:
								add(c.Var.Span, sema.Target{Kind: sema.TargetBinding, Decl: fqn, Name: c.Var.Name})
								if c.Body != nil {
									stmts(c.Body.Stmts)
								}
							case *ast.TryStmt:
								if c.Body != nil {
									stmts(c.Body.Stmts)
								}
								add(c.Name.Span, sema.Target{Kind: sema.TargetBinding, Decl: fqn, Name: c.Name.Name})
								if c.Catch != nil {
									stmts(c.Catch.Stmts)
								}
							}
						}
					}
					stmts(d.Body.Stmts)
				}
			}
		}
	}
	if f := s.fileAST(id); f != nil {
		walk(f.Decls, "")
	}
	s.declIdx[id] = entries
	s.pendingTags[id] = tags
	return entries
}

type pendingTag struct {
	span   source.Span
	target *sema.Target
	ns     string
	name   string
}

func (s *server) docRefIndex(id source.FileID) []declEntry {
	if e, ok := s.docRefIdx[id]; ok {
		return e
	}
	s.declIndex(id)
	var entries []declEntry
	for _, tag := range s.pendingTags[id] {
		if tag.target != nil {
			entries = append(entries, declEntry{span: tag.span, target: *tag.target})
			continue
		}
		if fqn, sp, ok := s.resolveDocName(tag.ns, tag.name); ok {
			entries = append(entries, declEntry{span: tag.span, target: sema.Target{Kind: sema.TargetDecl, Decl: fqn, Span: sp}})
		}
	}
	s.docRefIdx[id] = entries
	return entries
}

func joinNS(ns, name string) string {
	if ns == "" {
		return name
	}
	return ns + "." + name
}

// contains は off が範囲内かを返す。カーソルは文字間にあるため End も含める。
func contains(sp source.Span, off source.Offset) bool {
	return sp.Start <= off && off <= sp.End
}

// targetAt はカーソル位置の解決先を参照 → Doc タグ → 宣言名の優先順で探し、同一階層では範囲内・最短範囲を優先する。
func (s *server) targetAt(id source.FileID, off source.Offset) (sema.Target, source.Span, bool) {
	var best *sema.Ref
	consider := func(r sema.Ref) {
		if r.Span.File != id || !contains(r.Span, off) {
			return
		}
		// 末尾境界だけで触れているものより、内部にあるものを優先する。
		if best != nil {
			bestInside := off < best.Span.End
			inside := off < r.Span.End
			if bestInside && !inside {
				return
			}
			if bestInside == inside && r.Span.End-r.Span.Start >= best.Span.End-best.Span.Start {
				return
			}
		}
		rr := r
		best = &rr
	}
	if s.proj.Sema != nil {
		for _, r := range s.proj.Sema.Refs {
			consider(r)
		}
	}
	if best == nil {
		for _, e := range s.docRefIndex(id) {
			consider(sema.Ref{Span: e.span, Target: e.target})
		}
	}
	if best == nil {
		for _, e := range s.declIndex(id) {
			consider(sema.Ref{Span: e.span, Target: e.target})
		}
	}
	if best == nil {
		return sema.Target{}, source.Span{}, false
	}
	return best.Target, best.Span, true
}

func (s *server) namespaceAt(id source.FileID, off source.Offset) string {
	var find func(decls []ast.Decl, ns string) string
	find = func(decls []ast.Decl, ns string) string {
		for _, d := range decls {
			if n, ok := d.(*ast.NamespaceDecl); ok && contains(n.Span, off) {
				return find(n.Decls, joinNS(ns, n.Name.String()))
			}
		}
		return ns
	}
	f := s.fileAST(id)
	if f == nil {
		return ""
	}
	return find(f.Decls, "")
}

// namespaceBlock は名前空間 fqn の最初の宣言セグメント位置を返す。
func (s *server) namespaceBlock(fqn string) (source.Span, bool) {
	var find func(decls []ast.Decl, ns string) (source.Span, bool)
	find = func(decls []ast.Decl, ns string) (source.Span, bool) {
		for _, d := range decls {
			n, ok := d.(*ast.NamespaceDecl)
			if !ok {
				continue
			}
			prefix := ns
			for _, seg := range n.Name.Segments {
				prefix = joinNS(prefix, seg.Name)
				if prefix == fqn {
					return seg.Span, true
				}
			}
			if strings.HasPrefix(fqn, prefix+".") {
				if sp, ok := find(n.Decls, prefix); ok {
					return sp, true
				}
			}
		}
		return source.Span{}, false
	}
	for i := 0; i < s.proj.Files.Len(); i++ {
		id := source.FileID(i)
		f := s.fileAST(id)
		if f == nil {
			continue
		}
		if sp, ok := find(f.Decls, ""); ok {
			return sp, true
		}
	}
	return source.Span{}, false
}

func namespaceIndex(res *sema.Result) map[string]string {
	idx := map[string]string{}
	if res == nil || res.Program == nil {
		return idx
	}
	for i := range res.Program.Namespaces {
		ns := &res.Program.Namespaces[i]
		for _, d := range ns.Decls {
			if d != nil {
				idx[ir.Base(d).Name] = ns.Name
			}
		}
	}
	return idx
}

// resolveDocName は @throws / @see の名前を名前空間 ns から解決する（修飾なしは ns → グローバル、修飾ありは FQN → ns 配下）。
func (s *server) resolveDocName(ns, name string) (string, source.Span, bool) {
	candidates := []string{joinNS(ns, name), name}
	if strings.Contains(name, ".") {
		candidates = []string{name, joinNS(ns, name)}
	}
	for _, fqn := range candidates {
		if s.proj.Sema == nil || s.proj.Sema.Program.Lookup(fqn) == nil {
			continue
		}
		if sp, ok := s.declSpan(fqn); ok {
			return fqn, sp, true
		}
	}
	return "", source.Span{}, false
}

// declSpan は宣言 fqn の名前トークンのバイト範囲を返す（IR の行・列ではなくバイト範囲が必要なため declIndex から引く）。
func (s *server) declSpan(fqn string) (source.Span, bool) {
	d := s.proj.Sema.Program.Lookup(fqn)
	if d == nil {
		return source.Span{}, false
	}
	id, ok := s.fileIDs[ir.Base(d).Span.File]
	if !ok {
		return source.Span{}, false
	}
	for _, e := range s.declIndex(id) {
		if e.target.Kind == sema.TargetDecl && e.target.Decl == fqn {
			return e.span, true
		}
	}
	return source.Span{}, false
}
