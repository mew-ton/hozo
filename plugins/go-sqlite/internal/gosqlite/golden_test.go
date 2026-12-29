package gosqlite

import (
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/mew-ton/hozo/plugins/language/go/hozotest"
	"github.com/mew-ton/hozo/plugins/language/go/ir"
	"github.com/mew-ton/hozo/plugins/language/go/plugin"
	"github.com/mew-ton/hozo/plugins/language/go/sdk"
)

// goldenFixtures は、出力をゴールデンと比べる入力（testdata/<名前>/）と、それが確かめる、要求のケース（plugins/go-sqlite/spec/go-sqlite.hozo の
// hozo.gosqlite.Requirement）。req は、その入力が確かめる、主なケース。also は、同じ入力のゴールデンが確かめる、ほかのケース。
// behavior は、生成したコードを本物の SQLite の上で動かすテスト testdata/<名前>/behavior_test.go を持つもの（走らせるのは、要求ごとの
// behave。requirements_test.go の behaviorTests）。
var goldenFixtures = []struct {
	name     string
	req      string
	also     []string
	covers   string
	behavior bool
}{
	{name: "columns", req: "GOSQL_REQ3", also: []string{"GOSQL_REQ2"}, covers: "しまい方の表の各行（六つのしまい方。核の型と scalar）、省略可能なフィールドの列（しまい方ごと）、表の制約（複数の @db.key、@db.unique、@db.ref）", behavior: true},
	{name: "reads", req: "GOSQL_REQ5", also: []string{"GOSQL_REQ7", "GOSQL_REQ10"}, covers: "read のデコレータの各行（@db.find、@db.list、@db.where、@db.latest と、その組み合わせ。二つ以上の引数）、条件の SQL、read の句", behavior: true},
	{name: "effects", req: "GOSQL_REQ6", also: []string{"GOSQL_REQ10"}, covers: "効果のデコレータの各行（@db.insert、@db.update、一つと二つ以上の列の @db.delete）と、@db.conflict（補助 dbConflict）、形で決まる命令 Post、効果の句", behavior: true},
	{name: "transaction", req: "GOSQL_REQ8", covers: "継ぎ目のメソッドの二つの形、確定と取り消し、入れ子、同じ db の上の二つの名前空間、var _ Seams を出すとき", behavior: true},
	{name: "partial", req: "GOSQL_REQ4", covers: "デコレータを付けていない read と効果があるとき（var _ を出さない、付けていないものの句、warning を出さない。人が埋め込んで書き足し、Conn を通す）と、型を出さない単位", behavior: true},
	{name: "rows", req: "GOSQL_REQ6", covers: "行の遷移を持つ効果（SQL は変わらない。コメントの「確かめない」の一文）と、デコレータを付けられない行の遷移の効果（人が書き足す）", behavior: true},
	{name: "names", req: "GOSQL_REQ9", covers: "当たる名前（引数、同じ名前の model、局所の名前と同じ名前のパッケージ）と、内側のフォルダを持つ出力", behavior: true},
	{name: "minimal", req: "GOSQL_REQ9", also: []string{"GOSQL_REQ1"}, covers: "使うものだけを出すこと（read も効果も持たない表。出る補助と import が、いちばん少ない）"},
}

// golden は、要求のケース req の入力（goldenFixtures の req と also）ごとに、出力（db.go と warning）がゴールデン testdata/<名前>/expected/ と
// バイト単位で同じこと、go/format を通した形であること、同じ View から同じバイト列を返すこと（plugins/language/spec/plugin-protocol.hozo「emit」の決定性）、
// 生成したコードが、基底の出力と合わせてコンパイルできる（一時のモジュールで go vet を通る）ことを確かめる。
func golden(t *testing.T, req string) {
	t.Helper()
	for _, fx := range goldenFixtures {
		if fx.req != req && !slices.Contains(fx.also, req) {
			continue
		}
		t.Run("golden/"+fx.name, func(t *testing.T) {
			t.Parallel()
			root, res := emitFixture(t, fx.name)
			if len(res.files) == 0 {
				t.Fatal("ファイルを一つも出力しなかった")
			}
			checkFormatted(t, res.files)
			got := map[string]string{}
			for p, content := range res.files {
				got[p] = content
			}
			// warning は出さない: db の語彙のデコレータを付けていない read と効果は、仕様を書いた人が、中身を人が書くと選んだもの
			for _, w := range res.warnings {
				t.Errorf("warning を返した（%s）: %s", ir.Val(w.At), w.Message)
			}
			compareTree(t, fx.name, got)
			// 決定性: もう一度、別のルート（同じモジュールのパス）で出力しても、同じバイト列
			again := emitViews(t, newRoot(t), ours(t, loadViews(t, fx.name)))
			if len(again.files) != len(res.files) {
				t.Errorf("二度目の出力のファイルの数が違う: %d と %d", len(res.files), len(again.files))
			}
			for p, content := range res.files {
				if again.files[p] != content {
					t.Errorf("%s が、二度目の出力で変わった", p)
				}
			}
			if warningsText(again.warnings) != warningsText(res.warnings) {
				t.Error("warning が、二度目の出力で変わった")
			}
			vet(t, root, fx.name, res.files)
		})
	}
}

