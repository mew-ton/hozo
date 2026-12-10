package rustbase

import (
	"github.com/mew-ton/hozo/plugins/rust/rustlang"

	"encoding/json"
	"os"
	"path"
	"path/filepath"
	"reflect"
	"regexp"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/rust/rusttest"
)

// このファイルは、要求ごとの、入力のゴールデンでは言えない確かめ（requirements_test.go が呼ぶ）。

// emitOne は、View 一つの出力と診断。
func emitOne(t *testing.T, view *ir.View) (map[string]string, []plugin.Diagnostic) {
	t.Helper()
	return emitViews(t, []*ir.View{view})
}

// withConfig は、view の写しで、設定を change で変えたもの（もとの View は、変えない）。
func withConfig(view *ir.View, change func(c *ir.NamespaceConfig)) *ir.View {
	v := *view
	options := ir.TranspilerOptions{}
	for name, table := range view.Config.Options {
		copied := map[string]any{}
		for k, val := range table {
			copied[k] = val
		}
		options[name] = copied
	}
	v.Config.Options = options
	languageOptions := ir.TranspilerOptions{}
	for name, table := range view.Config.LanguageOptions {
		languageOptions[name] = table
	}
	v.Config.LanguageOptions = languageOptions
	v.Config.Transpilers = append([]string(nil), view.Config.Transpilers...)
	change(&v.Config)
	return &v
}

// wantCodes は、診断 diags が、どれもコード code で、一つ以上あること。
func wantCodes(t *testing.T, what string, files map[string]string, diags []plugin.Diagnostic, code string) {
	t.Helper()
	if len(diags) == 0 {
		t.Errorf("%s: 診断がない（%s のはず）", what, code)
	}
	if len(files) != 0 {
		t.Errorf("%s: 断ったのに、ファイルを返した", what)
	}
	for _, d := range diags {
		if d.Code != code {
			t.Errorf("%s: コード %s の診断（%s のはず）: %s", what, d.Code, code, d.Message)
		}
	}
}

// nameForms は Requirement.RUST_REQ3 の、名前の写し方（語の切り方、型の形、関数の形、定数の形、予約語）。
func nameForms(t *testing.T) {
	for _, c := range []struct{ name, typ, fn, constant string }{
		{"userId", "UserId", "user_id", "USER_ID"},
		{"UserId", "UserId", "user_id", "USER_ID"},
		{"user_id", "UserId", "user_id", "USER_ID"},
		{"HTTPServer", "HttpServer", "http_server", "HTTP_SERVER"},
		{"checkPassword", "CheckPassword", "check_password", "CHECK_PASSWORD"},
		{"v2Api", "V2Api", "v2_api", "V2_API"},
		{"x", "X", "x", "X"},
		{"ID", "Id", "id", "ID"},
		// 数字で始まる識別子: 頭に _ を一つ（頭の _ が、いくつあっても）
		{"_1", "_1", "_1", "_1"},
		{"__1", "_1", "_1", "_1"},
		{"_1st_place", "_1stPlace", "_1st_place", "_1ST_PLACE"},
		{"_2Fast", "_2Fast", "_2_fast", "_2_FAST"},
		// 頭が _ でも、数字で始まらなければ、付けない
		{"_user", "User", "user", "USER"},
	} {
		if got := rustlang.TypeForm(c.name); got != c.typ {
			t.Errorf("rustlang.TypeForm(%q) = %q, want %q", c.name, got, c.typ)
		}
		if got := rustlang.FuncForm(c.name); got != c.fn {
			t.Errorf("rustlang.FuncForm(%q) = %q, want %q", c.name, got, c.fn)
		}
		if got := rustlang.ConstForm(c.name); got != c.constant {
			t.Errorf("rustlang.ConstForm(%q) = %q, want %q", c.name, got, c.constant)
		}
	}
	for name, want := range map[string]string{"type": "type_", "Self": "self_", "match": "match_", "userId": "user_id", "types": "types", "gen": "gen_", "try": "try_"} {
		if got := rustlang.Ident(name); got != want {
			t.Errorf("rustlang.Ident(%q) = %q, want %q", name, got, want)
		}
	}
	for fqn, want := range map[string]string{"server.OrderPage.Ready": "OrderPageReady", "server.user": "User", "server.HTTPCode": "HttpCode", "server._1": "_1", "server._1._2": "_12", "server.Page._1": "Page1"} {
		if got := rustlang.TypeName(fqn, "server"); got != want {
			t.Errorf("rustlang.TypeName(%q) = %q, want %q", fqn, got, want)
		}
	}
	if got := rustlang.EffectConst("store.createSession"); got != "EFFECT_CREATE_SESSION" {
		t.Errorf("effectConst = %q", got)
	}
	if got := rustlang.StateUnitName("store.users"); got != "UsersState" {
		t.Errorf("unitTypeName = %q", got)
	}
	// 前に字が付く識別子は、数字で始まらないので、_ を足さない。後ろに字が付く識別子は、全体の頭に
	for got, want := range map[string]string{rustlang.EffectConst("store._1"): "EFFECT_1", rustlang.ClassifyFunc("store._1"): "classify_1", rustlang.StateUnitName("store._1"): "_1State"} {
		if got != want {
			t.Errorf("数字で始まる名前から作った識別子 = %q, want %q", got, want)
		}
	}
	if got, want := rustlang.RustString("a\"b\\c\n\t\x01é"), `"a\"b\\c\n\t\u{1}é"`; got != want {
		t.Errorf("rustString = %s, want %s", got, want)
	}
}

