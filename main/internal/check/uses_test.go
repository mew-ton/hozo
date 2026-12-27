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
  exception Mine;
  classify Failure of any exception {
    Known: any exception as b.Gone;
    Typed: any exception as b.E;
    Own: any exception as Mine;
    Other: any exception as else;
  }
  fn keep(x: string);
  fn thrown(x: string) {
    try {
      match (x by Kind) {
        A => throw c.Refused(x);
        else => none;
      };
      c.risky(x);
    } catch (e) {
      match (e by Failure) {
        Typed, Known => none;
        else => none;
      };
    }
    match (x by c.Size) {
      Small => none;
      else => none;
    }
  }
  fn last(x: string) {
    try {
      c.risky(x);
    } catch (e) {
      throw c.Refused(x);
    }
  }
  fn again(x: string) {
    try {
      c.risky(x);
    } catch (e) {
      throw e;
    }
  }
  fn caught(x: string) {
    try {
      c.risky(x);
    } catch (e) {
      match (e by Failure) {
        Typed => none;
        Own => none;
        else => none;
      };
    }
  }
  fn typed(x: string) {
    val m: b.M = { id: x };
    keep(m.id);
  }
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
  model Holder { deep: c.Deep[]; }
  fn hold(h: Holder);
  fn inside(h: Holder) {
    hold(h);
  }
}
namespace b {
  export model M { id: string; }
  export model N { id: string; }
  export exception Gone;
  export exception E(n: N);
}
namespace c {
  export classify Size of string { Small; Large; }
  export model Extra { id: string; }
  export model Deep { pick: Pick; next: Deep?; }
  export union Pick { One: b.M; Two: b.N; }
  export fn one(x: string, m: b.M?);
  export fn two(x: string, n: b.N?);
  export fn three(x: string, e: Extra?);
  export exception Refused(id: string, m: b.M?);
  export fn risky(x: string, n: b.N?): throws b.Gone;
}
`

// TestUses は、宣言の Uses: 別の名前空間の宣言を、最初に出た順で、一度ずつ。配線は、本体の文から数える分（呼ぶ op、val の型、throw）を、
// 本体に書いた順に数え、その後に、match から数える分（分類と、アームが受けるケースの例外）、最後に、指した型と例外の中の型を数える。
func TestUses(t *testing.T) {
	p, ds := compileText(t, usesSpec)
	wantCodes(t, ds, "WIRE_REQ18") // a.thrown: try の中の match
	ix := newIndex(p)
	for name, want := range map[string][]string{
		"a.Box":    {"b.N", "b.M"},
		"a.Own":    {},
		"a.Shaped": {"b.N", "b.M"},
		"a.Local":  {},
		"a.leaf":   {"b.M", "b.N", "b.Gone"},
		"a.mixed":  {"b.N", "b.M", "c.Size"},
		"a.nested": {"c.Extra", "b.M"},
		"a.thrown": {"c.Refused", "b.M", "b.N", "b.Gone", "b.E", "c.Size"},
		"a.again":  {"b.Gone", "b.N"},
		"a.typed":  {"b.M"},
		"a.last":   {"c.Refused", "b.N", "b.M"},
		"a.caught": {"b.N", "b.E", "b.Gone"},
		"c.one":    {"b.M"},
		"a.hold":   {},
		"a.inside": {"c.Deep", "c.Pick", "b.M", "b.N"},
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
