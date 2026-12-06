package sema

import (
	"strings"
	"testing"
)

// TestValTypeMessages は、型を書かない val の TYPE_REQ16 の、位置と、文面と、Related（main/docs/types.md「val の型」の 2。
// 決定 MAIN_ADR406、MAIN_ADR407）: 分かれ道の別々の道が入れる式の型が等しくないときは、後ろの文の式に、二つの型と直し方。Related に、
// 最初の文の式。集める式の型がそろわないとき（none と、省略可能でない型の式）は、型の分かる、最初の集める式に、直し方。
func TestValTypeMessages(t *testing.T) {
	res, fs := analyzeProject(t, project{"a.hozo": `namespace a {
  model M { id: string; }
  classify K of M { A; B; }
  fn one(m: M): M;
  fn maybe(m: M): M?;
  fn use(m: M?);
  fn opts(ms: M?[]);
  fn f(m: M, ms: M[]) {
    val x;
    match (m by K) {
      A => { x = one(m); };
      B => { x = maybe(m); };
    }
    val ys;
    for (val i of ms) {
      ys collect none;
      ys collect one(i);
    }
    use(x);
    opts(ys);
  }
}
`}, false)
	want := map[int]struct {
		parts   []string
		related int
	}{
		12: {parts: []string{"val x", "a.M と a.M?", "val に型を書く（val x: T）"}, related: 11},
		17: {parts: []string{"val ys", "そろわない", "val に型を書く（val ys: T?[]）"}},
	}
	seen := map[int]bool{}
	for _, d := range res.Diags {
		line := fs.Position(d.Span.File, d.Span.Start).Line
		w, ok := want[line]
		if d.Code != "TYPE_REQ16" || !ok {
			t.Errorf("想定しない診断: %d 行目 %s %s", line, d.Code, d.Message)
			continue
		}
		seen[line] = true
		for _, part := range w.parts {
			if !strings.Contains(d.Message, part) {
				t.Errorf("%d 行目の文面に %q がない: %s", line, part, d.Message)
			}
		}
		if w.related == 0 {
			continue
		}
		if len(d.Related) != 1 {
			t.Errorf("%d 行目の Related が %d 件（期待は、最初の文の式の一件）", line, len(d.Related))
			continue
		}
		if got := fs.Position(d.Related[0].Span.File, d.Related[0].Span.Start).Line; got != w.related {
			t.Errorf("%d 行目の Related の位置 = %d 行目（期待は %d 行目）", line, got, w.related)
		}
	}
	for line := range want {
		if !seen[line] {
			t.Errorf("%d 行目に TYPE_REQ16 が出ない", line)
		}
	}
}
