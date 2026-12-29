package rustbase

import (
	"github.com/mew-ton/hozo/plugins/rust/rustlang"

	"encoding/json"
	"os"
	"path"
	"reflect"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
)

// otherCrate は Requirement.RUST_REQ20 の、型の置き場の単位の箇条（「型を使う別の名前空間 M の、型の置き場の単位…」
// 「型の置き場の単位が、U と違う `source_dir` なのに…」「型の置き場の単位が、U と同じ `source_dir` なのに…」）と、
// 「U の `mod.rs` が宣言するモジュール…」の箇条: 型を使う別の名前空間 M の、型の置き場の単位の source_dir が、U と違う（別の
// クレート）とき、置き場の単位の crate がなければ、断る。crate が、クレートの区切りと食い違えば、断る。U の mod.rs が、その crate の
// 名前のモジュールを宣言すれば、断る。入力 types の、名前空間 app の View の、設定だけを変える。断らない形の出力の持ち主は、入力 crates。
func otherCrate(t *testing.T) {
	var view *ir.View
	for _, v := range loadViews(t, "types") {
		if v.Viewer == "app" {
			view = v
		}
	}
	if view == nil {
		t.Fatal("入力 types に、名前空間 app の View がない")
	}
	// withHome は、view の、名前空間 type の置き場の単位のオプションを home にし（source_dir があれば、出力先を、その下に移す）、自分の
	// 単位のオプションを own にし、単位の transpilers に transpilers を足したもの
	withHome := func(home, own map[string]any, transpilers ...string) *ir.View {
		v := *withConfig(view, func(c *ir.NamespaceConfig) {
			c.Options = ir.TranspilerOptions{TranspilerName: own}
			c.Transpilers = append(c.Transpilers, transpilers...)
		})
		v.Namespaces = map[string][]ir.NamespaceConfig{}
		for ns, list := range view.Namespaces {
			for _, c := range list {
				if ns == "type" {
					c.Options = ir.TranspilerOptions{TranspilerName: home}
					if dir, set := home[rustlang.OptionSourceDir].(string); set {
						c.Out, c.Dir = dir+"/generated/type_", dir+"/generated/type_"
					}
				}
				v.Namespaces[ns] = append(v.Namespaces[ns], c)
			}
		}
		return &v
	}
	src, other := rustlang.OptionSourceDir, "other/src"
	for name, v := range map[string]*ir.View{
		"置き場の単位に crate がない":                   withHome(map[string]any{src: other}, map[string]any{}),
		"違う source_dir に、同じ crate":            withHome(map[string]any{src: other, rustlang.OptionCrate: "app"}, map[string]any{rustlang.OptionCrate: "app"}),
		"同じ source_dir に、違う crate":            withHome(map[string]any{rustlang.OptionCrate: "common"}, map[string]any{rustlang.OptionCrate: "app"}),
		"mod.rs が、crate と同じ名前の相乗りのモジュールを宣言する": withHome(map[string]any{src: other, rustlang.OptionCrate: "rust_common"}, map[string]any{}, "rust-common"),
	} {
		files, diags := emitOne(t, v)
		wantCodes(t, name, files, diags, codeSourceDir)
	}
	// 断らない形: 置き場の単位が crate を書けば、そのクレートの名前で始まるパス
	files, diags := emitOne(t, withHome(map[string]any{src: other, rustlang.OptionCrate: "hozo_common"}, map[string]any{rustlang.OptionCrate: "app"}))
	if len(diags) > 0 {
		t.Fatalf("診断 %+v", diags)
	}
	types := files[path.Join(view.Config.Dir, "types.rs")]
	if !strings.Contains(types, "hozo_common::generated::type_::") || strings.Contains(types, "crate::generated::type_::") {
		t.Errorf("types.rs が、名前空間 type の型を、hozo_common:: で始まるパスで指さない:\n%s", types)
	}
}

