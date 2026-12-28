package rustlang

import (
	"errors"
	"path/filepath"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/hozotest"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// views は、基底のテストの入力 name（plugins/rust/internal/rustbase/testdata/<name>）の View の列。名前空間 → View。
func views(t *testing.T, name string) map[string]*ir.View {
	t.Helper()
	out := map[string]*ir.View{}
	for _, v := range hozotest.Views(t, filepath.Join("..", "internal", "rustbase", "testdata", name), hozotest.Options{PluginDirs: []string{filepath.Join("..", "..")}}) {
		out[v.Viewer] = v
	}
	return out
}

func config(dir string, options ir.Options) ir.NamespaceConfig {
	return ir.NamespaceConfig{Index: 1, Base: "rust", Dir: dir, Options: ir.TranspilerOptions{"rust": options}}
}

// TestLayout は、出力の置き場（Requirement.RUST_REQ2 の「モジュールとパス」）と、それを作れない設定（Requirement.RUST_REQ17、
// Requirement.RUST_REQ20）。
func TestLayout(t *testing.T) {
	l, err := layoutOf("shop", config("src/generated/shop", nil), true)
	if err != nil || l.Path() != "crate::generated::shop" || l.SourceDir != "src" {
		t.Errorf("既定の source_dir: %+v, %v", l, err)
	}
	if got := l.PiggybackFile("rust-valid"); got != "src/generated/shop/rust_valid.rs" {
		t.Errorf("PiggybackFile = %q", got)
	}
	l, err = layoutOf("shop", config("shop", ir.Options{"source_dir": "."}), true)
	if err != nil || l.Path() != "crate::shop" {
		t.Errorf("source_dir がルート: %+v, %v", l, err)
	}
	for name, cfg := range map[string]ir.NamespaceConfig{
		"source_dir が文字列でない":   config("src/a", ir.Options{"source_dir": 1.0}),
		"source_dir が .. を含む":  config("src/a", ir.Options{"source_dir": "../src"}),
		"出力先が source_dir の外":   config("gen/a", nil),
		"出力先が source_dir そのもの": config("src", nil),
	} {
		l, err := layoutOf("a", cfg, true)
		if es := Errors(err); l != nil || len(es) != 1 || es[0].Code != "RUST_REQ20" {
			t.Errorf("%s: %+v, %v（RUST_REQ20 のはず）", name, l, err)
		}
	}
	// 使えない crate は、一つ。置き場も返す（出力のパスは、crate を使わない）
	for name, value := range map[string]any{"文字列でない": 1.0, "予約語": "type", "基底のファイルの名前": "ops"} {
		l, err := layoutOf("a", config("src/a", ir.Options{"crate": value}), true)
		if es := Errors(err); l == nil || l.Crate != "" || len(es) != 1 || es[0].Code != "RUST_REQ20" {
			t.Errorf("crate が%s: %+v, %v（置き場と、RUST_REQ20 のはず）", name, l, err)
		}
	}
	// モジュールの名前にできない名前は、名前ごとに一つ。置き場も返す
	l, err = layoutOf("a", config("src/Gen/type/std/ok", nil), true)
	if es := Errors(err); l == nil || len(es) != 3 || es[0].Code != "RUST_REQ17" {
		t.Errorf("モジュールの名前にできない名前: %+v, %v", l, err)
	}
	l, err = layoutOf("a", config("src/a", ir.Options{"crate": "hozo_common"}), true)
	if err != nil || l.Crate != "hozo_common" || l.Path() != "crate::a" {
		t.Errorf("crate: %+v, %v", l, err)
	}
	if _, err := layoutOf("a", config("src/Gen", nil), false); err != nil {
		t.Errorf("別の出力の置き場は、名前を見ない: %v", err)
	}
}

// TestHomeAndTypes は、別の名前空間の型の置き場（plugins/language/spec/config.hozo「型の置き場」）と、型の書き方（Requirement.RUST_REQ4 の表）。
// 入力は、基底のテストの types（名前空間 app が、名前空間 type の型を使う）。
func TestHomeAndTypes(t *testing.T) {
	vs := views(t, "types")
	app := vs["app"]
	own, err := LayoutOf(app)
	if err != nil {
		t.Fatal(err)
	}
	home, err := HomeOf(app, "type")
	if err != nil || home.Dir != "src/generated/type_" {
		t.Fatalf("HomeOf: %+v, %v", home, err)
	}
	if _, err := HomeOf(app, "nowhere"); !errors.Is(err, ErrNoHome) {
		t.Errorf("置き場のない名前空間: %v", err)
	}
	ty := NewTypes(app, own)
	for _, c := range []struct {
		typ  ir.Type
		want string
	}{
		{ir.RefType{Target: "type.Address"}, "crate::generated::type_::Address"},
		{ir.RefType{Target: "app.User"}, "User"},
		{ir.OptionalType{Of: ir.ArrayType{Of: ir.RefType{Target: "type.Address"}}}, "Option<Vec<crate::generated::type_::Address>>"},
		{ir.CoreType{Name: ir.CoreDatetime}, "hozo_runtime::DateTime"},
	} {
		if got, err := ty.Type(c.typ); err != nil || got != c.want {
			t.Errorf("Type(%v) = %q, %v; want %q", c.typ, got, err, c.want)
		}
	}
	if _, err := ty.Ref("app.Nothing"); err == nil {
		t.Error("宣言のない型を、書けた")
	}
	// 型の置き場の source_dir が違えば、別のクレート: 置き場の crate で始まるパス。crate がない、クレートの区切りと食い違うなら、書けない
	other := *home
	other.SourceDir = "other/src"
	if _, err := other.PathFrom(own); len(Errors(err)) != 1 || Errors(err)[0].Code != "RUST_REQ20" {
		t.Errorf("crate のない、別のクレートの型: %v", err)
	}
	other.Crate = "hozo_common"
	if got, err := other.PathFrom(own); err != nil || got != "hozo_common::generated::type_" {
		t.Errorf("別のクレートの型: %q, %v", got, err)
	}
	named := *own
	named.Crate = "hozo_common"
	if _, err := other.PathFrom(&named); len(Errors(err)) != 1 || Errors(err)[0].Code != "RUST_REQ20" {
		t.Errorf("違う source_dir に、同じ crate: %v", err)
	}
	same := *home
	same.Crate = "app"
	if _, err := same.PathFrom(&named); len(Errors(err)) != 1 || Errors(err)[0].Code != "RUST_REQ20" {
		t.Errorf("同じ source_dir に、違う crate: %v", err)
	}
	if got, err := same.PathFrom(own); err != nil || got != "crate::generated::type_" {
		t.Errorf("同じクレートの型（自分は crate を書かない）: %q, %v", got, err)
	}
}

// TestProjectHome は、別のプロジェクトから読んだ宣言の型の置き場（Requirement.RUST_REQ2 の「モジュールとパス」。決定 RUST_ADR84）。
// 入力は、基底のテストの projects/app（名前空間 shop が、相手のプロジェクト ../common の、名前空間 common の型と分類を使う）。
func TestProjectHome(t *testing.T) {
	app := views(t, "projects/app")["shop"]
	own, err := LayoutOf(app)
	if err != nil {
		t.Fatal(err)
	}
	ty := NewTypes(app, own)
	// 相手の単位の source_dir（src）は、相手のディレクトリとつないだ場所: 読む側の src と違うので、別のクレート
	home, err := ty.Home("common.Money")
	if err != nil || home.Dir != "../common/src/generated/common" || home.SourceDir != "../common/src" || home.Crate != "hozo_common" || home.Project != "../common" {
		t.Fatalf("Home: %+v, %v", home, err)
	}
	if got, err := ty.Ref("common.Money"); err != nil || got != "hozo_common::generated::common::Money" {
		t.Errorf("Ref = %q, %v", got, err)
	}
	if got, err := ty.ModuleOf("common.Size"); err != nil || got != "hozo_common::generated::common" {
		t.Errorf("ModuleOf = %q, %v", got, err)
	}
	if got, err := ty.ModuleOf("shop.Item"); err != nil || got != "crate::generated::shop" {
		t.Errorf("N の宣言の ModuleOf = %q, %v", got, err)
	}
	// 名前空間からは、相手の単位の置き場を、引けない（View.namespaces にあるのは、読む側の単位だけ）
	if _, err := HomeOf(app, "common"); !errors.Is(err, ErrNoHome) {
		t.Errorf("HomeOf: %v（ErrNoHome のはず）", err)
	}
	// 出力する名前空間にある、相手の宣言も、相手の単位の出力のパス（修飾なしの名前では、書かない。基底は、その出力を断る: 決定 RUST_ADR85）
	inCommon := *app
	inCommon.Viewer = "common"
	if got, err := NewTypes(&inCommon, own).Ref("common.Money"); err != nil || got != "hozo_common::generated::common::Money" {
		t.Errorf("出力する名前空間にある、相手の宣言の Ref = %q, %v", got, err)
	}
	money := ty.decls["common.Money"]
	// with は、相手のプロジェクトのディレクトリを dir に、その単位の出力先を out に、オプションを options に替えた View
	with := func(dir, out string, options ir.Options) *ir.View {
		v := *app
		v.Program.Projects = []ir.Project{{Dir: dir, Namespaces: map[string][]ir.NamespaceConfig{"common": {config(out, options)}}}}
		return &v
	}
	// 相手の source_dir が、.. を含む
	same, err := HomeOfDecl(with("src/lib", "src/lib/generated/common", ir.Options{"source_dir": "../.."}), "common", money)
	if es := Errors(err); same != nil || len(es) != 1 || es[0].Code != "RUST_REQ20" {
		t.Errorf(".. を含む source_dir: %+v, %v（RUST_REQ20 のはず）", same, err)
	}
	// 相手の source_dir が、読む側の source_dir と同じ場所なら、同じクレート
	same, err = HomeOfDecl(with("src", "src/common", ir.Options{"source_dir": "."}), "common", money)
	if err != nil {
		t.Fatal(err)
	}
	if got, err := same.PathFrom(own); err != nil || got != "crate::common" {
		t.Errorf("同じ場所の source_dir: %q, %v", got, err)
	}
	// 別のクレートなのに、crate がない
	bare, err := HomeOfDecl(with("../common", "../common/src/generated/common", nil), "common", money)
	if err != nil {
		t.Fatal(err)
	}
	if _, err := bare.PathFrom(own); len(Errors(err)) != 1 || Errors(err)[0].Code != "RUST_REQ20" {
		t.Errorf("crate のない、別のプロジェクトの、別のクレートの型: %v", err)
	}
	// 出力先が、相手の source_dir の下にない。使えない crate
	for name, v := range map[string]*ir.View{
		"出力先が source_dir の外": with("../common", "../common/gen/common", nil),
		"使えない crate":         with("../common", "../common/src/common", ir.Options{"crate": "type"}),
	} {
		if l, err := HomeOfDecl(v, "common", money); l != nil || len(Errors(err)) != 1 || Errors(err)[0].Code != "RUST_REQ20" {
			t.Errorf("%s: %+v, %v（RUST_REQ20 のはず）", name, l, err)
		}
	}
	// 相手のプロジェクトに、基底が rust の単位がない
	none := *app
	none.Program.Projects = []ir.Project{{Dir: "../common", Namespaces: map[string][]ir.NamespaceConfig{}}}
	if _, err := HomeOfDecl(&none, "common", money); !errors.Is(err, ErrNoHome) {
		t.Errorf("単位のない相手: %v（ErrNoHome のはず）", err)
	}
}

// TestOwnerHome は、語彙の持ち主の単位が型の置き場のとき（Requirement.RUST_REQ2 の「モジュールとパス」。決定 RUST_ADR84）。
// 入力は、基底のテストの owners/app（名前空間 shop が、語彙 common の持ち主 ../plugins/common の単位の出力の型を使う）。
func TestOwnerHome(t *testing.T) {
	app := views(t, "owners/app")["shop"]
	own, err := LayoutOf(app)
	if err != nil {
		t.Fatal(err)
	}
	// 持ち主の単位の source_dir（src）は、持ち主のディレクトリとつないだ場所: 読む側の src と違うので、別のクレート
	home, err := HomeOf(app, "common")
	if err != nil || home.Dir != "../plugins/common/src/generated/common" || home.SourceDir != "../plugins/common/src" || home.Crate != "hozo_common" || home.Project != "../plugins/common" {
		t.Fatalf("HomeOf: %+v, %v", home, err)
	}
	if got, err := NewTypes(app, own).Ref("common.Money"); err != nil || got != "hozo_common::generated::common::Money" {
		t.Errorf("Ref = %q, %v", got, err)
	}
	// with は、持ち主の名前空間 common の単位の設定を confs に替えた View
	with := func(confs ...ir.NamespaceConfig) *ir.View {
		v := *app
		v.Program.VocabularyOwners = []ir.VocabularyOwner{{Plugin: "common", Dir: "../plugins/common", Namespaces: ir.NamespaceConfigs{"common": confs}}}
		return &v
	}
	other := config("../plugins/common/go/common", nil)
	other.Base = "go"
	rust := config("../plugins/common/src/generated/common", ir.Options{"crate": "hozo_common"})
	rust.Index = 2
	// 置き場は、読む側の単位と同じ基底の、最初の単位
	if home, err := HomeOf(with(other, rust), "common"); err != nil || int(home.Config.Index) != 2 {
		t.Errorf("別の基底の単位の後の rust の単位: %+v, %v", home, err)
	}
	if _, err := HomeOf(with(other), "common"); !errors.Is(err, ErrNoHome) {
		t.Errorf("基底が rust の単位のない持ち主: %v（ErrNoHome のはず）", err)
	}
	// 別のクレートなのに、crate がない: メッセージは、語彙の持ち主のプロジェクトを示す
	bare, err := HomeOf(with(config("../plugins/common/src/generated/common", nil)), "common")
	if err != nil {
		t.Fatal(err)
	}
	if _, err := bare.PathFrom(own); len(Errors(err)) != 1 || Errors(err)[0].Code != "RUST_REQ20" || !strings.Contains(err.Error(), "語彙 common の持ち主のプロジェクト ../plugins/common") {
		t.Errorf("crate のない、語彙の持ち主の、別のクレートの型: %v", err)
	}
}
