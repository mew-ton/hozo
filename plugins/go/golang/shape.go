package golang

import (
	"sort"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// Place は op の実装配置（GO_REQ7）。状態操作は read / effect に属するため op の配置は 3 通り。
type Place int

const (
	// Wiring は単位対象の配線（生成された wiring.go）。
	Wiring Place = iota + 1
	// Never は never op（ops.go に例外返却のみ生成）。
	Never
	// Leaf は葉および単位対象外の配線（Leaves で実装。Op.carried があっても変わらない）。
	Leaf
)

// Shape は出力 (U, N) の op・状態単位・分類・他名前空間依存・継ぎ目・New 引数の構成（GO_REQ1 / GO_REQ7 / GO_REQ10）。
type Shape struct {
	// Ops は単位対象の op と、それらから呼ばれる単位対象外の自名前空間 op（宣言順）。
	Ops []OpShape
	// Leaves は Leaves インターフェースのメソッドとなる op FQN（宣言順）。
	Leaves []string
	// States は基底状態と述語状態分類の状態単位一覧（宣言順）。
	States []StateUnit
	// Classify は New が述語を受け取る値分類・op 分類の FQN（辞書順、他名前空間含む）。
	Classify []string
	// Deps は配線が呼ぶ他名前空間依存一覧（FQN 辞書順）。
	Deps []Dep
	// Seams は Seams インターフェースのメソッド一覧（op 宣言順→デコレータ記述順）。
	Seams []Seam
	// New は New の引数・ops 構造体フィールド一覧（leaves→状態単位→分類→他名前空間→seams）。
	New []Param
}

// OpShape は op 1 件のメソッド構成（GO_REQ6 / GO_REQ7 / GO_REQ10）。
type OpShape struct {
	FQN, Method string
	Exported    bool
	Place       Place
	// Seams は継ぎ目デコレータの FQN（記述順、先頭が最外層）。
	Seams []string
	// Layers は op を包む全デコレータ層（継ぎ目 + 本体付き、記述順: GO_REQ11）。
	Layers []Layer
	// Body は包む層を持つ Wiring / Never op の本体メソッド名。
	Body string
	// Calls は Leaves メソッドが `<Op>Calls` を受け取るか（単位対象の非 extern 葉で Op.calls 非空: GO_REQ7）。
	Calls bool
}

// Layer は op を包むデコレータ 1 層（GO_REQ10 / GO_REQ11）。
type Layer struct {
	Decorator string
	Bodied    bool
	Method    string
	Args      []ir.Arg
}

// StateUnit は状態単位インターフェース `<State>State` の構成（GO_REQ7）。
type StateUnit struct {
	FQN, TypeName, Param string
	Shape                string
	// Builtins は配線が直接呼ぶ組み込み効果操作（post / put / delete の順）。
	Builtins []string
	// Reads はこの状態を読む N の全 read（呼び出し有無を問わず宣言順）。
	Reads []string
	// Effects はこの単位宛ての N の全効果（呼び出し有無を問わず宣言順）。
	Effects []string
	// Predicates は状態分類の述語ケース名（宣言順）。
	Predicates []string
}

// Dep は他名前空間依存 `<M>Ops`（GO_REQ7）。
type Dep struct {
	Namespace, TypeName, Param string
	Ops                        []string
}

// Seam は継ぎ目メソッド 1 件（GO_REQ10）。
type Seam struct {
	Op, Decorator, Transpiler, Method string
}

// Param は New の引数 1 件（他名前空間の `<C>Cases` は出力時に Imports.Qualifier で修飾する）。
type Param struct {
	Name, Type string
}

// ShapeOf は view から出力 (U, N) の Shape を組み立てる。
func ShapeOf(view *ir.View) *Shape {
	if view == nil {
		return &Shape{}
	}
	return shapeOf(&view.Program, view.Viewer, fileSet(view.Files), view.Config.Seams)
}

func shapeOf(p *ir.Program, viewer string, inUnit func(*ir.Op) bool, seams map[string]string) *Shape {
	s := &Shape{}
	if p == nil {
		return s
	}
	ns := p.Namespace(viewer)
	if ns == nil {
		return s
	}
	declNS := map[string]string{}
	for i := range p.Namespaces {
		for _, d := range p.Namespaces[i].Decls {
			if d != nil {
				if _, dup := declNS[ir.Base(d).Name]; !dup {
					declNS[ir.Base(d).Name] = p.Namespaces[i].Name
				}
			}
		}
	}

	called := map[string]bool{}
	depOps := map[string]map[string]bool{}         // 別の名前空間 → 呼ぶ op
	builtins := map[string]map[ir.Operation]bool{} // 基底の状態 → 直に呼ぶ操作
	classifies := map[string]bool{}
	// calls op の calls 要素も配線からの呼び出しと同様に依存に数える（GO_REQ7）
	for _, d := range ns.Decls {
		o, ok := ir.As[ir.Op](d)
		if !ok || !HasCallsPort(o, inUnit(o)) {
			continue
		}
		for _, callee := range o.Calls {
			switch callee := callee.(type) {
			case ir.OpCallee:
				called[callee.Op] = true
				if m, known := declNS[callee.Op]; known && m != viewer {
					if depOps[m] == nil {
						depOps[m] = map[string]bool{}
					}
					depOps[m][callee.Op] = true
				}
			case ir.EffectCallee:
				if direct, ok := callee.Effect.(ir.DirectEffect); ok {
					if builtins[direct.State] == nil {
						builtins[direct.State] = map[ir.Operation]bool{}
					}
					builtins[direct.State][direct.Operation] = true
				}
			}
		}
	}
	for _, d := range ns.Decls {
		o, ok := ir.As[ir.Op](d)
		if !ok || o.Body == nil || !inUnit(o) || !Emitted(o) {
			continue
		}
		eachCall(o.Body, func(c *ir.Call) {
			switch callee := c.Callee.(type) {
			case ir.OpCallee:
				name := callee.Op
				called[name] = true
				if m, known := declNS[name]; known && m != viewer {
					if depOps[m] == nil {
						depOps[m] = map[string]bool{}
					}
					depOps[m][name] = true
				}
			case ir.EffectCallee:
				// 直接呼び出しの組み込み効果のみ Builtins に足す（read / 宣言効果は呼び出し有無に関わらず全件単位に含める）
				if direct, ok := callee.Effect.(ir.DirectEffect); ok {
					if builtins[direct.State] == nil {
						builtins[direct.State] = map[ir.Operation]bool{}
					}
					builtins[direct.State][direct.Operation] = true
				}
			}
		})
		eachMatch(o.Body, func(m *ir.Match) {
			c, ok := ir.As[ir.Classify](p.Lookup(m.Classify))
			if !ok || c.DecidedBy != ir.DecidedPredicate {
				return
			}
			if _, isState := c.SubjectStates(); !isState {
				classifies[c.Name] = true
			}
		})
	}
	// 本体付きデコレータの本体も対象 op の配線として依存を数える
	for _, d := range ns.Decls {
		o, ok := ir.As[ir.Op](d)
		if !ok || !inUnit(o) || !Emitted(o) {
			continue
		}
		for _, app := range o.Decorators {
			dec, ok := OpDecorator(p, app.Decorator)
			if !ok || dec.Body == nil {
				continue
			}
			eachCall(dec.Body, func(c *ir.Call) {
				switch callee := c.Callee.(type) {
				case ir.OpCallee:
					name := callee.Op
					called[name] = true
					if m, known := declNS[name]; known && m != viewer {
						if depOps[m] == nil {
							depOps[m] = map[string]bool{}
						}
						depOps[m][name] = true
					}
				case ir.EffectCallee:
					if direct, ok := callee.Effect.(ir.DirectEffect); ok {
						if builtins[direct.State] == nil {
							builtins[direct.State] = map[ir.Operation]bool{}
						}
						builtins[direct.State][direct.Operation] = true
					}
				}
			})
			eachMatch(dec.Body, func(m *ir.Match) {
				c, ok := ir.As[ir.Classify](p.Lookup(m.Classify))
				if !ok || c.DecidedBy != ir.DecidedPredicate {
					return
				}
				if _, isState := c.SubjectStates(); !isState {
					classifies[c.Name] = true
				}
			})
		}
	}

	units := map[string]int{} // FQN → s.States の添字
	for _, d := range ns.Decls {
		switch x := d.(type) {
		case ir.State:
			u := StateUnit{FQN: x.Name, TypeName: StateUnitName(x.Name), Shape: ir.Text(x.Shape)}
			for _, operation := range builtinOrder {
				if builtins[x.Name][operation] {
					u.Builtins = append(u.Builtins, ir.Text(operation))
				}
			}
			units[x.Name] = len(s.States)
			s.States = append(s.States, u)
		case ir.Classify:
			if _, isState := x.SubjectStates(); !isState || x.DecidedBy != ir.DecidedPredicate {
				continue
			}
			u := StateUnit{FQN: x.Name, TypeName: StateUnitName(x.Name)}
			for _, c := range x.Cases {
				u.Predicates = append(u.Predicates, c.Name)
			}
			units[x.Name] = len(s.States)
			s.States = append(s.States, u)
		}
	}
	// 単位が N にない異常 IR は配置せず基底側で GO-INTERNAL を報告する
	for _, d := range ns.Decls {
		switch x := d.(type) {
		case ir.Read:
			if x.Implicit {
				continue // implicit read fn は、何も出さない（GO_REQ1）
			}
			if i, ok := units[ir.Val(x.State)]; ok {
				s.States[i].Reads = append(s.States[i].Reads, x.Name)
			}
		case ir.Effect:
			if x.Implicit {
				continue // implicit effect fn は、何も出さない
			}
			if i, ok := units[effectUnit(p, &x)]; ok {
				s.States[i].Effects = append(s.States[i].Effects, x.Name)
			}
		}
	}

	for _, d := range ns.Decls {
		if x, ok := ir.As[ir.Effect](d); ok && !x.Implicit {
			for _, c := range CheckedParams(p, x) {
				classifies[c.Classify] = true
			}
		}
	}

	for _, d := range ns.Decls {
		o, ok := ir.As[ir.Op](d)
		if !ok || !Emitted(o) {
			continue
		}
		target := inUnit(o)
		if !target && !called[o.Name] {
			continue
		}
		os := OpShape{FQN: o.Name, Method: MethodName(o.Name), Exported: o.Exported, Place: place(o, target), Calls: HasCallsPort(o, target)}
		if target {
			for _, app := range o.Decorators {
				// 本体付きデコレータは継ぎ目宣言があっても本体展開として扱う（競合は基底が GO_REQ21 で報告）
				if dec, ok := OpDecorator(p, app.Decorator); ok && dec.Body != nil {
					if !hasLayer(os.Layers, app.Decorator) {
						os.Layers = append(os.Layers, Layer{Decorator: app.Decorator, Bodied: true, Method: WrapMethod(o.Name, app.Decorator), Args: app.Args})
					}
					continue
				}
				if _, has := seams[app.Decorator]; has && !contains(os.Seams, app.Decorator) {
					os.Seams = append(os.Seams, app.Decorator)
					os.Layers = append(os.Layers, Layer{Decorator: app.Decorator, Method: SeamMethod(o.Name, app.Decorator), Args: app.Args})
					s.Seams = append(s.Seams, Seam{Op: o.Name, Decorator: app.Decorator, Transpiler: seams[app.Decorator],
						Method: SeamMethod(o.Name, app.Decorator)})
				}
			}
			if len(os.Layers) > 0 && (os.Place == Wiring || os.Place == Never) {
				os.Body = BodyName(o.Name)
			}
		}
		if os.Place == Leaf {
			s.Leaves = append(s.Leaves, o.Name)
		}
		s.Ops = append(s.Ops, os)
	}

	for fqn := range classifies {
		s.Classify = append(s.Classify, fqn)
	}
	sort.Strings(s.Classify)
	var deps []string
	for m := range depOps {
		deps = append(deps, m)
	}
	sort.Strings(deps)
	for _, m := range deps {
		typeName, param := DepName(m)
		dep := Dep{Namespace: m, TypeName: typeName, Param: param}
		if other := p.Namespace(m); other != nil {
			for _, d := range other.Decls {
				if o, ok := ir.As[ir.Op](d); ok && depOps[m][o.Name] {
					dep.Ops = append(dep.Ops, o.Name)
				}
			}
		}
		s.Deps = append(s.Deps, dep)
	}

	// New 本体で `&ops{...}` を書くため引数名 ops を予約する（GO_REQ7）
	taken := map[string]bool{"ops": true}
	hasInner := false
	for _, o := range s.Ops {
		hasInner = hasInner || !o.Exported
	}
	if hasInner {
		// 分割出力の入口 New が inner.New(...) を呼ぶため引数名 inner を予約する
		taken[innerDir] = true
	}
	param := func(name, typ string) string {
		name = LocalName(lowerFirst(name), nil)
		for taken[name] {
			name += "_"
		}
		taken[name] = true
		s.New = append(s.New, Param{Name: name, Type: typ})
		return name
	}
	if len(s.Leaves) > 0 {
		param("leaves", "Leaves")
	}
	for i := range s.States {
		s.States[i].Param = param(short(s.States[i].FQN), s.States[i].TypeName)
	}
	for _, fqn := range s.Classify {
		param(short(fqn), TypeName(fqn, declNS[fqn])+"Cases")
	}
	for i := range s.Deps {
		s.Deps[i].Param = param(s.Deps[i].Param, s.Deps[i].TypeName)
	}
	if len(s.Seams) > 0 {
		param("seams", "Seams")
	}
	return s
}

// OpDecorator は同名オーバーロードから op 付け先のデコレータ宣言を選ぶ。
func OpDecorator(p *ir.Program, fqn string) (*ir.Decorator, bool) {
	var first *ir.Decorator
	if p == nil {
		return nil, false
	}
	for i := range p.Namespaces {
		for _, d := range p.Namespaces[i].Decls {
			dec, ok := ir.As[ir.Decorator](d)
			if !ok || dec.Name != fqn {
				continue
			}
			if len(dec.Targets) == 0 {
				return dec, true
			}
			for _, t := range dec.Targets {
				if _, isOp := t.(ir.DecoratorTargetOp); isOp {
					return dec, true
				}
			}
			if first == nil {
				first = dec
			}
		}
	}
	return first, first != nil
}

// Emitted は基底が出力する op か返す（@extern と implicit fn は除外: GO_REQ1）。
func Emitted(o *ir.Op) bool { return o != nil && o.Extern == nil && !o.Implicit }

// HasCallsPort は Leaves メソッドが `<Op>Calls` を受け取るか返す（GO_REQ7）。
func HasCallsPort(o *ir.Op, target bool) bool {
	return target && Emitted(o) && o.Body == nil && len(o.Calls) > 0
}

func CallsTypeName(opName string) string { return MethodName(opName) + "Calls" }

func CallsImplName(opName string) string { return lowerFirst(short(opName)) + "Calls" }

// CallsParam は `<Op>Calls` の引数名（calls は予約語のため op 引数と衝突しない: GO_REQ7）。
const CallsParam = "calls"

// CallsMethod は `<Op>Calls` 上のメソッド名を返す（GO_REQ7）。
func CallsMethod(c ir.Callee) string {
	switch x := c.(type) {
	case ir.OpCallee:
		return MethodName(x.Op)
	case ir.ReadCallee:
		return MethodName(x.Read)
	case ir.EffectCallee:
		switch fx := x.Effect.(type) {
		case ir.NamedEffect:
			return MethodName(fx.Effect)
		case ir.DirectEffect:
			return MethodName(fx.State) + BuiltinMethod(ir.Text(fx.Operation))
		}
	}
	return ""
}

// CheckedParam は効果入口で検証する絞り込み引数（GO_REQ7）。
type CheckedParam struct {
	Param, Classify string
	Cases           []string
}

// CheckedParams は効果入口で述語判定が必要な引数一覧を返す（GO_REQ7）。
func CheckedParams(p *ir.Program, e *ir.Effect) []CheckedParam {
	if p == nil || e == nil {
		return nil
	}
	var out []CheckedParam
	for _, param := range e.Params {
		if classify, cases, ok := PredicateNarrowing(p, param.Type); ok {
			out = append(out, CheckedParam{Param: param.Name, Classify: classify, Cases: cases})
		}
	}
	return out
}

// PredicateNarrowing は型 t 自身が述語分類（値 / op）による絞り込みなら分類 FQN とケース列を返す（GO_REQ7 / GO_REQ12）。
func PredicateNarrowing(p *ir.Program, t ir.Type) (classify string, cases []string, ok bool) {
	c, isCase := t.(ir.CaseType)
	if !isCase || p == nil {
		return "", nil, false
	}
	cl, isClassify := ir.As[ir.Classify](p.Lookup(c.Classify))
	if !isClassify || cl.DecidedBy != ir.DecidedPredicate {
		return "", nil, false
	}
	if _, isState := cl.SubjectStates(); isState {
		return "", nil, false
	}
	return cl.Name, c.Cases, true
}

// CheckedUnitName は入口検証ラッパーの非公開型名（`checked<State>State`）を返す（GO_REQ7）。
func CheckedUnitName(stateOrClassify string) string {
	return "checked" + StateUnitName(stateOrClassify)
}

var builtinOrder = []ir.Operation{ir.OpPost, ir.OpPut, ir.OpDelete}

// place は op の実装配置を返す（状態読み書きは op ではなく read/effect 側の責務: GO_REQ7）。
func place(o *ir.Op, target bool) Place {
	switch {
	case o.Body != nil && target:
		return Wiring
	case o.Body == nil && ir.IsNever(o.Returns):
		return Never
	}
	return Leaf
}

// effectUnit は効果の宛先となる状態単位（基底状態または述語状態分類）の FQN を返す（GO_REQ7）。
func effectUnit(p *ir.Program, e *ir.Effect) string {
	switch t := e.Target.(type) {
	case ir.BuiltinTarget:
		return t.State
	case ir.TransitionTarget:
		switch d := p.Lookup(t.Of).(type) {
		case ir.State:
			return d.Name
		case ir.Classify:
			if d.DecidedBy == ir.DecidedPredicate {
				return d.Name
			}
			if states, ok := d.SubjectStates(); ok && len(states) == 1 {
				return states[0]
			}
		}
	}
	return ""
}

// Signature は op メソッドの引数・戻り値テキスト（先頭 ctx、末尾 error）を返す（GO_REQ6）。
func Signature(op *ir.Op, imports *Imports, reserved map[string]bool) (params, results string) {
	results = "error"
	if ret := GoType(op.Returns, imports); ret != "" {
		results = "(" + ret + ", error)"
	}
	return unitParams(op.Params, imports, reserved), results
}

// ReadSignature は read メソッドの引数・戻り値テキストを返す（GO_REQ7）。
func ReadSignature(r *ir.Read, imports *Imports, reserved map[string]bool) (params, results string) {
	return unitParams(r.Params, imports, reserved), "(" + GoType(r.Returns, imports) + ", error)"
}

// EffectSignature は効果メソッドの引数・戻り値テキストを返す（GO_REQ7）。
func EffectSignature(e *ir.Effect, imports *Imports, reserved map[string]bool) (params, results string) {
	return unitParams(e.Params, imports, reserved), "error"
}

// BuiltinSignature は直接呼び出し組み込み効果メソッドの引数・戻り値テキストを返す（GO_REQ7）。
func BuiltinSignature(s *ir.State, operation string, imports *Imports) (params, results string) {
	params = "ctx " + qualify(imports, "context", "context") + ".Context"
	if BuiltinTakesValue(operation) {
		params += ", " + ir.DirectEffectParam + " " + GoType(s.Element, imports)
	}
	return params, "error"
}

func BuiltinTakesValue(operation string) bool { return operation != ir.Text(ir.OpDelete) }

func unitParams(ps []ir.OpParam, imports *Imports, reserved map[string]bool) string {
	out := []string{"ctx " + qualify(imports, "context", "context") + ".Context"}
	for _, p := range ps {
		out = append(out, LocalName(p.Name, reserved)+" "+GoType(p.Type, imports))
	}
	return strings.Join(out, ", ")
}

// SeamSignature は継ぎ目メソッドの引数（末尾に body コールバック）・戻り値テキストを返す（GO_REQ10）。
func SeamSignature(op *ir.Op, imports *Imports, reserved map[string]bool) (params, results string) {
	params, results = Signature(op, imports, reserved)
	fn := "func(" + params + ")"
	if results != "" {
		fn += " " + results
	}
	return params + ", " + SeamBodyParam(op, reserved) + " " + fn, results
}

// SeamBodyParam は op 引数と衝突しない body 引数名を返す（GO_REQ10）。
func SeamBodyParam(op *ir.Op, reserved map[string]bool) string {
	used := map[string]bool{"ctx": true}
	for _, p := range op.Params {
		used[LocalName(p.Name, reserved)] = true
	}
	name := "body"
	for used[name] {
		name += "_"
	}
	return name
}

func eachCall(w *ir.Wiring, fn func(c *ir.Call)) {
	expr := func(e ir.Expr) {
		switch x := e.(type) {
		case ir.CallExpr:
			fn(&x.Call)
		case ir.MatchExpr:
			for j := range x.Match.Arms {
				if ce, ok := x.Match.Arms[j].Body.(ir.CallExpr); ok {
					fn(&ce.Call)
				}
			}
		}
	}
	ir.WalkStatements(w.Statements, func(st ir.Statement) {
		if e, ok := ir.StatementExpr(st); ok {
			expr(e)
		}
	})
}

func eachMatch(w *ir.Wiring, fn func(m *ir.Match)) {
	ir.WalkStatements(w.Statements, func(st ir.Statement) {
		if e, ok := ir.StatementExpr(st); ok {
			if m, isMatch := e.(ir.MatchExpr); isMatch {
				fn(&m.Match)
			}
		}
	})
}

// SeamDecorators は s.Seams に現れるデコレータ FQN を初出順で返す（GO_REQ12）。
func SeamDecorators(s *Shape) []string {
	var out []string
	for _, sm := range s.Seams {
		if !contains(out, sm.Decorator) {
			out = append(out, sm.Decorator)
		}
	}
	return out
}

func hasLayer(layers []Layer, decorator string) bool {
	for _, l := range layers {
		if l.Decorator == decorator {
			return true
		}
	}
	return false
}

func contains(list []string, s string) bool {
	for _, x := range list {
		if x == s {
			return true
		}
	}
	return false
}
