package gohttp

import (
	"bytes"
	"path/filepath"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/hozotest"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// thrown は「補助」の httpWriteError と httpThrown、「通信の形」の「失敗の応答」: 例外ごとの行は、@http.status を持つ例外を、最初に
// 現れた順（op の宣言順、その中は exceptions の順）に、例外の型とステータスだけで書く。引数の数も、名前も、型も、行に現れない。
// 例外の値を応答にするところ（補助 httpThrown）は、どの出力でも同じテキストで、例外の値そのものを JSON にする（引数の名前を
// キーにしたオブジェクト。フィールドを名指ししない）。@http.status を持たない例外は、引数を持っていても、行を持たない。
func thrown(t *testing.T) {
	_, files := emitFixture(t, "routes")
	api := files["gen/api/http.go"]
	start, end := strings.Index(api, "func httpWriteError("), strings.Index(api, "// httpThrown は")
	if start < 0 || end < start {
		t.Fatal("gen/api/http.go に、httpWriteError と httpThrown がない")
	}
	want := `func httpWriteError(w http.ResponseWriter, r *http.Request, err error, o httpOptions) {
	switch {
	case httpThrown[pkgtype.Conflict](w, err, 409):
	case httpThrown[pkgtype.Rejected](w, err, 422):
	case httpThrown[pkgtype.NotFound](w, err, 404):
	case httpThrown[pkgtype.Limited](w, err, 429):
	case httpThrown[pkgtype.Gone](w, err, 410):
	default:
		httpInternal(w, r, err, o)
	}
}

`
	if got := api[start:end]; got != want {
		t.Errorf("httpWriteError =\n%s\nwant\n%s", got, want)
	}
	// 補助 httpThrown は、型にも、仕様にも依らない: 引数を持つ例外だけの出力でも、持たない例外だけの出力でも、同じテキスト
	thrown := func(content string) string {
		i := strings.Index(content, "// httpThrown は")
		if i < 0 {
			t.Fatal("httpThrown がない")
		}
		return content[i:]
	}
	_, a := emitFixture(t, "uniforma")
	_, b := emitFixture(t, "uniformb")
	if thrown(api) != thrown(a["gen/app/http.go"]) || thrown(api) != thrown(b["gen/app/http.go"]) {
		t.Error("補助 httpThrown のテキストが、出力によって違う")
	}
	for _, line := range []string{"func httpThrown[E runtime.Exception](w http.ResponseWriter, err error, status int) bool {", "body.Value = e\n"} {
		if !strings.Contains(thrown(api), line) {
			t.Errorf("httpThrown に、%q がない", line)
		}
	}
	// 例外の構造体のフィールドを、名前で引かない（値を一つに包むフィールド Value は、もうない。plugins/go/spec/go.hozo の Requirement.GO_REQ4 の「exception」）
	for _, banned := range []string{"FieldByName", `"Value"`, ".Field("} {
		if strings.Contains(thrown(api), banned) {
			t.Errorf("httpThrown が、%q を書いている（例外の値は、そのまま JSON にする）", banned)
		}
	}
}

// handlerLines は「入力の読み方」の二つの表: フィールドごとの一行が、デコレータと、その引数（か、フィールドの名前）だけで決まること。
func handlerLines(t *testing.T) {
	_, files := emitFixture(t, "routes")
	api := files["gen/api/http.go"]
	for _, line := range []string{
		// 項目の形: 名前を書いたものと、省いたもの（フィールドの名前）
		`req.header("X-Tenant", &in.Tenant, httpRequired)`, `req.header("Authorization", &in.Token)`, `req.header("trace", &in.Trace)`,
		`req.query("n", &in.Name)`, `req.query("tag", &in.Tag)`, `req.body("memo", &in.Note)`, `req.body("item", &in.Item)`,
		// 全体の形
		`req.headerObj(&in.Meta)`, `req.queryObj(&in.Paging)`, `req.bodyObj(&in.Item)`,
		// 項目がないときの扱い: 最後の引数。リテラルは、基底と同じ書き方（型への変換は書かない）
		`req.query("dryRun", &in.DryRun, httpRequired)`, `req.body("labels", &in.Labels, httpRequired)`,
		`req.header("Accept-Language", &in.Lang, httpDefault("en"))`, `req.body("copies", &in.Copies, httpDefault(1))`,
		`req.body("weight", &in.Weight, httpDefault(2))`, `req.body("scale", &in.Scale, httpDefault(1.5))`,
		`req.body("active", &in.Active, httpDefault(true))`, `req.body("timeout", &in.Timeout, httpDefault(time.Duration(30000000000)))`,
		`req.body("wait", &in.Wait, httpDefault(time.Duration(300000000000)))`, `req.query("ratio", &in.Ratio, httpDefault(0.5))`,
		`req.query("factor", &in.Factor, httpDefault(3))`, `req.query("owner", &in.Owner, httpDefault("nobody"))`,
		// 入力を置く。別の名前空間の model は、その置き場の入口のパッケージから
		"var in CreateInput\n", "var in pkgtype.Lookup\n",
		// op を呼ぶ行の二つの形と、成功を返す行
		"out, err := ops.Health(r.Context())\n", "out, err := ops.Create(r.Context(), in)\n",
		"if err := ops.Replace(r.Context(), in); err != nil {\n", "if err := ops.Reset(r.Context()); err != nil {\n",
		"httpWriteResult(w, out)\n", "httpWriteResult(w, nil)\n",
		// / で終わるパスは、そのパスだけに合わせる
		`mux.HandleFunc("POST /reset/{$}", `,
	} {
		if !strings.Contains(api, line) {
			t.Errorf("gen/api/http.go に、%q がない", line)
		}
	}
	// ハンドラは、ステータスも、型も書かない（補助の中だけ）
	handlers := api[strings.Index(api, "func NewHandler("):strings.Index(api, "// httpErrorBody は")]
	for _, banned := range []string{"Status", "WriteHeader", "strconv", "json.", "int64", "Validate", "== nil"} {
		if strings.Contains(handlers, banned) {
			t.Errorf("gen/api/http.go の NewHandler が、%q を書いている（経路ごとの行は、補助の呼び出しだけ）", banned)
		}
	}
	// 制約の検査: 入力を持つすべての経路に、同じ形で。場所の一覧は、すべてのフィールドを、フィールドの順に
	strict := files["gen/strict/http.go"]
	for _, line := range []string{
		`if !httpValidate(w, r, o, in, httpPlace{"token", "header.Authorization"}, httpPlace{"lines", "body.lines"}) {`,
		`if !httpValidate(w, r, o, in, httpPlace{"page", "query.page"}, httpPlace{"name", "header.X-Name"}, httpPlace{"item", "body.item"}, httpPlace{"extra", "body.more"}) {`,
		`if !httpValidate(w, r, o, in, httpPlace{"payload", "body"}, httpPlace{"paging", "query"}) {`,
		// Validate を持たない入力にも、同じ行
		`if !httpValidate(w, r, o, in, httpPlace{"id", "query.id"}) {`,
	} {
		if !strings.Contains(strict, line) {
			t.Errorf("gen/strict/http.go に、%q がない", line)
		}
	}
	if n := strings.Count(strict[:strings.Index(strict, "// httpErrorBody は")], "httpValidate("); n != 4 {
		t.Errorf("gen/strict/http.go の httpValidate の呼び出しが %d 個（入力を持つ経路は四つ。入力のない経路には出さない）", n)
	}
	if strings.Contains(api, "httpValidate") || strings.Contains(api, "httpPlace") {
		t.Error("gen/api/http.go（validate = false）が、制約の検査を出した")
	}
}

// noRoutes は「対象」と、Requirement.GOHTTP_REQ16: 経路の op が一つもなければ、ファイルを出さず warning（コードは GOHTTP_REQ16）を一つ返す。
func noRoutes(t *testing.T) {
	root := newRoot(t)
	files, diags, warnings := emitViews(t, root, loadViews(t, "noroutes"))
	if len(files) != 0 || len(diags) != 0 || len(warnings) != 1 {
		t.Fatalf("files=%v 診断=%+v warnings=%+v, want warning が一つだけ", sortedPaths(files), diags, warnings)
	}
	if ir.Val(warnings[0].Code) != codeHTTPNoRoutes || ir.Val(warnings[0].At) != "app" || !strings.Contains(warnings[0].Message, "@http.get") {
		t.Errorf("warning = %+v, want コードが %s、At が app", warnings[0], codeHTTPNoRoutes)
	}
	resp, err := Handler{}.Emit(request(loadViews(t, "noroutes")[0], TranspilerName))
	if err != nil {
		t.Fatal(err)
	}
	if len(resp.Files) != 0 || len(resp.Warnings) != 1 || len(resp.Errors) != 0 {
		t.Errorf("応答 = %+v, want warning が一つだけ", resp)
	}
}

// unitTargets は「対象」: 経路の op は、単位の対象の op（View.files にあるファイルの op。plugins/language/spec/config.hozo「in」）だけ。
// 単位の対象でない op は、@http.get が付いていても、経路にならない。
func unitTargets(t *testing.T) {
	var bare *ir.View
	for _, v := range loadViews(t, "routes") {
		if v.Viewer == "bare" {
			bare = v
		}
	}
	root := newRoot(t)
	files, diags, warnings := emitViews(t, root, []*ir.View{bare})
	if len(files) != 3 || files["gen/bare/http.go"] == "" || files["gen/bare/baretest/http.go"] == "" || files["gen/bare/baretest/hozo-tests.go-http-server.json"] == "" || len(diags) != 0 || len(warnings) != 0 {
		t.Fatalf("files=%v 診断=%+v warnings=%+v, want 二つの http.go と、テストの対応表", sortedPaths(files), diags, warnings)
	}
	outside := *bare
	outside.Files = []string{"elsewhere.hozo"}
	files, diags, warnings = emitViews(t, root, []*ir.View{&outside})
	if len(files) != 0 || len(diags) != 0 || len(warnings) != 1 {
		t.Errorf("単位の対象でない op だけ: files=%v 診断=%+v warnings=%+v, want warning が一つだけ", sortedPaths(files), diags, warnings)
	}
}

// diagnosticFixtures は、診断を返す入力（testdata/<名前>/。名前の番号は、前の ID のもの: plugins/go-http-server/spec/go-http-server.hozo「前の ID」）。期待する診断は testdata/<名前>/expected/errors.txt
// （一行に、コード、位置、メッセージをタブで区切って。View の順、その中は返した順）。
var diagnosticFixtures = []struct{ name, code string }{
	{"gohttp9", codeHTTPOption},    // [emit.options.go-http-server] に、知らないキーか、型の違う値がある
	{"gohttp10", codeHTTPName},     // 入口のパッケージに足す公開の名前が、N の定義のパッケージの名前と当たる
	{"gohttp11", codeHTTPValidate}, // validate = true で、Validate を持つ入力の model の置き場の単位が、go-valid を並べていない
	{"gohttp16", codeHTTPResult},   // 経路の op の結果の型が、省略可能な配列か、省略可能な、インデックスの model
	{"gohttp20", codeHTTPTestName}, // テストのパッケージに足す公開の名前が、基底の公開の名前か、自分のほかの名前と当たる
	{"gohttp21", codeHTTPTestDir},  // テストのパッケージのディレクトリが、同じ単位が出力する子の名前空間の出力先と重なる
}

// warningFixtures は、warning を返す入力（testdata/<名前>/）と、そのコード。viewer が空でなければ、その名前空間の View だけを出力する。
var warningFixtures = []struct{ name, viewer, code string }{
	{"noroutes", "", codeHTTPNoRoutes},  // 経路の op が一つもない
	{"blocked", "app", codeHTTPTestKit}, // N の出力の、テストの中の組み立てを、作れない
}

// TestErrorCodes は、go-http-server が返すエラーコードと重さが、仕様（plugins/go-http-server/spec/go-http-server.hozo）の、デコレータ error の付いた例外が
// 指す要求のコードと重さと、ちょうど同じであること（plugins/language/spec/plugin-requirements.hozo「誤りは、要求に反した例外」）: 仕様にない
// コードを返さず、仕様の例外のどれもが、入力（diagnosticFixtures と warningFixtures）を一つ持つ。重さが error の例外のコードは、
// 入力が、応答の errors で返し（断る要求のテストの rejects が確かめる）、warning の例外のコードは、入力が、応答の warnings の
// 要素の code で返す（errors は、空）。
// go-http-server では、要求一つに、例外は一つ（入力を、コードで引くため。言語の決まりではない）。
// 前の ID のうち、語彙のプラグイン http に移したもの（HTTP_REQ*）の入力は、plugins/http/httpvocab にある。
func TestErrorCodes(t *testing.T) {
	spec := hozotest.Spec(t, filepath.Join("..", "..", "spec"), hozotest.Options{
		PluginDirs:   []string{filepath.Join(repoRoot(t), "plugins")},
		Vocabularies: []string{"design", "language", "http"},
	})
	type want struct {
		exception string
		warning   bool
	}
	wants := map[string]want{}
	for _, c := range hozotest.ErrorCodes(spec, "hozo.gohttp") {
		if other, dup := wants[c.Code]; dup {
			t.Errorf("エラーコード %s を、二つの例外（%s、%s）が持つ", c.Code, other.exception, c.Exception)
		}
		wants[c.Code] = want{c.Exception, c.Warning}
	}
	if len(wants) == 0 {
		t.Fatal("仕様に、デコレータ error の付いた例外がない")
	}
	got := map[string]bool{}
	for _, fx := range diagnosticFixtures {
		got[fx.code] = true
		if w, ok := wants[fx.code]; !ok {
			t.Errorf("入力 %s のコード %s は、仕様の、どの例外のコードでもない", fx.name, fx.code)
		} else if w.warning {
			t.Errorf("入力 %s のコード %s の例外 %s の重さは warning（入力は、error を返す）", fx.name, fx.code, w.exception)
		}
	}
	for _, fx := range warningFixtures {
		got[fx.code] = true
		if w, ok := wants[fx.code]; !ok {
			t.Errorf("入力 %s のコード %s は、仕様の、どの例外のコードでもない", fx.name, fx.code)
		} else if !w.warning {
			t.Errorf("入力 %s のコード %s の例外 %s の重さは error（入力は、warning を返す）", fx.name, fx.code, w.exception)
		}
		// warning として返していること: errors は空で、応答の warnings の、どの要素も、そのコードを持つ。warning の数は、ここでは見ない:
		// 要求ごとのテスト（noRoutes、blockedComposition）が確かめる
		var views []*ir.View
		for _, v := range loadViews(t, fx.name) {
			if fx.viewer == "" || v.Viewer == fx.viewer {
				views = append(views, v)
			}
		}
		_, diags, warnings := emitViews(t, newRoot(t), views)
		if len(diags) != 0 || len(warnings) == 0 {
			t.Errorf("入力 %s: 診断=%+v warnings=%+v, want warning が一つ以上で、errors は空", fx.name, diags, warnings)
		}
		for _, warning := range warnings {
			if code := ir.Val(warning.Code); code != fx.code {
				t.Errorf("入力 %s の warning のコード = %q, want %s（%s）", fx.name, code, fx.code, warning.Message)
			}
		}
	}
	for code, w := range wants {
		if !got[code] {
			t.Errorf("例外 %s（%s）の入力がない", w.exception, code)
		}
	}
}

// rejects は、断る要求のテスト（requirements_test.go の GOHTTP_REQ10〜GOHTTP_REQ15）が呼ぶ: 入力 name が、エラーコード code だけで断られ、
// 診断（コード、位置、メッセージ）がゴールデンと同じであること。診断を返した出力が、ファイルも warning も返さないことは、emitViews が確かめる。
func rejects(t *testing.T, name, code string) {
	t.Helper()
	_, diags, _ := emitViews(t, newRoot(t), loadViews(t, name))
	if len(diags) == 0 {
		t.Fatal("診断がない")
	}
	var b bytes.Buffer
	for _, d := range diags {
		if d.Code != code {
			t.Errorf("コード %s の診断がある（%s だけのはず）: %s", d.Code, code, d.Message)
		}
		b.WriteString(d.Code + "\t" + ir.Val(d.At) + "\t" + d.Message + "\n")
	}
	compareTree(t, name, map[string]string{"errors.txt": b.String()})
}

// TestDiagnosticPositions は、診断の位置（plugins/go-http-server/spec/go-http-server.hozo の、例外の説明）: 説明に書いた宣言の FQN。GOHTTP_REQ10 は位置なし。
func TestDiagnosticPositions(t *testing.T) {
	for name, want := range map[string][]string{
		"gohttp9":  {""},
		"gohttp10": {"app.NewHandler", "typed.NewHandler", "wrapped.New", "options.HandlerOption", "options.WithInternalError"},
		"gohttp11": {"app.a", "app.b"},
		"gohttp16": {"app.items", "app.byName", "app.names"},
		// 当たった自分の名前を生んだ経路の op。決まった名前（RunHTTP、HTTPCases）が当たったなら、相手の名前を生んだ宣言（分類、葉の op）
		"gohttp20": {"app.foo", "typed.HTTP", "leafy.HTTP", "multi.both"},
		// 最初の経路の op
		"gohttp21": {"n.first"},
	} {
		_, diags, _ := emitViews(t, newRoot(t), loadViews(t, name))
		got := map[string]bool{}
		for _, d := range diags {
			got[ir.Val(d.At)] = true
		}
		if len(got) != len(want) {
			t.Errorf("%s: 位置 = %v, want %v", name, got, want)
		}
		for _, w := range want {
			if !got[w] {
				t.Errorf("%s: 位置 %q の診断がない（%v）", name, w, got)
			}
		}
	}
}
