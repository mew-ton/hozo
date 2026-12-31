package gohttp

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// caseMethods は、テストのパッケージの http.go の content の、インターフェース name のメソッドの名前（書かれた順）。
func caseMethods(t *testing.T, content, name string) []string {
	t.Helper()
	_, rest, ok := strings.Cut(content, "\ntype "+name+" interface {\n")
	if !ok {
		t.Fatalf("インターフェース %s がない", name)
	}
	body, _, _ := strings.Cut(rest, "\n}\n")
	var names []string
	for _, line := range strings.Split(body, "\n") {
		if line = strings.TrimSpace(line); line != "" && !strings.HasPrefix(line, "//") {
			names = append(names, line[:strings.Index(line, "(")])
		}
	}
	return names
}

// httpCaseResults は「必要なケース」: 口のメソッド（人か AI が書くケース）は、正常、op を呼ぶ前の失敗（入力が、本文の
// デコレータか、@http.required の付いたフィールドを持つ op だけ）、Hozo が作れない、例外の出どころ。Hozo が作れる出どころ（葉の op が
// 投げる例外は、その葉のにせものが投げる）は、口になく、テストの対応表に、<op>/<例外の名前>/<出どころ> で載る。例外の名前は、
// その op の中で当たれば、名前空間を前に付ける。まとめの HTTPCases は、入口ごとに、メソッド一つ（宣言順。経路を二つ持つ op も、一つ）。
func httpCaseResults(t *testing.T) {
	_, routes := emitFixture(t, "routes")
	_, cases := emitFixture(t, "cases")
	for _, tt := range []struct {
		content, name string
		want          string
	}{
		{routes["gen/api/apitest/http.go"], "HTTPCases", "Health Create Search First Replace ListAll Put Reset Ping Count Update Rename Remove"},
		// 入力がない: 正常だけ
		{routes["gen/api/apitest/http.go"], "HealthHTTPCases", "OK"},
		// 本文の項目と、@http.required。@http.status を持つ例外
		{routes["gen/api/apitest/http.go"], "CreateHTTPCases", "OK BadRequest"},
		// @http.required のクエリ
		{routes["gen/api/apitest/http.go"], "SearchHTTPCases", "OK BadRequest"},
		{routes["gen/api/apitest/http.go"], "FirstHTTPCases", "OK BadRequest"},
		// 値を返さない op。本文の項目だけ（@http.required はない）でも、読めない本文を送れる
		{routes["gen/api/apitest/http.go"], "ReplaceHTTPCases", "OK BadRequest"},
		// ヘッダとクエリの全体の形だけ: op を呼ぶ前の失敗は、数えない（全体の形の中の項目は、@http.required を持てない）
		{routes["gen/api/apitest/http.go"], "ListAllHTTPCases", "OK"},
		// 本文の全体の形
		{routes["gen/api/apitest/http.go"], "PutHTTPCases", "OK BadRequest"},
		{routes["gen/api/apitest/http.go"], "PingHTTPCases", "OK"},
		// string のパスの値だけ: op を呼ぶ前の失敗は、数えない（パスの値は、いつもある）
		{routes["gen/api/apitest/http.go"], "RemoveHTTPCases", "OK"},
		// validate = true でも、@http.required のないクエリだけの入力は、数えない（型と制約は、見ない）
		{routes["gen/strict/stricttest/http.go"], "PlainHTTPCases", "OK"},
		{routes["gen/strict/stricttest/http.go"], "EditHTTPCases", "OK BadRequest"},
		{routes["gen/bare/baretest/http.go"], "TouchHTTPCases", "OK"},
		{cases["gen/app/apptest/http.go"], "SubmitHTTPCases", "OK BadRequest"},
		// never を返す op には、正常のケースがない: 例外のケースは、Hozo が作れず、口に出る（<例外の名前><出どころの名前>）
		{cases["gen/app/apptest/http.go"], "FailHTTPCases", "BusyFail"},
	} {
		if got := strings.Join(caseMethods(t, tt.content, tt.name), " "); got != tt.want {
			t.Errorf("%s のメソッド = %s, want %s", tt.name, got, tt.want)
		}
	}
	// Hozo が作るケースは、テストの対応表に載る。@http.status を持たない例外も。決まった名前 OK、BadRequest と当たる例外と、
	// 二つの名前空間の、同じ名前の例外は、名前空間を前に付ける
	for file, names := range map[string][]string{
		"gen/api/apitest/hozo-tests.go-http-server.json": {`"api.create/Conflict/api.create"`, `"api.create/Rejected/api.create"`, `"api.search/Leaky/api.search"`,
			`"api.first/Gone/api.first"`, `"api.replace/NotFound/api.replace"`},
		"gen/bare/baretest/hozo-tests.go-http-server.json": {`"bare.touch/Unknown/bare.touch"`},
	} {
		for _, name := range names {
			if !strings.Contains(routes[file], name) {
				t.Errorf("%s に、テスト %s がない", file, name)
			}
		}
	}
	for _, name := range []string{`"app.submit/AppOK/app.submit"`, `"app.submit/AppBadRequest/app.submit"`, `"app.submit/AppBusy/app.submit"`,
		`"app.submit/OtherBusy/app.submit"`, `"app.fail/Busy/app.fail"`} {
		if !strings.Contains(cases["gen/app/apptest/hozo-tests.go-http-server.json"], name) {
			t.Errorf("cases の対応表に、テスト %s がない", name)
		}
	}
	// 入力のフィールドの名前: op の引数の名前。Given、Request、Then と当たれば、末尾に _
	for _, line := range []string{"\tGiven_ app.In\n", "\tRequest_ app.Q\n", "\tThen_ app.Q\n", "call.body(\"note\", k.Given_.Note)\n"} {
		if !strings.Contains(cases["gen/app/apptest/http.go"], line) {
			t.Errorf("cases の apptest/http.go に、%q がない", line)
		}
	}
}

