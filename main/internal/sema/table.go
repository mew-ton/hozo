package sema

import (
	"fmt"
	"strings"

	"github.com/mew-ton/hozo/main/internal/diag"
	"github.com/mew-ton/hozo/main/internal/source"
	"github.com/mew-ton/hozo/main/internal/syntax/ast"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// declKind は宣言の種類。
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

// String は設計書の語（"model" など）。
func (k declKind) String() string {
	return [...]string{"model", "scalar", "union", "state", "exception", "effect", "read", "classify", "decorator", "op", "ambient"}[k]
}

// namespace は表の一つの名前空間。暗黙の親（`namespace a.b {}` の a）も持つが、declared が false なら Program には出さない。
type namespace struct {
	fqn      string
	name     string // 最後のセグメント
	parent   *namespace
	children map[string]*namespace
	syms     map[string]*symbol // 名前 → 宣言（併合後）
	order    []*symbol          // 出現順（plugins/language/spec/ir-spec.hozo「原則」）。落とした宣言は含まない
	declared bool
	// description は namespace ブロックの直前の DocComment。複数あれば最初のもの（plugins/language/spec/ir-spec.hozo「Program」）。
	description *ir.Doc
	// borrowed は、description が、別のプロジェクトから読んだブロックのものか。
	borrowed bool
}

// lowerState は lower の進み具合。
type lowerState int

const (
	notLowered lowerState = iota
	lowering
	lowered
)

// symbol は表の一つの宣言。
type symbol struct {
	kind     declKind
	name     string
	fqn      string
	ns       *namespace
	node     ast.Decl
	nameSpan source.Span
	file     source.FileID
	vocab    bool
	// external は、別のプロジェクトから読んだ宣言か（Options.External）。project は、その相手（Program.Projects の添字）。
	// hidden は、読む側のファイルから、名前で書けないか（Options.Hidden）。
	external bool
	project  int
	hidden   bool
	// unionVariant はユニオンの種類（構文から決まる）。kindUnion 以外では空。
	unionVariant ir.UnionVariant

	state lowerState
	decl  building
	// synthesized はこの宣言が合成した model（plugins/language/spec/ir-spec.hozo「正規化」）。Program ではこの宣言の直後に置く。
	synthesized []building
	// derivedDone は `is X omit` の展開が済んだか（finalizeDerived）。
	derivedDone bool
	// overloads は、表に残ったデコレータの宣言（名前の表の側）が持つ、同じ名前で付け先ごとに並べた宣言の列（自分を先頭に含む。
	// 決定 LANG_ADR281、main/spec/resolve.hozo「名前空間の併合と重複」）。並べた宣言がなければ nil。
	overloads []*symbol
}

// buildTable はすべてのファイルから名前空間の表を作る（main/spec/resolve.hozo「名前空間の併合と重複」）。
// 先に、語彙のファイルが宣言した名前空間を集める（RES_REQ8 が、ファイルの順によらないように）。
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

// collectVocabNamespaces は、語彙のファイルの namespace のブロックの FQN を、vocabNS に足す（入れ子も）。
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

// vocabOwner は、名前空間 fqn が、語彙の名前空間か、その下なら、いちばん外側の、語彙の名前空間の FQN を返す
// （main/spec/vocab.hozo「語彙の名前空間」）。そうでなければ ""。
func (a *analyzer) vocabOwner(fqn string) string {
	owner := ""
	for v := range a.vocabNS {
		if (fqn == v || strings.HasPrefix(fqn, v+".")) && (owner == "" || len(v) < len(owner)) {
			owner = v
		}
	}
	return owner
}

// collectDecls は宣言の列を名前空間 ns に登録する。namespace は再帰、bind は Binds に足す。
// closed は、外側の namespace のブロックが、もう RES_REQ8 を報告したか（内側のブロックで、重ねて報告しない）。
func (a *analyzer) collectDecls(ns *namespace, decls []ast.Decl, file source.FileID, closed bool) {
	for _, d := range decls {
		switch d := d.(type) {
		case nil:
		case *ast.NamespaceDecl:
			child := a.declareNamespace(ns, d, file)
			inner := closed
			// RES_REQ8（main/spec/resolve.hozo「名前空間の併合と重複」）: 語彙の名前空間と、その下には、仕様から、宣言も、名前空間も、足せない。
			// 宣言は、表には登録する（その宣言を使う所に、RES_REQ1 を重ねない）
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

// declareNamespace は `namespace a.b { }` を表に登録し、その名前空間を返す（NS_REQ2: 同じ FQN は一つにする）。
func (a *analyzer) declareNamespace(parent *namespace, d *ast.NamespaceDecl, file source.FileID) *namespace {
	ns := parent
	for _, seg := range d.Name.Segments {
		ns = a.child(ns, seg.Name)
	}
	if !ns.declared {
		ns.declared = true
	}
	// 説明は、最初のもの。読む側のブロックの説明は、別のプロジェクトから読んだブロックの説明より、先に取る
	if d.Doc != nil && (ns.description == nil || ns.borrowed && !a.external(file)) {
		ns.description = a.lowerDoc(d.Doc, docContext{ns: ns, span: d.Name.Span})
		ns.borrowed = a.external(file)
	}
	return ns
}

// child は ns の子の名前空間を返す。なければ作る（出現順の列にも足す）。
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

// declare は一つの宣言を表に登録する。重複は RES_REQ6（両方が語彙なら NS_REQ3）。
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

// overloadable は、同じ名前の宣言 s を、表に残った prev（と、それに並べた宣言）に並べられるか（Rule.RES_REQ6。決定 LANG_ADR281）:
// どちらもデコレータの宣言で、名前付きのデコレータでなく、付け先が、並べたどの宣言とも、一つも重ならない。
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

// astTargets は、デコレータの宣言の付け先の種類の集合（Rule.RES_REQ6 の比べ方: read と read fn、effect と effect fn は同じ種類。
// 分類のケースは、絞りによらず一つの種類）。decorator fn と、for のない宣言は op。名前付きのデコレータは、付け先を持たない（ok が false）。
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

// rank は、同じ名前の宣言が二つあるときに、表に残す側を決める順: 語彙、別のプロジェクトから読んだ宣言、読む側の宣言の順に、残す。
func (s *symbol) rank() int {
	switch {
	case s.vocab:
		return 2
	case s.external:
		return 1
	}
	return 0
}

// errorAtDecl は、宣言 s についての診断を出す。位置は、s の名前。s が、別のプロジェクトから読んだ宣言なら、設定のファイル
// （main/spec/resolve.hozo「名前空間の併合と重複」）で、Related は持たない。
func (a *analyzer) errorAtDecl(code string, s, other *symbol, format string, args ...any) {
	if s.external {
		a.diags = append(a.diags, diag.Diagnostic{Severity: diag.Error, Code: code, File: a.opts.ConfigFile,
			Message: fmt.Sprintf(format, args...) + "（projects で読んだ " + a.projectDir(s) + " と " + a.projectDir(other) + "）"})
		return
	}
	d := a.errorf(code, s.nameSpan, format, args...)
	d.Related = append(d.Related, diag.Related{Span: other.nameSpan, Message: "もう一方の宣言"})
}

// projectDir は、別のプロジェクトから読んだ宣言 s の、相手のディレクトリ（Program.Projects の dir）。そうでない宣言なら、そのファイル。
func (a *analyzer) projectDir(s *symbol) string {
	if s.external && s.project < len(a.opts.Projects) {
		return a.opts.Projects[s.project].Dir
	}
	return a.fs.Path(s.file)
}

// checkNearDuplicate は、main/spec/diagnostics/rule.hozo の Rule.RES_REQ11 と、その断り方の例外
// DeclarationNamesDifferOnlyByCase。どちらの宣言も、表に残す。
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

// foldName は、名前から _ を除き、小文字にしたもの（RES_REQ11 の比べ方）。
func foldName(name string) string {
	return strings.ToLower(strings.ReplaceAll(name, "_", ""))
}

// reportDuplicate は RES_REQ6 / NS_REQ3（main/spec/resolve.hozo「診断」）。位置はユーザーのファイルの側、両方ユーザーなら後の方。
// 読む側の宣言と、別のプロジェクトから読んだ宣言なら、読む側の宣言。二つの相手から読んだ宣言なら、設定のファイル（errorAtDecl）。
// 報告した側を落とし、もう一方を表に残す。
func (a *analyzer) reportDuplicate(prev, s *symbol) {
	loser := s
	if prev.rank() < s.rank() {
		// 残す側（語彙か、別のプロジェクトから読んだ宣言）が、後から来た: 先に登録されていた側を報告する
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

// replaceSymbol は表の prev を s に差し替える。s はファイルの順で後に来たものなので、出現順の列では prev を除いて末尾に足す。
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

// vocabSource は語彙のファイルの出どころ（どのプラグインか）。hozoc が同梱する語彙は、ない（main/spec/vocab.hozo「読み込み」）。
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

// collectBind は bind を解決して Binds に足す（main/spec/resolve.hozo「位置ごとに受け付ける種類」の bind）。
// 表がそろってから解決するので、ここでは順番だけを記録し lowerAll で解決する。
func (a *analyzer) collectBind(ns *namespace, d *ast.BindDecl, file source.FileID) {
	a.pendingBinds = append(a.pendingBinds, pendingBind{ns: ns, decl: d})
}

// declInfo は宣言の種類と名前。namespace / bind では ok が false。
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

// unionVariantOf はユニオンの種類を構文から決める。アームが一つでもあれば arms、そうでなければ set。
// 混在は UNION_REQ1 として lowerUnion が報告する。
func unionVariantOf(u *ast.UnionDecl) ir.UnionVariant {
	for _, m := range u.Members {
		if m.Arm != nil {
			return ir.UnionArms
		}
	}
	return ir.UnionSet
}

// qualify は名前空間の FQN と宣言名をつなぐ。グローバルなら宣言名だけ（plugins/language/spec/ir-spec.hozo「原則」）。
func qualify(ns, name string) string {
	if ns == "" {
		return name
	}
	return ns + "." + name
}

// building は、解析の途中の宣言。組み立てている間は、ポインタ（*ir.Model など）で持って、後から書き込む。Program に入れるとき
// （result）に、値にする（frozen）: Program の宣言は、値（plugins/language/spec/ir.hozo の union Decl のアーム）。
type building = any

// frozen は、組み立て終えた宣言 b を、Program に入れる値にする。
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

// withProject は、Program に入れる宣言 d に、読んだ相手（Program.Projects の添字 idx）を付けたもの。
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

// memberName は、Rule.RES_REQ12 が比べる名前の一つと、その位置。
type memberName struct {
	name string
	span source.Span
}

// checkMemberNames は、main/spec/diagnostics/rule.hozo の Rule.RES_REQ12 と、その断り方の例外 MemberNamesDifferOnlyByCase を、
// 一つの宣言の、同じ種類の名前の並びに当てる。what は、名前の種類（メッセージ用）。exact なら、まったく同じ名前も、ここで報告する
// （ほかの要求が断る種類では false）。
func (a *analyzer) checkMemberNames(what string, names []memberName, exact bool) {
	for i, n := range names {
		for _, prev := range names[:i] {
			if a.reportMemberName(what, n, prev, exact) {
				break
			}
		}
	}
}

// reportMemberName は、名前 n が、先にある名前 prev と当たれば、n の位置に RES_REQ12 を出す。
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

// checkDeclMemberNames は、一つの宣言の、引数どうし、アームどうし、ケースどうしに、Rule.RES_REQ12 を当てる。フィールドと、配線の中の
// 名前は、reportMemberName と checkMemberNames の、ほかの呼び出し元が当てる。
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
		// 包んだ関数の引数と、まったく同じ名前は DEC_REQ24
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
