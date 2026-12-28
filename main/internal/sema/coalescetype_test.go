package sema

import (
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// TestCoalesceTypeDropsNarrowing は、左が、分類で絞り込んだ省略可能な型の `a ?? b` の型（plugins/language/spec/types.hozo「??」。決定 LANG_ADR478）:
// 絞り込みを捨てた T か T?。絞り込みが、省略可能な型の中にある左は、もとのまま。式を受けた val と、IR の coalesce の type で見る。
func TestCoalesceTypeDropsNarrowing(t *testing.T) {
	res, fs := analyzeProject(t, project{"a.hozo": `namespace a {
  model Link { id: string; }
  classify Chain of Link? { Linked; Loose; }
  fn use(l: Link): void;
  fn useOpt(l: Link?): void;
  fn wire(link: Link? on Chain.Linked, other: Link? on Chain.Loose, a: Link on Chain.Linked, in: nullable<Link on Chain.Linked>, spare: Link): void {
    val r1 = link ?? spare;
    val r2 = link ?? a;
    val r3 = link ?? other;
    val r4 = link ?? other ?? spare;
    val r5 = in ?? a;
    use(r1);
    use(r2);
    useOpt(r3);
    use(r4);
    use(r5);
  }
}
`}, false)
	noErrors(t, res, fs)
	stmts := ir.Must[ir.Op](res.Program.Lookup("a.wire")).Body.Statements
	link := ir.Ref("a.Link")
	want := []ir.Type{
		link,
		link,
		ir.Optional(link),
		link,
		ir.Case("a.Chain", []string{"Linked"}, link),
	}
	for i, w := range want {
		v, ok := stmts[i].(ir.ValStmt)
		if !ok {
			t.Fatalf("文 %d が val でない: %T", i, stmts[i])
		}
		if !ir.TypeEqual(v.Type, w) {
			t.Errorf("val %s の型 = %s、期待は %s", v.Name, ir.Text(v.Type), ir.Text(w))
		}
		atom, _ := v.Expr.(ir.AtomExpr)
		c, ok := atom.Atom.(ir.CoalesceAtom)
		if !ok {
			t.Fatalf("val %s の式が coalesce でない: %T", v.Name, v.Expr)
		}
		if !ir.TypeEqual(c.Type, w) {
			t.Errorf("val %s の coalesce の type = %s、期待は %s", v.Name, ir.Text(c.Type), ir.Text(w))
		}
	}
}
