package check

import (
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// 入口 op ごとに制御フローを辿り、例外の出どころ・差し替え手順・受ける道を求める（言語非依存）。

// viewEntries は単位の対象の入口 op（@entry）ごとの Entry を宣言順で返す。
func viewEntries(v *ir.View) []ir.Entry {
	if v == nil {
		return nil
	}
	ns := v.Program.Namespace(v.Viewer)
	if ns == nil {
		return nil
	}
	in := fileSet(v.Files)
	var out []ir.Entry
	for _, d := range ns.Decls {
		o, ok := ir.As[ir.Op](d)
		if !ok || !in(o) || !isEntry(&v.Program, o) {
			continue
		}
		out = append(out, entryOf(v, o))
	}
	return out
}

func fileSet(files []string) func(*ir.Op) bool {
	set := make(map[string]bool, len(files))
	for _, f := range files {
		set[f] = true
	}
	return func(o *ir.Op) bool { return set[o.Span.File] }
}

func isEntry(p *ir.Program, o *ir.Op) bool {
	for i := range o.Decorators {
		if dec, ok := ir.As[ir.Decorator](p.Lookup(o.Decorators[i].Decorator)); ok && dec.Entry {
			return true
		}
	}
	return false
}

func entryOf(v *ir.View, root *ir.Op) ir.Entry {
	p := &v.Program
	w := &entryWalker{v: v, p: p, root: root, declNS: map[string]string{}, index: map[string]int{}, caughtIndex: map[string]bool{}, stack: map[string]bool{}}
	for i := range p.Namespaces {
		for _, d := range p.Namespaces[i].Decls {
			if d != nil {
				if _, dup := w.declNS[ir.Base(d).Name]; !dup {
					w.declNS[ir.Base(d).Name] = p.Namespaces[i].Name
				}
			}
		}
	}
	w.op(nil, entryUnit{ns: v.Viewer, cfg: v.Config, in: fileSet(v.Files)}, root.Name, nil, entryCond{})
	e := ir.Entry{Op: root.Name, Normal: !ir.IsNever(root.Returns)}
	if w.blocked != "" {
		e.Blocked = w.blocked
		return e
	}
	seen := map[string]bool{}
	for _, x := range root.Signature.Exceptions {
		if seen[x] {
			continue
		}
		seen[x] = true
		n := len(e.Sources)
		for _, s := range w.found {
			if s.Exception == x {
				e.Sources = append(e.Sources, s)
			}
		}
		if len(e.Sources) == n {
			e.Sources = append(e.Sources, ir.EntrySource{Exception: x, Kind: ir.SourceUnknown, Why: "出どころが、流れの中に、見つからない"})
		}
	}
	for _, s := range w.caught {
		if _, also := w.index[s.Exception+"\x00"+s.Label]; also && s.Why == "" {
			// 同じ出どころが受ける文の外でも呼ばれると、差し替えが全呼び出しに効いて受ける道だけを通せない
			s.Steps, s.Why = nil, "同じ出どころが、受ける文の外でも、呼ばれる"
		}
		e.Caught = append(e.Caught, s)
	}
	return e
}

// entryUnit は辿っている出力単位と通過した名前空間（via）。
type entryUnit struct {
	ns  string
	cfg ir.NamespaceConfig
	in  func(*ir.Op) bool
	via []string
}

// entryCond はそこへ到達するための差し替え手順（steps）または不能理由（why）。
type entryCond struct {
	steps []ir.EntryStep
	why   string
}

func (c entryCond) with(steps []ir.EntryStep, why string) entryCond {
	if c.why != "" {
		return c
	}
	if why != "" {
		return entryCond{why: why}
	}
	return entryCond{steps: append(append([]ir.EntryStep(nil), c.steps...), steps...)}
}

type entryFrame struct {
	unit   entryUnit
	op     *ir.Op
	call   *ir.Call // 呼んだ側の呼び出し（入口なら nil）
	parent *entryFrame
	// deco は本体のあるデコレータ内を辿っているとき非 nil（proceed で内側層へ進む）。
	deco    *ir.Decorator
	body    []ir.Statement
	proceed func(c entryCond)
}

func (fr *entryFrame) statements() []ir.Statement {
	if fr.deco != nil {
		return fr.body
	}
	if fr.op.Body == nil {
		return nil
	}
	return fr.op.Body.Statements
}

type entryWalker struct {
	v           *ir.View
	p           *ir.Program
	root        *ir.Op
	declNS      map[string]string
	found       []ir.EntrySource
	index       map[string]int
	caught      []ir.EntrySource
	caughtIndex map[string]bool
	stack       map[string]bool
	blocked     string
	// capture は try ブロック走査中の出どころ受け皿（非 nil なら found でなくここへ積む）。
	capture *[]heldEntry
	catches []caughtEntries
}

type heldEntry struct {
	fr  *entryFrame
	s   ir.EntrySource
	c   entryCond
	own []ir.EntryStep
}

type caughtEntries struct {
	fr      *entryFrame
	name    string
	sources []heldEntry
}

// through は出力 u から見た別名前空間 m の出力設定（同一単位優先、なければ同じ基底の単位が 1 つのとき）。
func (w *entryWalker) through(u entryUnit, m string) (cfg *ir.NamespaceConfig, n int) {
	list := w.v.Namespaces[m]
	for i := range list {
		if int(list[i].Index) == int(u.cfg.Index) {
			return &list[i], 1
		}
	}
	for i := range list {
		if list[i].Base == u.cfg.Base {
			cfg = &list[i]
			n++
		}
	}
	if n != 1 {
		return nil, n
	}
	return cfg, 1
}

func (w *entryWalker) enterNS(u entryUnit, m string, cfg *ir.NamespaceConfig) entryUnit {
	in := func(*ir.Op) bool { return true }
	if int(cfg.Index) == int(w.v.Config.Index) {
		in = fileSet(w.v.Files)
	}
	return entryUnit{ns: m, cfg: *cfg, in: in, via: append(append([]string(nil), u.via...), m)}
}

func (w *entryWalker) step(u entryUnit, verb ir.EntryStepVerb, kind ir.EntryTargetKind, name string) ir.EntryStep {
	return ir.EntryStep{Via: append([]string{}, u.via...), Verb: verb, Kind: kind, Name: name}
}

func (w *entryWalker) throws(u entryUnit, kind ir.EntryTargetKind, name, exception string) []ir.EntryStep {
	s := w.step(u, ir.StepThrows, kind, name)
	s.Exception = exception
	return []ir.EntryStep{s}
}

// rethrow は `throw e` の出どころとして try 内の出どころを引き継ぐ。
func (w *entryWalker) rethrow(fr *entryFrame, name string, keep func(exception string) bool, why string) {
	for i := len(w.catches) - 1; i >= 0; i-- {
		if w.catches[i].fr != fr || w.catches[i].name != name {
			continue
		}
		for _, h := range w.catches[i].sources {
			if keep != nil && !keep(h.s.Exception) {
				continue
			}
			c := h.c
			if why != "" {
				c = c.with(nil, why)
			}
			w.add(h.fr, h.s, c, h.own)
		}
		return
	}
}

// catchCond は catch（または例外 match アーム）に入るため、try 内の差し替え可能な最初の出どころに投げさせる条件を返す。
func (w *entryWalker) catchCond(held []heldEntry, keep func(exception string) bool) entryCond {
	for _, h := range held {
		if keep != nil && !keep(h.s.Exception) {
			continue
		}
		if c := h.c.with(h.own, ""); c.why == "" {
			return c
		}
	}
	return entryCond{why: "例外を受けた後の道にあり、そこへ入らせる出どころを、差し替えで、起こせない"}
}

func (w *entryWalker) addCaught(h heldEntry) {
	s := h.s
	c := h.c.with(h.own, "")
	s.Steps, s.Why = c.steps, c.why
	if c.why != "" {
		s.Steps = nil
	}
	key := s.Exception + "\x00" + s.Label
	if w.caughtIndex[key] {
		return
	}
	w.caughtIndex[key] = true
	w.caught = append(w.caught, s)
}

// thrown は catch 内の `throw 例外` の出どころを作る（名前は `<op>[@<deco>].catch[.<case>]`）。
func (w *entryWalker) thrown(fr *entryFrame, body *ir.ThrowBody, cases []string, c entryCond) {
	s := ir.EntrySource{Exception: body.Exception, Kind: ir.SourceArm, Name: fr.op.Name, Catch: true, Cases: append([]string(nil), cases...)}
	s.Label = fr.op.Name
	if fr.deco != nil {
		s.Decorator = fr.deco.Name
		s.Label += "@" + fr.deco.Name
	}
	s.Label += ".catch"
	if len(cases) > 0 {
		s.Label += "." + strings.Join(cases, "+")
	}
	w.add(fr, s, c, nil)
}

// add は出どころを追加する（途中の op の signature にない入口まで届かない例外は除く）。
func (w *entryWalker) add(fr *entryFrame, s ir.EntrySource, c entryCond, own []ir.EntryStep) {
	if w.capture != nil {
		*w.capture = append(*w.capture, heldEntry{fr: fr, s: s, c: c, own: own})
		return
	}
	if !contains(w.root.Signature.Exceptions, s.Exception) {
		return
	}
	for f := fr; f != nil; f = f.parent {
		if !contains(f.op.Signature.Exceptions, s.Exception) {
			return
		}
	}
	c = c.with(own, "")
	s.Steps, s.Why = c.steps, c.why
	if c.why != "" {
		s.Steps = nil
	}
	key := s.Exception + "\x00" + s.Label
	if i, dup := w.index[key]; dup {
		if w.found[i].Why != "" && s.Why == "" {
			w.found[i] = s
		}
		return
	}
	w.index[key] = len(w.found)
	w.found = append(w.found, s)
}

func (w *entryWalker) op(caller *entryFrame, u entryUnit, fqn string, call *ir.Call, c entryCond) {
	o, _ := ir.As[ir.Op](w.p.Lookup(fqn))
	if o == nil {
		return
	}
	if ns := w.declNS[fqn]; ns != u.ns {
		// 境界の op（@entry）や通す出力のない別名前空間の op は流れの端とする
		cfg, n := w.through(u, ns)
		if n > 1 {
			if w.blocked == "" {
				w.blocked = "名前空間 " + ns + " を出力する、基底 " + u.cfg.Base + " の単位が、二つ以上ある"
			}
			return
		}
		w.boundary(caller, u, o, c)
		if n == 0 || isEntry(w.p, o) {
			for _, x := range o.Signature.Exceptions {
				w.add(caller, ir.EntrySource{Exception: x, Kind: ir.SourceExternal, Label: fqn, Name: fqn}, c, w.throws(u, ir.StepOp, fqn, x))
			}
			return
		}
		u = w.enterNS(u, ns, cfg)
	}
	fr := &entryFrame{unit: u, op: o, call: call, parent: caller}
	w.layer(fr, w.layers(u, o), 0, c, map[string]bool{})
}

// boundary は別名前空間の op の境界出どころ（outer throws）を足す。
func (w *entryWalker) boundary(caller *entryFrame, u entryUnit, o *ir.Op, c entryCond) {
	for i := range o.Decorators {
		dec, _ := ir.As[ir.Decorator](w.p.Lookup(o.Decorators[i].Decorator))
		if dec == nil {
			continue
		}
		for _, clause := range dec.OuterThrows {
			for _, x := range clause.Exceptions {
				if strings.HasPrefix(x, "$param:") {
					continue
				}
				w.add(caller, ir.EntrySource{Exception: x, Kind: ir.SourceBoundary, Label: o.Name + "@" + dec.Name, Name: o.Name, Decorator: dec.Name},
					c, w.throws(u, ir.StepOp, o.Name, x))
			}
		}
	}
}

// entryLayer は op を包むデコレータ層（記述順）。
type entryLayer struct {
	dec *ir.Decorator
}

// layers は単位対象の op に付いた本体ありまたは throws ありのデコレータ層（重複は最初のみ）。
func (w *entryWalker) layers(u entryUnit, o *ir.Op) []entryLayer {
	if !u.in(o) {
		return nil
	}
	var out []entryLayer
	seen := map[string]bool{}
	for i := range o.Decorators {
		dec, _ := ir.As[ir.Decorator](w.p.Lookup(o.Decorators[i].Decorator))
		if dec == nil || seen[dec.Name] {
			continue
		}
		if dec.Body != nil || len(dec.Throws) > 0 {
			seen[dec.Name] = true
			out = append(out, entryLayer{dec: dec})
		}
	}
	return out
}

// layer は層 i から内側を辿る（本体なしデコレータは中身の前に投げ、本体ありは proceed で内側層へ進む）。
func (w *entryWalker) layer(fr *entryFrame, layers []entryLayer, i int, c entryCond, byDecorator map[string]bool) {
	o, u, fqn := fr.op, fr.unit, fr.op.Name
	if i < len(layers) {
		dec := layers[i].dec
		if dec.Body != nil {
			in := *fr
			in.deco, in.body = dec, dec.Body.Statements
			in.proceed = func(pc entryCond) { w.layer(fr, layers, i+1, pc, byDecorator) }
			w.stmts(&in, in.body, c)
			return
		}
		for _, clause := range dec.Throws {
			for _, x := range clause.Exceptions {
				if strings.HasPrefix(x, "$param:") {
					continue
				}
				byDecorator[x] = true
				st := w.step(u, ir.StepThrows, ir.StepDecorator, fqn)
				st.Decorator, st.Exception = dec.Name, x
				w.add(fr, ir.EntrySource{Exception: x, Kind: ir.SourceDecorator, Label: fqn + "@" + dec.Name, Name: fqn, Decorator: dec.Name}, c, []ir.EntryStep{st})
			}
		}
		w.layer(fr, layers, i+1, c, byDecorator)
		return
	}
	switch {
	case u.in(o) && o.Body != nil:
		if w.stack[fqn] {
			return
		}
		w.stack[fqn] = true
		w.stmts(fr, o.Body.Statements, c)
		delete(w.stack, fqn)
	case o.Body == nil && ir.IsNever(o.Returns):
		for _, clause := range o.Throws {
			for _, x := range clause.Exceptions {
				w.add(fr, ir.EntrySource{Exception: x, Kind: ir.SourceNever, Label: fqn, Name: fqn}, c, nil)
			}
		}
	default:
		for _, x := range leafExceptions(o) {
			if byDecorator[x] {
				continue
			}
			w.add(fr, ir.EntrySource{Exception: x, Kind: ir.SourceLeaf, Label: fqn, Name: fqn}, c, w.throws(u, ir.StepLeaf, fqn, x))
		}
	}
}

// leafExceptions は葉（節の例外）または単位対象外の配線（計算済み例外）が投げうる例外を返す。
func leafExceptions(o *ir.Op) []string {
	if o.Body != nil {
		return o.Signature.Exceptions
	}
	var written []string
	for _, clause := range o.Throws {
		for _, x := range clause.Exceptions {
			if !contains(written, x) {
				written = append(written, x)
			}
		}
	}
	return written
}

func (w *entryWalker) stmts(fr *entryFrame, list []ir.Statement, c entryCond) {
	for _, st := range list {
		switch s := st.(type) {
		case ir.ForStmt:
			w.stmts(fr, s.Body, c.with(nil, "繰り返し（for）の中にある"))
		case ir.DisjointStmt:
			for _, arm := range s.Arms {
				w.stmts(fr, arm.Statements, c)
			}
		case ir.TryStmt:
			w.try(fr, &s, c)
		case ir.ThrowStmt:
			if s.Throw.Caught != nil {
				w.rethrow(fr, ir.Val(s.Throw.Caught), nil, "")
			} else {
				w.thrown(fr, &s.Throw, nil, c)
			}
		default:
			if e, ok := ir.StatementExpr(st); ok {
				switch x := e.(type) {
				case ir.CallExpr:
					w.call(fr, &x.Call, c)
				case ir.MatchExpr:
					w.match(fr, &x.Match, c)
				}
			}
		}
	}
}

// try は try 内の出どころを一時収集し、catch の throw e や受ける道に振り分ける。
func (w *entryWalker) try(fr *entryFrame, s *ir.TryStmt, c entryCond) {
	var held []heldEntry
	saved := w.capture
	w.capture = &held
	w.stmts(fr, s.Body, c)
	w.capture = saved
	w.catches = append(w.catches, caughtEntries{fr: fr, name: s.Catch.Name, sources: held})
	// catch に受けた例外の match があればアームごとに、なければブロック全体で全例外を受ける
	classified := false
	for _, st := range s.Catch.Body {
		if e, ok := ir.StatementExpr(st); ok {
			if m, ok := e.(ir.MatchExpr); ok {
				if cs, ok := m.Match.Subject.(ir.CaughtSubject); ok && cs.Name == s.Catch.Name {
					classified = true
				}
			}
		}
	}
	w.stmts(fr, s.Catch.Body, w.catchCond(held, nil))
	if !classified && !s.Catch.Never {
		for _, h := range held {
			w.addCaught(h)
		}
	}
	w.catches = w.catches[:len(w.catches)-1]
}

func (w *entryWalker) call(fr *entryFrame, call *ir.Call, c entryCond) {
	switch callee := call.Callee.(type) {
	case ir.ProceedCallee:
		if fr.proceed != nil {
			fr.proceed(c)
		}
	case ir.OpCallee:
		w.op(fr, fr.unit, callee.Op, call, c)
	case ir.EffectCallee:
		named, ok := callee.Effect.(ir.NamedEffect)
		if !ok {
			return
		}
		eff, _ := ir.As[ir.Effect](w.p.Lookup(named.Effect))
		if eff == nil {
			return
		}
		for _, x := range eff.Throws {
			w.add(fr, ir.EntrySource{Exception: x, Kind: ir.SourceEffect, Label: named.Effect, Name: named.Effect}, c,
				w.throws(fr.unit, ir.StepEffect, named.Effect, x))
		}
	}
}

func (w *entryWalker) held(fr *entryFrame, name string) []heldEntry {
	for i := len(w.catches) - 1; i >= 0; i-- {
		if w.catches[i].fr == fr && w.catches[i].name == name {
			return w.catches[i].sources
		}
	}
	return nil
}

func (w *entryWalker) match(fr *entryFrame, m *ir.Match, c entryCond) {
	if cs, caught := m.Subject.(ir.CaughtSubject); caught {
		cl, _ := ir.As[ir.Classify](w.p.Lookup(m.Classify))
		held := w.held(fr, cs.Name)
		for i := range m.Arms {
			arm := &m.Arms[i]
			keep := func(x string) bool {
				if cl == nil {
					return false
				}
				name, ok := cl.CaseOfException(x)
				return ok && contains(arm.Cases, name)
			}
			switch body := arm.Body.(type) {
			case ir.ThrowBody:
				switch {
				case ir.Val(body.Caught) == cs.Name:
					w.rethrow(fr, ir.Val(body.Caught), keep, "")
				case body.Caught != nil:
					w.rethrow(fr, ir.Val(body.Caught), nil, "")
				default:
					w.thrown(fr, &body, arm.Cases, w.catchCond(held, keep))
				}
			default:
				if call, ok := arm.Body.(ir.CallExpr); ok {
					w.call(fr, &call.Call, w.catchCond(held, keep))
				}
				for _, h := range held {
					if keep(h.s.Exception) {
						w.addCaught(h)
					}
				}
			}
		}
		return
	}
	nonThrow := 0
	for _, arm := range m.Arms {
		if _, throws := arm.Body.(ir.ThrowBody); !throws {
			nonThrow++
		}
	}
	for i := range m.Arms {
		arm := &m.Arms[i]
		switch body := arm.Body.(type) {
		case ir.ThrowBody:
			if body.Caught != nil {
				// catch 内の他 match アームの throw e ではアーム突入の用意を作らない
				w.rethrow(fr, ir.Val(body.Caught), nil, "例外を受けた後の道の、match のアームにある")
				continue
			}
			steps, why := w.enter(fr, m, arm)
			s := ir.EntrySource{Exception: body.Exception, Kind: ir.SourceArm, Name: fr.op.Name, Cases: append([]string(nil), arm.Cases...)}
			s.Label = fr.op.Name
			if fr.deco != nil {
				s.Decorator = fr.deco.Name
				s.Label += "@" + fr.deco.Name
			}
			s.Label += "." + strings.Join(arm.Cases, "+")
			w.add(fr, s, c.with(steps, why), nil)
		case ir.CallExpr:
			cc := c
			if nonThrow > 1 {
				cc = c.with(w.enter(fr, m, arm))
			}
			w.call(fr, &body.Call, cc)
		}
	}
}

// enter は match アームへ差し替えで入らせる手順（または不能理由）を返す。
func (w *entryWalker) enter(fr *entryFrame, m *ir.Match, arm *ir.MatchArm) ([]ir.EntryStep, string) {
	if len(arm.Cases) == 0 {
		return nil, "アームが、ケースを受けない"
	}
	cl, _ := ir.As[ir.Classify](w.p.Lookup(m.Classify))
	none := ""
	switch {
	case m.Builtin():
		none = ir.StandardCases(m.Classify)[0]
	case cl == nil:
		return nil, "分類 " + m.Classify + " が、見つからない"
	default:
		none = ir.Val(cl.Absent)
	}
	if len(arm.Cases) == 1 && arm.Cases[0] == none && none != "" {
		if _, owned := m.Subject.(ir.ClassifyOwnedSubject); !owned {
			return w.none(fr, m.SubjectAtom(), 0)
		}
	}
	if m.Builtin() || cl.DecidedBy != ir.DecidedPredicate {
		return nil, "値で決まり、入るのに、値が要るアーム（" + strings.Join(arm.Cases, "、") + "）"
	}
	want := ""
	for _, k := range arm.Cases {
		if k != ir.Val(cl.Absent) {
			want = k
			break
		}
	}
	if want == "" {
		return nil, "値がないことで決まるアーム"
	}
	st := w.step(fr.unit, ir.StepIs, ir.StepClassify, m.Classify)
	st.Case = want
	return []ir.EntryStep{st}, ""
}

func noneable(t ir.Type) bool {
	switch t.(type) {
	case ir.OptionalType, ir.ArrayType:
		return true
	}
	return false
}

// none は atom の値を「ない」にする差し替え手順を値の出どころを辿って求める。
func (w *entryWalker) none(fr *entryFrame, atom ir.Atom, depth int) ([]ir.EntryStep, string) {
	if depth > 16 {
		return nil, "値の出どころを、辿りきれない"
	}
	switch a := atom.(type) {
	case ir.StateAtom:
		if len(a.Path) > 0 {
			return nil, "状態 " + a.State + " の値の一部で決まる"
		}
		return []ir.EntryStep{w.step(fr.unit, ir.StepNone, ir.StepState, a.State)}, ""
	case ir.NameAtom:
		if len(a.Path) != 1 {
			return nil, "値の一部（" + strings.Join(a.Path, ".") + "）で決まる"
		}
		name := a.Path[0]
		if fr.deco != nil {
			for _, p := range fr.deco.Params {
				if p.Name == name {
					return nil, "デコレータの引数（" + name + "）で決まる"
				}
			}
		}
		for _, p := range fr.op.Params {
			if p.Name != name || fr.deco != nil {
				continue
			}
			if fr.parent == nil || fr.call == nil {
				return nil, "入口の入力（" + name + "）で決まる"
			}
			for _, arg := range fr.call.Args {
				if arg.Param == name {
					return w.none(fr.parent, arg.Value, depth+1)
				}
			}
			return nil, "引数 " + name + " の値を、辿れない"
		}
		var bound ir.Expr
		n := 0
		ir.WalkStatements(fr.statements(), func(st ir.Statement) {
			switch s := st.(type) {
			case ir.ValStmt:
				if s.Name == name {
					n++
					bound = s.Expr
				}
			case ir.AssignStmt:
				if s.Name == name {
					n++
				}
			case ir.CollectStmt:
				if s.Name == name {
					n++
				}
			}
		})
		if n != 1 || bound == nil {
			return nil, "値 " + name + " の出どころが、一つに決まらない"
		}
		return w.noneExpr(fr, bound, depth)
	}
	return nil, "値の出どころを、辿れない"
}

func (w *entryWalker) noneExpr(fr *entryFrame, e ir.Expr, depth int) ([]ir.EntryStep, string) {
	switch x := e.(type) {
	case ir.AtomExpr:
		return w.none(fr, x.Atom, depth+1)
	case ir.CallExpr:
		switch callee := x.Call.Callee.(type) {
		case ir.ReadCallee:
			r, _ := ir.As[ir.Read](w.p.Lookup(callee.Read))
			if r == nil || !noneable(r.Returns) {
				return nil, "read " + callee.Read + " が、「ない」を返せない"
			}
			return []ir.EntryStep{w.step(fr.unit, ir.StepNone, ir.StepRead, callee.Read)}, ""
		case ir.OpCallee:
			return w.noneOp(fr, callee.Op, &x.Call, depth)
		}
	}
	return nil, "値の出どころを、辿れない"
}

func (w *entryWalker) noneOp(fr *entryFrame, fqn string, call *ir.Call, depth int) ([]ir.EntryStep, string) {
	o, _ := ir.As[ir.Op](w.p.Lookup(fqn))
	if o == nil || !noneable(o.Returns) {
		return nil, "op " + fqn + " が、「ない」を返せない"
	}
	u := fr.unit
	if ns := w.declNS[fqn]; ns != u.ns {
		cfg, n := w.through(u, ns)
		if n > 1 {
			return nil, "op " + fqn + " の名前空間を出力する単位が、二つ以上ある"
		}
		if n == 0 || isEntry(w.p, o) {
			return []ir.EntryStep{w.step(u, ir.StepNone, ir.StepOp, fqn)}, ""
		}
		u = w.enterNS(u, ns, cfg)
	}
	in := &entryFrame{unit: u, op: o, call: call, parent: fr}
	switch {
	case u.in(o) && o.Body != nil:
		var ret ir.Expr
		n := 0
		ir.WalkStatements(o.Body.Statements, func(st ir.Statement) {
			if s, ok := st.(ir.ReturnStmt); ok {
				n++
				ret = s.Expr
			}
		})
		if n != 1 || ret == nil {
			return nil, "op " + fqn + " の戻り値の出どころが、一つに決まらない"
		}
		return w.noneExpr(in, ret, depth+1)
	case o.Body == nil && ir.IsNever(o.Returns):
		return nil, "op " + fqn + " の戻り値を、辿れない"
	}
	return []ir.EntryStep{w.step(u, ir.StepNone, ir.StepLeaf, fqn)}, ""
}