// httpCaseLines は「口の形」と「request の組み立て」: フィールドごとの一行が、デコレータと、その引数（か、フィールドの名前）だけで
// 決まること（@http.required と @http.default は、行を変えない）。結果ごとの確かめの一行。
func httpCaseLines(t *testing.T) {
	_, files := emitFixture(t, "routes")
	api := files["gen/api/apitest/http.go"]
	for _, line := range []string{
		// 項目の形: 名前を書いたものと、省いたもの。@http.required、@http.default が付いていても、同じ形
		`call.header("X-Tenant", k.In.Tenant)`, `call.header("trace", k.In.Trace)`, `call.header("Accept-Language", k.In.Lang)`,
		`call.query("n", k.In.Name)`, `call.query("tag", k.In.Tag)`, `call.query("dryRun", k.In.DryRun)`,
		`call.body("memo", k.In.Note)`, `call.body("item", k.In.Item)`, `call.body("copies", k.In.Copies)`,
		// 全体の形
		`call.headerObj(k.In.Meta)`, `call.queryObj(k.In.Paging)`, `call.bodyObj(k.In.Item)`,
		// 入力の型は、口の宣言にだけ（別の名前空間の model は、その置き場の入口のパッケージから）
		"\tIn api.CreateInput\n", "\tIn pkgtype.Lookup\n",
		// 経路と、送る行
		`call := httpCall{method: "POST", path: "/items"}`, `call := httpCall{method: "POST", path: "/reset/"}`,
		"return call.send(t, api.NewHandler(NewOps(f, leaves)), k.Request), f\n",
		// 経路を二つ持つ op: 結果の下に、経路ごとの段
		"send := func(t *testing.T, method, path string, k PingHTTPCase, force func(f *Fakes)) (*httptest.ResponseRecorder, *Fakes) {\n",
		"t.Run(\"GET /ping\", func(t *testing.T) {\n", `res, f := send(t, "POST", "/ping", k, nil)`,
		// 結果ごとの確かめ: 値を返す op と、返さない op。例外は、型引数と、ステータスだけ
		"var got *pkgtype.Item\n", "httpWantResult(t, res, &got)\n", "httpWantResult(t, res, nil)\n", "httpWantBadRequest(t, res)\n",
		"httpWantThrown[pkgtype.Conflict](t, res, 409)\n", "httpWantThrown[pkgtype.Gone](t, res, 410)\n", "httpWantInternal(t, res)\n",
		"k.Then(t, got, res, f)\n", "k.Then(t, res, f)\n",
		// Hozo が作るケース: 正常のケースの用意の後に、にせものに言う
		"res, _ := send(t, k, func(f *Fakes) {\n", "f.Leaves.Create.Throws(pkgtype.Conflict{})\n",
		// Then の形
		"\tThen func(t *testing.T, got api.Counts, res *httptest.ResponseRecorder, f *Fakes)\n", "\tThen func(t *testing.T, res *httptest.ResponseRecorder, f *Fakes)\n",
		"\tGiven func(f *Fakes)\n", "func RunHTTP(t *testing.T, leaves api.Leaves, c HTTPCases) {\n",
	} {
		if !strings.Contains(api, line) {
			t.Errorf("gen/api/apitest/http.go に、%q がない", line)
		}
	}
	// 走らせる関数の中は、補助の呼び出しだけ: ステータスの名前も、JSON も、項目がないときの扱いも、書かない
	run := api[strings.Index(api, "func RunHTTP("):strings.Index(api, "// httpCall は")]
	for _, banned := range []string{"Status", "json.", "strconv", "httpRequired", "httpDefault", "== nil"} {
		if strings.Contains(run, banned) {
			t.Errorf("gen/api/apitest/http.go の RunHTTP が、%q を書いている（結果ごとの行は、補助の呼び出しだけ）", banned)
		}
	}
	// N の入口のパッケージは、いつも、名前を書いて import する
	if !strings.Contains(api, "\tapi \"example.com/app/gen/api\"\n") {
		t.Error("gen/api/apitest/http.go が、N の入口のパッケージを、名前を書いて import していない")
	}
}

