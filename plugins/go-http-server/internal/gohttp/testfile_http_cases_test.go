package gohttp

import (
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/ir"
)

// httpCases は、生成した口を、一時のモジュールで、同じ入力のハンドラに当てて走らせる（testdata/routes/httpcases_test.go。確かめる
// ことは、そのファイルの頭）: すべてのケースを満たす型を RunHTTP に渡せば、通る。テストの名前（ラベル）は、<op の FQN>/<結果>で、経路を
// 二つ持つ op は、その下に、経路ごとの段（plugins/language/spec/test-conventions.hozo）。
func httpCases(t *testing.T) {
	t.Parallel()
	root := writeRoutes(t, "behavior_test.go", "httpcases_test.go", "pathcases_test.go")
	out, err := runGo(t, root, "test", "-count=1", "-v", "-run", "^(TestHTTPCases|TestStrictHTTPCases|TestBareHTTPCases)$", ".")
	if err != nil {
		t.Fatalf("口を満たす型のテストが落ちた: %v\n%s", err, out)
	}
	for _, name := range []string{
		"TestHTTPCases/api.health/OK", "TestHTTPCases/api.create/OK", "TestHTTPCases/api.create/BadRequest",
		// 例外のテストは、Hozo が作る: <op>/<例外の名前>/<出どころ>（出どころは、その葉）
		"TestHTTPCases/api.create/Conflict/api.create", "TestHTTPCases/api.create/Rejected/api.create",
		"TestHTTPCases/api.search/OK", "TestHTTPCases/api.search/BadRequest", "TestHTTPCases/api.search/Broken/api.search",
		"TestHTTPCases/api.search/Leaky/api.search", "TestHTTPCases/api.first/OK", "TestHTTPCases/api.first/BadRequest",
		"TestHTTPCases/api.first/NotFound/api.first", "TestHTTPCases/api.first/Limited/api.first", "TestHTTPCases/api.first/Gone/api.first",
		"TestHTTPCases/api.replace/OK", "TestHTTPCases/api.replace/BadRequest", "TestHTTPCases/api.replace/NotFound/api.replace",
		"TestHTTPCases/api.listAll/OK", "TestHTTPCases/api.put/OK", "TestHTTPCases/api.put/BadRequest",
		"TestHTTPCases/api.reset/OK", "TestHTTPCases/api.count/OK",
		// 経路を二つ持つ op（go test は、名前の空白を _ にする）
		"TestHTTPCases/api.ping/OK/GET_/ping", "TestHTTPCases/api.ping/OK/POST_/ping",
		"TestStrictHTTPCases/strict.order/OK", "TestStrictHTTPCases/strict.order/BadRequest", "TestStrictHTTPCases/strict.edit/BadRequest",
		"TestStrictHTTPCases/strict.bulk/BadRequest", "TestStrictHTTPCases/strict.plain/OK", "TestStrictHTTPCases/strict.now/OK",
		"TestBareHTTPCases/bare.root/OK", "TestBareHTTPCases/bare.touch/OK", "TestBareHTTPCases/bare.touch/Unknown/bare.touch", "TestBareHTTPCases/bare.viaAlias/OK",
	} {
		if !strings.Contains(out, "--- PASS: "+name+" ") {
			t.Errorf("テスト %s が、通っていない:\n%s", name, out)
		}
	}
}

