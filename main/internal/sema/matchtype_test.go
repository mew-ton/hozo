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

// TestMatchTypeDropsNarrowingOfOptionalWithNone は、none のアームがある match の、そろえる型が、絞り込んだ省略可能な型
// （U? on C.K）のときの、match の型（main/docs/types.md「match の型」の 7。決定 MAIN_ADR412）: 絞り込みを捨てた U?。
// none のアームがなければ、絞り込んだ型のまま。省略可能でない型の絞り込みは、none のアームがあっても、捨てない。
// match の値を受けた val の、IR の型で見る。
func TestMatchTypeDropsNarrowingOfOptionalWithNone(t *testing.T) {
	res, fs := analyzeProject(t, project{"a.hozo": `namespace a {
  model Link { id: string; }
  classify Chain of Link? { Linked; Loose; }
  classify Size of Link { Big; Small; }
  fn useOpt(l: Link?): void;
  fn useLinked(l: Link? on Chain.Linked): void;
  fn wire(link: Link?, other: Link? on Chain.Linked, x: Link): void {
    val r1 = match (link by Chain) { Linked => link; Loose => none; };
    val r2 = match (link by Chain) { Linked => link; Loose => other; };
    val r3 = match (x by Size) { Big => x; Small => none; };
    val r4 = match (x by Size) { Big => other; Small => none; };
    useOpt(r1);
    useLinked(r2);
    useOpt(r3);
    useOpt(r4);
  }
}
`}, false)
	noErrors(t, res, fs)
	stmts := ir.Must[ir.Op](res.Program.Lookup("a.wire")).Body.Statements
	link := ir.Ref("a.Link")
	want := []ir.Type{
		ir.Optional(link),
		ir.Case("a.Chain", []string{"Linked"}, ir.Optional(link)),
		ir.Optional(ir.Case("a.Size", []string{"Big"}, link)),
		ir.Optional(link),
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

// TestListElemTypeDropsNarrowingOfOptionalWithNone は、none の要素がある、当てはめる先のない並びのリテラルの、要素の型
// （main/docs/types.md「並びのリテラル」の 2 と「match の型」の 7。決定 MAIN_ADR412）: そろえる型が、絞り込んだ省略可能な型
// （U? on C.K）なら、絞り込みを捨てた U?。none の要素がなければ、絞り込んだ型のまま。省略可能でない型の絞り込みは、捨てない。
// 並びを受けた val の、IR の型で見る。
func TestListElemTypeDropsNarrowingOfOptionalWithNone(t *testing.T) {
	res, fs := analyzeProject(t, project{"a.hozo": `namespace a {
  model Link { id: string; }
  classify Chain of Link? { Linked; Loose; }
  classify Size of Link { Big; Small; }
  fn keepAll(links: Link?[]): void;
  fn wire(x: Link? on Chain.Linked, big: Link on Size.Big): void {
    val xs = [x, none];
    val ys = [x, x];
    val zs = [big, none];
    keepAll(xs);
    keepAll(ys);
    keepAll(zs);
  }
}
`}, false)
	noErrors(t, res, fs)
	stmts := ir.Must[ir.Op](res.Program.Lookup("a.wire")).Body.Statements
	link := ir.Ref("a.Link")
	want := []ir.Type{
		ir.Array(ir.Optional(link)),
		ir.Array(ir.Case("a.Chain", []string{"Linked"}, ir.Optional(link))),
		ir.Array(ir.Optional(ir.Case("a.Size", []string{"Big"}, link))),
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