// seamsUniform は「型に依らない形の確かめ」（CONTRIBUTING.md「プラグインの統合テスト」、plugins/language/spec/plugin-requirements.hozo「出力を推論しない」の、op を包む側）:
// @db.transaction の継ぎ目のメソッドは、op のデコレータの分なので、op の中身にも、型にも依らない。入力 transaction の bank の継ぎ目の
// メソッド（引数と戻り値の型が、どれも違う: model、省略可能な model、配列、scalar、省略可能な値、別の名前空間の model。配線と葉）は、
// 名前と、基底の形の写しである引数と戻り値の型のほかは、同じテキスト。本体の形は、戻り値の有無の二つだけ。
func seamsUniform(t *testing.T) {
	_, res := emitFixture(t, "transaction")
	src, ok := res.files["gen/bank/db.go"]
	if !ok {
		t.Fatal("gen/bank/db.go を出力しなかった")
	}
	signature := regexp.MustCompile(`^func \(s DbSeams\) (\w+)\(ctx context\.Context(.*), body func\(ctx context\.Context(.*)\) (.+)\) (.+) \{$`)
	const (
		returning = "\treturn dbTransaction(ctx, s.db, func(ctx context.Context) (RESULT, error) {\n\t\treturn body(ctxARGS)\n\t})\n}"
		void      = "\t_, err := dbTransaction(ctx, s.db, func(ctx context.Context) (struct{}, error) {\n\t\treturn struct{}{}, body(ctxARGS)\n\t})\n\treturn err\n}"
	)
	lines := strings.Split(src, "\n")
	forms := map[string]int{}
	for i, l := range lines {
		m := signature.FindStringSubmatch(l)
		if m == nil {
			continue
		}
		name, params, results := m[1], m[2], m[5]
		if m[3] != params || m[4] != results {
			t.Errorf("%s の body の形が、メソッドの形（op の形）と違う: %s", name, l)
		}
		// 引数の並び（`, a T, b U`）から、名前だけを取り出す。型に `,` を含むもの（Record）は、この入力にない
		args := ""
		for _, p := range strings.Split(strings.TrimPrefix(params, ", "), ", ") {
			if p != "" {
				args += ", " + strings.Fields(p)[0]
			}
		}
		end := i + 1
		for lines[end] != "}" {
			end++
		}
		body := strings.Join(lines[i+1:end+1], "\n")
		want, form := strings.ReplaceAll(void, "ARGS", args), "戻り値がない"
		if results != "error" {
			result := strings.TrimSuffix(strings.TrimPrefix(results, "("), ", error)")
			want, form = strings.ReplaceAll(strings.ReplaceAll(returning, "ARGS", args), "RESULT", result), "戻り値がある"
		}
		if body != want {
			t.Errorf("%s（%s）の本体が、決まった形でない:\n%s\n---- 期待 ----\n%s", name, form, body, want)
		}
		forms[form]++
	}
	// bank の継ぎ目を持つ op は九つ: 戻り値のあるものが三つ（省略可能な model、配列、scalar）、ないものが六つ
	if forms["戻り値がある"] != 3 || forms["戻り値がない"] != 6 {
		t.Errorf("継ぎ目のメソッドの数が %v（期待は、戻り値がある 3、戻り値がない 6。入力が、形を変えていない）", forms)
	}
}