var fnLine = regexp.MustCompile(`^\s*(pub |pub\(crate\) )?fn (\w+)\((.*)\)( -> (.*?))?( \{|;)$`)

// everyMethodReturnsResult は Requirement.RUST_REQ6: 状態の単位、Ops、Impl の、op の形のメソッドは、どれも、`&self` を取り、引数を
// 参照で受け、`Result<T, hozo_runtime::Error>` を返す（Impl::new は、op の形でない）。
func everyMethodReturnsResult(t *testing.T) {
	files := emitFixture(t, "states")
	seen := 0
	for _, p := range sortedPaths(files) {
		if base := path.Base(p); base != fileOps && base != fileStates && base != fileWiring {
			continue
		}
		for i, line := range strings.Split(files[p], "\n") {
			if !strings.Contains(line, "fn ") || strings.HasPrefix(strings.TrimSpace(line), "//") {
				continue
			}
			m := fnLine.FindStringSubmatch(line)
			if m == nil {
				if strings.TrimSpace(line) == "pub fn new(" {
					continue
				}
				t.Errorf("%s の %d 行目の fn を読めない: %s", p, i+1, line)
				continue
			}
			if m[2] == "new" {
				continue
			}
			seen++
			params := strings.Split(m[3], ", ")
			if params[0] != "&self" && params[0] != "self" {
				t.Errorf("%s の %d 行目: 一つ目の引数が &self でない: %s", p, i+1, line)
			}
			for _, param := range params[1:] {
				if _, typ, ok := strings.Cut(param, ": "); ok && !strings.HasPrefix(typ, "&") {
					t.Errorf("%s の %d 行目: 引数 %s を、参照で受けていない", p, i+1, param)
				}
			}
			if !strings.HasPrefix(m[5], "Result<") || !strings.HasSuffix(m[5], ", hozo_runtime::Error>") {
				t.Errorf("%s の %d 行目: 戻り値が Result<T, hozo_runtime::Error> でない: %s", p, i+1, line)
			}
		}
	}
	if seen == 0 {
		t.Fatal("op の形のメソッドが、一つもない")
	}
}