// seamsFollowTheUnit は Requirement.RUST_REQ10: 継ぎ目を持つのは、単位の継ぎ目（View.config.seams）にあるデコレータが付いた、単位の
// 対象の op だけ。op に付いたデコレータを、単位の継ぎ目に足すと、ops.rs と wiring.rs だけが変わり（Seams と、外側と、中身の名前）、
// op に付いていないデコレータの継ぎ目は、何も変えない。
func seamsFollowTheUnit(t *testing.T) {
	view := loadViews(t, "states")[0]
	plain, diags := emitOne(t, view)
	if len(diags) > 0 {
		t.Fatalf("診断 %+v", diags)
	}
	files, diags := emitOne(t, withConfig(view, func(c *ir.NamespaceConfig) { c.Seams = ir.Seams{"app.note": "rust-note"} }))
	if len(diags) > 0 {
		t.Fatalf("診断 %+v", diags)
	}
	ops, wiring := path.Join(view.Config.Dir, fileOps), path.Join(view.Config.Dir, fileWiring)
	for _, want := range []string{"pub trait Seams {", "    fn find_app_note(&self, item: &String, body: &dyn Fn(&String) -> ", "seams: std::rc::Rc<dyn Seams>,", "self.seams.find_app_note(item, &|item| self.find_body(item))"} {
		if !strings.Contains(files[ops], want) {
			t.Errorf("ops.rs が %q を持たない", want)
		}
	}
	if !strings.Contains(files[wiring], "    pub(super) fn find_body(&self, item: &String) -> ") || strings.Contains(files[wiring], " fn find(") {
		t.Errorf("wiring.rs が、継ぎ目を持つ配線 find を、中身のメソッド find_body として持たない")
	}
	for p, content := range plain {
		// テストのモジュールは、継ぎ目のテストの口と、継ぎ目のにせもの（Requirement.RUST_REQ12、Requirement.RUST_REQ13）を持つので、変わる
		if p != ops && p != wiring && !strings.HasPrefix(p, path.Join(view.Config.Dir, rustlang.TestModule)+"/") && files[p] != content {
			t.Errorf("%s が、単位の継ぎ目で、変わった", p)
		}
	}
	if !strings.Contains(files[path.Join(view.Config.Dir, rustlang.TestModule, fileTestFakes)], "pub struct SeamsFake {") {
		t.Errorf("テストのモジュールが、継ぎ目のにせもの SeamsFake を持たない")
	}
	files, diags = emitOne(t, withConfig(view, func(c *ir.NamespaceConfig) { c.Seams = ir.Seams{"other.unused": "rust-note"} }))
	if len(diags) > 0 || !reflect.DeepEqual(files, plain) {
		t.Errorf("op に付いていないデコレータの継ぎ目で、出力が変わった（診断 %+v）", diags)
	}
}

// bodyDecoratorIsRejected は Requirement.RUST_REQ11: 本体のあるデコレータを、単位の対象の op に付けた仕様は、RUST_REQ22 が断る
// （位置は、その op）。
func bodyDecoratorIsRejected(t *testing.T) {
	_, diags := emitViews(t, loadViews(t, "rust22"))
	for _, d := range diags {
		if d.Code == codeNoForm && ir.Val(d.At) == "a.guarded" && strings.Contains(d.Message, "本体のあるデコレータ @a.wrapped") {
			return
		}
	}
	t.Errorf("本体のあるデコレータを付けた op a.guarded を、RUST_REQ22 で断っていない: %+v", diags)
}

// bindIsRejected は Requirement.RUST_REQ22 の、bind の宣言（位置は、埋める状態）。
func bindIsRejected(t *testing.T) {
	files, diags := emitViews(t, loadViews(t, "bind"))
	wantCodes(t, "bind", files, diags, codeNoForm)
	for _, d := range diags {
		if ir.Val(d.At) != "web.token" || !strings.Contains(d.Message, "bind token to web.*") {
			t.Errorf("診断が、状態 web.token を位置にした、bind の診断でない: %+v", d)
		}
	}
}

