package validvocab

import (
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// このファイルは plugins/valid/spec/valid.hozo の Check.Targets（確かめる型）の規則の各行を、手で組み立てた小さな IR で確かめる
// （CONTRIBUTING.md「単体テスト」の `plugins/valid/validvocab`）。規則を使うトランスパイラ（go-valid）が、出したコードで満たすことは、
// その統合テストが確かめる。

// applied は、デコレータ decorators（FQN）の適用の列。
func applied(decorators ...string) []ir.Application {
	var out []ir.Application
	for _, d := range decorators {
		out = append(out, ir.Application{Decorator: d})
	}
	return out
}

func scalar(fqn string, base ir.Type, decorators ...string) *ir.Scalar {
	return &ir.Scalar{Name: fqn, Decorators: applied(decorators...), Base: base}
}

func model(fqn string, fields ...ir.Field) *ir.Model {
	return &ir.Model{Name: fqn, Fields: fields}
}

// index は、インデックスの model（plugins/language/spec/types.hozo「インデックスの model」）。
func index(fqn string, key, value ir.Type) *ir.Model {
	return &ir.Model{Name: fqn, Index: &ir.ModelIndex{Name: "name", Key: key, Value: value}}
}

func field(name string, t ir.Type, decorators ...string) ir.Field {
	f := ir.Field{Name: name, Type: t}
	for _, d := range decorators {
		f.Decorators = append(f.Decorators, ir.Application{Decorator: d})
	}
	return f
}

func TestChecked(t *testing.T) {
	p := program(map[string][]ir.Decl{
		"type": {
			// 1: @valid.* が付いた scalar
			*scalar("type.Email", ir.String(), "valid.format"),
			// 標準でない valid の制約（ほかのプラグインの語彙が足したもの）も、@valid.* の一つ
			*scalar("type.Code", ir.String(), "valid.checkDigit"),
			// valid の語彙でないデコレータは数えない（名前空間 valid.sub、valid で始まるだけの名前空間、グローバル）
			*scalar("type.Plain", ir.String(), "db.key", "valid.sub.x", "validx.min", "valid"),
			// 2: 元の型が確かめる scalar である scalar。その先も
			*scalar("type.WorkEmail", ir.Ref("type.Email")),
			*scalar("type.BossEmail", ir.Ref("type.WorkEmail")),
			*scalar("type.PlainId", ir.Ref("type.Plain")),
		},
		"app": {
			// 3: @valid.* が付いたフィールドを持つ model
			*model("app.Named", field("name", ir.String(), "valid.length")),
			*model("app.Marked", field("id", ir.String(), "db.key")),
			// 4: 確かめる型をフィールドの型に持つ model。optional、array、インデックスの model の値を通して見る
			*model("app.Direct", field("email", ir.Ref("type.Email"))),
			*model("app.Opt", field("email", ir.Optional(ir.Ref("type.Email")))),
			*model("app.List", field("emails", ir.Array(ir.Ref("type.Email")))),
			*model("app.Map", field("emails", ir.Ref("app.Emails"))),
			*model("app.Deep", field("x", ir.Optional(ir.Array(ir.Ref("app.NamedLists"))))),
			// インデックスのキーは見ない（値だけ）
			*model("app.Keyed", field("byEmail", ir.Ref("app.ByEmail"))),
			// インデックスの model そのものは、確かめる型ではない（値を回すのは、それをフィールドの型に持つ model）
			*index("app.Emails", ir.String(), ir.Ref("type.Email")),
			*index("app.NamedLists", ir.String(), ir.Array(ir.Optional(ir.Ref("app.Named")))),
			*index("app.ByEmail", ir.Ref("type.Email"), ir.String()),
			// インデックスの model だけを辿って、自分に戻る（値を持たない循環）: 止まる
			*index("app.Tree", ir.String(), ir.Ref("app.Tree")),
			*model("app.Forest", field("root", ir.Ref("app.Tree"))),
			*model("app.NoCheck", field("id", ir.Ref("type.PlainId")), field("at", ir.Datetime()), field("m", ir.Ref("app.Marked"))),
			// 当たるものがなくなるまで繰り返す: 順に辿る model と、互いを参照する model
			*model("app.Outer", field("mid", ir.Ref("app.Mid"))),
			*model("app.Mid", field("inner", ir.Array(ir.Ref("app.Named")))),
			*model("app.Ping", field("pong", ir.Optional(ir.Ref("app.Pong")))),
			*model("app.Pong", field("ping", ir.Optional(ir.Ref("app.Ping"))), field("n", ir.Int(), "valid.min")),
			*model("app.Loop", field("self", ir.Optional(ir.Ref("app.Loop")))),
			// 5: アームの型のどれかが、確かめる scalar か model への ref である union。4: それをフィールドの型（通して見たもの）に持つ model
			ir.Union{Name: "app.Contact", Variant: ir.UnionArms, Arms: []ir.UnionArm{{Name: "Mail", Type: ir.Ref("type.Email")}}},
			*model("app.Holder", field("contact", ir.Ref("app.Contact"))),
			*model("app.Holders", field("contacts", ir.Array(ir.Optional(ir.Ref("app.Contact"))))),
			// アームの型が、ref でない（配列）か、確かめない型への ref なら、5 に当たらない
			ir.Union{Name: "app.Loose", Variant: ir.UnionArms, Arms: []ir.UnionArm{
				{Name: "Many", Type: ir.Array(ir.Ref("type.Email"))}, {Name: "Plain", Type: ir.Ref("type.Plain")}}},
			*model("app.LooseHolder", field("loose", ir.Ref("app.Loose"))),
			// アームの型が、確かめる union への ref でも、5 に当たらない（scalar か model への ref だけを数える）
			ir.Union{Name: "app.Nested", Variant: ir.UnionArms, Arms: []ir.UnionArm{{Name: "Inner", Type: ir.Ref("app.Contact")}}},
			*model("app.NestedHolder", field("nested", ir.Ref("app.Nested"))),
			// 確かめる model への ref のアーム（同じ名前空間の model）
			ir.Union{Name: "app.Party", Variant: ir.UnionArms, Arms: []ir.UnionArm{{Name: "Who", Type: ir.Ref("app.Named")}, {Name: "Raw", Type: ir.String()}}},
			// 例外は、引数の型が確かめる型でも（scalar、model、包まれた型）、確かめる型ではない
			ir.Exception{Name: "app.Bad", Params: []ir.OpParam{{Name: "value", Type: ir.Ref("app.Named")}}},
			ir.Exception{Name: "app.Bad3", Params: []ir.OpParam{
				{Name: "email", Type: ir.Ref("type.Email")}, {Name: "named", Type: ir.Optional(ir.Ref("app.Named"))}, {Name: "list", Type: ir.Array(ir.Ref("app.Direct"))}}},
			// その場で書いた model（合成した model。ユニオンのアーム）は、普通の model
			ir.Model{Name: "app.Page.Ready", SynthesizedFrom: ir.Opt("app.Page"), Fields: []ir.Field{field("n", ir.Int(), "valid.max")}},
			ir.Exception{Name: "app.Bad2", Params: []ir.OpParam{{Name: "n", Type: ir.Int()}}},
			// View が見る側のために合成した model（synthesizedFrom が op の FQN）は、仕様の宣言でないので数えない
			ir.Op{Name: "app.send"},
			ir.Model{Name: "app.send$in", SynthesizedFrom: ir.Opt("app.send"), Fields: []ir.Field{field("email", ir.Ref("type.Email"))}},
		},
	}, "type", "app")

	want := map[string]bool{
		"type.Email": true, "type.Code": true, "type.Plain": false,
		"type.WorkEmail": true, "type.BossEmail": true, "type.PlainId": false,
		"app.Named": true, "app.Marked": false,
		"app.Direct": true, "app.Opt": true, "app.List": true, "app.Map": true, "app.Deep": true,
		"app.Keyed": false, "app.NoCheck": false,
		"app.Emails": false, "app.NamedLists": false, "app.ByEmail": false, "app.Tree": false, "app.Forest": false,
		"app.Outer": true, "app.Mid": true, "app.Ping": true, "app.Pong": true, "app.Loop": false,
		"app.Contact": true, "app.Holder": true, "app.Holders": true, "app.Loose": false, "app.LooseHolder": false, "app.Bad": false,
		"app.Nested": false, "app.NestedHolder": false, "app.Party": true,
		"app.Page.Ready": true, "app.Bad2": false, "app.Bad3": false,
		"app.send": false, "app.send$in": false,
		"app.Nowhere": false, "": false,
	}
	got := Checked(p)
	for fqn, w := range want {
		if got[fqn] != w {
			t.Errorf("Checked()[%q] = %v, want %v", fqn, got[fqn], w)
		}
	}
	for fqn := range got {
		if _, listed := want[fqn]; !listed && got[fqn] {
			t.Errorf("Checked() が、表にない %q を含む", fqn)
		}
	}
	if len(Checked(nil)) != 0 {
		t.Error("Program が nil なのに、確かめる型がある")
	}
}

// 継承した model は、展開済みのフィールド（受け継いだデコレータを含む）で判定する。
func TestCheckedExtends(t *testing.T) {
	p := program(map[string][]ir.Decl{"app": {
		*model("app.User", field("name", ir.String(), "valid.length"), field("hash", ir.String())),
		ir.Model{Name: "app.Public", Extends: &ir.ModelExtends{Base: "app.User", Removed: []string{"hash"}},
			Fields: []ir.Field{field("name", ir.String(), "valid.length")}},
		// 制約の付いたフィールドをなくした model は、もう確かめる型ではない
		ir.Model{Name: "app.Bare", Extends: &ir.ModelExtends{Base: "app.User", Removed: []string{"name"}},
			Fields: []ir.Field{field("hash", ir.String())}},
	}}, "app")
	got := Checked(p)
	for fqn, w := range map[string]bool{"app.User": true, "app.Public": true, "app.Bare": false} {
		if got[fqn] != w {
			t.Errorf("Checked()[%q] = %v, want %v", fqn, got[fqn], w)
		}
	}
}