// incompleteUnitDoesNotCompile は Requirement.RUST_REQ7: 状態の単位のメソッドが、一つでも足りない実装は、コンパイルできない
// （仕様と実装の形の食い違いは、コンパイルエラー）。入力 states の振る舞いのテストから、メソッド一つ（remove_line）を消して、確かめる。
func incompleteUnitDoesNotCompile(t *testing.T) {
	files := emitFixture(t, "states")
	test, err := os.ReadFile("testdata/states/behavior.rs")
	if err != nil {
		t.Fatal(err)
	}
	lines := strings.Split(string(test), "\n")
	var kept []string
	dropped := false
	for i := 0; i < len(lines); i++ {
		if strings.HasPrefix(strings.TrimSpace(lines[i]), "fn remove_line(") {
			for ; strings.TrimRight(lines[i], " ") != "    }"; i++ {
			}
			dropped = true
			continue
		}
		kept = append(kept, lines[i])
	}
	if !dropped {
		t.Fatal("testdata/states/behavior.rs に、fn remove_line がない")
	}
	out, err := compileCrate(t, ".", files, map[string]string{"tests/behavior.rs": strings.Join(kept, "\n")}, "check", "--locked", "--tests")
	if err == nil {
		t.Fatal("メソッドの足りない状態の単位の実装が、コンパイルできた")
	}
	if !strings.Contains(out, "E0046") || !strings.Contains(out, "remove_line") {
		t.Errorf("コンパイルエラーが、足りないメソッド remove_line を言わない:\n%s", out)
	}
}

// piggybackModules は Requirement.RUST_REQ2 の「相乗りのファイル」「mod.rs」: 単位の transpilers のうち、rust 自身を除いたものごとに、
// mod.rs が、相乗りのモジュール（名前は、トランスパイラの名前の `-` を `_` にしたもの）を、辞書順に宣言する。ほかの基底のファイルは、変わらない。
func piggybackModules(t *testing.T) {
	view := loadViews(t, "states")[0]
	plain, diags := emitOne(t, view)
	if len(diags) > 0 {
		t.Fatalf("診断 %+v", diags)
	}
	files, diags := emitOne(t, withConfig(view, func(c *ir.NamespaceConfig) { c.Transpilers = []string{"rust-valid", "rust", "rust-http"} }))
	if len(diags) > 0 {
		t.Fatalf("診断 %+v", diags)
	}
	mod := path.Join(view.Config.Dir, fileMod)
	want := plain[mod] + "\n#[rustfmt::skip]\npub mod rust_http;\n#[rustfmt::skip]\npub mod rust_valid;\n"
	if files[mod] != want {
		t.Errorf("mod.rs が、相乗りのモジュールの段を、最後に持たない:\n%s", firstDiff(want, files[mod]))
	}
	for p, content := range plain {
		if p != mod && files[p] != content {
			t.Errorf("%s が、相乗りのトランスパイラを並べたら、変わった", p)
		}
	}
}

// piggybackNamedLikeBaseFile は Requirement.RUST_REQ18 の最後の段: 相乗りのモジュールの名前が、基底のファイルの名前か、クレートの名前と
// 同じになる単位は、断る。
func piggybackNamedLikeBaseFile(t *testing.T) {
	view := loadViews(t, "states")[0]
	for _, name := range []string{"types", "ops", "states", "classify", "wiring", "serde", "serde-json", "hozo-runtime", "std"} {
		files, diags := emitOne(t, withConfig(view, func(c *ir.NamespaceConfig) { c.Transpilers = []string{"rust", name} }))
		wantCodes(t, "トランスパイラ "+name, files, diags, codeOverlap)
	}
}

// badSourceDir は Requirement.RUST_REQ20 の箇条「オプション `source_dir` が、文字列でない…」: オプション source_dir が、文字列でない、空、絶対パス、`..` を含む。
func badSourceDir(t *testing.T) {
	view := loadViews(t, "states")[0]
	for name, value := range map[string]any{"文字列でない": 1.0, "空": "", "絶対パス": "/src", "ドライブの付いたパス": `C:\src`, ".. で始まる": "../src", ".. を含む": "src/../app"} {
		files, diags := emitOne(t, withConfig(view, func(c *ir.NamespaceConfig) {
			c.Options[TranspilerName] = map[string]any{rustlang.OptionSourceDir: value}
		}))
		wantCodes(t, name, files, diags, codeSourceDir)
		for _, d := range diags {
			if d.At != nil {
				t.Errorf("%s: 位置 %s がある（位置なしのはず）", name, *d.At)
			}
		}
	}
}

