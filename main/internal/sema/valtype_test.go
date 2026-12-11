package sema

import (
	"strings"
	"testing"
)

// TestValTypeMessages は、型を書かない val の TYPE_REQ16 と TYPE_REQ23 の、位置と、文面と、Related（main/docs/types.md「val の型」の 2。
// 決定 LANG_ADR478、LANG_ADR479、LANG_ADR480）: 分かれ道の別々の道が入れる式の型が等しくないときは、後ろの文の式に、二つの型と直し方。Related に、
// 最初の文の式。集める式の型が等しくないときも、同じ形。型を書かない val に集める none は、その none に TYPE_REQ23 と、直し方
// （省略可能でない型の式と一緒でも、TYPE_REQ16 を重ねない。決定 LANG_ADR480）。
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
    val zs;
    for (val i of ms) {
      ys collect none;
      ys collect one(i);
      zs collect one(i);
      zs collect maybe(i);
    }
    use(x);
    opts(ys);
    opts(zs);
  }
}
`}, false)
	want := map[int]struct {
		code    string
		parts   []string
		related int
	}{
		12: {code: "TYPE_REQ16", parts: []string{"val x", "a.M と a.M?", "val に型を書く（val x: T）"}, related: 11},
		17: {code: "TYPE_REQ23", parts: []string{"val ys", "none からは", "val に型を書く（val ys: T?[]）"}},
		20: {code: "TYPE_REQ16", parts: []string{"val zs", "a.M と a.M?", "val に型を書く（val zs: T[]）"}, related: 19},
	}
	seen := map[int]bool{}
	for _, d := range res.Diags {
		line := fs.Position(d.Span.File, d.Span.Start).Line
		w, ok := want[line]
		if !ok || d.Code != w.code {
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
			t.Errorf("%d 行目に、期待する診断が出ない", line)
		}
	}
}