// httpMadeCases は「必要なケース」の、Hozo が作るケース: 述語で決まる分類の match の、throw のアーム（判定のにせものが、そのケースだと
// 言う）と、effect fn が投げる例外（状態の単位のにせものが、投げる）のケースが、口になく、正常のケースから作られ、一時のモジュールで、
// 走って、通る（testdata/routes/flowcases_test.go）。作られるケースの中身は、ここに、手で書いたもの。
func httpMadeCases(t *testing.T) {
	t.Parallel()
	_, files := emitFixture(t, "routes")
	content := files["gen/flow/flowtest/http.go"]
	for _, want := range []string{
		// 受ける道を持つ入口があるので、RunHTTP のコメントが、その名前を言う
		"// 受ける道（流れの中の catch が、例外を受けて、正常に終わる道）は、出どころごとに、<op の FQN>/caught/<例外>/<出どころ>。\n" +
			"func RunHTTP(t *testing.T, leaves flow.Leaves, hours flow.HoursCases, size flow.SizeCases, c HTTPCases) {\n",
		// 人が書いたもの（分類の述語）を、位置引数で受け取り、組み立てに渡す
		"func RunHTTP(t *testing.T, leaves flow.Leaves, hours flow.HoursCases, size flow.SizeCases, c HTTPCases) {\n",
		"return call.send(t, flow.NewHandler(NewOps(f, leaves, hours, size)), k.Request), f\n",
		// 判定のにせものが、Big だと言う
		"\t\t\tt.Run(\"flow.add.Big\", func(t *testing.T) {\n" +
			"\t\t\t\tk := cases.OK()\n" +
			"\t\t\t\tres, _ := send(t, k, func(f *Fakes) {\n" +
			"\t\t\t\t\tf.Size.Is(flow.SizeBig)\n" +
			"\t\t\t\t})\n" +
			"\t\t\t\thttpWantThrown[flow.TooBig](t, res, 422)\n" +
			"\t\t\t})\n",
		// 状態の単位のにせものが、投げる（Small のアームは、throw でない、ただ一つのアーム: 正常のケースが、通る）
		"\t\t\tt.Run(\"flow.addItem\", func(t *testing.T) {\n" +
			"\t\t\t\tk := cases.OK()\n" +
			"\t\t\t\tres, _ := send(t, k, func(f *Fakes) {\n" +
			"\t\t\t\t\tf.Items.AddItem.Throws(flow.Taken{})\n" +
			"\t\t\t\t})\n" +
			"\t\t\t\thttpWantThrown[flow.Taken](t, res, 409)\n" +
			"\t\t\t})\n",
		// 本体のあるデコレータ @flow.opened（本物を通す）の、本体が呼ぶ葉が、投げる: 葉のにせものが、投げる
		"\t\t\tt.Run(\"flow.checkDoor\", func(t *testing.T) {\n" +
			"\t\t\t\tk := cases.OK()\n" +
			"\t\t\t\tres, _ := send(t, k, func(f *Fakes) {\n" +
			"\t\t\t\t\tf.Leaves.CheckDoor.Throws(flow.Jammed{})\n" +
			"\t\t\t\t})\n" +
			"\t\t\t\thttpWantThrown[flow.Jammed](t, res, 502)\n" +
			"\t\t\t})\n",
		// デコレータの本体の、throw のアーム: 判定のにせものが、Late だと言う。出どころの名前は、<op>@<デコレータ>.<ケース>
		"\t\t\tt.Run(\"flow.shelve@flow.opened.Late\", func(t *testing.T) {\n" +
			"\t\t\t\tk := cases.OK()\n" +
			"\t\t\t\tres, _ := send(t, k, func(f *Fakes) {\n" +
			"\t\t\t\t\tf.Hours.Is(flow.HoursLate)\n" +
			"\t\t\t\t})\n" +
			"\t\t\t\thttpWantThrown[flow.Shut](t, res, 503)\n" +
			"\t\t\t})\n",
		// 受ける道: try の中の葉のにせものが、投げ、catch が受ける。応答は、成功の応答。Then は、呼ばない
		"\t\tt.Run(\"caught\", func(t *testing.T) {\n" +
			"\t\t\tt.Run(\"Undelivered\", func(t *testing.T) {\n" +
			"\t\t\t\tt.Run(\"flow.notify\", func(t *testing.T) {\n" +
			"\t\t\t\t\tk := cases.OK()\n" +
			"\t\t\t\t\tres, _ := send(t, k, func(f *Fakes) {\n" +
			"\t\t\t\t\t\tf.Leaves.Notify.Throws(flow.Undelivered{})\n" +
			"\t\t\t\t\t})\n" +
			"\t\t\t\t\thttpWantResult(t, res, nil)\n" +
			"\t\t\t\t})\n" +
			"\t\t\t})\n" +
			"\t\t})\n",
		// 人が書く、受ける道（同じ出どころを、try の外でも呼ぶ）: 口のメソッド Caught<例外の名前><出どころの名前> のケースを、送り、
		// 成功の応答を確かめて、Then を呼ぶ
		"\t\tt.Run(\"caught\", func(t *testing.T) {\n" +
			"\t\t\tt.Run(\"Undelivered\", func(t *testing.T) {\n" +
			"\t\t\t\tt.Run(\"flow.notify\", func(t *testing.T) {\n" +
			"\t\t\t\t\tk := cases.CaughtUndeliveredNotify()\n" +
			"\t\t\t\t\tres, f := send(t, k, nil)\n" +
			"\t\t\t\t\thttpWantResult(t, res, nil)\n" +
			"\t\t\t\t\tif k.Then != nil {\n" +
			"\t\t\t\t\t\tk.Then(t, res, f)\n" +
			"\t\t\t\t\t}\n" +
			"\t\t\t\t})\n" +
			"\t\t\t})\n" +
			"\t\t})\n",
		// 相手の入口（流れの端）のにせものが、相手の op の例外を投げる
		"\t\t\tt.Run(\"bare.touch\", func(t *testing.T) {\n" +
			"\t\t\t\tk := cases.OK()\n" +
			"\t\t\t\tres, _ := send(t, k, func(f *Fakes) {\n" +
			"\t\t\t\t\tf.Bare.Touch.Throws(bare.Unknown{})\n" +
			"\t\t\t\t})\n" +
			"\t\t\t\thttpWantInternal(t, res)\n" +
			"\t\t\t})\n",
		// 相手の境界で起きる例外（@http.post の outer throws）: 同じにせものが、投げる。出どころの名前は、<op>@<デコレータ>
		"\t\tt.Run(\"ServerError\", func(t *testing.T) {\n" +
			"\t\t\tt.Run(\"bare.touch@http.post\", func(t *testing.T) {\n" +
			"\t\t\t\tk := cases.OK()\n" +
			"\t\t\t\tres, _ := send(t, k, func(f *Fakes) {\n" +
			"\t\t\t\t\tf.Bare.Touch.Throws(http2.ServerError{})\n" +
			"\t\t\t\t})\n" +
			"\t\t\t\thttpWantInternal(t, res)\n" +
			"\t\t\t})\n" +
			"\t\t})\n",
	} {
		if !strings.Contains(content, want) {
			t.Errorf("gen/flow/flowtest/http.go に、次がない:\n%s\n----\n%s", want, content)
		}
	}
	if got := strings.Join(caseMethods(t, content, "AddHTTPCases"), " "); got != "OK BadRequest" {
		t.Errorf("AddHTTPCases のメソッド = %s, want OK BadRequest（例外のケースは、口にない）", got)
	}
	root := writeRoutes(t, "flowcases_test.go")
	out, err := runGo(t, root, "test", "-count=1", "-v", "-run", "^TestFlowHTTPCases$", ".")
	if err != nil {
		t.Fatalf("作られたケースを含むテストが落ちた: %v\n%s", err, out)
	}
	if got := strings.Join(caseMethods(t, content, "ShelveHTTPCases"), " "); got != "OK BadRequest" {
		t.Errorf("ShelveHTTPCases のメソッド = %s, want OK BadRequest（デコレータの本体の例外のケースも、口にない）", got)
	}
	if got := strings.Join(caseMethods(t, content, "AnnounceHTTPCases"), " "); got != "OK BadRequest" {
		t.Errorf("AnnounceHTTPCases のメソッド = %s, want OK BadRequest（受ける道のケースは、口にない）", got)
	}
	if got := strings.Join(caseMethods(t, content, "ReannounceHTTPCases"), " "); got != "OK BadRequest CaughtUndeliveredNotify" {
		t.Errorf("ReannounceHTTPCases のメソッド = %s, want OK BadRequest CaughtUndeliveredNotify（Hozo が作れない、受ける道のケースは、口に出る）", got)
	}
	if got := strings.Join(caseMethods(t, content, "RelayHTTPCases"), " "); got != "OK" {
		t.Errorf("RelayHTTPCases のメソッド = %s, want OK（相手の入口と、その境界の例外のケースは、口にない）", got)
	}
	for _, name := range []string{"TestFlowHTTPCases/flow.announce/OK", "TestFlowHTTPCases/flow.announce/BadRequest",
		"TestFlowHTTPCases/flow.announce/caught/Undelivered/flow.notify",
		"TestFlowHTTPCases/flow.reannounce/OK", "TestFlowHTTPCases/flow.reannounce/BadRequest",
		"TestFlowHTTPCases/flow.reannounce/Undelivered/flow.notify", "TestFlowHTTPCases/flow.reannounce/caught/Undelivered/flow.notify",
		"TestFlowHTTPCases/flow.relay/OK", "TestFlowHTTPCases/flow.relay/Unknown/bare.touch",
		"TestFlowHTTPCases/flow.relay/ServerError/bare.touch@http.post", "TestFlowHTTPCases/flow.relay/NetworkError/bare.touch@http.post",
		"TestFlowHTTPCases/flow.add/OK", "TestFlowHTTPCases/flow.add/BadRequest",
		"TestFlowHTTPCases/flow.add/TooBig/flow.add.Big", "TestFlowHTTPCases/flow.add/Taken/flow.addItem",
		"TestFlowHTTPCases/flow.shelve/OK", "TestFlowHTTPCases/flow.shelve/BadRequest",
		"TestFlowHTTPCases/flow.shelve/Jammed/flow.checkDoor", "TestFlowHTTPCases/flow.shelve/Shut/flow.shelve@flow.opened.Late",
		"TestFlowHTTPCases/flow.shelve/Taken/flow.addItem"} {
		if !strings.Contains(out, "--- PASS: "+name+" ") {
			t.Errorf("テスト %s が、通っていない:\n%s", name, out)
		}
	}
}