// badCrate は Requirement.RUST_REQ20 の箇条「オプション `crate` が、文字列でない…」のうち、入力 rust20 が持たない形: オプション crate が、文字列でない、空。
func badCrate(t *testing.T) {
	view := loadViews(t, "states")[0]
	for name, value := range map[string]any{"文字列でない": 1.0, "空": ""} {
		files, diags := emitOne(t, withConfig(view, func(c *ir.NamespaceConfig) {
			c.Options[TranspilerName] = map[string]any{rustlang.OptionCrate: value}
		}))
		wantCodes(t, name, files, diags, codeSourceDir)
	}
}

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

// TestOwnFillsNotCounted は、Requirement.RUST_REQ4 の「確かめる口」: rust 自身のマニフェストの language_options が fills に "validate" を
// 書いていても、埋める相乗りに数えない（入力 validate の、埋める相乗りがない単位と、同じ出力）。
func TestOwnFillsNotCounted(t *testing.T) {
	view := loadViews(t, "validate")[0]
	want, wantDiags, err := Emit(request(view))
	if err != nil || len(wantDiags) != 0 {
		t.Fatalf("診断=%+v err=%v", wantDiags, err)
	}
	v := withConfig(view, func(c *ir.NamespaceConfig) {
		c.LanguageOptions["rust"] = ir.Options{"fills": []any{"validate"}}
	})
	got, diags, err := Emit(request(v))
	if err != nil || len(diags) != 0 || !reflect.DeepEqual(got, want) {
		t.Errorf("rust 自身の fills で、出力が変わった（診断=%+v err=%v）", diags, err)
	}
}

// TestBadLanguageOptions は、Requirement.RUST_REQ4 の「確かめる口」: 単位のトランスパイラのマニフェストの language_options が、鍵 fills
// （文字列の配列で、要素は "validate" だけ）のほかを持てば、診断にせず、誤りを返す（Handler は、それを返し、プラグインは異常終了する）。
func TestBadLanguageOptions(t *testing.T) {
	view := loadViews(t, "validate")[0]
	for _, c := range []struct {
		name string
		opts ir.Options
		want string
	}{
		{"知らない鍵", ir.Options{"fills": []any{"validate"}, "level": int64(2)}, "知らない鍵 level"},
		{"配列でない", ir.Options{"fills": "validate"}, "文字列の配列でない"},
		{"知らない口", ir.Options{"fills": []any{"validate", "audit"}}, `"audit"`},
		{"文字列でない要素", ir.Options{"fills": []any{int64(1)}}, "要素 1"},
	} {
		t.Run(c.name, func(t *testing.T) {
			v := *view
			v.Config.LanguageOptions = ir.TranspilerOptions{"rust-check": c.opts}
			files, diags, err := Emit(request(&v))
			if err == nil || !strings.Contains(err.Error(), c.want) || len(files) != 0 || len(diags) != 0 {
				t.Errorf("files=%d 診断=%+v err=%v, want 誤り（%s）", len(files), diags, err, c.want)
			}
			res, herr := Handler{}.Emit(request(&v))
			if herr == nil || res != nil {
				t.Errorf("Handler: res=%+v err=%v, want 誤り", res, herr)
			}
		})
	}
}

