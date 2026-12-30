package gohttp

import (
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// goldenFixtures は、出力をゴールデンと比べる入力（testdata/<名前>/）と、それが確かめる plugins/go-http-server/spec/go-http-server.hozo の見出し。
// behavior は、生成したコードを動かすテスト testdata/<名前>/behavior_test.go を持つもの。
var goldenFixtures = []struct {
	name     string
	covers   string
	behavior bool
}{
	{name: "routes", covers: "「出力」のハンドラの中の 1〜5、「入力の読み方」の二つの表の各行（三つの場所の二つの形、名前を書いた項目と省いた項目、項目がないときの三つの扱い）、「補助」（使うものだけ）、「通信の形」、「制約の検査」", behavior: true},
	{name: "locals", covers: "名前空間のパッケージの名前が、NewHandler とハンドラの中の局所の名前や、標準ライブラリのパッケージの名前と当たるとき（「出力」。plugins/go/spec/go.hozo の Requirement.GO_REQ2 の「パッケージと import パス」の import の名前）"},
	{name: "uniforma", covers: "型に依らない形の確かめ（CONTRIBUTING.md「プラグインの統合テスト」）の一つ目: 核の型、省略可能でないフィールド、引数のない例外、戻り値のある op"},
	{name: "uniformb", covers: "同、二つ目: scalar、省略可能なフィールド、引数を持つ例外（一つと、二つ以上。省略可能な引数）、省略可能な戻り値の op。uniforma と同じテキストになる（TestUniform）"},
	{name: "unions", covers: "「通信の形」の「union」（印を書かない。決め手のキーで、アームを決める。包む型は、その Value）と、「補助」の「union の読み書き」（二つの http.go の補助が、パッケージ runtime の読み書きを使う）", behavior: true},
	{name: "literals", covers: "「補助」の「union の読み書き」の、リテラルの型: リテラルの型のフィールドを持つ model、リテラルの型のアームと、印で見分ける union。合わない値と、決められないアームは 400", behavior: true},
	{name: "limits", covers: "要求 GOHTTP_REQ5（request body の上限）（「go-http-server 自身の要求」）: オプション maxBodyBytes を書いた出力と、書かない出力（既定の 1 MiB）の、NewHandler の http.MaxBytesHandler と、上限を超えた request body の 413", behavior: true},
	{name: "unknown", covers: "plugins/language/spec/language.hozo の Base.JSON の、unknown の行: request body と結果の、どんな JSON の値も、そのまま読み書きする（省略可能、配列、インデックスの model の中でも）"},
	{name: "scalars", covers: "要求 GOHTTP_REQ9（日時の scalar の JSON）（「go-http-server 自身の要求」）: 元が日時の核の型の scalar（一段と二段、date と time）の、request body、結果、例外の値の読み書き", behavior: true},
	{name: "cases", covers: "「インテグレーションテストの口」のうち、routes が使わない場合: 結果の名前が当たるとき、never を返す op、Given・Request・Then と当たる引数の名前、基底が、テストのパッケージを作らない出力"},
}

// goldens は、入力ごとに、出力がゴールデン testdata/<名前>/expected/ とバイト単位で同じこと、go/format を通した形で
// あること、同じ View から同じバイト列を返すこと、依存するトランスパイラ（基底 go と go-valid）の出力と合わせてコンパイルできる
// （一時のモジュールで go vet を通る）ことを確かめる。
func goldens(t *testing.T) {
	for _, fx := range goldenFixtures {
		t.Run(fx.name, func(t *testing.T) {
			t.Parallel()
			views := loadViews(t, fx.name)
			root, files := emitFixture(t, fx.name)
			checkFormatted(t, files)
			compareTree(t, fx.name, files)
			// 決定性: もう一度、別のルート（同じモジュールのパス）で出力しても、同じバイト列
			again, _, _ := emitViews(t, newRoot(t), views)
			if len(again) != len(files) {
				t.Errorf("二度目の出力のファイルの数が違う: %d と %d", len(files), len(again))
			}
			for p, content := range files {
				if again[p] != content {
					t.Errorf("%s が、二度目の出力で変わった", p)
				}
			}
			vet(t, root, views, files)
		})
	}
}

// placement は「出力」と「インテグレーションテストの口」の置き場と、公開の名前: http.go は、N の入口のパッケージに一つ（内部の op を
// 持つ名前空間でも、内側のパッケージではない）と、N のテストのパッケージに一つ。入口のパッケージの公開の名前は HandlerOption、WithInternalError、NewHandler の三つ（publicNames）。
// テストのパッケージの公開の名前は、<Op>HTTPCases、<Op>HTTPCase、HTTPCases、RunHTTP。非公開の名前は、どちらも http で始まる。
func placement(t *testing.T) {
	_, files := emitFixture(t, "routes")
	want := map[string]string{
		"gen/api/http.go":               "package api\n",
		"gen/strict/http.go":            "package strict\n",
		"gen/bare/http.go":              "package bare\n",
		"gen/flow/http.go":              "package flow\n",
		"gen/flow/flowtest/http.go":     "package flowtest\n",
		"gen/api/apitest/http.go":       "package apitest\n",
		"gen/strict/stricttest/http.go": "package stricttest\n",
		"gen/bare/baretest/http.go":     "package baretest\n",
	}
	// テストのパッケージの http.go ごとに、同じディレクトリに、テストの対応表が一つ
	maps := []string{"gen/api/apitest/hozo-tests.go-http-server.json", "gen/strict/stricttest/hozo-tests.go-http-server.json", "gen/bare/baretest/hozo-tests.go-http-server.json",
		"gen/flow/flowtest/hozo-tests.go-http-server.json"}
	for _, p := range maps {
		if files[p] == "" {
			t.Errorf("テストの対応表 %s を出していない", p)
		}
	}
	if len(files) != len(want)+len(maps) {
		t.Errorf("ファイル = %v, want %d 個", sortedPaths(files), len(want)+len(maps))
	}
	for p, pkg := range want {
		if !strings.Contains(files[p], "\n"+pkg) {
			t.Errorf("%s が %q を持たない", p, strings.TrimSpace(pkg))
		}
		inTest := strings.HasSuffix(pkg, "test\n")
		for _, line := range strings.Split(files[p], "\n") {
			var name string
			switch {
			case strings.HasPrefix(line, "func ("):
				continue // メソッド（パッケージに名前を足さない）
			case strings.HasPrefix(line, "func "):
				name = strings.TrimPrefix(line, "func ")
			case strings.HasPrefix(line, "type "):
				name = strings.TrimPrefix(line, "type ")
			case strings.HasPrefix(line, "var "):
				name = strings.TrimPrefix(line, "var ")
			case strings.HasPrefix(line, "const "):
				name = strings.TrimPrefix(line, "const ")
			default:
				continue
			}
			name = name[:strings.IndexAny(name, "([ ")]
			_, public := publicNames[name]
			if inTest {
				public = name == casesName || name == runName || strings.HasSuffix(name, "HTTPCases") || strings.HasSuffix(name, "HTTPCase")
			}
			if !public && !strings.HasPrefix(name, "http") {
				t.Errorf("%s: パッケージに足す名前 %s が、決まった公開の名前でも、http で始まる名前でもない", p, name)
			}
		}
	}
}

// declaredHelpers は、http.go の content がパッケージに宣言する、非公開の名前（http で始まる型、変数、関数）と、httpRequest の
// メソッド（`.` を前に付けて）を、書かれた順に返す。
func declaredHelpers(content string) []string {
	var names []string
	for _, line := range strings.Split(content, "\n") {
		if rest, ok := strings.CutPrefix(line, "func (q *httpRequest) "); ok {
			names = append(names, "."+rest[:strings.Index(rest, "(")])
			continue
		}
		for _, prefix := range []string{"func http", "type http", "var http"} {
			if strings.HasPrefix(line, prefix) {
				rest := line[strings.Index(line, "http"):]
				names = append(names, rest[:strings.IndexAny(rest, "([ ")])
			}
		}
	}
	return names
}

// helpers は「補助」: 使うものだけを、決まった順で出す。どれを出すかは、経路の入力のデコレータと、単位のオプションだけで決まる。
func helpers(t *testing.T) {
	_, files := emitFixture(t, "routes")
	for p, want := range map[string][]string{
		// validate = false: 制約の検査の補助（httpPlace、httpValidate）はない。六つのデコレータを、すべて使う
		"gen/api/http.go": {"httpErrorBody", "httpBadRequest", "httpViolation", "httpOption", "httpRequired", "httpDefault", "httpRequest",
			".header", ".query", ".body", ".headerObj", ".queryObj", ".bodyObj", ".read", ".missing", ".text", ".ok",
			"httpWriteJSON", "httpWriteResult", "httpOptions", "httpNewOptions", "httpInternal", "httpWriteError", "httpThrown"},
		// validate = true。@http.headerObj を使わない。@http.status を持つ例外がないので、httpThrown はない。
		// 全体の形（@http.queryObj）は、項目の形のメソッド（query）で、項目を一つずつ読む
		"gen/strict/http.go": {"httpErrorBody", "httpBadRequest", "httpViolation", "httpPlace", "httpOption", "httpRequired", "httpDefault", "httpRequest",
			".header", ".query", ".body", ".queryObj", ".bodyObj", ".read", ".missing", ".text", ".ok",
			"httpValidate", "httpWriteJSON", "httpWriteResult", "httpOptions", "httpNewOptions", "httpInternal", "httpWriteError"},
		// 入力がなく、@http.status を持つ例外もない: 失敗の本文と、応答を書く補助だけ（validate = true でも、確かめる入力がない）
		"gen/bare/http.go": {"httpErrorBody", "httpWriteJSON", "httpWriteResult", "httpOptions", "httpNewOptions", "httpInternal", "httpWriteError"},
	} {
		got := declaredHelpers(files[p])
		if strings.Join(got, " ") != strings.Join(want, " ") {
			t.Errorf("%s の補助 = %v, want %v", p, got, want)
		}
	}
	if strings.Contains(files["gen/bare/http.go"], "switch {\n\tcase httpThrown") || strings.Contains(files["gen/bare/http.go"], `"errors"`) {
		t.Error("gen/bare/http.go: @http.status を持つ例外がないのに、例外を見分ける switch を書いた")
	}
	// 本文の項目（@http.body）だけを使う出力: ヘッダとクエリの値を読む text はなく、missing と、三つの httpOption はある。
	// 本文の全体（@http.bodyObj）だけなら、項目がないときの扱いは、どれも出さない
	_, files = emitFixture(t, "locals")
	if got := declaredHelpers(files["gen/api/http.go"]); !contains(got, ".missing") || !contains(got, "httpOption") {
		t.Errorf("locals の補助 = %v", got)
	}
	var view *ir.View
	for _, v := range loadViews(t, "locals") {
		if v.Viewer == "api" {
			view = v
		}
	}
	// only は、view の op のうち、keep だけを残した View の出力の補助。
	only := func(keep string) []string {
		v, p := *view, *&view.Program
		p.Namespaces = append([]ir.Namespace(nil), view.Program.Namespaces...)
		for i := range p.Namespaces {
			if p.Namespaces[i].Name != view.Viewer {
				continue
			}
			var decls []ir.Decl
			for _, d := range p.Namespaces[i].Decls {
				if op, ok := ir.As[ir.Op](d); !ok || op.Name == keep {
					decls = append(decls, d)
				}
			}
			p.Namespaces[i].Decls = decls
		}
		v.Program = p
		files, diags, _ := emitViews(t, newRoot(t), []*ir.View{&v})
		if len(diags) > 0 {
			t.Fatalf("%s だけの出力に、診断 %+v", keep, diags)
		}
		return declaredHelpers(files["gen/api/http.go"])
	}
	for keep, want := range map[string][]string{
		"api.viaIn": {"httpErrorBody", "httpBadRequest", "httpViolation", "httpPlace", "httpOption", "httpRequired", "httpDefault", "httpRequest",
			".body", ".read", ".missing", ".ok", "httpValidate", "httpWriteJSON", "httpWriteResult", "httpOptions", "httpNewOptions", "httpInternal", "httpWriteError", "httpThrown"},
		"api.viaReflect": {"httpErrorBody", "httpBadRequest", "httpViolation", "httpPlace", "httpRequest",
			".bodyObj", ".read", ".ok", "httpValidate", "httpWriteJSON", "httpWriteResult", "httpOptions", "httpNewOptions", "httpInternal", "httpWriteError"},
		"api.viaOps": {"httpErrorBody", "httpBadRequest", "httpViolation", "httpPlace", "httpOption", "httpRequired", "httpDefault", "httpRequest",
			".header", ".headerObj", ".missing", ".text", ".ok", "httpValidate", "httpWriteJSON", "httpWriteResult", "httpOptions", "httpNewOptions", "httpInternal", "httpWriteError"},
	} {
		if got := only(keep); strings.Join(got, " ") != strings.Join(want, " ") {
			t.Errorf("%s だけの出力の補助 = %v, want %v", keep, got, want)
		}
	}
}

func contains(list []string, s string) bool {
	for _, x := range list {
		if x == s {
			return true
		}
	}
	return false
}

// uniform は、型に依らない形の確かめ（CONTRIBUTING.md「プラグインの統合テスト」、plugins/language/spec/plugin-requirements.hozo「出力を推論しない」）: 入力 uniforma と
// uniformb は、同じ名前のフィールドと op に、同じデコレータを書き、型だけを変えてある（核の型と scalar、省略可能とそうでないもの、
// 引数を持つ例外（一つと、二つ以上。省略可能な引数）と持たない例外、戻り値のある op と省略可能な戻り値の op、配列と record の結果）。
// 二つの http.go は、フィールドごと・op ごと・例外ごとの行だけでなく、ファイルの全体が、同じテキストになる。違いが実行時に出ることは、
// behavior_test.go が確かめる。
func uniform(t *testing.T) {
	_, a := emitFixture(t, "uniforma")
	_, b := emitFixture(t, "uniformb")
	const testMap = "gen/app/apptest/hozo-tests.go-http-server.json"
	if len(a) != 3 || a["gen/app/http.go"] == "" || a["gen/app/apptest/http.go"] == "" || a[testMap] == "" {
		t.Fatalf("uniforma のファイル = %v", sortedPaths(a))
	}
	if a[testMap] != b[testMap] {
		t.Errorf("型だけが違う二つの入力の、テストの対応表が、違うテキストになった:\n%s", firstDiff(a[testMap], b[testMap]))
	}
	if a["gen/app/http.go"] != b["gen/app/http.go"] {
		t.Errorf("型だけが違う二つの入力の http.go が、違うテキストになった:\n%s", firstDiff(a["gen/app/http.go"], b["gen/app/http.go"]))
	}
	// 二つの入力が、確かめたい違いを持っていること: 同じ例外が、片方では引数を持たず、もう片方では持つ（一つと、二つ以上。省略可能な引数）
	params := func(name, fqn string) []ir.OpParam {
		x, ok := ir.As[ir.Exception](loadViews(t, name)[0].Program.Lookup(fqn))
		if !ok {
			t.Fatalf("%s に、例外 %s がない", name, fqn)
		}
		return x.Params
	}
	for _, fqn := range []string{"app.Missing", "app.Clash"} {
		if n := len(params("uniforma", fqn)); n != 0 {
			t.Errorf("uniforma の例外 %s が、引数を %d 個持つ（持たないはず）", fqn, n)
		}
	}
	if n := len(params("uniformb", "app.Missing")); n != 1 {
		t.Errorf("uniformb の例外 app.Missing の引数が %d 個（一つのはず）", n)
	}
	clash := params("uniformb", "app.Clash")
	if len(clash) < 2 {
		t.Fatalf("uniformb の例外 app.Clash の引数が %d 個（二つ以上のはず）", len(clash))
	}
	if _, optional := clash[len(clash)-1].Type.(ir.OptionalType); !optional {
		t.Errorf("uniformb の例外 app.Clash の最後の引数 %s が、省略可能でない", clash[len(clash)-1].Name)
	}
	// 比べたものが、確かめたい行を持っていること
	for _, line := range []string{
		`req.header("Authorization", &in.Token)`, `req.header("trace", &in.Trace)`, `req.query("page", &in.Page)`,
		`req.query("q", &in.Keyword)`, `req.query("size", &in.Size, httpDefault(10))`, `req.query("owner", &in.Owner, httpRequired)`,
		`req.header("lang", &in.Lang, httpDefault("en"))`, `req.body("item", &in.Item)`, `req.body("memo", &in.Note)`,
		`req.body("count", &in.Count, httpRequired)`, `req.headerObj(&in.Meta)`, `req.queryObj(&in.Paging)`, `req.bodyObj(&in.Item)`,
		`httpPlace{"keyword", "query.q"}`, `httpPlace{"meta", "header"}`, `httpPlace{"item", "body"}`,
		`out, err := ops.Find(r.Context(), in)`, `httpWriteResult(w, out)`,
		`case httpThrown[Missing](w, err, 404):`, `case httpThrown[Clash](w, err, 409):`,
	} {
		if !strings.Contains(a["gen/app/http.go"], line) {
			t.Errorf("uniforma の http.go に、行 %s がない", line)
		}
	}
}
