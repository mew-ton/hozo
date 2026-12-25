package check

import (
	"reflect"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

const usesSpec = `
namespace a {
  model Box { n: b.N[]; own: Own; m: b.M?; again: b.N; }
  model Own { id: string; }
  exception Shaped(n: b.N): b.M {
    return { id: "x" };
  }
  exception Local(id: string): Own {
    return { id: id };
  }
  classify Kind of string { A; Other; }
  fn leaf(m: b.M): b.N throws b.Gone;
  fn mixed(x: string) {
    match (x by c.Size) {
      Small => { c.two(x); };
      else => c.one(x);
    }
  }
  fn nested(xs: string[], x: string) {
    for (val each of xs) {
      c.three(each);
    }
    match (x by Kind) {
      A => c.one(x);
      else => none;
    }
  }
}
namespace b {
  export model M { id: string; }
  export model N { id: string; }
  export exception Gone;
}
namespace c {
  export classify Size of string { Small; Large; }
  export model Extra { id: string; }
  export fn one(x: string, m: b.M?);
  export fn two(x: string, n: b.N?);
  export fn three(x: string, e: Extra?);
}
`

// TestUses は、宣言の Uses: 別の名前空間の宣言を、最初に出た順で、一度ずつ。配線は、呼ぶ op を、本体に書いた順に数え、
// その後に、match の分類を数える。
func TestUses(t *testing.T) {
	p, ds := compileText(t, usesSpec)
	wantCodes(t, ds)
	ix := newIndex(p)
	for name, want := range map[string][]string{
		"a.Box":    {"b.N", "b.M"},
		"a.Own":    {},
		"a.Shaped": {"b.N", "b.M"},
		"a.Local":  {},
		"a.leaf":   {"b.M", "b.N", "b.Gone"},
		"a.mixed":  {"b.N", "b.M", "c.Size"},
		"a.nested": {"c.Extra", "b.M"},
		"c.one":    {"b.M"},
	} {
		got := []string{}
		var found []ir.Use
		if op := ix.op(name); op != nil {
			found = op.Uses
		} else {
			found = usesOf(ix.decls[name])
		}
		for _, used := range found {
			got = append(got, used.Decl)
		}
		if !reflect.DeepEqual(got, want) {
			t.Errorf("%s の Uses = %v, want %v", name, got, want)
		}
	}
}