// TestHandler は、プラグインの入口（Handler）: 要求の View から出力し、診断は応答の errors で返す
// （plugins/language/docs/plugin-protocol.md「emit」）。ほかの名前のトランスパイラは、持たない。
func TestHandler(t *testing.T) {
	view := loadViews(t, "states")[0]
	resp, err := Handler{}.Emit(request(view))
	if err != nil {
		t.Fatal(err)
	}
	want, _ := emitOne(t, view)
	if len(resp.Files) != len(want) || len(resp.Errors) != 0 || len(resp.Warnings) != 0 {
		t.Fatalf("files=%d errors=%v warnings=%v", len(resp.Files), resp.Errors, resp.Warnings)
	}
	for _, f := range resp.Files {
		if want[f.Path] != f.Content {
			t.Errorf("%s が、Emit の出力と違う", f.Path)
		}
	}
	resp, err = Handler{}.Emit(request(loadViews(t, "rust19")[0]))
	if err != nil || len(resp.Files) != 0 || len(resp.Errors) == 0 {
		t.Errorf("断る仕様: files=%d errors=%v err=%v", len(resp.Files), resp.Errors, err)
	}
	other := request(view)
	other.Transpiler = "go"
	if _, err := (Handler{}).Emit(other); err == nil {
		t.Error("ほかの名前のトランスパイラの要求を、受けた")
	}
}

// realCoverage は Requirement.RUST_REQ12 の「カバレッジを読む」を、道具が実際に出した LCOV で確かめる（決定 REPO_ADR164）: 入力 testkit の
// 出力のクレートで、葉のケースをすべて走らせる振る舞いのテスト一つを、cargo llvm-cov --lcov で測り、その LCOV を読むと、葉のケースが
// すべて走ったと分かる。cargo-llvm-cov がなければ、落ちる（飛ばさない）。
func realCoverage(t *testing.T) {
	files := emitFixture(t, "testkit")
	test, err := os.ReadFile(filepath.Join("testdata", "testkit", "behavior.rs"))
	if err != nil {
		t.Fatal(err)
	}
	extra := map[string]string{"tests/behavior.rs": string(test)}
	for p, content := range readTree(t, filepath.Join("testdata", "testkit", "piggyback")) {
		extra[p] = content
	}
	p := rusttest.Project{Crates: []rusttest.Crate{{SourceDir: "src"}}, Files: files, Extra: extra}
	root := rusttest.Write(t, p)
	lcovPath := filepath.Join(root, "lcov.info")
	if out, err := rusttest.Check(t, root, p, "llvm-cov", "--locked", "--lcov", "--output-path", lcovPath,
		"--test", "behavior", "--", "--exact", "run_leaves_passes_for_leaves_that_keep_their_cases"); err != nil {
		t.Fatalf("cargo llvm-cov が通らない: %v\n%s", err, out)
	}
	lcov, err := os.ReadFile(lcovPath)
	if err != nil {
		t.Fatal(err)
	}
	leaves := "src/app/testkit/leaves.rs"
	resp, err := Handler{}.Coverage(&plugin.CoverageRequest{Coverage: plugin.File{Path: lcovPath, Content: string(lcov)}, Files: []string{leaves}})
	if err != nil {
		t.Fatal(err)
	}
	if !resp.Recognized {
		t.Fatal("cargo llvm-cov が出した LCOV が、読める形と言われない")
	}
	hit := map[int64]bool{}
	for _, f := range resp.Files {
		for _, r := range f.Lines {
			for n := r.Start; n <= r.End; n++ {
				hit[n] = true
			}
		}
	}
	var m plugin.TestMap
	if err := json.Unmarshal([]byte(files["src/app/testkit/hozo-tests.rust.json"]), &m); err != nil {
		t.Fatal(err)
	}
	var ran []string
	for _, test := range m.Tests {
		if test.File != leaves {
			continue
		}
		for n := test.Lines.Start; n <= test.Lines.End; n++ {
			if hit[n] {
				ran = append(ran, test.Name)
				break
			}
		}
	}
	want := []string{"app.checkPassword/OK", "app.checkPassword/InvalidCredentials", "app.checkPassword/AppBusy", "app.checkPassword/TBusy",
		"app.price/OK", "app.pick/OK", "app.find/OK", "app.fetch/OK", "app.fetch/Down", "app.ping/OK", "app.ping/Cut"}
	if !reflect.DeepEqual(ran, want) {
		t.Errorf("走ったケースが違う:\n got %v\nwant %v", ran, want)
	}
}