// blockedComposition は「置き場と名前」と、Requirement.GOHTTP_REQ17: N の出力の、テストの中の組み立てを、作れない（呼ぶ先の名前空間を、同じ基底の単位が、二つ
// 出力する）とき、ハンドラは出すが、テストのパッケージの http.go と、対応表は、出さず、warning を一つ返す。
func blockedComposition(t *testing.T) {
	root := newRoot(t)
	var app *ir.View
	for _, v := range loadViews(t, "blocked") {
		if v.Viewer == "app" {
			app = v
		}
	}
	if app == nil {
		t.Fatal("入力 blocked に、app の View がない")
	}
	files, diags, warnings := emitViews(t, root, []*ir.View{app})
	if len(diags) != 0 || len(warnings) != 1 {
		t.Fatalf("診断=%+v warnings=%+v, want warning が一つだけ", diags, warnings)
	}
	if paths := strings.Join(sortedPaths(files), " "); paths != "gen/app/http.go" {
		t.Errorf("files = %s, want gen/app/http.go だけ（口と、対応表は、出さない）", paths)
	}
	const want = "名前空間 app の、テストの中の組み立てを作れないので、インテグレーションテストの口（apptest/http.go）を出さない: 名前空間 other を出力する、基底 go の単位が、二つ以上ある"
	if ir.Val(warnings[0].Code) != codeHTTPTestKit || ir.Val(warnings[0].At) != "app" || warnings[0].Message != want {
		t.Errorf("warning = %+v, want コードが %s、At が app、文面が %q", warnings[0], codeHTTPTestKit, want)
	}
	// 応答でも、warning（コードは GOHTTP_REQ17: plugins/go-http-server/spec/go-http-server.hozo）で、errors は、ない
	resp, err := Handler{}.Emit(request(app, TranspilerName))
	if err != nil {
		t.Fatal(err)
	}
	if len(resp.Files) != 1 || len(resp.Warnings) != 1 || len(resp.Errors) != 0 {
		t.Errorf("応答 = %+v, want ファイル一つと、warning 一つ", resp)
	}
}

