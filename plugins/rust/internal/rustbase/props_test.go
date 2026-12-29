package rustbase

import (
	"github.com/mew-ton/hozo/plugins/rust/rustlang"

	"os"
	"path"
	"regexp"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
)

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
