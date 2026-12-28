package sema

import (
	"fmt"
	"sort"
	"strings"

	"github.com/mew-ton/hozo/main/internal/source"
	"github.com/mew-ton/hozo/main/internal/syntax/ast"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// accept は位置が受け付ける解決先種別のビット集合。
type accept uint32

const (
	acModel accept = 1 << iota
	acScalar
	acUnionArms
	acUnionSet
	acState
	acException
	acEffect
	acRead
	acClassify
	acDecorator
	acOp
	acCase
	acVariant
	acValue
	acDecoParam
	acOpParam
	acNamespace
	acAmbient
	acStateOp

	acAnyDecl = acModel | acScalar | acUnionArms | acUnionSet | acState | acException | acEffect | acRead | acClassify | acDecorator | acOp
)

type rkind int

const (
	rDecl rkind = iota
	rNamespace
	rCase
	rVariant
	rValue
	rDecoParam
	rOpParam
	rStateOp
)

type resolved struct {
	kind  rkind
	sym   *symbol    // rDecl / rCase / rVariant / rStateOp
	ns    *namespace // rNamespace
	name  string     // rCase / rVariant / rDecoParam / rOpParam
	op    ir.Operation
	value *valueRef // rValue
	span  source.Span
}

// valueRef は束縛・引数・状態・ambient とそのフィールド参照パス。
type valueRef struct {
	path []string
	typ  exprType
	// root は絞り込み照合用の起点キー（束縛・引数は "b:名前"、状態は "s:FQN"、ambient は "a:FQN"）。
	root    string
	fields  []string
	state   *symbol
	ambient *symbol
}

func narrowKey(root string, fields []string) string {
	return root + "\x00" + strings.Join(fields, ".")
}

type resolveError struct {
	code       string
	span       source.Span
	msg        string
	candidates []string
}

type scope struct {
	ns          *namespace
	wiring      *wiringScope
	decoParams  *decoParamScope
	opParams    *opParamScope
	asNamespace bool // bind 対象など 1 セグメントでも名前空間として解決する
	values      bool // 配線の値位置（state / ambient を値として読みフィールドを辿れる）
}

func (sc *scope) narrowed(root string, fields []string, t exprType) exprType {
	if sc.wiring == nil || len(sc.wiring.narrow) == 0 {
		return t
	}
	if n, ok := sc.wiring.narrow[narrowKey(root, fields)]; ok {
		return n
	}
	return t
}

type decoParamScope struct {
	decl   string
	params map[string]*ast.Param
	types  map[string]ir.ParamType
}

type opParamScope struct {
	decl   string
	params map[string]*opParamInfo
}

type opParamInfo struct {
	typ  ir.Type
	span source.Span
}

func (a *analyzer) resolve(qn ast.QualifiedName, sc *scope, acc accept) (resolved, bool) {
	r, err := a.resolveName(qn, sc, acc)
	if err != nil {
		a.reportResolve(err)
		return resolved{}, false
	}
	return r, true
}

func (a *analyzer) reportResolve(err *resolveError) {
	d := a.errorf(err.code, err.span, "%s", err.msg)
	if err.code == "RES_REQ1" {
		cands := err.candidates
		if cands == nil {
			cands = []string{}
		}
		d.Data = map[string]any{"candidates": cands}
	}
}

// resolveName は名前を解決し、成功時のみ参照（a.refs）を記録する（RES_REQ1〜RES_REQ5）。
func (a *analyzer) resolveName(qn ast.QualifiedName, sc *scope, acc accept) (resolved, *resolveError) {
	if len(qn.Segments) == 0 {
		return resolved{}, &resolveError{code: "RES_REQ1", span: qn.Span, msg: "名前がない"}
	}
	var refs []Ref
	r, rest, err := a.resolveHead(qn, sc, acc, &refs)
	if err != nil {
		return resolved{}, err
	}
	for _, seg := range rest {
		r, err = a.resolveSegment(r, seg, sc, acc, &refs)
		if err != nil {
			return resolved{}, err
		}
	}
	r.span = qn.Span
	if err := a.checkAccept(r, acc, qn); err != nil {
		return resolved{}, err
	}
	a.refs = append(a.refs, refs...)
	return r, nil
}

// peek は診断・参照を残さず名前を先読み解決する（classify の対象判別など）。
func (a *analyzer) peek(qn ast.QualifiedName, sc *scope) (resolved, bool) {
	if len(qn.Segments) == 0 {
		return resolved{}, false
	}
	var refs []Ref
	r, rest, err := a.resolveHead(qn, sc, 0, &refs)
	if err != nil {
		return resolved{}, false
	}
	for _, seg := range rest {
		r, err = a.resolveSegment(r, seg, sc, 0, &refs)
		if err != nil {
			return resolved{}, false
		}
	}
	return r, true
}

func (a *analyzer) resolveHead(qn ast.QualifiedName, sc *scope, acc accept, refs *[]Ref) (resolved, []ast.Ident, *resolveError) {
	head := qn.Segments[0]
	rest := qn.Segments[1:]
	if sc.wiring != nil {
		if v, ok := sc.wiring.lookup(head.Name); ok {
			*refs = append(*refs, Ref{Span: head.Span, Target: v.target})
			v.markUsed()
			if v.wrapped {
				return resolved{}, nil, &resolveError{code: "DEC_REQ15", span: head.Span, msg: fmt.Sprintf("包んだ関数の引数 %s は、呼び出し（%s();）としてだけ書ける。値としては、読めない", head.Name, head.Name)}
			}
			if v.unusable != "" {
				return resolved{}, nil, &resolveError{code: "DEC_REQ19", span: head.Span, msg: fmt.Sprintf("デコレータの引数 %s は、%s なので、本体の中では、まだ使えない。本体で読めるのは、型を一つ書いた、値の引数だけ", head.Name, v.unusable)}
			}
			if v.unassigned && sc.wiring.unassignedRead != nil {
				sc.wiring.unassignedRead(v, head.Span)
			}
			root := "b:" + head.Name
			return resolved{kind: rValue, value: &valueRef{path: []string{head.Name}, typ: sc.narrowed(root, nil, v.typ), root: root}}, rest, nil
		}
	}
	if sc.decoParams != nil {
		if p, ok := sc.decoParams.params[head.Name]; ok {
			*refs = append(*refs, Ref{Span: head.Span, Target: Target{Kind: TargetDecoratorParam, Decl: sc.decoParams.decl, Name: head.Name, Span: p.Name.Span}})
			return resolved{kind: rDecoParam, name: head.Name}, rest, nil
		}
	}
	if sc.opParams != nil {
		if p, ok := sc.opParams.params[head.Name]; ok {
			*refs = append(*refs, Ref{Span: head.Span, Target: Target{Kind: TargetOpParam, Decl: sc.opParams.decl, Name: head.Name, Span: p.span}})
			return resolved{kind: rOpParam, name: head.Name}, rest, nil
		}
	}
	if len(rest) > 0 || sc.asNamespace {
		if ns, ok := a.global.children[head.Name]; ok {
			*refs = append(*refs, Ref{Span: head.Span, Target: Target{Kind: TargetNamespace, Decl: ns.fqn, Span: head.Span}})
			return resolved{kind: rNamespace, ns: ns}, rest, nil
		}
		if sc.asNamespace {
			return resolved{}, nil, &resolveError{code: "RES_REQ1", span: head.Span, msg: fmt.Sprintf("名前空間 %s が見つからない", head.Name), candidates: a.namespaceCandidates(head.Name)}
		}
	}
	for _, ns := range []*namespace{sc.ns, a.global} {
		if ns == nil {
			continue
		}
		if s, ok := ns.syms[head.Name]; ok && a.visible(s, head.Span.File) {
			*refs = append(*refs, Ref{Span: head.Span, Target: declTarget(s)})
			return resolved{kind: rDecl, sym: s}, rest, nil
		}
	}
	msg := fmt.Sprintf("%s が見つからない", head.Name)
	if now, ok := removedCoreTypes[head.Name]; ok {
		msg += fmt.Sprintf("（核の型 %s は、%s に名前が変わった。plugins/language/spec/grammar.hozo「型」）", head.Name, now)
	}
	return resolved{}, nil, &resolveError{
		code:       "RES_REQ1",
		span:       head.Span,
		msg:        msg,
		candidates: a.candidates(head.Name, sc, acc, nil),
	}
}

var removedCoreTypes = map[string]string{"Time": "datetime", "Duration": "duration"}

func (a *analyzer) resolveSegment(prev resolved, seg ast.Ident, sc *scope, acc accept, refs *[]Ref) (resolved, *resolveError) {
	switch prev.kind {
	case rNamespace:
		return a.resolveInNamespace(prev.ns, seg, sc, acc, refs)
	case rValue:
		return a.resolveField(prev, seg, sc, refs)
	case rDecl:
		if prev.sym.kind == kindState && sc.values {
			v, err := a.stateValue(prev.sym, sc, seg.Span)
			if err != nil {
				return resolved{}, err
			}
			return a.resolveField(resolved{kind: rValue, value: v}, seg, sc, refs)
		}
		if prev.sym.kind == kindAmbient && sc.values {
			v, err := a.ambientValue(prev.sym, sc, seg.Span)
			if err != nil {
				return resolved{}, err
			}
			return a.resolveField(resolved{kind: rValue, value: v}, seg, sc, refs)
		}
		switch prev.sym.kind {
		case kindClassify:
			if span, ok := classifyCaseSpan(prev.sym, seg.Name); ok {
				*refs = append(*refs, Ref{Span: seg.Span, Target: Target{Kind: TargetCase, Decl: prev.sym.fqn, Name: seg.Name, Span: span}})
				return resolved{kind: rCase, sym: prev.sym, name: seg.Name}, nil
			}
			return resolved{}, &resolveError{code: "RES_REQ3", span: seg.Span, msg: fmt.Sprintf("classify %s にケース %s はない", prev.sym.fqn, seg.Name)}
		case kindUnion:
			if prev.sym.unionVariant == ir.UnionArms {
				if span, ok := unionArmSpan(prev.sym, seg.Name); ok {
					*refs = append(*refs, Ref{Span: seg.Span, Target: Target{Kind: TargetArm, Decl: prev.sym.fqn, Name: seg.Name, Span: span}})
					return resolved{kind: rVariant, sym: prev.sym, name: seg.Name}, nil
				}
				return resolved{}, &resolveError{code: "RES_REQ3", span: seg.Span, msg: fmt.Sprintf("union %s にアーム %s はない", prev.sym.fqn, seg.Name)}
			}
		case kindState:
			if op, ok := stateOperation(seg.Name); ok {
				return resolved{kind: rStateOp, sym: prev.sym, op: op}, nil
			}
		}
	}
	return resolved{}, &resolveError{code: "RES_REQ3", span: seg.Span, msg: fmt.Sprintf("%s から %s を辿れない", describe(prev), seg.Name)}
}

func (a *analyzer) resolveInNamespace(ns *namespace, seg ast.Ident, sc *scope, acc accept, refs *[]Ref) (resolved, *resolveError) {
	child, hasChild := ns.children[seg.Name]
	s, hasSym := ns.syms[seg.Name]
	hasSym = hasSym && a.visible(s, seg.Span.File)
	switch {
	case hasChild && hasSym && child.declared:
		return resolved{}, &resolveError{code: "RES_REQ2", span: seg.Span, msg: fmt.Sprintf("%s は名前空間 %s の子の名前空間と宣言の両方に当たり曖昧", qualify(ns.fqn, seg.Name), ns.fqn)}
	case hasSym:
		*refs = append(*refs, Ref{Span: seg.Span, Target: declTarget(s)})
		return resolved{kind: rDecl, sym: s}, nil
	case hasChild:
		*refs = append(*refs, Ref{Span: seg.Span, Target: Target{Kind: TargetNamespace, Decl: child.fqn, Span: seg.Span}})
		return resolved{kind: rNamespace, ns: child}, nil
	}
	return resolved{}, &resolveError{
		code:       "RES_REQ1",
		span:       seg.Span,
		msg:        fmt.Sprintf("%s が名前空間 %s に見つからない", seg.Name, ns.fqn),
		candidates: a.candidates(seg.Name, sc, acc, ns),
	}
}

func (a *analyzer) stateValue(s *symbol, sc *scope, span source.Span) (*valueRef, *resolveError) {
	if s.ns != sc.ns {
		return nil, &resolveError{code: "RES_REQ5", span: span, msg: fmt.Sprintf("状態 %s は別の名前空間のもので、名前では読めない（状態を名前で読めるのは持ち主の名前空間 %s の配線だけ。その名前空間の op を通して読む）", s.fqn, nsName(s.ns))}
	}
	typ := unknownType()
	if st, ok := a.lower(s).(*ir.State); ok && st.Type != nil {
		typ = valueType(st.Type)
	}
	root := "s:" + s.fqn
	return &valueRef{path: strings.Split(s.fqn, "."), typ: sc.narrowed(root, nil, typ), root: root, state: s}, nil
}

func (a *analyzer) ambientValue(s *symbol, sc *scope, span source.Span) (*valueRef, *resolveError) {
	if s.ns != sc.ns {
		return nil, &resolveError{code: "RES_REQ10", span: span, msg: fmt.Sprintf("ambient %s は別の名前空間のもので、読めない（ambient を読めるのは、宣言した名前空間 %s の配線と、例外の本体だけ）", s.fqn, nsName(s.ns))}
	}
	typ := unknownType()
	if am, ok := a.lower(s).(*ir.Ambient); ok && am.Type != nil {
		typ = valueType(am.Type)
	}
	root := "a:" + s.fqn
	return &valueRef{path: strings.Split(s.fqn, "."), typ: sc.narrowed(root, nil, typ), root: root, ambient: s}, nil
}

// resolveField は model または model? からフィールドを辿る（optional 経由なら結果も optional、RES_REQ3）。
func (a *analyzer) resolveField(prev resolved, seg ast.Ident, sc *scope, refs *[]Ref) (resolved, *resolveError) {
	v := prev.value
	next := func(t exprType) *valueRef {
		fields := append(append([]string{}, v.fields...), seg.Name)
		return &valueRef{path: append(append([]string{}, v.path...), seg.Name), typ: sc.narrowed(v.root, fields, t), root: v.root, fields: fields, state: v.state, ambient: v.ambient}
	}
	if v.typ.kind == etUnknown {
		return resolved{kind: rValue, value: next(unknownType())}, nil
	}
	if v.typ.kind != etValue {
		return resolved{}, &resolveError{code: "RES_REQ3", span: seg.Span, msg: fmt.Sprintf("%s の型からフィールド %s を辿れない", strings.Join(v.path, "."), seg.Name)}
	}
	t := uncase(v.typ.typ)
	optional := false
	if o, ok := t.(ir.OptionalType); ok {
		t, optional = uncase(o.Of), true
	}
	ref, ok := t.(ir.RefType)
	var m *ir.Model
	if ok {
		m = a.models[ref.Target]
	}
	if m == nil {
		return resolved{}, &resolveError{code: "RES_REQ3", span: seg.Span, msg: fmt.Sprintf("%s の型 %s は model ではないので、フィールド %s を辿れない", strings.Join(v.path, "."), typeName(v.typ.typ), seg.Name)}
	}
	f := findField(m, seg.Name)
	if f == nil {
		return resolved{}, &resolveError{code: "RES_REQ3", span: seg.Span, msg: fmt.Sprintf("model %s にフィールド %s はない", m.Name, seg.Name)}
	}
	ft := f.Type
	if optional {
		ft = ir.Optional(ft)
	}
	*refs = append(*refs, Ref{Span: seg.Span, Target: Target{Kind: TargetField, Decl: m.Name, Name: seg.Name, Span: a.fields[m.Name][seg.Name]}})
	return resolved{kind: rValue, value: next(valueType(ft))}, nil
}

func uncase(t ir.Type) ir.Type {
	if c, ok := t.(ir.CaseType); ok {
		return c.Of
	}
	return t
}

func (a *analyzer) checkAccept(r resolved, acc accept, qn ast.QualifiedName) *resolveError {
	if acc&resultAccept(r) != 0 {
		return nil
	}
	return &resolveError{code: "RES_REQ4", span: qn.Span, msg: fmt.Sprintf("この位置で %s は指せない（%s）", qn.String(), describe(r))}
}

func resultAccept(r resolved) accept {
	switch r.kind {
	case rDecl:
		return symAccept(r.sym)
	case rNamespace:
		return acNamespace
	case rCase:
		return acCase
	case rVariant:
		return acVariant
	case rValue:
		return acValue
	case rDecoParam:
		return acDecoParam
	case rOpParam:
		return acOpParam
	case rStateOp:
		return acStateOp
	}
	return 0
}

func symAccept(s *symbol) accept {
	switch s.kind {
	case kindModel:
		return acModel
	case kindScalar:
		return acScalar
	case kindUnion:
		if s.unionVariant == ir.UnionArms {
			return acUnionArms
		}
		return acUnionSet
	case kindState:
		return acState
	case kindException:
		return acException
	case kindEffect:
		return acEffect
	case kindRead:
		return acRead
	case kindClassify:
		return acClassify
	case kindDecorator:
		return acDecorator
	case kindOp:
		return acOp
	case kindAmbient:
		return acAmbient
	}
	return 0
}

func describe(r resolved) string {
	switch r.kind {
	case rDecl:
		if r.sym.kind == kindUnion {
			return fmt.Sprintf("union（%s）%s", r.sym.unionVariant, r.sym.fqn)
		}
		return fmt.Sprintf("%s %s", r.sym.kind, r.sym.fqn)
	case rNamespace:
		return "名前空間 " + r.ns.fqn
	case rCase:
		return fmt.Sprintf("classify %s のケース %s", r.sym.fqn, r.name)
	case rVariant:
		return fmt.Sprintf("union %s のアーム %s", r.sym.fqn, r.name)
	case rValue:
		return "値 " + strings.Join(r.value.path, ".")
	case rDecoParam:
		return "デコレータの引数 " + r.name
	case rOpParam:
		return "op の引数 " + r.name
	case rStateOp:
		return fmt.Sprintf("状態 %s への操作 %s", r.sym.fqn, r.op)
	}
	return "?"
}

func declTarget(s *symbol) Target {
	return Target{Kind: TargetDecl, Decl: s.fqn, Span: s.nameSpan}
}

func classifyCaseSpan(s *symbol, name string) (source.Span, bool) {
	if d, ok := s.node.(*ast.ClassifyDecl); ok {
		for _, c := range d.Cases {
			if c != nil && c.Name.Name == name {
				return c.Name.Span, true
			}
		}
	}
	return source.Span{}, false
}

func unionArmSpan(s *symbol, name string) (source.Span, bool) {
	if d, ok := s.node.(*ast.UnionDecl); ok {
		for _, m := range d.Members {
			if m.Arm != nil && m.Arm.Name == name {
				return m.Arm.Span, true
			}
		}
	}
	return source.Span{}, false
}

func stateOperation(name string) (ir.Operation, bool) {
	switch name {
	case "post":
		return ir.OpPost, true
	case "put":
		return ir.OpPut, true
	case "delete":
		return ir.OpDelete, true
	}
	return nil, false
}

// candidates は RES_REQ1 の候補（編集距離 2 以内、および修飾なし時は他名前空間の同名宣言）を返す。
func (a *analyzer) candidates(name string, sc *scope, acc accept, within *namespace) []string {
	set := map[string]bool{}
	add := func(s *symbol) {
		if s.hidden {
			return
		}
		if acc != 0 && acc&symAccept(s) == 0 && !(acc&acCase != 0 && s.kind == kindClassify) && !(acc&acVariant != 0 && s.kind == kindUnion) {
			return
		}
		set[s.fqn] = true
	}
	if within != nil {
		for _, s := range within.syms {
			if editDistance(name, s.name) <= 2 {
				add(s)
			}
		}
	} else {
		for _, ns := range []*namespace{sc.ns, a.global} {
			if ns == nil {
				continue
			}
			for _, s := range ns.syms {
				if editDistance(name, s.name) <= 2 {
					add(s)
				}
			}
		}
		for _, ns := range a.nss {
			if s, ok := ns.syms[name]; ok {
				add(s)
			}
		}
	}
	out := make([]string, 0, len(set))
	for fqn := range set {
		out = append(out, fqn)
	}
	sort.Strings(out)
	return out
}

func (a *analyzer) namespaceCandidates(name string) []string {
	var out []string
	for _, ns := range a.nsOrder {
		if ns.declared && ns.fqn != "" && editDistance(name, ns.fqn) <= 2 {
			out = append(out, ns.fqn)
		}
	}
	sort.Strings(out)
	return out
}

func editDistance(a, b string) int {
	ra, rb := []rune(a), []rune(b)
	prev := make([]int, len(rb)+1)
	cur := make([]int, len(rb)+1)
	for j := range prev {
		prev[j] = j
	}
	for i := 1; i <= len(ra); i++ {
		cur[0] = i
		for j := 1; j <= len(rb); j++ {
			cost := 1
			if ra[i-1] == rb[j-1] {
				cost = 0
			}
			cur[j] = min(prev[j]+1, cur[j-1]+1, prev[j-1]+cost)
		}
		prev, cur = cur, prev
	}
	return prev[len(rb)]
}

const (
	// acTypePos にはエラー案内用の acCase を含め、型位置の bare case は lowerNamedType で RES_REQ4 にする。
	acTypePos    = acModel | acScalar | acUnionArms | acCase
	acThrowsPos  = acException | acUnionSet | acDecoParam
	acEffectsPos = acEffect | acUnionSet | acStateOp
	acReadsPos   = acRead | acState
	acCallPos    = acOp | acRead | acEffect | acStateOp
	acHaltsPos   = acEffect | acDecoParam
	acMemberPos  = acException | acEffect | acUnionSet
)