// httpMismatch は、走らせる側の、結果の見分け（「必要なケース」の表の「走らせる側が確かめること」）: 応答が、そのケースのものでなければ、
// そのテストは落ち、Then は呼ばれない（testdata/routes/httpmismatch_test.go）。差し替えていないケースは、通る。
func httpMismatch(t *testing.T) {
	t.Parallel()
	root := writeRoutes(t, "behavior_test.go", "httpcases_test.go", "pathcases_test.go", "httpmismatch_test.go")
	out, err := runGo(t, root, "test", "-count=1", "-v", "-run", "^TestHTTPMismatch$", ".")
	if err == nil {
		t.Fatalf("応答が、ケースのものでないのに、テストが通った:\n%s", out)
	}
	for name, message := range map[string]string{
		"api.health/OK":        "want status 200, got 404",
		"api.first/BadRequest": "want status 400, got 204",
		"api.replace/OK":       "want status 204, got 404",
		// 正常のケースの要求が、断られる（400）: 正常のテストと、そのケースから Hozo が作る、例外のテストが、どれも、落ちる
		"api.first/OK":                 "want status 200, got 400",
		"api.first/NotFound/api.first": "want status 404, got 400",
		"api.first/Limited/api.first":  "want status 429, got 400",
		"api.first/Gone/api.first":     "want status 410, got 400",
		"api.search/OK":                "want status 200, got 400",
		"api.search/Broken/api.search": "want status 500, got 400",
		"api.search/Leaky/api.search":  "want status 500, got 400",
	} {
		if !strings.Contains(out, "--- FAIL: TestHTTPMismatch/"+name+" ") {
			t.Errorf("テスト %s が、落ちていない:\n%s", name, out)
		}
		if !strings.Contains(out, message) {
			t.Errorf("テスト %s の文面 %q がない:\n%s", name, message, out)
		}
	}
	if strings.Contains(out, "Then was called") {
		t.Errorf("結果の見分けに落ちたケースの Then が、呼ばれた:\n%s", out)
	}
	for _, name := range []string{"api.create/OK", "api.create/Conflict/api.create", "api.search/BadRequest", "api.replace/NotFound/api.replace", "api.ping/OK/GET_/ping"} {
		if !strings.Contains(out, "--- PASS: TestHTTPMismatch/"+name+" ") {
			t.Errorf("差し替えていないテスト %s が、通っていない:\n%s", name, out)
		}
	}
	// 落ちるのは、差し替えた十のテストだけ（いちばん内側の段で数える: 正常と、op を呼ぶ前の失敗は、結果の段。例外は、出どころの段）
	failed := 0
	for _, line := range strings.Split(out, "\n") {
		if name, ok := strings.CutPrefix(strings.TrimSpace(line), "--- FAIL: TestHTTPMismatch/"); ok {
			name, _, _ = strings.Cut(name, " ")
			if n := strings.Count(name, "/"); n == 2 || n == 1 && (strings.HasSuffix(name, "/OK") || strings.HasSuffix(name, "/BadRequest")) {
				failed++
			}
		}
	}
	if failed != 10 {
		t.Errorf("落ちた、いちばん内側のテストが %d 個（10 のはず）:\n%s", failed, out)
	}
}

