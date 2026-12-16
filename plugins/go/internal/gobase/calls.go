package gobase

import (
	"strings"

	"github.com/mew-ton/hozo/plugins/go/golang"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// このファイルは、calls の op の口（plugins/go/spec/go.hozo の Requirement.GO_REQ7 の「calls の op」）: Leaves のメソッドの形、
// インターフェース `<Op>Calls` と、その実装の型 `<op>Calls`。

// callsComment は、口 `<Op>Calls` のコメント。
func callsComment(opFQN string) string {
	return comment(golang.CallsTypeName(opFQN) + " は、op " + opFQN + " の calls に書いた相手。Leaves." + golang.MethodName(opFQN) +
		" の中身が呼べるのは、これだけ。New が組み立てた Ops が実装を渡す。")
}

// leafSignature は、Leaves のメソッドの「名前(引数) 戻り値」。calls の op は、ctx の後ろに、口 `calls <Op>Calls` を取る。
// qual は、口の型の前に付ける修飾（定義のパッケージの中なら ""、テストのパッケージなら `app.`）。
func (e *emitter) leafSignature(f *fileGen, o *ir.Op, qual string) string {
	params, results := e.leafParams(f, o, qual)
	return method(golang.MethodName(o.Name), params, results)
}

// leafParams は、Leaves のメソッドの引数と戻り値のテキスト。
func (e *emitter) leafParams(f *fileGen, o *ir.Op, qual string) (params, results string) {
	params, results = golang.Signature(o, f.im, e.reserved)
	if os, ok := e.ops[o.Name]; ok && os.Calls {
		ctx, rest, _ := strings.Cut(params, ", ")
		port := golang.CallsParam + " " + qual + golang.CallsTypeName(o.Name)
		params = ctx + ", " + port
		if rest != "" {
			params += ", " + rest
		}
	}
	return params, results
}

// calleeKind は、口のメソッドのコメントの、呼ぶ先の種類と FQN（`op app.priceOf`、`read app.orderById`、`効果 app.addOrder`、
// `組み込みの効果 app.orders.post`）。
func calleeKind(c ir.Callee) string {
	switch x := c.(type) {
	case ir.OpCallee:
		return "op " + x.Op
	case ir.ReadCallee:
		return "read " + x.Read
	case ir.EffectCallee:
		switch fx := x.Effect.(type) {
		case ir.NamedEffect:
			return "効果 " + fx.Effect
		case ir.DirectEffect:
			return "組み込みの効果 " + fx.State + "." + ir.Text(fx.Operation)
		}
	}
	return ""
}

// genCalls は、calls の op o の口 `<Op>Calls` と、その実装 `<op>Calls` を書く。メソッドは Op.calls の順。中身は、配線の本体の
// 呼び出しと同じ式（`o` を `c.o` に読み替える）で、受け取った引数を、そのまま渡して返す。
func (e *emitter) genCalls(f *fileGen, o *ir.Op) {
	type entry struct {
		name, params, results, kind string
		t                         target
	}
	var entries []entry
	for _, c := range o.Calls {
		t, ok := e.calleeTarget(c, o.Name)
		if !ok {
			continue
		}
		params, results := e.calleeSignature(f, c)
		entries = append(entries, entry{name: golang.CallsMethod(c), params: params, results: results, kind: calleeKind(c), t: t})
	}
	typ, impl := golang.CallsTypeName(o.Name), golang.CallsImplName(o.Name)
	f.print(callsComment(o.Name))
	f.printf("type %s interface {\n", typ)
	for _, x := range entries {
		sep := ""
		if strings.HasPrefix(x.kind, "op ") || strings.HasPrefix(x.kind, "read ") {
			sep = " " // ASCII で始まる種類（op、read）の前は空ける
		}
		f.printf("\t// %s は%s%s を呼ぶ。\n", x.name, sep, x.kind)
		f.printf("\t%s\n", method(x.name, x.params, x.results))
	}
	f.print("}\n\n")
	f.print(comment(impl + " は、" + typ + " の実装: calls に書いた相手を、配線と同じに呼ぶ。"))
	f.printf("type %s struct{ o *ops }\n\n", impl)
	for _, x := range entries {
		args := []string{"ctx"}
		for _, p := range x.t.params {
			args = append(args, golang.LocalName(p.Name, e.reserved))
		}
		f.printf("func (c %s) %s {\n\treturn c.%s%s(%s)\n}\n\n", impl, method(x.name, x.params, x.results), x.t.recv, x.t.method, strings.Join(args, ", "))
	}
}

// calleeSignature は、口のメソッドの引数と戻り値のテキスト: 呼ぶ先の形（op は op の形、read と効果は状態の単位の、そのメソッドの形、
// 組み込みの効果は、形で決まる命令の形）。
func (e *emitter) calleeSignature(f *fileGen, c ir.Callee) (params, results string) {
	switch x := c.(type) {
	case ir.OpCallee:
		if o := e.op(x.Op); o != nil {
			return golang.Signature(o, f.im, e.reserved)
		}
	case ir.ReadCallee:
		if r := e.read(x.Read); r != nil {
			return golang.ReadSignature(r, f.im, e.reserved)
		}
	case ir.EffectCallee:
		switch fx := x.Effect.(type) {
		case ir.NamedEffect:
			if ef := e.effect(fx.Effect); ef != nil {
				return golang.EffectSignature(ef, f.im, e.reserved)
			}
		case ir.DirectEffect:
			if st, ok := ir.As[ir.State](e.lookup(fx.State)); ok {
				return golang.BuiltinSignature(st, ir.Text(fx.Operation), f.im)
			}
		}
	}
	return "ctx context.Context", "error"
}
