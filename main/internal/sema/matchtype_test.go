package sema

import (
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// TestMatchTypeDropsNarrowingForLiterals は、絞り込んだ型のアームと、リテラルかレコードリテラルのアームが並ぶ match の型
// （main/docs/types.md「match の型」の 6。決定 MAIN_ADR409）: 絞り込みを捨てた型。none のアームがあれば、その optional。
// 型の決まった本体だけの match は、絞り込んだ型のまま。match の値を受けた val の、IR の型で見る。
func TestMatchTypeDropsNarrowingForLiterals(t *testing.T) {
	res, fs := analyzeProject(t, project{"a.hozo": `namespace a {
  model M { id: string; }
  classify C of M { A; B; }
  classify Greeting of string { Custom; Standard; }
  fn useString(s: string): void;
  fn useOpt(s: string?): void;
  fn useM(x: M): void;
  fn useA(x: M on C.A): void;
  fn wire(text: string, x: M, a: M on C.A): void {
    val r1 = match (text by Greeting) { Standard => "hello"; Custom => text; };
    val r2 = match (text by Greeting) { Standard => none; Custom => text; };
    val r3 = match (text by Greeting) { Standard => "hello"; Custom => none; };
    val r4 = match (x by C) { A => x; B => { id: "new" }; };
    val r5 = match (x by C) { A => x; B => a; };
    useString(r1);
    useOpt(r2);
    useOpt(r3);
    useM(r4);
    useA(r5);
  }
}
`}, false)
	noErrors(t, res, fs)
	stmts := ir.Must[ir.Op](res.Program.Lookup("a.wire")).Body.Statements
	str := ir.Type(ir.CoreType{Name: ir.CoreString})
	want := []ir.Type{
		str,
		// none のアームだけなら、リテラルの本体がないので、絞り込んだ型の optional のまま
		ir.Optional(ir.Case("a.Greeting", []string{"Custom"}, str)),
		ir.Optional(str),
		ir.Ref("a.M"),
		ir.Case("a.C", []string{"A"}, ir.Ref("a.M")),
	}
	for i, w := range want {
		v, ok := stmts[i].(ir.ValStmt)
		if !ok {
			t.Fatalf("文 %d が val でない: %T", i, stmts[i])
		}
		if !ir.TypeEqual(v.Type, w) {
			t.Errorf("val %s の型 = %s、期待は %s", v.Name, ir.Text(v.Type), ir.Text(w))
		}
	}
}