// incomplete は、db の語彙のデコレータを付けていない read か効果のある型が、基底の単位を満たさないこと（plugins/go-sqlite/spec/go-sqlite.hozo の Requirement.GOSQL_REQ4（状態ごとの型）
// : 足りなければコンパイルエラーになる。warning は出さない）: 入力 partial の BooksTable（read newestBooks、countBooks と
// 効果 retitle、clearBooks を持たない）を lib.BooksState の位置に置いたファイルは、コンパイルできない。すべてを持つ StampsTable は、通る。
func incomplete(t *testing.T) {
	root, res := emitFixture(t, "partial")
	writeProject(t, root, "partial", res.files)
	probe := func(unit, impl string) string {
		return "package probe\n\nimport \"example.com/app/gen/lib\"\n\nvar _ lib." + unit + " = lib." + impl + "{}\n"
	}
	writeFile(t, filepath.Join(root, "probe", "probe.go"), probe("StampsState", "StampsTable"))
	if out, err := runGo(t, root, "build", "./probe"); err != nil {
		t.Fatalf("すべてのメソッドを持つ型が、単位を満たさない: %v\n%s", err, out)
	}
	// Go が言うのは、足りないメソッドのうち、名前の順で最初のもの
	for impl, missing := range map[string]string{"BooksTable": "ClearBooks", "NotesTable": "FirstNote"} {
		unit := strings.TrimSuffix(impl, "Table") + "State"
		writeFile(t, filepath.Join(root, "probe", "probe.go"), probe(unit, impl))
		out, err := runGo(t, root, "build", "./probe")
		if err == nil {
			t.Fatalf("メソッドの足りない型 %s が、単位 %s を満たした（コンパイルできた）", impl, unit)
		}
		if !strings.Contains(out, "does not implement") || !strings.Contains(out, "missing method "+missing) {
			t.Errorf("%s のコンパイルエラーが、足りないメソッド %s を言っていない:\n%s", impl, missing, out)
		}
	}
}

// noTables は、表の状態が一つもない名前空間（plugins/go-sqlite/spec/go-sqlite.hozo の Requirement.GOSQL_REQ22）: ファイルを出さず、warning を一つ返す
// （error ではない: 仕様の例外 NoTables の重さは warning。TestErrorCodes が、重さを、仕様と突き合わせる）。位置は、名前空間。
func noTables(t *testing.T) {
	res := emitViews(t, newRoot(t), ours(t, loadViews(t, noTablesFixture)))
	if len(res.files) != 0 || len(res.errors) != 0 {
		t.Fatalf("files=%v errors=%v, want どちらも空", sortedPaths(res.files), res.errors)
	}
	if len(res.warnings) != 1 {
		t.Fatalf("warning が %d 件（期待は 1）: %v", len(res.warnings), res.warnings)
	}
	if at := ir.Val(res.warnings[0].At); at != "app" {
		t.Errorf("warning の位置 = %q, want 名前空間 app", at)
	}
	if code := ir.Val(res.warnings[0].Code); code != codeSQLNoTables {
		t.Errorf("warning のコード = %q, want %s", code, codeSQLNoTables)
	}
	compareTree(t, noTablesFixture, map[string]string{"warnings.txt": warningsText(res.warnings)})
}

// otherDir は、同じ名前空間を別の out に出力しても、ファイルの中身が、パスを除いて同じこと（db.go は、自分のパッケージの
// import パスを書かない）。
func otherDir(t *testing.T) {
	view := ours(t, loadViews(t, "reads"))[0]
	root := newRoot(t)
	first := emitViews(t, root, []*ir.View{view})
	other := *view
	other.Config.Out, other.Config.Dir = "elsewhere/out", "elsewhere/out"
	second := emitViews(t, root, []*ir.View{&other})
	if len(first.files) != 1 || len(second.files) != 1 {
		t.Fatalf("ファイルの数が %d と %d（期待は、どちらも 1）", len(first.files), len(second.files))
	}
	if a, b := first.files[view.Config.Dir+"/"+FileName], second.files["elsewhere/out/"+FileName]; a == "" || a != b {
		t.Errorf("別の out の db.go が違う:\n%s", firstDiff(a, b))
	}
}