// testHelperNames は、テストのパッケージの http.go の content がパッケージに宣言する、非公開の名前（http で始まる型と関数）と、httpCall の
// メソッド（`.` を前に付けて）を、書かれた順に返す。
func testHelperNames(content string) []string {
	var names []string
	for _, line := range strings.Split(content, "\n") {
		if rest, ok := strings.CutPrefix(line, "func (c *httpCall) "); ok {
			names = append(names, "."+rest[:strings.Index(rest, "(")])
			continue
		}
		for _, prefix := range []string{"func http", "type http"} {
			if strings.HasPrefix(line, prefix) {
				rest := line[strings.Index(line, "http"):]
				names = append(names, rest[:strings.IndexAny(rest, "([ ")])
			}
		}
	}
	return names
}

// httpCaseHelpers は「テストの補助」: 決まった順で、使うものだけを出す。どれを出すかは、入口の入力のデコレータと、結果の種類だけで決まる。
// 補助のテキストは、どの出力でも同じ。
func httpCaseHelpers(t *testing.T) {
	_, routes := emitFixture(t, "routes")
	_, cases := emitFixture(t, "cases")
	for _, tt := range []struct {
		where, content string
		want           []string
	}{
		// 七つのデコレータと、四つの結果の種類を、すべて使う
		{"routes の apitest", routes["gen/api/apitest/http.go"], []string{"httpCall", "httpItem", ".pathValue", ".header", ".query", ".body", ".headerObj", ".queryObj", ".bodyObj", ".send",
			"httpText", "httpFields", "httpWantResult", "httpWantBadRequest", "httpWantThrown", "httpWantInternal", "httpWantFailure", "httpWantJSON"}},
		// @http.headerObj を使わない。例外がない。全体の形（@http.queryObj）は、項目の形のメソッド（query）で、項目を一つずつ足す
		{"routes の stricttest", routes["gen/strict/stricttest/http.go"], []string{"httpCall", "httpItem", ".pathValue", ".header", ".query", ".body", ".queryObj", ".bodyObj", ".send",
			"httpText", "httpFields", "httpWantResult", "httpWantBadRequest", "httpWantFailure", "httpWantJSON"}},
		// 入力がなく、@http.status を持つ例外もない
		{"routes の baretest", routes["gen/bare/baretest/http.go"], []string{"httpCall", "httpItem", ".send", "httpWantResult", "httpWantInternal", "httpWantFailure", "httpWantJSON"}},
		// 入力も、例外もない
		{"cases の wiredtest", cases["gen/wired/wiredtest/http.go"], []string{"httpCall", "httpItem", ".send", "httpWantResult", "httpWantJSON"}},
	} {
		if got := testHelperNames(tt.content); strings.Join(got, " ") != strings.Join(tt.want, " ") {
			t.Errorf("%s の補助 = %v, want %v", tt.where, got, tt.want)
		}
	}
	// 使わない補助のパッケージは、import しない（パッケージ runtime は、成功の応答を読む httpWantResult が、いつも使う）
	for _, banned := range []string{`"strconv"`, `"strings"`} {
		if strings.Contains(cases["gen/wired/wiredtest/http.go"], banned) {
			t.Errorf("cases の wiredtest/http.go が、%s を import している", banned)
		}
	}
	// 補助のテキストは、型にも、仕様にも依らない: 同じ補助は、どの出力でも、同じテキスト
	block := func(content, from string) string {
		i := strings.Index(content, from)
		if i < 0 {
			t.Fatalf("%q がない", from)
		}
		end := strings.Index(content[i:], "\n}\n")
		return content[i : i+end]
	}
	_, a := emitFixture(t, "uniforma")
	_, b := emitFixture(t, "uniformb")
	for _, from := range []string{"// send は、", "// httpText は、", "// httpWantResult は、", "// httpWantThrown は、", "// httpWantFailure は、"} {
		want := block(routes["gen/api/apitest/http.go"], from)
		for name, content := range map[string]string{"uniforma": a["gen/app/apptest/http.go"], "uniformb": b["gen/app/apptest/http.go"]} {
			if block(content, from) != want {
				t.Errorf("補助（%s）のテキストが、%s と routes で違う", from, name)
			}
		}
	}
	// 型だけが違う二つの入力のテストのパッケージの http.go は、口の宣言の型（入力の model、結果の型）のほかは、同じ行
	if la, lb := strings.Split(a["gen/app/apptest/http.go"], "\n"), strings.Split(b["gen/app/apptest/http.go"], "\n"); len(la) != len(lb) {
		t.Errorf("uniforma と uniformb の apptest/http.go の行の数が違う: %d と %d", len(la), len(lb))
	} else {
		for i := range la {
			if la[i] != lb[i] && !strings.Contains(la[i], "Then func(t *testing.T, got ") && !strings.Contains(la[i], "var got ") {
				t.Errorf("uniforma と uniformb の apptest/http.go の %d 行目が違う:\n%s\n%s", i+1, la[i], lb[i])
			}
		}
	}
}