// missingCaseDoesNotCompile は Requirement.RUST_REQ12: ケースの漏れは、コンパイルエラー。入力 testkit の振る舞いのテストから、葉
// app.checkPassword の結果 t.Busy のケースのメソッド t_busy を除くと、cargo が、足りないメソッド（E0046）で止まる。
func missingCaseDoesNotCompile(t *testing.T) {
	files := emitFixture(t, "testkit")
	test, err := os.ReadFile("testdata/testkit/behavior.rs")
	if err != nil {
		t.Fatal(err)
	}
	lines := strings.Split(string(test), "\n")
	var kept []string
	dropped := false
	for i := 0; i < len(lines); i++ {
		if strings.HasPrefix(strings.TrimSpace(lines[i]), "fn t_busy(") {
			for ; strings.TrimRight(lines[i], " ") != "    }"; i++ {
			}
			dropped = true
			continue
		}
		kept = append(kept, lines[i])
	}
	if !dropped {
		t.Fatal("testdata/testkit/behavior.rs に、fn t_busy がない")
	}
	extra := map[string]string{"tests/behavior.rs": strings.Join(kept, "\n")}
	for p, content := range readTree(t, "testdata/testkit/piggyback") {
		extra[p] = content
	}
	out, err := compileCrate(t, "src", files, extra, "check", "--locked", "--tests")
	if err == nil {
		t.Fatal("ケースのメソッドの足りない CheckPasswordCases の実装が、コンパイルできた")
	}
	if !strings.Contains(out, "E0046") || !strings.Contains(out, "t_busy") {
		t.Errorf("コンパイルエラーが、足りないメソッド t_busy を言わない:\n%s", out)
	}
}

// noTestkitWithoutTests は Requirement.RUST_REQ12 の「テストのモジュール」: 口も、にせものも持たない出力（op も、述語で決まる分類も
// ない名前空間）は、テストのモジュールを作らず、mod.rs に、その段がない。
func noTestkitWithoutTests(t *testing.T) {
	for p, content := range emitFixture(t, "testkit") {
		if strings.HasPrefix(p, "src/t/") && (strings.Contains(p, "/testkit/") || strings.Contains(content, "pub mod testkit;")) {
			t.Errorf("名前空間 t の出力が、テストのモジュールを持つ: %s", p)
		}
	}
}

// coverage は Requirement.RUST_REQ12 の「カバレッジを読む」: 入力 testkit の出力を測った、LCOV の形のカバレッジ（testdata/testkit/lcov.info。
// cargo llvm-cov --lcov の書く形を、手で書いたもの）を読み、テストの対応表と突き合わせると、走ったケースが分かる。
func coverage(t *testing.T) {
	files := emitFixture(t, "testkit")
	lcov, err := os.ReadFile("testdata/testkit/lcov.info")
	if err != nil {
		t.Fatal(err)
	}
	leaves := "src/app/testkit/leaves.rs"
	resp, err := Handler{}.Coverage(&plugin.CoverageRequest{
		Coverage: plugin.File{Path: "/home/dev/shop/lcov.info", Content: string(lcov)},
		Files:    []string{leaves, "src/app/ops.rs", "src/app/testkit/seams.rs"},
	})
	if err != nil {
		t.Fatal(err)
	}
	if !resp.Recognized {
		t.Fatal("LCOV が、読める形と言われない")
	}
	// 測られたのは、記録のある二つだけ（seams.rs は、記録がない）。leaves.rs の二つの記録は、合わせる。src/other/… は、当たらない
	hit := map[string][]int64{}
	for _, f := range resp.Files {
		for _, r := range f.Lines {
			if r.Start != r.End {
				t.Errorf("%s の範囲 %d-%d が、一行でない", f.Path, r.Start, r.End)
			}
			hit[f.Path] = append(hit[f.Path], r.Start)
		}
	}
	want := map[string][]int64{leaves: {107, 108, 109, 110, 111, 112, 115, 120, 121}, "src/app/ops.rs": {150, 151}}
	if !reflect.DeepEqual(hit, want) {
		t.Fatalf("実行された行が違う:\n got %v\nwant %v", hit, want)
	}
	// テストの対応表の、ケースの本体の行が、一つでも実行されていれば、そのケースは走った
	var m plugin.TestMap
	if err := json.Unmarshal([]byte(files["src/app/testkit/hozo-tests.rust.json"]), &m); err != nil {
		t.Fatal(err)
	}
	var ran []string
	for _, test := range m.Tests {
		for _, n := range hit[test.File] {
			if test.Lines.Start <= n && n <= test.Lines.End {
				ran = append(ran, test.Name)
				break
			}
		}
	}
	if want := []string{"app.checkPassword/OK", "app.checkPassword/InvalidCredentials"}; !reflect.DeepEqual(ran, want) {
		t.Errorf("走ったケースが違う: %v（%v のはず）", ran, want)
	}

	// 読めない形: 空行を除いた最初の行が TN: でも SF: でもない（go test -coverprofile の形）
	resp, err = Handler{}.Coverage(&plugin.CoverageRequest{Coverage: plugin.File{Path: "c.out", Content: "\nmode: set\nx.go:1.1,2.2 1 1\n"}, Files: []string{leaves}})
	if err != nil || resp.Recognized {
		t.Errorf("go の形のカバレッジを、読める形と言った: %+v, %v", resp, err)
	}
	// 形の誤りは、行の番号を言う
	for content, line := range map[string]string{"SF:a.rs\nDA:x,1\n": "2 行目", "TN:\nDA:1,1\n": "2 行目", "SF:a.rs\nnot lcov\n": "2 行目"} {
		if _, err := (Handler{}).Coverage(&plugin.CoverageRequest{Coverage: plugin.File{Path: "lcov.info", Content: content}}); err == nil || !strings.Contains(err.Error(), line) {
			t.Errorf("%q: 誤りが、%s を言わない: %v", content, line, err)
		}
	}
}