// diagnosticFixtures は、error を返す入力（testdata/<名前>/。名前の番号は、前の ID のもの: plugins/go-sqlite/spec/go-sqlite.hozo「前の ID」）。
// 期待する診断は testdata/<名前>/expected/errors.txt（一行に、コード、位置、メッセージをタブで区切って。View の順、その中は返した順）。
// db の語彙の、言語にも保存先にも依らない検査（DB_REQ*。前の ID の、GOSQL の 19 個）の入力は、plugins/db/dbvocab/testdata にある。
var diagnosticFixtures = []struct{ name, code string }{
	{"gosql3", codeSQLColumn},       // どのしまい方でも列にできない型のフィールドがある
	{"gosql4", codeSQLCollision},    // 公開の名前が当たる（条件ごとに名前空間が一つ。当たらない名前空間には出ない）
	{"gosql6", codeSQLOption},       // [emit.options.go-sqlite] に、知らないキーがある
	{"gosql16", codeSQLStorage},     // フィールドが、しまい方のデコレータを、ちょうど一つ持たない
	{"gosql17", codeSQLFit},         // しまい方が、フィールドの型に合わない
	{"gosql27", codeSQLLatest},      // @db.latest の列のしまい方が、@db.datetime / @db.date / @db.time / @db.int / @db.float のどれでもない
	{"gosql29", codeSQLTransaction}, // op に @db.transaction が付いているのに、N に表の状態が一つもない
	{"gosql33", codeSQLThrows},      // db のデコレータで中身を作る効果の throws に、@db.conflict が名指ししていない例外がある
	{"gosql34", codeSQLLiteral},     // リテラルの型のフィールドを持つ model を中に持つ型のフィールドがある
}

// warningFixtures は、warning を返す入力（testdata/<名前>/）と、そのコード。viewer が空でなければ、その名前空間の View だけを出力する。
var warningFixtures = []struct{ name, viewer, code string }{
	{"none", "", codeSQLNoTables}, // 表の状態が一つもない
}

// noTablesFixture は、表の状態が一つもない入力（warningFixtures の、ただ一つの行）。
const noTablesFixture = "none"

// TestErrorCodes は、go-sqlite が返すエラーコードと重さが、仕様（plugins/go-sqlite/spec/go-sqlite.hozo）の、デコレータ error の付いた例外が
// 指す要求のコードと重さと、ちょうど同じであること（plugins/language/spec/plugin-requirements.hozo「誤りは、要求に反した例外」）: 仕様にない
// コードを返さず、仕様の例外のどれもが、入力（diagnosticFixtures と warningFixtures）を一つ持つ。重さが error の例外のコードは、
// 入力が、応答の errors で返し、warning の例外のコードは、入力が、応答の warnings の要素の code で返す（errors は、空）。
// go-sqlite では、要求一つに、例外は一つ（入力を、コードで引くため。言語の決まりではない）。
func TestErrorCodes(t *testing.T) {
	spec := hozotest.Spec(t, filepath.Join("..", "..", "spec"), hozotest.Options{
		PluginDirs:   []string{filepath.Join(repoRoot(t), "plugins")},
		Vocabularies: []string{"design", "language", "db"},
	})
	type want struct {
		exception string
		warning   bool
	}
	wants := map[string]want{}
	for _, c := range hozotest.ErrorCodes(spec, "hozo.gosqlite") {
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
		w, ok := wants[fx.code]
		if !ok {
			t.Errorf("入力 %s のコード %s は、仕様の、どの例外のコードでもない", fx.name, fx.code)
			continue
		}
		if w.warning {
			t.Errorf("入力 %s のコード %s の例外 %s の重さは warning（入力は、error を返す）", fx.name, fx.code, w.exception)
		}
		// error として返していること: 応答の errors に、そのコードがある
		res := emitViews(t, newRoot(t), ours(t, loadViews(t, fx.name)))
		found := false
		for _, d := range res.errors {
			found = found || d.Code == fx.code
		}
		if !found {
			t.Errorf("入力 %s が、コード %s を、errors で返さない", fx.name, fx.code)
		}
	}
	for _, fx := range warningFixtures {
		got[fx.code] = true
		if w, ok := wants[fx.code]; !ok {
			t.Errorf("入力 %s のコード %s は、仕様の、どの例外のコードでもない", fx.name, fx.code)
		} else if !w.warning {
			t.Errorf("入力 %s のコード %s の例外 %s の重さは error（入力は、warning を返す）", fx.name, fx.code, w.exception)
		}
		// warning として返していること: errors は空で、応答の warnings は一つで、そのコードを持つ
		var views []*ir.View
		for _, v := range ours(t, loadViews(t, fx.name)) {
			if fx.viewer == "" || v.Viewer == fx.viewer {
				views = append(views, v)
			}
		}
		res := emitViews(t, newRoot(t), views)
		if len(res.warnings) != 1 || len(res.errors) != 0 {
			t.Errorf("入力 %s: warnings=%v errors=%v, want warning が一つで、errors は空", fx.name, res.warnings, res.errors)
		}
		for _, warning := range res.warnings {
			if code := ir.Val(warning.Code); code != fx.code {
				t.Errorf("入力 %s の warning のコード = %q, want %s", fx.name, code, fx.code)
			}
		}
	}
	for code, w := range wants {
		if !got[code] {
			t.Errorf("例外 %s（%s）の入力がない", w.exception, code)
		}
	}
}

