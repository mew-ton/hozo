package ir

import (
	"reflect"
	"testing"
)

func TestLookup(t *testing.T) {
	p := sampleProgram()
	d := p.Lookup("server.User")
	m, ok := As[Model](d)
	if !ok {
		t.Fatalf("Lookup(server.User) = %T, want *Model", d)
	}
	if m.Name != "server.User" || KindOf(*m) != "model" || len(m.Fields) != 6 {
		t.Errorf("unexpected model: %+v", m)
	}
	if s, ok := As[State](p.Lookup("db")); !ok || s.Shape != StateList {
		t.Errorf("Lookup(db) = %#v", p.Lookup("db"))
	}
	if p.Lookup("server.nothing") != nil {
		t.Error("Lookup of unknown must be nil")
	}
	if p.Lookup("User") != nil {
		t.Error("Lookup must match the FQN, not the short name")
	}
	// 戻り値は、値（写し）: 書き換えても、Program には反映しない。Replace で戻すと、反映する。
	op, ok := As[Op](p.Lookup("server.notify"))
	if !ok {
		t.Fatal("server.notify が op でない")
	}
	op.Signature.Effects = NamedEffects("x")
	if got := Must[Op](p.Lookup("server.notify")).Signature.Effects; len(got) != 0 {
		t.Errorf("写しへの書き込みが、Program に反映した: %v", got)
	}
	if !p.Replace(*op) {
		t.Fatal("Replace が、server.notify を見つけない")
	}
	if got := Must[Op](p.Lookup("server.notify")).Signature.Effects; len(got) != 1 || got[0] != (NamedEffect{Effect: "x"}) {
		t.Errorf("Replace で戻した書き込みが、Program にない: %v", got)
	}
	if p.Replace(Op{Name: "server.nothing"}) {
		t.Error("ない宣言を、置き換えた")
	}
	var nilP *Program
	if nilP.Lookup("x") != nil || nilP.Namespace("") != nil {
		t.Error("nil program must answer nil")
	}
}

func TestNamespace(t *testing.T) {
	p := sampleProgram()
	g := p.Namespace("")
	if g == nil || g.Name != "" || len(g.Decls) != 6 {
		t.Fatalf("global namespace: %+v", g)
	}
	s := p.Namespace("server")
	if s == nil || s.Description == nil || s.Description.Summary != "The server." {
		t.Fatalf("server namespace: %+v", s)
	}
	if s != &p.Namespaces[1] {
		t.Error("Namespace must return a pointer into Namespaces")
	}
	if p.Namespace("browser") != nil {
		t.Error("unknown namespace must be nil")
	}
}

func TestViewSignature(t *testing.T) {
	v := sampleView()
	sig := v.Signature("server.findUser")
	if sig == nil {
		t.Fatal("Signature(server.findUser) = nil")
	}
	if len(sig.Bound) != 1 || sig.Bound[0].State != "db" || len(sig.Params) != 1 || sig.Params[0].Name != "in" {
		t.Errorf("unexpected signature: %+v", sig)
	}
	if !reflect.DeepEqual(*sig, v.Ops["server.findUser"]) {
		t.Error("Signature must return a copy of the map's value")
	}
	if v.Signature("server.unknown") != nil {
		t.Error("unknown op must be nil")
	}
	var nilV *View
	if nilV.Signature("x") != nil {
		t.Error("nil view must answer nil")
	}
	if (&View{}).Signature("x") != nil {
		t.Error("nil ops must answer nil")
	}
}

func TestVersion(t *testing.T) {
	if Version != "0.39" {
		t.Errorf("Version = %q", Version)
	}
}

// TestVersionAccepts は plugins/language/spec/plugin-protocol.hozo「版の合わせ方」の表: 大きい版が同じで、プラグインの小さい版が、hozoc の
// 小さい版以下なら、合う。版の文字列として読めないものは、合わない。
func TestVersionAccepts(t *testing.T) {
	cases := []struct {
		host, plugin string
		want         bool
	}{
		{"1.0", "1.0", true},
		{"1.3", "1.0", true}, // 古いプラグインは、新しい小さい版の hozoc で動く
		{"1.3", "1.3", true},
		{"1.10", "1.9", true}, // 数として比べる（文字列の順ではない）
		{"1.0", "1.1", false}, // 新しいプラグインは、古い hozoc では動かない
		{"1.9", "1.10", false},
		{"2.0", "1.0", false}, // 大きい版が違う
		{"1.0", "2.0", false},
		{"1.0", "0.23", false},
		// 大きい版が 0 の間は、ぴったり同じ版だけ
		{"0.24", "0.24", true},
		{"0.24", "0.23", false},
		{"0.25", "0.24", false},
		{"0.24", "0.25", false},
		{"0.24", "1.0", false},
		{"1.0", "", false},
		{"1.0", "1", false},
		{"1.0", "1.", false},
		{"1.0", ".0", false},
		{"1.0", "1.x", false},
		{"1.0", "1.0.0", false},
		{"1.0", "-1.0", false},
		{"1.0", "+1.0", false},
		{"1.0", " 1.0", false},
		{"", "1.0", false},
	}
	for _, c := range cases {
		if got := VersionAccepts(c.host, c.plugin); got != c.want {
			t.Errorf("VersionAccepts(%q, %q) = %v, want %v", c.host, c.plugin, got, c.want)
		}
	}
}
