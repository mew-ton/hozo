package sema

import (
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// TestArmBlockNeverValue は、値を返す match のアームのブロックの IR（plugins/language/docs/ir.md「配線」の MatchArm の body kind "block"。
// 決定 LANG_ADR112、LANG_ADR144）: 最後の `return 式;` の式は、「返らない」式でも value にあり、never は、ブロックが「返らない」とき真。
// 文で終わる「返らない」ブロックは、value を持たない。
func TestArmBlockNeverValue(t *testing.T) {
	res, _ := analyzeProject(t, project{"a.hozo": `namespace a {
  exception Gone;
  fn fail(): never throws Gone;
  fn load(name: string): string;
  fn note(name: string);
  fn f(name: string?, other: string?): string
    throws Gone
  {
    val x = match (name by nullable) {
      Some => { note(name); return load(name); };
      None => { note("none"); return fail(); };
    };
    val y = match (name by nullable) {
      Some => name;
      None => { return fail(); };
    };
    val z = match (name by nullable) {
      Some => name;
      None => { note("none"); fail(); };
    };
    return match (name by nullable) {
      Some => { note(x); throw Gone; };
      None => {
        note(y);
        note(z);
        return match (other by nullable) {
          Some => throw Gone;
          None => fail();
        };
      };
    };
  }
}
`}, false)
	for _, d := range res.Diags {
		t.Errorf("想定しない診断: %s %s", d.Code, d.Message)
	}
	stmts := ir.Must[ir.Op](res.Program.Lookup("a.f")).Body.Statements
	armsOf := func(e ir.Expr) []ir.MatchArm { return e.(ir.MatchExpr).Match.Arms }
	type shape struct {
		statements int
		value      string // value の式の種類（"call:<op>"、"match"）。持たなければ ""
		never      bool
	}
	shapeOf := func(a ir.MatchArm) shape {
		b, ok := a.Body.(ir.BlockBody)
		if !ok {
			t.Fatalf("アームの本体が、ブロックでない: %T", a.Body)
		}
		s := shape{statements: len(b.Statements), never: b.Never}
		switch v := b.Value.(type) {
		case ir.CallExpr:
			s.value = "call:" + v.Call.Callee.(ir.OpCallee).Op
		case ir.MatchExpr:
			s.value = "match"
		case nil:
		default:
			t.Fatalf("value の式の種類: %T", v)
		}
		return s
	}
	x := armsOf(stmts[0].(ir.ValStmt).Expr)
	y := armsOf(stmts[1].(ir.ValStmt).Expr)
	z := armsOf(stmts[2].(ir.ValStmt).Expr)
	r := armsOf(stmts[3].(ir.ReturnStmt).Expr)
	tests := []struct {
		name string
		arm  ir.MatchArm
		want shape
	}{
		{"return の式が、値を返す呼び出し", x[0], shape{1, "call:a.load", false}},
		{"文の後の return の式が、「返らない」呼び出し", x[1], shape{1, "call:a.fail", true}},
		{"return の式だけの、「返らない」呼び出し", y[1], shape{0, "call:a.fail", true}},
		{"最後の文が、「返らない」呼び出しの文", z[1], shape{2, "", true}},
		{"最後の文が throw", r[0], shape{2, "", true}},
		{"return の式が、どのアームも「返らない」match", r[1], shape{2, "match", true}},
	}
	for _, tt := range tests {
		if got := shapeOf(tt.arm); got != tt.want {
			t.Errorf("%s: ブロック = %+v、期待は %+v", tt.name, got, tt.want)
		}
	}
}