// rejects は、断る要求のテスト（requirements_test.go の GOSQL_REQ13〜GOSQL_REQ21）が呼ぶ: 入力 name が、エラーコード code だけで断られ、
// 診断（コード、位置、メッセージ）がゴールデンと同じで、診断を返した出力がファイルを返さないこと（emitViews が確かめる）。
func rejects(t *testing.T, name, code string) {
	t.Helper()
	res := emitViews(t, newRoot(t), ours(t, loadViews(t, name)))
	if len(res.errors) == 0 {
		t.Fatal("診断がない")
	}
	// 診断を返すとき、warning は返さない（表の状態が一つもないことの warning は、GOSQL_REQ19 のときは出さない）
	for _, w := range res.warnings {
		t.Errorf("warning を返した（%s）: %s", ir.Val(w.At), w.Message)
	}
	for _, d := range res.errors {
		if d.Code != code {
			t.Errorf("コード %s の診断がある（%s だけのはず）: %s", d.Code, code, d.Message)
		}
	}
	compareTree(t, name, map[string]string{"errors.txt": errorsText(res.errors)})
}

// TestDiagnosedOutputsOnly は、診断が、条件に当たった出力にだけ出ること: GOSQL_REQ14 の入力の、当たらない名前空間 clean は、
// ファイルを返す（model DbSeams を持つが、DbSeams を出さないので、当たらない）。GOSQL_REQ19 の入力の、表の状態を持つ名前空間 ok も同じ。
func TestDiagnosedOutputsOnly(t *testing.T) {
	for fixture, clean := range map[string]string{"gosql4": "clean", "gosql29": "ok"} {
		for _, v := range ours(t, loadViews(t, fixture)) {
			res := emitViews(t, newRoot(t), []*ir.View{v})
			if ok := v.Viewer == clean; ok != (len(res.errors) == 0) || ok != (len(res.files) == 1) {
				t.Errorf("%s の %s: files=%d errors=%d", fixture, v.Viewer, len(res.files), len(res.errors))
			}
		}
	}
}

// TestUncheckedSpec は plugins/go-sqlite/spec/go-sqlite.hozo: db の語彙の、書いたものの整合の検査（DB_REQ*。plugins/db/spec/requirements.hozo）は、語彙のプラグイン db が、
// 先に断る。その検査を通っていない仕様（ここでは、表の状態の形を single に変えた View: DB_REQ12。read の結果の型を変えた
// View: DB_REQ16）を受け取ったら、go-sqlite は、診断にせず、error で終わる
// （hozoc からは hozo.plugin_host.Crashed）。
func TestUncheckedSpec(t *testing.T) {
	for name, breakIt := range map[string]func(ns *ir.Namespace, _ *ir.Program) bool{
		"DB_REQ12": func(ns *ir.Namespace, _ *ir.Program) bool {
			for i, d := range ns.Decls {
				if st, ok := ir.As[ir.State](d); ok && len(st.Decorators) > 0 {
					st.Shape = ir.StateSingle
					ns.Decls[i] = *st
					return true
				}
			}
			return false
		},
		"DB_REQ16": func(ns *ir.Namespace, _ *ir.Program) bool {
			for i, d := range ns.Decls {
				if r, ok := ir.As[ir.Read](d); ok && len(r.Decorators) > 0 {
					r.Returns = ir.String()
					ns.Decls[i] = *r
					return true
				}
			}
			return false
		},
	} {
		view := ours(t, loadViews(t, "reads"))[0]
		if !breakIt(view.Program.Namespace(view.Viewer), &view.Program) {
			t.Fatalf("%s: 入力 reads の名前空間 %s に、変えるものがない", name, view.Viewer)
		}
		resp, err := Emit(request(view))
		if err == nil || !strings.Contains(err.Error(), name+"）") {
			t.Errorf("%s: resp = %+v, err = %v, want %s を名指しした error", name, resp, err, name)
		}
	}
}

