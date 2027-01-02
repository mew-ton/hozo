package tsbase

import (
	"fmt"
	"strings"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
	"github.com/mew-ton/hozo/plugins/ts/tslang"
)

// method は、interface のメソッド一つと、その呼び出し（TS_REQ10）。
type method struct {
	name   string
	params []string // "<名前>: <型>"
	args   []string // 引数の名前
	result string   // 同期の戻り値の型
	async  bool
	// call は、calls の口の実装が呼ぶ式の頭（引数の前まで）。
	call string
}

func (m method) returns() string {
	if m.async {
		return "Promise<" + m.result + ">"
	}
	return m.result
}

func (m method) signature() string {
	return tslang.MethodKey(m.name) + "(" + strings.Join(m.params, ", ") + "): " + m.returns()
}

func (m method) head() string {
	if m.async {
		return "async " + m.signature()
	}
	return m.signature()
}

func (e *emitter) result(t ir.Type, at string) string {
	s, ok := tslang.Result(t, e.target, func(fqn string) string { return e.ref(fqn, at) })
	if !ok {
		e.errorf(codeInternal, at, "まだ実装していない: 型 %s（%s）", ir.Text(t), at)
		return "never"
	}
	return s
}

// fnMethod は、op、read、効果の宣言の形のメソッド。
func (e *emitter) fnMethod(fqn string, params []ir.OpParam, returns ir.Type) method {
	m := method{name: lastName(fqn), result: e.result(returns, fqn), async: e.async[fqn]}
	for _, p := range params {
		name := tslang.ParamName(p.Name)
		m.params = append(m.params, name+": "+e.tsType(p.Type, fqn))
		m.args = append(m.args, name)
	}
	return m
}

func (e *emitter) opMethod(o *ir.Op) method { return e.fnMethod(o.Name, o.Params, o.Returns) }

// stateMethods は、基本状態 s の状態ストアのメソッド（TS_REQ12 の「状態ストア」の順）。
func (e *emitter) stateMethods(m *opsModel, s *ir.State) []method {
	async := e.async[s.Name]
	var out []method
	if _, single := s.Shape.(ir.StateShapeSingle); !single {
		out = append(out, method{name: "isEmpty", result: "boolean", async: async})
	}
	out = append(out, method{name: "get", result: e.tsType(s.Type, s.Name), async: async})
	for _, op := range operations {
		if m.commands[s.Name][op] {
			out = append(out, e.command(s, op))
		}
	}
	for _, r := range m.reads[s.Name] {
		out = append(out, e.fnMethod(r.Name, r.Params, r.Returns))
	}
	for _, f := range m.effects[s.Name] {
		out = append(out, e.fnMethod(f.Name, f.Params, nil))
	}
	return out
}

// command は、組み込みの効果 op の、状態ストアのメソッド。
func (e *emitter) command(s *ir.State, op string) method {
	m := method{name: op, result: "void", async: e.async[s.Name]}
	if _, nullable := s.Shape.(ir.StateShapeNullable); !nullable || op != "delete" {
		m.params = []string{"value: " + e.tsType(s.Element, s.Name)}
		m.args = []string{"value"}
	}
	return m
}

// calleeMethod は、calls の口のメソッド一つ（TS_REQ12 の「calls の op」）。
func (e *emitter) calleeMethod(c ir.Callee, at string) method {
	switch x := c.(type) {
	case ir.OpCallee:
		o, _ := ir.As[ir.Op](e.p.Lookup(x.Op))
		m := e.opMethod(o)
		if ns := e.declNS[x.Op]; ns != e.ns.Name {
			m.call = depsAccess(tslang.DepsKey(ns)) + "." + m.name
		} else {
			m.call = "$ops." + m.name
		}
		return m
	case ir.ReadCallee:
		r, _ := ir.As[ir.Read](e.p.Lookup(x.Read))
		m := e.fnMethod(r.Name, r.Params, r.Returns)
		m.call = depsAccess(lastName(ir.Val(r.State))) + "." + m.name
		return m
	case ir.EffectCallee:
		if d, direct := x.Effect.(ir.DirectEffect); direct {
			s, _ := ir.As[ir.State](e.p.Lookup(d.State))
			op := operationName(d.Operation)
			m := e.command(s, op)
			m.name = tslang.BuiltinMethod(d.State, op)
			m.call = depsAccess(lastName(d.State)) + "." + op
			return m
		}
		f, _ := ir.As[ir.Effect](e.p.Lookup(x.Effect.(ir.NamedEffect).Effect))
		m := e.fnMethod(f.Name, f.Params, nil)
		m.call = e.effectCall(f)
		return m
	}
	e.errorf(codeInternal, at, "calls の呼び出し先 %T の形がない", c)
	return method{}
}

func depsAccess(key string) string {
	if strings.HasPrefix(key, `"`) {
		return "$deps[" + key + "]"
	}
	return "$deps." + key
}

