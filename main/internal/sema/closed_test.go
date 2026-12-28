package sema

import (
	"reflect"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// このファイルは、閉じた分類（plugins/language/spec/check.hozo「閉じた分類」「ケースの判定」「アームが受けるケース」）の IR: else のアームの
// cases と else（plugins/language/spec/ir-spec.hozo「配線」の MatchArm）、else のアームの中の対象の型（plugins/language/spec/types.hozo「アームの中の対象の型」の 1）、
// 残りのケースを書かない分類の decidedBy。診断（MATCH_REQ2、MATCH_REQ8、CLS_REQ1、CLS_REQ2）は testdata/rules が確かめる。

const closedSource = `
namespace a {
  model M { id: string; }
  model N { id: string; }
  model O { id: string; }
  union Three { Ready: M; Missing: N; Broken: O; }
  scalar Email extends string;
  state token: nullable<string>;
  state carts: list<M>;
  fn find(): M?;
  fn takeM(m: M): void;
  fn takeO(o: O): void;
  fn takeA(m: M on K.A): void;
  fn takeString(s: string): void;
  fn f(): void;

  classify K of M { A; B; C; D; E; }
  classify Arrival of find { Arrived: find as M; }
  classify Part of Three { IsReady: Three as M; IsMissing: Three as N; }
  classify Whole of Three { IsReady: Three as M; IsMissing: Three as N; IsBroken: Three as O; }
  classify F of find { Found: find as M; NotFound: find as else; }
  classify Held of token { Holding: token as string; }
  classify Valid of string { Ok: string as Email; }
  classify Session of token { LoggedIn: token as string; LoggedOut: token as else; }

  fn wire(m: M, three: Three): void {
    match(m by K){ A => takeA(m); else => none; };
    match(m by K){ D, A => f(); C => f(); else => none; };
    match(m by K){ B, C, D, E => f(); else => takeA(m); };
    val   x = find();
    match(x by F){ NotFound => none; else => takeM(x); };
    match(x by Arrival){ Arrived => takeM(x); };
    match(three by Whole){ IsReady => takeM(three); else => f(); };
    match(three by Whole){ IsReady, IsMissing => f(); else => takeO(three); };
    match(token by nullable){ Some => f(); else => none; };
    match(x by nullable){ None => none; else => takeM(x); };
    match(carts by list){ HasItems => f(); else => none; };
    match(by Session){ LoggedOut => none; else => takeString(token); };
  }
}
`

func analyzeClosed(t *testing.T) *ir.Program {
	t.Helper()
	res, fs := analyzeProject(t, project{"a.hozo": closedSource}, false)
	noErrors(t, res, fs)
	for _, d := range res.Diags {
		t.Errorf("想定しない診断: %s %s", d.Code, d.Message)
	}
	return res.Program
}

// TestClosedDecidedBy は、残りを受けるケースのない分類も、条件 1〜3 を満たせば、型で決まること（plugins/language/spec/check.hozo「ケースの判定」。
// 条件 4 は欠番）。述語の要る絞り込みのケースがあれば、述語で決まる。
func TestClosedDecidedBy(t *testing.T) {
	p := analyzeClosed(t)
	for name, want := range map[string]ir.DecidedBy{
		"a.Arrival": ir.DecidedType,      // presence で、残りのケースがない
		"a.Part":    ir.DecidedType,      // variant で、すべてのアームを覆わず、残りのケースもない
		"a.Whole":   ir.DecidedType,      // variant で、すべてのアームを覆う
		"a.F":       ir.DecidedType,      // presence と、残りのケース
		"a.Held":    ir.DecidedType,      // 対象の状態が一つの状態の分類
		"a.K":       ir.DecidedPredicate, // as を持たないケース
		"a.Valid":   ir.DecidedPredicate, // 述語の要る絞り込み
	} {
		c := ir.Must[ir.Classify](p.Lookup(name))
		if c.DecidedBy != want {
			t.Errorf("%s: decidedBy = %s、期待は %s", name, c.DecidedBy, want)
		}
	}
	if c := ir.Must[ir.Classify](p.Lookup("a.Arrival")); len(c.Cases) != 1 || c.ElseCase() != nil {
		t.Errorf("a.Arrival: cases = %d、ElseCase = %v", len(c.Cases), c.ElseCase())
	}
}

// TestElseArm は、else のアームの IR と、その中の対象の型。
func TestElseArm(t *testing.T) {
	p := analyzeClosed(t)
	stmts := ir.Must[ir.Op](p.Lookup("a.wire")).Body.Statements
	type arm struct {
		cases    []string
		isElse   bool
		narrowed []string
	}
	armsOf := func(i int) []arm {
		var out []arm
		for _, a := range stmts[i].(ir.MatchStmt).Match.Arms {
			x := arm{cases: a.Cases, isElse: a.Else}
			for _, n := range a.Narrowed {
				x.narrowed = append(x.narrowed, ir.Val(n.State)+":"+ir.Text(n.Type))
			}
			out = append(out, x)
		}
		return out
	}
	tests := []struct {
		name string
		stmt int
		want []arm
	}{
		// else のアームの cases は、ほかのアームが並べなかったケース（分類の宣言の順）。対象は、受けるケースに絞り込んだ型
		// （plugins/language/spec/types.hozo「アームの中の対象の型」の 3。二つ以上を受ける else は、もとの型を変えない: 3.1）
		{"1 : 4", 0, []arm{{[]string{"A"}, false, []string{":a.M on a.K.A"}}, {[]string{"B", "C", "D", "E"}, true, []string{":a.M on a.K.B | a.K.C | a.K.D | a.K.E"}}}},
		// 名前で並べたアームの cases は書かれた順。else は、並べなかった B と E
		{"名前のアームが二つ", 1, []arm{{[]string{"D", "A"}, false, []string{":a.M on a.K.D | a.K.A"}}, {[]string{"C"}, false, []string{":a.M on a.K.C"}}, {[]string{"B", "E"}, true, []string{":a.M on a.K.B | a.K.E"}}}},
		// 受けるケースがちょうど一つの else のアームは、そのケースを名前で書いたアームと同じ
		{"else が一つのケース", 2, []arm{{[]string{"B", "C", "D", "E"}, false, []string{":a.M on a.K.B | a.K.C | a.K.D | a.K.E"}}, {[]string{"A"}, true, []string{":a.M on a.K.A"}}}},
		// 型を書いたケース一つを受ける else のアーム: もとの型は、書いた型。残りのケース（presence）のアームは、もとの型が外のまま
		{"else が as のケース", 4, []arm{{[]string{"NotFound"}, false, []string{":a.M? on a.F.NotFound"}}, {[]string{"Found"}, true, []string{":a.M on a.F.Found"}}}},
		// ケースが一つの分類: アームは一つ
		{"ケースが一つの分類", 5, []arm{{[]string{"Arrived"}, false, []string{":a.M on a.Arrival.Arrived"}}}},
		// variant: 二つのケースを受ける else のアームは、もとの型が外のまま（3.1）、一つなら、そのアームの型（3.2）
		{"variant、else が二つ", 6, []arm{{[]string{"IsReady"}, false, []string{":a.M on a.Whole.IsReady"}}, {[]string{"IsMissing", "IsBroken"}, true, []string{":a.Three on a.Whole.IsMissing | a.Whole.IsBroken"}}}},
		{"variant、else が一つ", 7, []arm{{[]string{"IsReady", "IsMissing"}, false, []string{":a.Three on a.Whole.IsReady | a.Whole.IsMissing"}}, {[]string{"IsBroken"}, true, []string{":a.O on a.Whole.IsBroken"}}}},
		// 標準の分類: ケースは、ない側、ある側の順（nullable は None、Some。list は Empty、HasItems）。Some だけを受ける
		// by nullable の else のアームは T
		{"by nullable、else が None", 8, []arm{{[]string{"Some"}, false, []string{":string"}}, {[]string{"None"}, true, nil}}},
		{"by nullable、else が Some", 9, []arm{{[]string{"None"}, false, nil}, {[]string{"Some"}, true, []string{":a.M"}}}},
		{"by list", 10, []arm{{[]string{"HasItems"}, false, nil}, {[]string{"Empty"}, true, nil}}},
		// 状態の分類: narrowed は state を持つ
		{"状態の分類", 11, []arm{{[]string{"LoggedOut"}, false, nil}, {[]string{"LoggedIn"}, true, []string{"a.token:string"}}}},
	}
	for _, tt := range tests {
		if got := armsOf(tt.stmt); !reflect.DeepEqual(got, tt.want) {
			t.Errorf("%s: アーム = %+v、期待は %+v", tt.name, got, tt.want)
		}
	}
}