// TestNoModule は、基底のオプション module がないとき: 報告するのは基底（GO_REQ22。plugins/go/spec/go.hozo）で、go-sqlite は、
// ファイルも診断も返さない（型のパッケージの import パスを求められないので、何も出せない）。
func TestNoModule(t *testing.T) {
	res := emitViews(t, "", noModule(ours(t, loadViews(t, "reads"))))
	if len(res.files) != 0 || len(res.errors) != 0 || len(res.warnings) != 0 {
		t.Fatalf("files=%d errors=%v warnings=%v, want どれも空", len(res.files), res.errors, res.warnings)
	}
}

// TestMalformedView は、View が欠けている（Program がない、viewer の名前空間が Program にない）とき: 利用者の仕様の誤りではないので、
// 診断ではなく誤りを返す（プラグインは終了コード 1 で終わる。plugins/language/spec/plugin-protocol.hozo「起動」）。
func TestMalformedView(t *testing.T) {
	view := ours(t, loadViews(t, "reads"))[0]
	for name, v := range map[string]*ir.View{
		"Program がない":          {Version: ir.Version, Viewer: "shop", Config: view.Config},
		"viewer が Program にない": {Version: ir.Version, Viewer: "nowhere", Config: view.Config, Program: *(&view.Program)},
	} {
		if resp, err := Emit(request(v)); err == nil {
			t.Errorf("%s: 誤りを返さない（応答 %+v）", name, resp)
		}
	}
}

// TestHandler は、プラグインの入口（Handler）: 要求の View から出力し、診断は応答の errors で、warning は
// warnings で返す（plugins/language/spec/plugin-protocol.hozo「emit」）。import は持たない。
func TestHandler(t *testing.T) {
	root := newRoot(t)
	h := Handler{}
	view := ours(t, loadViews(t, "reads"))[0]
	resp, err := h.Emit(request(view))
	if err != nil {
		t.Fatal(err)
	}
	want := emitViews(t, root, []*ir.View{view})
	if len(resp.Files) != 1 || len(resp.Errors) != 0 || len(resp.Warnings) != 0 {
		t.Fatalf("files=%d errors=%v warnings=%v", len(resp.Files), resp.Errors, resp.Warnings)
	}
	if f := resp.Files[0]; f.Path != "gen/shop/db.go" || want.files[f.Path] != f.Content {
		t.Errorf("%s が Emit の結果と違う", f.Path)
	}
	// 診断は errors で返し、ファイルは返さない
	resp, err = h.Emit(request(ours(t, loadViews(t, "gosql6"))[0]))
	if err != nil {
		t.Fatal(err)
	}
	if len(resp.Files) != 0 || len(resp.Errors) != 2 || resp.Errors[0].Code != codeSQLOption {
		t.Errorf("files=%d errors=%+v, want GOSQL_REQ15 が二つ", len(resp.Files), resp.Errors)
	}
	// warning は warnings で返す
	resp, err = h.Emit(request(ours(t, loadViews(t, "none"))[0]))
	if err != nil {
		t.Fatal(err)
	}
	if len(resp.Files) != 0 || len(resp.Errors) != 0 || len(resp.Warnings) != 1 {
		t.Errorf("files=%d errors=%v warnings=%v, want warning が一つ", len(resp.Files), resp.Errors, resp.Warnings)
	}
	// ほかのトランスパイラの名前は unsupported
	other := request(view)
	other.Transpiler = "go"
	if _, err := h.Emit(other); err == nil {
		t.Error("知らない transpiler で、エラーにならない")
	}
	if _, err := h.Import(&plugin.ImportRequest{}); err != sdk.ErrUnsupported {
		t.Errorf("Import の err = %v, want ErrUnsupported", err)
	}
}