// httpCaseMethods は、口を満たす型のメソッド（<型>.<メソッド> → 宣言）。TestIncompleteHTTPCasesDoNotCompile が、一つずつ欠く。
var httpCaseMethods = map[string]string{
	// baretest.HTTPCases: 入口ごと
	"bareCases.Root":     "func (bareCases) Root() baretest.RootHTTPCases { return nil }",
	"bareCases.Touch":    "func (bareCases) Touch() baretest.TouchHTTPCases { return touchCases{} }",
	"bareCases.ViaAlias": "func (bareCases) ViaAlias() baretest.ViaAliasHTTPCases { return nil }",
	// baretest.TouchHTTPCases: 正常と、@http.status を持たない例外
	"touchCases.OK":      "func (touchCases) OK() baretest.TouchHTTPCase { return baretest.TouchHTTPCase{} }",
	"touchCases.Unknown": "func (touchCases) Unknown() baretest.TouchHTTPCase { return baretest.TouchHTTPCase{} }",
	// apitest.FirstHTTPCases: 正常、op を呼ぶ前の失敗、@http.status を持つ例外
	"firstCases.OK":         "func (firstCases) OK() apitest.FirstHTTPCase { return apitest.FirstHTTPCase{} }",
	"firstCases.BadRequest": "func (firstCases) BadRequest() apitest.FirstHTTPCase { return apitest.FirstHTTPCase{} }",
	"firstCases.NotFound":   "func (firstCases) NotFound() apitest.FirstHTTPCase { return apitest.FirstHTTPCase{} }",
	"firstCases.Limited":    "func (firstCases) Limited() apitest.FirstHTTPCase { return apitest.FirstHTTPCase{} }",
	"firstCases.Gone":       "func (firstCases) Gone() apitest.FirstHTTPCase { return apitest.FirstHTTPCase{} }",
}
