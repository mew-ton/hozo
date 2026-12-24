package sema

import (
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// 配線の呼び出し（CallStmt / CallExpr）に付いた for call デコレータが IR の Call.Decorators へ下りることを確かめる。
func TestCallSiteDecorators(t *testing.T) {
	res, _ := analyzeProject(t, project{"a.hozo": `namespace a {
  @hint decorator by(actor: string) for call;
  @hint decorator tag for call;
  fn step();
  fn leaf(): string;
  fn flow(): string {
    @by("alice") step();
    val x = @by("bob") @tag leaf();
    return x;
  }
}
`}, false)
	if len(res.Diags) != 0 {
		t.Fatalf("unexpected diagnostics: %+v", res.Diags)
	}
	d := res.Program.Lookup("a.flow")
	flow, ok := ir.As[ir.Op](d)
	if !ok || flow.Body == nil || len(flow.Body.Statements) != 3 {
		t.Fatalf("a.flow = %#v", d)
	}
	cs, ok := flow.Body.Statements[0].(ir.CallStmt)
	if !ok || len(cs.Call.Decorators) != 1 || cs.Call.Decorators[0].Decorator != "a.by" {
		t.Fatalf("CallStmt decorators = %#v", flow.Body.Statements[0])
	}
	vs, ok := flow.Body.Statements[1].(ir.ValStmt)
	if !ok {
		t.Fatalf("stmt[1] = %#v", flow.Body.Statements[1])
	}
	ce, ok := vs.Expr.(ir.CallExpr)
	if !ok || len(ce.Call.Decorators) != 2 || ce.Call.Decorators[0].Decorator != "a.by" || ce.Call.Decorators[1].Decorator != "a.tag" {
		t.Fatalf("CallExpr decorators = %#v", vs.Expr)
	}
}