// sameNamespaceOtherDir は Requirement.RUST_REQ15 の最後の行: 同じ名前空間を、別の出力先に出しても、基底のファイルは、バイト単位で同じ
// （基底のファイルは、自分の出力のパスを、書かない）。
func sameNamespaceOtherDir(t *testing.T) {
	view := loadViews(t, "states")[0]
	first, diags := emitOne(t, view)
	if len(diags) > 0 {
		t.Fatalf("診断 %+v", diags)
	}
	second, diags := emitOne(t, withConfig(view, func(c *ir.NamespaceConfig) { c.Out, c.Dir = "elsewhere/out", "elsewhere/out" }))
	if len(diags) > 0 {
		t.Fatalf("診断 %+v", diags)
	}
	if len(first) != len(second) {
		t.Fatalf("ファイルの数が違う: %d と %d", len(first), len(second))
	}
	for p, content := range first {
		moved := "elsewhere/out" + strings.TrimPrefix(p, view.Config.Dir)
		got := second[moved]
		if strings.HasPrefix(p, path.Join(view.Config.Dir, rustlang.TestModule)+"/") {
			// テストのモジュールのファイルは、N の名前を、完全なパスで書き、対応表は、自分のパスを書く: それだけが違う
			got = strings.ReplaceAll(got, "crate::elsewhere::out::", "crate::"+strings.ReplaceAll(view.Config.Dir, "/", "::")+"::")
			got = strings.ReplaceAll(got, `"file": "elsewhere/out/`, `"file": "`+view.Config.Dir+"/")
		}
		if got != content {
			t.Errorf("%s が、別の out の出力 %s と違う:\n%s", p, moved, firstDiff(content, got))
		}
	}
}

// readsNothing は Requirement.RUST_REQ15 の箇条「同じ `View` から、同じバイト列を返す…」: 作業ディレクトリと環境に依らない。
func readsNothing(t *testing.T) {
	views := loadViews(t, "types")
	want, diags := emitViews(t, views)
	if len(diags) != 0 {
		t.Fatalf("診断: %+v", diags)
	}
	t.Chdir(t.TempDir())
	for _, kv := range os.Environ() {
		name, _, _ := strings.Cut(kv, "=")
		t.Setenv(name, "")
		os.Unsetenv(name)
	}
	got, diags := emitViews(t, views)
	if len(diags) != 0 || !reflect.DeepEqual(got, want) {
		t.Errorf("作業ディレクトリと環境を変えたら、出力が変わった（診断 %+v）", diags)
	}
}

// TestInternal は RUST-INTERNAL: View が欠けている（viewer の名前空間が Program にない）。
func TestInternal(t *testing.T) {
	view := loadViews(t, "states")[0]
	v := *view
	v.Viewer = "nowhere"
	files, diags, err := Emit(request(&v))
	if err != nil || len(files) != 0 || len(diags) != 1 || diags[0].Code != codeInternal {
		t.Errorf("files=%d 診断=%+v err=%v, want RUST-INTERNAL が一つ", len(files), diags, err)
	}
}