// otherMethods は、別の名前空間 ns の口のメソッド（ns の宣言順）。
func (e *emitter) otherMethods(m *opsModel, ns string) []method {
	var out []method
	for _, d := range e.p.Namespace(ns).Decls {
		if o, ok := d.(ir.Op); ok && m.others[ns][o.Name] {
			out = append(out, e.opMethod(&o))
		}
	}
	return out
}

func iface(name string, methods []method) string {
	if len(methods) == 0 {
		return "export interface " + name + " {}\n"
	}
	var b strings.Builder
	b.WriteString("export interface " + name + " {\n")
	for _, m := range methods {
		b.WriteString("  " + m.signature() + ";\n")
	}
	b.WriteString("}\n")
	return b.String()
}

// leafMethod は、Leaves のメソッド: calls の op は、最初の引数に口を取る。
func (e *emitter) leafMethod(o *ir.Op) method {
	m := e.opMethod(o)
	if e.isCallsOp(o) {
		m.params = append([]string{tslang.CallsParam + ": " + tslang.CallsIface(o.Name)}, m.params...)
		m.args = append([]string{"$calls." + m.name}, m.args...)
	}
	return m
}

// opsFile は ops.ts の中身（TS_REQ12）。
func (e *emitter) opsFile(m *opsModel) (string, error) {
	e.imports = map[string]string{}
	e.ambients = map[string]bool{}
	e.local = map[string]bool{}
	e.values = map[string]bool{}
	var blocks []string
	var exported []method
	for _, o := range m.ops {
		if o.Exported {
			exported = append(exported, e.opMethod(o))
		}
	}
	blocks = append(blocks, iface(tslang.OpsIface, exported))
	var leaves []method
	var callsOps []*ir.Op
	for _, o := range m.leaves() {
		leaves = append(leaves, e.leafMethod(o))
		if e.isCallsOp(o) {
			callsOps = append(callsOps, o)
		}
	}
	if len(leaves) > 0 {
		blocks = append(blocks, iface(tslang.LeavesIface, leaves))
	}
	calls := map[string][]method{}
	for _, o := range callsOps {
		for _, c := range o.Calls {
			calls[o.Name] = append(calls[o.Name], e.calleeMethod(c, o.Name))
		}
		blocks = append(blocks, iface(tslang.CallsIface(o.Name), calls[o.Name]))
	}
	for _, d := range m.stores {
		switch x := d.(type) {
		case ir.State:
			blocks = append(blocks, iface(tslang.StateIface(x.Name), e.stateMethods(m, &x)))
		case ir.Classify:
			methods, fn := e.classifyStore(m, &x)
			blocks = append(blocks, iface(tslang.StateIface(x.Name), methods), fn)
		}
	}
	for _, ns := range m.otherNamespaces() {
		blocks = append(blocks, iface(tslang.NamespaceIface(ns), e.otherMethods(m, ns)))
	}
	seams := e.seamsIface(m)
	if seams != "" {
		blocks = append(blocks, seams)
	}
	create := e.create(m, callsOps, calls)
	ambient := e.ambientIface()
	if ambient != "" {
		blocks = append(blocks, ambient)
	}
	blocks = append(blocks, e.deps(m, len(leaves) > 0, seams != "", ambient != ""), create)
	if e.crash != nil {
		return "", e.crash
	}
	body := strings.Join(blocks, "\n")
	var imports []string
	if strings.Contains(body, tslang.Runtime+".") {
		imports = append(imports, "import * as "+tslang.Runtime+" from "+tslang.String(tslang.RuntimeModule)+";\n")
	}
	if len(e.local) > 0 {
		names := sortedSet(e.local)
		for i, n := range names {
			if !e.values[n] {
				names[i] = "type " + n
			}
		}
		imports = append(imports, "import { "+strings.Join(names, ", ")+" } from \"./"+strings.TrimSuffix(tslang.TypesFile, ".ts")+".js\";\n")
	}
	for _, ns := range sortedSet(e.imports) {
		imports = append(imports, "import * as "+tslang.Alias(ns)+" from "+tslang.String(e.imports[ns])+";\n")
	}
	var b strings.Builder
	b.WriteString("// Code generated by hozoc ts " + sdk.Version + "; DO NOT EDIT.\n")
	if len(imports) > 0 {
		b.WriteString("\n" + strings.Join(imports, ""))
	}
	b.WriteString("\n" + body)
	return b.String(), nil
}

