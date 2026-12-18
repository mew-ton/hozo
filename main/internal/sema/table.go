package sema

import (
	"fmt"
	"strings"

	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/main/internal/source"
	"github.com/mew-ton/hozo/main/internal/syntax/ast"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

type declKind int

const (
	kindModel declKind = iota
	kindScalar
	kindUnion
	kindState
	kindException
	kindEffect
	kindRead
	kindClassify
	kindDecorator
	kindOp
	kindAmbient
)

func (k declKind) String() string {
	return [...]string{"model", "scalar", "union", "state", "exception", "effect", "read", "classify", "decorator", "op", "ambient"}[k]
}

// namespace は名前空間の表要素。暗黙の親（`namespace a.b {}` の a）も保持するが、declared == false なら IR には出さない。
type namespace struct {
	fqn         string
	name        string
	parent      *namespace
	children    map[string]*namespace
	syms        map[string]*symbol // 名前 → 宣言（併合後）
	order       []*symbol          // 出現順（落とした宣言は除く）
	declared    bool
	description *ir.Doc
	borrowed    bool // description が外部プロジェクト由来か
}

type lowerState int

const (
	notLowered lowerState = iota
	lowering
	lowered
)

type symbol struct {
	kind         declKind
	name         string
	fqn          string
	ns           *namespace
	node         ast.Decl
	nameSpan     source.Span
	file         source.FileID
	vocab        bool
	external     bool
	project      int
	hidden       bool
	unionVariant ir.UnionVariant

	state       lowerState
	decl        building
	synthesized []building // この宣言が合成したインライン model（IR では直後に置く）
	derivedDone bool
	// overloads は同名でターゲットが重ならないデコレータ宣言の列（自身を先頭に含む）。
	overloads []*symbol
}

// buildTable は全ファイルから名前空間表を構築する。
// RES_REQ8 がファイル順に依存しないよう、先に語彙ファイルの名前空間を収集する。
func (a *analyzer) buildTable() {
	a.vocabNS = map[string]source.FileID{}
	for _, f := range a.files {
		if a.isVocab(f.Span.File) {
			a.collectVocabNamespaces("", f.Decls, f.Span.File)
		}
	}
	for _, f := range a.files {
		a.collectDecls(a.global, f.Decls, f.Span.File, false)
	}
}

func (a *analyzer) collectVocabNamespaces(prefix string, decls []ast.Decl, file source.FileID) {
	for _, d := range decls {
		n, ok := d.(*ast.NamespaceDecl)
		if !ok || n == nil {
			continue
		}
		fqn := prefix
		for _, seg := range n.Name.Segments {
			fqn = qualify(fqn, seg.Name)
		}
		if _, seen := a.vocabNS[fqn]; !seen {
			a.vocabNS[fqn] = file
		}
		a.collectVocabNamespaces(fqn, n.Decls, file)
	}
}

func (a *analyzer) vocabOwner(fqn string) string {
	owner := ""
	for v := range a.vocabNS {
		if (fqn == v || strings.HasPrefix(fqn, v+".")) && (owner == "" || len(v) < len(owner)) {
			owner = v
		}
	}
	return owner
}

// collectDecls は宣言列を ns に登録する。closed は外側ブロックで RES_REQ8 を報告済みか（内側での重複報告を抑止）。
func (a *analyzer) collectDecls(ns *namespace, decls []ast.Decl, file source.FileID, closed bool) {
	for _, d := range decls {
		switch d := d.(type) {
		case nil:
		case *ast.NamespaceDecl:
			child := a.declareNamespace(ns, d, file)
			inner := closed
			// RES_REQ8: 語彙の名前空間配下への追加を報告する。連鎖 RES_REQ1 を防ぐため表登録は続行する。
			if !closed && !a.isVocab(file) {
				if owner := a.vocabOwner(child.fqn); owner != "" {
					where := "の名前空間"
					if child.fqn != owner {
						where = "の名前空間 " + owner + " の下"
					}
					a.errorf("RES_REQ8", d.Name.Span, "名前空間 %s は、%s%sで、仕様からは、宣言を足せない（語彙の名前空間は、使うだけ。自分の名前空間に宣言する）", child.fqn, a.vocabSource(a.vocabNS[owner]), where)
					inner = true
				}
			}
			a.collectDecls(child, d.Decls, file, inner)
		case *ast.BindDecl:
			a.collectBind(ns, d, file)
		default:
			a.declare(ns, d, file)
		}
	}
}

// declareNamespace は同 FQN の名前空間を併合して返す（NS_REQ2）。説明は自プロジェクトを外部より優先し最初のものを採用する。
func (a *analyzer) declareNamespace(parent *namespace, d *ast.NamespaceDecl, file source.FileID) *namespace {
	ns := parent
	for _, seg := range d.Name.Segments {
		ns = a.child(ns, seg.Name)
	}
	if !ns.declared {
		ns.declared = true
	}
	if d.Doc != nil && (ns.description == nil || ns.borrowed && !a.external(file)) {
		ns.description = a.lowerDoc(d.Doc, docContext{ns: ns, span: d.Name.Span})
		ns.borrowed = a.external(file)
	}
	return ns
}

func (a *analyzer) child(ns *namespace, name string) *namespace {
	if c, ok := ns.children[name]; ok {
		return c
	}
	fqn := name
	if ns.fqn != "" {
		fqn = ns.fqn + "." + name
	}
	c := &namespace{fqn: fqn, name: name, parent: ns, children: map[string]*namespace{}, syms: map[string]*symbol{}}
	ns.children[name] = c
	a.nss[fqn] = c
	a.nsOrder = append(a.nsOrder, c)
	return c
}

func (a *analyzer) declare(ns *namespace, d ast.Decl, file source.FileID) {
	kind, name, ok := declInfo(d)
	if !ok {
		return
	}
	s := &symbol{
		kind:     kind,
		name:     name.Name,
		fqn:      qualify(ns.fqn, name.Name),
		ns:       ns,
		node:     d,
		nameSpan: name.Span,
		file:     file,
		vocab:    a.isVocab(file),
	}
	if idx, ok := a.opts.External[file]; ok {
		s.external, s.project, s.hidden = true, idx, a.opts.Hidden[s.fqn]
	}
	if u, ok := d.(*ast.UnionDecl); ok {
		s.unionVariant = unionVariantOf(u)
	}
	if prev, dup := ns.syms[s.name]; dup {
		if a.overloadable(prev, s) {
			if prev.overloads == nil {
				prev.overloads = []*symbol{prev}
			}
			prev.overloads = append(prev.overloads, s)
			ns.order = append(ns.order, s)
			if !s.external {
				a.checkName(s)
			}
			return
		}
		a.reportDuplicate(prev, s)
		return
	}
	a.checkNearDuplicate(ns, s)
	ns.syms[s.name] = s
	ns.order = append(ns.order, s)
	a.syms[s.fqn] = s
	if !s.external {
		a.checkName(s)
	}
}

// overloadable は同名デコレータのターゲット非重複オーバーロード可否を判定する（RES_REQ6）。
func (a *analyzer) overloadable(prev, s *symbol) bool {
	if prev.kind != kindDecorator || s.kind != kindDecorator || prev.external != s.external || prev.vocab != s.vocab {
		return false
	}
	mine, ok := astTargets(s.node)
	if !ok {
		return false
	}
	others := prev.overloads
	if others == nil {
		others = []*symbol{prev}
	}
	for _, o := range others {
		theirs, ok := astTargets(o.node)
		if !ok {
			return false
		}
		for t := range mine {
			if theirs[t] {
				return false
			}
		}
	}
	return true
}

func astTargets(node ast.Decl) (map[string]bool, bool) {
	d, ok := node.(*ast.DecoratorDecl)
	if !ok || d.Alias != nil {
		return nil, false
	}
	out := map[string]bool{}
	if d.Fn || len(d.For) == 0 {
		out[ast.TargetOp.String()] = true
		return out, true
	}
	for _, t := range d.For {
		if t != nil {
			out[t.Kind.String()] = true
		}
	}
	return out, true
}

// rank は重複宣言時に表に残す優先度（語彙 > 外部プロジェクト > 自プロジェクト）。
func (s *symbol) rank() int {
	switch {
	case s.vocab:
		return 2
	case s.external:
		return 1
	}
	return 0
}

func (a *analyzer) errorAtDecl(code string, s, other *symbol, format string, args ...any) {
	if s.external {
		a.diags = append(a.diags, diag.Diagnostic{Severity: diag.Error, Code: code, File: a.opts.ConfigFile,
			Message: fmt.Sprintf(format, args...) + "（projects で読んだ " + a.projectDir(s) + " と " + a.projectDir(other) + "）"})
		return
	}
	d := a.errorf(code, s.nameSpan, format, args...)
	d.Related = append(d.Related, diag.Related{Span: other.nameSpan, Message: "もう一方の宣言"})
}

func (a *analyzer) projectDir(s *symbol) string {
	if s.external && s.project < len(a.opts.Projects) {
		return a.opts.Projects[s.project].Dir
	}
	return a.fs.Path(s.file)
}

// checkNearDuplicate は同スコープ内で大文字小文字と _ のみ異なる宣言を検査する（RES_REQ11）。双方を表に残す。
func (a *analyzer) checkNearDuplicate(ns *namespace, s *symbol) {
	folded := foldName(s.name)
	for _, prev := range ns.order {
		if prev.kind.typeName() != s.kind.typeName() || foldName(prev.name) != folded {
			continue
		}
		loser, other := s, prev
		if prev.rank() < s.rank() {
			loser, other = prev, s
		}
		a.errorAtDecl("RES_REQ11", loser, other, "%s は、同じスコープの %s と、大文字・小文字と _ だけが違う（%s）", loser.fqn, other.name, loser.kind)
		return
	}
}

func foldName(name string) string {
	return strings.ToLower(strings.ReplaceAll(name, "_", ""))
}

// reportDuplicate は重複宣言を報告し（RES_REQ6 / NS_REQ3）、優先度の低い側を落としてもう一方を表に残す。
func (a *analyzer) reportDuplicate(prev, s *symbol) {
	loser := s
	if prev.rank() < s.rank() {
		loser = prev
		a.replaceSymbol(prev, s)
	}
	other := prev
	if loser == prev {
		other = s
	}
	code := "RES_REQ6"
	msg := "%s は同じスコープに二度宣言されている（%s）"
	if prev.vocab && s.vocab {
		code = "NS_REQ3"
		msg = "%s は複数の語彙がグローバルに宣言している（%s）: " + a.vocabSource(prev.file) + " と " + a.vocabSource(s.file)
	}
	a.errorAtDecl(code, loser, other, msg, loser.fqn, loser.kind)
}

func (a *analyzer) replaceSymbol(prev, s *symbol) {
	prev.ns.syms[s.name] = s
	a.syms[s.fqn] = s
	order := prev.ns.order[:0]
	for _, o := range prev.ns.order {
		if o != prev {
			order = append(order, o)
		}
	}
	prev.ns.order = append(order, s)
}

func (a *analyzer) vocabSource(f source.FileID) string {
	p := a.fs.Path(f)
	if strings.HasPrefix(p, "hozo:plugin/") {
		rest := strings.TrimPrefix(p, "hozo:plugin/")
		if i := strings.IndexByte(rest, '/'); i >= 0 {
			return "プラグイン " + rest[:i]
		}
		return "プラグイン " + rest
	}
	return "語彙のファイル " + p
}

func (a *analyzer) collectBind(ns *namespace, d *ast.BindDecl, file source.FileID) {
	a.pendingBinds = append(a.pendingBinds, pendingBind{ns: ns, decl: d})
}

func declInfo(d ast.Decl) (declKind, ast.Ident, bool) {
	switch d := d.(type) {
	case *ast.ModelDecl:
		return kindModel, d.Name, true
	case *ast.ScalarDecl:
		return kindScalar, d.Name, true
	case *ast.UnionDecl:
		return kindUnion, d.Name, true
	case *ast.StateDecl:
		return kindState, d.Name, true
	case *ast.ExceptionDecl:
		return kindException, d.Name, true
	case *ast.EffectDecl:
		return kindEffect, d.Name, true
	case *ast.ReadDecl:
		return kindRead, d.Name, true
	case *ast.ClassifyDecl:
		return kindClassify, d.Name, true
	case *ast.DecoratorDecl:
		return kindDecorator, d.Name, true
	case *ast.OpDecl:
		return kindOp, d.Name, true
	case *ast.AmbientDecl:
		return kindAmbient, d.Name, true
	}
	return 0, ast.Ident{}, false
}

func unionVariantOf(u *ast.UnionDecl) ir.UnionVariant {
	for _, m := range u.Members {
		if m.Arm != nil {
			return ir.UnionArms
		}
	}
	return ir.UnionSet
}

func qualify(ns, name string) string {
	if ns == "" {
		return name
	}
	return ns + "." + name
}

// building は構築途中の IR 宣言ポインタ（*ir.Model 等）。Program 格納時に frozen で値型（ir.Decl）へ変換する。
type building = any

func frozen(b building) ir.Decl {
	switch x := b.(type) {
	case *ir.Model:
		return *x
	case *ir.Scalar:
		return *x
	case *ir.Union:
		return *x
	case *ir.State:
		return *x
	case *ir.Exception:
		return *x
	case *ir.Effect:
		return *x
	case *ir.Read:
		return *x
	case *ir.Classify:
		return *x
	case *ir.Decorator:
		return *x
	case *ir.Op:
		return *x
	case *ir.Ambient:
		return *x
	}
	panic(fmt.Sprintf("sema: 組み立てた宣言でない値 %T", b))
}

func withProject(d ir.Decl, idx int64) ir.Decl {
	switch x := d.(type) {
	case ir.Model:
		x.Project = &idx
		return x
	case ir.Scalar:
		x.Project = &idx
		return x
	case ir.Union:
		x.Project = &idx
		return x
	case ir.State:
		x.Project = &idx
		return x
	case ir.Exception:
		x.Project = &idx
		return x
	case ir.Effect:
		x.Project = &idx
		return x
	case ir.Read:
		x.Project = &idx
		return x
	case ir.Classify:
		x.Project = &idx
		return x
	case ir.Decorator:
		x.Project = &idx
		return x
	case ir.Op:
		x.Project = &idx
		return x
	case ir.Ambient:
		x.Project = &idx
		return x
	}
	return d
}

type memberName struct {
	name string
	span source.Span
}

// checkMemberNames は同種メンバー名の衝突（RES_REQ12）を検査する。exact == false は完全一致を別規則に委ねる。
func (a *analyzer) checkMemberNames(what string, names []memberName, exact bool) {
	for i, n := range names {
		for _, prev := range names[:i] {
			if a.reportMemberName(what, n, prev, exact) {
				break
			}
		}
	}
}

func (a *analyzer) reportMemberName(what string, n, prev memberName, exact bool) bool {
	if foldName(n.name) != foldName(prev.name) || (n.name == prev.name && !exact) {
		return false
	}
	var d *diag.Diagnostic
	if n.name == prev.name {
		d = a.errorf("RES_REQ12", n.span, "%s %s が、二つある", what, n.name)
	} else {
		d = a.errorf("RES_REQ12", n.span, "%s %s は、%s と、大文字・小文字と _ だけが違う", what, n.name, prev.name)
	}
	d.Related = append(d.Related, diag.Related{Span: prev.span, Message: "もう一方の名前"})
	return true
}

func (a *analyzer) checkDeclMemberNames(decl ast.Decl) {
	opParams := func(ps []*ast.OpParam) {
		var names []memberName
		for _, p := range ps {
			if p != nil {
				names = append(names, memberName{p.Name.Name, p.Name.Span})
			}
		}
		a.checkMemberNames("引数", names, true)
	}
	switch d := decl.(type) {
	case *ast.OpDecl:
		opParams(d.Params)
	case *ast.EffectDecl:
		opParams(d.Params)
	case *ast.ReadDecl:
		opParams(d.Params)
	case *ast.ExceptionDecl:
		opParams(d.Params)
	case *ast.DecoratorDecl:
		var names []memberName
		for _, p := range d.Params {
			if p != nil {
				names = append(names, memberName{p.Name.Name, p.Name.Span})
			}
		}
		a.checkMemberNames("引数", names, true)
		// 包んだ関数の引数との完全一致は DEC_REQ24 が担うため exact == false。
		if d.Wrapped != nil {
			w := memberName{d.Wrapped.Name.Name, d.Wrapped.Name.Span}
			for _, n := range names {
				if a.reportMemberName("引数", n, w, false) {
					break
				}
			}
		}
	case *ast.UnionDecl:
		var names []memberName
		for _, m := range d.Members {
			if m != nil && m.Arm != nil {
				names = append(names, memberName{m.Arm.Name, m.Arm.Span})
			}
		}
		a.checkMemberNames("アーム", names, false)
	case *ast.ClassifyDecl:
		var names []memberName
		for _, cs := range d.Cases {
			if cs != nil {
				names = append(names, memberName{cs.Name.Name, cs.Name.Span})
			}
		}
		a.checkMemberNames("ケース", names, false)
	}
}