// httpCasesWithoutBaseTests は「置き場と名前」: 基底が、単体テストの口を出さない出力（葉の op も、判定の口を出す分類もない）でも、
// テストのパッケージに http.go を出す。RunHTTP は、本物を通す、別の名前空間の出力の葉（otherLeaves）を、受け取る。
// 経路の op が一つもなければ、どちらの http.go も出さない（TestNoRoutes）。
func httpCasesWithoutBaseTests(t *testing.T) {
	_, files := emitFixture(t, "cases")
	content := files["gen/wired/wiredtest/http.go"]
	if !strings.Contains(content, "\npackage wiredtest\n") || !strings.Contains(content, "func RunHTTP(t *testing.T, otherLeaves other.Leaves, c HTTPCases) {") ||
		!strings.Contains(content, "wired.NewHandler(NewOps(f, otherLeaves))") {
		t.Errorf("gen/wired/wiredtest/http.go =\n%s", content)
	}
}

// httpCasesWithoutFakes は「口の形」の「Fakes を使わない形」: N の出力の New が、引数を取らなければ（にせものにするものがない）、
// <Op>HTTPCase に Given がなく、Then は、にせものを取らず、RunHTTP は、t と c だけを取る。ハンドラは、New() の上。
func httpCasesWithoutFakes(t *testing.T) {
	_, files := emitFixture(t, "cases")
	content := files["gen/plain/plaintest/http.go"]
	for _, line := range []string{
		"func RunHTTP(t *testing.T, c HTTPCases) {\n",
		"send := func(t *testing.T, k OneHTTPCase) *httptest.ResponseRecorder {\n",
		"return call.send(t, plain.NewHandler(plain.New()), k.Request)\n",
		"\tThen func(t *testing.T, got int64, res *httptest.ResponseRecorder)\n",
		"res := send(t, k)\n", "k.Then(t, got, res)\n",
	} {
		if !strings.Contains(content, line) {
			t.Errorf("gen/plain/plaintest/http.go に、%q がない:\n%s", line, content)
		}
	}
	for _, banned := range []string{"Fakes", "Given", "NewOps"} {
		if strings.Contains(content, banned) {
			t.Errorf("gen/plain/plaintest/http.go に、%s がある", banned)
		}
	}
	if _, has := files["gen/plain/plaintest/fakes.go"]; has {
		t.Error("New が引数を取らない出力に、fakes.go がある")
	}
}

// writeRoutes は、入力 routes の出力（依存するトランスパイラの出力と合わせたもの）と、テストのファイル tests を、一時のモジュールに
// 置いて、ルートを返す。
func writeRoutes(t *testing.T, tests ...string) string {
	t.Helper()
	root, files := emitFixture(t, "routes")
	compose(t, root, loadViews(t, "routes"), files)
	for _, name := range tests {
		test, err := os.ReadFile(filepath.Join("testdata", "routes", name))
		if err != nil {
			t.Fatal(err)
		}
		writeFile(t, filepath.Join(root, name), string(test))
	}
	return root
}