// ambientIface は、interface Ambient（配線が読む ambient の値がなければ空。TS_REQ12）。
func (e *emitter) ambientIface() string {
	if len(e.ambients) == 0 {
		return ""
	}
	var lines []string
	for _, fqn := range sortedSet(e.ambients) {
		a, ok := ir.As[ir.Ambient](e.p.Lookup(fqn))
		if !ok {
			e.crash = fmt.Errorf("ambient %s の宣言がない", fqn)
			continue
		}
		lines = append(lines, tslang.String(fqn)+": "+e.tsType(a.Type, e.ns.Name)+";")
	}
	return "export interface " + tslang.AmbientIface + " {\n  " + strings.Join(lines, "\n  ") + "\n}\n"
}

func (e *emitter) deps(m *opsModel, leaves, seams, ambient bool) string {
	var lines []string
	if leaves {
		lines = append(lines, tslang.LeavesKey+": Partial<"+tslang.LeavesIface+">;")
	}
	for _, d := range m.stores {
		fqn := ir.NameOf(d)
		lines = append(lines, e.storeKey(fqn)+": "+tslang.StateIface(fqn)+";")
	}
	for _, c := range sortedSet(m.cases) {
		lines = append(lines, tslang.DepsKey(c)+": Partial<"+e.derivedRef(c, tslang.CasesIface, "")+">;")
	}
	for _, ns := range m.otherNamespaces() {
		lines = append(lines, tslang.DepsKey(ns)+": "+tslang.NamespaceIface(ns)+";")
	}
	if seams {
		lines = append(lines, tslang.SeamsKey+": "+tslang.SeamsIface+";")
	}
	if ambient {
		lines = append(lines, tslang.AmbientKey+": "+tslang.AmbientIface+";")
	}
	if len(lines) == 0 {
		return "export interface " + tslang.DepsIface + " {}\n"
	}
	return "export interface " + tslang.DepsIface + " {\n  " + strings.Join(lines, "\n  ") + "\n}\n"
}

// create は、関数 create（TS_REQ12 の「Deps と create」）。
func (e *emitter) create(m *opsModel, callsOps []*ir.Op, calls map[string][]method) string {
	head := "export function " + tslang.CreateFunc + "($deps: " + tslang.DepsIface + "): " + tslang.OpsIface + " {\n"
	if len(m.ops) == 0 {
		return head + "  void $deps;\n  const $ops = {};\n  return $ops;\n}\n"
	}
	var b, bodies strings.Builder
	b.WriteString("  const $ops = {\n")
	flush := func() {
		for _, w := range e.wraps {
			bodies.WriteString(w)
		}
		e.wraps = nil
	}
	for _, o := range m.ops {
		if ls := e.layers(o); len(ls) > 0 {
			b.WriteString(e.outer(o, ls))
			bodies.WriteString(e.body(m, o))
			flush()
			for i, l := range ls {
				if l.dec != nil {
					bodies.WriteString(e.wrapMethod(o, ls, i))
					flush()
				}
			}
			continue
		}
		b.WriteString(e.body(m, o))
		flush()
	}
	b.WriteString("  };\n")
	if bodies.Len() > 0 {
		b.WriteString("  const $bodies = {\n" + bodies.String() + "  };\n")
	}
	if len(callsOps) > 0 {
		b.WriteString("  const $calls = {\n")
		for _, o := range callsOps {
			b.WriteString("    " + lastName(o.Name) + ": {\n")
			for _, c := range calls[o.Name] {
				b.WriteString("      " + c.head() + " {\n        return " + c.call + "(" + strings.Join(c.args, ", ") + ");\n      },\n")
			}
			b.WriteString("    },\n")
		}
		b.WriteString("  };\n")
	}
	if len(m.checked) > 0 {
		b.WriteString("  const $checked = {\n")
		for _, f := range m.checked {
			b.WriteString(e.checkedMethod(f))
		}
		b.WriteString("  };\n")
	}
	b.WriteString("  return $ops;\n}\n")
	if !strings.Contains(b.String(), "$deps") {
		head += "  void $deps;\n"
	}
	return head + b.String()
}

// body は、op o の中身の、オブジェクトのリテラルのメソッド（TS_REQ12 の「Deps と create」、TS_REQ13）。
func (e *emitter) body(m *opsModel, o *ir.Op) string {
	if m.wiring[o.Name] {
		return e.wiringMethod(o)
	}
	om := e.opMethod(o)
	if isNever(o) {
		return "    " + om.head() + " {\n      throw new " + e.valueRef(o.Signature.Exceptions[0], o.Name) + "();\n    },\n"
	}
	leaf := "$deps." + tslang.LeavesKey + "." + om.name
	return "    " + om.head() + " {\n" +
		"      if (" + leaf + " === undefined) throw new $rt.Unwritten(" + tslang.String(o.Name) + ");\n" +
		"      return " + leaf + "(" + strings.Join(e.leafMethod(o).args, ", ") + ");\n    },\n"
}

// valueRef は、例外 fqn を値として引く名前。
func (e *emitter) valueRef(fqn, at string) string {
	name := e.ref(fqn, at)
	if e.local[name] {
		e.values[name] = true
	}
	return name
}
