package tsbase

import (
	"fmt"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/ts/tslang"
)

// names は、一つの場所（ファイル、interface、Deps のキー）の名前が当たるかを見る（TS_REQ4）。
type names struct {
	e     *emitter
	where string
	first map[string]string
}

func (e *emitter) names(where string) *names {
	return &names{e: e, where: where, first: map[string]string{}}
}

// add は、名前 name を、出どころ from（メッセージでの呼び名）で足す。at は、診断の位置。
func (n *names) add(name, from, at string) {
	if prev, dup := n.first[name]; dup {
		n.e.errorf(codeCollision, at, "%s の %s と %s が、どちらも TypeScript の名前 %s になる。どちらかの名前を変える", n.where, prev, from, name)
		return
	}
	n.first[name] = from
}

// checkOpsNames は、ops.ts の名前が当たる仕様を断る（TS_REQ4）。
func (e *emitter) checkOpsNames(m *opsModel) {
	if m == nil {
		return
	}
	file := e.names(tslang.OpsFile)
	for _, d := range e.emitted() {
		file.add(tslang.DeclName(ir.NameOf(d), e.ns.Name), ir.NameOf(d), ir.NameOf(d))
	}
	leaves := m.leaves()
	for _, n := range []string{tslang.OpsIface, tslang.DepsIface, tslang.CreateFunc} {
		file.add(n, n, "")
	}
	if len(leaves) > 0 {
		file.add(tslang.LeavesIface, tslang.LeavesIface, "")
	}
	keys := e.names(tslang.DepsIface)
	if len(leaves) > 0 {
		keys.add(tslang.LeavesKey, tslang.LeavesKey, "")
	}
	for _, d := range m.stores {
		fqn := ir.NameOf(d)
		label := "状態 " + fqn
		if _, ok := d.(ir.Classify); ok {
			label = "分類 " + fqn
		}
		file.add(tslang.StateIface(fqn), label+" の状態ストア", fqn)
		keys.add(e.storeKey(fqn), label, fqn)
		store := e.names(tslang.StateIface(fqn))
		switch x := d.(type) {
		case ir.State:
			for _, method := range e.stateMethods(m, &x) {
				store.add(method.name, method.name, fqn)
			}
		case ir.Classify:
			file.add(tslang.ClassifyFunc(lastName(fqn)), "分類 "+fqn+" の判定の関数", fqn)
			methods, _ := e.classifyStore(m, &x)
			for _, method := range methods {
				store.add(method.name, method.name, fqn)
			}
		}
	}
	for _, c := range sortedSet(m.cases) {
		keys.add(c, "分類 "+c+" の述語", "")
	}
	for _, o := range leaves {
		if !e.isCallsOp(o) {
			continue
		}
		file.add(tslang.CallsIface(o.Name), "op "+o.Name+" の calls の口", o.Name)
		port := e.names(tslang.CallsIface(o.Name))
		for _, c := range o.Calls {
			method := e.calleeMethod(c, o.Name)
			port.add(method.name, c.(fmt.Stringer).String(), o.Name)
		}
	}
	for _, ns := range m.otherNamespaces() {
		file.add(tslang.NamespaceIface(ns), "名前空間 "+ns+" の口", "")
		keys.add(ns, "名前空間 "+ns, "")
	}
	seams := e.names(tslang.SeamsIface)
	bodies := e.names("$bodies")
	for _, o := range m.ops {
		ls := e.layers(o)
		if len(ls) > 0 {
			bodies.add(lastName(o.Name), "op "+o.Name+" の中身", o.Name)
		}
		for _, l := range ls {
			if l.dec != nil {
				bodies.add(tslang.SeamMethod(o.Name, l.app.Decorator), "op "+o.Name+" の @"+l.app.Decorator, o.Name)
				continue
			}
			d := l.app.Decorator
			if len(seams.first) == 0 {
				file.add(tslang.SeamsIface, tslang.SeamsIface, "")
				keys.add(tslang.SeamsKey, tslang.SeamsKey, "")
			}
			seams.add(tslang.SeamMethod(o.Name, d), "op "+o.Name+" の @"+d, o.Name)
		}
	}
}
